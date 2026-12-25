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
pub fn text_presets() -> Vec<TextPreset> { serde_json::from_str(include_str!("../presets/text.json")).expect("text presets") }

pub fn all() -> Value {
    let strip = |v: Value, k: &str| { let mut v = v; if let Some(o) = v.as_object_mut() { o.remove(k); } v };
    json!({
        "effects": keo_effects::all().iter().map(|e| strip(json!(**e), "passes")).collect::<Vec<_>>(),
        "transitions": keo_transitions::all().iter().map(|e| strip(json!(**e), "code")).collect::<Vec<_>>(),
        "animations": keo_transitions::animation::all(),
        "elements": vector::ELEMENTS, "sounds": keo_audio::synth::SOUNDS.iter().map(|s| json!({"id": s.id, "name": s.name, "category": s.category, "seconds": s.seconds, "bpm": s.bpm})).collect::<Vec<_>>(),
        "fonts": vector::font_families(), "looks": keo_render::lut::BUILTIN.iter().map(|(i, n)| json!({"id": i, "name": n})).collect::<Vec<_>>(),
        "texts": text_presets(), "scenes": demo::SCENES, "template_categories": keo_templates::CATEGORIES,
        "person_tools": keo_motion_tracking::vision::available(), "local_captions": keo_local_ai::speech::available(),
    })
}
/// The compact version for AI models.
pub fn for_ai(kind: &str) -> Value {
    match kind {
        "effects" => keo_effects::all().iter().map(|e| json!({"id": e.id, "name": e.name, "category": e.category, "group": e.group, "about": e.description, "params": e.params.iter().map(|p| json!([p.id, p.min, p.max, p.default])).collect::<Vec<_>>()})).collect(),
        "transitions" => keo_transitions::all().iter().map(|t| json!({"id": t.id, "name": t.name, "category": t.category, "directional": t.directional})).collect(),
        "animations" => keo_transitions::animation::all().iter().map(|a| json!({"id": a.id, "name": a.name, "category": a.category, "slots": if a.combo { json!(["combo"]) } else { json!(["in", "out"]) }, "seconds": a.seconds})).collect(),
        "elements" => vector::ELEMENTS.iter().map(|e| json!({"id": e.id, "category": e.category, "width": e.width, "height": e.height})).collect(),
        "sounds" => keo_audio::synth::SOUNDS.iter().map(|s| json!({"id": s.id, "name": s.name, "category": s.category, "seconds": s.seconds, "bpm": s.bpm})).collect(),
        "fonts" => json!(vector::font_families()),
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

fn demo_project(scene: &str) -> Result<(Project, String)> {
    let mut p = Project::new("demo", ProjectSettings::default());
    let a = scene_asset(scene)?;
    let id = a.id.clone();
    p = ops::apply(&p, &[EditCommand::AddMedia { asset: Box::new(a) }, EditCommand::AddClip { media_id: id, track_id: None, start: 0, duration: Some(90), source_in: None, mode: Default::default() }])?.0;
    let c = p.seq().tracks.iter().flat_map(|t| &t.clips).next().map(|c| c.id.clone()).unwrap_or_default();
    Ok((p, c))
}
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
/// Frames in an animation's moving thumbnail.
const STRIP: usize = 16;
fn animation(id: &str) -> Result<(Slot, &'static AnimationDef)> {
    let (s, k) = id.split_once(':').unwrap_or(("in", id));
    let slot = match s { "in" => Slot::In, "out" => Slot::Out, "combo" => Slot::Combo, _ => return Err(KeoError::NotFound(id.into())) };
    Ok((slot, keo_transitions::animation::get(slot, k).ok_or_else(|| KeoError::NotFound(id.into()))?))
}
/// A picture for a library entry, drawn by the real engine and kept in the cache.
pub fn picture(kind: &str, id: &str) -> Result<Vec<u8>> {
    let def = match kind {
        "effect" => json!(*keo_effects::get(id).ok_or_else(|| KeoError::NotFound(id.into()))?).to_string(),
        "transition" => json!(*keo_transitions::get(id).ok_or_else(|| KeoError::NotFound(id.into()))?).to_string(),
        "animation" => { let (_, a) = animation(id)?; format!("{}{}", json!(a), a.code) }
        "template" => json!(keo_templates::library::get(id, None)?).to_string(),
        "text" => json!(text_presets().iter().find(|t| t.id == id)).to_string(),
        _ => String::new(),
    };
    let out = cache_dir("library").join(format!("{:016x}.img", hash64(&format!("3|{kind}|{id}|{def}"))));
    if let Ok(b) = std::fs::read(&out) { return Ok(b); }
    let (w, h) = (320, 180);
    let img = match kind {
        "effect" => {
            let (p, c) = demo_project("sunset")?;
            let p = ops::apply(&p, &[EditCommand::AddEffect { clip_id: c, effect: id.into(), params: Default::default() }])?.0;
            keo_render::jpeg(&still(&p, 20, w, h)?, w, h, 86)?
        }
        "look" => {
            let (p, c) = demo_project("sunset")?;
            let p = ops::apply(&p, &[EditCommand::SetGrade { clip_id: c, grade: GradePatch { lut: Some(Some(format!("builtin:{id}"))), ..Default::default() } }])?.0;
            keo_render::jpeg(&still(&p, 20, w, h)?, w, h, 86)?
        }
        "scene" => { let (p, _) = demo_project(id)?; keo_render::jpeg(&still(&p, 0, w, h)?, w, h, 86)? }
        "transition" => {
            let (p, _) = demo_project("moon")?;
            let a = scene_asset("sunset")?;
            let m = a.id.clone();
            let (p, o) = ops::apply(&p, &[EditCommand::AddMedia { asset: Box::new(a) }, EditCommand::AddClip { media_id: m, track_id: None, start: 90, duration: Some(90), source_in: None, mode: Default::default() }])?;
            let clip = o.created.last().cloned().unwrap_or_default();
            let p = ops::apply(&p, &[EditCommand::SetTransition { clip_id: clip.clone(), edge: Edge::In, transition: Some(keo_transitions::Transition::new(id, 30)) }])?.0;
            let s = p.seq().clip(&clip).map(|c| c.start).unwrap_or(90);
            keo_render::jpeg(&still(&p, s + 13, w, h)?, w, h, 86)?
        }
        // A strip of 16 frames that the panel plays when you point at the tile. The id is "in:pop", "out:pop" or "combo:pulse".
        "animation" => {
            let (slot, a) = animation(id)?;
            let (p, c) = demo_project("sunset")?;
            let n = STRIP as i64;
            let mut s = p.clone();
            s.seq_mut().tracks.iter_mut().for_each(|t| t.clips.iter_mut().for_each(|c| c.duration = 32));
            let p = ops::apply(&s, &[EditCommand::SetAnimation { clip_id: c, slot, animation: Some(Animation::new(a.id, if slot == Slot::Combo { 32 } else { 24 })) }])?.0;
            let (tw, th) = (192usize, 108usize);
            let mut o = vec![0u8; tw * th * STRIP * 4];
            for i in 0..n {
                let f = still(&p, i * 2, tw as u32, th as u32)?;
                for y in 0..th { let to = (y * tw * STRIP + i as usize * tw) * 4; o[to..to + tw * 4].copy_from_slice(&f[y * tw * 4..(y + 1) * tw * 4]); }
            }
            keo_render::jpeg(&o, (tw * STRIP) as u32, th as u32, 82)?
        }
        "text" => {
            let t = text_presets().into_iter().find(|t| t.id == id).ok_or_else(|| KeoError::NotFound(id.into()))?;
            let mut p = Project::new("t", ProjectSettings { background: "#12151a".into(), ..Default::default() });
            // Drawn larger than life so the style is readable in a small tile.
            p = ops::apply(&p, &[EditCommand::AddText { start: 0, duration: 90, track_id: None, text: TextProps { wrap_width: 0.0, ..t.text.clone() }, x: 0.0, y: 0.0 }])?.0;
            let c = p.seq().tracks.iter().flat_map(|t| &t.clips).next().map(|c| (c.id.clone(), t.text.size, t.text.content.lines().map(|l| l.chars().count()).max().unwrap_or(1))).unwrap();
            let fit = (1500.0 / (c.1 * 0.62 * c.2 as f64 + t.text.tracking * c.2 as f64)).clamp(0.8, 2.4);
            p = ops::apply(&p, &[EditCommand::SetProperty { clip_id: c.0, property: "transform.scale".into(), value: fit, frame: None }])?.0;
            keo_render::jpeg(&still(&p, 55, w, h)?, w, h, 88)?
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
            let (w, h) = keo_render::preview_size(&p.settings, 420);
            keo_render::jpeg(&still(&p, best_frame(&p), w, h)?, w, h, 86)?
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
