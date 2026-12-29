//! The Media module: one catalogue that importing, previewing, analysis, collections and the timeline all share.
//! Every asset keeps its id for life. What is measured about a file is stored under the file's contents, so it survives renaming and reopening.
pub mod analysis;
pub mod collections;
pub mod duplicates;
pub mod import;
pub mod proxy;
pub mod search;
pub mod source;
pub mod storage;

use crate::{library, tasks, Engine};
use keo_core::{invalid, KeoError, Result};
use keo_project::store;
use keo_timeline::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Grows whenever something outside the project file changed, such as a finished analysis.
static REV: AtomicU64 = AtomicU64::new(1);
pub fn rev() -> u64 { REV.load(Relaxed) }
pub fn changed() { REV.fetch_add(1, Relaxed); }

/// Names a file's contents. None while the file is missing.
pub fn key(m: &MediaAsset) -> Option<String> { Path::new(&m.path).exists().then(|| library::source(m).key()) }
/// Content keys for a whole project, using the last known one for missing files.
pub fn keys(p: &Project) -> HashMap<String, String> {
    let mut k = store().keys(&p.id).unwrap_or_default();
    for m in &p.media { if let Some(v) = key(m) { k.insert(m.id.clone(), v); } }
    k
}
pub fn catalogue(p: &Project) { let _ = store().catalogue(p, &key); }
pub fn asset(p: &Project, id: &str) -> Result<MediaAsset> { p.media(id).cloned().ok_or_else(|| KeoError::NotFound("That media is no longer in the project".into())) }
fn present(p: &Project, id: &str) -> Result<MediaAsset> { let m = asset(p, id)?; if m.offline { invalid(format!("{} is missing. Relink it first.", m.name)) } else { Ok(m) } }

/// Watch for files and drives that come and go.
pub fn watch(e: &'static Engine) {
    std::thread::Builder::new().name("keo-media".into()).spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let Ok(p) = e.project() else { continue };
        // Looking can take a while on a sleeping or network drive, so nothing is locked meanwhile.
        let moved = p.media.iter().any(|m| Path::new(&m.path).exists() == m.offline || m.proxy.as_ref().is_some_and(|q| !Path::new(q).exists()));
        if moved { e.everywhere(&|p| { keo_project::refresh(p); }); if let Ok(p) = e.project() { catalogue(&p); } changed(); }
    }).ok();
}

pub fn run(e: &'static Engine, cmd: &str, a: &Value) -> Result<Value> {
    let s = |k: &str| crate::text(a, k);
    let ids = |k: &str| crate::ids(a, k);
    let shown = || e.with(|o| Ok(o.shown()));
    Ok(match cmd {
        // Catalogue
        "media_index" => index(&*shown()?),
        "media_details" => {
            let m = asset(&*shown()?, s("media")?)?;
            let Some(k) = key(&m) else { return Ok(json!({"missing": true, "drive": keo_core::missing_drive(&m.path)})) };
            let mut d = details(&m, &k)?;
            d["size"] = json!(m.size);
            if let Some(h) = analysis::heard(&k) { d["peak_db"] = json!(h.peak_db); d["level_db"] = json!(h.level_db); }
            if let Some(p) = &m.proxy { d["proxy_size"] = json!(std::fs::metadata(p).map(|x| x.len()).ok()); }
            d
        }
        "media_thumbframe" => { let (id, t) = (s("media")?.to_string(), a["seconds"].as_f64()); e.commit("Change thumbnail", "", |p| ops::apply(p, &[serde_json::from_value(json!({"operation": "update_media", "media_id": id, "poster": t}))?]))?; e.state()? }
        "media_autotag" => {
            let p = e.project()?;
            let k = keys(&p);
            let mut c = vec![];
            for id in ids("media") { if let Some(t) = k.get(&id).and_then(|k| analysis::summary(k)).map(|s| s.tags()).filter(|t| !t.is_empty()) { c.push(EditCommand::TagMedia { media_ids: vec![id], add: t, remove: vec![] }); } }
            if c.is_empty() { return invalid("Analyse this media first. Tags come from what was found in it."); }
            let n = c.len();
            e.commit("Tag from analysis", "", |p| ops::apply(p, &c))?;
            let mut v = e.state()?; v["message"] = json!(format!("Tagged {n} {}", if n == 1 { "item" } else { "items" })); v
        }
        "media_extract_audio" => {
            let m = present(&*e.project()?, s("media")?)?;
            if !m.has_audio || m.kind == MediaKind::Audio { return invalid(format!("{} has no separate sound to extract", m.name)); }
            tasks::spawn("extract", &format!("Extracting sound from {}", m.name), move |c| {
                let f = crate::generated(&format!("{} sound", m.name.rsplit_once('.').map(|x| x.0).unwrap_or(&m.name)), "wav")?;
                let tmp = f.with_extension("part.wav");
                let r = keo_media::run(keo_media::ffmpeg().arg("-i").arg(keo_media::input(&m.path)).args(["-map", "0:a:0", "-vn", "-c:a", "pcm_s24le", "-y"]).arg(&tmp)).and_then(|_| c.check());
                if let Err(x) = r { let _ = std::fs::remove_file(&tmp); return Err(x); }
                std::fs::rename(&tmp, &f)?;
                let v = e.adopt("Extract sound", &f, None)?;
                // The new asset belongs beside the clip it came from.
                if let Some(b) = &m.bin { let _ = e.with(|o| { let id = v["media"].as_str().unwrap_or("").to_string(); let b = Some(b.clone()); std::sync::Arc::make_mut(&mut o.project).media.iter_mut().filter(|x| x.id == id).for_each(|x| x.bin = b.clone()); o.bumps += 1; Ok(()) }); }
                Ok(json!({"media": v["media"], "path": f}))
            })
        }
        "media_place" => place(e, a)?,
        // Sounds and scenes that come with KEO Studio become ordinary media, without going on the timeline.
        "media_library_add" => {
            let m = if s("kind")? == "sound" { library::sound(s("id")?)? } else { library::scene_asset(s("id")?)? };
            let p = e.project()?;
            let id = match p.media.iter().find(|x| x.path == m.path) { Some(x) => x.id.clone(), None => { let id = m.id.clone(); e.commit(&format!("Add {}", m.name), "", |p| ops::apply(p, &[EditCommand::AddMedia { asset: Box::new(m.clone()) }]))?; id } };
            if let Ok(p) = e.project() { catalogue(&p); }
            changed();
            let mut v = e.state()?; v["created"] = json!([id]); v
        }
        "media_reveal" => {
            // Where on the timeline a file is used.
            let p = shown()?; let id = s("media")?;
            let v: Vec<Value> = p.seq().tracks.iter().flat_map(|t| &t.clips).filter(|c| c.media_id() == Some(id)).map(|c| json!({"id": c.id, "start": c.start})).collect();
            json!({"clips": v})
        }
        "media_export_check" => export_check(&*shown()?),

        // Import queue
        "import_queue" => json!(import::list()),
        "import_pause" => { import::pause(a["on"].as_bool().unwrap_or(true)); Value::Null }
        "import_cancel" => { import::cancel(a["id"].as_str()); Value::Null }
        "import_retry" => { import::retry(a["id"].as_str()); Value::Null }
        "import_clear" => { import::clear(); Value::Null }

        // Proxies
        "media_proxies" => proxy::spawn(e, ids("media"), a["force"] == json!(true)),
        "media_proxies_delete" => { proxy::delete(e, &ids("media"))?; e.state()? }

        // Local analysis
        "media_ai" => analysis::about(),
        "media_analyse" => analysis::spawn(e, ids("media"), ids("kinds"), a["force"] == json!(true))?,
        "media_analysis" => { let m = asset(&*shown()?, s("media")?)?; let k = keys(&*shown()?).remove(&m.id).ok_or_else(|| KeoError::NotFound("This file has not been seen on this computer".into()))?; analysis::report(&m, &k)? }
        "media_speech_allow" => tasks::spawn("speech", "Waiting for macOS", |_| Ok(json!({"allowed": keo_motion_tracking::language::allow_speech()}))),
        "media_search" => search::run(&*shown()?, s("query")?, n(a, "limit").unwrap_or(60))?,
        "media_scenes_place" => {
            // Shots of a file, one after another, as separate clips.
            let (id, at) = (s("media")?.to_string(), a["start"].as_i64().unwrap_or(0));
            let shots: Vec<(f64, f64)> = crate::arg(a, "shots")?;
            let o = e.commit("Add scenes", "", |p| { let (mut q, mut t, mut made) = (p.clone(), at, vec![]); for r in &shots { let (x, c) = put(&q, &id, Some(*r), t, None, PlaceMode::Overwrite, "both")?; t = x.seq().clip(&c).map(|c| c.end()).unwrap_or(t); made.push(c); q = x; } Ok((q, made)) })?;
            let mut v = e.state()?; v["created"] = json!(o); v
        }

        // Duplicates
        "media_duplicates" => duplicates::spawn(e),

        // Storage and missing files
        "media_storage" => storage::report(&*shown()?, &e.with(|o| Ok(o.path.clone()))?),
        "media_consolidate" => storage::consolidate(e, ids("media"))?,
        "media_find" => storage::find(e, a["folder"].as_str().map(Into::into)),
        "media_relink" => { let v: Vec<(String, String)> = crate::arg(a, "pairs")?; let n = storage::relink(e, &v, a["near"] == json!(true))?; let mut r = e.state()?; r["message"] = json!(format!("Relinked {n} {}", if n == 1 { "file" } else { "files" })); r }
        "media_cache" => storage::usage(),
        "media_cache_clear" => { storage::clear(s("part")?)?; e.everywhere(&|p| { keo_project::refresh(p); }); changed(); Value::Null }

        // Source preview
        "source_open" => source::open(&*shown()?, s("media")?, a["seconds"].as_f64())?,
        "source_close" => { source::close(true); if let Ok(p) = shown() { crate::view::view().show(Some(p)); } Value::Null }
        "source_seek" => source::seek(a["seconds"].as_f64().unwrap_or(0.0))?,
        "source_play" => source::play(a["on"].as_bool().unwrap_or(true), a["rate"].as_f64().unwrap_or(1.0), a["range"] == json!(true), a["loop"] == json!(true))?,
        "source_options" => source::options(a["proxy"].as_bool(), a["full"].as_bool())?,
        "source_capture" => {
            let (m, t) = source::now()?;
            let (d, w, h) = source::picture(&m, t)?;
            let base = m.name.rsplit_once('.').map(|x| x.0).unwrap_or(&m.name).to_string();
            let f = crate::generated(&format!("{base} {}", keo_core::timecode((t * m.fps.max(1.0)) as i64, Rational::from_f64(m.fps.max(1.0))).replace(':', "-")), "png")?;
            std::fs::write(&f, keo_render::png(&d, w, h)?)?;
            let mut r = e.adopt("Capture frame", &f, None)?; r["path"] = json!(f); r
        }
        _ => return Err(KeoError::NotFound(format!("command {cmd}"))),
    })
}
use keo_core::Rational;
fn n(a: &Value, k: &str) -> Option<usize> { a[k].as_u64().map(|v| v as usize) }

/// Container and stream facts, read once per file.
pub fn details(m: &MediaAsset, key: &str) -> Result<Value> {
    if let Some(v) = store().fact(key, "details", "ffprobe-1") { return Ok(v); }
    let v = keo_media::probe::details(&m.path)?;
    store().set_fact(key, "details", "ffprobe-1", &v)?;
    Ok(v)
}

/// Everything about the catalogue that is not in the project file itself.
fn index(p: &Project) -> Value {
    let k = keys(p);
    let used = p.used_media();
    let sums: HashMap<&str, std::sync::Arc<analysis::Summary>> = p.media.iter().filter_map(|m| Some((m.id.as_str(), analysis::summary(k.get(&m.id)?)?))).collect();
    let items: serde_json::Map<String, Value> = p.media.iter().map(|m| {
        let s = sums.get(m.id.as_str());
        (m.id.clone(), json!({"proxy": proxy::state(m), "drive": m.offline.then(|| keo_core::missing_drive(&m.path)).flatten(), "used": used.contains(m.id.as_str()), "about": s, "alpha": k.get(&m.id).and_then(|k| store().fact::<Value>(k, "details", "ffprobe-1")).map(|d| d["video"]["alpha"] == json!(true)).unwrap_or(false)}))
    }).collect();
    let smart: serde_json::Map<String, Value> = p.collections.iter().map(|c| (c.id.clone(), json!(collections::members(p, c, &|id| sums.get(id).cloned())))).collect();
    json!({"rev": rev(), "items": items, "collections": smart})
}

/// Add one file, or part of it, to the timeline. Returns the project and the new clip.
fn put(p: &Project, id: &str, range: Option<(f64, f64)>, start: i64, track: Option<String>, mode: PlaceMode, what: &str) -> Result<(Project, String)> {
    let m = present(p, id)?;
    let fps = p.settings.fps;
    let (sin, dur) = match range.filter(|_| !m.is_still()) { Some((a, b)) => { let x = fps.frame(a.max(0.0)); (Some(x), Some((fps.frame(b) - x).max(1))) } None => (None, None) };
    if what == "audio" && !m.has_audio && m.kind != MediaKind::Audio { return invalid(format!("{} has no sound", m.name)); }
    if what == "video" && m.kind == MediaKind::Audio { return invalid(format!("{} has no picture", m.name)); }
    // Sound alone goes through a spare video track, so nothing already on the timeline is touched.
    let alone = what == "audio" && m.kind != MediaKind::Audio;
    let (mut q, spare) = if alone { let (q, o) = ops::apply(p, &[EditCommand::AddTrack { kind: TrackKind::Video, name: None, index: None }])?; let t = o.created.first().cloned().unwrap_or_default(); (q, Some(t)) } else { (p.clone(), None) };
    let track = spare.clone().or_else(|| track.filter(|t| p.seq().tracks.iter().any(|x| x.id == *t && (x.kind == TrackKind::Audio) == (m.kind == MediaKind::Audio))));
    // An insert goes into the main track that has something to move along, not into free space above it.
    let track = track.or_else(|| { let kind = if m.kind == MediaKind::Audio { TrackKind::Audio } else { TrackKind::Video }; q.seq().tracks.iter().find(|t| mode == PlaceMode::Insert && t.kind == kind && !t.locked && t.clips.iter().any(|c| c.end() > start)).map(|t| t.id.clone()) });
    let (r, o) = ops::apply(&q, &[EditCommand::AddClip { media_id: id.into(), track_id: track, start, duration: dur, source_in: sin, mode }])?;
    q = r;
    let mut clip = o.created.first().cloned().ok_or_else(|| KeoError::Invalid("The clip could not be placed".into()))?;
    if what == "video" && m.has_audio { q = ops::apply(&q, &[EditCommand::SetAudio { clip_id: clip.clone(), audio: serde_json::from_value(json!({"muted": true}))? }])?.0; }
    if let Some(t) = spare {
        let (r, o) = ops::apply(&q, &[EditCommand::DetachAudio { clip_id: clip.clone() }])?;
        clip = o.created.first().cloned().unwrap_or(clip);
        q = ops::apply(&r, &[EditCommand::RemoveTrack { track_id: t }])?.0;
    }
    Ok((q, clip))
}
fn place(e: &'static Engine, a: &Value) -> Result<Value> {
    let list: Vec<Value> = crate::arg(a, "items")?;
    let what = a["what"].as_str().unwrap_or("both");
    let mode = if a["insert"] == json!(true) { PlaceMode::Insert } else if a["cover"] == json!(true) || crate::settings::get("drop_over") == json!("cover") { PlaceMode::Overwrite } else { PlaceMode::Above };
    let track = a["track"].as_str().map(str::to_string);
    let mut at = a["start"].as_i64().unwrap_or(0).max(0);
    let (made, next) = e.commit(if list.len() == 1 { "Add to timeline" } else { "Add clips to timeline" }, "", |p| {
        let (mut q, mut made) = (p.clone(), vec![]);
        for x in &list {
            let (mut id, mut range) = (x["media"].as_str().unwrap_or("").to_string(), serde_json::from_value::<Option<(f64, f64)>>(x["range"].clone()).unwrap_or(None));
            if let Some(s) = x["subclip"].as_str().and_then(|s| p.subclips.iter().find(|y| y.id == s)) { id = s.media_id.clone(); range = Some((s.start, s.end)); }
            let (r, c) = put(&q, &id, range, at, track.clone(), mode, what)?;
            at = r.seq().clip(&c).map(|c| c.end()).unwrap_or(at);
            made.push(c); q = r;
        }
        Ok((q, (made, at)))
    })?;
    if a["follow"] == json!(true) { source::moved(next); }
    let mut v = e.state()?; v["created"] = json!(made); v["next"] = json!(next);
    Ok(v)
}
/// What the media means for an export: things worth knowing before rendering.
fn export_check(p: &Project) -> Value {
    let (used, k) = (p.used_media(), keys(p));
    let list: Vec<&MediaAsset> = p.media.iter().filter(|m| used.contains(m.id.as_str())).collect();
    let name = |v: Vec<&&MediaAsset>| v.iter().map(|m| m.name.clone()).collect::<Vec<_>>();
    let short = p.settings.width.min(p.settings.height);
    json!({
        "missing": name(list.iter().filter(|m| m.offline).collect()),
        "small": name(list.iter().filter(|m| m.kind == MediaKind::Video && m.width.min(m.height) < short).collect()), "side": short,
        "variable": name(list.iter().filter(|m| m.kind == MediaKind::Video && k.get(&m.id).and_then(|k| store().fact::<Value>(k, "details", "ffprobe-1")).is_some_and(|d| d["video"]["variable"] == json!(true))).collect()),
        "proxied": list.iter().filter(|m| m.proxy.is_some()).count(),
    })
}
