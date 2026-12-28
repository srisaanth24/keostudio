//! Compact descriptions of a project for models, and of commands for people.
use keo_timeline::*;
use serde_json::{json, Map, Value};

fn param(p: &keo_keyframes::Param) -> Value { if p.animated() { json!({"keyframes": p.keyframes}) } else { json!((p.value * 1000.0).round() / 1000.0) } }
fn clip(p: &Project, c: &Clip, full: bool) -> Value {
    let mut m = Map::new();
    let mut put = |k: &str, v: Value| { m.insert(k.into(), v); };
    put("id", json!(c.id)); put("name", json!(c.name)); put("start", json!(c.start)); put("end", json!(c.end()));
    match &c.source {
        ClipSource::Media { media_id } => { put("media", json!(media_id)); if p.media(media_id).is_some_and(|m| !m.is_still()) { put("source_in", json!(c.source_in)); } }
        ClipSource::Text { text } => { put("text", json!(text.content)); if full { put("text_style", json!({"font": text.font, "size": text.size, "color": text.color, "animation_in": text.animation_in, "animation_out": text.animation_out})); } }
        ClipSource::Shape { shape } => put("element", json!(shape.kind)),
        ClipSource::Solid { color } => put("solid", json!(color)),
        ClipSource::Adjustment => put("type", json!(if c.camera.is_some() { "3d camera" } else { "adjustment layer" })),
        ClipSource::Sequence { sequence_id } => put("sequence", json!(sequence_id)),
    }
    if c.three_d { put("three_d", json!(true)); }
    if let Some(k) = &c.camera { put("camera", json!({"lens": param(&k.lens), "focus": param(&k.focus), "blur": param(&k.blur)})); }
    if !c.enabled { put("enabled", json!(false)); }
    if c.speed.animated() || c.speed.value != 1.0 { put("speed", param(&c.speed)); }
    if c.reverse { put("reverse", json!(true)); }
    for (k, t) in [("transition_in", &c.transition_in), ("transition_out", &c.transition_out)] { if let Some(t) = t { put(k, json!({"kind": t.kind, "duration": t.duration})); } }
    for (k, a) in [("animation_in", &c.animation_in), ("animation_out", &c.animation_out), ("animation_combo", &c.animation_combo)] { if let Some(a) = a { put(k, json!({"kind": a.kind, "duration": a.duration, "intensity": a.intensity})); } }
    if !c.effects.is_empty() { put("effects", c.effects.iter().map(|e| if full { json!({"id": e.id, "effect": e.kind, "on": e.enabled, "params": e.params.iter().map(|(k, v)| (k.clone(), param(v))).collect::<Map<_, _>>()}) } else { json!(e.kind) }).collect()); }
    if full {
        let (t, d) = (&c.transform, Transform::default());
        let tf: Map<String, Value> = [("x", &t.x, &d.x), ("y", &t.y, &d.y), ("scale", &t.scale, &d.scale), ("z", &t.z, &d.z), ("rotation", &t.rotation, &d.rotation), ("rotation_x", &t.rotation_x, &d.rotation_x), ("rotation_y", &t.rotation_y, &d.rotation_y), ("opacity", &t.opacity, &d.opacity)].into_iter().filter(|x| x.1 != x.2).map(|x| (x.0.to_string(), param(x.1))).collect();
        if !tf.is_empty() { put("transform", Value::Object(tf)); }
        if !c.grade.is_neutral() { if let (Value::Object(g), Value::Object(n)) = (json!(c.grade), json!(Grade::default())) { put("grade", Value::Object(g.into_iter().filter(|(k, v)| n.get(k) != Some(v)).collect())); } }
        if c.audio.muted { put("muted", json!(true)); }
        if c.audio.volume_db.animated() || c.audio.volume_db.value != 0.0 { put("volume_db", param(&c.audio.volume_db)); }
        if !c.tracking.is_empty() { put("tracking", c.tracking.iter().map(|t| json!({"id": t.id, "mode": t.mode})).collect()); }
        if !c.masks.is_empty() { put("masks", c.masks.iter().map(|m| json!({"id": m.id, "shape": m.shape})).collect()); }
    }
    Value::Object(m)
}
pub fn timeline(p: &Project, range: Option<(i64, i64)>) -> Value {
    let s = p.seq();
    let inside = |c: &&Clip| range.is_none_or(|(a, b)| c.start < b && c.end() > a);
    let count: usize = s.tracks.iter().map(|t| t.clips.iter().filter(inside).count()).sum();
    // Long timelines are outlined first; details are read with a range.
    let (full, cap) = (count <= 120, 600usize);
    let mut left = cap;
    let tracks: Vec<Value> = s.tracks.iter().map(|t| {
        let clips: Vec<Value> = t.clips.iter().filter(inside).take(left).map(|c| clip(p, c, full)).collect();
        left -= clips.len();
        let mut v = json!({"id": t.id, "name": t.name, "kind": t.kind, "clips": clips});
        for (k, on) in [("locked", t.locked), ("hidden", t.hidden), ("muted", t.muted)] { if on { v[k] = json!(true); } }
        if t.volume_db != 0.0 { v["volume_db"] = json!(t.volume_db); }
        if t.ducking_db != 0.0 { v["ducking_db"] = json!(t.ducking_db); }
        v
    }).collect();
    let mut v = json!({"sequence": s.name, "width": p.settings.width, "height": p.settings.height, "fps": p.settings.fps.fps(), "duration": s.duration(), "tracks": tracks, "markers": s.markers.iter().map(|m| json!({"id": m.id, "frame": m.frame, "name": m.name})).collect::<Vec<_>>()});
    if !full { v["note"] = json!("Outline only. Read a part of it with from and to for details."); }
    v
}
pub fn media(p: &Project) -> Value {
    json!(p.media.iter().filter(|m| !m.offline).take(300).map(|m| { let mut v = json!({"id": m.id, "name": m.name, "kind": m.kind}); if m.duration > 0.0 { v["seconds"] = json!((m.duration * 100.0).round() / 100.0); } if m.is_visual() { v["size"] = json!(format!("{}x{}", m.width, m.height)); } if m.kind == MediaKind::Video { v["sound"] = json!(m.has_audio); } v }).collect::<Vec<_>>())
}
/// One line for the change list.
pub fn describe(p: &Project, c: &EditCommand) -> String {
    use EditCommand::*;
    let n = |id: &String| p.seq().clip(id).map(|c| format!("\"{}\"", c.name)).unwrap_or("a new clip".into());
    let m = |id: &String| p.media(id).map(|m| m.name.clone()).unwrap_or("media".into());
    let fx = |k: &str| keo_effects::get(k).map(|e| e.name.clone()).unwrap_or(k.into());
    let tr = |k: &str| keo_transitions::get(k).map(|e| e.name.clone()).unwrap_or(k.into());
    let nice = |s: &str| s.rsplit('.').next().unwrap_or(s).replace('_', " ");
    let at = |f: i64| keo_core::timecode(f, p.settings.fps);
    let some = |v: &[String]| if v.len() == 1 { n(&v[0]) } else { format!("{} clips", v.len()) };
    match c {
        AddClip { media_id, start, .. } => format!("Added {} at {}", m(media_id), at(*start)),
        AddText { text, start, .. } => format!("Added text \"{}\" at {}", text.content.replace('\n', " "), at(*start)),
        AddShape { shape, start, .. } => format!("Added {} at {}", shape.kind.replace('_', " "), at(*start)),
        AddSolid { start, .. } => format!("Added a colour clip at {}", at(*start)), AddAdjustment { start, .. } => format!("Added an adjustment layer at {}", at(*start)),
        AddGraphic { graphic, start, .. } => format!("Added {} at {}", graphic.replace('_', " "), at(*start)), StaggerClips { clip_ids, .. } => format!("Started {} one after another", some(clip_ids)),
        AddCamera { start, .. } => format!("Added a 3D camera at {}", at(*start)), SpreadLayers { clip_ids, .. } => format!("Spread {} in depth", some(clip_ids)), Animate3d { clip_id, .. } => format!("3D move on {}", n(clip_id)),
        RemoveClips { clip_ids, .. } => format!("Removed {}", some(clip_ids)),
        MoveClip { clip_id, start, .. } => format!("Moved {} to {}", n(clip_id), at(*start)), MoveClips { clip_ids, .. } => format!("Moved {}", some(clip_ids)),
        TrimClip { clip_id, .. } => format!("Trimmed {}", n(clip_id)), SlipClip { clip_id, .. } => format!("Changed the part shown in {}", n(clip_id)),
        SplitClip { clip_id, frame } => format!("Split {} at {}", n(clip_id), at(*frame)), DuplicateClips { clip_ids, above: true, .. } => format!("Duplicated {} as an overlay", some(clip_ids)), DuplicateClips { clip_ids, .. } => format!("Duplicated {}", some(clip_ids)),
        SetTransition { clip_id, transition: Some(t), .. } => format!("{} on {}", tr(&t.kind), n(clip_id)), SetTransition { clip_id, .. } => format!("Removed a transition from {}", n(clip_id)),
        SetAnimation { clip_id, slot, animation: Some(a) } => format!("{} animation on {}", keo_transitions::animation::get(*slot, &a.kind).map(|d| d.name).unwrap_or(&a.kind), n(clip_id)), SetAnimation { clip_id, .. } => format!("Removed an animation from {}", n(clip_id)),
        AddEffect { clip_id, effect, .. } => format!("Added {} to {}", fx(effect), n(clip_id)), UpdateEffect { clip_id, .. } => format!("Adjusted an effect on {}", n(clip_id)), RemoveEffect { clip_id, .. } => format!("Removed an effect from {}", n(clip_id)),
        SetProperty { clip_id, property, value, .. } => format!("Set {} of {} to {value}", nice(property), n(clip_id)),
        SetKeyframes { clip_id, property, .. } | AddKeyframe { clip_id, property, .. } | RemoveKeyframe { clip_id, property, .. } => format!("Animated {} of {}", nice(property), n(clip_id)),
        MoveKeyframes { clip_id, .. } => format!("Moved keyframes of {}", n(clip_id)), RemoveKeyframes { clip_id, .. } => format!("Removed keyframes of {}", n(clip_id)),
        ApplyCameraMove { clip_id, .. } => format!("Camera move on {}", n(clip_id)), SetGrade { clip_id, .. } => format!("Colour graded {}", n(clip_id)), ResetGrade { clip_id } => format!("Reset colour of {}", n(clip_id)),
        SetText { clip_id, .. } => format!("Changed text {}", n(clip_id)), SetShape { clip_id, .. } => format!("Changed {}", n(clip_id)),
        SetSpeed { clip_id, speed, .. } => format!("{} now plays at {:.0}%", n(clip_id), speed * 100.0), ApplySpeedRamp { clip_id, .. } => format!("Speed ramp on {}", n(clip_id)),
        SetAudio { clip_id, .. } => format!("Changed sound of {}", n(clip_id)), DetachAudio { clip_id } => format!("Detached sound from {}", n(clip_id)), SeparateAudio { clip_id } => format!("Separated voice and background of {}", n(clip_id)),
        GroupClips { clip_ids } => format!("Grouped {} clips", clip_ids.len()), UngroupClips { .. } => "Ungrouped clips".into(), LinkClips { clip_ids } => format!("Linked {} clips", clip_ids.len()), UnlinkClips { .. } => "Unlinked clips".into(),
        AddMask { clip_id, .. } | UpdateMask { clip_id, .. } => format!("Mask on {}", n(clip_id)), RemoveMask { clip_id, .. } => format!("Removed a mask from {}", n(clip_id)), SetClip { clip_id, .. } => format!("Changed options of {}", n(clip_id)),
        AddTrack { .. } => "Added a track".into(), SetTrack { .. } => "Changed a track".into(), RemoveTrack { .. } => "Removed a track".into(), MoveTrack { .. } => "Moved a track".into(), CloseGaps { .. } => "Closed gaps".into(), NestClips { name, .. } => format!("Grouped clips into \"{name}\""),
        AddMarker { frame, .. } => format!("Added a marker at {}", at(*frame)), UpdateMarker { .. } => "Changed a marker".into(), RemoveMarker { .. } => "Removed a marker".into(),
        AddMedia { asset } => format!("Imported {}", asset.name), RemoveMedia { .. } => "Removed media".into(), PasteClips { .. } => "Pasted clips".into(), SetTracking { .. } => "Tracked motion".into(), PutClip { clip, .. } => format!("Added {}", clip.name),
        UpdateMedia { .. } | ReplaceMedia { .. } => "Changed media".into(), DuplicateMedia { .. } => "Duplicated a media entry".into(), MergeMedia { .. } => "Merged duplicate media".into(), TagMedia { .. } | UpdateTag { .. } | RemoveTag { .. } => "Changed tags".into(), AddCollection { .. } | UpdateCollection { .. } | RemoveCollection { .. } => "Changed collections".into(), AddSubclips { .. } | UpdateSubclip { .. } | RemoveSubclips { .. } => "Changed subclips".into(), AddBin { .. } | UpdateBin { .. } | RemoveBin { .. } => "Changed folders".into(), SetProject { .. } => "Changed project settings".into(), OpenSequence { .. } => "Opened a sequence".into(),
    }
}
