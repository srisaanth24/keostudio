//! Studying footage on this computer: shots, objects, people, sound and quality. Nothing is sent anywhere and no account is needed.
//! Results are suggestions with a confidence, stored under the file's contents together with the model that made them.
use super::{changed, key};
use crate::{library, settings, tasks, tasks::Ctx, tools, Engine};
use keo_audio::listen::Heard;
use keo_core::{cache_dir, invalid, KeoError, Result};
use keo_media::{analysis::Shot, decode::Reader, identity};
use keo_motion_tracking::{language::{self, Speech, Word}, vision};
use keo_project::store;
use keo_timeline::*;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

pub const KINDS: [&str; 5] = ["scenes", "objects", "audio", "quality", "transcript"];
const OBJECTS: &str = "apple-vision-1";
const AUDIO: &str = "rnnoise-keo-1";
const QUALITY: &str = "keo-quality-1";
const SPEECH: &str = "apple-speech-1";
fn model(kind: &str) -> &'static str { match kind { "scenes" => tools::SHOTS, "objects" => OBJECTS, "audio" => AUDIO, "quality" => QUALITY, _ => SPEECH } }

/// What was recognised at one moment.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Moment { pub t: f64, pub labels: Vec<(String, f32)>, pub faces: u32, pub people: u32, /// Height of the largest face and person, as a share of the picture.
    pub face: f32, pub person: f32, /// Centre and size of the main subject.
    pub subject: Option<[f32; 4]>, pub animals: Vec<String>, /// Middle, darkest and brightest tones, and the share that is lost in black or white.
    pub light: [f32; 5], /// Brightness of the main face.
    pub skin: Option<f32> }
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Seen { moments: Vec<Moment> }
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Quality { /// 0..1 per aspect; what could not be judged is left out.
    pub scores: BTreeMap<String, f32>, pub overall: f32, pub advice: Vec<String> }
#[derive(Debug, Clone, Serialize)]
pub struct Scene { pub start: f64, pub end: f64, pub classes: Vec<(String, f32)>, pub labels: Vec<String>, pub people: u32, pub faces: u32, pub motion: f64, pub shake: f64 }
#[derive(Debug, Clone, Default, Serialize)]
pub struct Summary { /// Recognised things and the share of moments they appear in.
    pub labels: Vec<(String, f32)>, /// people, faces, vehicles, animals, buildings, landscapes, products, objects
    pub seen: BTreeMap<String, f32>, pub classes: Vec<(String, f32)>, pub quality: Option<f32>, pub advice: Vec<String>, pub shots: usize, pub speech: f64, pub music: f64, pub silence: f64, pub clips: u32, pub transcript: bool, pub done: Vec<String> }

const PEOPLE: &str = " people adult child baby teen crowd bride groom bridesmaid singer entertainer ballet_dancer jockey_horse deejay clown ";
const VEHICLES: &str = " vehicle engine_vehicle automobile car sportscar suv jeep limousine convertible formula_one_car van truck semi_truck firetruck ambulance police_car bus motorhome motorcycle scooter bicycle tricycle train train_real streetcar monorail tramway tractor bulldozer backhoe forklift aircraft airplane helicopter boat watercraft sailboat speedboat yacht cruise_ship warship rowboat canoe kayak jetski snowmobile go_kart atv rickshaw rocket drone_machine balloon_hotair ";
const ANIMALS: &str = " animal mammal canine dog feline cat adult_cat kitten bird fish insect reptile horse cow sheep goat pig deer elephant lion tiger bear monkey giraffe zebra rabbit squirrel fox penguin duck swan eagle owl parrot gull dolphin whale shark turtle snake lizard frog butterfly bee spider rodent ungulates kangaroo koala panda camel ";
const BUILDINGS: &str = " building skyscraper house_single apartment domicile cityscape tower belltower clock_tower castle barn lighthouse dome monument stadium storefront bridge windmill hospital museum ruins pyramid gazebo greenhouse hangar igloo shed street ";
const LANDSCAPES: &str = " mountain hill ocean beach shore rocks lake river creek waterfall forest jungle desert canyon glacier volcano island cliff sand_dune rice_field wetland cave coral_reef sunset_sunrise night_sky aurora rainbow snow land water_body blue_sky vineyard grass orchard farm garden park trail ";
const PRODUCTS: &str = " consumer_electronics phone laptop computer computer_monitor computer_keyboard camera headphones watch timepiece shoes sneaker high_heel boot sandal bag purse backpack suitcase bottle wine_bottle jewelry eyeglasses sunglasses cosmetic_tool perfume toy book clothing jacket television speakers_music gamepad mug cup ";
const SPORT: &str = " sport athletics basketball baseball football soccer tennis volleyball hockey golf boxing martial_arts wrestling gymnastics cycling skateboarding surfing skiing snowboarding swimming diving dancing breakdancing running motocross motorsport rock_climbing parachute skydiving kiteboarding windsurfing workout rodeo rugby skating ice_skating rafting trampoline ";
const INSIDE: &str = " interior_room interior_shop bedroom kitchen kitchen_room living_room bathroom bathroom_room dining_room classroom library restaurant bar casino nightclub auditorium theater garage cellar closet museum health_club cubicle conference ";
const OUTSIDE: &str = " outdoor sky blue_sky cloudy land beach shore ocean mountain hill forest street road cityscape snow grass sunset_sunrise night_sky park garden desert lake river field water_body trail sidewalk skyscraper ";
/// True of nearly everything, so they say nothing about a clip.
const VAGUE: &str = " material structure machine conveyance container housewares liquid textile wood_processed wood_natural raw_glass outdoor land sky light daytime mammal animal engine_vehicle optical_equipment consumer_electronics utensil tableware appliance celestial_body adult teen clothing plant vegetation recreation decoration furniture tool frame art ";
fn has(list: &str, w: &str) -> bool { list.contains(&format!(" {w} ")) }
fn category(l: &str) -> &'static str { for (n, v) in [("people", PEOPLE), ("vehicles", VEHICLES), ("animals", ANIMALS), ("buildings", BUILDINGS), ("landscapes", LANDSCAPES), ("products", PRODUCTS)] { if has(v, l) { return n; } } "objects" }
pub fn pretty(l: &str) -> String { l.trim_end_matches("_other").trim_end_matches("_real").trim_end_matches("_single").trim_end_matches("_regular").replace('_', " ") }

/// What this computer can do.
pub fn about() -> Value {
    let lang = settings::get("speech_language").as_str().unwrap_or("en-US").to_string();
    let v = vision::names_objects();
    json!({
        "models": [
            {"id": "auto", "name": "Best available", "available": true},
            {"id": "apple-vision", "name": "Apple Vision", "available": v, "about": if v { "Built into macOS. Recognises about 1,300 kinds of things, faces, people and pets." } else { "Only on Macs." }},
            {"id": "basic", "name": "Measurements only", "available": true, "about": "Shots, movement, light, focus and sound. Works on every computer and does not recognise objects."}],
        "objects": v && settings::get("ai_model") != json!("basic"), "words": language::words_available(), "speech": language::speech(&lang), "speech_language": lang,
        "storage": if v { "Apple's models are part of macOS, so they take no extra space." } else { "KEO Studio's own measurements need no model files." },
    })
}
/// The kinds chosen in Settings.
pub fn wanted() -> Vec<String> { settings::get("ai_kinds").as_array().into_iter().flatten().filter_map(|v| v.as_str()).filter(|k| KINDS.contains(k)).map(str::to_string).collect() }
fn objects_on() -> bool { vision::names_objects() && settings::get("ai_model") != json!("basic") }

pub fn spawn(e: &'static Engine, ids: Vec<String>, kinds: Vec<String>, force: bool) -> Result<Value> {
    if settings::get("ai_local") != json!(true) { return invalid("Local analysis is off. Turn it on in Settings, Media."); }
    if tasks::list().iter().any(|t| t.kind == "analysis" && t.state == "running") { return invalid("Analysis is already running. Wait for it, or cancel it first."); }
    let kinds: Vec<String> = if kinds.is_empty() { wanted() } else { kinds.into_iter().filter(|k| KINDS.contains(&k.as_str())).collect() };
    if kinds.is_empty() { return invalid("Choose at least one kind of analysis in Settings, Media"); }
    if kinds == ["objects"] && !objects_on() { return invalid(if vision::names_objects() { "Object recognition is switched off in Settings, Media" } else { "Recognising objects uses Apple Vision and is not available on this computer" }); }
    let p = e.project()?;
    let mut seen = std::collections::HashSet::new();
    let list: Vec<MediaAsset> = p.media.iter().filter(|m| !m.offline && m.kind != MediaKind::Svg && (ids.is_empty() || ids.contains(&m.id)) && seen.insert(m.path.clone())).cloned().collect();
    if list.is_empty() { return invalid("There is nothing here to analyse"); }
    Ok(tasks::spawn("analysis", if list.len() == 1 { "Analysing on this computer" } else { "Analysing media on this computer" }, move |c| {
        let n = list.len() as f64;
        let mut bad = vec![];
        for (i, m) in list.iter().enumerate() {
            c.check()?;
            c.note(&format!("{} of {}: {}", i + 1, list.len(), m.name));
            let d = c.clone();
            let part = Ctx::hooked(c.stop.clone(), Arc::new(move |v| d.progress((i as f64 + v) / n)));
            match study(m, &kinds, force, &part) { Ok(()) => {} Err(KeoError::Cancelled) => return Err(KeoError::Cancelled), Err(x) => bad.push(format!("{}: {x}", m.name)) }
        }
        if bad.len() == list.len() { return Err(KeoError::Media(bad.remove(0))); }
        Ok(json!({"count": list.len() - bad.len(), "errors": bad}))
    }))
}

/// Do whatever has not been done yet for one file. Stopping keeps finished parts, and object recognition continues where it stopped.
pub fn study(m: &MediaAsset, kinds: &[String], force: bool, c: &Ctx) -> Result<()> {
    let k = key(m).ok_or_else(|| KeoError::Media(format!("{} is missing", m.name)))?;
    let on = |x: &str| kinds.iter().any(|k| k == x);
    let video = m.is_visual() && m.kind != MediaKind::Svg;
    let sound = m.has_audio || m.kind == MediaKind::Audio;
    let mut todo: Vec<&str> = vec![];
    // Later parts build on earlier ones.
    if video && !m.is_still() && (on("scenes") || on("objects") || on("quality")) { todo.push("scenes"); }
    if sound && (on("audio") || on("quality") || on("transcript")) { todo.push("audio"); }
    if video && (on("objects") || on("quality")) { todo.push("objects"); }
    if on("quality") { todo.push("quality"); }
    if sound && on("transcript") { todo.push("transcript"); }
    if force { store().forget_facts(&k, &todo.iter().copied().chain(["objects.part"]).collect::<Vec<_>>())?; forget(&k); }
    todo.retain(|t| store().fact::<Value>(&k, t, model(t)).is_none());
    let n = todo.len() as f64;
    for (i, t) in todo.iter().enumerate() {
        let d = c.clone();
        let c = Ctx::hooked(c.stop.clone(), Arc::new(move |v| d.progress((i as f64 + v) / n)));
        match *t {
            "scenes" => { tools::analysis(m, &c, 0.0, 1.0)?; }
            "audio" => { let h = hear(m, &k, &c)?; store().set_fact(&k, t, AUDIO, &h)?; }
            "objects" => { let s = look(m, &k, &c)?; store().set_fact(&k, t, OBJECTS, &s)?; store().forget_facts(&k, &["objects.part"])?; }
            "quality" => { let q = judge(m, &k, &c)?; store().set_fact(&k, t, QUALITY, &q)?; }
            _ => { let w = write_down(m, &k, &c)?; store().set_fact(&k, t, SPEECH, &w)?; }
        }
        forget(&k);
        changed();
        c.check()?;
    }
    Ok(())
}
pub fn shots(k: &str) -> Vec<Shot> { store().fact::<keo_media::analysis::Analysis>(k, "scenes", tools::SHOTS).map(|a| a.shots).unwrap_or_default() }
pub fn heard(k: &str) -> Option<Heard> { store().fact(k, "audio", AUDIO) }
pub fn moments(k: &str) -> Vec<Moment> { store().fact::<Seen>(k, "objects", OBJECTS).map(|s| s.moments).unwrap_or_default() }
pub fn words(k: &str) -> Vec<Word> { store().fact(k, "transcript", SPEECH).unwrap_or_default() }

/// Whether a file is a short sound effect: a few seconds of sound without a voice. Speech recognition "hears" words in whooshes.
/// Longer files are never judged here, because a voice over music measures as music.
pub fn effect(m: &MediaAsset, k: &str, c: &Ctx) -> Result<bool> {
    Ok(m.kind == MediaKind::Audio && m.duration > 0.0 && m.duration <= 8.0 && voiceless(m, k, c)?)
}
/// Whether no voice on its own was found in a file. A voice over music counts as music, so this alone does not prove silence.
pub fn voiceless(m: &MediaAsset, k: &str, c: &Ctx) -> Result<bool> {
    let h = match heard(k) { Some(h) => h, None => { let h = hear(m, k, c)?; store().set_fact(k, "audio", AUDIO, &h)?; h } };
    Ok(h.speech.is_empty())
}
fn hear(m: &MediaAsset, k: &str, c: &Ctx) -> Result<Heard> {
    let pcm = c.heavy(|| keo_audio::pcm::store().wait(&keo_audio::pcm::Variant::plain(&m.path)))?;
    let one = super::details(m, k).ok().and_then(|d| d["audio"][0]["channels"].as_u64()) == Some(1);
    keo_audio::listen::listen(&pcm, if one { std::f32::consts::SQRT_2 } else { 1.0 }, &|v| c.progress(v))
}
/// Moments worth looking at: the middle of short shots, every few seconds of long ones.
fn times(m: &MediaAsset, s: &[Shot]) -> Vec<f64> {
    if m.is_still() { return vec![0.0]; }
    let mut v: Vec<f64> = if s.is_empty() { vec![m.duration / 2.0] } else { s.iter().flat_map(|s| { let d = s.end - s.start; let n = (d / 4.0).ceil().clamp(1.0, 400.0) as usize; (0..n).map(move |i| s.start + d * (i as f64 + 0.5) / n as f64) }).collect() };
    let step = (v.len() as f64 / 240.0).ceil().max(1.0) as usize;
    if step > 1 { v = v.into_iter().step_by(step).collect(); }
    v
}
/// A frame at up to 640 pixels, straight from the file.
fn frame(m: &MediaAsset, t: f64) -> Result<(Vec<u8>, u32, u32)> {
    let s = library::source(m);
    let k = (640.0 / m.width.max(m.height).max(1) as f64).min(1.0);
    let (w, h) = (((m.width as f64 * k) as u32).max(32) & !1, ((m.height as f64 * k) as u32).max(32) & !1);
    let f = Reader::open(&s, if m.is_still() { 0 } else { ((t * m.fps) as i64).clamp(0, s.last_frame()) }, w, h, "rgba", 1)?.next().ok_or_else(|| KeoError::Media("There is no picture at that time".into()))?.1;
    Ok((f.data, w, h))
}
fn luma(p: &[u8]) -> f32 { (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0 }
fn look(m: &MediaAsset, k: &str, c: &Ctx) -> Result<Seen> {
    // Continue where a cancelled run stopped.
    let mut out: Seen = store().fact(k, "objects.part", OBJECTS).unwrap_or_default();
    let all = times(m, &shots(k));
    let n = all.len();
    let slow = match settings::get("ai_priority").as_str() { Some("low") => 1.5, Some("high") => 0.0, _ => 0.25 };
    let see = objects_on();
    for (i, t) in all.into_iter().enumerate() {
        if out.moments.iter().any(|m| (m.t - t).abs() < 1e-6) { continue; }
        if !c.progress(i as f64 / n as f64) { store().set_fact(k, "objects.part", OBJECTS, &out)?; return Err(KeoError::Cancelled); }
        let began = Instant::now();
        let r = c.heavy(|| -> Result<Moment> {
            let (d, w, h) = frame(m, t)?;
            let mut l: Vec<f32> = d.chunks_exact(4 * 7).map(luma).collect();
            let q = l.len().max(1) as f32;
            let lost = [l.iter().filter(|v| **v < 0.02).count() as f32 / q, l.iter().filter(|v| **v > 0.985).count() as f32 / q];
            l.sort_by(f32::total_cmp);
            let at = |k: f32| l[((l.len() - 1) as f32 * k) as usize];
            let mut o = Moment { t, light: [at(0.5), at(0.05), at(0.95), lost[0], lost[1]], ..Default::default() };
            if see {
                let v = vision::recognise(&d, w, h)?;
                o.labels = v.labels.into_iter().take(24).collect();
                o.faces = v.faces.len() as u32; o.people = (v.people.len() as u32).max(o.faces);
                let big = |l: &[vision::Face]| l.iter().copied().max_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)));
                (o.face, o.person) = (big(&v.faces).map(|f| f.h as f32).unwrap_or(0.0), big(&v.people).map(|f| f.h as f32).unwrap_or(0.0));
                o.subject = big(&v.faces).or(big(&v.people)).or(v.animals.first().map(|a| a.1)).map(|f| [f.x as f32, f.y as f32, f.w as f32, f.h as f32]);
                o.skin = big(&v.faces).map(|f| { let (x0, x1, y0, y1) = (((f.x - f.w / 4.0) * w as f64).max(0.0) as usize, ((f.x + f.w / 4.0) * w as f64).min(w as f64) as usize, ((f.y - f.h / 4.0) * h as f64).max(0.0) as usize, ((f.y + f.h / 4.0) * h as f64).min(h as f64) as usize); let (mut s, mut n) = (0.0, 0.0f32); for y in y0..y1 { for x in x0..x1 { let i = (y * w as usize + x) * 4; s += luma(&d[i..i + 4]); n += 1.0; } } s / n.max(1.0) });
                o.animals = v.animals.into_iter().map(|a| a.0).collect(); o.animals.sort(); o.animals.dedup();
            }
            Ok(o)
        });
        match r { Ok(o) => out.moments.push(o), Err(KeoError::Cancelled) => { store().set_fact(k, "objects.part", OBJECTS, &out)?; return Err(KeoError::Cancelled); } Err(e) if n == 1 => return Err(e), Err(_) => {} }
        if i % 12 == 11 { store().set_fact(k, "objects.part", OBJECTS, &out)?; }
        let rest = began.elapsed().mul_f64(slow);
        let until = Instant::now() + rest;
        while Instant::now() < until && !c.stopped() { std::thread::sleep(Duration::from_millis(20).min(rest)); }
    }
    out.moments.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(out)
}

fn mean(v: impl Iterator<Item = f32>) -> Option<f32> { let v: Vec<f32> = v.collect(); (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32) }
fn clock(t: f64) -> String { format!("{}:{:02}", t as i64 / 60, t as i64 % 60) }
fn judge(m: &MediaAsset, k: &str, c: &Ctx) -> Result<Quality> {
    let (sh, mo, he) = (shots(k), moments(k), heard(k));
    let mut q = Quality::default();
    let mut put = |n: &str, v: Option<f32>| if let Some(v) = v { q.scores.insert(n.into(), (v.clamp(0.0, 1.0) * 100.0).round() / 100.0); };
    let mut advice = vec![];
    if m.is_visual() {
        let secs: f64 = sh.iter().map(|s| s.end - s.start).sum::<f64>().max(0.01);
        if !sh.is_empty() {
            put("stability", Some(1.0 - (sh.iter().map(|s| s.shake * (s.end - s.start)).sum::<f64>() / secs) as f32));
            let bad: Vec<&Shot> = sh.iter().filter(|s| s.shake > 0.5).collect();
            if !bad.is_empty() { advice.push(if sh.len() == 1 { "The camera is shaky. A steadier take may work better.".into() } else { format!("Shaky in {} of {} shots, first at {}", bad.len(), sh.len(), clock(bad[0].start)) }); }
        }
        // Focus is judged at full detail, on up to 24 moments.
        let step = (mo.len() / 24).max(1);
        let list: Vec<&Moment> = mo.iter().step_by(step).collect();
        let mut sharp: Vec<(f64, f32)> = vec![];
        for (i, x) in list.iter().enumerate() { if !c.progress(i as f64 / list.len() as f64) { return Err(KeoError::Cancelled); } if let Some(f) = c.heavy(|| Ok(identity::focus(&library::source(m), x.t)))? { sharp.push((x.t, f as f32)); } }
        put("focus", mean(sharp.iter().map(|x| x.1)));
        if let Some(x) = sharp.iter().filter(|x| x.1 < 0.22).min_by(|a, b| a.1.total_cmp(&b.1)) { advice.push(if m.is_still() { "This picture looks soft".into() } else { format!("Looks soft around {}", clock(x.0)) }); }
        if !m.is_still() && !sharp.is_empty() {
            let blur = |t: f64, f: f32| sh.iter().find(|s| t >= s.start && t <= s.end).map(|s| (s.motion as f32 * 2.0).min(1.0) * (1.0 - f / 0.5).clamp(0.0, 1.0)).unwrap_or(0.0);
            put("motion_blur", mean(sharp.iter().map(|(t, f)| 1.0 - blur(*t, *f))));
        }
        let expose = |x: &Moment| 1.0 - ((x.light[0] - 0.42).abs() - 0.18).max(0.0) * 2.6 - (x.light[3] - 0.12).max(0.0) * 1.5 - (x.light[4] - 0.03).max(0.0) * 4.0;
        put("exposure", mean(mo.iter().map(expose).map(|v| v.max(0.0))));
        let (dark, bright) = (mo.iter().filter(|x| x.light[0] < 0.12).count(), mo.iter().filter(|x| x.light[4] > 0.1 || x.light[0] > 0.85).count());
        if dark * 3 > mo.len() { advice.push("Much of this is very dark. Raise exposure or shadows in Colour.".into()); }
        if bright * 3 > mo.len() { advice.push("Bright areas are burnt out and cannot be fully recovered".into()); }
        put("lighting", mean(mo.iter().map(|x| { let range = ((x.light[2] - x.light[1]) / 0.55).min(1.0); match x.skin { Some(s) => (range + (1.0 - ((s - 0.52).abs() - 0.2).max(0.0) * 3.5).max(0.0)) / 2.0, None => range } })));
        put("composition", mean(mo.iter().filter_map(|x| x.subject).map(|[x, y, w, h]| {
            let near = [1.0 / 3.0, 0.5, 2.0 / 3.0].iter().map(|t: &f32| (x - t).abs()).fold(1.0, f32::min);
            let cut = [x - w / 2.0, y - h / 2.0, 1.0 - x - w / 2.0].iter().filter(|e| **e < 0.005).count() as f32;
            1.0 - near * 2.2 - cut * 0.25
        }).map(|v| v.max(0.0))));
        put("subject_visibility", mean(mo.iter().filter(|x| x.subject.is_some()).map(|x| ((x.face / 0.14).max(x.person / 0.5)).min(1.0).max(0.25))));
    }
    if let Some(h) = he.filter(|h| h.level_db > -90.0) {
        let talk: f64 = h.speech.iter().map(|r| r.1 - r.0).sum();
        if talk > 1.0 {
            let gap = h.level_db - h.floor_db;
            put("audio_clarity", Some((((gap - 8.0) / 26.0).clamp(0.0, 1.0) - (h.clips as f64 / talk).min(0.5)) as f32));
            if gap < 16.0 { advice.push("Background noise is close to the voice. Try Noise reduction or Voice isolation.".into()); }
        }
        if h.clips > 0 { advice.push(format!("The sound is distorted by being too loud {}, first at {}", if h.clips == 1 { "once".into() } else { format!("{} times", h.clips) }, clock(h.clipped.first().copied().unwrap_or(0.0)))); }
        if h.level_db < -36.0 { advice.push("The recording is very quiet".into()); }
    }
    q.overall = if q.scores.is_empty() { 0.0 } else { q.scores.values().sum::<f32>() / q.scores.len() as f32 };
    q.advice = advice;
    Ok(q)
}

/// Speech to text with macOS's on-device recogniser, in short pieces cut at pauses.
fn write_down(m: &MediaAsset, k: &str, c: &Ctx) -> Result<Vec<Word>> {
    let lang = settings::get("speech_language").as_str().unwrap_or("en-US").to_string();
    match language::speech(&lang) {
        Speech::Ready => {}
        Speech::Ask => return invalid("Allow speech recognition first, in the Speech section of AI Analysis"),
        Speech::Denied => return invalid("Speech recognition is off for KEO Studio in System Settings, Privacy & Security"),
        Speech::Unavailable => return invalid("On-device speech recognition is not available for this language on this computer"),
    }
    let talk = heard(k).map(|h| h.speech).unwrap_or_default();
    let pcm = keo_audio::pcm::store().wait(&keo_audio::pcm::Variant::plain(&m.path))?;
    let mut parts: Vec<(f64, f64)> = vec![];
    for (a, b) in talk { let (mut a, b) = ((a - 0.3).max(0.0), b + 0.3); while b - a > 50.0 { parts.push((a, a + 45.0)); a += 45.0; } match parts.last_mut() { Some(l) if a - l.1 < 1.0 && b - l.0 < 45.0 => l.1 = b, _ => parts.push((a, b)) } }
    let mut out = vec![];
    let dir = cache_dir("speech");
    for (i, (a, b)) in parts.iter().enumerate() {
        if !c.progress(i as f64 / parts.len() as f64) { return Err(KeoError::Cancelled); }
        let f = dir.join(format!("{}.wav", keo_core::new_id("say")));
        let n = ((b - a) * 16000.0) as usize;
        let mut w = b"RIFF".to_vec();
        w.extend((36 + n as u32 * 2).to_le_bytes()); w.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0"); w.extend(16000u32.to_le_bytes()); w.extend(32000u32.to_le_bytes()); w.extend(b"\x02\0\x10\0data"); w.extend((n as u32 * 2).to_le_bytes());
        let from = (a * 48000.0) as i64;
        for i in 0..n as i64 { let v: f32 = (0..3).map(|j| { let x = pcm.at(from + i * 3 + j); (x[0] + x[1]) / 2.0 }).sum::<f32>() / 3.0; w.extend(((v * 32767.0) as i16).to_le_bytes()); }
        std::fs::write(&f, w)?;
        let r = language::transcribe(&f, &lang, &|| !c.stopped());
        let _ = std::fs::remove_file(&f);
        out.extend(r?.into_iter().map(|w| Word { start: w.start + a, end: w.end + a, ..w }));
    }
    Ok(out)
}
/// Words grouped into readable lines.
pub fn lines(w: &[Word]) -> Vec<(f64, f64, String)> {
    let mut out: Vec<(f64, f64, String, usize)> = vec![];
    for x in w { match out.last_mut() { Some(l) if x.start - l.1 < 0.8 && l.3 < 12 && !l.2.ends_with(['.', '?', '!']) => { l.1 = x.end; l.2 += " "; l.2 += &x.text; l.3 += 1; } _ => out.push((x.start, x.end, x.text.clone(), 1)) } }
    out.into_iter().map(|l| (l.0, l.1, l.2)).collect()
}

fn overlap(v: &[(f64, f64)], a: f64, b: f64) -> f64 { v.iter().map(|r| (r.1.min(b) - r.0.max(a)).max(0.0)).sum() }
/// What kind of footage each shot looks like.
fn scenes(m: &MediaAsset, sh: &[Shot], mo: &[Moment], he: Option<&Heard>, see: bool) -> Vec<Scene> {
    let whole;
    let sh = if sh.is_empty() { whole = [Shot { start: 0.0, end: m.duration, motion: 0.0, brightness: 0.0, saturation: 0.0, sharpness: 0.0, faces: 0, shake: 0.0, travel: 0.0, crushed: 0.0, blown: 0.0, peak: 0.0 }]; &whole[..] } else { sh };
    sh.iter().enumerate().map(|(i, s)| {
        let v: Vec<&Moment> = mo.iter().filter(|x| m.is_still() || (x.t >= s.start - 0.01 && x.t <= s.end + 0.01)).collect();
        let n = v.len().max(1) as f32;
        let any = |list: &str| v.iter().map(|x| x.labels.iter().filter(|l| has(list, &l.0)).map(|l| l.1).fold(0.0, f32::max)).sum::<f32>() / n;
        let (faces, people) = (v.iter().map(|x| x.faces).max().unwrap_or(0), v.iter().map(|x| x.people).max().unwrap_or(0));
        let (face, person) = (mean(v.iter().map(|x| x.face)).unwrap_or(0.0), mean(v.iter().map(|x| x.person)).unwrap_or(0.0));
        let dur = (s.end - s.start).max(0.01);
        let talk = he.map(|h| (overlap(&h.speech, s.start, s.end) / dur) as f32);
        let mut c: Vec<(&str, f32)> = vec![];
        if see && !v.is_empty() {
            let (inn, out) = (any(INSIDE), any(OUTSIDE));
            if inn > 0.25 && inn > out { c.push(("indoor", inn)); } else if out > 0.3 { c.push(("outdoor", out)); }
            let land = any(LANDSCAPES);
            let prod = any(PRODUCTS);
            if face > 0.33 { c.push(("close_up", (face / 0.5).min(1.0))); }
            else if (people > 0 && person < 0.35) || (people == 0 && land > 0.4) { c.push(("wide", if people > 0 { 1.0 - person } else { land })); }
            if land > 0.45 && person < 0.3 { c.push(("landscape", land)); }
            if people == 0 && any(BUILDINGS).max(land) > 0.45 && !m.is_still() && dur > 1.5 { c.push(("establishing", any(BUILDINGS).max(land) * if i == 0 { 1.0 } else { 0.8 })); }
            if prod > 0.5 && people == 0 && land < 0.3 { c.push(("product", prod)); }
            if faces > 0 && talk.unwrap_or(0.0) > 0.4 {
                c.push(("talking", talk.unwrap_or(0.0)));
                if dur > 4.0 && s.travel < 0.04 && s.motion < 0.2 && people <= 2 && face > 0.08 { c.push(("interview", (talk.unwrap_or(0.0) * 0.9).min(0.9))); }
            }
            let sport = any(SPORT);
            if !m.is_still() && (sport > 0.4 || s.motion > 0.5) { c.push(("action", sport.max(s.motion as f32))); }
        } else if !m.is_still() && s.motion > 0.5 { c.push(("action", s.motion as f32)); }
        if !m.is_still() && m.kind == MediaKind::Video && dur > 0.5 {
            if s.travel > 0.03 || s.shake > 0.45 { c.push(("camera_movement", ((s.travel * 12.0).max(s.shake) as f32).min(1.0))); } else { c.push(("static", (1.0 - (s.travel * 12.0).max(s.shake)) as f32)); }
            if talk.unwrap_or(0.0) < 0.1 && !c.iter().any(|x| x.0 == "talking") && (faces == 0 || talk.is_some()) { c.push(("b_roll", 0.6 + 0.3 * (1.0 - face.min(1.0)))); }
        }
        c.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut l: HashMap<&str, f32> = HashMap::new();
        for x in &v { for (n, p) in &x.labels { if !has(VAGUE, n) { *l.entry(n).or_default() += p / n_of(&v); } } }
        let mut l: Vec<_> = l.into_iter().collect();
        l.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        Scene { start: s.start, end: s.end, classes: c.into_iter().map(|(n, v)| (n.to_string(), (v * 100.0).round() / 100.0)).collect(), labels: l.into_iter().take(6).map(|x| pretty(x.0)).collect(), people, faces, motion: s.motion, shake: s.shake }
    }).collect()
}
/// Shots of a file with what they look like.
pub fn scenes_of(m: &MediaAsset, k: &str) -> Vec<Scene> { let mo = moments(k); scenes(m, &shots(k), &mo, heard(k).as_ref(), !mo.is_empty()) }
fn n_of(v: &[&Moment]) -> f32 { v.len().max(1) as f32 }

fn cached() -> &'static Mutex<HashMap<String, Arc<Summary>>> { static M: OnceLock<Mutex<HashMap<String, Arc<Summary>>>> = OnceLock::new(); M.get_or_init(Default::default) }
fn forget(k: &str) { cached().lock().remove(k); }
/// The short version used by the browser, smart collections, search and tags.
pub fn summary(k: &str) -> Option<Arc<Summary>> {
    if let Some(s) = cached().lock().get(k) { return Some(s.clone()); }
    let facts = store().facts(k).ok()?;
    let done: Vec<String> = facts.iter().filter(|f| KINDS.contains(&f.0.as_str()) && model(&f.0) == f.1).map(|f| f.0.clone()).collect();
    let mut s = Summary { done, ..Default::default() };
    if !s.done.is_empty() {
        let (sh, mo, he) = (shots(k), moments(k), heard(k));
        let n = mo.len().max(1) as f32;
        let mut l: HashMap<String, f32> = HashMap::new();
        for x in &mo {
            let mut here: BTreeMap<&str, f32> = BTreeMap::new();
            for (w, p) in &x.labels { *l.entry(w.clone()).or_default() += 1.0 / n; let c = here.entry(category(w)).or_default(); if !(has(VAGUE, w) && category(w) == "objects") { *c = c.max(*p); } }
            if x.people > 0 { here.insert("people", 1.0); } if x.faces > 0 { here.insert("faces", 1.0); } if !x.animals.is_empty() { here.insert("animals", 1.0); for a in &x.animals { if !x.labels.iter().any(|l| l.0 == *a) { *l.entry(a.clone()).or_default() += 1.0 / n; } } }
            for (c, p) in here { if p > 0.0 { let e = s.seen.entry(c.into()).or_default(); *e = e.max(p); } }
        }
        let mut l: Vec<(String, f32)> = l.into_iter().map(|(w, v)| (w, (v * 100.0).round() / 100.0)).collect();
        l.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        s.labels = l;
        // Length and stillness are only known through shots, so stills are recognised by having none.
        let m: MediaAsset = serde_json::from_value(json!({"id": "", "name": "", "path": "", "kind": if sh.is_empty() { "image" } else { "video" }, "duration": sh.last().map(|s| s.end).unwrap_or(0.0)})).ok()?;
        let mut c: HashMap<String, (f64, f64)> = HashMap::new();
        if !(sh.is_empty() && mo.is_empty()) {
            let list = scenes(&m, &sh, &mo, he.as_ref(), !mo.is_empty());
            let total: f64 = list.iter().map(|x| (x.end - x.start).max(0.01)).sum();
            for x in &list { for (n, v) in &x.classes { let e = c.entry(n.clone()).or_default(); let d = (x.end - x.start).max(0.01) / total; e.0 += d; e.1 += d * *v as f64; } }
        }
        let mut c: Vec<(String, f32)> = c.into_iter().filter(|x| x.1 .0 > 0.2).map(|(n, (_, v))| (n, (v * 100.0).round() as f32 / 100.0)).collect();
        c.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        s.classes = c;
        s.shots = sh.len();
        if let Some(h) = he { let sum = |v: &[(f64, f64)]| v.iter().map(|r| r.1 - r.0).sum(); s.speech = sum(&h.speech); s.music = sum(&h.music); s.silence = sum(&h.silence); s.clips = h.clips; }
        if let Some(q) = store().fact::<Quality>(k, "quality", QUALITY) { s.quality = Some(q.overall); s.advice = q.advice; }
        s.transcript = s.done.iter().any(|d| d == "transcript");
    }
    let s = Arc::new(s);
    cached().lock().insert(k.into(), s.clone());
    Some(s)
}
impl Summary {
    /// Whether something was seen: a category, a class or a label.
    pub fn contains(&self, w: &str) -> bool {
        let w = w.trim().to_lowercase().replace(' ', "_");
        let one = w.trim_end_matches('s');
        self.seen.get(&w).is_some_and(|p| *p > 0.3) || self.classes.iter().any(|c| c.0 == w) || self.labels.iter().any(|l| l.0 == w || l.0 == one)
            || (matches!(w.as_str(), "speech" | "talking") && self.speech > 1.0) || (w == "music" && self.music > 2.0)
    }
    /// Tags worth adding: what is clearly there, in plain words.
    pub fn tags(&self) -> Vec<String> {
        let mut v: Vec<String> = self.seen.iter().filter(|c| c.0 == "people" && *c.1 > 0.5).map(|_| "people".to_string()).collect();
        v.extend(self.labels.iter().filter(|l| l.1 >= 0.25 && !has(VAGUE, &l.0) && category(&l.0) != "people").take(5).map(|l| pretty(&l.0)));
        v.extend(self.classes.iter().filter(|c| c.1 >= 0.5 && matches!(c.0.as_str(), "indoor" | "outdoor" | "talking" | "interview" | "close_up" | "landscape" | "product")).map(|c| pretty(&c.0)));
        if self.music > self.speech.max(5.0) { v.push("music".into()); }
        let mut seen = std::collections::HashSet::new();
        v.retain(|x| seen.insert(x.clone()));
        v
    }
}
/// Everything known about one file, for the analysis panel.
pub fn report(m: &MediaAsset, k: &str) -> Result<Value> {
    let (sh, mo, he) = (shots(k), moments(k), heard(k));
    let facts = store().facts(k)?;
    let list = if sh.is_empty() && mo.is_empty() { vec![] } else { scenes(m, &sh, &mo, he.as_ref(), objects_on() && !mo.is_empty()) };
    // When each thing is on screen, so choosing one can jump there.
    let mut when: BTreeMap<String, Vec<(f64, f32)>> = BTreeMap::new();
    for x in &mo {
        for (w, p) in x.labels.iter().filter(|l| !has(VAGUE, &l.0)) { when.entry(w.clone()).or_default().push((x.t, *p)); }
        if x.faces > 0 { when.entry("faces".into()).or_default().push((x.t, 1.0)); }
        if x.people > 0 { when.entry("people".into()).or_default().push((x.t, 1.0)); }
    }
    let mut objects: Vec<Value> = when.into_iter().map(|(w, v)| json!({"name": pretty(&w), "group": if w == "faces" { "faces" } else { category(&w) }, "count": v.len(), "confidence": v.iter().map(|x| x.1).fold(0.0, f32::max), "times": v.iter().map(|x| x.0).take(60).collect::<Vec<_>>()})).collect();
    objects.sort_by_key(|o| std::cmp::Reverse(o["count"].as_u64()));
    Ok(json!({
        "about": summary(k), "scenes": list, "objects": objects, "audio": he, "quality": store().fact::<Quality>(k, "quality", QUALITY), "transcript": lines(&words(k)), "partial": facts.iter().any(|f| f.0 == "objects.part"),
        "facts": facts.iter().filter(|f| KINDS.contains(&f.0.as_str())).map(|f| json!({"kind": f.0, "model": f.1, "created_at": f.2, "current": model(&f.0) == f.1})).collect::<Vec<_>>(),
    }))
}
