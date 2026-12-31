//! Preferences. Credentials are never stored here.
use keo_core::{invalid, Result};
use keo_project::store;
use serde_json::{json, Map, Value};

fn defaults() -> Value {
    let mut d = first();
    d.as_object_mut().unwrap().extend(json!({
    // Workspace
    "accent": "#2f7cf6", "guides": "none", "safe_area": false, "motion_path": true, "power": "auto", "previews": "auto",
    // Ask GitHub for a newer version when the app opens
    "updates": true,
    // The user's look, and what new things start with
    "shade": "charcoal", "corners": "soft", "app_font": "", "clip_colors": {}, "examples": true, "start_with": "home", "follow_play": true, "dark_play": false,
    "still_seconds": 5.0, "title_seconds": 4.0, "transition_seconds": 0.6,
    // Speech and translation on this computer
    "listen_with": "best", "add_translator": true, "translate_with": "", "translate_to": "ta",
    // AI apps on this computer
    "mcp": false, "mcp_frames": false }).as_object().unwrap().clone());
    d
}
fn first() -> Value { json!({ "autosave": 30, "quality": 0, "proxies": true, "auto_proxies": true, "volume": 1.0, "snapping": true, "auto_key": false, "effort": "medium", "new_width": 1920, "new_height": 1080, "new_fps": 30, "caption_words": 7, "caption_style": "caption_box", "caption_letters": "own", "spoken": "", "keys": {}, "favorites": [], "ripple_trim": false, "presets": [], "colors": [], "looks": [], "onboarded": false, "timeline_height": 300, "scale": 1.0, "record": {}, "workspace": {}, "layouts": [], "curves": [], "move_linked": true, "safe_app": "all", "export_folder": "",
    // Media
    "import_options": {}, "video_ask": true, "drop_over": "above", "import_details": false, "media_view": "grid", "media_size": 116, "media_sort": "name", "media_down": false, "thumb_quality": 320, "cache_folder": "", "cache_limit": 0, "projects_folder": "",
    "proxy_size": 960, "proxy_codec": "mjpeg", "proxy_folder": "", "ai_local": true, "ai_model": "auto", "ai_priority": "normal", "ai_kinds": ["scenes", "objects", "audio", "quality"], "speech_language": "en-US" }) }
pub fn get(k: &str) -> Value { match store().get(k) { Value::Null => defaults()[k].clone(), v => v } }
pub fn put(k: &str, v: Value) -> Result<()> { store().set(k, &v) }
pub fn all() -> Value { let mut m = Map::new(); for k in defaults().as_object().unwrap().keys() { m.insert(k.clone(), get(k)); } m.insert("provider".into(), get("provider")); Value::Object(m) }
/// Settings the interface may write.
pub fn set(k: &str, v: Value) -> Result<()> {
    let own = defaults().get(k).is_some() || k == "provider" || ["consent.", "frames.", "model."].iter().any(|p| k.starts_with(p));
    if !own { return invalid(format!("Unknown setting {k}")); }
    if k.ends_with("_folder") { let p = v.as_str().unwrap_or(""); if !p.is_empty() && !std::path::Path::new(p).is_dir() { return invalid("That folder does not exist"); } }
    if v.to_string().len() > 2_000_000 { return invalid("That is too large to save"); }
    put(k, v)?;
    apply();
    Ok(())
}
/// Things the user made or allowed, which "original settings" leaves alone.
const KEPT: &[&str] = &["favorites", "presets", "colors", "looks", "layouts", "curves", "onboarded", "record", "mcp", "mcp_frames", "timeline_height", "volume", "provider"];
pub fn reset() -> Result<()> { for (k, v) in defaults().as_object().unwrap() { if !KEPT.contains(&k.as_str()) { put(k, v.clone())?; } } apply(); Ok(()) }
/// Hand the settings that other parts keep a copy of to them.
pub fn apply() {
    let dir = |k: &str| get(k).as_str().filter(|s| !s.is_empty()).map(Into::into);
    keo_core::set_cache_folder(dir("cache_folder")); keo_core::set_projects_folder(dir("projects_folder"));
    keo_core::machine::choose(get("power").as_str().unwrap_or("auto"));
    keo_local_ai::speech::prefer_fast(get("listen_with") == "fast");
    keo_timeline::ops::set_still_seconds(get("still_seconds").as_f64().unwrap_or(5.0));
    keo_media::thumbs::set_quality(get("thumb_quality").as_u64().unwrap_or(320) as u32);
}
