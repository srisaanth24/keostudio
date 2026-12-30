//! Everything in the side panels: what exists, and real rendered pictures of it.
use keo_transitions::animation::{Animation, AnimationDef, Slot};
use crate::view::still;
use keo_core::{cache_dir, hash64, invalid, KeoError, Rational, Result};
use keo_media::decode::Source;
use keo_render::{demo, vector};
use keo_templates::{Footage, Request, Template};
use keo_timeline::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextPreset { pub id: String, pub name: String, pub category: String, #[serde(default)] pub y: f64, pub text: TextProps }
/// Texts and objects that came with this version.
const NEW_TEXTS: &[&str] = &["everest", "groovy", "arcade", "bubblegum", "blackletter", "magma", "ice_cut", "big_outline_fill", "sunset_bands", "stencil_crate", "velvet", "typed_dossier", "comic_boom", "sale_tag", "water_blue", "forest_ink", "trailer_gold", "space_far", "noir_shadow", "western", "horror_drip", "place_time", "vhs_label", "diner", "eighties_grid", "polaroid_note", "news_reel", "disco", "neon_green", "neon_outline", "neon_two", "neon_box", "lower_boxed_line", "lower_two_lines", "lower_glass", "lower_quote", "caption_yellow_big", "caption_neon", "caption_blocks", "caption_hot", "caption_mint", "caption_thin", "kinetic_drop", "kinetic_spin_letters", "kinetic_rumble", "kinetic_bounce_letters", "kinetic_number", "social_link", "social_part", "social_wait", "social_question"];
const NEW_OBJECTS: &[&str] = &["hexagon_flat", "quarter", "arch", "wave_block", "ring_half", "peaks", "steps", "arrow_swoosh", "arrow_around", "arrow_both_ways", "arrow_drawn_down", "arrow_triple", "box_drawn", "stars_drawn", "frame_film", "frame_scallop", "frame_arch", "frame_brackets", "frame_ticket_big", "frame_phone", "overlay_thirds", "overlay_radar", "overlay_speed", "overlay_bars_sound", "overlay_scale", "icon_wifi", "icon_battery", "icon_globe", "icon_compass", "icon_tent", "icon_tree", "icon_wave", "icon_snowflake", "icon_umbrella", "icon_bike", "icon_game", "icon_scissors", "icon_layers", "icon_wand", "icon_target", "icon_hourglass", "icon_shield", "sticker_vinyl", "sticker_boombox", "sticker_tv", "sticker_van", "sticker_smile", "sticker_rainbow", "sticker_postcard", "sticker_washi"];
pub fn text_presets() -> Vec<TextPreset> { serde_json::from_str(include_str!("../presets/text.json")).expect("text presets") }

pub fn all() -> Value {
    let strip = |v: Value, k: &str| { let mut v = v; if let Some(o) = v.as_object_mut() { o.remove(k); } v };
    let new = |mut v: Value, on: bool| { if on { v["new"] = json!(true); } v };
    json!({
        "effects": keo_effects::all().iter().map(|e| new(strip(json!(**e), "passes"), keo_effects::is_new(&e.id))).collect::<Vec<_>>(),
        "transitions": keo_transitions::all().iter().map(|e| new(strip(json!(**e), "code"), keo_transitions::is_new(&e.id))).collect::<Vec<_>>(),
        "animations": keo_transitions::animation::all().iter().map(|a| new(json!(a), keo_transitions::animation::is_new(a.id))).collect::<Vec<_>>(),
        "elements": vector::ELEMENTS.iter().map(|e| new(json!(e), NEW_OBJECTS.contains(&e.id))).collect::<Vec<_>>(), "sounds": keo_audio::synth::SOUNDS.iter().map(|s| json!({"id": s.id, "name": s.name, "category": s.category, "seconds": s.seconds, "bpm": s.bpm})).collect::<Vec<_>>(),
        "fonts": if vector::fonts_ready() { json!(vector::font_families()) } else { Value::Null }, "looks": keo_render::lut::BUILTIN.iter().map(|(i, n)| json!({"id": i, "name": n})).collect::<Vec<_>>(),
        "texts": text_presets().iter().map(|t| new(json!(t), NEW_TEXTS.contains(&t.id.as_str()))).collect::<Vec<_>>(), "graphics": graphics::GRAPHICS, "scenes": demo::SCENES, "backdrops": demo::BACKDROPS, "template_categories": keo_templates::CATEGORIES,
        "person_tools": keo_motion_tracking::vision::available(), "languages": crate::translate::languages(), "local_captions": keo_local_ai::speech::available(), "better_captions": keo_local_ai::speech::Better::ready(), "translator": keo_local_ai::translate::available(),
    })
}
/// The compact version for AI models.
pub fn for_ai(kind: &str) -> Value {
    match kind {
        "effects" | "filters" => keo_effects::all().iter().filter(|e| (e.group == "filter") == (kind == "filters")).map(|e| json!({"id": e.id, "name": e.name, "category": e.category, "group": e.group, "about": e.description, "params": e.params.iter().map(|p| json!([p.id, p.min, p.max, p.default])).collect::<Vec<_>>()})).collect(),
        "transitions" => keo_transitions::all().iter().map(|t| json!({"id": t.id, "name": t.name, "category": t.category, "directional": t.directional})).collect(),
        "animations" => keo_transitions::animation::all().iter().map(|a| json!({"id": a.id, "name": a.name, "category": a.category, "slots": if a.combo { json!(["combo"]) } else { json!(["in", "out"]) }, "seconds": a.seconds})).collect(),
        "elements" => vector::ELEMENTS.iter().map(|e| json!({"id": e.id, "category": e.category, "width": e.width, "height": e.height})).collect(),
        "graphics" => graphics::GRAPHICS.iter().map(|g| json!({"id": g.id, "name": g.name, "category": g.category, "about": g.about, "seconds": g.seconds, "lines": g.lines.iter().map(|l| json!({"for": l.0, "example": l.1})).collect::<Vec<_>>(), "up_to_eight_lines": g.more})).collect(),
        "sounds" => keo_audio::synth::SOUNDS.iter().map(|s| json!({"id": s.id, "name": s.name, "category": s.category, "seconds": s.seconds, "bpm": s.bpm})).collect(),
        "fonts" => json!(vector::font_families()),
        // The text of a style goes into add_text as it is, with other words.
        "text_styles" => text_presets().iter().map(|t| json!({"id": t.id, "name": t.name, "category": t.category, "text": t.text})).collect(),
        "scenes" => json!([demo::SCENES, demo::BACKDROPS].concat()),
        "saved_looks" => crate::settings::get("looks").as_array().into_iter().flatten().map(|l| json!({"id": l["id"], "name": l["name"], "kind": l["kind"]})).collect(),
        "export_formats" => json!(keo_export::formats()),
        _ => keo_render::lut::BUILTIN.iter().map(|(i, n)| json!({"lut": format!("builtin:{i}"), "name": n})).collect(),
    }
}
pub fn source(m: &MediaAsset) -> Source { Source { path: m.path.clone(), fps: if m.is_still() { 0.0 } else { m.fps }, duration: m.duration, width: m.width, height: m.height, seq: m.sequence.as_ref().map(|q| (q.pattern.clone(), q.start, q.count)) } }
pub fn sound(id: &str) -> Result<MediaAsset> {
    let mut a = keo_project::asset(&keo_audio::synth::file(id)?.to_string_lossy())?;
    a.name = keo_audio::synth::SOUNDS.iter().find(|s| s.id == id).map(|s| s.name).unwrap_or(id).into();
    Ok(a)
}
pub fn scene_asset(scene: &str) -> Result<MediaAsset> { let mut a = keo_project::asset(&demo::file(scene)?.to_string_lossy())?; a.name = format!("{}{}", scene[..1].to_uppercase(), &scene[1..]); Ok(a) }

macro_rules! photos { ($($n:literal),*) => { &[$(($n, include_bytes!(concat!("../assets/", $n, ".jpg")))),*] } }
/// Pictures only used in previews, never named like a built-in scene: made-up people and places, one for each kind of tool. "dim" ones stand behind text.
const PHOTOS: &[(&str, &[u8])] = photos!("sample", "sample_green", "leap", "rain", "ridge_dim", "static", "scarf", "portrait", "portrait_dim", "curls", "cycle", "meadow", "boat", "taxi", "station", "stairs", "camera", "van", "dusk", "road_peak", "dark", "autumn", "neon", "freckles", "flags");
fn cover_asset(name: &str) -> Result<MediaAsset> {
    let Some((n, bytes)) = PHOTOS.iter().find(|p| p.0 == name) else { return scene_asset(name) };
    let f = cache_dir("scenes").join(format!("{n}_5.jpg"));
    if !f.exists() { let t = f.with_extension(keo_core::new_id("tmp")); std::fs::write(&t, bytes)?; std::fs::rename(t, &f)?; }
    keo_project::asset(&f.to_string_lossy())
}
/// Which picture an entry is shown on. A whole family shares one, so what differs between two pictures is the effect itself, and each family is known by its own.
fn cover(kind: &str, id: &str) -> &'static str {
    match kind {
        "look" => "dusk",
        "animation" => "camera",
        // These need something they can take out, or a sky.
        _ => match id { "chroma_key" => "sample_green", "luma_key" => "moon", "object_removal" | "sky_replacement" => "sample",
            // Lights that shine need lights, and small bright things need the dark.
            "star_filter" | "anamorphic" => "taxi", "god_rays" => "dusk", "starry_night" | "glitter" | "shooting_stars" | "fall_dandelion" | "embers" => "dark",
            _ => {
            let e = keo_effects::get(id);
            let (group, category) = e.as_ref().map(|e| (e.group.as_str(), e.category.as_str())).unwrap_or_default();
            if group == "filter" { return match category { "Portrait" | "Black and White" | "Two Colours" => "freckles", "Night" => "neon", "Scenery" | "Food" | "Fantasy" | "Cinema" => "flags", _ => "autumn" }; }
            // Some effects are only visible with a person in the picture.
            if e.as_ref().is_some_and(|e| e.needs_matte) { return "sample"; }
            match category {
                "Shake" => "leap", "Motion Shake" => "cycle", "Zoom" => "road_peak", "Motion" => "taxi", "Blur" => "rain", "Glitch" => "static", "Distortion" => "stairs", "Weather" => "boat", "Retro" => "van",
                "VFX" | "Light" => "dark", "Overlay" => "dusk", "Darkroom" | "Film" => "station", "Materials" | "Illustration" | "Stylize" => "curls", "Folk Art" | "Split" | "Color" => "scarf", _ => "sample",
            }
        } },
    }
}
/// The two pictures a transition goes between.
fn pair(category: &str) -> (&'static str, &'static str) {
    match category { "Camera" | "3D" => ("road_peak", "stairs"), "Glitch" | "Distort" => ("static", "taxi"), "Shake" | "Blocks" => ("leap", "scarf"), "Slide" | "Shapes" => ("boat", "scarf"), "Light" | "Film" => ("station", "dusk"), _ => ("van", "dusk") }
}
/// Settings that make an entry easier to understand on its cover.
fn cover_params(id: &str) -> std::collections::BTreeMap<String, f64> {
    let l: &[(&str, f64)] = match id { "object_removal" => &[("x", 0.2), ("y", 0.8), ("w", 0.31), ("h", 0.3), ("show", 1.0)], "sky_replacement" => &[("pick", 0.5), ("reach", 0.5)], _ => &[] };
    l.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}
/// One cover on the timeline for `frames`, with something behind it for effects that cut a hole.
fn on_cover(name: &str, frames: i64, behind: Option<&str>) -> Result<(Project, String)> {
    let mut p = Project::new("demo", ProjectSettings::default());
    for (i, n) in behind.into_iter().chain([name]).enumerate() {
        let a = cover_asset(n)?;
        let media_id = a.id.clone();
        let mut l = vec![EditCommand::AddMedia { asset: Box::new(a) }];
        if i > 0 { l.push(EditCommand::AddTrack { kind: TrackKind::Video, name: None, index: None }); }
        p = ops::apply(&p, &l)?.0;
        let track_id = p.seq().tracks.iter().filter(|t| t.kind == TrackKind::Video).next_back().map(|t| t.id.clone());
        p = ops::apply(&p, &[EditCommand::AddClip { media_id, track_id, start: 0, duration: Some(frames), source_in: None, mode: Default::default() }])?.0;
    }
    let c = p.seq().tracks.iter().filter(|t| t.kind == TrackKind::Video).next_back().and_then(|t| t.clips.first()).map(|c| c.id.clone()).unwrap_or_default();
    Ok((p, c))
}
/// Gets the slow first steps out of the way while the opening screen shows: Windows checks each program the first time it runs, and the graphics card needs a moment.
pub fn wake() {
    static ONE: std::sync::Once = std::sync::Once::new();
    ONE.call_once(|| { let _ = std::thread::Builder::new().name("keo-wake".into()).spawn(|| {
        // The window comes first.
        std::thread::sleep(std::time::Duration::from_millis(700));
        let probe = std::thread::spawn(|| { let _ = keo_media::quiet(keo_media::ffprobe_path()).arg("-version").output(); });
        let _ = keo_media::ffmpeg().arg("-version").output();
        let _ = probe.join();
        // One small picture compiles what every project needs.
        let _ = std::panic::catch_unwind(|| demo_project("sample").and_then(|(p, _)| small(&p, 0)));
    }); });
}
/// Compile an effect, transition or animation while the pointer rests on its tile, so a click shows it at once. Only the newest one waits.
pub fn prepare(kind: &str, id: &str) {
    use parking_lot::{Condvar, Mutex};
    static NEXT: Mutex<Option<(String, String)>> = Mutex::new(None);
    static WAKE: Condvar = Condvar::new();
    static T: std::sync::Once = std::sync::Once::new();
    *NEXT.lock() = Some((kind.into(), id.into()));
    WAKE.notify_one();
    T.call_once(|| { let _ = std::thread::Builder::new().name("keo-prepare".into()).spawn(|| loop {
        let (k, i) = { let mut n = NEXT.lock(); loop { if let Some(x) = n.take() { break x; } WAKE.wait(&mut n); } };
        // A mistake in a plugin is reported when its effect is drawn, not here.
        let _ = std::panic::catch_unwind(|| keo_render::prepare(&k, &i));
    }); });
}
fn demo_project(scene: &str) -> Result<(Project, String)> { on_cover(scene, 90, None) }
/// A template filled with KEO Studio's own scenes, ready to play.
pub fn template_demo(t: &Template, sounds: bool) -> Result<Project> {
    let order = hash64(&t.id) as usize;
    let n = demo::SCENES.len();
    let foot = (0..n).map(|i| Ok(Footage { asset: scene_asset(demo::SCENES[(order + i) % n])?, analysis: None, speech: vec![] })).collect::<Result<Vec<_>>>()?;
    let mut p = Project::new(&t.name, ProjectSettings::default());
    p.media = foot.iter().map(|f| f.asset.clone()).collect();
    let d = keo_templates::decide(t, &foot, &Request { seconds: t.seconds.min(30.0), ..Default::default() })?;
    let quiet = |id: &str| -> Result<MediaAsset> {
        if sounds { return sound(id); }
        let s = keo_audio::synth::SOUNDS.iter().find(|s| s.id == id).ok_or_else(|| KeoError::NotFound(id.into()))?;
        Ok(serde_json::from_value(json!({"id": keo_core::new_id("med"), "name": s.name, "path": format!("/{id}"), "kind": "audio", "duration": s.seconds, "has_audio": true}))?)
    };
    Ok(keo_templates::build(&p, t, &d, None, &quiet)?.project)
}
fn best_frame(p: &Project) -> i64 {
    // The middle of the first title shows a template best.
    p.seq().tracks.iter().rev().flat_map(|t| &t.clips).filter(|c| matches!(c.source, ClipSource::Text { .. })).min_by_key(|c| c.start).map(|c| c.start + c.duration / 2).unwrap_or(p.seq().duration() / 3)
}
/// Frames in a moving preview, side by side in one picture, and the size of each.
const STRIP: usize = 16;
const TILE: (usize, usize) = (224, 126);
/// For covers shown large.
const WIDE: (usize, usize) = (320, 180);
fn strip((w, h): (usize, usize), mut frame: impl FnMut(usize) -> Result<Vec<u8>>) -> Result<Vec<u8>> {
    let mut o = vec![0u8; w * h * STRIP * 4];
    for i in 0..STRIP {
        let f = frame(i)?;
        for y in 0..h { let to = (y * w * STRIP + i * w) * 4; o[to..to + w * 4].copy_from_slice(&f[y * w * 4..(y + 1) * w * 4]); }
    }
    keo_render::jpeg(&o, (w * STRIP) as u32, h as u32, 80)
}
fn small(p: &Project, frame: i64) -> Result<Vec<u8>> { still(p, frame, TILE.0 as u32, TILE.1 as u32) }
/// How different two pictures are, 0..255 on average.
fn change(a: &[u8], b: &[u8]) -> f64 { a.iter().zip(b).map(|(x, y)| x.abs_diff(*y) as u64).sum::<u64>() as f64 / a.len().max(1) as f64 }
/// Whether anything visibly moved, even something as small as a shooting star.
fn moves(a: &[u8], b: &[u8]) -> bool { a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(x, y)| (0..3).any(|k| x[k].abs_diff(y[k]) > 28)).count() * 1000 > a.len() / 4 }
/// Before and after, with a line sweeping between them.
fn wipe(before: &[u8], after: &[u8]) -> Result<Vec<u8>> {
    const AT: [f64; STRIP] = [0.0, 0.0, 0.0, 0.12, 0.3, 0.52, 0.74, 0.92, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.7, 0.3];
    let (w, h) = TILE;
    strip(TILE, |i| {
        let x = (AT[i] * w as f64) as usize;
        let mut o = before.to_vec();
        for y in 0..h { let r = y * w * 4; o[r..r + x * 4].copy_from_slice(&after[r..r + x * 4]); if x > 0 && x < w { for k in x.saturating_sub(1)..(x + 1).min(w) { o[r + k * 4..r + k * 4 + 4].fill(255); } } }
        Ok(o)
    })
}
/// An effect at work: played when it moves by itself, otherwise as before and after.
fn effect_strip(id: &str) -> Result<Vec<u8>> {
    let hole = ["chroma_key", "luma_key", "remove_background"].contains(&id);
    let (mut p, c) = on_cover(cover("effect", id), 48, hole.then_some("beach"))?;
    // Motion blur needs something that moves.
    if id == "motion_blur" { p = ops::apply(&p, &[EditCommand::SetAnimation { clip_id: c.clone(), slot: Slot::Combo, animation: Some(Animation::new("quake", 24)) }])?.0; }
    let with = |params| Ok::<_, KeoError>(ops::apply(&p, &[EditCommand::AddEffect { clip_id: c.clone(), effect: id.into(), params }])?.0);
    let mut q = with(cover_params(id))?;
    let plain = small(&p, 17)?;
    // Gentle effects are turned up, or they would not show in a picture this small.
    if cover_params(id).is_empty() && change(&plain, &small(&q, 17)?) < 5.0 {
        let e = keo_effects::get(id).ok_or_else(|| KeoError::NotFound(id.into()))?;
        let up = e.params.iter().filter(|p| ["amount", "radius", "size", "strength", "intensity", "density", "length", "distance", "blur"].contains(&p.id.as_str())).map(|p| (p.id.clone(), p.default + (p.max - p.default) * 0.45)).collect();
        q = with(up)?;
    }
    let f = [small(&q, 2)?, small(&q, 17)?, small(&q, 31)?];
    if id != "motion_blur" && !moves(&f[0], &f[1]) && !moves(&f[1], &f[2]) { return wipe(&plain, &f[1]); }
    strip(TILE, |i| small(&q, i as i64 * 3))
}
fn animation(id: &str) -> Result<(Slot, &'static AnimationDef)> {
    let (s, k) = id.split_once(':').unwrap_or(("in", id));
    let slot = match s { "in" => Slot::In, "out" => Slot::Out, "combo" => Slot::Combo, _ => return Err(KeoError::NotFound(id.into())) };
    Ok((slot, keo_transitions::animation::get(slot, k).ok_or_else(|| KeoError::NotFound(id.into()))?))
}
/// Previews drawn when the app was built, so opening Effects for the first time does not make the graphics card prepare hundreds of shaders.
/// Each is stored under the same number as in the cache, so one that no longer fits its effect is never shown.
mod pack {
    use std::{collections::HashMap, fs::File, io::{Read, Seek, SeekFrom}, sync::OnceLock};
    type Pack = (parking_lot::Mutex<File>, HashMap<u64, (u32, u32)>);
    fn open() -> Option<Pack> {
        let mut f = File::open(keo_local_ai::bundled("models", "previews.pack")?).ok()?;
        let end = f.metadata().ok()?.len();
        let mut h = [0u8; 8];
        f.read_exact(&mut h).ok()?;
        if &h[..4] != b"KPV1" { return None; }
        let n = u32::from_le_bytes(h[4..].try_into().ok()?) as usize;
        if 8 + n as u64 * 16 > end { return None; }
        let mut t = vec![0u8; n * 16];
        f.read_exact(&mut t).ok()?;
        let num = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let m = t.chunks_exact(16).map(|e| (u64::from_le_bytes(e[..8].try_into().unwrap()), (num(&e[8..]), num(&e[12..])))).filter(|(_, (a, l))| *a as u64 + *l as u64 <= end).collect();
        Some((parking_lot::Mutex::new(f), m))
    }
    fn all() -> Option<&'static Pack> { static P: OnceLock<Option<Pack>> = OnceLock::new(); P.get_or_init(open).as_ref() }
    /// `None` when the app came without the file.
    pub fn has(key: u64) -> Option<bool> { Some(all()?.1.contains_key(&key)) }
    pub fn get(key: u64) -> Option<Vec<u8>> {
        let (f, m) = all()?;
        let (at, len) = *m.get(&key)?;
        let mut b = vec![0u8; len as usize];
        let mut f = f.lock();
        f.seek(SeekFrom::Start(at as u64)).ok()?;
        f.read_exact(&mut b).ok()?;
        Some(b)
    }
}
/// The number a picture is stored under. It changes when anything the picture is made from changes.
fn key(kind: &str, id: &str, moving: bool) -> Result<u64> {
    let def = match kind {
        "effect" => { let e = keo_effects::get(id).ok_or_else(|| KeoError::NotFound(id.into()))?; format!("{}{:?}{}{}", cover(kind, id), cover_params(id), json!(*e), e.passes.concat()) }
        "transition" => { let t = keo_transitions::get(id).ok_or_else(|| KeoError::NotFound(id.into()))?; format!("{:?}{}{}", pair(&t.category), json!(*t), t.code) }
        "animation" => { let (_, a) = animation(id)?; format!("{}{}{}", cover(kind, id), json!(a), a.code) }
        "template" => json!(keo_templates::library::get(id, None)?).to_string(),
        "text" => format!("ridge2{}", json!(text_presets().iter().find(|t| t.id == id))),
        "graphic" => json!(graphics::GRAPHICS.iter().find(|g| g.id == id)).to_string(),
        _ => String::new(),
    };
    Ok(hash64(&format!("11|{kind}|{id}|{moving}|{def}")))
}
/// Whether this preview came with the app.
pub fn packed(kind: &str, id: &str, moving: bool) -> Option<bool> { pack::has(key(kind, id, moving).ok()?) }
/// A picture for a library entry, drawn by the real engine and kept in the cache.
/// `moving` gives a strip of 16 frames that the panel plays; animations are always strips, with ids like "in:pop".
pub fn picture(kind: &str, id: &str, moving: bool) -> Result<Vec<u8>> {
    let key = key(kind, id, moving)?;
    if let Some(b) = pack::get(key) { return Ok(b); }
    let out = cache_dir("library").join(format!("{key:016x}.img"));
    if let Ok(b) = std::fs::read(&out) { return Ok(b); }
    let (w, h) = (320, 180);
    let img = match kind {
        "effect" if moving => effect_strip(id)?,
        "effect" => {
            let (p, c) = demo_project(cover(kind, id))?;
            let p = ops::apply(&p, &[EditCommand::AddEffect { clip_id: c, effect: id.into(), params: cover_params(id) }])?.0;
            // Effects that build up over the clip are shown part of the way through.
            let at = if keo_effects::get(id).is_some_and(|e| e.passes.iter().any(|c| c.contains("u.prog") || c.contains("part_of(P"))) { 48 } else { 20 };
            keo_render::jpeg(&still(&p, at, w, h)?, w, h, 86)?
        }
        "look" => {
            let (b, c) = demo_project(cover(kind, id))?;
            let p = ops::apply(&b, &[EditCommand::SetGrade { clip_id: c, grade: GradePatch { lut: Some(Some(format!("builtin:{id}"))), ..Default::default() } }])?.0;
            if moving { wipe(&small(&b, 20)?, &small(&p, 20)?)? } else { keo_render::jpeg(&still(&p, 20, w, h)?, w, h, 86)? }
        }
        "scene" => { let (p, _) = demo_project(id)?; keo_render::jpeg(&still(&p, 0, w, h)?, w, h, 86)? }
        "transition" => {
            let (from, to) = pair(keo_transitions::get(id).map(|t| t.category.clone()).unwrap_or_default().as_str());
            let (p, _) = demo_project(from)?;
            let a = cover_asset(to)?;
            let m = a.id.clone();
            let track_id = p.seq().tracks.iter().find(|t| !t.clips.is_empty()).map(|t| t.id.clone());
            let (p, o) = ops::apply(&p, &[EditCommand::AddMedia { asset: Box::new(a) }, EditCommand::AddClip { media_id: m, track_id, start: 90, duration: Some(90), source_in: None, mode: Default::default() }])?;
            let clip = o.created.last().cloned().unwrap_or_default();
            let p = ops::apply(&p, &[EditCommand::SetTransition { clip_id: clip.clone(), edge: Edge::In, transition: Some(keo_transitions::Transition::new(id, 30)) }])?.0;
            let s = p.seq().clip(&clip).map(|c| c.start).unwrap_or(90);
            if moving { strip(TILE, |i| small(&p, s - 5 + i as i64 * 5 / 2))? } else { keo_render::jpeg(&still(&p, s + 13, w, h)?, w, h, 86)? }
        }
        "animation" => {
            let (slot, a) = animation(id)?;
            let (p, c) = on_cover(cover(kind, id), 32, None)?;
            let p = ops::apply(&p, &[EditCommand::SetAnimation { clip_id: c, slot, animation: Some(Animation::new(a.id, if slot == Slot::Combo { 32 } else { 24 })) }])?.0;
            strip(TILE, |i| small(&p, i as i64 * 2))?
        }
        "text" => {
            let t = text_presets().into_iter().find(|t| t.id == id).ok_or_else(|| KeoError::NotFound(id.into()))?;
            let mut p = demo_project("ridge_dim")?.0;
            // Drawn larger than life so the style is readable in a small tile.
            p = ops::apply(&p, &[EditCommand::AddText { start: 0, duration: 90, track_id: None, text: TextProps { wrap_width: 0.0, ..t.text.clone() }, x: 0.0, y: 0.0 }])?.0;
            let c = p.seq().tracks.iter().flat_map(|t| &t.clips).find(|c| matches!(c.source, ClipSource::Text { .. })).map(|c| (c.id.clone(), t.text.size, t.text.content.lines().map(|l| l.chars().count()).max().unwrap_or(1))).unwrap();
            let fit = (1500.0 / (c.1 * 0.62 * c.2 as f64 + t.text.tracking * c.2 as f64)).clamp(0.8, 2.4);
            p = ops::apply(&p, &[EditCommand::SetProperty { clip_id: c.0.clone(), property: "transform.scale".into(), value: fit, frame: None }])?.0;
            // Lines that start at one side are moved so the whole sample is seen.
            let side = match t.text.align { TextAlign::Left => -1.0, TextAlign::Right => 1.0, _ => 0.0 };
            if side != 0.0 { p = ops::apply(&p, &[EditCommand::SetProperty { clip_id: c.0, property: "transform.x".into(), value: side * fit * c.1 * 0.26 * c.2 as f64, frame: None }])?.0; }
            if moving { strip(WIDE, |i| still(&p, i as i64 * 3, w, h))? } else { keo_render::jpeg(&still(&p, 55, w, h)?, w, h, 88)? }
        }
        "graphic" => {
            let g = graphics::GRAPHICS.iter().find(|g| g.id == id).ok_or_else(|| KeoError::NotFound(id.into()))?;
            let n = Rational::new(30, 1).frame(g.seconds);
            let mut p = Project::new("t", ProjectSettings { background: "#1b2029".into(), fps: Rational::new(30, 1), ..Default::default() });
            let (q, o) = ops::apply(&p, &[EditCommand::AddGraphic { graphic: id.into(), start: 0, duration: None, lines: vec![], color: None, x: 0.0, y: 0.0 }])?;
            // Names sit small in a corner of the picture, so the preview looks closer there.
            let (k, x, y) = match (g.category, id) { (_, "handle") => (1.8, 0.0, 330.0), ("Names", _) => (1.8, -480.0, 367.0), (_, "progress") => (1.25, 0.0, 330.0), ("Numbers", _) => (1.2, 0.0, 0.0), ("Pointers", _) => (1.7, if id == "callout" { 230.0 } else { -110.0 }, if id == "callout" { -80.0 } else { 90.0 }), ("Lists", _) => (1.5, 0.0, 0.0), _ => (1.0, 0.0, 0.0) };
            let (q, o) = ops::apply(&q, &[EditCommand::NestClips { clip_ids: o.created, name: "g".into() }])?;
            let c = o.created[0].clone();
            let set = |property: &str, value: f64| EditCommand::SetProperty { clip_id: c.clone(), property: property.into(), value, frame: None };
            p = ops::apply(&q, &[set("transform.scale", k), set("transform.x", -x * k), set("transform.y", -y * k)])?.0;
            let a = cover_asset("portrait_dim")?;
            let media_id = a.id.clone();
            p = ops::apply(&p, &[EditCommand::AddMedia { asset: Box::new(a) }, EditCommand::AddTrack { kind: TrackKind::Video, name: Some("photo".into()), index: Some(0) }])?.0;
            let track_id = p.seq().tracks.iter().find(|t| t.name == "photo").map(|t| t.id.clone());
            p = ops::apply(&p, &[EditCommand::AddClip { media_id, track_id, start: 0, duration: Some(n), source_in: None, mode: Default::default() }])?.0;
            if moving { strip(WIDE, |i| still(&p, i as i64 * (n * 3 / 4) / 16, w, h))? } else { keo_render::jpeg(&still(&p, n * 3 / 5, w, h)?, w, h, 88)? }
        }
        "element" => {
            let e = vector::ELEMENTS.iter().find(|e| e.id == id).ok_or_else(|| KeoError::NotFound(id.into()))?;
            let mut p = Project::new("t", ProjectSettings { background: "#12151a".into(), ..Default::default() });
            let k = (1500.0 / e.width.max(1.0)).min(820.0 / e.height.max(1.0));
            p = ops::apply(&p, &[EditCommand::AddShape { start: 0, duration: 60, track_id: None, shape: shape(e), x: 0.0, y: 0.0 }])?.0;
            let c = p.seq().tracks.iter().flat_map(|t| &t.clips).next().unwrap().id.clone();
            p = ops::apply(&p, &[EditCommand::SetProperty { clip_id: c, property: "transform.scale".into(), value: k, frame: None }])?.0;
            keo_render::jpeg(&still(&p, 30, w, h)?, w, h, 88)?
        }
        "template" => {
            let t = keo_templates::library::get(id, None)?;
            if let Some(b) = t.previews.first().and_then(|p| std::fs::read(p).ok()) { return Ok(b); }
            let p = template_demo(&t, false)?;
            if moving {
                // Filled edge to edge like the still covers, so tall templates show their middle.
                let (tw, th) = WIDE;
                let k = (tw as f64 / p.settings.width as f64).max(th as f64 / p.settings.height as f64);
                let (w, h) = ((p.settings.width as f64 * k).ceil() as usize, (p.settings.height as f64 * k).ceil() as usize);
                let end = p.seq().duration().max(STRIP as i64);
                strip(WIDE, |i| {
                    let f = still(&p, end * (2 * i as i64 + 1) / (2 * STRIP as i64), w as u32, h as u32)?;
                    let (x, y) = ((w - tw) / 2, (h - th) / 2);
                    Ok((0..th).flat_map(|r| { let a = ((y + r) * w + x) * 4; f[a..a + tw * 4].iter().copied() }).collect())
                })?
            } else {
            let (w, h) = keo_render::preview_size(&p.settings, 420);
            keo_render::jpeg(&still(&p, best_frame(&p), w, h)?, w, h, 86)?
            }
        }
        _ => return invalid("No such picture"),
    };
    let tmp = out.with_extension(keo_core::new_id("tmp"));
    if std::fs::write(&tmp, &img).is_ok() { let _ = std::fs::rename(&tmp, &out); }
    Ok(img)
}
pub fn shape(e: &vector::Element) -> ShapeProps {
    ShapeProps { kind: e.id.into(), width: e.width, height: e.height, fill: e.fill.map(Into::into), stroke: e.stroke.map(Into::into), stroke_width: e.stroke_width, glow: if e.id.contains("glow") { 1.0 } else { 0.0 }, ..Default::default() }
}
pub fn media_thumb(m: &MediaAsset, secs: f64) -> Result<Vec<u8>> {
    if m.kind == MediaKind::Svg {
        let k = 320.0 / m.width.max(m.height).max(1) as f64;
        let (w, h) = (((m.width as f64 * k) as u32).max(1), ((m.height as f64 * k) as u32).max(1));
        let r = vector::svg_file(&m.path, w, h)?;
        return keo_render::png(&r.data, w, h);
    }
    Ok(std::fs::read(keo_media::thumbs::thumb(&source(m), secs)?)?)
}

/// A short finished edit made from KEO Studio's own scenes, so there is something to explore at once.
pub fn sample() -> Result<Project> {
    use EditCommand::*;
    let mut p = Project::new("The Origins", ProjectSettings { fps: Rational::new(24, 1), ..Default::default() });
    let mut add = |a: MediaAsset| -> Result<String> { let id = a.id.clone(); p = ops::apply(&p, &[AddMedia { asset: Box::new(a) }])?.0; Ok(id) };
    let scenes = ["sunset", "forest", "moon", "sea", "city", "dunes"].iter().map(|s| add(scene_asset(s)?)).collect::<Result<Vec<_>>>()?;
    let (music, whoosh, wind) = (add(sound("music_cinematic")?)?, add(sound("whoosh")?)?, add(sound("wind")?)?);
    let run = |p: &mut Project, c: Vec<EditCommand>| -> Result<Vec<String>> { let (q, o) = ops::apply(p, &c)?; *p = q; Ok(o.created) };
    let moves = [CameraMove::ZoomIn, CameraMove::PanRight, CameraMove::KenBurns, CameraMove::PanLeft, CameraMove::ZoomOut, CameraMove::ZoomIn];
    let cuts = [Some(("fade_black", 24)), Some(("cross_dissolve", 18)), Some(("whip_pan", 12)), Some(("cross_dissolve", 18)), Some(("zoom_in", 12)), Some(("film_burn", 20))];
    let mut at = 0;
    for (i, m) in scenes.iter().enumerate() {
        let len = [120, 84, 96, 84, 84, 132][i];
        let c = run(&mut p, vec![AddClip { media_id: m.clone(), track_id: None, start: at, duration: Some(len), source_in: None, mode: Default::default() }])?[0].clone();
        run(&mut p, vec![ApplyCameraMove { clip_id: c.clone(), movement: moves[i], amount: 0.14, easing: Default::default(), motion_blur: 0.0 }])?;
        if let Some((k, d)) = cuts[i].filter(|k| keo_transitions::get(k.0).is_some()) { run(&mut p, vec![SetTransition { clip_id: c, edge: Edge::In, transition: Some(keo_transitions::Transition::new(k, d)) }])?; }
        at += len;
    }
    let title = text_presets().into_iter().find(|t| t.id == "origins").map(|t| t.text).unwrap_or_default();
    run(&mut p, vec![AddText { start: 30, duration: 84, track_id: None, text: TextProps { animation_out: TextAnimation::Fade, ..title }, x: 0.0, y: 20.0 }])?;
    run(&mut p, vec![AddText { start: at - 96, duration: 84, track_id: None, text: TextProps { content: "Create beyond the timeline".into(), font: "Futura".into(), size: 58.0, weight: 500, tracking: 6.0, animation_in: TextAnimation::Fade, animation_out: TextAnimation::Fade, shadow: 0.5, ..Default::default() }, x: 0.0, y: 0.0 }])?;
    let adj = run(&mut p, vec![AddAdjustment { start: 0, duration: at, track_id: None }])?.last().cloned().unwrap_or_default();
    run(&mut p, vec![SetGrade { clip_id: adj.clone(), grade: GradePatch { lut: Some(Some("builtin:teal_orange".into())), lut_intensity: Some(0.45), contrast: Some(8.0), ..Default::default() } }, AddEffect { clip_id: adj, effect: "vignette".into(), params: Default::default() }])?;
    let tracks = run(&mut p, vec![AddTrack { kind: TrackKind::Audio, name: Some("Music".into()), index: None }, AddTrack { kind: TrackKind::Audio, name: Some("SFX".into()), index: None }, AddTrack { kind: TrackKind::Audio, name: Some("Ambience".into()), index: None }])?;
    let put = |m: &String, t: usize, start: i64, d: i64| AddClip { media_id: m.clone(), track_id: tracks.get(t).cloned(), start, duration: Some(d), source_in: None, mode: Default::default() };
    let len = |p: &Project, m: &String| p.media(m).map(|m| p.settings.fps.frame(m.duration)).unwrap_or(24);
    let bed = run(&mut p, vec![put(&music, 0, 0, at)])?[0].clone();
    let w = len(&p, &whoosh);
    run(&mut p, vec![put(&whoosh, 1, 198, w.min(60)), put(&whoosh, 1, 378, w.min(60))])?;
    let a = len(&p, &wind).min(at);
    let air = run(&mut p, vec![put(&wind, 2, 0, a)])?[0].clone();
    run(&mut p, vec![SetAudio { clip_id: bed.clone(), audio: AudioPatch { fade_in: Some(24), fade_out: Some(72), ..Default::default() } }, SetProperty { clip_id: bed, property: "audio.volume_db".into(), value: -6.0, frame: None }, SetProperty { clip_id: air.clone(), property: "audio.volume_db".into(), value: -14.0, frame: None }, SetAudio { clip_id: air, audio: AudioPatch { fade_in: Some(24), fade_out: Some(24), ..Default::default() } }])?;
    // Drop unused empty audio tracks the project started with.
    let spare: Vec<String> = p.seq().tracks.iter().filter(|t| t.kind == TrackKind::Audio && t.clips.is_empty()).map(|t| t.id.clone()).collect();
    for t in spare { if let Ok((q, _)) = ops::apply(&p, &[RemoveTrack { track_id: t }]) { p = q; } }
    Ok(p)
}
