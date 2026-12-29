//! Speech to text with whisper.cpp, in about 100 languages.
use crate::{bundled, threads};
use keo_core::{KeoError, Result};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct Word { pub text: String, /// Seconds.
    pub start: f64, pub end: f64, pub confidence: f32 }
#[derive(Debug, Clone, Default)]
pub struct Heard { pub words: Vec<Word>, /// Two-letter code of the language that was heard.
    pub language: String }

fn program() -> Option<PathBuf> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    if crate::modern() { if let Some(p) = bundled("speech", "keo-speech-avx2.exe") { return Some(p); } }
    bundled("speech", if cfg!(windows) { "keo-speech.exe" } else { "keo-speech" })
}
/// Whisper Large v3 Turbo, which comes with the app. It is far better than the small one, above all for Indian languages.
pub struct Better;
impl Better {
    pub const BYTES: u64 = 574_041_195;
    /// Versions before 0.9 downloaded it to here.
    pub fn old() -> PathBuf { keo_core::data_dir().join("models").join("speech-better.bin") }
    fn found() -> Option<PathBuf> { bundled("models", "speech-better.bin").into_iter().chain([Self::old()]).find(|p| std::fs::metadata(p).is_ok_and(|m| m.len() == Self::BYTES)) }
    pub fn ready() -> bool { Self::found().is_some() }
    /// The copy an older version downloaded is not needed when the app has its own. Frees 574 MB.
    pub fn tidy() { if bundled("models", "speech-better.bin").is_some_and(|p| std::fs::metadata(p).is_ok_and(|m| m.len() == Self::BYTES)) { for f in [Self::old(), Self::old().with_extension("part")] { if f.is_file() { let _ = std::fs::remove_file(f); } } } }
}
static FAST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Listen with the small model: about five times faster, but weaker outside English.
pub fn prefer_fast(on: bool) { FAST.store(on, std::sync::atomic::Ordering::Relaxed); }
/// The better model is there and in use.
pub fn best() -> bool { !FAST.load(std::sync::atomic::Ordering::Relaxed) && Better::ready() }
fn small() -> Option<PathBuf> { bundled("models", "speech.bin") }
fn model() -> Option<PathBuf> { if best() { Better::found() } else { small().or_else(Better::found) } }
pub fn available() -> bool { program().is_some() && model().is_some() }
/// Name of the model in use, stored with its results.
pub fn model_name() -> &'static str { if best() { "whisper-turbo" } else { "whisper-base" } }
/// Languages the models know that need many letters per second of speech, so only short pieces fit.
pub const INDIAN: &[&str] = &["ta", "hi", "te", "ml", "kn", "bn", "mr", "gu", "pa", "ur", "as", "ne", "si", "sd", "sa"];

const HZ: usize = 16000;
fn read_wav(p: &Path) -> Result<Vec<i16>> {
    let b = std::fs::read(p)?;
    let i = b.windows(4).position(|w| w == b"data").map(|i| i + 8).unwrap_or(44).min(b.len());
    Ok(b[i..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect())
}
fn write_wav(p: &Path, s: &[i16]) -> Result<()> {
    let n = s.len() as u32 * 2;
    let mut w = Vec::with_capacity(44 + n as usize);
    w.extend(b"RIFF"); w.extend((36 + n).to_le_bytes()); w.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0"); w.extend((HZ as u32).to_le_bytes()); w.extend((HZ as u32 * 2).to_le_bytes()); w.extend(b"\x02\0\x10\0data"); w.extend(n.to_le_bytes());
    for v in s { w.extend(v.to_le_bytes()); }
    Ok(std::fs::write(p, w)?)
}
/// Loudness of every 20 ms.
fn levels(s: &[i16]) -> Vec<f32> { s.chunks(HZ / 50).map(|c| (c.iter().map(|v| (*v as f32 / 32768.0).powi(2)).sum::<f32>() / c.len() as f32).sqrt()).collect() }
/// Quietest place between two blocks, smoothed so a single soft letter is not mistaken for a pause.
fn quiet(l: &[f32], a: usize, b: usize) -> usize { let at = |i: usize| (i.saturating_sub(4)..(i + 5).min(l.len())).map(|k| l[k]).sum::<f32>(); (a..b.max(a + 1)).min_by(|x, y| at(*x).total_cmp(&at(*y))).unwrap_or(a) }
/// Cut into pieces of at most `most` seconds, at pauses. Stretches without sound are left out, because the model invents words for them.
fn pieces(s: &[i16], most: f64) -> Vec<(usize, usize)> {
    let l = levels(s);
    let mut v: Vec<f32> = l.clone(); v.sort_by(f32::total_cmp);
    let floor = v.get(v.len() / 10).copied().unwrap_or(0.0);
    let on = (floor * 2.2).clamp(0.0025, 0.02);
    let mut parts: Vec<(usize, usize)> = vec![];
    for (i, x) in l.iter().enumerate() { if *x > on { match parts.last_mut() { Some(p) if i - p.1 <= 40 => p.1 = i + 1, _ => parts.push((i, i + 1)) } } }
    let max = (most * 50.0) as usize;
    let mut out: Vec<(usize, usize)> = vec![];
    for (a, b) in parts {
        if b - a < 8 { continue; }
        let (mut a, b) = (a.saturating_sub(10), (b + 12).min(l.len()));
        while b - a > max { let c = quiet(&l, a + max * 11 / 20, a + max); out.push((a, c)); a = c; }
        // Short neighbours are heard together: whole sentences are understood better.
        match out.last_mut() { Some(p) if b - p.0 <= max && a.saturating_sub(p.1) < 60 => p.1 = b, _ => out.push((a, b)) }
    }
    out.into_iter().map(|(a, b)| (a * HZ / 50, (b * HZ / 50).min(s.len()))).filter(|(a, b)| b > a).collect()
}

/// Words in a sound file. `language` is a two-letter code, or `None` to detect it. `go` is told the progress and returns false to stop.
pub fn listen(file: &Path, language: Option<&str>, translate: bool, go: &dyn Fn(f64) -> bool) -> Result<Heard> { listen_to(file, None, language, translate, go) }
/// The same for part of a file, in seconds. Times count from the start of the file.
pub fn listen_to(file: &Path, part: Option<(f64, f64)>, language: Option<&str>, translate: bool, go: &dyn Fn(f64) -> bool) -> Result<Heard> {
    // The better model was not taught to translate, the small one was.
    let (Some(exe), Some(model)) = (program(), if translate { small().or_else(model) } else { model() }) else { return Err(KeoError::Invalid("The speech model is missing. Reinstall KEO Studio.".into())) };
    let lang = language.unwrap_or("auto");
    if !lang.chars().all(|c| c.is_ascii_lowercase()) || lang.len() > 8 { return Err(KeoError::Invalid("That language is not known".into())); }
    let dir = keo_core::cache_dir("speech").join(keo_core::new_id("w"));
    std::fs::create_dir_all(&dir)?;
    let r = (|| {
        // The model wants 16 kHz mono.
        let wav = dir.join("all.wav");
        let mut c = keo_media::ffmpeg();
        if let Some((a, b)) = part { c.args(["-ss", &format!("{a:.3}"), "-t", &format!("{:.3}", b - a)]); }
        keo_media::run(c.arg("-i").arg(file).args(["-vn", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", "-y"]).arg(&wav))?;
        let s = read_wav(&wav)?;
        let mut lang = lang.to_string();
        if lang == "auto" {
            // The language is heard at three places, then used for all of it.
            let all = pieces(&s, 12.0);
            let long: Vec<_> = all.iter().copied().filter(|p| p.1 - p.0 > HZ * 2).collect();
            let from = if long.is_empty() { &all } else { &long };
            if from.is_empty() { return Ok(Heard::default()); }
            let mut some = vec![from[0], from[from.len() / 2], from[from.len() - 1]];
            some.dedup();
            let h: Vec<String> = hear(&exe, &model, &dir, &s, &some, "auto", translate, &|v| go(v * 0.1))?.into_iter().map(|h| h.language).filter(|l| l.len() == 2).collect();
            if let Some(l) = vote(&h) { lang = l; }
        }
        let most = if INDIAN.contains(&lang.as_str()) && !translate { 8.0 } else { 27.0 };
        let list = pieces(&s, most);
        if list.is_empty() { return Ok(Heard { words: vec![], language: if lang == "auto" { String::new() } else { lang } }); }
        let got = hear(&exe, &model, &dir, &s, &list, &lang, translate, &|v| go(0.1 + v * 0.75))?;
        // A piece where the model went round in circles is heard again in two halves.
        let l = levels(&s);
        let mut again = vec![];
        for (i, h) in got.iter().enumerate() {
            let (a, b) = list[i];
            if stuck(&h.words) && b - a > HZ * 3 { let (x, y) = (a * 50 / HZ, b * 50 / HZ); let m = quiet(&l, x + (y - x) * 3 / 10, x + (y - x) * 7 / 10) * HZ / 50; again.push((i, (a, m), (m, b))); }
        }
        let halves: Vec<(usize, usize)> = again.iter().flat_map(|x| [x.1, x.2]).collect();
        let second = if halves.is_empty() { vec![] } else { hear(&exe, &model, &dir, &s, &halves, &lang, translate, &|v| go(0.85 + v * 0.14))? };
        let mut words = vec![];
        for (i, h) in got.into_iter().enumerate() {
            match again.iter().position(|x| x.0 == i) { Some(k) => for h in &second[k * 2..(k * 2 + 2).min(second.len())] { words.extend(once(h.words.clone())); }, None => words.extend(once(h.words)) }
        }
        if let Some((a, _)) = part { for w in &mut words { w.start += a; w.end += a; } }
        Ok(Heard { words, language: lang })
    })();
    let _ = std::fs::remove_dir_all(&dir);
    r
}
/// The language most places agree on. Many Indian speakers mix in English, and then some places sound English;
/// written as English, the rest would come out as a translation, so the Indian language wins.
fn vote(l: &[String]) -> Option<String> {
    let n = |x: &String| l.iter().filter(|y| *y == x).count();
    let best = l.iter().rev().max_by_key(|x| n(x))?;
    if best == "en" { if let Some(x) = l.iter().filter(|x| INDIAN.contains(&x.as_str())).max_by_key(|x| n(x)) { return Some(x.clone()); } }
    Some(best.clone())
}
/// Run the model once over many pieces, so it is loaded only once.
#[allow(clippy::too_many_arguments)]
fn hear(exe: &Path, model: &Path, dir: &Path, s: &[i16], list: &[(usize, usize)], lang: &str, translate: bool, go: &dyn Fn(f64) -> bool) -> Result<Vec<Heard>> {
    let mut out = vec![];
    // Command lines have a length limit on Windows.
    for (n, part) in list.chunks(80).enumerate() {
        let done = n * 80;
        let files: Vec<PathBuf> = (0..part.len()).map(|i| dir.join(format!("{i}.wav"))).collect();
        for (f, (a, b)) in files.iter().zip(part) {
            // The model wants at least a second.
            let mut v = s[*a..*b].to_vec();
            if v.len() < HZ + HZ / 4 { v.resize(HZ + HZ / 4, 0); }
            write_wav(f, &v)?;
        }
        let json = |f: &Path| { let mut o = f.as_os_str().to_owned(); o.push(".json"); PathBuf::from(o) };
        let mut c = keo_media::quiet(&exe.to_path_buf());
        c.current_dir(dir).arg("-m").arg(model).args(["-l", lang, "-t", &threads().min(6).to_string(), "-np", "-ojf", "-sns", "-nf"]);
        for f in &files { c.arg("-f").arg(f.file_name().unwrap()); }
        if translate { c.arg("-tr"); }
        let mut child = c.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| KeoError::Media(format!("Could not start speech recognition: {e}")))?;
        let err = child.stderr.take().unwrap();
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || { use std::io::BufRead; for l in std::io::BufReader::new(err).lines().map_while(std::result::Result::ok) { if tx.send(l).is_err() { return; } } });
        let (mut last, mut ready) = (String::new(), 0);
        let status = loop {
            while let Ok(l) = rx.try_recv() { if !l.trim().is_empty() { last = l; } }
            while ready < files.len() && json(&files[ready]).exists() { ready += 1; }
            if !go((done + ready) as f64 / list.len() as f64) { let _ = child.kill(); let _ = child.wait(); return Err(KeoError::Cancelled); }
            if let Some(s) = child.try_wait()? { break s; }
            std::thread::sleep(Duration::from_millis(60));
        };
        if !status.success() { return Err(KeoError::Media(format!("Speech recognition stopped: {}", if last.is_empty() { "this computer's processor may not be supported" } else { last.trim() }))); }
        for (f, (a, b)) in files.iter().zip(part) {
            // Some languages can be cut in the middle of a character, so read it leniently.
            let mut h = parse(&serde_json::from_str(&String::from_utf8_lossy(&std::fs::read(json(f))?))?)?;
            let _ = std::fs::remove_file(json(f));
            let (o, end) = (*a as f64 / HZ as f64, *b as f64 / HZ as f64);
            for w in &mut h.words { w.start = (w.start + o).min(end - 0.05); w.end = (w.end + o).clamp(w.start + 0.05, end.max(w.start + 0.05)); }
            out.push(h);
        }
    }
    Ok(out)
}
fn bare(w: &str) -> String { w.trim_matches(|c: char| c.is_ascii_punctuation() || c == '।').to_lowercase() }
/// How often the group of `n` words at `i` is said in a row.
fn turns(k: &[String], i: usize, n: usize) -> usize { let mut c = 1; while i + (c + 1) * n <= k.len() && k[i..i + n] == k[i + c * n..i + (c + 1) * n] { c += 1; } c }
/// Whether the same few words come over and over, or one endless word: the sign of a model that lost its way.
fn stuck(w: &[Word]) -> bool {
    let k: Vec<String> = w.iter().map(|w| bare(&w.text)).collect();
    w.iter().any(|w| w.text.chars().count() > 60) || (1..=5).any(|n| (0..k.len()).any(|i| turns(&k, i, n) >= if n == 1 { 4 } else { 3 }))
}
/// Say repeated groups once, and drop endless words.
fn once(mut w: Vec<Word>) -> Vec<Word> {
    w.retain(|w| w.text.chars().count() <= 60);
    for n in 1..=5 {
        let mut i = 0;
        loop {
            let k: Vec<String> = w.iter().map(|w| bare(&w.text)).collect();
            if i >= k.len() { break; }
            let c = turns(&k, i, n);
            if c >= if n == 1 { 4 } else { 3 } { w.drain(i + n..i + c * n); }
            i += 1;
        }
    }
    w
}

/// Tokens are pieces of words; join them, and drop notes such as [Music].
fn parse(v: &Value) -> Result<Heard> {
    let mut out: Vec<Word> = vec![];
    for s in v["transcription"].as_array().into_iter().flatten() {
        let line = s["text"].as_str().unwrap_or("").trim();
        if line.is_empty() || (line.starts_with(['[', '(', '♪', '*']) && line.ends_with([']', ')', '♪', '*'])) { continue; }
        let (from, to) = (s["offsets"]["from"].as_f64().unwrap_or(0.0) / 1000.0, s["offsets"]["to"].as_f64().unwrap_or(0.0) / 1000.0);
        let first = out.len();
        for t in s["tokens"].as_array().into_iter().flatten() {
            let x = t["text"].as_str().unwrap_or("");
            if x.is_empty() || (x.starts_with("[_") && x.ends_with(']')) || x.starts_with("<|") { continue; }
            let (a, b, p) = (t["offsets"]["from"].as_f64().unwrap_or(0.0) / 1000.0, t["offsets"]["to"].as_f64().unwrap_or(0.0) / 1000.0, t["p"].as_f64().unwrap_or(1.0) as f32);
            let punctuation = x.trim().chars().all(|c| !c.is_alphanumeric());
            if x.starts_with(' ') && !punctuation || out.len() == first { out.push(Word { text: x.trim_start().into(), start: a, end: b.max(a), confidence: p }); }
            else if let Some(w) = out.last_mut() { w.text.push_str(x); if !punctuation { w.end = w.end.max(b); } w.confidence = w.confidence.min(p); }
        }
        // A letter split over two tokens reads as damaged text there; the line as a whole is right.
        if out[first..].iter().any(|w| w.text.contains('\u{fffd}')) {
            out.truncate(first);
            let l: Vec<&str> = line.split_whitespace().collect();
            let total = l.iter().map(|w| w.chars().count() + 1).sum::<usize>().max(1) as f64;
            let mut at = 0.0;
            for w in l { let n = (w.chars().count() + 1) as f64; out.push(Word { text: w.into(), start: from + (to - from) * at / total, end: from + (to - from) * (at + n) / total, confidence: 0.8 }); at += n; }
        }
    }
    out.retain(|w| !w.text.trim().is_empty());
    for w in &mut out { if w.end - w.start < 0.05 { w.end = w.start + 0.05; } }
    // Times never run backwards.
    for i in 1..out.len() { if out[i].start < out[i - 1].start { out[i].start = out[i - 1].start; } if out[i].end < out[i].start { out[i].end = out[i].start + 0.05; } }
    Ok(Heard { words: out, language: v["result"]["language"].as_str().unwrap_or("").into() })
}

#[cfg(test)]
mod tests {
    #[test]
    fn pieces_become_words() {
        let t = |x: &str, a: i64, b: i64| serde_json::json!({"text": x, "offsets": {"from": a, "to": b}, "p": 0.9});
        let v = serde_json::json!({"result": {"language": "en"}, "transcription": [
            {"text": " KEO works, really.", "offsets": {"from": 0, "to": 1000}, "tokens": [t("[_BEG_]", 0, 0), t(" K", 0, 100), t("EO", 100, 200), t(" works", 200, 500), t(",", 500, 520), t(" really", 520, 900), t(".", 900, 1000)]},
            {"text": " [Music]", "offsets": {"from": 1000, "to": 2000}, "tokens": [t(" [", 1000, 1100), t("Music", 1100, 1300), t("]", 1300, 1400)]},
            {"text": " வணக்கம் நண்பா", "offsets": {"from": 2000, "to": 3000}, "tokens": [t(" \u{fffd}", 2000, 2100), t("\u{fffd}", 2100, 3000)]}]});
        let h = super::parse(&v).unwrap();
        assert_eq!(h.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), ["KEO", "works,", "really.", "வணக்கம்", "நண்பா"]);
        let w = |t: &str| super::Word { text: t.into(), start: 0.0, end: 1.0, confidence: 1.0 };
        let l: Vec<_> = "we go on and on and on and on and stop".split(' ').map(w).collect();
        assert!(super::stuck(&l) && !super::stuck(&l[..5]));
        assert!(!super::stuck(&super::once(l)));
        // Two bursts of sound with a long pause are two pieces, and a long one is cut.
        let tone = |s: f64| (0..(s * 16000.0) as usize).map(|i| ((i as f32 * 0.2).sin() * 9000.0) as i16).collect::<Vec<_>>();
        let mut s = tone(3.0); s.extend(vec![0i16; 48000]); s.extend(tone(12.0));
        let p = super::pieces(&s, 8.0);
        assert!(p.len() == 3 && p.iter().all(|p| p.1 - p.0 <= 8 * 16000), "{p:?}");
        assert!(h.words.windows(2).all(|w| w[0].start <= w[1].start) && (h.words[4].end - 3.0).abs() < 1e-9);
    }
}
#[cfg(test)]
mod voting {
    #[test]
    fn mixed_speech_is_not_taken_for_english() {
        let v = |l: &[&str]| super::vote(&l.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(v(&["en", "ta", "en"]).as_deref(), Some("ta"));
        assert_eq!(v(&["en", "en", "en"]).as_deref(), Some("en"));
        assert_eq!(v(&["hi", "hi", "en"]).as_deref(), Some("hi"));
        assert_eq!(v(&["fr", "en", "en"]).as_deref(), Some("en"));
        assert_eq!(v(&[]), None);
    }
}
