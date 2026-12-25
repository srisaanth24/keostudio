//! Small copies for smooth playback. Exports always read the original.
use super::changed;
use crate::{library, settings, tasks, tasks::Ctx, Engine};
use keo_core::{cache_dir, KeoError, Result};
use keo_media::thumbs::{is_proxy_name, ProxyOptions};
use keo_timeline::*;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone)]
enum Now { Queued, Generating(f64), Failed(String) }
fn now() -> &'static Mutex<HashMap<String, Now>> { static M: OnceLock<Mutex<HashMap<String, Now>>> = OnceLock::new(); M.get_or_init(Default::default) }
fn set(path: &str, v: Option<Now>) { let mut m = now().lock(); match v { Some(v) => { m.insert(path.into(), v); } None => { m.remove(path); } } drop(m); changed(); }

/// not_needed, none, queued, generating, ready, failed or offline.
pub fn state(m: &MediaAsset) -> Value {
    if m.kind != MediaKind::Video { return json!({"state": "not_needed"}); }
    if m.offline { return json!({"state": "offline"}); }
    match now().lock().get(&m.path) {
        Some(Now::Queued) => json!({"state": "queued"}),
        Some(Now::Generating(v)) => json!({"state": "generating", "progress": v}),
        Some(Now::Failed(e)) => json!({"state": "failed", "error": e}),
        None if m.proxy.is_some() => json!({"state": "ready", "path": m.proxy, "on": !m.proxy_off}),
        None => json!({"state": "none"}),
    }
}
pub fn options() -> ProxyOptions {
    let f = settings::get("proxy_folder");
    ProxyOptions { side: settings::get("proxy_size").as_u64().unwrap_or(960).clamp(320, 1920) as u32, codec: settings::get("proxy_codec").as_str().unwrap_or("mjpeg").into(), folder: f.as_str().filter(|s| !s.is_empty()).map(PathBuf::from) }
}
pub fn queued(m: &MediaAsset) { set(&m.path, Some(Now::Queued)); }
pub fn unqueue(path: &str) { if matches!(now().lock().get(path), Some(Now::Queued)) { set(path, None); } }

pub fn make(e: &Engine, m: &MediaAsset, c: &Ctx, progress: &dyn Fn(f64) -> bool) -> Result<()> {
    let last = std::cell::Cell::new(-1.0);
    let r = c.quiet(|| {
        set(&m.path, Some(Now::Generating(0.0)));
        keo_media::thumbs::proxy(&library::source(m), &options(), &|v| { if v - last.get() > 0.02 { last.set(v); set(&m.path, Some(Now::Generating(v))); } progress(v) })
    });
    match r {
        Ok(f) => {
            let (path, f) = (m.path.clone(), f.to_string_lossy().into_owned());
            e.everywhere(&|p| for m in &mut p.media { if m.path == path { m.proxy = Some(f.clone()); } });
            set(&m.path, None);
            Ok(())
        }
        Err(KeoError::Cancelled) => { set(&m.path, None); Err(KeoError::Cancelled) }
        Err(x) => { set(&m.path, Some(Now::Failed(x.to_string()))); Err(x) }
    }
}
pub fn spawn(e: &'static Engine, ids: Vec<String>, force: bool) -> Value {
    let list: Vec<MediaAsset> = e.project().map(|p| { let mut seen = std::collections::HashSet::new(); ids.iter().filter_map(|i| p.media(i)).filter(|m| m.kind == MediaKind::Video && !m.offline && (force || m.proxy.is_none()) && seen.insert(m.path.clone())).cloned().collect() }).unwrap_or_default();
    for m in &list { queued(m); }
    tasks::spawn("proxy", "Preparing smooth playback", move |c| {
        let n = list.len() as f64;
        let mut bad = vec![];
        for (i, m) in list.iter().enumerate() {
            if c.stopped() || !e.project().is_ok_and(|p| p.media(&m.id).is_some()) { unqueue(&m.path); continue; }
            c.note(&m.name);
            if force { remove(e, std::slice::from_ref(m)); }
            match make(e, m, c, &|v| c.progress((i as f64 + v) / n)) { Ok(()) => {} Err(KeoError::Cancelled) => {} Err(x) => bad.push(format!("{}: {x}", m.name)) }
        }
        c.check()?;
        if bad.len() == list.len() && !bad.is_empty() { return Err(KeoError::Media(bad.remove(0))); }
        Ok(json!({"made": list.len() - bad.len(), "errors": bad}))
    })
}
/// Delete proxy files. Only files this app made, in the folders it makes them in, are ever deleted.
fn remove(e: &Engine, list: &[MediaAsset]) {
    let mut homes = vec![cache_dir("proxies")];
    homes.extend(options().folder);
    for m in list {
        if let Some(f) = m.proxy.as_ref().map(Path::new).filter(|f| is_proxy_name(f)) {
            // A proxy folder that has since been changed in Settings still counts: the name is a hash of the original.
            let ours = homes.iter().any(|h| f.parent() == Some(h)) || f.file_stem().and_then(|s| s.to_str()).is_some_and(|s| super::key(m).is_some_and(|k| s.starts_with(&k)));
            if ours { let _ = std::fs::remove_file(f); }
        }
        let path = m.path.clone();
        e.everywhere(&|p| for x in &mut p.media { if x.path == path { x.proxy = None; } });
    }
}
pub fn delete(e: &Engine, ids: &[String]) -> Result<()> {
    let p = e.project()?;
    let list: Vec<MediaAsset> = p.media.iter().filter(|m| m.proxy.is_some() && (ids.is_empty() || ids.contains(&m.id))).cloned().collect();
    remove(e, &list);
    for m in &list { set(&m.path, None); }
    Ok(())
}
