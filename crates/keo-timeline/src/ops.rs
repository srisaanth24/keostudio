//! Executes [`EditCommand`]s. `apply` works on a copy, so a failing command never leaves a half-made edit.
use keo_transitions::animation::Slot;
use crate::{command::*, model::*, time};
use keo_core::{invalid, new_id, Id, KeoError, Result};
use keo_effects::EffectInstance;
use keo_keyframes::{Easing, Keyframe, Param};

/// Limits where an edit may land. AI edits on a selection run inside one of these.
#[derive(Debug, Clone, Default)]
pub struct Scope { pub clips: Vec<Id>, pub range: Option<(i64, i64)> }

/// Validate and run a batch atomically. Returns the new project.
static STILL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(5000);
/// How long a picture is when nobody says so.
pub fn still_seconds() -> f64 { STILL.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1000.0 }
pub fn set_still_seconds(v: f64) { STILL.store((v.clamp(0.1, 600.0) * 1000.0) as u32, std::sync::atomic::Ordering::Relaxed); }

pub fn apply(p: &Project, cmds: &[EditCommand]) -> Result<(Project, Outcome)> {
    let mut q = p.clone();
    let mut out = Outcome::default();
    for (i, c) in cmds.iter().enumerate() {
        let o = run(&mut q, c).map_err(|e| if cmds.len() > 1 { KeoError::Invalid(format!("Step {}: {e}", i + 1)) } else { e })?;
        out.created.extend(o.created);
        if !o.message.is_empty() { out.message = o.message; }
    }
    alone(&mut q);
    q.check()?;
    Ok((q, out))
}

/// Like [`apply`] for one command, refusing anything outside `scope`. Newly created clips join the scope.
pub fn apply_scoped(p: &Project, cmd: &EditCommand, scope: &mut Scope) -> Result<(Project, Outcome)> {
    for id in cmd.touches() {
        if !scope.clips.contains(&id) { return invalid(format!("Clip {id} is outside the user's selection and must not be changed. Selected: {}", scope.clips.join(", "))); }
    }
    if cmd.is_global() { return invalid("Only the selected clips may be changed, not tracks or the rest of the project"); }
    let (q, out) = apply(p, std::slice::from_ref(cmd))?;
    if let Some((a, b)) = scope.range {
        for id in &out.created {
            if let Some(c) = q.seq().clip(id) { if c.start < a || c.start >= b { return invalid(format!("New clips must start inside the selected range {a}..{b}")); } }
        }
    }
    // Whatever the command did, clips the user did not select must be untouched.
    for t in &p.seq().tracks { for c in &t.clips { if !scope.clips.contains(&c.id) && !q.seq().clip(&c.id).is_some_and(|n| same(n, c)) {
        return invalid(format!("That would change \"{}\", which is outside the user's selection", c.name));
    } } }
    scope.clips.extend(out.created.iter().cloned());
    Ok((q, out))
}

impl EditCommand {
    /// Existing clips this command edits.
    pub fn touches(&self) -> Vec<Id> {
        use EditCommand::*;
        match self {
            RemoveClips { clip_ids, .. } | StaggerClips { clip_ids, .. } | SpreadLayers { clip_ids, .. } | MoveClips { clip_ids, .. } | DuplicateClips { clip_ids, .. } | NestClips { clip_ids, .. } | GroupClips { clip_ids } | UngroupClips { clip_ids } | LinkClips { clip_ids } | UnlinkClips { clip_ids } => clip_ids.clone(),
            MoveClip { clip_id, .. } | TrimClip { clip_id, .. } | SlipClip { clip_id, .. } | SplitClip { clip_id, .. } | SetTransition { clip_id, .. } | SetAnimation { clip_id, .. } | AddEffect { clip_id, .. } | UpdateEffect { clip_id, .. } | RemoveEffect { clip_id, .. }
            | SetProperty { clip_id, .. } | SetKeyframes { clip_id, .. } | AddKeyframe { clip_id, .. } | RemoveKeyframe { clip_id, .. } | MoveKeyframes { clip_id, .. } | RemoveKeyframes { clip_id, .. } | ApplyCameraMove { clip_id, .. } | Animate3d { clip_id, .. } | SetGrade { clip_id, .. } | ResetGrade { clip_id } | SetText { clip_id, .. } | SetShape { clip_id, .. }
            | SetSpeed { clip_id, .. } | ApplySpeedRamp { clip_id, .. } | SetAudio { clip_id, .. } | DetachAudio { clip_id } | SeparateAudio { clip_id } | AddMask { clip_id, .. } | UpdateMask { clip_id, .. } | RemoveMask { clip_id, .. } | SetClip { clip_id, .. } | ReplaceMedia { clip_id, .. } | SetTracking { clip_id, .. } => vec![clip_id.clone()],
            _ => vec![],
        }
    }
    fn is_global(&self) -> bool {
        use EditCommand::*;
        matches!(self, SetTrack { .. } | RemoveTrack { .. } | MoveTrack { .. } | CloseGaps { .. } | SetProject { .. } | RemoveMedia { .. } | OpenSequence { .. } | RemoveMarker { .. } | UpdateMarker { .. } | NestClips { .. } | AddCamera { .. })
    }
}

fn locate(p: &Project, id: &str) -> Result<(usize, usize)> {
    let (t, c) = p.seq().find(id).ok_or_else(|| KeoError::NotFound(format!("clip {id}")))?;
    let tr = &p.seq().tracks[t];
    if tr.locked { return invalid(format!("Track {} is locked", tr.name)); }
    Ok((t, c))
}
fn clip_mut<'a>(p: &'a mut Project, id: &str) -> Result<&'a mut Clip> {
    let (t, c) = locate(p, id)?;
    Ok(&mut p.seq_mut().tracks[t].clips[c])
}
fn finite(v: f64, what: &str) -> Result<f64> { if v.is_finite() { Ok(v) } else { invalid(format!("{what} must be a number")) } }

/// Remove everything between a and b on a track, trimming or splitting clips on the edges.
fn clear_range(t: &mut Track, a: i64, b: i64) {
    let mut out = Vec::with_capacity(t.clips.len() + 1);
    for c in t.clips.drain(..) {
        if c.end() <= a || c.start >= b { out.push(c); continue; }
        if c.start < a { let mut l = c.clone(); cut_right(&mut l, a); out.push(l); }
        if c.end() > b { let keep_id = c.start >= a; let mut r = c; cut_left(&mut r, b); if !keep_id { r.id = new_id("clip"); } out.push(r); }
    }
    t.clips = out;
}
/// Keep the part of the clip before timeline frame `at`.
fn cut_right(c: &mut Clip, at: i64) {
    let d = at - c.start;
    if c.reverse { let before = time::source_span(c); let mut s = c.clone(); s.duration = d; c.source_in += before - time::source_span(&s); }
    c.duration = d;
    for p in c.all_params_mut() { *p = p.split(d).0; }
    c.transition_out = None;
    c.animation_out = None;
    if let Some(a) = &mut c.animation_in { a.duration = a.duration.min(d); }
    if let Some(t) = &mut c.transition_in { t.duration = t.duration.min(d); }
    c.audio.fade_out = 0;
    c.audio.fade_in = c.audio.fade_in.min(d);
}
/// Steadying was measured on the frames that were shown before.
fn unsteady(c: &mut Clip) { c.tracking.retain(|t| t.mode != STEADY); }
/// Keep the part of the clip from timeline frame `at`.
fn cut_left(c: &mut Clip, at: i64) {
    let d = at - c.start;
    if !c.reverse && has_time(c) { c.source_in += time::consumed(c, d as f64).round() as i64; }
    for p in c.all_params_mut() { *p = p.split(d).1; }
    for t in &mut c.tracking { t.first_frame -= d; }
    c.start = at;
    c.duration -= d;
    c.transition_in = None;
    c.animation_in = None;
    if let Some(a) = &mut c.animation_out { a.duration = a.duration.min(c.duration); }
    if let Some(a) = &mut c.animation_combo { a.offset = (a.offset + d).rem_euclid(a.duration.max(1)); }
    if let Some(t) = &mut c.transition_out { t.duration = t.duration.min(c.duration); }
    c.audio.fade_in = 0;
    c.audio.fade_out = c.audio.fade_out.min(c.duration);
}
fn has_time(c: &Clip) -> bool { matches!(c.source, ClipSource::Media { .. } | ClipSource::Sequence { .. }) }
fn insert_sorted(t: &mut Track, c: Clip) { let i = t.clips.partition_point(|x| x.start < c.start); t.clips.insert(i, c); }
fn place(t: &mut Track, c: Clip, mode: PlaceMode) {
    match mode {
        PlaceMode::Overwrite => clear_range(t, c.start, c.end()),
        PlaceMode::Insert => {
            if let Some(i) = t.clip_at(c.start) { if t.clips[i].start < c.start {
                let mut r = t.clips[i].clone(); cut_left(&mut r, c.start); r.id = new_id("clip"); cut_right(&mut t.clips[i], c.start); t.clips.insert(i + 1, r);
            } }
            // Push only as far as needed so existing gaps are used first.
            let mut edge = c.end();
            for x in t.clips.iter_mut().filter(|x| x.start >= c.start) { if x.start < edge { x.start = edge; } edge = x.end(); }
        }
        // The caller has already looked for a free track.
        PlaceMode::Above => {}
    }
    insert_sorted(t, c);
}
fn busy(t: &Track, l: &[Clip]) -> bool { l.iter().any(|c| t.clips.iter().any(|x| x.start < c.end() && x.end() > c.start)) }
/// Puts clips that belong on one track there. With `Above` nothing that is already there is touched: they go together to the next free track.
fn seat(s: &mut Sequence, to: usize, l: Vec<Clip>, mode: PlaceMode) {
    let mut to = to;
    if mode == PlaceMode::Above && busy(&s.tracks[to], &l) {
        let kind = s.tracks[to].kind;
        to = (to + 1..s.tracks.len()).find(|i| { let t = &s.tracks[*i]; t.kind == kind && !t.locked && !busy(t, &l) }).unwrap_or_else(|| add_track(s, kind, None, Some(to + 1)));
    }
    for c in l { place(&mut s.tracks[to], c, mode); }
}
/// The same for clips of several tracks. Clips of one track stay together, and the order from back to front is kept.
fn seat_all(s: &mut Sequence, items: Vec<(Id, Clip)>, mode: PlaceMode) {
    let mut groups: Vec<(Id, Vec<Clip>)> = vec![];
    for (t, c) in items { match groups.iter_mut().find(|g| g.0 == t) { Some(g) => g.1.push(c), None => groups.push((t, vec![c])) } }
    let at = |s: &Sequence, id: &Id| s.tracks.iter().position(|t| &t.id == id).unwrap_or(0);
    groups.sort_by_key(|g| at(s, &g.0));
    for (t, l) in groups { let i = at(s, &t); seat(s, i, l, mode); }
}
/// Adds a movement that was built from frame 0 onto an earlier animation, from frame `at` on. Where both overlap they are summed, so the speed never jumps.
fn join<T: Clone, const N: usize>(new: &mut T, old: &T, at: i64, n: i64, duration: i64, parts: impl Fn(&mut T) -> [&mut Param; N]) {
    let mut before = old.clone();
    for (q, o) in parts(new).into_iter().zip(parts(&mut before)) {
        if !q.animated() { *q = o.clone(); continue; }
        let first = q.at(0.0);
        let end = (at + n - 1).min(duration - 1);
        let mut keys: Vec<Keyframe> = o.keyframes.iter().filter(|k| k.frame < at).copied().collect();
        if o.keyframes.iter().all(|k| k.frame <= at) {
            // Nothing else moves here, so the movement keeps its own few keyframes.
            let v = o.at(at as f64);
            keys.extend(q.keyframes.iter().map(|k| Keyframe { frame: k.frame + at, value: v + k.value - first, easing: k.easing }));
        } else {
            let sum = |f: i64| o.at(f as f64) + q.at((f - at) as f64) - first;
            // The key before the join must still reach the old value there.
            if let (Some(l), true) = (keys.last().copied(), at > 0) { let gap = at - l.frame; if gap > 1 { keys.extend((l.frame + 1..at).step_by(2).map(|f| Keyframe { frame: f, value: o.at(f as f64), easing: Easing::Linear })); } }
            let mut f = at;
            while f < end { keys.push(Keyframe { frame: f, value: sum(f), easing: Easing::Linear }); f += 2; }
            keys.push(Keyframe { frame: end, value: sum(end), easing: Easing::Linear });
        }
        q.set_keys(keys);
    }
}
fn ripple(t: &mut Track, from: i64, by: i64) { for c in t.clips.iter_mut().filter(|c| c.start >= from) { c.start += by; } }

/// Choose a track for a new clip: the requested one, else a free one of the right kind, else a new one on top.
fn pick_track(p: &mut Project, want: Option<&Id>, kind: TrackKind, start: i64, end: i64, overlay: bool) -> Result<usize> {
    let s = p.seq_mut();
    if let Some(id) = want {
        let i = s.tracks.iter().position(|t| &t.id == id).ok_or_else(|| KeoError::NotFound(format!("track {id}")))?;
        if s.tracks[i].locked { return invalid(format!("Track {} is locked", s.tracks[i].name)); }
        if s.tracks[i].kind != kind { return invalid(format!("{} is not a {} track", s.tracks[i].name, if kind == TrackKind::Video { "video" } else { "audio" })); }
        return Ok(i);
    }
    let free = |t: &Track| !t.locked && t.kind == kind && !t.clips.iter().any(|c| c.start < end && c.end() > start);
    if overlay {
        // Above every visible clip in this range.
        let top = s.tracks.iter().enumerate().filter(|(_, t)| t.kind == kind && t.clips.iter().any(|c| c.start < end && c.end() > start)).map(|(i, _)| i).max();
        let from = top.map(|i| i + 1).unwrap_or_else(|| s.tracks.iter().position(|t| t.kind == kind).map(|i| i + 1).unwrap_or(0));
        if let Some(i) = (from..s.tracks.len()).find(|i| free(&s.tracks[*i])) { return Ok(i); }
    } else if let Some(i) = s.tracks.iter().position(free) { return Ok(i); }
    Ok(add_track(s, kind, None, None))
}
fn add_track(s: &mut Sequence, kind: TrackKind, name: Option<String>, index: Option<usize>) -> usize {
    let n = s.tracks.iter().filter(|t| t.kind == kind).count() + 1;
    let t = Track::new(kind, name.unwrap_or_else(|| format!("{}{n}", if kind == TrackKind::Video { "V" } else { "A" })));
    // Video tracks stay grouped before audio tracks.
    let videos = s.tracks.iter().filter(|t| t.kind == TrackKind::Video).count();
    let i = match kind { TrackKind::Video => index.unwrap_or(videos).min(videos), TrackKind::Audio => index.unwrap_or(s.tracks.len()).clamp(videos, s.tracks.len()) };
    s.tracks.insert(i, t);
    i
}
/// Transitions may not be longer than their clip, and both ends may not overlap.
fn tidy(c: &mut Clip) {
    if let Some(t) = &mut c.transition_in { t.duration = t.duration.clamp(1, c.duration); }
    let used = c.transition_in.as_ref().map(|t| t.duration).unwrap_or(0);
    if let Some(t) = &mut c.transition_out { t.duration = t.duration.clamp(1, (c.duration - used).max(1)); }
    if let Some(a) = &mut c.animation_in { a.duration = a.duration.clamp(1, c.duration); }
    let used = c.animation_in.as_ref().map(|a| a.duration).unwrap_or(0);
    if let Some(a) = &mut c.animation_out { a.duration = a.duration.clamp(1, (c.duration - used).max(1)); }
    c.audio.fade_in = c.audio.fade_in.clamp(0, c.duration);
    c.audio.fade_out = c.audio.fade_out.clamp(0, c.duration);
}

fn run(p: &mut Project, cmd: &EditCommand) -> Result<Outcome> {
    use EditCommand::*;
    let mut out = Outcome::default();
    match cmd.clone() {
        AddClip { media_id, track_id, start, duration, source_in, mode } => {
            let m = p.media(&media_id).cloned().ok_or_else(|| KeoError::NotFound(format!("media {media_id}")))?;
            if start < 0 { return invalid("start must be 0 or later"); }
            let fps = p.settings.fps;
            let total = if m.is_still() || m.duration <= 0.0 { None } else { Some((m.duration * fps.fps() + 1e-6).floor().max(1.0) as i64) };
            let sin = source_in.unwrap_or(0).max(0);
            if let Some(t) = total { if sin >= t { return invalid(format!("source_in {sin} is past the end of \"{}\" ({t} frames)", m.name)); } }
            let avail = total.map(|t| t - sin);
            let d = duration.unwrap_or_else(|| avail.unwrap_or_else(|| fps.frame(still_seconds()).max(1)));
            if d < 1 { return invalid("duration must be at least 1 frame"); }
            let d = avail.map(|a| d.min(a)).unwrap_or(d);
            let kind = if m.kind == MediaKind::Audio { TrackKind::Audio } else { TrackKind::Video };
            let ti = pick_track(p, track_id.as_ref(), kind, start, start + d, false)?;
            let mut c = Clip::new(m.name.clone(), ClipSource::Media { media_id }, start, d);
            c.source_in = sin;
            if m.kind == MediaKind::Svg { c.fit = Fit::Contain; }
            out.created.push(c.id.clone());
            seat(p.seq_mut(), ti, vec![c], mode);
        }
        AddText { start, duration, track_id, text, x, y } => {
            if text.content.is_empty() { return invalid("Text is empty"); }
            let name: String = text.content.replace('\n', " ").chars().take(40).collect();
            add_generated(p, &mut out, ClipSource::Text { text: Box::new(text) }, name, start, duration, track_id, x, y)?;
        }
        AddShape { start, duration, track_id, shape, x, y } => { let n = shape.kind.replace('_', " "); add_generated(p, &mut out, ClipSource::Shape { shape }, n, start, duration, track_id, x, y)?; }
        AddGraphic { graphic, start, duration, lines, color, x, y } => {
            let made = crate::graphics::build(&p.settings, &graphic, start, duration, &lines, color.as_deref(), finite(x, "x")?, finite(y, "y")?)?;
            let name = crate::graphics::GRAPHICS.iter().find(|g| g.id == graphic).map(|g| g.name).unwrap_or("Graphic");
            // Many layers become one clip that can be opened; a few stay side by side as a group.
            if made.len() > 4 {
                let (a, b) = (start, made.iter().map(|c| c.end()).max().unwrap_or(start + 1));
                let mut inner = Sequence { id: new_id("seq"), name: name.into(), tracks: vec![], markers: vec![] };
                for (i, mut c) in made.into_iter().enumerate() { c.start -= a; let mut t = Track::new(TrackKind::Video, format!("V{}", i + 1)); t.clips.push(c); inner.tracks.push(t); }
                let c = Clip::new(name, ClipSource::Sequence { sequence_id: inner.id.clone() }, a, b - a);
                p.sequences.push(inner);
                let ti = pick_track(p, None, TrackKind::Video, a, b, true)?;
                out.created.push(c.id.clone());
                insert_sorted(&mut p.seq_mut().tracks[ti], c);
            } else {
                let group = (made.len() > 1).then(|| new_id("group"));
                for mut c in made {
                    c.group = group.clone();
                    let ti = pick_track(p, None, TrackKind::Video, c.start, c.end(), true)?;
                    out.created.push(c.id.clone());
                    insert_sorted(&mut p.seq_mut().tracks[ti], c);
                }
            }
        }
        StaggerClips { clip_ids, frames } => {
            if clip_ids.len() < 2 { return invalid("Select two or more clips first"); }
            if !(1..=100_000).contains(&frames) { return invalid("frames must be 1 or more"); }
            let first = clip_ids.iter().map(|i| locate(p, i).map(|(t, c)| p.seq().tracks[t].clips[c].start)).collect::<Result<Vec<_>>>()?.into_iter().min().unwrap_or(0);
            // Taken out first, so that they do not stand in each other's way.
            let mut held = vec![];
            for (n, id) in clip_ids.iter().enumerate() { let (t, i) = locate(p, id)?; let mut c = p.seq_mut().tracks[t].clips.remove(i); c.start = first + n as i64 * frames; held.push((t, c)); }
            for (t, c) in held {
                let tr = &p.seq().tracks[t];
                let clash = tr.clips.iter().any(|x| x.start < c.end() && x.end() > c.start);
                let kind = tr.kind;
                let t = if clash { pick_track(p, None, kind, c.start, c.end(), kind == TrackKind::Video)? } else { t };
                insert_sorted(&mut p.seq_mut().tracks[t], c);
            }
        }
        AddSolid { start, duration, track_id, color } => add_generated(p, &mut out, ClipSource::Solid { color }, "Solid".into(), start, duration, track_id, 0.0, 0.0)?,
        AddAdjustment { start, duration, track_id } => add_generated(p, &mut out, ClipSource::Adjustment, "Adjustment Layer".into(), start, duration, track_id, 0.0, 0.0)?,
        AddCamera { start, duration } => {
            if start < 0 || duration < 1 { return invalid("start must be 0 or later and duration at least 1 frame"); }
            let s = p.seq_mut();
            let hits = |c: &Clip| c.start < start + duration && c.end() > start;
            if s.tracks.iter().flat_map(|t| &t.clips).any(|c| c.camera.is_some() && hits(c)) { return invalid("There is already a 3D camera at this time"); }
            for t in s.tracks.iter_mut().filter(|t| t.kind == TrackKind::Video && !t.locked && !t.name.to_lowercase().contains("caption")) { for c in t.clips.iter_mut().filter(|c| hits(c) && !matches!(c.source, ClipSource::Adjustment)) { c.three_d = true; } }
            // What lies at the very back fills the frame, so its edges must never show.
            if let Some(t) = s.tracks.iter_mut().find(|t| t.kind == TrackKind::Video && !t.locked && t.clips.iter().any(&hits)) { for c in t.clips.iter_mut().filter(|c| c.three_d && hits(c) && c.media_id().is_some() && c.fit == Fit::Cover) { c.mirror_edges = true; } }
            let i = add_track(s, TrackKind::Video, Some("3D camera".into()), None);
            let mut c = Clip::new("3D camera", ClipSource::Adjustment, start, duration);
            c.camera = Some(Camera::default());
            out.created.push(c.id.clone());
            place(&mut s.tracks[i], c, PlaceMode::Overwrite);
        }
        SpreadLayers { clip_ids, distance } => {
            let gap = finite(distance, "distance")?.clamp(0.0, 2000.0);
            let far = camera_distance(p.settings.width as f64, p.settings.height as f64);
            let s = p.seq_mut();
            let rows: Vec<usize> = s.tracks.iter().enumerate().filter(|(_, t)| t.kind == TrackKind::Video && t.clips.iter().any(|c| clip_ids.contains(&c.id) && c.camera.is_none() && !matches!(c.source, ClipSource::Adjustment))).map(|x| x.0).collect();
            if rows.is_empty() { return invalid("Choose layers with a picture"); }
            let middle = (rows.len() - 1) as f64 / 2.0;
            // Many tracks share the depth, or the footage would end up far away behind them.
            let gap = gap.min((1200f64.max(gap)) / (rows.len() as f64 - 1.0).max(1.0));
            for (n, i) in rows.iter().enumerate() {
                let z = ((middle - n as f64) * gap).max(-0.6 * far);
                for c in s.tracks[*i].clips.iter_mut().filter(|c| clip_ids.contains(&c.id) && !matches!(c.source, ClipSource::Adjustment)) {
                    // Moving away makes a layer look smaller, so it grows by the same amount.
                    let k = (far + z) / (far + c.transform.z.at(0.0)).max(1.0);
                    for q in [&mut c.transform.scale, &mut c.transform.x, &mut c.transform.y] { q.value *= k; for f in &mut q.keyframes { f.value *= k; } }
                    c.transform.z = z.into(); c.three_d = true;
                }
            }
        }
        Animate3d { clip_id, movement, amount, easing, from, length } => {
            let a = finite(amount, "amount")?.clamp(0.0, 1.0);
            let far = camera_distance(p.settings.width as f64, p.settings.height as f64);
            let (w, h) = (p.settings.width as f64, p.settings.height as f64);
            let rate = p.settings.fps.fps();
            let c = clip_mut(p, &clip_id)?;
            let cam = c.camera.is_some();
            if !cam && matches!(c.source, ClipSource::Adjustment) { return invalid("Only pictures, titles, elements and the 3D camera can move in 3D"); }
            if !cam && c.media_id().is_some() && c.duration < 1 { return invalid("The clip is too short"); }
            let whole = (c.transform.clone(), c.camera.clone());
            // A shot that joins the one before begins a little earlier, so the first is still slowing down while the next speeds up.
            let joined = from.map(|f| { let f = f.clamp(0, (c.duration - 2).max(0)); let n = length.unwrap_or(c.duration - f).clamp(2, (c.duration - f).max(2)); let lead = if f > 0 { (n / 4).min(f).min((rate * 0.6) as i64) } else { 0 }; (f - lead, n + lead) });
            let span = joined.map_or(c.duration, |j| j.1);
            let end = (span - 1).max(1);
            let key = |x: f64, y: f64| { let mut q = Param::from(x); q.set_keys(vec![Keyframe { frame: 0, value: x, easing }, Keyframe { frame: end, value: y, easing: Easing::Linear }]); q };
            let many = |f: &dyn Fn(f64) -> f64, step: f64| { let n = ((span as f64 / (rate * step)).ceil() as i64).clamp(2, 1600); let mut q = Param::from(f(0.0)); q.set_keys((0..=n).map(|i| { let t = i as f64 / n as f64; Keyframe { frame: (end as f64 * t).round() as i64, value: f(t), easing: Easing::EaseInOut } }).collect()); q };
            let secs = span as f64 / rate;
            // Moving in is further along for a camera and nearer for a layer.
            let near = if cam { 1.0 } else { -1.0 };
            let side = if cam { 1.0 } else { -1.0 };
            let old = c.transform.clone();
            // Where the clip rests without its movement. A ready movement keeps that place in `value`, or trying one after another would carry it further away each time.
            let rest = |q: &Param| match (q.keyframes.first(), q.keyframes.last()) {
                (Some(a), Some(b)) if cam && b.value == 0.0 && a.value == q.value => 0.0, // Moved by a version that did not keep it.
                _ => q.value,
            };
            let base = (rest(&old.x), rest(&old.y), rest(&old.z));
            let roll = rest(&old.rotation);
            // Another movement also takes back what the last one did to the lens and the focus. Keyframes made by hand stay.
            if let Some(k) = c.camera.as_mut().filter(|_| from.is_none_or(|f| f <= 0)) {
                let made = |q: &Param, v: f64| q.keyframes.len() == 2 && q.keyframes.iter().any(|k| (k.value - v).abs() < 1e-6);
                if made(&k.lens, 50.0) { k.lens = 50.0.into(); }
                if made(&k.focus, far * 0.75) { k.focus = 0.0.into(); k.blur = 0.0.into(); }
            }
            let mut t = Transform { x: Param::from(base.0), y: Param::from(base.1), z: Param::from(base.2), rotation_x: 0.0.into(), rotation_y: 0.0.into(), rotation: roll.into(), ..old };
            let (turn, tilt) = (a * 60.0, a * 40.0);
            use Move3d::*;
            match movement {
                OrbitLeft => t.rotation_y = key(-turn * 0.5, turn * 0.5),
                OrbitRight => t.rotation_y = key(turn * 0.5, -turn * 0.5),
                PushIn => t.z = key(base.2, base.2 + near * far * a * 0.6),
                PullOut => t.z = key(base.2 + near * far * a * 0.6, base.2),
                TruckLeft => t.x = key(base.0 + side * w * a * 0.4, base.0 - side * w * a * 0.4),
                TruckRight => t.x = key(base.0 - side * w * a * 0.4, base.0 + side * w * a * 0.4),
                CraneUp => { t.rotation_x = key(-tilt * 0.6, tilt * 0.4); t.y = key(base.1 + side * h * a * 0.2, base.1 - side * h * a * 0.1); }
                CraneDown => { t.rotation_x = key(tilt * 0.6, -tilt * 0.4); t.y = key(base.1 - side * h * a * 0.2, base.1 + side * h * a * 0.1); }
                Roll => t.rotation = key(-a * 30.0, a * 30.0),
                FlyIn => { t.z = key(base.2 - near * far * (0.6 + a), base.2); t.rotation_x = key(-tilt, 0.0); t.rotation_y = key(turn * 0.6, 0.0); }
                FlyOut => { t.z = key(base.2, base.2 - near * far * (0.6 + a)); t.rotation_x = key(0.0, tilt); t.rotation_y = key(0.0, -turn * 0.6); }
                Vertigo => {
                    let Some(k) = &mut c.camera else { return invalid("Vertigo needs a 3D camera") };
                    // The lens widens as the camera moves in, so the middle keeps its size and the depth around it stretches.
                    let q = 1.0 - a * 0.6; k.lens = key(50.0, 50.0 * q); t.z = key(0.0, far * (1.0 - q));
                }
                Handheld => {
                    // A slow sway, the hand itself and a fine tremble; the turning follows the hand a moment later.
                    let wave = |p: f64, r: f64| move |x: f64| { let s = x * secs * r; 0.6 * (s * 3.4 + p).sin() * (0.7 + 0.3 * (s * 1.3 + p * 1.7).sin()) + 0.3 * (s * 12.1 + p * 2.3).sin() * (0.6 + 0.4 * (s * 2.9 + p).sin()) + 0.1 * (s * 29.0 + p * 0.7).sin() };
                    let late = 0.09 / secs.max(0.1);
                    let (f, g, u) = (wave(0.4, 1.0), wave(2.1, 1.1), wave(3.3, 0.8));
                    t.x = many(&|x| base.0 + f(x) * w * a * 0.022, 0.05); t.y = many(&|x| base.1 + g(x) * h * a * 0.022, 0.05);
                    t.rotation_y = many(&|x| f(x - late) * a * 5.0, 0.05); t.rotation_x = many(&|x| g(x - late) * a * 4.0, 0.05); t.rotation = many(&|x| u(x - late) * a * 2.2, 0.05);
                }
                Swing => t.rotation_y = many(&|x| (x * secs * 5.0).cos() * a * 70.0 * (-x * secs * 0.9).exp(), 0.12),
                Turn => t.rotation_y = key(0.0, 360.0 * (a * 2.5).round().max(1.0)),
                Tumble => { let n = 360.0 * (a * 2.5).round().max(1.0); t.rotation_x = key(0.0, n); t.rotation = key(0.0, n * 0.5); }
                Float => { t.rotation_y = many(&|x| (x * secs * 1.1).sin() * a * 28.0, 0.25); t.rotation_x = many(&|x| (x * secs * 0.8 + 1.0).sin() * a * 18.0, 0.25); t.y = many(&|x| base.1 + (x * secs * 1.4).sin() * h * a * 0.03, 0.25); }
                ArcReveal => { t.rotation_y = key(-turn, turn); t.x = key(base.0 - side * w * a * 0.12, base.0 + side * w * a * 0.12); }
                LiftUp => t.y = key(base.1 + side * h * a * 0.5, base.1 - side * h * a * 0.5),
                LowerDown => t.y = key(base.1 - side * h * a * 0.5, base.1 + side * h * a * 0.5),
                GlideLeft => { t.x = key(base.0 + side * w * a * 0.45, base.0 - side * w * a * 0.45); t.rotation_y = key(turn * 0.3, -turn * 0.3); }
                GlideRight => { t.x = key(base.0 - side * w * a * 0.45, base.0 + side * w * a * 0.45); t.rotation_y = key(-turn * 0.3, turn * 0.3); }
                CraneReveal => { t.y = key(base.1 + side * h * a * 0.6, base.1 - side * h * a * 0.15); t.z = key(base.2 + near * far * a * 0.45, base.2); t.rotation_x = key(-tilt * 0.8, tilt * 0.5); }
                SpiralIn => { t.z = key(base.2 - near * far * a * 0.5, base.2 + near * far * a * 0.35); t.rotation_y = key(-turn * 1.1, 0.0); t.rotation = key(-a * 28.0, 0.0); }
                SpiralOut => { t.z = key(base.2 + near * far * a * 0.35, base.2 - near * far * a * 0.5); t.rotation_y = key(0.0, turn * 1.1); t.rotation = key(0.0, a * 28.0); }
                Overhead => { t.rotation_x = key(0.0, (a * 150.0).min(80.0)); t.rotation_y = key(0.0, turn * 0.5); t.z = key(base.2, base.2 - near * far * a * 0.2); }
                GroundRise => { t.rotation_x = key(-(a * 110.0).min(70.0), tilt * 0.25); t.y = key(base.1 + side * h * a * 0.35, base.1); t.z = key(base.2 + near * far * a * 0.3, base.2); }
                FocusPull | FocusAway => {
                    let Some(k) = &mut c.camera else { return invalid("Pulling focus needs a 3D camera") };
                    let (deep, soft) = (far * 0.75, 25.0 + a * 75.0);
                    k.focus = if matches!(movement, FocusPull) { key(deep, 0.0) } else { key(0.0, deep) }; k.blur = match joined { Some((f, _)) => key(k.blur.at(f as f64), soft), None => soft.into() }; t.z = key(base.2, base.2 + far * a * 0.12);
                }
                Suspense => {
                    t.z = key(base.2 - near * far * a * 0.18, base.2 + near * far * a * 0.28); t.x = key(base.0, base.0 + side * w * a * 0.08); t.rotation = key(0.0, -a * 7.0);
                    if let Some(k) = &mut c.camera { k.lens = key(50.0, 50.0 + a * 30.0); }
                }
                VertigoOut => {
                    let Some(k) = &mut c.camera else { return invalid("Vertigo needs a 3D camera") };
                    let q = 1.0 - a * 0.6; k.lens = key(50.0 * q, 50.0); t.z = key(far * (1.0 - q), 0.0);
                }
                // Swings in fast, goes a little too far and settles.
                WhipTurn => { let f = move |x: f64| { let s = x * secs; -(1.0 + s * 3.0) * (-s * 6.5).exp() * (s * 5.0).cos() }; t.rotation_y = many(&|x| f(x) * a * 150.0, 0.04); t.x = many(&|x| base.0 + side * f(x) * w * a * 0.35, 0.04); }
                Pendulum => { t.rotation_y = many(&|x| (x * secs * 1.6).sin() * a * 55.0, 0.15); t.rotation = many(&|x| (x * secs * 1.6 - 0.5).sin() * a * 6.0, 0.15); }
                Drone => {
                    t.rotation_y = many(&|x| ((x - 0.5) * 1.6 + 0.12 * (x * secs * 0.9).sin()) * a * 50.0, 0.2); t.rotation_x = many(&|x| a * (34.0 - 12.0 * x + 4.0 * (x * secs * 0.7).sin()), 0.2);
                    t.z = many(&|x| base.2 + near * far * a * (0.35 * x - 0.15), 0.2); t.y = many(&|x| base.1 + (x * secs * 1.3).sin() * h * a * 0.03, 0.2); t.rotation = many(&|x| (x * secs * 0.8 + 0.6).sin() * a * 5.0, 0.2);
                }
                Walk => {
                    // Two steps a second: the head drops on each step and leans to the side of the foot.
                    let step = move |x: f64| x * secs * std::f64::consts::PI * 1.9;
                    t.y = many(&|x| base.1 + (step(x).sin().abs() - 0.5) * h * a * 0.05, 0.05); t.x = many(&|x| base.0 + step(x).cos() * w * a * 0.018, 0.05);
                    t.rotation = many(&|x| step(x - 0.03 / secs.max(0.1)).cos() * a * 2.4, 0.05); t.z = many(&|x| base.2 + near * far * a * 0.45 * x, 0.2);
                }
                Quake => {
                    let n = move |x: f64, p: f64| { let s = x * secs; let e = 0.35 + 0.65 * (0.5 + 0.5 * (s * 2.1).sin()).powi(2); e * (0.6 * (s * 41.0 + p).sin() + 0.4 * (s * 67.0 + p * 3.1).sin()) };
                    t.x = many(&|x| base.0 + n(x, 0.3) * w * a * 0.05, 0.03); t.y = many(&|x| base.1 + n(x, 1.9) * h * a * 0.06, 0.03); t.rotation = many(&|x| n(x, 4.0) * a * 5.0, 0.03); t.rotation_x = many(&|x| n(x, 2.7) * a * 6.0, 0.03);
                }
                FlyThrough => { t.z = key(base.2 - near * far * a * 0.4, base.2 + near * far * (0.4 + a * 0.5)); if let Some(k) = &mut c.camera { k.lens = key(50.0, 50.0 - a * 22.0); } t.rotation_y = key(-turn * 0.25, turn * 0.15); }
                DutchPush => { t.rotation = key(0.0, a * 34.0); t.z = key(base.2, base.2 + near * far * a * 0.45); t.rotation_y = key(0.0, -turn * 0.3); }
            }
            if let Some((at, n)) = joined.filter(|_| from.is_some_and(|f| f > 0)) { join(&mut t, &whole.0, at, n, c.duration, |t| [&mut t.x, &mut t.y, &mut t.z, &mut t.rotation_x, &mut t.rotation_y, &mut t.rotation]); if let (Some(k), Some(o)) = (&mut c.camera, &whole.1) { join(k, o, at, n, c.duration, |k| [&mut k.lens, &mut k.focus, &mut k.blur]); for f in &mut k.lens.keyframes { f.value = f.value.clamp(12.0, 200.0); } } }
            for (q, v) in [(&mut t.x, base.0), (&mut t.y, base.1), (&mut t.z, base.2), (&mut t.rotation_x, 0.0), (&mut t.rotation_y, 0.0), (&mut t.rotation, roll)] { q.value = v; }
            c.transform = t;
        }
        RemoveClips { clip_ids, ripple: r } => {
            for id in &clip_ids {
                let (t, c) = locate(p, id)?;
                let tr = &mut p.seq_mut().tracks[t];
                let gone = tr.clips.remove(c);
                if r { ripple(tr, gone.end(), -gone.duration); }
            }
        }
        MoveClip { clip_id, start, track_id, mode } => {
            if start < 0 { return invalid("start must be 0 or later"); }
            let (t, c) = locate(p, &clip_id)?;
            let kind = p.seq().tracks[t].kind;
            let to = match &track_id { Some(_) => pick_track(p, track_id.as_ref(), kind, 0, 0, false)?, None => t };
            let mut clip = p.seq_mut().tracks[t].clips.remove(c);
            clip.start = start;
            seat(p.seq_mut(), to, vec![clip], mode);
        }
        MoveClips { clip_ids, delta, track_delta, mode } => {
            let mut moving = vec![];
            for id in &clip_ids { let (t, c) = locate(p, id)?; moving.push((t, p.seq_mut().tracks[t].clips.remove(c))); }
            let min = moving.iter().map(|(_, c)| c.start).min().unwrap_or(0);
            let delta = delta.max(-min);
            let s = p.seq_mut();
            for (t, c) in &moving {
                let to = *t as i64 + track_delta as i64;
                if to < 0 || to as usize >= s.tracks.len() || s.tracks[to as usize].kind != s.tracks[*t].kind { return invalid(format!("\"{}\" cannot move to that track", c.name)); }
                if s.tracks[to as usize].locked { return invalid(format!("Track {} is locked", s.tracks[to as usize].name)); }
            }
            let items = moving.into_iter().map(|(t, mut c)| { c.start += delta; (s.tracks[(t as i64 + track_delta as i64) as usize].id.clone(), c) }).collect();
            seat_all(s, items, mode);
        }
        TrimClip { clip_id, start, end, ripple: r } => {
            let (t, i) = locate(p, &clip_id)?;
            let max = { let c = &p.seq().tracks[t].clips[i]; p.source_len(c) };
            let tr = &mut p.seq_mut().tracks[t];
            let old = tr.clips[i].clone();
            let mut c = old.clone();
            let (mut s, mut e) = (start.unwrap_or(c.start), end.unwrap_or(c.end()));
            if e <= s { return invalid("The clip must keep at least 1 frame"); }
            s = s.max(0);
            if s > c.start { let at = s.min(c.end() - 1); cut_left(&mut c, at); c.transition_in = old.transition_in.clone(); c.animation_in = old.animation_in.clone(); c.audio.fade_in = old.audio.fade_in; }
            else if s < c.start {
                let mut grow = c.start - s;
                if max.is_some() && !c.speed.animated() {
                    let room = if c.reverse { max.unwrap() - c.source_in - time::source_span(&c) } else { c.source_in };
                    grow = grow.min((room as f64 / c.speed.value).floor() as i64).max(0);
                }
                if !c.reverse && has_time(&c) && max.is_some() { c.source_in = (c.source_in - (grow as f64 * c.speed.at(0.0)).round() as i64).max(0); }
                for q in c.all_params_mut() { q.shift(grow); }
                for q in &mut c.tracking { q.first_frame += grow; }
                if let Some(a) = &mut c.animation_combo { a.offset = (a.offset - grow).rem_euclid(a.duration.max(1)); }
                c.start -= grow; c.duration += grow;
            }
            if e < c.end() { let (o, an, f) = (c.transition_out.clone(), c.animation_out.clone(), c.audio.fade_out); let at = e.max(c.start + 1); cut_right(&mut c, at); c.transition_out = o; c.animation_out = an; c.audio.fade_out = f; }
            else if e > c.end() {
                let mut d = e - c.start;
                if let Some(m) = max {
                    if c.reverse { let extra = (((d - c.duration) as f64) * c.speed.value).round() as i64; let take = extra.min(c.source_in); c.source_in -= take; d = c.duration + (take as f64 / c.speed.value).floor() as i64; }
                    else if !c.speed.animated() { d = d.min((((m - c.source_in) as f64) / c.speed.value).floor() as i64).max(1); }
                    else { while d > c.duration && c.source_in as f64 + time::consumed(&c, d as f64) > m as f64 { d -= 1; } }
                }
                c.duration = d.max(1);
            }
            tidy(&mut c);
            e = c.end();
            tr.clips.remove(i);
            if r {
                if s != old.start { let shift = c.start - old.start; c.start = old.start; e -= shift; }
                ripple(tr, old.end(), e - old.end());
                insert_sorted(tr, c);
            } else { place(tr, c, PlaceMode::Overwrite); }
        }
        SlipClip { clip_id, source_in } => {
            let (t, i) = locate(p, &clip_id)?;
            let c = &p.seq().tracks[t].clips[i];
            if !has_time(c) { return invalid("This clip has no source footage to slip"); }
            let max = p.source_len(c).map(|m| (m - time::source_span(c)).max(0)).unwrap_or(i64::MAX);
            let c = &mut p.seq_mut().tracks[t].clips[i];
            c.source_in = source_in.clamp(0, max);
            unsteady(c);
        }
        SplitClip { clip_id, frame } => {
            let (t, i) = locate(p, &clip_id)?;
            let tr = &mut p.seq_mut().tracks[t];
            let c = &tr.clips[i];
            if frame <= c.start || frame >= c.end() { return invalid(format!("Frame {frame} is not inside the clip ({}..{})", c.start, c.end())); }
            let mut r = c.clone();
            cut_left(&mut r, frame);
            r.id = new_id("clip");
            cut_right(&mut tr.clips[i], frame);
            out.created.push(r.id.clone());
            // Linked clips cut at the same frame give two linked pairs.
            if let Some(l) = &mut r.link { *l = format!("{l}_{frame}"); }
            tr.clips.insert(i + 1, r);
        }
        DuplicateClips { clip_ids, start, above: true } => {
            let mut items = vec![];
            for id in &clip_ids { let (t, c) = locate(p, id)?; let tr = &p.seq().tracks[t]; items.push((t, tr.kind, tr.clips[c].clone())); }
            // An overlay is a picture. Sound is only copied when nothing else was chosen.
            if items.iter().any(|x| x.1 == TrackKind::Video) { items.retain(|x| x.1 == TrackKind::Video); }
            items.sort_by_key(|x| (x.0, x.2.start));
            let delta = start.map(|s| s.max(0) - items.iter().map(|x| x.2.start).min().unwrap_or(0)).unwrap_or(0);
            let (mut sets, mut on) = (Sets::default(), std::collections::HashMap::<usize, Id>::new());
            for (t, kind, mut c) in items {
                c.id = new_id("clip"); sets.renew(&mut c); c.start += delta;
                if kind == TrackKind::Video { c.audio.muted = true; c.transition_in = None; c.transition_out = None; }
                // Copies from one track stay together on one track.
                let same = on.get(&t).cloned().filter(|id| p.seq().track(id).is_some_and(|q| !q.clips.iter().any(|x| x.start < c.end() && x.end() > c.start)));
                let i = pick_track(p, same.as_ref(), kind, c.start, c.end(), true)?;
                on.insert(t, p.seq().tracks[i].id.clone());
                out.created.push(c.id.clone());
                insert_sorted(&mut p.seq_mut().tracks[i], c);
            }
        }
        DuplicateClips { clip_ids, start, .. } => {
            let mut items = vec![];
            for id in &clip_ids { let (t, c) = locate(p, id)?; items.push((t, p.seq().tracks[t].clips[c].clone())); }
            let (a, b) = (items.iter().map(|x| x.1.start).min().unwrap_or(0), items.iter().map(|x| x.1.end()).max().unwrap_or(0));
            let delta = start.map(|s| s.max(0) - a).unwrap_or(b - a);
            let mut sets = Sets::default();
            for (t, mut c) in items { c.id = new_id("clip"); sets.renew(&mut c); c.start += delta; out.created.push(c.id.clone()); place(&mut p.seq_mut().tracks[t], c, PlaceMode::Insert); }
        }
        SetTransition { clip_id, edge, transition } => {
            if let Some(t) = &transition { t.validate()?; }
            let c = clip_mut(p, &clip_id)?;
            match edge { Edge::In => c.transition_in = transition, Edge::Out => c.transition_out = transition }
            tidy(c);
        }
        SetAnimation { clip_id, slot, animation } => {
            if let Some(a) = &animation { a.validate(slot)?; }
            let (t, i) = locate(p, &clip_id)?;
            let tr = &p.seq().tracks[t];
            if animation.is_some() && (tr.kind != TrackKind::Video || matches!(tr.clips[i].source, ClipSource::Adjustment)) { return invalid("Only clips with a picture can be animated"); }
            let c = clip_mut(p, &clip_id)?;
            match slot { Slot::In => c.animation_in = animation, Slot::Out => c.animation_out = animation, Slot::Combo => c.animation_combo = animation }
            tidy(c);
        }
        AddEffect { clip_id, effect, params } => {
            let e = EffectInstance::new(&effect, &params)?;
            out.message = format!("effect_id: {}", e.id);
            let c = clip_mut(p, &clip_id)?;
            let filter = |k: &str| keo_effects::get(k).is_some_and(|d| d.group == "filter");
            // Choosing another filter swaps it instead of stacking looks on top of each other.
            match c.effects.iter().position(|x| filter(&effect) && filter(&x.kind)) { Some(i) => c.effects[i] = e, None => c.effects.push(e) }
        }
        UpdateEffect { clip_id, effect_id, enabled, params, index } => {
            let c = clip_mut(p, &clip_id)?;
            let i = c.effects.iter().position(|e| e.id == effect_id).ok_or_else(|| KeoError::NotFound(format!("effect {effect_id}")))?;
            for (k, v) in params {
                let def = keo_effects::get(&c.effects[i].kind).ok_or_else(|| KeoError::NotFound(format!("effect type {}", c.effects[i].kind)))?;
                let d = def.param(&k).ok_or_else(|| KeoError::Invalid(format!("{} has no parameter \"{k}\"", def.name)))?;
                *c.param_mut(&format!("effects.{effect_id}.{k}"))? = Param::from(finite(v, &k)?.clamp(d.min, d.max));
            }
            if let Some(on) = enabled { c.effects[i].enabled = on; }
            if let Some(n) = index { let e = c.effects.remove(i); let n = n.min(c.effects.len()); c.effects.insert(n, e); }
        }
        RemoveEffect { clip_id, effect_id } => {
            let c = clip_mut(p, &clip_id)?;
            let n = c.effects.len();
            c.effects.retain(|e| e.id != effect_id);
            if n == c.effects.len() { return Err(KeoError::NotFound(format!("effect {effect_id}"))); }
        }
        SetProperty { clip_id, property, value, frame } => {
            finite(value, &property)?;
            if property == "speed" { return invalid("Use set_speed or apply_speed_ramp to change speed"); }
            let q = clip_mut(p, &clip_id)?.param_mut(&property)?;
            match frame { Some(f) if q.animated() => { let e = q.keyframes.iter().rev().find(|k| k.frame <= f).map(|k| k.easing).unwrap_or_default(); q.set_key(Keyframe { frame: f, value, easing: e }) } _ => *q = Param::from(value) }
        }
        SetKeyframes { clip_id, property, keyframes } => {
            for k in &keyframes { finite(k.value, &property)?; }
            if property == "speed" { return invalid("Use apply_speed_ramp to animate speed"); }
            clip_mut(p, &clip_id)?.param_mut(&property)?.set_keys(keyframes);
        }
        AddKeyframe { clip_id, property, keyframe } => { finite(keyframe.value, &property)?; clip_mut(p, &clip_id)?.param_mut(&property)?.set_key(keyframe); }
        RemoveKeyframe { clip_id, property, frame } => { if !clip_mut(p, &clip_id)?.param_mut(&property)?.remove_key(frame) { return Err(KeoError::NotFound(format!("keyframe at {frame}"))); } }
        MoveKeyframes { clip_id, frames, delta, property } => {
            let c = clip_mut(p, &clip_id)?;
            let last = c.duration - 1;
            let mut list = match &property { Some(k) => vec![c.param_mut(k)?], None => c.all_params_mut() };
            let mine = |k: &Keyframe| frames.contains(&k.frame);
            let all: Vec<i64> = list.iter().flat_map(|q| q.keyframes.iter().filter(|k| mine(k)).map(|k| k.frame)).collect();
            let (Some(a), Some(b)) = (all.iter().min().copied(), all.iter().max().copied()) else { return Err(KeoError::NotFound("keyframe there".into())); };
            let d = delta.clamp((-a).min(0), (last - b).max(0));
            for q in &mut list {
                if !q.keyframes.iter().any(mine) { continue; }
                let (mut go, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut q.keyframes).into_iter().partition(mine);
                for k in &mut go { k.frame += d; }
                let at: Vec<i64> = go.iter().map(|k| k.frame).collect();
                go.extend(stay.into_iter().filter(|k| !at.contains(&k.frame)));
                q.set_keys(go);
            }
        }
        RemoveKeyframes { clip_id, frames } => { let c = clip_mut(p, &clip_id)?; let mut n = 0; for q in c.all_params_mut() { for f in &frames { n += q.remove_key(*f) as usize; } } if n == 0 { return Err(KeoError::NotFound("keyframe there".into())); } }
        ApplyCameraMove { clip_id, movement, amount, easing, motion_blur } => {
            let a = finite(amount, "amount")?.clamp(0.0, 1.0);
            let (w, h) = (p.settings.width as f64, p.settings.height as f64);
            let c = clip_mut(p, &clip_id)?;
            let end = c.duration - 1;
            let key = |x: f64, y: f64| { let mut q = Param::from(x); q.set_keys(vec![Keyframe { frame: 0, value: x, easing }, Keyframe { frame: end.max(1), value: y, easing: Easing::Linear }]); q };
            let t = &mut c.transform;
            // Moves that travel are scaled up enough that the edge of the picture never shows.
            let cover = 1.0 + a;
            use CameraMove::*;
            match movement {
                ZoomIn => t.scale = key(1.0, 1.0 + a),
                ZoomOut => t.scale = key(1.0 + a, 1.0),
                PanLeft => { t.scale = Param::from(cover); t.x = key(w * a / 2.0, -w * a / 2.0); }
                PanRight => { t.scale = Param::from(cover); t.x = key(-w * a / 2.0, w * a / 2.0); }
                TiltUp => { t.scale = Param::from(cover); t.y = key(-h * a / 2.0, h * a / 2.0); }
                TiltDown => { t.scale = Param::from(cover); t.y = key(h * a / 2.0, -h * a / 2.0); }
                PushRotate => { t.scale = key(1.0 + a * 0.5, 1.0 + a * 1.5); t.rotation = key(-a * 8.0, a * 8.0); }
                KenBurns => { t.scale = key(1.0 + a * 0.4, 1.0 + a * 1.4); t.x = key(-w * a * 0.2, w * a * 0.2); t.y = key(h * a * 0.12, -h * a * 0.12); }
                Drift => { t.scale = Param::from(cover); t.x = key(-w * a * 0.3, w * a * 0.3); t.y = key(-h * a * 0.2, h * a * 0.2); }
            }
            c.motion_blur = motion_blur.clamp(0.0, 1.0);
        }
        SetGrade { clip_id, grade } => {
            let g = &mut clip_mut(p, &clip_id)?.grade;
            grade.apply(g);
            g.exposure = g.exposure.clamp(-5.0, 5.0);
            for v in [&mut g.contrast, &mut g.saturation, &mut g.vibrance, &mut g.temperature, &mut g.tint, &mut g.highlights, &mut g.shadows, &mut g.whites, &mut g.blacks] { *v = v.clamp(-100.0, 100.0); }
            for v in g.lift.iter_mut().chain(&mut g.gamma).chain(&mut g.gain) { *v = v.clamp(-1.0, 1.0); }
            g.lut_intensity = g.lut_intensity.clamp(0.0, 1.0);
            for q in [&mut g.curve_master, &mut g.curve_r, &mut g.curve_g, &mut g.curve_b] { for v in q.iter_mut().flatten() { *v = v.clamp(0.0, 1.0); } q.sort_by(|a, b| a[0].total_cmp(&b[0])); }
        }
        ResetGrade { clip_id } => clip_mut(p, &clip_id)?.grade = Grade::default(),
        SetText { clip_id, text } => { let c = clip_mut(p, &clip_id)?; let ClipSource::Text { text: t } = &mut c.source else { return invalid("Not a text clip") }; let renamed = text.content.clone(); text.apply(t); t.size = t.size.clamp(4.0, 2000.0); if let Some(n) = renamed { c.name = n.replace('\n', " ").chars().take(40).collect(); } }
        SetShape { clip_id, shape } => { let ClipSource::Shape { shape: s } = &mut clip_mut(p, &clip_id)?.source else { return invalid("Not an element clip") }; shape.apply(s); }
        SetSpeed { clip_id, speed, ripple: r, smooth } => {
            if !(0.05..=20.0).contains(&speed) { return invalid("Speed must be between 0.05 and 20"); }
            retime(p, &clip_id, r, |c| { let span = time::source_span(c); c.speed = Param::from(speed); if let Some(s) = smooth { c.frame_blend = s; } ((span as f64 / speed).round() as i64).max(1) })?;
        }
        ApplySpeedRamp { clip_id, mut points, ripple: r } => {
            if points.len() < 2 { return invalid("A speed ramp needs at least 2 points"); }
            if points.iter().any(|q| !(0.05..=20.0).contains(&q.speed)) { return invalid("Speed must be between 0.05 and 20"); }
            points.sort_by(|a, b| a.position.total_cmp(&b.position));
            retime(p, &clip_id, r, |c| {
                let span = time::source_span(c) as f64;
                let keys = |d: i64| points.iter().map(|q| Keyframe { frame: (q.position.clamp(0.0, 1.0) * d as f64).round() as i64, value: q.speed, easing: Easing::EaseInOut }).collect::<Vec<_>>();
                let mut d = c.duration;
                // Length and curve depend on each other; this settles in a few rounds.
                for _ in 0..12 { c.speed.set_keys(keys(d)); let used = time::consumed(c, d as f64); let n = ((d as f64 * span / used).round() as i64).max(1); if n == d { break; } d = n; }
                c.speed.set_keys(keys(d));
                d
            })?;
        }
        SetAudio { clip_id, audio } => { let c = clip_mut(p, &clip_id)?; let back = audio.background_only == Some(true); audio.apply(&mut c.audio); let a = &mut c.audio; if a.voice_isolation && a.background_only { a.voice_isolation = !back; a.background_only = back; } a.noise_reduction = a.noise_reduction.clamp(0.0, 1.0); a.pitch = a.pitch.clamp(-12.0, 12.0); a.echo = a.echo.clamp(0.0, 1.0); a.reverb = a.reverb.clamp(0.0, 1.0); for v in [&mut a.eq_low, &mut a.eq_mid, &mut a.eq_high] { *v = v.clamp(-24.0, 24.0); } tidy(c); }
        DetachAudio { clip_id } => {
            let (t, i) = locate(p, &clip_id)?;
            let c = p.seq().tracks[t].clips[i].clone();
            let has = c.media_id().and_then(|m| p.media(m)).is_some_and(|m| m.has_audio && m.kind == MediaKind::Video);
            if !has || p.seq().tracks[t].kind != TrackKind::Video { return invalid("This clip has no audio to detach"); }
            if c.audio.muted { return invalid("The audio of this clip is muted or already detached"); }
            let ti = pick_track(p, None, TrackKind::Audio, c.start, c.end(), false)?;
            let mut a = Clip::new(format!("{} audio", c.name), c.source.clone(), c.start, c.duration);
            (a.source_in, a.speed, a.reverse, a.audio) = (c.source_in, c.speed.clone(), c.reverse, c.audio.clone());
            out.created.push(a.id.clone());
            p.seq_mut().tracks[t].clips[i].audio.muted = true;
            // Picture and sound stay together until they are unlinked.
            let l = c.link.clone().unwrap_or_else(|| new_id("link"));
            a.link = Some(l.clone());
            p.seq_mut().tracks[t].clips[i].link = Some(l);
            place(&mut p.seq_mut().tracks[ti], a, PlaceMode::Overwrite);
        }
        SeparateAudio { clip_id } => {
            let (t, i) = locate(p, &clip_id)?;
            let c = p.seq().tracks[t].clips[i].clone();
            if !c.media_id().and_then(|m| p.media(m)).is_some_and(|m| m.has_audio || m.kind == MediaKind::Audio) { return invalid("This clip has no sound to separate"); }
            if c.audio.muted { return invalid("The sound of this clip is muted or already separated"); }
            let sound = p.seq().tracks[t].kind == TrackKind::Audio;
            let l = c.link.clone().unwrap_or_else(|| new_id("link"));
            // A sound clip becomes the voice itself; a video keeps its picture and hands its sound over.
            for voice in [true, false] {
                let mut a = Clip::new(format!("{} {}", c.name, if voice { "voice" } else { "background" }), c.source.clone(), c.start, c.duration);
                (a.source_in, a.speed, a.reverse, a.audio) = (c.source_in, c.speed.clone(), c.reverse, c.audio.clone());
                (a.audio.voice_isolation, a.audio.background_only, a.audio.is_voice) = (voice, !voice, voice);
                a.link = Some(l.clone());
                if voice && sound { let b = &mut p.seq_mut().tracks[t].clips[i]; (b.name, b.audio, b.link) = (a.name, a.audio, a.link); out.created.push(b.id.clone()); continue; }
                let ti = pick_track(p, None, TrackKind::Audio, c.start, c.end(), false)?;
                out.created.push(a.id.clone());
                place(&mut p.seq_mut().tracks[ti], a, PlaceMode::Overwrite);
            }
            if !sound { let (t, i) = locate(p, &clip_id)?; let b = &mut p.seq_mut().tracks[t].clips[i]; b.audio.muted = true; b.link = Some(l); }
        }
        AddMask { clip_id, shape, x, y, width, height, feather, inverted, mode, points } => {
            if shape == MaskShape::Polygon && !(3..=32).contains(&points.len()) { return invalid("A polygon mask needs 3 to 32 points"); }
            let c = clip_mut(p, &clip_id)?;
            if c.masks.len() >= 8 { return invalid("A clip can have up to 8 masks"); }
            let m = Mask { id: new_id("mask"), shape, mode, inverted, x: x.into(), y: y.into(), width: width.max(1.0).into(), height: height.max(1.0).into(), rotation: 0.0.into(), feather: feather.max(0.0).into(), opacity: 1.0.into(), corner_radius: 0.0, points };
            out.message = format!("mask_id: {}", m.id);
            c.masks.push(m);
        }
        UpdateMask { clip_id, mask_id, inverted, mode, corner_radius, points } => {
            let m = clip_mut(p, &clip_id)?.masks.iter_mut().find(|m| m.id == mask_id).ok_or_else(|| KeoError::NotFound(format!("mask {mask_id}")))?;
            if let Some(v) = inverted { m.inverted = v; } if let Some(v) = mode { m.mode = v; } if let Some(v) = corner_radius { m.corner_radius = v.max(0.0); }
            if let Some(v) = points { if !(3..=32).contains(&v.len()) { return invalid("A polygon mask needs 3 to 32 points"); } m.points = v; }
        }
        RemoveMask { clip_id, mask_id } => clip_mut(p, &clip_id)?.masks.retain(|m| m.id != mask_id),
        GroupClips { ref clip_ids } | LinkClips { ref clip_ids } => {
            let mut v = clip_ids.clone(); v.sort(); v.dedup();
            if v.len() < 2 { return invalid("Select two or more clips first"); }
            let group = matches!(cmd, GroupClips { .. });
            let id = new_id(if group { "group" } else { "link" });
            for c in &v { let c = clip_mut(p, c)?; *(if group { &mut c.group } else { &mut c.link }) = Some(id.clone()); }
        }
        UngroupClips { ref clip_ids } | UnlinkClips { ref clip_ids } => {
            let group = matches!(cmd, UngroupClips { .. });
            for c in clip_ids { let c = clip_mut(p, c)?; *(if group { &mut c.group } else { &mut c.link }) = None; }
        }
        SetClip { clip_id, options: o } => {
            let c = clip_mut(p, &clip_id)?;
            if let Some(v) = o.name { c.name = v; } if let Some(v) = o.enabled { c.enabled = v; } if let Some(v) = o.blend { c.blend = v; } if let Some(v) = o.fit { c.fit = v; }
            if let Some(v) = o.reverse { if c.reverse != v { unsteady(c); } c.reverse = v; } if let Some(v) = o.preserve_pitch { c.preserve_pitch = v; } if let Some(v) = o.frame_blend { c.frame_blend = v; } if let Some(v) = o.motion_blur { c.motion_blur = v.clamp(0.0, 1.0); }
            if let Some(v) = o.three_d { c.three_d = v; } if let Some(v) = o.mirror_edges { c.mirror_edges = v; }
            if let Some(v) = o.crop {
                if v.iter().any(|x| !x.is_finite() || *x < 0.0) || v[0] + v[2] > 0.95 || v[1] + v[3] > 0.95 { return invalid("A crop has to leave part of the picture"); }
                if v != [0.0; 4] && !matches!(c.source, ClipSource::Media { .. }) { return invalid("Only photos and videos can be cropped"); }
                c.crop = v;
            }
            if let Some(v) = o.flip_h { c.transform.flip_h = v; } if let Some(v) = o.flip_v { c.transform.flip_v = v; }
            if let Some(v) = o.color { if let ClipSource::Solid { color } = &mut c.source { *color = v; } else { return invalid("Only solid clips have a colour"); } }
        }
        AddTrack { kind, name, index } => { let s = p.seq_mut(); let i = add_track(s, kind, name, index); out.created.push(s.tracks[i].id.clone()); }
        SetTrack { track_id, options: o } => {
            let t = p.seq_mut().tracks.iter_mut().find(|t| t.id == track_id).ok_or_else(|| KeoError::NotFound(format!("track {track_id}")))?;
            if let Some(v) = o.name { t.name = v; } if let Some(v) = o.locked { t.locked = v; } if let Some(v) = o.hidden { t.hidden = v; } if let Some(v) = o.muted { t.muted = v; } if let Some(v) = o.solo { t.solo = v; }
            if let Some(v) = o.volume_db { t.volume_db = finite(v, "volume")?.clamp(-60.0, 12.0); } if let Some(v) = o.pan { t.pan = finite(v, "pan")?.clamp(-1.0, 1.0); } if let Some(v) = o.ducking_db { t.ducking_db = finite(v, "ducking")?.abs().min(40.0); }
        }
        MoveTrack { track_id, position } => {
            let s = p.seq_mut();
            let i = s.tracks.iter().position(|t| t.id == track_id).ok_or_else(|| KeoError::NotFound(format!("track {track_id}")))?;
            let t = s.tracks.remove(i);
            let same: Vec<usize> = s.tracks.iter().enumerate().filter(|x| x.1.kind == t.kind).map(|x| x.0).collect();
            let to = same.get(position).copied().or(same.last().map(|l| l + 1)).unwrap_or(i);
            s.tracks.insert(to, t);
        }
        RemoveTrack { track_id } => {
            let s = p.seq_mut();
            let t = s.track(&track_id).ok_or_else(|| KeoError::NotFound(format!("track {track_id}")))?;
            if t.locked { return invalid(format!("Track {} is locked", t.name)); }
            let k = t.kind;
            if s.tracks.iter().filter(|x| x.kind == k).count() < 2 { return invalid("The last track of a kind cannot be removed"); }
            s.tracks.retain(|t| t.id != track_id);
        }
        CloseGaps { track_id } => { let t = p.seq_mut().tracks.iter_mut().find(|t| t.id == track_id).ok_or_else(|| KeoError::NotFound(format!("track {track_id}")))?; if t.locked { return invalid("Track is locked"); } let mut at = 0; for c in &mut t.clips { c.start = at; at = c.end(); } }
        NestClips { clip_ids, name } => {
            if clip_ids.is_empty() { return invalid("Select clips to nest"); }
            let mut inner = Sequence { id: new_id("seq"), name: name.clone(), tracks: vec![], markers: vec![] };
            let mut picked = vec![];
            for id in &clip_ids { let (t, _) = locate(p, id)?; picked.push((t, id.clone())); }
            let start = clip_ids.iter().filter_map(|i| p.seq().clip(i)).map(|c| c.start).min().unwrap();
            let end = clip_ids.iter().filter_map(|i| p.seq().clip(i)).map(|c| c.end()).max().unwrap();
            let host = picked.iter().map(|x| x.0).min().unwrap();
            let s = p.seq_mut();
            for (ti, t) in s.tracks.iter_mut().enumerate() {
                if !picked.iter().any(|x| x.0 == ti) { continue; }
                let mut nt = Track { clips: vec![], id: new_id("track"), ..t.clone() };
                let (mv, keep): (Vec<Clip>, Vec<Clip>) = t.clips.drain(..).partition(|c| clip_ids.contains(&c.id));
                t.clips = keep;
                nt.clips = mv.into_iter().map(|mut c| { c.start -= start; c }).collect();
                inner.tracks.push(nt);
            }
            if !inner.tracks.iter().any(|t| t.kind == TrackKind::Video) { inner.tracks.insert(0, Track::new(TrackKind::Video, "V1")); }
            let c = Clip::new(name, ClipSource::Sequence { sequence_id: inner.id.clone() }, start, end - start);
            out.created.push(c.id.clone());
            let clash = s.tracks[host].clips.iter().any(|x| x.start < c.end() && x.end() > c.start);
            p.sequences.push(inner);
            let kind = p.seq().tracks[host].kind;
            let ti = if clash { pick_track(p, None, kind, c.start, c.end(), true)? } else { host };
            place(&mut p.seq_mut().tracks[ti], c, PlaceMode::Overwrite);
        }
        AddMarker { frame, name, color } => { let s = p.seq_mut(); s.markers.push(Marker { id: new_id("mark"), frame: frame.max(0), name, color: if color.is_empty() { "#f5b524".into() } else { color } }); s.markers.sort_by_key(|m| m.frame); }
        UpdateMarker { marker_id, frame, name, color } => {
            let s = p.seq_mut();
            let m = s.markers.iter_mut().find(|m| m.id == marker_id).ok_or_else(|| KeoError::NotFound(format!("marker {marker_id}")))?;
            if let Some(v) = frame { m.frame = v.max(0); } if let Some(v) = name { m.name = v.trim().chars().take(80).collect(); }
            if let Some(v) = color { if v.len() != 7 || !v.starts_with('#') || !v[1..].bytes().all(|b| b.is_ascii_hexdigit()) { return invalid("A colour looks like #2f7cf6"); } m.color = v; }
            s.markers.sort_by_key(|m| m.frame);
        }
        RemoveMarker { marker_id } => p.seq_mut().markers.retain(|m| m.id != marker_id),
        AddMedia { asset } => { if p.media(&asset.id).is_some() { return invalid("Media already imported"); } out.created.push(asset.id.clone()); p.media.push(*asset); }
        UpdateMedia { media_id, name, bin, favorite, label, rating, notes, poster, marks, proxy_off } => {
            if let Some(Some(b)) = &bin { if !p.bins.iter().any(|x| x.id == *b) { return Err(KeoError::NotFound("folder".into())); } }
            let m = p.media.iter_mut().find(|m| m.id == media_id).ok_or_else(|| KeoError::NotFound(format!("media {media_id}")))?;
            if let Some(v) = name { if v.trim().is_empty() { return invalid("A name cannot be empty"); } m.name = v; }
            if let Some(v) = bin { m.bin = v; } if let Some(v) = favorite { m.favorite = v; } if let Some(v) = label { m.label = v; } if let Some(v) = rating { m.rating = v.min(5); } if let Some(v) = notes { m.notes = v; } if let Some(v) = proxy_off { m.proxy_off = v; }
            if let Some(v) = poster { m.poster = v.map(|t| t.clamp(0.0, m.duration)); }
            if let Some(v) = marks { m.marks = match v { Some((a, b)) => { let (a, b) = (a.max(0.0), b.min(m.duration)); if b <= a { return invalid("The Out point must be after the In point"); } Some((a, b)) } None => None }; }
        }
        DuplicateMedia { media_id } => {
            let i = p.media.iter().position(|m| m.id == media_id).ok_or_else(|| KeoError::NotFound(format!("media {media_id}")))?;
            let mut m = p.media[i].clone();
            m.id = new_id("med"); m.name = format!("{} copy", m.name);
            out.created.push(m.id.clone());
            p.media.insert(i + 1, m);
        }
        MergeMedia { keep, others } => {
            let k = p.media(&keep).cloned().ok_or_else(|| KeoError::NotFound(format!("media {keep}")))?;
            let gone = |id: &str| id != keep && others.iter().any(|o| o == id);
            for o in others.iter().filter(|o| **o != keep) {
                let m = p.media(o).ok_or_else(|| KeoError::NotFound(format!("media {o}")))?;
                if m.kind != k.kind { return invalid(format!("{} and {} are different kinds of media", m.name, k.name)); }
                // A shorter keeper would leave clips showing nothing.
                let fps = p.settings.fps.fps();
                let need = p.sequences.iter().flat_map(|s| &s.tracks).flat_map(|t| &t.clips).filter(|c| c.media_id() == Some(o.as_str())).map(|c| (c.source_in as f64 + time::consumed(c, c.duration as f64)) / fps).fold(0.0, f64::max);
                if !k.is_still() && need > k.duration + 1.5 / fps { return invalid(format!("{} is shorter than the clips made from {}", k.name, m.name)); }
            }
            for c in p.sequences.iter_mut().flat_map(|s| &mut s.tracks).flat_map(|t| &mut t.clips) { if let ClipSource::Media { media_id } = &mut c.source { if gone(media_id) { *media_id = keep.clone(); } } }
            for s in &mut p.subclips { if gone(&s.media_id) { s.media_id = keep.clone(); } }
            for c in &mut p.collections { let mut seen = std::collections::HashSet::new(); for i in &mut c.items { if gone(i) { *i = keep.clone(); } } c.items.retain(|i| seen.insert(i.clone())); }
            p.media.retain(|m| !gone(&m.id));
        }
        RemoveMedia { media_ids } => {
            let gone = |m: &str| media_ids.iter().any(|x| x == m);
            p.media.retain(|m| !gone(&m.id));
            for s in &mut p.sequences { for t in &mut s.tracks { t.clips.retain(|c| !c.media_id().is_some_and(gone)); } }
            p.subclips.retain(|s| !gone(&s.media_id));
            for c in &mut p.collections { c.items.retain(|i| !gone(i)); }
        }
        TagMedia { media_ids, add, remove } => {
            const COLORS: [&str; 8] = ["#2dd4c4", "#7c5cf0", "#f0b429", "#f0665f", "#43c98a", "#4a8fe8", "#d85fc0", "#8b98a5"];
            let mut ids = vec![];
            for n in add.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
                let id = match p.tags.iter().find(|t| t.name.eq_ignore_ascii_case(n)) { Some(t) => t.id.clone(), None => { let t = MediaTag { id: new_id("tag"), name: n.chars().take(60).collect(), color: COLORS[p.tags.len() % COLORS.len()].into() }; let id = t.id.clone(); p.tags.push(t); id } };
                ids.push(id);
            }
            for m in p.media.iter_mut().filter(|m| media_ids.contains(&m.id)) { m.tags.retain(|t| !remove.contains(t)); for i in &ids { if !m.tags.contains(i) { m.tags.push(i.clone()); } } }
        }
        UpdateTag { tag_id, name, color } => {
            if name.as_ref().is_some_and(|n| n.trim().is_empty() || p.tags.iter().any(|t| t.id != tag_id && t.name.eq_ignore_ascii_case(n.trim()))) { return invalid("Another tag already has that name"); }
            let t = p.tags.iter_mut().find(|t| t.id == tag_id).ok_or_else(|| KeoError::NotFound("tag".into()))?;
            if let Some(n) = name { t.name = n.trim().into(); } if let Some(c) = color { t.color = c; }
        }
        RemoveTag { tag_id } => { p.tags.retain(|t| t.id != tag_id); for m in &mut p.media { m.tags.retain(|t| *t != tag_id); } }
        AddCollection { mut collection } => {
            if collection.name.trim().is_empty() { return invalid("Name the collection first"); }
            if collection.id.is_empty() || p.collections.iter().any(|c| c.id == collection.id) { collection.id = new_id("col"); }
            collection.items.retain(|i| p.media(i).is_some());
            out.created.push(collection.id.clone());
            p.collections.push(collection);
        }
        UpdateCollection { collection_id, name, description, color, items, rules, all } => {
            let known: std::collections::HashSet<String> = p.media.iter().map(|m| m.id.clone()).collect();
            let c = p.collections.iter_mut().find(|c| c.id == collection_id).ok_or_else(|| KeoError::NotFound("collection".into()))?;
            if let Some(v) = name { if v.trim().is_empty() { return invalid("Name the collection first"); } c.name = v; } if let Some(v) = description { c.description = v; } if let Some(v) = color { c.color = v; } if let Some(v) = all { c.all = v; }
            if let Some(v) = items { let mut seen = std::collections::HashSet::new(); c.items = v.into_iter().filter(|i| known.contains(i) && seen.insert(i.clone())).collect(); }
            if let Some(v) = rules { if v.is_empty() && c.smart() { return invalid("A smart collection needs at least one rule"); } c.rules = v; }
        }
        RemoveCollection { collection_id } => p.collections.retain(|c| c.id != collection_id),
        AddSubclips { subclips } => for mut s in subclips {
            let m = p.media(&s.media_id).ok_or_else(|| KeoError::NotFound(format!("media {}", s.media_id)))?;
            s.start = s.start.max(0.0); s.end = s.end.min(m.duration);
            if s.end <= s.start { return invalid("A subclip needs a start and a later end"); }
            if s.id.is_empty() || p.subclips.iter().any(|x| x.id == s.id) { s.id = new_id("sub"); }
            out.created.push(s.id.clone());
            p.subclips.push(s);
        },
        UpdateSubclip { subclip_id, name } => { if let Some(s) = p.subclips.iter_mut().find(|s| s.id == subclip_id) { s.name = name; } }
        RemoveSubclips { subclip_ids } => p.subclips.retain(|s| !subclip_ids.contains(&s.id)),
        ReplaceMedia { clip_id, media_id } => {
            let m = p.media(&media_id).cloned().ok_or_else(|| KeoError::NotFound(format!("media {media_id}")))?;
            let fps = p.settings.fps.fps();
            let (t, i) = locate(p, &clip_id)?;
            if (p.seq().tracks[t].kind == TrackKind::Audio) != (m.kind == MediaKind::Audio) && !m.has_audio { return invalid("That media does not fit on this track"); }
            let c = &mut p.seq_mut().tracks[t].clips[i];
            c.source = ClipSource::Media { media_id }; c.source_in = 0; unsteady(c); c.name = m.name.clone();
            if !m.is_still() { let len = (m.duration * fps).floor() as i64; while c.duration > 1 && time::consumed(c, c.duration as f64) > len as f64 { c.duration -= 1; } }
            tidy(c);
        }
        AddBin { name, parent } => {
            if parent.as_ref().is_some_and(|q| !p.bins.iter().any(|b| b.id == *q)) { return Err(KeoError::NotFound("folder".into())); }
            let b = Bin { id: new_id("bin"), name, parent }; out.created.push(b.id.clone()); p.bins.push(b);
        }
        UpdateBin { bin_id, name, parent } => {
            if let Some(Some(q)) = &parent {
                // A folder cannot go inside itself or anything below it.
                let mut at = Some(q.clone());
                while let Some(x) = at { if x == bin_id { return invalid("A folder cannot be moved into itself"); } at = p.bins.iter().find(|b| b.id == x).ok_or_else(|| KeoError::NotFound("folder".into()))?.parent.clone(); }
            }
            let b = p.bins.iter_mut().find(|b| b.id == bin_id).ok_or_else(|| KeoError::NotFound("folder".into()))?;
            if let Some(v) = name { b.name = v; } if let Some(v) = parent { b.parent = v; }
        }
        RemoveBin { bin_id } => {
            let up = p.bins.iter().find(|b| b.id == bin_id).and_then(|b| b.parent.clone());
            p.bins.retain(|b| b.id != bin_id);
            for b in &mut p.bins { if b.parent.as_ref() == Some(&bin_id) { b.parent = up.clone(); } }
            for m in &mut p.media { if m.bin.as_ref() == Some(&bin_id) { m.bin = up.clone(); } }
        }
        SetProject { name, width, height, fps, background, template, export } => {
            if let Some(v) = name { p.name = v; } if let Some(v) = width { p.settings.width = v & !1; } if let Some(v) = height { p.settings.height = v & !1; } if let Some(v) = background { p.settings.background = v; }
            if template.is_some() { p.template = template; } if let Some(v) = export { p.export = v; }
            if let Some(v) = fps { if !v.valid() { return invalid("Unsupported frame rate"); } if v != p.settings.fps { rescale(p, v.fps() / p.settings.fps.fps()); p.settings.fps = v; } }
        }
        OpenSequence { sequence_id } => { if p.sequence(&sequence_id).is_none() { return Err(KeoError::NotFound("sequence".into())); } p.active_sequence = sequence_id; }
        PasteClips { clips, start, track_id: onto, mode } => {
            let min = clips.iter().map(|c| c.clip.start).min().unwrap_or(0);
            let (mut sets, mut items) = (Sets::default(), vec![]);
            for PastedClip { track_id, mut clip } in clips {
                if let Some(m) = clip.media_id() { if p.media(m).is_none() { return invalid(format!("The media for \"{}\" is not in this project", clip.name)); } }
                clip.id = new_id("clip"); sets.renew(&mut clip); clip.start = clip.start - min + start.max(0);
                let audio = clip.media_id().and_then(|m| p.media(m)).is_some_and(|m| m.kind == MediaKind::Audio);
                let want = onto.as_ref().and_then(|t| p.seq().track(t)).filter(|t| t.kind == if audio { TrackKind::Audio } else { TrackKind::Video }).or_else(|| p.seq().track(&track_id)).filter(|t| !t.locked).map(|t| t.id.clone());
                let kind = want.as_ref().and_then(|t| p.seq().track(t)).map(|t| t.kind).unwrap_or(if audio { TrackKind::Audio } else { TrackKind::Video });
                let ti = pick_track(p, want.as_ref(), kind, clip.start, clip.end(), false)?;
                out.created.push(clip.id.clone());
                if mode == PlaceMode::Above { items.push((p.seq().tracks[ti].id.clone(), clip)); } else { place(&mut p.seq_mut().tracks[ti], clip, mode); }
            }
            seat_all(p.seq_mut(), items, mode);
        }
        SetTracking { clip_id, tracking } => clip_mut(p, &clip_id)?.tracking = tracking,
        PutClip { clip, track_id, mode } => {
            let audio = clip.media_id().and_then(|m| p.media(m)).is_some_and(|m| m.kind == MediaKind::Audio);
            let kind = if audio { TrackKind::Audio } else { TrackKind::Video };
            let ti = pick_track(p, track_id.as_ref(), kind, clip.start, clip.end(), !has_time(&clip))?;
            out.created.push(clip.id.clone());
            seat(p.seq_mut(), ti, vec![*clip], mode);
        }
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn add_generated(p: &mut Project, out: &mut Outcome, source: ClipSource, name: String, start: i64, duration: i64, track: Option<Id>, x: f64, y: f64) -> Result<()> {
    if start < 0 || duration < 1 { return invalid("start must be 0 or later and duration at least 1 frame"); }
    let ti = pick_track(p, track.as_ref(), TrackKind::Video, start, start + duration, true)?;
    let mut c = Clip::new(name, source, start, duration);
    c.transform.x = finite(x, "x")?.into();
    c.transform.y = finite(y, "y")?.into();
    out.created.push(c.id.clone());
    // A title or a shape dropped onto footage lies over it. It never cuts a hole into it.
    seat(p.seq_mut(), ti, vec![c], PlaceMode::Above);
    Ok(())
}
/// Change a clip's length after a speed change; following clips are pushed (or pulled with ripple), never overwritten.
fn retime(p: &mut Project, id: &str, r: bool, f: impl FnOnce(&mut Clip) -> i64) -> Result<()> {
    let (t, i) = locate(p, id)?;
    let tr = &mut p.seq_mut().tracks[t];
    if !has_time(&tr.clips[i]) { return invalid("Speed applies to video and audio clips only"); }
    let old = tr.clips[i].duration;
    let d = f(&mut tr.clips[i]);
    let c = &mut tr.clips[i];
    if d != old {
        // Keep other animation in step with the new length.
        let k = d as f64 / old as f64;
        let speed = c.speed.clone();
        for q in c.all_params_mut() { let mut keys = std::mem::take(&mut q.keyframes); for x in &mut keys { x.frame = (x.frame as f64 * k).round() as i64; } keys.dedup_by_key(|x| x.frame); q.keyframes = keys; }
        c.speed = speed;
        for q in &mut c.tracking { q.samples.clear(); }
        c.tracking.clear();
    }
    c.duration = d;
    tidy(c);
    let end = c.end();
    if r { let by = d - old; for x in &mut tr.clips[i + 1..] { x.start += by; } }
    else { let mut edge = end; for x in &mut tr.clips[i + 1..] { if x.start < edge { x.start = edge; } edge = x.end(); } }
    Ok(())
}
/// Convert all frame numbers when the project frame rate changes.
fn rescale(p: &mut Project, k: f64) {
    let r = |v: i64| (v as f64 * k).round() as i64;
    for s in &mut p.sequences {
        for m in &mut s.markers { m.frame = r(m.frame); }
        for t in &mut s.tracks {
            let mut edge = 0;
            for c in &mut t.clips {
                let e = r(c.end());
                c.start = r(c.start).max(edge); c.duration = (e - c.start).max(1); edge = c.end(); c.source_in = r(c.source_in);
                for q in c.all_params_mut() { for x in &mut q.keyframes { x.frame = r(x.frame); } q.keyframes.dedup_by_key(|x| x.frame); }
                for q in [&mut c.transition_in, &mut c.transition_out].into_iter().flatten() { q.duration = r(q.duration).max(1); }
                for q in [&mut c.animation_in, &mut c.animation_out, &mut c.animation_combo].into_iter().flatten() { q.duration = r(q.duration).max(1); q.offset = r(q.offset); }
                c.audio.fade_in = r(c.audio.fade_in); c.audio.fade_out = r(c.audio.fade_out);
                if let ClipSource::Text { text } = &mut c.source { text.animation_frames = r(text.animation_frames).max(1); }
                c.tracking.clear();
                tidy(c);
            }
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

/// Copies get groups and links of their own, so they do not stay tied to the originals.
#[derive(Default)]
struct Sets(std::collections::HashMap<Id, Id>);
impl Sets {
    fn renew(&mut self, c: &mut Clip) { for (k, v) in [("group", &mut c.group), ("link", &mut c.link)] { if let Some(g) = v { *g = self.0.entry(g.clone()).or_insert_with(|| new_id(k)).clone(); } } }
}
/// Unchanged, apart from a group or link that ended because its other clips are gone.
fn same(a: &Clip, b: &Clip) -> bool { a == b || (a.group.is_none() || a.group == b.group) && (a.link.is_none() || a.link == b.link) && Clip { group: None, link: None, ..a.clone() } == Clip { group: None, link: None, ..b.clone() } }
/// A group or link of one clip means nothing, so it is cleared.
fn alone(p: &mut Project) {
    let mut n: std::collections::HashMap<Id, usize> = Default::default();
    for c in p.seq().tracks.iter().flat_map(|t| &t.clips) { for g in [&c.group, &c.link].into_iter().flatten() { *n.entry(g.clone()).or_default() += 1; } }
    for c in p.seq_mut().tracks.iter_mut().flat_map(|t| &mut t.clips) { for g in [&mut c.group, &mut c.link] { if g.as_ref().is_some_and(|g| n[g] < 2) { *g = None; } } }
}
