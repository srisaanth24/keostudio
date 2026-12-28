//! What is said in the project, word by word. Each file is listened to once, on this computer; the words are kept with the file,
//! so the transcript follows the timeline through every later edit. Also looks after the larger speech model the user can add.
use crate::{media, tasks::{self, Ctx}, tools, translate, Engine};
use keo_core::{invalid, KeoError, Result};
use keo_local_ai::{letters, speech::{self, Better}};
use keo_project::store;
use keo_timeline::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

type Said = (String, f64, f64);
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Spoken { language: String, /// Speech model that wrote it.
    model: String, /// Part of the file that was listened to, in seconds.
    from: f64, to: f64, words: Vec<Said> }
const KIND: &str = "words";
const VERSION: &str = "keo-words-1";
fn read(k: &str) -> Option<Spoken> { store().fact(k, KIND, VERSION) }

// The larger speech model
pub fn model() -> Value {
    let part = std::fs::metadata(Better::path().with_extension("part")).map(|m| m.len()).unwrap_or(0);
    json!({"ready": Better::ready(), "bytes": Better::BYTES, "part": part, "name": "Whisper Large v3 Turbo", "from": "huggingface.co", "indian": speech::INDIAN})
}
pub fn get_model() -> Value {
    tasks::spawn("speech_model", "Downloading better captions", |c| {
        if Better::ready() { return Ok(json!({"message": "Better captions are ready"})); }
        c.note("From huggingface.co. You can keep editing.");
        keo_provider::fetch::download("The speech model", Better::URL, &Better::path(), Better::BYTES, Better::SHA256, &|v| c.progress(v))?;
        Ok(json!({"message": "Better captions are ready"}))
    })
}
pub fn remove_model() -> Result<()> { for f in [Better::path(), Better::path().with_extension("part")] { if f.exists() { std::fs::remove_file(f)?; } } Ok(()) }

/// Stops with a clear reason when the small model wrote a language in the letters of another one.
fn check_letters(words: &[Said], lang: &str) -> Result<()> {
    let all: String = words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ");
    if all.is_empty() || letters::right_script(lang, &all) { return Ok(()); }
    let name = translate::language(lang).map(|l| l.1).unwrap_or("this language");
    invalid(if Better::ready() { format!("The speech was not clear enough to write in {name}. Check the spoken language and try again.") } else { format!("The small speech model cannot write {name} properly. Add Better captions (574 MB, once) in Text, Captions, and try again.") })
}
pub fn to_latin(w: &mut [Said], lang: &str) { for x in w { x.0 = letters::latin(&x.0, lang); } }
/// Captions from words, with letters and typeface that suit the language.
pub fn caption(p: &Project, w: &[Said], per: usize, from: i64, mut style: (TextProps, f64), lang: &str) -> Result<(Project, String)> {
    check_letters(w, lang)?;
    translate::dress(&mut style.0, lang);
    tools::add_captions(p, &tools::lines(w, per), from, &style.0, style.1)
}

/// Clips that can hold speech: heard, with sound of their own, and not one sound twice.
fn clips(p: &Project) -> Vec<&Clip> {
    let mut v: Vec<&Clip> = p.seq().tracks.iter().filter(|t| !t.muted).flat_map(|t| t.clips.iter()).filter(|c| c.enabled && !c.audio.muted && !c.audio.background_only && c.media_id().and_then(|m| p.media(m)).is_some_and(|m| (m.has_audio || m.kind == MediaKind::Audio) && !m.offline)).collect();
    v.sort_by_key(|c| c.start);
    let mut seen = std::collections::HashSet::new();
    v.retain(|c| seen.insert((c.media_id().map(str::to_string), c.start, c.source_in)));
    v
}
fn span(secs: &[f64]) -> (f64, f64) { secs.iter().fold((f64::MAX, 0.0f64), |s, x| (s.0.min(*x), s.1.max(*x))) }
/// Music and effects from the library have nothing to say.
fn library_sound(m: &MediaAsset) -> bool { m.kind == MediaKind::Audio && Path::new(&m.path).starts_with(keo_core::data_dir().join("sounds")) }

/// The timeline without library sounds and effects, for listening to the mix. Left alone when nothing else would remain.
pub fn only_talk(p: &Project, c: &Ctx) -> Result<Project> {
    let mut quiet = std::collections::HashSet::new();
    for m in &p.media { if library_sound(m) || (!m.offline && match media::key(m) { Some(k) => match media::analysis::effect(m, &k, c) { Ok(v) => v, Err(KeoError::Cancelled) => return Err(KeoError::Cancelled), Err(_) => false }, None => false }) { quiet.insert(m.id.clone()); } }
    let mut q = p.clone();
    let (mut left, mut off) = (0, 0);
    for s in &mut q.sequences { for c in s.tracks.iter_mut().flat_map(|t| &mut t.clips) { if c.audio.muted { continue; } if let ClipSource::Media { media_id } = &c.source { if quiet.contains(media_id) { c.audio.muted = true; off += 1; } else { left += 1; } } } }
    Ok(if off > 0 && left > 0 { q } else { p.clone() })
}
struct Line { clip: String, media: String, name: String, language: String, start: i64, end: i64, words: Vec<(usize, String, i64, i64)> }
fn lines(p: &Project) -> (Vec<Line>, Vec<(String, String)>) {
    let (mut out, mut todo, mut known): (Vec<Line>, Vec<(String, String)>, HashMap<String, Option<Spoken>>) = (vec![], vec![], HashMap::new());
    for c in clips(p) {
        let m = p.media(c.media_id().unwrap()).unwrap();
        if library_sound(m) { continue; }
        let s = known.entry(m.id.clone()).or_insert_with(|| media::key(m).and_then(|k| read(&k)));
        let secs = tools::seconds(p, c);
        let (a, b) = span(&secs);
        let Some(s) = s.as_ref().filter(|s| s.from <= a + 1.0 && s.to >= b - 1.0) else { if !todo.iter().any(|t| t.0 == m.id) { todo.push((m.id.clone(), m.name.clone())); } continue };
        let frame = p.settings.fps.secs(1.0);
        let i = s.words.partition_point(|w| w.2 <= a);
        let mut words = vec![];
        for (n, w) in s.words.iter().enumerate().skip(i) {
            if w.1 > b + frame { break; }
            // The middle of the word has to be in the clip.
            let mid = (w.1 + w.2) / 2.0;
            if mid < a || mid > b + frame { continue; }
            let find = |t: f64| if c.reverse { secs.partition_point(|x| *x > t) } else { secs.partition_point(|x| *x < t) } as i64;
            let (x, y) = (find(w.1), find(w.2));
            let (x, y) = (x.min(y), x.max(y).max(x.min(y) + 1).min(c.duration));
            words.push((n, w.0.clone(), c.start + x.min(c.duration - 1), c.start + y));
        }
        if c.reverse { words.reverse(); }
        out.push(Line { clip: c.id.clone(), media: m.id.clone(), name: c.name.clone(), language: s.language.clone(), start: c.start, end: c.end(), words });
    }
    (out, todo)
}
pub fn view(p: &Project) -> Value {
    let (l, todo) = lines(p);
    let old = !Better::ready() && l.iter().any(|l| speech::INDIAN.contains(&l.language.as_str()));
    json!({"parts": l.iter().map(|l| json!({"clip": l.clip, "media": l.media, "name": l.name, "language": l.language, "start": l.start, "end": l.end, "words": l.words})).collect::<Vec<_>>(), "todo": todo, "small_model": old})
}
/// Every word on the timeline with its times in seconds, and the language of most of them.
pub fn spoken(p: &Project, latin: bool) -> (Vec<Said>, String) {
    let fps = p.settings.fps;
    let (l, _) = lines(p);
    let mut count: HashMap<String, usize> = HashMap::new();
    for x in &l { *count.entry(x.language.clone()).or_default() += x.words.len(); }
    let lang = count.into_iter().max_by_key(|c| c.1).map(|c| c.0).unwrap_or_default();
    let mut w: Vec<Said> = l.into_iter().flat_map(|l| { let lang = l.language; l.words.into_iter().map(move |w| (if latin { letters::latin(&w.1, &lang) } else { w.1 }, fps.secs(w.2 as f64), fps.secs(w.3 as f64))).collect::<Vec<_>>() }).collect();
    w.sort_by(|a, b| a.1.total_cmp(&b.1));
    (w, if latin { "en".into() } else { lang })
}
/// Listen to every file on the timeline that has not been heard yet, or to chosen files again.
pub fn make(e: &'static Engine, a: &Value) -> Result<Value> {
    if !speech::available() { return invalid("The speech model is missing. Reinstall KEO Studio."); }
    let p = e.project()?;
    let only: Option<Vec<String>> = a["media"].as_array().map(|v| v.iter().filter_map(|x| x.as_str().map(str::to_string)).collect());
    let lang = a["language"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
    let again = a["again"] == json!(true);
    let todo: Vec<String> = lines(&p).1.into_iter().map(|t| t.0).collect();
    let mut list: Vec<(MediaAsset, f64, f64)> = vec![];
    for c in clips(&p) {
        let m = p.media(c.media_id().unwrap()).unwrap();
        if library_sound(m) || only.as_ref().is_some_and(|o| !o.contains(&m.id)) || (!again && !todo.contains(&m.id)) { continue; }
        let (x, y) = span(&tools::seconds(&p, c));
        match list.iter_mut().find(|l| l.0.id == m.id) { Some(l) => { l.1 = l.1.min(x); l.2 = l.2.max(y); } None => list.push((m.clone(), x, y)) }
    }
    if list.is_empty() { return invalid(if todo.is_empty() { "Everything on the timeline has been written down already" } else { "There is no speech to listen to" }); }
    Ok(tasks::spawn("transcript", "Writing the transcript", move |c: &Ctx| {
        let all: f64 = list.iter().map(|l| l.2 - l.1).sum::<f64>().max(0.1);
        let (mut done, mut count) = (0.0, 0);
        for (m, x, y) in &list {
            c.note(&m.name);
            let k = media::key(m).ok_or_else(|| KeoError::Media(format!("{} is missing", m.name)))?;
            // A little more than is used, so trimming a clip longer does not ask again.
            let (x, y) = ((x - 5.0).max(0.0), if m.duration > 0.0 { (y + 5.0).min(m.duration) } else { y + 5.0 });
            if only.is_none() && media::analysis::effect(m, &k, c)? { store().set_fact(&k, KIND, VERSION, &Spoken { language: String::new(), model: speech::model_name().into(), from: 0.0, to: f64::MAX, words: vec![] })?; done += y - x; continue; }
            let h = c.heavy(|| speech::listen_to(Path::new(&m.path), Some((x, y)), lang.as_deref(), false, &|v| c.progress((done + v * (y - x)) / all)))?;
            let mut words: Vec<Said> = h.words.into_iter().map(|w| (w.text, w.start, w.end)).collect();
            // A word or two in a long stretch of music was not said by anyone.
            if only.is_none() && m.kind == MediaKind::Audio && !words.is_empty() && (words.len() as f64) < (y - x) * 0.5 && media::analysis::voiceless(m, &k, c)? { words.clear(); }
            check_letters(&words, &h.language)?;
            count += words.len();
            store().set_fact(&k, KIND, VERSION, &Spoken { language: h.language, model: speech::model_name().into(), from: x, to: y, words })?;
            done += y - x;
        }
        Ok(json!({"message": if count == 0 { "No speech was found".to_string() } else { format!("Wrote down {count} words") }}))
    }))
}
/// Correct one word, or remove it when the text is empty.
pub fn fix(p: &Project, id: &str, i: usize, text: &str) -> Result<()> {
    let m = p.media(id).ok_or_else(|| KeoError::NotFound("that media".into()))?;
    let k = media::key(m).ok_or_else(|| KeoError::Media(format!("{} is missing", m.name)))?;
    let mut s = read(&k).ok_or_else(|| KeoError::NotFound("the transcript".into()))?;
    let t = text.trim();
    if i >= s.words.len() { return Err(KeoError::NotFound("that word".into())); }
    if t.is_empty() { s.words.remove(i); } else { s.words[i].0 = t.chars().take(200).collect(); }
    store().set_fact(&k, KIND, VERSION, &s)
}
/// As plain text, or as subtitles when the name ends in .srt.
pub fn save(p: &Project, to: &Path) -> Result<()> {
    let (w, _) = spoken(p, false);
    if w.is_empty() { return invalid("There is no transcript to save yet"); }
    let srt = to.extension().is_some_and(|x| x.eq_ignore_ascii_case("srt"));
    let t = if srt {
        let s = |v: f64| { let ms = (v * 1000.0).round() as i64; format!("{:02}:{:02}:{:02},{:03}", ms / 3600000, ms / 60000 % 60, ms / 1000 % 60, ms % 1000) };
        tools::lines(&w, 9).iter().enumerate().map(|(i, l)| format!("{}\n{} --> {}\n{}\n", i + 1, s(l.0), s(l.1), l.2)).collect::<Vec<_>>().join("\n")
    } else {
        let mut o = String::new(); let mut end = 0.0;
        for x in &w { if x.1 - end > 1.5 && !o.is_empty() { o += "\n\n"; } else if !o.is_empty() { o.push(' '); } o += &x.0; end = x.2; }
        o + "\n"
    };
    keo_project::write_atomic(to, t.as_bytes())
}
