//! The rest of the app for KEO MCP: settings, panels, media, versions, captions, templates and exports.
//!
//! Some things stay with the user on purpose and have no tool here: API keys and paid online AI, starting a recording,
//! the switches for KEO MCP itself, installing plugins, choosing folders, and deleting projects, versions or files.
use super::{finish, unsaved, Reply, Tool};
use crate::{ids, library, made, media, run, settings, tasks, tools, Engine};
use keo_core::{invalid, new_id, KeoError, Result};
use keo_timeline::*;
use parking_lot::Mutex;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// What the window should show next, what it shows now, and how often settings were changed from here.
static SHOW: Mutex<Value> = Mutex::new(Value::Null);
static WINDOW: Mutex<Value> = Mutex::new(Value::Null);
static COUNT: AtomicU64 = AtomicU64::new(0);
static CHANGES: AtomicU64 = AtomicU64::new(0);
pub fn for_window() -> (Value, u64) { (SHOW.lock().clone(), CHANGES.load(Relaxed)) }
/// The window reports its panel and selection, so "this clip" means something to the AI app.
pub fn window(v: &Value) { *WINDOW.lock() = v.clone(); }
pub fn selection() -> (Value, Value) { let w = WINDOW.lock(); (w["clips"].clone(), w["panel"].clone()) }

const PANELS: &[&str] = &["media", "audio", "text", "elements", "effects", "filters", "transitions", "colour", "layers", "motion", "keyframes", "templates", "cameras", "mixer", "mcp"];
const DIALOGS: &[&str] = &["export", "queue", "versions", "settings", "keys", "help", "about", "none"];
const PAGES: &[&str] = &["project", "general", "editing", "media", "mcp", "connections", "extensions"];

/// Settings an AI app may change, with what they accept. Anything about permission, accounts or folders is left out.
fn options() -> Value {
    let pick = |l: Value, about: &str| json!({"enum": l, "description": about});
    let on = |about: &str| json!({"type": "boolean", "description": about});
    let num = |a: f64, b: f64, about: &str| json!({"type": "number", "minimum": a, "maximum": b, "description": about});
    json!({
        "accent": {"type": "string", "pattern": "^#[0-9a-fA-F]{6}$", "description": "Colour of buttons and options"},
        "scale": pick(json!([0.8, 0.9, 1.0, 1.1, 1.25]), "Text and button size"),
        "previews": pick(json!(["auto", "hover", "off"]), "Moving previews in the effect panels"),
        "listen_with": pick(json!(["best", "fast"]), "Speech model: best is far better outside English, fast is quicker on an old computer"),
        "shade": pick(json!(["charcoal", "black", "grey", "slate", "warm"]), "Grey of the workspace"), "corners": pick(json!(["square", "soft", "round"]), "Corners of buttons and cards"),
        "examples": on("Explaining pictures on the tools"), "follow_play": on("The timeline scrolls along while playing"), "dark_play": on("Everything around the video goes dark while it plays"), "start_with": pick(json!(["home", "last"]), "Open the opening screen or the last project"),
        "still_seconds": num(0.2, 60.0, "Length of a new picture"), "title_seconds": num(0.2, 60.0, "Length of a new title"), "transition_seconds": num(0.1, 4.0, "Length of a new transition"),
        "power": pick(json!(["auto", "light", "normal", "strong"]), "How fast this computer is"),
        "autosave": num(5.0, 600.0, "Seconds between recovery copies"),
        "new_width": num(64.0, 8192.0, "Width of new projects"), "new_height": num(64.0, 8192.0, "Height of new projects"), "new_fps": num(10.0, 120.0, "Frame rate of new projects"),
        "snapping": on("Clips snap to edges"), "auto_key": on("Moving something leaves a keyframe at the playhead"), "ripple_trim": on("Trimming moves later clips"),
        "guides": pick(json!(["none", "thirds", "grid", "centre"]), "Guide lines in the player"), "safe_area": on("Safe zone lines"), "safe_app": pick(json!(["all", "tiktok", "reels", "shorts", "grid", "tv", "vertical", "square"]), "Whose buttons the safe zone avoids"), "move_linked": on("Moving a clip also moves its linked and grouped clips"), "motion_path": on("Show the path of moving clips"),
        "caption_words": num(1.0, 20.0, "Words on each automatic caption"),
        "quality": pick(json!([0, 960, 1280, 1920, 3840]), "Preview size, 0 for automatic"), "volume": num(0.0, 2.0, "Player volume"),
        "auto_proxies": on("Make small copies of large videos"), "proxies": on("Play the small copies"), "proxy_size": pick(json!([640, 960, 1280, 1920]), "Size of small copies"), "proxy_codec": pick(json!(["mjpeg", "prores", "h264"]), "Format of small copies"),
        "thumb_quality": pick(json!([240, 320, 480, 640]), "Thumbnail quality"), "cache_limit": num(0.0, 2000.0, "Working files, in GB, 0 for no limit"),
        "drop_over": pick(json!(["above", "cover"]), "What happens when a clip is dropped or pasted onto others: it goes on a free track above, or covers them"),
        "video_ask": on("Ask the user how to use each video they import: a part, trimmed, or whole"), "import_details": on("Show the import options before files are added"),
        "media_view": pick(json!(["grid", "list", "film", "sheet"]), "Media view"), "media_sort": pick(json!(["name", "date", "duration", "size", "resolution", "rating"]), "Media order"), "media_down": on("Media in reverse order"), "media_size": num(64.0, 260.0, "Media thumbnail size"),
        "ai_local": on("Study media on this computer"), "ai_priority": pick(json!(["low", "normal", "high"]), "Speed of that study"),
        "ai_kinds": {"type": "array", "items": {"enum": ["scenes", "objects", "audio", "quality", "transcript"]}, "description": "What is studied"}
    })
}
/// Checks a value against its entry in [`options`].
fn fits(k: &str, o: &Value, v: &Value) -> Result<()> {
    let bad = |m: String| invalid(format!("{k} {m}. Nothing was changed."));
    if let Some(l) = o["enum"].as_array() { return if l.iter().any(|x| x == v || (x.is_number() && x.as_f64() == v.as_f64())) { Ok(()) } else { bad(format!("must be one of {}", o["enum"])) }; }
    match o["type"].as_str().unwrap_or("") {
        "boolean" if v.is_boolean() => Ok(()),
        "number" => match v.as_f64() { Some(x) if x >= o["minimum"].as_f64().unwrap_or(f64::MIN) && x <= o["maximum"].as_f64().unwrap_or(f64::MAX) => Ok(()), _ => bad(format!("must be a number from {} to {}", o["minimum"], o["maximum"])) },
        "string" if v.as_str().is_some_and(|s| s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())) => Ok(()),
        "array" => match v.as_array() { Some(l) if l.iter().all(|x| o["items"]["enum"].as_array().is_some_and(|e| e.contains(x))) => Ok(()), _ => bad(format!("must be a list of {}", o["items"]["enum"])) },
        t => bad(format!("must be a {t}")),
    }
}

fn existing(p: &str, kinds: &[&str]) -> Result<()> {
    let f = Path::new(p);
    if !f.is_absolute() || !f.is_file() || !kinds.contains(&keo_media::probe::ext(p).as_str()) { return invalid(format!("{p} is not a {} file on this computer. Use the full path.", kinds.join(" or "))); }
    Ok(())
}
/// The useful part of a command's answer, without the whole project.
fn brief(v: Value) -> Value {
    if v["open"].is_null() { return if v.is_null() { json!("Done") } else { v }; }
    let mut o = Map::new();
    for k in ["message", "created"] { if !v[k].is_null() { o.insert(k.into(), v[k].clone()); } }
    if o.is_empty() { json!("Done") } else { Value::Object(o) }
}

/// Runs a tool from this file, or says it is not one of them.
pub fn tool(e: &'static Engine, name: &str, a: &Value, who: &str) -> Option<Reply> {
    if !list().iter().any(|t| t.name == name) { return None; }
    Some(act(e, name, a, who).map(|(v, i)| (match v { Value::String(s) if s.starts_with('{') => s, v => v.to_string() }, i)))
}
fn act(e: &'static Engine, name: &str, a: &Value, who: &str) -> Result<(Value, Vec<Vec<u8>>)> {
    let need = |k: &str| a[k].as_str().filter(|s| !s.trim().is_empty()).map(str::to_string).ok_or_else(|| KeoError::Invalid(format!("{k} is missing")));
    let many = |k: &str| -> Result<Vec<String>> { let v = ids(a, k); if v.is_empty() { invalid(format!("{k} is missing")) } else { Ok(v) } };
    // New clips are always reported, so the next step can use them.
    let now = || -> std::collections::HashSet<String> { e.project().map(|p| p.seq().tracks.iter().flat_map(|t| t.clips.iter().map(|c| c.id.clone())).collect()).unwrap_or_default() };
    let go = |cmd: &str, v: Value| -> Result<Value> {
        let old = now();
        let r = brief(run(e, cmd, &v)?);
        let new: Vec<String> = now().difference(&old).cloned().collect();
        Ok(if new.is_empty() || !r["created"].is_null() { r } else if r.is_object() { let mut r = r; r["created"] = json!(new); r } else { json!({"created": new}) })
    };
    let task = |cmd: &str, v: Value| -> Result<Value> { Ok(json!(finish(run(e, cmd, &v)?)?.0)) };
    // Ids are checked first, so a wrong one is an error and not a quiet nothing.
    let clips = |l: &[String]| -> Result<()> { let p = e.project()?; for c in l { tools::clip(&p, c)?; } Ok(()) };
    let files = |l: &[String]| -> Result<()> { let p = e.project()?; for m in l { p.media(m).ok_or_else(|| KeoError::NotFound(format!("media {m}")))?; } Ok(()) };
    Ok((match name {
        // ---- The app ----
        "get_app" => {
            let (o, s, st, about) = (options(), settings::all(), run(e, "status", &json!({}))?, run(e, "about", &json!({}))?);
            let kept: Map<String, Value> = o.as_object().unwrap().keys().map(|k| (k.clone(), s[k].clone())).collect();
            let g = e.open.lock();
            json!({"version": about["version"], "graphics": about["gpu"], "computer": about["level"], "window": WINDOW.lock().clone(), "settings": kept,
                "project_open": g.is_some(), "waiting_ai_draft": g.as_ref().is_some_and(|o| o.draft.is_some()), "undo_list": g.as_ref().map(|o| o.history.labels().0.iter().rev().take(20).map(|s| s.to_string()).collect::<Vec<_>>()),
                "tasks": st["tasks"].as_array().into_iter().flatten().map(|t| json!({"task": t["id"], "title": t["title"], "state": t["state"], "progress": t["progress"]})).collect::<Vec<_>>(),
                "exports": st["exports"].as_array().into_iter().flatten().map(|t| json!({"task": t["id"], "name": t["name"], "state": t["state"], "file": t["options"]["path"]})).collect::<Vec<_>>()})
        }
        "change_settings" => {
            let (o, w) = (options(), a["settings"].as_object().filter(|m| !m.is_empty()).ok_or_else(|| KeoError::Invalid("settings is missing".into()))?);
            for (k, v) in w { if o[k].is_null() { return invalid(format!("{k} can only be changed by the user, in Settings. Nothing was changed.")); } fits(k, &o[k], v)?; }
            for (k, v) in w {
                if k == "quality" || k == "volume" { run(e, k, &json!({"value": v}))?; } else { run(e, "set", &json!({"key": k, "value": v}))?; }
            }
            CHANGES.fetch_add(1, Relaxed);
            json!({"changed": w})
        }
        "show_in_app" => {
            let one = |k: &str, l: &[&str]| -> Result<()> { match a[k].as_str() { Some(v) if !l.contains(&v) => invalid(format!("{k} must be one of {}", l.join(", "))), _ => Ok(()) } };
            one("panel", PANELS)?; one("dialog", DIALOGS)?; one("settings_page", PAGES)?;
            if !ids(a, "clip_ids").is_empty() { clips(&ids(a, "clip_ids"))?; }
            if !ids(a, "media_ids").is_empty() { files(&ids(a, "media_ids"))?; }
            if a["dialog"].is_string() && !["settings", "keys", "help", "about", "none"].contains(&a["dialog"].as_str().unwrap()) { e.project()?; }
            let mut v = a.clone();
            v["n"] = json!(COUNT.fetch_add(1, Relaxed) + 1);
            *SHOW.lock() = v;
            json!("Shown in the window")
        }
        "set_favorite" => {
            let (kind, id, on) = (need("kind")?, need("id")?, a["on"] != json!(false));
            let known = match kind.as_str() { "effect" => keo_effects::get(&id).is_some(), "transition" => keo_transitions::get(&id).is_some(), "text" => library::all()["texts"].as_array().is_some_and(|l| l.iter().any(|t| t["id"] == id)), "element" => keo_render::vector::ELEMENTS.iter().any(|x| x.id == id), "sound" => keo_audio::synth::SOUNDS.iter().any(|x| x.id == id), _ => false };
            if !known { return Err(KeoError::NotFound(format!("{kind} {id}"))); }
            let key = format!("{kind}:{id}");
            let mut l: Vec<Value> = settings::get("favorites").as_array().into_iter().flatten().filter(|x| **x != key).cloned().collect();
            if on { l.push(json!(key)); }
            run(e, "set", &json!({"key": "favorites", "value": l}))?;
            CHANGES.fetch_add(1, Relaxed);
            json!(if on { "Added to favourites" } else { "Removed from favourites" })
        }
        "list_plugins" => { let v = run(e, "plugins", &json!({}))?; json!(v["plugins"]) }
        "set_plugin" => { let id = need("plugin_id")?; if !run(e, "plugins", &json!({}))?["plugins"].as_array().into_iter().flatten().any(|p| p["id"] == id || p["manifest"]["id"] == id) { return Err(KeoError::NotFound("plugin".into())); } run(e, "plugin_enable", &json!({"id": id, "on": a["on"]}))?; CHANGES.fetch_add(1, Relaxed); json!("Done") }
        "add_font" => { let p = need("path")?; existing(&p, &["ttf", "otf", "ttc"])?; go("font_add", json!({"path": p}))? }
        "cancel_task" => {
            let id = need("task")?;
            if keo_export::queue().list().iter().any(|j| j.id == id) { run(e, "export_cancel", &json!({"id": id}))?; } else if tasks::list().iter().any(|t| t.id == id) { run(e, "task_cancel", &json!({"id": id}))?; } else { return Err(KeoError::NotFound("task".into())); }
            json!("Stopping")
        }
        "clear_cache" => go("cache_clear", json!({}))?,

        // ---- The project ----
        "change_project" => {
            let c = EditCommand::SetProject { name: a["name"].as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()), width: a["width"].as_u64().map(|v| v as u32), height: a["height"].as_u64().map(|v| v as u32), fps: a["fps"].as_f64().map(rate), background: a["background"].as_str().map(Into::into), template: None, export: None };
            let mut l = vec![c];
            if let Some(s) = a["sequence_id"].as_str() { l.push(EditCommand::OpenSequence { sequence_id: s.into() }); }
            e.commit(&format!("{who}: Project settings"), "", |p| ops::apply(p, &l))?;
            let p = e.project()?;
            json!({"name": p.name, "width": p.settings.width, "height": p.settings.height, "fps": p.settings.fps.fps(), "background": p.settings.background, "sequence": p.active_sequence, "sequences": p.sequences.iter().map(|s| json!({"id": s.id, "name": s.name})).collect::<Vec<_>>()})
        }
        "save_project_as" => { let f = keo_project::free_path(&need("name")?); let v = run(e, "save_as", &json!({"path": f}))?; json!({"saved": v["project"]["name"], "file": v["path"], "note": "This copy is now the open project"}) }
        "close_project" => { unsaved(e)?; run(e, "close", &json!({}))?; let mut v = json!({"home": true}); v["n"] = json!(COUNT.fetch_add(1, Relaxed) + 1); *SHOW.lock() = v; json!("Closed") }
        "list_versions" => run(e, "versions", &json!({}))?,
        "save_version" => json!({"version": run(e, "version_add", &json!({"name": need("name")?}))?}),
        "restore_version" => { go("version_restore", json!({"id": need("version_id")?}))?; json!("Restored. Undo brings the later work back.") }
        "pack_project" => { let p = e.project()?; let f = made("Exports", a["name"].as_str().unwrap_or(&p.name), "keoz")?; task("archive", json!({"path": f, "media": a["files"].as_str().unwrap_or("all")}))? }

        // ---- Clips and looks ----
        "copy_clips" => { let l = many("clip_ids")?; clips(&l)?; let o = { let p = e.project()?; let v: Vec<PastedClip> = p.seq().tracks.iter().flat_map(|t| t.clips.iter().filter(|c| l.contains(&c.id)).map(|c| PastedClip { track_id: t.id.clone(), clip: c.clone() })).collect(); e.commit(&format!("{who}: Copy clips"), "", |p| ops::apply(p, &[EditCommand::PasteClips { clips: v, start: a["to_frame"].as_i64().unwrap_or(0).max(0), track_id: None, mode: Default::default() }]))? }; json!({"created": o.created}) }
        "copy_look" => {
            let (from, l) = (need("from_clip_id")?, many("clip_ids")?); clips(&l)?;
            let p = e.project()?; let c = tools::clip(&p, &from)?.clone();
            e.commit(&format!("{who}: Copy look"), "", |p| { let mut q = p.clone(); for id in &l { q = crate::look_onto(&q, id, &c.effects, &c.grade)?; } Ok((q, ())) })?; json!("Done")
        }
        "save_look" => { let c = need("clip_id")?; let v = run(e, "look_save", &json!({"clip": c, "name": need("name")?}))?; CHANGES.fetch_add(1, Relaxed); json!({"look": v.as_array().and_then(|l| l.last()).map(|x| x["id"].clone())}) }
        "apply_look" => { let l = many("clip_ids")?; clips(&l)?; go("look_apply", json!({"id": need("look_id")?, "clips": l}))? }
        "freeze_frame" => go("freeze", json!({"clip": need("clip_id")?, "frame": a["frame"].as_i64().ok_or_else(|| KeoError::Invalid("frame is missing".into()))?}))?,
        "save_frame" => { let p = e.project()?; let f = made("Exports", a["name"].as_str().unwrap_or(&p.name), "png")?; let v = run(e, "save_frame", &json!({"frame": a["frame"], "path": f}))?; json!({"file": v["path"]}) }
        "add_scene" => go("add_scene", json!({"id": need("scene")?, "start": a["start"].as_i64().unwrap_or(0).max(0), "duration": a["duration"]}))?,
        "mark_beats" => task("beat_markers", json!({"music": need("music_clip_id")?}))?,
        "hide_tracked" => go("track_hide", json!({"clip": need("clip_id")?, "tracking": a["tracking"].as_str().unwrap_or(""), "effect": if a["style"] == "blur" { "gaussian_blur" } else { "pixelate" }, "width": a["width"], "height": a["height"]}))?,
        "text_behind_person" => go("text_behind", json!({"clip": need("clip_id")?}))?,
        "delete_tracking" => { let (c, t) = (need("clip_id")?, need("tracking")?); let p = e.project()?; if !tools::clip(&p, &c)?.tracking.iter().any(|x| x.id == t) { return Err(KeoError::NotFound("tracking".into())); } go("track_delete", json!({"clip": c, "tracking": t}))? }
        "import_captions" => { let p = need("path")?; existing(&p, &["srt", "vtt"])?; go("srt_import", json!({"path": p, "style": a["style"].as_str().unwrap_or("subtitle")}))? }
        "export_captions" => { let p = e.project()?; let f = made("Exports", a["name"].as_str().unwrap_or(&p.name), if a["format"] == "vtt" { "vtt" } else { "srt" })?; run(e, "srt_export", &json!({"track": need("track_id")?, "path": f}))?; json!({"file": f}) }

        // ---- Media ----
        "get_media" => {
            let id = need("media_id")?; files(std::slice::from_ref(&id))?;
            let p = e.project()?; let m = p.media(&id).unwrap();
            json!({"media": {"id": m.id, "name": m.name, "kind": m.kind, "seconds": m.duration, "fps": m.fps, "width": m.width, "height": m.height, "sound": m.has_audio, "codec": m.codec, "file": m.path, "missing": m.offline, "small_copy": m.proxy.is_some(), "folder": m.bin.as_ref().and_then(|b| p.bins.iter().find(|x| x.id == *b)).map(|b| b.name.clone()), "rating": m.rating, "favorite": m.favorite, "label": m.label, "notes": m.notes, "tags": m.tags.iter().filter_map(|t| p.tags.iter().find(|x| x.id == *t)).map(|t| t.name.clone()).collect::<Vec<_>>()},
                "details": run(e, "media_details", &json!({"media": id}))?, "study": run(e, "media_analysis", &json!({"media": id})).unwrap_or_default(), "used_by": run(e, "media_reveal", &json!({"media": id}))?["clips"]})
        }
        "search_media" => run(e, "media_search", &json!({"query": need("query")?, "limit": a["limit"].as_u64().unwrap_or(20).clamp(1, 60)}))?,
        "view_media" => {
            if settings::get("mcp_frames") != json!(true) { return invalid("The user has not allowed pictures to be seen. They can turn on \"Let it see frames\" on the KEO MCP page."); }
            let id = need("media_id")?; files(std::slice::from_ref(&id))?;
            let p = e.project()?; let m = p.media(&id).unwrap();
            if !m.is_visual() { return invalid("That is a sound file"); }
            let mut t: Vec<f64> = a["seconds"].as_array().into_iter().flatten().filter_map(Value::as_f64).take(6).collect();
            if t.is_empty() { t = if m.is_still() { vec![0.0] } else { (0..4).map(|i| m.duration * (i as f64 + 0.5) / 4.0).collect() }; }
            let v = t.iter().map(|s| library::media_thumb(m, s.clamp(0.0, m.duration.max(0.0)))).collect::<Result<Vec<_>>>()?;
            return Ok((json!({"media_id": id, "seconds": t}), v));
        }
        "organize_media" => {
            let l = many("media_ids")?; files(&l)?;
            if l.len() > 1 && a["name"].is_string() { return invalid("Rename one file at a time"); }
            if a["rating"].as_u64().is_some_and(|r| r > 5) { return invalid("rating goes from 0 to 5"); }
            e.commit(&format!("{who}: Organise media"), "", |p| {
                let mut p = p.clone();
                let bin: Option<Option<String>> = match a["folder"].as_str().map(str::trim) {
                    None => None, Some("") => Some(None),
                    Some(n) => Some(Some(match p.bins.iter().find(|b| b.name.eq_ignore_ascii_case(n)) { Some(b) => b.id.clone(), None => { let (q, o) = ops::apply(&p, &[EditCommand::AddBin { name: n.into(), parent: None }])?; p = q; o.created.first().cloned().unwrap_or_default() } })),
                };
                let tag = |k: &str| ids(a, k);
                let gone: Vec<String> = tag("remove_tags").iter().filter_map(|n| p.tags.iter().find(|t| t.name.eq_ignore_ascii_case(n)).map(|t| t.id.clone())).collect();
                let mut c: Vec<EditCommand> = l.iter().map(|m| EditCommand::UpdateMedia { media_id: m.clone(), name: a["name"].as_str().map(Into::into), bin: bin.clone(), favorite: a["favorite"].as_bool(), label: a["label"].as_str().map(|s| Some(s.to_string()).filter(|s| !s.is_empty())), rating: a["rating"].as_u64().map(|r| r as u8), notes: a["notes"].as_str().map(Into::into), poster: None, marks: None, proxy_off: None }).collect();
                if !tag("add_tags").is_empty() || !gone.is_empty() { c.push(EditCommand::TagMedia { media_ids: l.clone(), add: tag("add_tags"), remove: gone }); }
                if let Some(n) = a["collection"].as_str().map(str::trim).filter(|n| !n.is_empty()) {
                    match p.collections.iter().find(|c| c.name.eq_ignore_ascii_case(n)) {
                        Some(x) if x.smart() => return invalid("That collection fills itself from rules"),
                        Some(x) => { let mut i = x.items.clone(); for m in &l { if !i.contains(m) { i.push(m.clone()); } } c.push(EditCommand::UpdateCollection { collection_id: x.id.clone(), name: None, description: None, color: None, items: Some(i), rules: None, all: None }); }
                        None => c.push(EditCommand::AddCollection { collection: serde_json::from_value(json!({"id": new_id("col"), "name": n, "items": l}))? }),
                    }
                }
                ops::apply(&p, &c)
            })?;
            media::changed();
            json!("Done")
        }
        "remove_media" => { let l = many("media_ids")?; files(&l)?; e.commit(&format!("{who}: Remove from project"), "", |p| ops::apply(p, &[EditCommand::RemoveMedia { media_ids: l.clone() }]))?; json!("Removed from the project. The files are still on the computer, and undo brings them back.") }
        "relink_media" => { let (m, p) = (need("media_id")?, need("path")?); files(std::slice::from_ref(&m))?; if !crate::is_media(&p) { return invalid(format!("{p} is not a media file on this computer")); } go("relink", json!({"media": m, "path": p}))? }
        "find_missing_media" => { let d = need("folder")?; if !Path::new(&d).is_absolute() || !Path::new(&d).is_dir() { return invalid("folder must be the full path of a folder on this computer"); } go("relink_folder", json!({"path": d}))? }
        "copy_media_into_project" => { let l = many("media_ids")?; files(&l)?; let v = run(e, "media_consolidate", &json!({"media": l}))?; if v["task"].is_string() { json!(finish(v)?.0) } else { brief(v) } }
        "make_small_copies" => { let l = many("media_ids")?; files(&l)?; if a["remove"] == json!(true) { go("media_proxies_delete", json!({"media": l}))? } else { task("media_proxies", json!({"media": l}))? } }
        "study_media" => { let l = many("media_ids")?; files(&l)?; let r = task("media_analyse", json!({"media": l, "kinds": a["kinds"]}))?; if a["add_tags"] == json!(true) && !r.as_str().unwrap_or("").contains("still_running") { let t = go("media_autotag", json!({"media": l}))?; json!({"studied": l.len(), "tags": t["message"]}) } else { r } }
        "extract_audio" => task("media_extract_audio", json!({"media": need("media_id")?}))?,
        "find_duplicates" => task("media_duplicates", json!({}))?,
        "media_storage" => run(e, "media_storage", &json!({}))?,
        "preview_media" => {
            if a["close"] == json!(true) { go("source_close", json!({}))? } else {
                let m = need("media_id")?; files(std::slice::from_ref(&m))?;
                run(e, "source_open", &json!({"media": m, "seconds": a["seconds"]}))?;
                if a["play"] == json!(true) { run(e, "source_play", &json!({"on": true}))?; }
                json!("Open in the player")
            }
        }
        "play_sound" => go("audition", if let Some(s) = a["sound"].as_str() { json!({"sound": s}) } else if let Some(m) = a["media_id"].as_str() { json!({"media": m}) } else { json!({}) })?,

        // ---- Templates ----
        "get_template" => run(e, "template", &json!({"id": need("template_id")?}))?["template"].clone(),
        "preview_template" => if a["stop"] == json!(true) { go("template_demo_end", json!({}))? } else { e.project()?; task("template_demo", json!({"id": need("template_id")?}))? },
        "copy_template" => { let v = run(e, "template_copy", &json!({"id": need("template_id")?, "name": need("name")?}))?; json!({"template_id": v["id"], "version": v["version"], "note": "A draft. Change it with save_template."}) }
        "save_template" => {
            let v = run(e, "template_save", &json!({"template": a["template"]}))?;
            if a["publish"] == json!(true) { run(e, "template_status", &json!({"id": v["id"], "version": v["version"], "status": "published"}))?; }
            json!({"template_id": v["id"], "version": v["version"], "published": a["publish"] == json!(true)})
        }
        _ => return invalid(format!("There is no tool called {name}")),
    }, vec![]))
}
/// 23.976, 29.97 and 59.94 are exact fractions.
pub fn rate(f: f64) -> keo_core::Rational { let n = f.round(); if (f - n).abs() > 0.01 && (f * 1.001 - n).abs() < 0.01 { keo_core::Rational::new(n as u32 * 1000, 1001) } else { keo_core::Rational::new(n.max(1.0) as u32, 1) } }
/// Choices for export_video beyond the name and size.
pub fn export_options(a: &Value, name: &str) -> Result<Value> {
    let codec = a["codec"].as_str().unwrap_or("h264");
    let ext = match codec { "prores" => "mov", "gif" => "gif", "sound" => if a["container"] == "wav" { "wav" } else { "m4a" }, _ => a["container"].as_str().unwrap_or("mp4") };
    if !["mp4", "mov", "gif", "m4a", "wav"].contains(&ext) || (!["gif", "sound"].contains(&codec) && !["mp4", "mov"].contains(&ext)) { return invalid("container must be mp4 or mov, or m4a or wav for sound"); }
    if !keo_export::formats().iter().any(|f| json!(f.codec) == json!(codec)) { return invalid(format!("This computer cannot make {codec}. See list_library with kind export_formats.")); }
    let path: PathBuf = made("Exports", name, ext)?;
    let mut o = json!({"path": path, "container": ext, "codec": codec, "height": a["height"].as_u64().unwrap_or(if codec == "gif" { 480 } else { 1080 }), "bitrate": a["bitrate_kbps"].as_u64().unwrap_or(0), "audio": a["sound"] != json!(false)});
    if codec == "gif" && a["fps"].is_null() { o["fps"] = json!(rate(15.0)); }
    if let Some(f) = a["fps"].as_f64() { o["fps"] = json!(rate(f)); }
    if let (Some(x), Some(y)) = (a["from"].as_i64(), a["to"].as_i64()) { if y <= x { return invalid("to must be after from"); } o["range"] = json!([x, y]); }
    Ok(o)
}
/// Move the player: position, playing, loop and volume.
pub fn player(e: &'static Engine, a: &Value) -> Result<Value> {
    if a["loop"] == json!([]) || a["loop"] == json!(false) { run(e, "loop", &json!({"range": null}))?; } else if let Some(l) = a["loop"].as_array() { if l.len() != 2 { return invalid("loop is a first and a last frame"); } run(e, "loop", &json!({"range": l}))?; }
    if let Some(v) = a["volume"].as_f64() { run(e, "volume", &json!({"value": v}))?; CHANGES.fetch_add(1, Relaxed); }
    if let Some(f) = a["frame"].as_i64() { run(e, "seek", &json!({"frame": f.max(0)}))?; }
    if a["play"].is_boolean() { run(e, "play", &json!({"on": a["play"]}))?; }
    let s = run(e, "status", &json!({}))?;
    Ok(json!({"frame": s["frame"], "playing": s["playing"]}))
}

/// Put together once: the tools never change while the app runs.
fn list() -> &'static [Tool] { static L: std::sync::OnceLock<Vec<Tool>> = std::sync::OnceLock::new(); L.get_or_init(tools) }
pub(super) fn tools() -> Vec<Tool> {
    let t = |name, about, reads, p: Value, r: &[&str]| Tool { name, about, reads, input: json!({"type": "object", "properties": p, "required": r}) };
    let (s, i, n, b) = (json!({"type": "string"}), json!({"type": "integer"}), json!({"type": "number"}), json!({"type": "boolean"}));
    let l = json!({"type": "array", "items": {"type": "string"}, "minItems": 1});
    let some = json!({"type": "array", "items": {"type": "string"}});
    vec![
        t("get_app", "Read the app itself: its settings, the open panel, what the user has selected, running tasks, exports and the undo list.", true, json!({}), &[]),
        t("change_settings", "Change app settings. Permissions, accounts and folders can only be changed by the user.", false, json!({"settings": {"type": "object", "properties": options(), "additionalProperties": false}}), &["settings"]),
        t("show_in_app", "Show something in the window: open a panel, select clips or media, open or close a dialog, or fit the timeline.", false, json!({"panel": {"enum": PANELS}, "clip_ids": some, "media_ids": some, "dialog": {"enum": DIALOGS}, "settings_page": {"enum": PAGES}, "fit_timeline": b}), &[]),
        t("set_favorite", "Add an effect, filter (kind effect), transition, text style, element or sound to the user's favourites, or remove it.", false, json!({"kind": {"enum": ["effect", "transition", "text", "element", "sound"]}, "id": s, "on": b}), &["kind", "id"]),
        t("list_plugins", "List installed plugins.", true, json!({}), &[]),
        t("set_plugin", "Turn an installed plugin on or off.", false, json!({"plugin_id": s, "on": b}), &["plugin_id", "on"]),
        t("add_font", "Add a font file to KEO Studio.", false, json!({"path": s}), &["path"]),
        t("cancel_task", "Stop a running task or export.", false, json!({"task": s}), &["task"]),
        t("clear_cache", "Remove working files such as thumbnails. They are made again when needed.", false, json!({}), &[]),
        t("change_project", "Change the project's name, frame size, frame rate or background colour, or open another of its sequences. Returns the result.", false, json!({"name": s, "width": i, "height": i, "fps": n, "background": s, "sequence_id": s}), &[]),
        t("save_project_as", "Save the project under a new name and carry on in the copy.", false, json!({"name": s}), &["name"]),
        t("close_project", "Close the project and show the start page. Unsaved work stops this.", false, json!({}), &[]),
        t("list_versions", "List the saved versions and recovery copies of the open project.", true, json!({}), &[]),
        t("save_version", "Keep the project as it is now as a named version.", false, json!({"name": s}), &["name"]),
        t("restore_version", "Go back to a version. This can be undone.", false, json!({"version_id": s}), &["version_id"]),
        t("pack_project", "Put the project and its files in one .keoz file in the Exports folder, to go on editing on another device. files: all, only what the timeline uses, or none.", false, json!({"name": s, "files": {"enum": ["all", "used", "none"], "description": "Which media goes along"}}), &[]),
        t("copy_clips", "Copy clips with everything on them to another time.", false, json!({"clip_ids": l, "to_frame": i}), &["clip_ids", "to_frame"]),
        t("copy_look", "Give clips the effects and colour of another clip.", false, json!({"from_clip_id": s, "clip_ids": l}), &["from_clip_id", "clip_ids"]),
        t("save_look", "Save a clip's effects and colour as a look for every project. A title or caption also saves its text style, which then works as a style for new captions.", false, json!({"clip_id": s, "name": s}), &["clip_id", "name"]),
        t("apply_look", "Use a saved look on clips. Ids come from list_library with kind saved_looks.", false, json!({"look_id": s, "clip_ids": l}), &["look_id", "clip_ids"]),
        t("freeze_frame", "Hold a clip on one timeline frame as a still picture.", false, json!({"clip_id": s, "frame": i}), &["clip_id", "frame"]),
        t("save_frame", "Save one timeline frame as a PNG in the Exports folder.", false, json!({"frame": i, "name": s}), &["frame"]),
        t("add_scene", "Place a built-in background scene on the timeline.", false, json!({"scene": s, "start": i, "duration": i}), &["scene", "start"]),
        t("mark_beats", "Put a marker on every beat of a music clip.", false, json!({"music_clip_id": s}), &["music_clip_id"]),
        t("text_behind_person", "Put a title or element behind the person in the footage under it. The person is cut out and copied onto a new track above it.", false, json!({"clip_id": s}), &["clip_id"]),
        t("hide_tracked", "Cover the area followed by a tracking, such as a number plate.", false, json!({"clip_id": s, "tracking": s, "style": {"enum": ["pixelate", "blur"]}, "width": n, "height": n}), &["clip_id"]),
        t("delete_tracking", "Remove a tracking from a clip.", false, json!({"clip_id": s, "tracking": s}), &["clip_id", "tracking"]),
        t("import_captions", "Add captions from an SRT or VTT file.", false, json!({"path": s, "style": s}), &["path"]),
        t("export_captions", "Save a caption track as an SRT or VTT file in the Exports folder.", false, json!({"track_id": s, "name": s, "format": {"type": "string", "enum": ["srt", "vtt"]}}), &["track_id"]),
        t("get_media", "Everything known about one media file, and which clips use it.", true, json!({"media_id": s}), &["media_id"]),
        t("search_media", "Search the project's media by name, tag, what is seen or what is said. Study media first for the last two.", true, json!({"query": s, "limit": i}), &["query"]),
        t("view_media", "Look at small pictures from a media file. Works only if the user has allowed it.", true, json!({"media_id": s, "seconds": {"type": "array", "items": {"type": "number"}, "maxItems": 6}}), &["media_id"]),
        t("organize_media", "Rename, rate, label, tag or favourite media, or put it in a folder or collection of the project. New folders and collections are made by name. An empty folder or label clears it.", false, json!({"media_ids": l, "name": s, "folder": s, "collection": s, "label": s, "rating": {"type": "integer", "minimum": 0, "maximum": 5}, "favorite": b, "notes": s, "add_tags": some, "remove_tags": some}), &["media_ids"]),
        t("remove_media", "Take media and its clips out of the project. The files stay on the computer.", false, json!({"media_ids": l}), &["media_ids"]),
        t("relink_media", "Point missing media at its file.", false, json!({"media_id": s, "path": s}), &["media_id", "path"]),
        t("find_missing_media", "Look for all missing media in a folder.", false, json!({"folder": s}), &["folder"]),
        t("copy_media_into_project", "Copy media files into the project's own folder. The originals stay where they are.", false, json!({"media_ids": l}), &["media_ids"]),
        t("make_small_copies", "Make small copies (proxies) of videos for smoother playback, or remove them.", false, json!({"media_ids": l, "remove": b}), &["media_ids"]),
        t("study_media", "Study media on this computer so it can be searched: shots, objects, speech, sound and quality. Can add tags from what was found.", false, json!({"media_ids": l, "kinds": {"type": "array", "items": {"enum": ["scenes", "objects", "audio", "quality", "transcript"]}}, "add_tags": b}), &["media_ids"]),
        t("extract_audio", "Save a video's sound as its own media file.", false, json!({"media_id": s}), &["media_id"]),
        t("find_duplicates", "Look for the same file in the project more than once. Nothing is removed.", true, json!({}), &[]),
        t("media_storage", "Where the project's media is kept and how much space it takes.", true, json!({}), &[]),
        t("preview_media", "Open a media file in the player, or close it.", false, json!({"media_id": s, "seconds": n, "play": b, "close": b}), &[]),
        t("play_sound", "Let the user hear a built-in sound or a media file. Without either, it stops.", false, json!({"sound": s, "media_id": s}), &[]),
        t("get_template", "Read a template in full.", true, json!({"template_id": s}), &["template_id"]),
        t("preview_template", "Play a template with sample footage, or stop.", false, json!({"template_id": s, "stop": b}), &[]),
        t("copy_template", "Make a copy of a template that can be changed.", false, json!({"template_id": s, "name": s}), &["template_id", "name"]),
        t("save_template", "Save a changed copy of a template, in the form get_template gives, and optionally publish it to the user's library.", false, json!({"template": {"type": "object"}, "publish": b}), &["template"]),
    ]
}
