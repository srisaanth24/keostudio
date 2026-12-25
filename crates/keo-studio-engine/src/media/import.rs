//! The import queue. Reading files and slower preparation run on their own threads, so the app never waits for them.
use super::{analysis, catalogue, changed, details, duplicates, key, proxy, storage};
use crate::{library, settings, tasks, tasks::Ctx, Engine};
use keo_core::{invalid, new_id, KeoError, Result};
use keo_media::probe::Numbered;
use keo_timeline::*;
use parking_lot::{Condvar, Mutex};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options { /// Copy into the project's own media folder instead of using files where they are.
    pub copy: bool, /// Another folder to copy into.
    pub folder: Option<String>, /// Make project folders like the ones on disk.
    pub structure: bool, pub thumbnails: bool, pub waveforms: bool, pub metadata: bool, pub proxies: bool, pub analysis: bool, pub duplicates: bool, /// Join numbered pictures into one clip.
    pub sequences: bool, pub sequence_fps: f64, /// Take only sound from folders.
    pub sound_only: bool, /// The chosen picture stands for the whole numbered set it belongs to.
    pub whole_set: bool }
impl Default for Options { fn default() -> Self { Self { copy: false, folder: None, structure: true, thumbnails: true, waveforms: true, metadata: true, proxies: settings::get("auto_proxies") == json!(true), analysis: false, duplicates: true, sequences: true, sequence_fps: 24.0, sound_only: false, whole_set: false } } }
impl Options { pub fn saved() -> Self { serde_json::from_value(settings::get("import_options")).unwrap_or_default() } }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage { Waiting, Importing, Metadata, Thumbnail, Waveform, Proxy, Analysis, Completed, Failed, Cancelled }
impl Stage { fn over(self) -> bool { matches!(self, Stage::Completed | Stage::Failed | Stage::Cancelled) } }
#[derive(Clone, Serialize)]
pub struct Item {
    pub id: String, pub batch: String, pub name: String, pub path: String, pub state: Stage, pub progress: f64, pub note: String, pub error: String, pub media: Option<String>,
    /// Being worked on right now, rather than waiting for its turn.
    pub active: bool,
    #[serde(skip)] added: bool, #[serde(skip)] project: String, #[serde(skip)] bin: Option<String>, #[serde(skip)] rel: Vec<String>, #[serde(skip)] seq: Option<Numbered>, #[serde(skip)] opts: Arc<Options>, #[serde(skip)] stop: Arc<AtomicBool>,
}
#[derive(Default)]
struct Queue { items: Mutex<Vec<Item>>, wake: Condvar, paused: AtomicBool }
fn q() -> &'static Queue { static Q: OnceLock<Queue> = OnceLock::new(); Q.get_or_init(Queue::default) }

pub fn start(e: &'static Engine) {
    for i in 0..3 { std::thread::Builder::new().name(format!("keo-import-{i}")).spawn(move || front(e)).ok(); }
    std::thread::Builder::new().name("keo-prepare".into()).spawn(move || back(e)).ok();
}
fn with(id: &str, f: impl FnOnce(&mut Item)) { if let Some(i) = q().items.lock().iter_mut().find(|i| i.id == id) { f(i); } }
fn stage(id: &str, s: Stage) { with(id, |i| { i.state = s; i.progress = 0.0; }); }

pub fn list() -> Vec<Item> { q().items.lock().clone() }
pub fn status() -> Value {
    let l = q().items.lock();
    let n = |f: &dyn Fn(&Item) -> bool| l.iter().filter(|i| f(i)).count();
    json!({"total": l.len(), "open": n(&|i| !i.state.over()), "failed": n(&|i| i.state == Stage::Failed), "paused": q().paused.load(Relaxed), "now": l.iter().find(|i| i.active).map(|i| json!({"name": i.name, "state": i.state}))})
}
pub fn pause(on: bool) { q().paused.store(on, Relaxed); q().wake.notify_all(); }
pub fn cancel(id: Option<&str>) { stop(&|i| id.is_none_or(|x| x == i.id)); }
fn stop(f: &dyn Fn(&Item) -> bool) {
    for i in q().items.lock().iter_mut().filter(|i| !i.state.over() && f(i)) { i.stop.store(true, Relaxed); if !i.active { i.state = Stage::Cancelled; } }
    q().wake.notify_all();
}
pub fn retry(id: Option<&str>) {
    for i in q().items.lock().iter_mut().filter(|i| matches!(i.state, Stage::Failed | Stage::Cancelled) && !i.active && id.is_none_or(|x| x == i.id)) { i.stop = Default::default(); i.error.clear(); i.note.clear(); i.progress = 0.0; i.state = if i.added { Stage::Waveform } else { Stage::Waiting }; }
    q().wake.notify_all();
}
/// Forget finished entries. Media and files are untouched.
pub fn clear() { q().items.lock().retain(|i| !matches!(i.state, Stage::Completed | Stage::Cancelled) || i.active); }
/// Another project was opened.
pub fn reset() { stop(&|_| true); pause(false); q().items.lock().retain(|i| i.active); }

/// Take the next item of a kind and mark it as being worked on.
fn next(ready: &dyn Fn(&Item) -> bool) -> Option<Item> {
    if q().paused.load(Relaxed) { return None; }
    q().items.lock().iter_mut().find(|i| !i.active && ready(i)).map(|i| { i.active = true; i.clone() })
}
fn rest() { let mut l = q().items.lock(); q().wake.wait_for(&mut l, Duration::from_millis(400)); }
fn ctx(i: &Item) -> Ctx {
    let (id, stop) = (i.id.clone(), i.stop.clone());
    Ctx::hooked(i.stop.clone(), Arc::new(move |v| { with(&id, |i| i.progress = v.clamp(0.0, 1.0)); while q().paused.load(Relaxed) && !stop.load(Relaxed) { std::thread::sleep(Duration::from_millis(80)); } !stop.load(Relaxed) }))
}
fn guard<R>(f: impl FnOnce() -> Result<R>) -> Result<R> { std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err(KeoError::Invalid("Reading this file stopped unexpectedly".into()))) }
fn finish(id: &str, r: Result<()>) {
    with(id, |i| { i.active = false; match r { Ok(()) => {} Err(KeoError::Cancelled) => i.state = Stage::Cancelled, Err(e) => { i.state = Stage::Failed; i.error = e.to_string(); } } });
    q().wake.notify_all();
}

/// Read files and add them to the project.
fn front(e: &'static Engine) {
    let mut ready: Vec<(Item, MediaAsset)> = vec![];
    let mut since = Instant::now();
    loop {
        let i = next(&|i| i.state == Stage::Waiting);
        // Files are added a few at a time: often enough to watch, seldom enough to stay quick with thousands.
        if !ready.is_empty() && (i.is_none() || ready.len() >= 24 || since.elapsed() > Duration::from_millis(500)) { add(e, std::mem::take(&mut ready)); }
        if ready.is_empty() { since = Instant::now(); }
        let Some(i) = i else { rest(); continue };
        match guard(|| read(e, &i)) {
            Ok(Some(m)) => ready.push((i, m)),
            Ok(None) => finish(&i.id, Ok(())),
            Err(x) => finish(&i.id, Err(x)),
        }
    }
}
fn read(e: &Engine, i: &Item) -> Result<Option<MediaAsset>> {
    let c = ctx(i);
    stage(&i.id, Stage::Importing);
    let p = e.project()?;
    if p.id != i.project { return Err(KeoError::Cancelled); }
    let known = |path: &str| p.media.iter().find(|m| m.path == path || m.origin.as_deref() == Some(path)).map(|m| m.id.clone());
    if let Some(m) = known(&i.path) { with(&i.id, |i| { i.media = Some(m); i.added = true; i.note = "Already in this project".into(); i.state = Stage::Completed; i.progress = 1.0; }); return Ok(None); }
    let mut m = match &i.seq { Some(s) => keo_project::sequence(s, i.opts.sequence_fps)?, None => keo_project::asset(&i.path)? };
    if i.opts.copy {
        let mut to = match &i.opts.folder { Some(f) => PathBuf::from(f), None => storage::home(&e.with(|o| Ok(o.path.clone()))?) };
        if i.opts.structure { for r in &i.rel { to = to.join(keo_core::safe_name(r)); } }
        m = storage::copy(&m, &to, &|v| c.progress(v))?;
    }
    c.check()?;
    stage(&i.id, Stage::Metadata);
    let k = key(&m).ok_or_else(|| KeoError::Media("The file disappeared while it was being read".into()))?;
    if i.opts.metadata { let _ = details(&m, &k); }
    if i.opts.duplicates { if let Some(n) = duplicates::twin(&p, &m, &k, &c) { with(&i.id, |i| i.note = if n == m.name { "The same file is already in this project".into() } else { format!("Same contents as {n}") }); } }
    c.check()?;
    if i.opts.thumbnails && m.is_visual() { stage(&i.id, Stage::Thumbnail); let _ = library::media_thumb(&m, 0.0); }
    c.check()?;
    Ok(Some(m))
}
/// Folder in the project that matches a folder on disk, made when needed.
fn folder(p: &mut Project, base: &Option<String>, rel: &[String]) -> Option<String> {
    let mut at = base.clone().filter(|b| p.bins.iter().any(|x| x.id == *b));
    for r in rel {
        at = Some(match p.bins.iter().find(|b| b.parent == at && b.name == *r) { Some(b) => b.id.clone(), None => { let b = Bin { id: new_id("bin"), name: r.clone(), parent: at }; p.bins.push(b.clone()); b.id } });
    }
    at
}
fn add(e: &Engine, v: Vec<(Item, MediaAsset)>) {
    let Some(first) = v.first() else { return };
    let batch = first.0.batch.clone();
    let (mine, other): (Vec<_>, Vec<_>) = v.into_iter().partition(|x| x.0.batch == batch);
    let n = q().items.lock().iter().filter(|i| i.batch == batch && i.added).count() + mine.len();
    let label = if n == 1 { format!("Import {}", mine[0].1.name) } else { format!("Import {n} files") };
    let project = first_project(&mine);
    let r = e.commit(&label, &format!("import:{batch}"), |p| {
        if p.id != project { return Err(KeoError::Cancelled); }
        let mut q = p.clone();
        let mut twice = vec![];
        let mut c = vec![];
        for (i, m) in &mine {
            if let Some(x) = q.media.iter().find(|x| x.path == m.path) { twice.push((i.id.clone(), x.id.clone())); continue; }
            let mut m = m.clone();
            m.bin = folder(&mut q, &i.bin, if i.opts.structure { &i.rel } else { &[] });
            c.push(EditCommand::AddMedia { asset: Box::new(m) });
        }
        Ok((ops::apply(&q, &c)?.0, twice))
    });
    match r {
        Ok(twice) => for (i, m) in &mine {
            let id = twice.iter().find(|t| t.0 == i.id).map(|t| t.1.clone()).unwrap_or(m.id.clone());
            if i.opts.proxies && crate::wants_proxy(m) { proxy::queued(m); }
            with(&i.id, |i| { i.media = Some(id); i.added = true; i.state = Stage::Waveform; i.progress = 0.0; i.active = false; });
        },
        Err(x) => { let x = x.to_string(); for (i, _) in &mine { finish(&i.id, Err(KeoError::Invalid(x.clone()))); } }
    }
    if let Ok(p) = e.project() { catalogue(&p); }
    changed();
    q().wake.notify_all();
    if !other.is_empty() { add(e, other); }
}
fn first_project(v: &[(Item, MediaAsset)]) -> String { v[0].0.project.clone() }

/// Waveforms, proxies and analysis, one file at a time.
fn back(e: &'static Engine) {
    loop {
        let Some(i) = next(&|i| i.state == Stage::Waveform) else { rest(); continue };
        let r = guard(|| prepare(e, &i));
        if r.is_ok() { with(&i.id, |i| { i.state = Stage::Completed; i.progress = 1.0; }); }
        else if let Some(m) = i.media.as_ref().and_then(|m| e.project().ok()?.media(m).cloned()) { proxy::unqueue(&m.path); }
        finish(&i.id, r);
    }
}
fn prepare(e: &'static Engine, i: &Item) -> Result<()> {
    let c = ctx(i);
    // Undone or removed meanwhile: nothing left to prepare.
    let Some(m) = e.project()?.media(i.media.as_deref().unwrap_or("")).cloned() else { return Ok(()) };
    c.check()?;
    if i.opts.duplicates && i.note.is_empty() {
        // Copies that arrived together are only noticed now. The later one is marked.
        let mut p = (*e.project()?).clone();
        if let Some(n) = p.media.iter().position(|x| x.id == m.id) { p.media.truncate(n); }
        if let Some(n) = key(&m).and_then(|k| duplicates::twin(&p, &m, &k, &c)) { with(&i.id, |i| i.note = if n == m.name { "The same file is already in this project".into() } else { format!("Same contents as {n}") }); }
    }
    if i.opts.waveforms && (m.has_audio || m.kind == MediaKind::Audio) {
        let s = keo_audio::pcm::store();
        let v = keo_audio::pcm::Variant::plain(&m.path);
        s.get(&v);
        while s.get(&v).is_none() && !s.failed(&v) { c.progress(0.5); c.check()?; std::thread::sleep(Duration::from_millis(25)); }
    }
    if i.opts.proxies && crate::wants_proxy(&m) { stage(&i.id, Stage::Proxy); proxy::make(e, &m, &c, &|v| c.progress(v))?; }
    if i.opts.analysis && settings::get("ai_local") == json!(true) { stage(&i.id, Stage::Analysis); analysis::study(&m, &analysis::wanted(), false, &c)?; }
    Ok(())
}

/// Find files, put them in the queue and wait until they are in the project.
pub fn spawn(e: &'static Engine, paths: Vec<String>, bin: Option<String>, place: Option<(i64, Option<String>)>, opts: Option<Options>) -> Value {
    let opts = Arc::new(opts.unwrap_or_else(Options::saved));
    tasks::spawn("import", "Importing", move |c| {
        let project = e.project()?.id.clone();
        let mut found: Vec<(String, Vec<String>)> = vec![];
        for p in &paths {
            let p = Path::new(p);
            if p.extension().is_some_and(|x| x == "keoz") {
                // Another project's archive: unpack it into this project's storage and take its media.
                c.note("Unpacking project archive");
                let into = storage::home(&e.with(|o| Ok(o.path.clone()))?);
                std::fs::create_dir_all(&into)?;
                let q = keo_project::load(&keo_project::archive::unpack(p, &into, &|v| c.progress(v * 0.2))?)?;
                found.extend(q.media.iter().filter(|m| !m.offline).map(|m| (m.path.clone(), vec![q.name.clone()])));
            } else if p.extension().is_some_and(|x| x == "keo") {
                let q = keo_project::load(p)?;
                found.extend(q.media.iter().filter(|m| !m.offline).map(|m| (m.path.clone(), vec![q.name.clone()])));
            } else if opts.whole_set && p.is_file() {
                let near: Vec<String> = std::fs::read_dir(p.parent().unwrap_or(p))?.flatten().map(|e| e.path().to_string_lossy().into_owned()).collect();
                let name = p.to_string_lossy().into_owned();
                let set = keo_media::probe::sequences(&near).0.into_iter().find(|s| (0..s.count).any(|i| keo_media::probe::numbered(&s.pattern, s.first + i) == name));
                match set { Some(s) => found.extend((0..s.count).map(|i| (keo_media::probe::numbered(&s.pattern, s.first + i), vec![]))), None => return invalid("That picture is not part of a numbered set. An image sequence needs at least four files such as shot_001.png, shot_002.png.") }
            } else { walk(p, &[], &mut found, 0, c)?; }
        }
        if opts.sound_only { found.retain(|f| keo_media::probe::audio_name(&f.0)); }
        if found.is_empty() { return invalid("No video, sound or picture files were found there"); }
        let batch = new_id("imp");
        let mut items: Vec<Item> = vec![];
        let mut push = |path: String, rel: Vec<String>, seq: Option<Numbered>| {
            let name = match &seq { Some(s) => format!("{} ({} pictures)", Path::new(&path).file_name().unwrap_or_default().to_string_lossy(), s.count), None => Path::new(&path).file_name().unwrap_or_default().to_string_lossy().into_owned() };
            items.push(Item { id: new_id("item"), batch: batch.clone(), name, path, state: Stage::Waiting, progress: 0.0, note: String::new(), error: String::new(), media: None, active: false, added: false, project: project.clone(), bin: bin.clone(), rel, seq, opts: opts.clone(), stop: Default::default() });
        };
        if opts.sequences {
            let rel: std::collections::HashMap<String, Vec<String>> = found.iter().cloned().collect();
            let (seq, rest) = keo_media::probe::sequences(&found.iter().map(|f| f.0.clone()).collect::<Vec<_>>());
            let single: std::collections::HashSet<String> = rest.into_iter().collect();
            for s in seq { push(s.path.clone(), rel.get(&s.path).cloned().unwrap_or_default(), Some(s)); }
            for (f, r) in found { if single.contains(&f) { push(f, r, None); } }
        } else { for (f, r) in found { push(f, r, None); } }
        let mine: Vec<String> = items.iter().map(|i| i.id.clone()).collect();
        q().items.lock().extend(items);
        q().wake.notify_all();
        let done = loop {
            let l: Vec<Item> = q().items.lock().iter().filter(|i| i.batch == batch).cloned().collect();
            let ready = l.iter().filter(|i| i.added || i.state.over()).count();
            if let Some(i) = l.iter().find(|i| i.active && !i.added) { c.note(&i.name); }
            // Cancelled entries can be cleared from the list while this waits.
            if ready == l.len() { break l; }
            if !c.progress(ready as f64 / mine.len() as f64) { stop(&|i| i.batch == batch); return Err(KeoError::Cancelled); }
            std::thread::sleep(Duration::from_millis(30));
        };
        let media: Vec<String> = done.iter().filter_map(|i| i.media.clone()).collect();
        let errors: Vec<Value> = done.iter().filter(|i| i.state == Stage::Failed && !i.added).map(|i| json!({"file": i.name, "error": i.error})).collect();
        if media.is_empty() { return if errors.is_empty() { Err(KeoError::Cancelled) } else { invalid(format!("Nothing could be imported. {}", errors[0]["error"].as_str().unwrap_or(""))) }; }
        let fresh = done.iter().filter(|i| i.added && i.note != "Already in this project").count();
        let mut clips: Vec<String> = vec![];
        if let Some((start, track)) = place {
            clips = e.commit("Import to timeline", &format!("import:{batch}"), |p| {
                let (mut p, mut at, mut made) = (p.clone(), start, vec![]);
                for id in &media { let (q, o) = ops::apply(&p, &[EditCommand::AddClip { media_id: id.clone(), track_id: track.clone(), start: at, duration: None, source_in: None, mode: PlaceMode::Overwrite }])?; if let Some(c) = o.created.first().and_then(|i| q.seq().clip(i)) { at = c.end(); made.push(c.id.clone()); } p = q; }
                Ok((p, made))
            })?;
        }
        let same = done.iter().filter(|i| i.note.contains("same") || i.note.starts_with("Same")).count();
        Ok(json!({"media": media, "added": fresh, "clips": clips, "errors": errors, "same": same}))
    })
}
fn walk(p: &Path, rel: &[String], out: &mut Vec<(String, Vec<String>)>, depth: u32, c: &Ctx) -> Result<()> {
    c.check()?;
    if !p.is_dir() {
        if keo_media::probe::supported(&p.to_string_lossy()) || depth == 0 { out.push((p.to_string_lossy().into_owned(), rel.to_vec())); }
        return Ok(());
    }
    if depth > 12 { return Ok(()); }
    // Anything hidden, and packages such as a Photos library, are left alone.
    let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if name.ends_with(".app") || name.ends_with(".photoslibrary") || name.ends_with(".fcpbundle") { return Ok(()); }
    let mut v: Vec<PathBuf> = std::fs::read_dir(p)?.flatten().map(|e| e.path()).filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).collect();
    v.sort();
    let rel: Vec<String> = rel.iter().cloned().chain([name]).collect();
    for x in v { let _ = walk(&x, &rel, out, depth + 1, c); }
    c.check()
}
