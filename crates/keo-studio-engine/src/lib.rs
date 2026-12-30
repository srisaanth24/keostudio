//! KEO Studio's engine: one open project, its history, preview and background work.
//! The desktop shell calls [`dispatch`] and [`blob`]; it holds no editing logic itself.
#![recursion_limit = "256"]
mod assistant;
mod custom;
mod photo3d;
/// Whether a path is an existing media file, for the window to hand to another app.
pub fn is_media(path: &str) -> bool { let p = std::path::Path::new(path); p.is_absolute() && p.is_file() && keo_media::probe::supported(path) }
pub mod library;
pub mod mcp;
pub mod media;
mod record;
mod settings;
mod tasks;
pub mod tools;
pub mod transcript;
mod translate;
mod view;

use keo_core::{invalid, new_id, projects_dir, KeoError, Rational, Result};
use keo_project::{store, store::AiRecord, History};
use keo_templates::{library as templates, Footage, Request};
use keo_timeline::*;
use parking_lot::Mutex;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use view::view;

pub struct Draft { base: Arc<Project>, project: Arc<Project>, summary: String, changes: Vec<String>, after: bool, record: AiRecord }
struct Open { project: Arc<Project>, path: PathBuf, history: History, saved: u64, autosaved: u64, draft: Option<Draft>, ai: bool, bumps: u64 }
impl Open { fn revision(&self) -> u64 { self.history.revision + self.bumps } }
#[derive(Default)]
pub struct Engine { open: Mutex<Option<Open>>, clipboard: Mutex<Vec<PastedClip>>, plugins: Mutex<Vec<keo_plugin::Plugin>>, audition: Mutex<Option<keo_audio::player::Player>>, demo: Mutex<Option<String>>, /// The project the window drew last and its number, so that the next answer only carries what changed.
    sent: Mutex<(u64, Option<Arc<Project>>)> }
thread_local! { /// The number of the project the window has, while one of its requests runs.
    static HAVE: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) }; }

/// Tests that use the shared engine take turns, or one finds the other's project open.
#[cfg(test)]
pub(crate) static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn engine() -> &'static Engine {
    static E: OnceLock<Engine> = OnceLock::new();
    static START: std::sync::Once = std::sync::Once::new();
    let e = E.get_or_init(Engine::default);
    START.call_once(|| {
        settings::apply();
        mcp::apply();
        media::import::start(e);
        media::watch(e);
        view().with(|w| { w.quality = settings::get("quality").as_u64().unwrap_or(0) as u32; w.proxies = settings::get("proxies") == json!(true); w.volume = settings::get("volume").as_f64().unwrap_or(1.0) as f32; });
        std::thread::spawn(|| { let l = keo_plugin::load(&keo_render::check_shader); *engine().plugins.lock() = l; });
        std::thread::Builder::new().name("keo-autosave".into()).spawn(|| loop {
            std::thread::sleep(Duration::from_secs(settings::get("autosave").as_u64().unwrap_or(30).clamp(5, 600)));
            engine().autosave();
            media::storage::trim(engine());
        }).ok();
    });
    e
}
fn arg<T: DeserializeOwned>(a: &Value, k: &str) -> Result<T> { serde_json::from_value(a[k].clone()).map_err(|e| KeoError::Invalid(format!("{k}: {e}"))) }
fn text<'a>(a: &'a Value, k: &str) -> Result<&'a str> { a[k].as_str().ok_or_else(|| KeoError::Invalid(format!("{k} is missing"))) }
fn ids(a: &Value, k: &str) -> Vec<String> { serde_json::from_value(a[k].clone()).unwrap_or_default() }
fn generated(name: &str, ext: &str) -> Result<PathBuf> { made("Generated Media", name, ext) }
/// A free file name in one of KEO Studio's own folders.
fn made(folder: &str, name: &str, ext: &str) -> Result<PathBuf> {
    let own = if folder == "Exports" { settings::get("export_folder").as_str().filter(|s| !s.is_empty()).map(PathBuf::from) } else { None };
    let d = own.unwrap_or_else(|| projects_dir().join(folder));
    std::fs::create_dir_all(&d)?;
    let n = keo_core::safe_name(name);
    let n = if n.is_empty() { "Clip".into() } else { n.chars().take(48).collect::<String>() };
    // Files still in the queue do not exist yet, but their names are taken.
    let waiting: Vec<PathBuf> = keo_export::queue().list().into_iter().map(|j| j.options.path.into()).collect();
    Ok((1..).map(|i| d.join(if i == 1 { format!("{n}.{ext}") } else { format!("{n} {i}.{ext}") })).find(|p| !p.exists() && !waiting.iter().any(|w| w == p)).unwrap())
}

impl Engine {
    fn with<R>(&self, f: impl FnOnce(&mut Open) -> Result<R>) -> Result<R> { f(self.open.lock().as_mut().ok_or_else(|| KeoError::Invalid("Open a project first".into()))?) }
    fn project(&self) -> Result<Arc<Project>> { self.with(|o| Ok(o.project.clone())) }
    /// Every change to the user's project passes through here and can be undone.
    fn commit<R>(&self, label: &str, key: &str, f: impl FnOnce(&Project) -> Result<(Project, R)>) -> Result<R> {
        self.end_demo();
        self.with(|o| {
            if o.draft.is_some() { return invalid("Accept or reject the AI draft before editing"); }
            if o.ai { return invalid("The AI is working on this timeline. Stop it to edit by hand."); }
            let before = o.project.clone();
            let (p, r) = f(&before)?;
            if p != *before {
                let after = Arc::new(p);
                o.history.push(label, key, before, after.clone());
                o.project = after;
                o.show();
            }
            Ok(r)
        })
    }
    /// Record something that is true at every point in history, such as a finished proxy.
    fn everywhere(&self, f: &dyn Fn(&mut Project)) {
        let _ = self.with(|o| { f(Arc::make_mut(&mut o.project)); o.history.patch(f); if let Some(d) = &mut o.draft { f(Arc::make_mut(&mut d.project)); f(Arc::make_mut(&mut d.base)); } o.bumps += 1; /* u64::MAX means never saved, and has to stay that way. */ o.saved = o.saved.saturating_add(1); o.autosaved += 1; o.show(); Ok(()) });
    }
    fn begin(&'static self, mut p: Project, path: PathBuf, clean: bool) -> Result<Value> {
        media::source::close(false);
        media::import::reset();
        keo_project::refresh(&mut p);
        let p = Arc::new(p);
        for t in tasks::list().iter().filter(|t| t.state == "running" && !["archive", "translator"].contains(&t.kind.as_str())) { tasks::cancel(&t.id); }
        *self.open.lock() = Some(Open { project: p.clone(), path: path.clone(), history: History::default(), saved: if clean { 0 } else { u64::MAX }, autosaved: 0, draft: None, ai: false, bumps: 0 });
        *self.demo.lock() = None;
        view().with(|w| { w.play = None; w.frame = 0; w.loop_range = None; });
        view().show(Some(p.clone()));
        let q = p.clone();
        let _ = store().opened(&p, &path, None);
        std::thread::spawn(move || { let _ = store().opened(&q, &path, cover(&q).as_deref()); });
        media::catalogue(&p);
        media::changed();
        self.start_proxies(&p);
        self.state()
    }
    fn autosave(&self) {
        let job = self.with(|o| { let r = o.revision(); if r == o.autosaved || (o.saved == r) { return Ok(None); } o.autosaved = r; Ok(Some((o.project.clone(), o.path.clone()))) }).ok().flatten();
        if let Some((p, path)) = job { let _ = store().autosave(&p, &path); }
    }
    fn save(&self, to: Option<PathBuf>) -> Result<Value> {
        let (p, path, r) = self.with(|o| Ok((o.project.clone(), to.clone().unwrap_or(o.path.clone()), o.revision())))?;
        let mut q = (*p).clone();
        if to.is_some() { if let Some(n) = path.file_stem() { q.name = n.to_string_lossy().into(); } }
        keo_project::save(&q, &path)?;
        store().settled(&q.id)?;
        self.with(|o| { o.saved = r; o.autosaved = r; if to.is_some() { o.path = path.clone(); let n = q.name.clone(); let f = move |p: &mut Project| p.name = n.clone(); f(Arc::make_mut(&mut o.project)); o.history.patch(&f); o.show(); } Ok(()) })?;
        store().opened(&q, &path, cover(&q).as_deref())?;
        self.state()
    }
    fn start_proxies(&'static self, p: &Project) {
        if settings::get("auto_proxies") != json!(true) { return; }
        let mut v: Vec<&MediaAsset> = p.media.iter().filter(|m| wants_proxy(m)).collect();
        v.sort_by(|a, b| (a.duration * a.fps).total_cmp(&(b.duration * b.fps))); // quick ones first
        let v: Vec<String> = v.into_iter().map(|m| m.id.clone()).collect();
        if !v.is_empty() { self.make_proxies(v); }
    }
    fn make_proxies(&'static self, ids: Vec<String>) -> Value { media::proxy::spawn(self, ids, false) }
    /// Add a file made by KEO Studio to the project and, when asked, to the timeline.
    fn adopt(&self, label: &str, file: &Path, start: Option<i64>) -> Result<Value> {
        let a = keo_project::asset(&file.to_string_lossy())?;
        let id = a.id.clone();
        let clip = self.commit(label, "", |p| {
            let mut c = vec![EditCommand::AddMedia { asset: Box::new(a.clone()) }];
            if let Some(s) = start { c.push(EditCommand::AddClip { media_id: a.id.clone(), track_id: None, start: s, duration: None, source_in: None, mode: PlaceMode::Overwrite }); }
            let (q, o) = ops::apply(p, &c)?;
            Ok((q, o.created.get(1).cloned()))
        })?;
        Ok(json!({"media": id, "clip": clip}))
    }

    fn ai_begin(&self, edits: bool) -> Result<(Arc<Project>, Arc<Project>)> {
        self.with(|o| {
            if o.ai { return invalid("The AI is still working on your last request"); }
            // Asking again while a draft is open continues from the draft.
            let start = o.draft.as_ref().map(|d| d.project.clone()).unwrap_or(o.project.clone());
            if edits { o.ai = true; }
            Ok((o.project.clone(), start))
        })
    }
    fn ai_end(&self) { let _ = self.with(|o| { o.ai = false; Ok(()) }); }
    fn ai_draft(&self, mut d: Draft) { let _ = self.with(|o| { if o.project.id != d.base.id { return Ok(()); } if let Some(old) = o.draft.take() { let mut c = old.changes; c.append(&mut d.changes); d.changes = c; } d.base = o.project.clone(); o.draft = Some(d); o.bumps += 1; o.show(); Ok(()) }); }
    fn ai_decide(&self, accept: bool) -> Result<Value> {
        self.with(|o| {
            let mut d = o.draft.take().ok_or_else(|| KeoError::Invalid("There is no AI draft".into()))?;
            if accept {
                let label = format!("AI: {}", if d.record.prompt.is_empty() { "template edit".into() } else { d.record.prompt.chars().take(48).collect::<String>() });
                o.history.push(&label, "", o.project.clone(), d.project.clone());
                o.project = d.project.clone();
            }
            o.bumps += 1;
            d.record.status = if accept { "accepted" } else { "rejected" }.into();
            let _ = store().ai_add(&d.record);
            o.show();
            Ok(())
        })?;
        self.state()
    }
    fn end_demo(&self) { if self.demo.lock().take().is_some() { let _ = self.with(|o| { view().with(|w| { w.play = None; w.frame = 0; }); o.show(); Ok(()) }); } }

    /// Everything the interface needs to draw the project.
    fn state(&self) -> Result<Value> {
        let g = self.open.lock();
        let Some(o) = g.as_ref() else { return Ok(json!({"open": false})) };
        let shown = o.shown();
        let (mut p, mut stamp, mut base) = (Value::Null, 0, None);
        if let Some(have) = HAVE.get() {
            let mut g = self.sent.lock();
            if let (true, Some(old)) = (g.0 == have && have > 0, g.1.as_ref().filter(|q| q.id == shown.id)) { p = changed(&shown, old); base = Some(have); }
            *g = (g.0.max(have) + 1, Some(shown.clone()));
            stamp = g.0;
        }
        if p.is_null() { p = json!(*shown); }
        for s in p["sequences"].as_array_mut().into_iter().flatten() { for t in s["tracks"].as_array_mut().into_iter().flatten() { for c in t["clips"].as_array_mut().into_iter().flatten() { brief(c); } } }
        let (u, r) = o.history.labels();
        Ok(json!({ "open": true, "stamp": stamp, "base": base, "project": p, "path": o.path, "revision": o.revision(), "dirty": o.saved != o.revision(), "undo": u.last(), "redo": r.first(), "history": u.iter().rev().take(60).collect::<Vec<_>>(), "ai_busy": o.ai,
            "draft": o.draft.as_ref().map(|d| json!({"summary": d.summary, "changes": d.changes, "after": d.after, "cost": d.record.cost, "model": d.record.model, "sent": d.record.sent, "input_tokens": d.record.input_tokens, "output_tokens": d.record.output_tokens})) }))
    }
}
impl Open {
    fn shown(&self) -> Arc<Project> { match &self.draft { Some(d) if d.after => d.project.clone(), _ => self.project.clone() } }
    /// Draw the timeline, or the source while one is being previewed.
    fn show(&self) { let p = self.shown(); view().show(Some(media::source::current(&p).unwrap_or(p))); }
}
/// Tracking samples can be long and the interface only needs their extent.
fn brief(c: &mut Value) { if let Some(l) = c.get_mut("tracking").and_then(|t| t.as_array_mut()) { for k in l { let n = k["samples"].as_array().map(|a| a.len()).unwrap_or(0); k["samples"] = json!([]); k["count"] = json!(n); } } }
/// The project with everything that is the same as in `old` replaced by its id. Long timelines answer many times faster this way.
fn changed(new: &Project, old: &Project) -> Value {
    fn list<'a, T: PartialEq + serde::Serialize>(new: &'a [T], old: &'a [T], id: impl Fn(&'a T) -> &'a str) -> Value {
        let was: std::collections::HashMap<&str, &T> = old.iter().map(|x| (id(x), x)).collect();
        new.iter().map(|x| if was.get(id(x)).is_some_and(|o| *o == x) { json!(id(x)) } else { json!(x) }).collect()
    }
    let old_clips: Vec<&Clip> = old.sequences.iter().flat_map(|s| &s.tracks).flat_map(|t| &t.clips).collect();
    let was: std::collections::HashMap<&str, &Clip> = old_clips.into_iter().map(|c| (c.id.as_str(), c)).collect();
    let sequences: Vec<Value> = new.sequences.iter().map(|s| {
        let tracks: Vec<Value> = s.tracks.iter().map(|t| {
            let clips: Vec<Value> = t.clips.iter().map(|c| if was.get(c.id.as_str()).is_some_and(|o| *o == c) { json!(c.id) } else { json!(c) }).collect();
            let mut v = json!(Track { id: t.id.clone(), name: t.name.clone(), kind: t.kind, locked: t.locked, hidden: t.hidden, muted: t.muted, solo: t.solo, volume_db: t.volume_db, pan: t.pan, ducking_db: t.ducking_db, clips: vec![] });
            v["clips"] = json!(clips);
            v
        }).collect();
        json!({"id": s.id, "name": s.name, "tracks": tracks, "markers": s.markers})
    }).collect();
    let mut v = json!(Project { format_version: new.format_version, id: new.id.clone(), name: new.name.clone(), settings: new.settings.clone(), media: vec![], bins: new.bins.clone(), tags: new.tags.clone(), collections: new.collections.clone(), subclips: new.subclips.clone(), sequences: vec![], active_sequence: new.active_sequence.clone(), template: new.template.clone(), export: new.export.clone() });
    v["sequences"] = json!(sequences);
    v["media"] = list(&new.media, &old.media, |m| m.id.as_str());
    v
}
fn wants_proxy(m: &MediaAsset) -> bool { m.kind == MediaKind::Video && !m.offline && m.proxy.is_none() && (m.width.max(m.height) > keo_core::machine::pick(1280, 1920, 1920) || m.fps > keo_core::machine::pick(31.0, 500.0, 500.0) || matches!(m.codec.as_str(), "hevc" | "av1" | "vp9" | "prores") && m.width.max(m.height) > 1280) }
fn cover(p: &Project) -> Option<PathBuf> {
    let d = p.seq().duration();
    if d == 0 { return None; }
    let (w, h) = keo_render::preview_size(&p.settings, 420);
    let f = keo_core::cache_dir("covers").join(format!("{}.jpg", p.id));
    std::fs::write(&f, keo_render::jpeg(&view::still(p, d / 4, w, h).ok()?, w, h, 82).ok()?).ok()?;
    Some(f)
}

/// Run a command from the interface.
pub fn dispatch(cmd: &str, mut a: Value) -> std::result::Result<Value, String> {
    let have = a.as_object_mut().and_then(|o| o.remove("_have")).and_then(|v| v.as_u64());
    HAVE.set(have);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(engine(), cmd, &a)));
    HAVE.set(None);
    match r { Ok(r) => r.map_err(|e| e.to_string()), Err(e) => std::panic::resume_unwind(e) }
}

fn run(e: &'static Engine, cmd: &str, a: &Value) -> Result<Value> {
    let s = |k: &str| text(a, k);
    let n = |k: &str| a[k].as_i64();
    let check: keo_plugin::Check = &keo_render::check_shader;
    // Tools that turn selected clips into edits, run in the background.
    let tool = |title: &'static str, f: Box<dyn Fn(&Project, &tasks::Ctx) -> Result<(Project, String)> + Send>| {
        tasks::spawn("tool", title, move |c| { let base = e.project()?; let (q, m) = f(&base, c)?; c.check()?; e.commit(title, "", |now| if *now != *base { invalid("The timeline changed while this was running. Run it again.") } else { Ok((q, ())) })?; Ok(json!({"message": m})) })
    };
    if matches!(cmd, "new" | "sample" | "open" | "close" | "duplicate" | "recover") && record::going() { return invalid("Stop the recording first"); }
    Ok(match cmd {
        "state" => e.state()?,
        "status" => {
            let (playing, frame, quality, loop_range, volume) = { let w = view().want.lock(); (w.play.is_some(), w.play.as_ref().map(|p| p.position() as i64).unwrap_or(w.frame), w.quality, w.loop_range, w.volume) };
            let (rev, dirty) = e.open.lock().as_ref().map(|o| (o.revision(), o.saved != o.revision())).unwrap_or((0, false));
            json!({"revision": rev, "dirty": dirty, "playing": playing, "frame": frame, "quality": quality, "loop": loop_range, "volume": volume, "recording": record::status(), "tasks": tasks::list(), "exports": keo_export::queue().list(), "problems": *view().problems.lock(), "error": *view().error.lock(), "sound_busy": keo_audio::pcm::store().busy(), "demo": *e.demo.lock(), "source": media::source::status(), "media_rev": media::rev(), "imports": media::import::status(), "audition": e.audition.lock().is_some(), "show": mcp::control::for_window().0, "changes": mcp::control::for_window().1, "level": keo_core::machine::name()})
        }
        "news" => json!({"text": include_str!("../../../CHANGELOG.md")}),
        "licences" => json!([{"name": "Speech, translation and vision", "text": include_str!("../../../src-tauri/licenses/AI-models.txt")}, {"name": "FFmpeg", "text": if cfg!(windows) { concat!(include_str!("../../../src-tauri/licenses-windows/FFmpeg.txt"), "\n\n", include_str!("../../../src-tauri/licenses-windows/LGPL-3.0.txt")) } else { include_str!("../../../src-tauri/licenses/FFmpeg.txt") }}, {"name": "Libraries", "text": include_str!("../../../src-tauri/licenses/Libraries.txt")}]),
        "about" => json!({"version": env!("CARGO_PKG_VERSION"), "gpu": keo_render::gpu::gpu().map(|g| g.name.clone()).unwrap_or_else(|e| e.to_string()), "projects": projects_dir(), "data": keo_core::data_dir(), "level": keo_core::machine::name(), "memory_gb": keo_core::machine::memory_gb().round(), "cores": keo_core::machine::cores()}),
        "library" => { library::wake(); library::all() }
        "fonts" => json!(keo_render::vector::font_families()),
        "prepare" => { library::prepare(text(a, "kind")?, text(a, "id")?); Value::Null }

        // Project files
        "home" => json!({"recents": store().recents()?, "recover": store().recoverable()?}),
        "new" => {
            let st = ProjectSettings { width: arg(a, "width").unwrap_or(1920), height: arg(a, "height").unwrap_or(1080), fps: arg(a, "fps").unwrap_or(Rational::new(30, 1)), ..Default::default() };
            let path = keo_project::free_path(a["name"].as_str().unwrap_or("Untitled"));
            let p = Project::new(&path.file_stem().unwrap_or_default().to_string_lossy(), st);
            ops::apply(&p, &[EditCommand::SetProject { name: None, width: Some(p.settings.width), height: Some(p.settings.height), fps: Some(p.settings.fps), background: None, template: None, export: None }])?;
            keo_project::save(&p, &path)?;
            e.begin(p, path, true)?
        }
        "sample" => tasks::spawn("open", "Preparing the sample project", move |c| { c.progress(0.2); let mut p = library::sample()?; let path = keo_project::free_path(&p.name); p.name = path.file_stem().unwrap_or_default().to_string_lossy().into(); keo_project::save(&p, &path)?; e.begin(p, path, true)?; Ok(Value::Null) }),
        "open" => {
            let path = PathBuf::from(s("path")?);
            if path.extension().is_some_and(|x| x == "keoz") { return Ok(tasks::spawn("open", "Unpacking project", move |c| { let f = keo_project::archive::unpack(&path, &projects_dir(), &|v| c.progress(v))?; /* A copy of its own, so it never shares history with the original. */ let mut p = keo_project::load(&f)?; p.id = new_id("prj"); keo_project::save(&p, &f)?; e.begin(p, f, true)?; Ok(Value::Null) })); }
            let p = keo_project::load(&path)?;
            e.begin(p, path, true)?
        }
        "close" => { media::source::close(false); media::import::reset(); *e.open.lock() = None; view().show(None); *e.audition.lock() = None; Value::Null }
        "save" => e.save(None)?,
        "save_as" => { let mut p = PathBuf::from(s("path")?); if p.extension().is_none_or(|x| x != keo_project::EXT) { p.set_extension(keo_project::EXT); } e.save(Some(p))? }
        "discard" => { let id = e.project()?.id.clone(); store().settled(&id)?; Value::Null }
        "duplicate" => { let (p, path) = keo_project::duplicate(&*e.project()?)?; e.begin(p, path, true)? }
        "recover" => { let (p, path) = store().snapshot(s("id")?)?; let path = if path.is_empty() { keo_project::free_path(&p.name) } else { PathBuf::from(path) }; e.begin(p, path, false)? }
        "forget_recovery" => { store().settled(s("project")?)?; Value::Null }
        "forget" => { store().forget(s("id")?)?; Value::Null }
        "versions" => { let id = e.project()?.id.clone(); json!({"versions": store().versions(&id)?, "autosaves": store().autosaves(&id)?}) }
        "version_add" => json!(store().add_version(&*e.project()?, a["name"].as_str().unwrap_or("Version"))?),
        "version_delete" => { store().delete_version(s("id")?)?; Value::Null }
        "version_restore" => { let (p, _) = store().snapshot(s("id")?)?; e.commit("Restore version", "", |now| if p.id != now.id { invalid("That version belongs to another project") } else { let mut p = p; p.name = now.name.clone(); keo_project::refresh(&mut p); Ok((p, ())) })?; e.state()? }
        "archive" => { let (p, out) = (e.project()?, PathBuf::from(s("path")?)); tasks::spawn("archive", "Exporting project archive", move |c| { keo_project::archive::pack(&p, &out, &|v| c.progress(v))?; Ok(json!({"path": out})) }) }

        // Editing
        "edit" => {
            let c: Vec<EditCommand> = arg(a, "commands")?;
            let label = match a["label"].as_str() { Some(l) => l.to_string(), None => c.first().map(|c| e.project().map(|p| keo_ai::describe(&p, c)).unwrap_or_default()).unwrap_or_default() };
            let o = e.commit(&label, a["key"].as_str().unwrap_or(""), |p| ops::apply(p, &c))?;
            let mut v = e.state()?;
            v["created"] = json!(o.created); v["message"] = json!(o.message);
            v
        }
        "settle" => { let _ = e.with(|o| { o.history.settle(); Ok(()) }); Value::Null }
        "undo" | "redo" => {
            e.end_demo();
            let l = e.with(|o| {
                if o.draft.is_some() || o.ai { return invalid("Accept or reject the AI draft first"); }
                let r = if cmd == "undo" { o.history.undo() } else { o.history.redo() };
                Ok(r.map(|(l, p)| { o.project = p; o.show(); l }))
            })?;
            let mut v = e.state()?; v["message"] = json!(l.map(|l| format!("{} {l}", if cmd == "undo" { "Undid" } else { "Redid" }))); v
        }
        "copy" => {
            let p = e.with(|o| Ok(o.shown()))?;
            let want = ids(a, "clips");
            let v: Vec<PastedClip> = p.seq().tracks.iter().flat_map(|t| t.clips.iter().filter(|c| want.contains(&c.id)).map(|c| PastedClip { track_id: t.id.clone(), clip: c.clone() })).collect();
            if v.is_empty() { return invalid("Select a clip to copy"); }
            let k = v.len(); *e.clipboard.lock() = v; json!({"count": k})
        }
        "paste" => {
            let v = e.clipboard.lock().clone();
            if v.is_empty() { return invalid("Copy a clip first"); }
            let o = e.commit("Paste", "", |p| ops::apply(p, &[EditCommand::PasteClips { clips: v, start: n("start").unwrap_or(0), track_id: a["track"].as_str().map(str::to_string), mode: if settings::get("drop_over") == json!("cover") { Default::default() } else { keo_timeline::PlaceMode::Above } }]))?;
            let mut v = e.state()?; v["created"] = json!(o.created); v
        }
        "paste_look" => {
            let v = e.clipboard.lock().first().map(|c| c.clip.clone()).ok_or_else(|| KeoError::Invalid("Copy a clip first".into()))?;
            e.commit("Paste look", "", |p| { let mut q = p.clone(); for id in ids(a, "clips") { q = look_onto(&q, &id, &v.effects, &v.grade)?; } Ok((q, ())) })?;
            e.state()?
        }
        "look_save" => {
            let p = e.with(|o| Ok(o.shown()))?;
            let c = tools::clip(&p, s("clip")?)?;
            let mut l = settings::get("looks").as_array().cloned().unwrap_or_default();
            let kind = if matches!(c.source, ClipSource::Text { .. }) { "text" } else { "look" };
            let mut v = json!({"id": new_id("look"), "name": s("name")?, "kind": kind, "effects": c.effects, "grade": c.grade});
            if let ClipSource::Text { text } = &c.source { v["text"] = json!(text); v["y"] = json!(c.transform.y.value * 1080.0 / p.settings.width.min(p.settings.height) as f64); }
            l.push(v); settings::put("looks", json!(l))?; json!(l)
        }
        "look_delete" => { let id = s("id")?; let l: Vec<Value> = settings::get("looks").as_array().into_iter().flatten().filter(|x| x["id"] != id).cloned().collect(); settings::put("looks", json!(l))?; json!(l) }
        "look_apply" => {
            let l = settings::get("looks").as_array().into_iter().flatten().find(|x| x["id"] == a["id"]).cloned().ok_or_else(|| KeoError::NotFound("saved look".into()))?;
            let (fx, g): (Vec<keo_effects::EffectInstance>, Grade) = (arg(&l, "effects")?, arg(&l, "grade")?);
            // A look saved from a title also brings its font, colours and movement. The words stay.
            let text: Option<TextProps> = l.get("text").cloned().map(serde_json::from_value).transpose()?;
            e.commit("Apply saved look", "", |p| { let mut q = p.clone(); for id in ids(a, "clips") { q = look_onto(&q, &id, &fx, &g)?; if let Some(t) = &text { if let Some(Clip { source: ClipSource::Text { text: own }, .. }) = q.seq_mut().tracks.iter_mut().flat_map(|t| &mut t.clips).find(|c| c.id == id) { **own = TextProps { content: std::mem::take(&mut own.content), ..t.clone() }; } } } Ok((q, ())) })?;
            e.state()?
        }
        "freeze" => {
            let (id, at) = (s("clip")?.to_string(), n("frame").unwrap_or(0));
            let p = e.project()?;
            let c = tools::clip(&p, &id)?;
            if !c.contains(at) { return invalid("Move the playhead over the clip first"); }
            let file = generated(&format!("{} still", c.name), "png")?;
            let mut q = (*p).clone();
            let mut t = Track::new(TrackKind::Video, "V");
            let mut only = c.clone(); only.transition_in = None; only.transition_out = None; t.clips = vec![only];
            q.seq_mut().tracks = vec![t];
            let (w, h) = (p.settings.width, p.settings.height);
            std::fs::write(&file, keo_render::png(&view::still(&q, at, w, h)?, w, h)?)?;
            let m = keo_project::asset(&file.to_string_lossy())?;
            let track = p.seq().tracks.iter().find(|t| t.clips.iter().any(|x| x.id == id)).map(|t| t.id.clone());
            e.commit("Freeze frame", "", |p| {
                let mut cs = vec![EditCommand::AddMedia { asset: Box::new(m.clone()) }];
                if at > c.start { cs.push(EditCommand::SplitClip { clip_id: id.clone(), frame: at }); }
                cs.push(EditCommand::AddClip { media_id: m.id.clone(), track_id: track, start: at, duration: Some(p.settings.fps.frame(a["seconds"].as_f64().unwrap_or(2.0)).max(1)), source_in: None, mode: PlaceMode::Insert });
                Ok((ops::apply(p, &cs)?.0, ()))
            })?;
            e.state()?
        }

        // Media
        "import" => media::import::spawn(e, arg(a, "paths")?, a["bin"].as_str().map(Into::into), n("start").map(|x| (x, a["track"].as_str().map(Into::into))), arg(a, "options").ok()),
        "add_sound" | "add_scene" => {
            let m = if cmd == "add_sound" { library::sound(s("id")?)? } else { library::scene_asset(s("id")?)? };
            let o = e.commit(&format!("Add {}", m.name), "", |p| {
                let (mut p, mut id) = (p.clone(), m.id.clone());
                if let Some(x) = p.media.iter().find(|x| x.path == m.path) { id = x.id.clone(); } else { p = ops::apply(&p, &[EditCommand::AddMedia { asset: Box::new(m.clone()) }])?.0; }
                if let Some(st) = n("start") {
                    let track = a["track"].as_str().map(str::to_string).or_else(|| free_track(&p, &m, st));
                    let mut c = vec![];
                    if track.is_none() && m.kind == MediaKind::Audio { c.push(EditCommand::AddTrack { kind: TrackKind::Audio, name: None, index: None }); }
                    let (q, o) = ops::apply(&p, &c)?;
                    ops::apply(&q, &[EditCommand::AddClip { media_id: id, track_id: track.or(o.created.first().cloned()), start: st, duration: n("duration"), source_in: None, mode: PlaceMode::Overwrite }])
                } else { Ok((p, Outcome::default())) }
            })?;
            let mut v = e.state()?; v["created"] = json!(o.created); v
        }
        "relink" => { let n = media::storage::relink(e, &[(s("media")?.to_string(), s("path")?.to_string())], true)?; let mut v = e.state()?; if n > 1 { v["message"] = json!(format!("Relinked, and found {} more in the same place", n - 1)); } v }
        "relink_folder" => { let d = PathBuf::from(s("path")?); let k = e.commit("Relink media", "", |p| keo_project::relink_folder(p, &d))?; let mut v = e.state()?; v["message"] = json!(format!("Found {k} missing {}", if k == 1 { "file" } else { "files" })); v }
        "proxies" => e.make_proxies(ids(a, "media")),
        "proxies_remove" => { e.everywhere(&|p| for m in &mut p.media { m.proxy = None; }); e.state()? }
        "media_check" => { e.everywhere(&|p| { keo_project::refresh(p); }); e.state()? }
        "strip" => { let p = e.with(|o| Ok(o.shown()))?; let m = p.media(s("media")?).ok_or_else(|| KeoError::NotFound("media".into()))?; let t = keo_media::thumbs::strip(&library::source(m))?; json!({"count": t.count, "interval": t.interval, "w": t.tile_w, "h": t.tile_h}) }

        // Playback
        "play" => { *e.audition.lock() = None; if media::source::is_open() { return media::source::play(a["on"].as_bool().unwrap_or(true), 1.0, false, false); } view().play(a["on"].as_bool().unwrap_or(true)); Value::Null }
        "seek" => { *e.audition.lock() = None; if media::source::is_open() { media::source::close(false); let _ = e.with(|o| { o.show(); Ok(()) }); } view().seek(n("frame").unwrap_or(0)); Value::Null }
        "loop" => { let r: Option<(i64, i64)> = arg(a, "range")?; view().with(|w| w.loop_range = r.filter(|r| r.1 > r.0)); Value::Null }
        "volume" => { let v = a["value"].as_f64().unwrap_or(1.0).clamp(0.0, 2.0) as f32; view().with(|w| { w.volume = v; if let Some(p) = &w.play { p.set_volume(v); } }); settings::put("volume", json!(v))?; Value::Null }
        "quality" => { let q = n("value").unwrap_or(0).clamp(0, 3840); view().with(|w| w.quality = q as u32); settings::put("quality", json!(q))?; Value::Null }
        "audition" => {
            // Listen to a sound without touching the timeline.
            view().play(false);
            *e.audition.lock() = None;
            let m = if let Some(i) = a["sound"].as_str() { library::sound(i)? } else if let Some(i) = a["media"].as_str() { e.project()?.media(i).cloned().ok_or_else(|| KeoError::NotFound("media".into()))? } else { return Ok(Value::Null) };
            let mut p = Project::new("listen", Default::default());
            p = ops::apply(&p, &[EditCommand::AddMedia { asset: Box::new(m.clone()) }, EditCommand::AddClip { media_id: m.id, track_id: None, start: 0, duration: None, source_in: None, mode: Default::default() }])?.0;
            let q = p.active_sequence.clone();
            *e.audition.lock() = Some(keo_audio::player::Player::start(Arc::new(p), q, 0, view().want.lock().volume));
            Value::Null
        }

        // Templates
        "templates" => json!(templates::list()),
        "template" => json!({"template": templates::get(s("id")?, a["version"].as_str())?, "versions": templates::versions(s("id")?)}),
        "template_demo" => { let id = s("id")?.to_string(); tasks::spawn("demo", "Preparing preview", move |c| { let p = library::template_demo(&templates::get(&id, None)?, true)?; c.check()?; let _ = e.with(|_| Ok(())); *e.demo.lock() = Some(id); view().with(|w| { w.play = None; w.frame = 0; w.loop_range = None; }); view().show(Some(Arc::new(p))); view().play(true); Ok(Value::Null) }) }
        "template_demo_end" => { if e.open.lock().is_some() { e.end_demo(); } else { *e.demo.lock() = None; view().show(None); } Value::Null }
        "template_apply" => {
            let t = templates::get(s("id")?, a["version"].as_str())?;
            let (media, texts, seconds, music) = (ids(a, "media"), arg(a, "texts").unwrap_or_default(), a["seconds"].as_f64().unwrap_or(0.0), a["music"].as_str().map(str::to_string));
            tasks::spawn("template", &format!("Building {}", t.name), move |c| {
                let p = e.project()?;
                let list: Vec<&MediaAsset> = p.media.iter().filter(|m| m.is_visual() && !m.offline && (media.is_empty() || media.contains(&m.id))).collect();
                if list.is_empty() { return invalid("Import some footage first"); }
                let k = list.len() as f64;
                let mut foot = vec![];
                for (i, m) in list.iter().enumerate() {
                    c.note(&format!("Studying {}", m.name));
                    let an = if m.is_still() { None } else { Some(tools::analysis(m, c, i as f64 / k * 0.9, 0.9 / k)?) };
                    foot.push(Footage { asset: (*m).clone(), analysis: an, speech: if m.has_audio { tools::active(m, -32.0, 0.5, 0.1).unwrap_or_default() } else { vec![] } });
                }
                c.note("Building the edit");
                let bed = match &music { Some(m) => p.media(m).cloned(), None => t.audio.music.as_deref().and_then(|m| library::sound(m).ok()) };
                let beats = bed.and_then(|m| tools::beats(&m).ok()).map(|b| b.beats).unwrap_or_default();
                let d = keo_templates::decide(&t, &foot, &Request { seconds, texts, beats })?;
                let b = e.commit(&format!("Template: {}", t.name), "", |now| { let b = keo_templates::build(now, &t, &d, music.as_deref(), &library::sound)?; Ok((b.project.clone(), b)) })?;
                view().seek(0);
                Ok(json!({"clips": b.clips, "notes": b.notes}))
            })
        }
        "template_copy" => json!(templates::copy(s("id")?, s("name")?)?),
        "template_save" => json!(templates::save(arg(a, "template")?)?),
        "template_status" => json!(templates::set_status(s("id")?, s("version")?, arg(a, "status")?)?),
        "template_delete" => { templates::delete(s("id")?, s("version")?)?; Value::Null }
        "template_export" => { templates::export(s("id")?, a["version"].as_str(), Path::new(s("path")?))?; Value::Null }
        "template_import" => json!(templates::import(Path::new(s("path")?))?),
        "template_picture" => json!(templates::add_preview(s("id")?, s("version")?, Path::new(s("path")?))?),

        // Smart tools on this computer
        "scenes" => { let id = s("clip")?.to_string(); tool("Detect scenes", Box::new(move |p, c| { let m = tools::media_of(p, tools::clip(p, &id)?)?; let an = tools::analysis(m, c, 0.0, 0.95)?; tools::split_scenes(p, &id, &an) })) }
        "silence" => { let (v, t, q, d) = (ids(a, "clips"), a["threshold"].as_f64().unwrap_or(-32.0), a["pause"].as_f64().unwrap_or(0.5), a["padding"].as_f64().unwrap_or(0.12)); if v.is_empty() { return invalid("Select a clip with sound first"); } tool("Remove silence", Box::new(move |p, _| tools::remove_silence(p, &v, t, q, d))) }
        "beat_sync" => { let (v, m, k) = (ids(a, "clips"), s("music")?.to_string(), n("every").unwrap_or(1).max(1) as usize); tool("Sync cuts to beat", Box::new(move |p, _| tools::sync_to_beats(p, &v, &m, k))) }
        "loudness" => { let (v, t) = (ids(a, "clips"), a["target"].as_f64().map(|t| t.clamp(-40.0, -8.0))); tool("Match loudness", Box::new(move |p, _| tools::match_loudness(p, &v, t))) }
        "cameras_line_up" => { let v = ids(a, "clips"); tool("Line up cameras", Box::new(move |p, c| tools::line_up_cameras(p, &v, c))) }
        "camera_switch" => { let (id, f, not) = (s("clip")?.to_string(), a["frame"].as_i64().unwrap_or(0), ids(a, "not")); e.commit("Switch camera", "", |p| { let (q, _) = tools::switch_camera(p, &id, f, &not)?; Ok((q, ())) })?; e.state()? }
        "cameras_sound" => { let (id, not) = (s("clip")?.to_string(), ids(a, "not")); e.commit("Keep one sound", "", |p| { let q = tools::one_sound(p, &id, &not)?; Ok((q, ())) })?; e.state()? }
        "photo_3d" => { let (id, m, k): (String, keo_timeline::command::Move3d, f64) = (s("clip")?.to_string(), arg(a, "movement")?, a["amount"].as_f64().unwrap_or(0.15)); photo3d::need(&*e.project()?, &id)?; tool("3D photo", Box::new(move |p, c| photo3d::make(p, &id, m, k, c))) }
        "smooth_slow" => { let id = s("clip")?.to_string(); tools::slow_need(&*e.project()?, &id)?; tool("Smooth slow motion", Box::new(move |p, c| tools::smooth_slow(p, &id, c))) }
        "levels" => json!(view().want.lock().play.as_ref().map(|p| p.tracks()).unwrap_or_default()),
        "sound_sync" => { let (v, m) = (ids(a, "clips"), a["mute"] != false); tool("Sync recording", Box::new(move |p, _| tools::sync_sound(p, &v, m))) }
        "beat_markers" => { let m = s("music")?.to_string(); tool("Mark beats", Box::new(move |p, _| { let (bpm, f) = tools::beat_frames(p, &m)?; let q = ops::apply(p, &f.iter().map(|f| EditCommand::AddMarker { frame: *f, name: "Beat".into(), color: "#8b6cf6".into() }).collect::<Vec<_>>())?.0; Ok((q, format!("Marked {} beats at {bpm:.0} BPM", f.len()))) })) }
        "custom_study" => { let p = e.with(|o| Ok(o.shown()))?; custom::study(&p, &arg(a, "from")?)? }
        "custom_color" => { let (r, how, k): (custom::Reference, custom::Amount, f64) = (arg(a, "from")?, arg(a, "how").unwrap_or_default(), a["strength"].as_f64().unwrap_or(0.85)); let v = if a["clips"].is_array() { Some(ids(a, "clips")) } else { None }; tool("Custom colour", Box::new(move |p, c| custom::apply(p, &r, v.as_deref(), how, k, c))) }
        "lut_export" => { let p = e.with(|o| Ok(o.shown()))?; let l = tools::clip(&p, s("clip")?)?.grade.lut.clone().filter(|l| Path::new(l).is_file()).ok_or_else(|| KeoError::Invalid("This clip has no colour table of its own".into()))?; std::fs::copy(l, s("path")?)?; Value::Null }
        "auto_color" => { let v = ids(a, "clips"); tool("Auto colour", Box::new(move |p, _| tools::auto_color(p, &v))) }
        "reframe" => { let v = ids(a, "clips"); tool("Reframe around faces", Box::new(move |p, _| tools::reframe(p, &v))) }
        "track" => {
            // Without a region, the main face or person is found first.
            let want: Option<keo_motion_tracking::Mode> = if a["mode"].is_null() || a["mode"] == "auto" { None } else { Some(arg(a, "mode")?) };
            let drawn: Option<keo_motion_tracking::Region> = if a["region"].is_null() { None } else { Some(arg(a, "region")?) };
            let (id, at) = (s("clip")?.to_string(), n("frame").unwrap_or(0));
            tasks::spawn("track", "Tracking motion", move |c| {
                let p = e.project()?;
                let (mode, region, at) = match drawn { Some(r) => (want.unwrap_or(keo_motion_tracking::Mode::Object), r, at), None => { c.note("Looking for a person"); tools::subject(&p, &id, 0, want)? } };
                c.note("");
                let d = tools::track(&p, &id, mode, region, at, c)?;
                // The first moment where the match stays weak for several frames.
                let lost = d.samples.windows(6).position(|w| w.iter().all(|s| s.confidence < 0.75)).map(|i| p.settings.fps.secs(i as f64));
                let tid = d.id.clone();
                e.commit("Track motion", "", |p| { let mut t = tools::clip(p, &id)?.tracking.clone(); t.push(d); ops::apply(p, &[EditCommand::SetTracking { clip_id: id.clone(), tracking: t }]) })?;
                Ok(json!({"tracking": tid, "message": match lost { None => "Tracked the whole way".to_string(), Some(t) => format!("Less sure from {t:.1} s into the clip. Check the result there, or try a spot with more contrast.") }}))
            })
        }
        "follow" => { let id = s("clip")?.to_string(); tool("Follow person", Box::new(move |p, c| tools::follow(p, &id, c))) }
        "steady" => { let (id, k) = (s("clip")?.to_string(), a["strength"].as_f64().unwrap_or(0.5)); tool("Steady the video", Box::new(move |p, c| tools::steady(p, &id, k, c))) }
        "hide_face" => { let (id, fx) = (s("clip")?.to_string(), a["effect"].as_str().unwrap_or("pixelate").to_string()); tool("Hide face", Box::new(move |p, c| tools::hide_face(p, &id, &fx, c))) }
        "track_attach" => { let p = e.project()?; let c = tools::attach(&p, s("clip")?, a["tracking"].as_str().unwrap_or(""), s("target")?, a["mask"].as_str(), a["scale"] == json!(true), a["rotation"] == json!(true))?; e.commit("Attach to motion", "", |p| ops::apply(p, &c))?; e.state()? }
        "track_hide" => { let p = e.project()?; let (q, _) = tools::hide_tracked(&p, s("clip")?, a["tracking"].as_str().unwrap_or(""), a["effect"].as_str().unwrap_or("pixelate"), a["width"].as_f64().unwrap_or(260.0), a["height"].as_f64().unwrap_or(260.0))?; e.commit("Hide tracked area", "", |_| Ok((q, ())))?; e.state()? }
        "text_behind" => { let p = e.project()?; let (q, _) = tools::text_behind(&p, s("clip")?)?; e.commit("Text behind person", "", |_| Ok((q, ())))?; e.state()? }
        "track_delete" => { let (id, t) = (s("clip")?, s("tracking")?); e.commit("Delete tracking", "", |p| { let mut v = tools::clip(p, id)?.tracking.clone(); v.retain(|x| x.id != t); ops::apply(p, &[EditCommand::SetTracking { clip_id: id.into(), tracking: v }]) })?; e.state()? }

        // Captions
        "captions" => {
            let (style, words, lang) = (caption_style(a["style"].as_str().unwrap_or("caption_box")), n("words").unwrap_or(7).clamp(1, 20) as usize, a["language"].as_str().map(str::to_string));
            let range: Option<(i64, i64)> = arg(a, "range")?;
            let (cloud, latin) = (a["engine"] == "openai", a["letters"] == "latin");
            // Captions can be written in another language straight away.
            let into = match a["into"].as_str().filter(|s| !s.is_empty()) { Some(s) => Some(translate::language(s)?), None if a["translate"] == json!(true) => Some(translate::language("en")?), None => None };
            let own = keo_local_ai::translate::available();
            // Without the translator, the small speech model can still write English.
            let english = into.is_some_and(|l| l.0 == "en") && !own && !cloud;
            if into.is_some() && !own && !english { return invalid("Add the offline translator first. It is in Text, Translate."); }
            if cloud { assistant::allowed("openai")?; }
            tasks::spawn("captions", "Creating captions", move |c| {
                let p = e.project()?;
                let (x, y) = range.unwrap_or((0, p.seq().duration()));
                if y <= x { return invalid("The timeline is empty"); }
                let (mut w, mut l) = if cloud { (assistant::transcribe(&p, x, y, lang.as_deref(), c)?, lang.clone().unwrap_or_default()) } else { assistant::listen(&p, x, y, lang.as_deref(), english, c)? };
                if english { l = "en".into(); }
                if let Some(to) = into.filter(|t| own && t.0 != l) {
                    let lines = tools::lines(&w, words);
                    if lines.is_empty() { return invalid("No speech was found"); }
                    c.note(&format!("Translating to {}", to.1));
                    let said: Vec<(String, bool)> = lines.iter().enumerate().map(|(i, x)| (x.2.clone(), lines.get(i + 1).is_none_or(|n| n.0 - x.1 > 0.8))).collect();
                    let new = translate::here(&said, to, &|v| c.progress(0.9 + v * 0.1))?;
                    let l: Vec<(f64, f64, String)> = lines.into_iter().zip(new).filter(|(_, t)| !t.trim().is_empty()).map(|(x, t)| (x.0, x.1, t)).collect();
                    let mut st = style.clone(); translate::dress(&mut st.0, to.0);
                    let m = e.commit("Add captions", "", |p| tools::add_captions(p, &l, x, &st.0, st.1))?;
                    return Ok(json!({"message": m, "language": to.0}));
                }
                if latin { transcript::to_latin(&mut w, &l); }
                let m = e.commit("Add captions", "", |p| transcript::caption(p, &w, words, x, style.clone(), if latin { "en" } else { &l }))?;
                Ok(json!({"message": m, "language": l}))
            })
        }
        "translator" => translate::model(),
        "translator_auto" => translate::auto(),
        "translator_get" => translate::get_model()?,
        "translator_remove" => { translate::remove_model()?; translate::model() }
        "transcript" => transcript::view(&*e.project()?),
        "transcript_make" => transcript::make(e, a)?,
        "transcript_fix" => { transcript::fix(&*e.project()?, s("media")?, a["index"].as_u64().unwrap_or(u64::MAX) as usize, a["text"].as_str().unwrap_or(""))?; Value::Null }
        "transcript_cut" => { let r: Vec<(i64, i64)> = arg(a, "ranges")?; let m = e.commit(a["label"].as_str().unwrap_or("Cut from the transcript"), "", |p| tools::cut_ranges(p, &r))?; let mut v = e.state()?; v["message"] = json!(m); v }
        "transcript_captions" => { let st = caption_style(a["style"].as_str().unwrap_or("caption_box")); let (w, l) = transcript::spoken(&*e.project()?, a["letters"] == "latin"); let m = e.commit("Captions from the transcript", "", |p| transcript::caption(p, &w, n("words").unwrap_or(7).clamp(1, 20) as usize, 0, st, &l))?; let mut v = e.state()?; v["message"] = json!(m); v }
        "transcript_save" => { transcript::save(&*e.project()?, Path::new(s("path")?))?; Value::Null }
        "translate_captions" => translate::start(e, a)?,
        "srt_import" => { let t = std::fs::read_to_string(s("path")?).map_err(|_| KeoError::Invalid("That file is not a text subtitle file".into()))?; let l = tools::read_srt(&t); let st = caption_style(a["style"].as_str().unwrap_or("subtitle")); let m = e.commit("Import subtitles", "", |p| tools::add_captions(p, &l, 0, &st.0, st.1))?; let mut v = e.state()?; v["message"] = json!(m); v }
        "srt_export" => { let (p, web) = (e.project()?, s("path")?.to_lowercase().ends_with(".vtt")); let t = if web { tools::write_vtt(&p, s("track")?)? } else { tools::write_srt(&p, s("track")?)? }; keo_project::write_atomic(Path::new(s("path")?), t.as_bytes())?; Value::Null }

        // AI services
        "ai_providers" => assistant::providers(),
        "ai_connect" => { let (id, key) = (s("provider")?.to_string(), s("key")?.to_string()); assistant::connect(&id, &key)?; assistant::providers() }
        "ai_verify" => { assistant::verify(s("provider")?)?; assistant::providers() }
        "ai_disconnect" => { assistant::disconnect(s("provider")?)?; assistant::providers() }
        "ai_ask" => assistant::ask(e, a)?,
        "ai_view" => { e.with(|o| { if let Some(d) = &mut o.draft { d.after = a["after"].as_bool().unwrap_or(true); o.bumps += 1; o.show(); } Ok(()) })?; e.state()? }
        "ai_accept" => e.ai_decide(true)?,
        "ai_reject" => e.ai_decide(false)?,
        "ai_history" => { let l = store().ai_list(None, 200)?; let cost: f64 = l.iter().filter_map(|r| r.cost).sum(); json!({"items": l, "cost": cost, "input_tokens": l.iter().map(|r| r.input_tokens).sum::<u64>(), "output_tokens": l.iter().map(|r| r.output_tokens).sum::<u64>()}) }
        "ai_history_clear" => { store().ai_clear()?; Value::Null }
        "voice_over" => {
            assistant::allowed("openai")?;
            let (t, v, st, at) = (s("text")?.to_string(), a["voice"].as_str().unwrap_or("alloy").to_string(), a["style"].as_str().unwrap_or("").to_string(), n("start"));
            tasks::spawn("voice", "Recording voice-over", move |c| { let d = keo_provider::speak(&t, &v, &st, &c.stop)?; let f = generated(&format!("Voice {}", t.chars().take(28).collect::<String>()), "wav")?; std::fs::write(&f, fix_wav(d))?; e.adopt("Add voice-over", &f, at) })
        }
        "make_picture" => {
            assistant::allowed("openai")?;
            let (t, z, at) = (s("prompt")?.to_string(), a["size"].as_str().unwrap_or("1536x1024").to_string(), n("start"));
            tasks::spawn("picture", "Creating picture", move |c| { let d = keo_provider::picture(&t, &z, &c.stop)?; let f = generated(&t.chars().take(36).collect::<String>(), "png")?; std::fs::write(&f, d)?; e.adopt("Add AI picture", &f, at) })
        }

        // Export
        "export_formats" => { let p = e.project()?; json!({"formats": keo_export::formats(), "sizes": ([480, 720, 1080, 1440, 2160, 4320].map(|h| { let (w, x) = keo_export::output_size(&p, h); json!({"height": h, "width": w, "h": x}) }))}) }
        "export_estimate" => { let p = e.project()?; let o: keo_export::Options = arg(a, "options")?; let (w, h) = keo_export::output_size(&p, o.height); json!({"bytes": keo_export::estimate(&p, &p.active_sequence, &o), "width": w, "height": h, "auto": keo_export::auto_bitrate(o.codec, w, h, o.fps.unwrap_or(p.settings.fps).fps()), "bitrate": keo_export::auto_bitrate(o.codec, w, h, o.fps.unwrap_or(p.settings.fps).fps()), "problem": keo_export::check_settings(&p, &p.active_sequence, &o).err().map(|e| e.to_string())}) }
        "export_place" => json!(made("Exports", &keo_core::safe_name(s("name")?), a["ext"].as_str().filter(|x| ["mov", "gif", "m4a", "wav"].contains(x)).unwrap_or("mp4"))?),
        "export" => {
            let (p, o) = e.with(|o| if o.draft.is_some() { invalid("Accept or reject the AI draft before exporting") } else { Ok(o.project.clone()) }).and_then(|p| Ok((p, arg::<keo_export::Options>(a, "options")?)))?;
            let mut keep = json!(o); keep["path"] = Value::Null;
            e.everywhere(&|p| p.export = keep.clone());
            json!(keo_export::queue().add(p.clone(), &p.active_sequence, o)?)
        }
        "export_cancel" => { keo_export::queue().cancel(s("id")?); Value::Null }
        "export_retry" => { keo_export::queue().retry(s("id")?); Value::Null }
        "export_clear" => { keo_export::queue().clear(); Value::Null }
        "save_frame" => { let p = e.with(|o| Ok(o.shown()))?; let (w, h) = (p.settings.width, p.settings.height); let mut f = PathBuf::from(s("path")?); f.set_extension("png"); std::fs::write(&f, keo_render::png(&view::still(&p, n("frame").unwrap_or(0), w, h)?, w, h)?)?; json!({"path": f}) }

        // Plugins, settings, tasks
        "plugins" => json!({"plugins": *e.plugins.lock(), "folder": keo_plugin::folder()}),
        "plugin_install" => { keo_plugin::install(Path::new(s("path")?), check)?; plugins(e, check) }
        "plugin_example" => { keo_plugin::install_example(check)?; plugins(e, check) }
        "plugin_enable" => { keo_plugin::set_enabled(s("id")?, a["on"].as_bool().unwrap_or(true), check)?; plugins(e, check) }
        "plugin_remove" => { keo_plugin::uninstall(s("id")?)?; plugins(e, check) }
        "font_add" => {
            let f = PathBuf::from(s("path")?);
            if !matches!(keo_media::probe::ext(s("path")?).as_str(), "ttf" | "otf" | "ttc") { return invalid("Choose a TTF, OTF or TTC font file"); }
            let d = keo_core::data_dir().join("fonts"); std::fs::create_dir_all(&d)?;
            std::fs::copy(&f, d.join(f.file_name().unwrap_or_default()))?;
            json!({"message": "Font added. It appears after KEO Studio is reopened."})
        }
        "mcp_status" => mcp::status(),
        "window" => { mcp::control::window(a); Value::Null }
        "settings" => settings::all(),
        "settings_reset" => { settings::reset()?; view().with(|w| { w.proxies = settings::get("proxies") == json!(true); w.quality = settings::get("quality").as_u64().unwrap_or(0) as u32; }); settings::all() }
        "set" => { settings::set(s("key")?, a["value"].clone())?; if a["key"] == "proxies" { view().with(|w| w.proxies = a["value"] == json!(true)); } if a["key"] == "mcp" { mcp::apply(); } settings::all() }
        "cache" => json!({"bytes": size(&keo_core::cache_dir("."), 0)}),
        "cache_clear" => { media::storage::clear("all")?; e.everywhere(&|p| { keo_project::refresh(p); }); media::changed(); Value::Null }
        "task_pause" => { tasks::pause(s("id")?, a["on"].as_bool().unwrap_or(true)); Value::Null }
        "task_cancel" => { translate::stopped_by_user(s("id")?)?; tasks::cancel(s("id")?); Value::Null }
        "task_dismiss" => { tasks::dismiss(s("id")?); Value::Null }
        // Before the question whether to save, so the newest edits can be recovered even if the computer does not wait for the answer.
        "keep" => { e.autosave(); Value::Null }
        "busy" => json!({"dirty": e.open.lock().as_ref().is_some_and(|o| o.saved != o.revision()), "exporting": keo_export::queue().busy(), "recording": record::going()}),
        _ if cmd.starts_with("record_") => record::run(e, cmd, a)?,
        _ if ["media_", "import_", "source_"].iter().any(|p| cmd.starts_with(p)) => media::run(e, cmd, a)?,
        _ => return Err(KeoError::NotFound(format!("command {cmd}"))),
    })
}
fn plugins(e: &Engine, check: keo_plugin::Check) -> Value { let l = keo_plugin::load(check); *e.plugins.lock() = l; e.open.lock().as_ref().inspect(|o| o.show()); json!({"plugins": *e.plugins.lock(), "folder": keo_plugin::folder()}) }
fn size(p: &Path, depth: u32) -> u64 { if depth > 6 { return 0; } std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| match e.metadata() { Ok(m) if m.is_dir() => size(&e.path(), depth + 1), Ok(m) => m.len(), _ => 0 }).sum() }
fn caption_style(id: &str) -> (TextProps, f64) {
    let own = settings::get("looks").as_array().into_iter().flatten().find(|l| l["id"] == id && l["text"].is_object()).and_then(|l| Some((serde_json::from_value(l["text"].clone()).ok()?, l["y"].as_f64().unwrap_or(330.0))));
    if let Some(o) = own { return o; }
    let v = library::text_presets(); let t = v.iter().find(|t| t.id == id).unwrap_or(&v[0]);
    (t.text.clone(), t.y)
}
/// Streamed WAV files can carry a wrong length; write the real one.
fn fix_wav(mut d: Vec<u8>) -> Vec<u8> {
    if d.len() > 44 && &d[..4] == b"RIFF" { let n = d.len() as u32; d[4..8].copy_from_slice(&(n - 8).to_le_bytes()); if let Some(i) = d.windows(4).take(400).position(|w| w == b"data") { d[i + 4..i + 8].copy_from_slice(&(n - i as u32 - 8).to_le_bytes()); } }
    d
}
fn free_track(p: &Project, m: &MediaAsset, start: i64) -> Option<String> {
    if m.kind != MediaKind::Audio { return None; }
    let end = start + p.settings.fps.frame(m.duration);
    p.seq().tracks.iter().find(|t| t.kind == TrackKind::Audio && !t.locked && !t.clips.iter().any(|c| c.start < end && c.end() > start)).map(|t| t.id.clone())
}
fn look_onto(p: &Project, id: &str, fx: &[keo_effects::EffectInstance], g: &Grade) -> Result<Project> {
    let mut q = p.clone();
    let c = q.seq_mut().tracks.iter_mut().flat_map(|t| t.clips.iter_mut().filter(|_| !t.locked)).find(|c| c.id == id).ok_or_else(|| KeoError::NotFound("clip".into()))?;
    c.effects = fx.iter().filter(|f| keo_effects::get(&f.kind).is_some()).cloned().map(|mut f| { f.id = new_id("fx"); f }).collect();
    c.grade = g.clone();
    Ok(q)
}

/// Binary results: preview frames, thumbnails and waveforms.
pub fn blob(cmd: &str, a: Value) -> std::result::Result<Vec<u8>, String> { bytes(engine(), cmd, &a).map_err(|e| e.to_string()) }
fn bytes(e: &'static Engine, cmd: &str, a: &Value) -> Result<Vec<u8>> {
    let media = || -> Result<MediaAsset> { let p = e.with(|o| Ok(o.shown()))?; p.media(text(a, "media")?).cloned().ok_or_else(|| KeoError::NotFound("media".into())) };
    Ok(match cmd {
        "frame" => view().picture(a["after"].as_u64().unwrap_or(0) as u32, Duration::from_millis(a["wait"].as_u64().unwrap_or(120).min(1000))),
        "still" => { let p = e.with(|o| Ok(o.shown()))?; let (w, h) = keo_render::preview_size(&p.settings, a["size"].as_u64().unwrap_or(640).clamp(64, 1920) as u32); keo_render::jpeg(&view::still(&p, a["frame"].as_i64().unwrap_or(0).clamp(0, (p.seq().duration() - 1).max(0)), w, h)?, w, h, 82)? }
        "angle" => { let p = e.with(|o| Ok(o.shown()))?; let (w, h) = keo_render::preview_size(&p.settings, a["size"].as_u64().unwrap_or(320).clamp(64, 640) as u32); keo_render::jpeg(&view::angle(&p, text(a, "clip")?, a["frame"].as_i64().unwrap_or(0).max(0), w, h)?, w, h, 74)? }
        "picture" => library::picture(text(a, "kind")?, text(a, "id")?, a["moving"] == json!(true))?,
        "thumb" => { let m = media()?; library::media_thumb(&m, a["seconds"].as_f64().or(m.poster).unwrap_or(0.0))? }
        "compare" => { let m = media()?; let t = a["seconds"].as_f64().unwrap_or(0.0); let mut s = library::source(&m); if a["proxy"] == json!(true) { s.path = m.proxy.clone().ok_or_else(|| KeoError::NotFound("proxy".into()))?; s.seq = None; } std::fs::read(keo_media::thumbs::thumb_at(&s, t, 960)?)? }
        "strip" => std::fs::read(keo_media::thumbs::strip(&library::source(&media()?))?.path)?,
        "peaks" => {
            let path = if let Some(i) = a["sound"].as_str() { keo_audio::synth::file(i)?.to_string_lossy().into_owned() } else { media()?.path };
            keo_audio::pcm::peaks(&*keo_audio::pcm::store().wait(&keo_audio::pcm::Variant::plain(&path))?, a["rate"].as_u64().unwrap_or(40).clamp(1, 200) as u32)
        }
        "cover" => { let r = store().recents()?.into_iter().find(|r| r.id == a["id"].as_str().unwrap_or("")).and_then(|r| r.thumb).ok_or_else(|| KeoError::NotFound("cover".into()))?; std::fs::read(r)? }
        "template_file" => { let t = templates::get(text(a, "id")?, None)?; std::fs::read(t.previews.first().ok_or_else(|| KeoError::NotFound("preview".into()))?)? }
        _ => return Err(KeoError::NotFound(format!("data {cmd}"))),
    })
}
