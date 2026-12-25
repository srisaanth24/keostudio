//! Turns decisions into a timeline by running ordinary edit commands, so everything stays editable.
use crate::*;
use keo_core::KeoError;
use keo_timeline::{command::*, ops, MediaAsset, Project, Sequence, TemplateRef, TrackKind};
use keo_transitions::Transition;

#[derive(Debug)]
pub struct Built { pub project: Project, pub clips: usize, pub notes: Vec<String> }
struct B { p: Project, fps: f64, k: f64 }
impl B {
    fn run(&mut self, c: EditCommand) -> Result<String> { let (p, o) = ops::apply(&self.p, &[c])?; self.p = p; Ok(o.created.into_iter().next().unwrap_or_default()) }
    fn f(&self, s: f64) -> i64 { (s * self.fps).round() as i64 }
    fn track(&mut self, kind: TrackKind, name: &str) -> Result<String> { self.run(EditCommand::AddTrack { kind, name: Some(name.into()), index: None })?; Ok(self.p.seq().tracks.iter().rfind(|t| t.kind == kind && t.name == name).unwrap().id.clone()) }
    /// A track from the list with room, or a new one.
    fn room(&mut self, list: &mut Vec<String>, kind: TrackKind, name: &str, a: i64, b: i64) -> Result<String> {
        for id in list.iter() { if self.p.seq().track(id).is_some_and(|t| t.clips.iter().all(|c| c.end() <= a || c.start >= b)) { return Ok(id.clone()); } }
        let n = if list.is_empty() { name.to_string() } else { format!("{name} {}", list.len() + 1) };
        let id = self.track(kind, &n)?;
        list.push(id.clone());
        Ok(id)
    }
}
/// `sound(id)` returns a media asset for a built-in sound. `music` replaces the template's music with an asset in the project.
pub fn build(base: &Project, t: &Template, d: &Decisions, music: Option<&str>, sound: &dyn Fn(&str) -> Result<MediaAsset>) -> Result<Built> {
    t.validate()?;
    if d.shots.is_empty() { return invalid("The plan has no shots"); }
    let mut notes = vec![];
    let mut p = base.clone();
    let empty = p.sequences.iter().all(|s| s.duration() == 0);
    if empty { (p.settings.width, p.settings.height, p.settings.fps) = (t.width, t.height, t.fps); }
    else if (p.settings.width, p.settings.height) != (t.width, t.height) { notes.push(format!("The project keeps its {}x{} frame because it already has edits; the template was adapted.", p.settings.width, p.settings.height)); }
    // Existing work is left alone in its own sequence.
    if p.seq().duration() > 0 || p.seq().tracks.iter().any(|t| t.locked) { let s = Sequence::new(&t.name); p.active_sequence = s.id.clone(); p.sequences.push(s); }
    p.template = Some(TemplateRef { id: t.id.clone(), name: t.name.clone(), version: t.version.clone() });
    let name = |r: Role, d: &str| t.tracks.iter().find(|x| x.role == r).map(|x| x.name.clone()).unwrap_or(d.into());
    let mut b = B { fps: p.settings.fps.fps(), k: p.settings.width.min(p.settings.height) as f64 / 1080.0, p };
    let main = match b.p.seq().tracks.iter().find(|t| t.kind == TrackKind::Video).map(|t| t.id.clone()) { Some(i) => i, None => b.track(TrackKind::Video, "Footage")? };
    b.run(EditCommand::SetTrack { track_id: main.clone(), options: TrackPatch { name: Some(name(Role::Footage, "Footage")), ..Default::default() } })?;

    let mut spans: Vec<(String, i64, i64)> = vec![];
    let (mut at, mut clock, mut clips) = (0i64, 0.0, 0usize);
    let mut cuts: Vec<i64> = vec![];
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (i, s) in d.shots.iter().enumerate() {
        let sec = t.section(&s.section).ok_or_else(|| KeoError::Invalid(format!("Shot {}: section \"{}\" is not in this template. Sections: {}", i + 1, s.section, t.sections.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(", "))))?;
        let m = b.p.media(&s.media_id).filter(|m| m.is_visual()).ok_or_else(|| KeoError::NotFound(format!("shot {}: video or photo {}", i + 1, s.media_id)))?.clone();
        if !(0.1..=36000.0).contains(&s.seconds) || !s.start.is_finite() || s.start < 0.0 || (!m.is_still() && s.start >= m.duration) { return invalid(format!("Shot {}: start {} or length {} does not fit {} ({:.1} s)", i + 1, s.start, s.seconds, m.name, m.duration)); }
        clock += s.seconds;
        let end = b.f(clock).max(at + 2);
        let len = end - at;
        let still = m.is_still();
        let rate = if still { 1.0 } else { decide::mean_rate(sec) };
        let avail = if still { i64::MAX / 4 } else { b.f(m.duration) - b.f(s.start) };
        let src = ((len as f64 * rate).round() as i64 + if rate != 1.0 { 1 + (rate * 2.0).ceil() as i64 } else { 0 }).clamp(1, avail.max(1));
        let id = b.run(EditCommand::AddClip { media_id: m.id.clone(), track_id: Some(main.clone()), start: at, duration: Some(src), source_in: Some(if still { 0 } else { b.f(s.start) }), mode: PlaceMode::Overwrite })?;
        if !still && sec.speed_ramp.len() > 1 { b.run(EditCommand::ApplySpeedRamp { clip_id: id.clone(), points: sec.speed_ramp.clone(), ripple: false })?; }
        else if rate != 1.0 { b.run(EditCommand::SetSpeed { clip_id: id.clone(), speed: rate, ripple: false, smooth: Some(rate < 0.8) })?; }
        let c = b.p.seq().clip(&id).unwrap();
        if c.end() > end { b.run(EditCommand::TrimClip { clip_id: id.clone(), start: None, end: Some(end), ripple: false })?; }
        let (start, stop) = { let c = b.p.seq().clip(&id).unwrap(); (c.start, c.end()) };
        // Footage that ran out moves the clock back so the next cut stays in step.
        if stop < end { clock = stop as f64 / b.fps; }
        at = stop;
        let n = *counts.entry(sec.id.clone()).and_modify(|x| *x += 1).or_insert(0);
        if t.placement.fit != Fit::Cover { b.run(EditCommand::SetClip { clip_id: id.clone(), options: ClipPatch { fit: Some(t.placement.fit), ..Default::default() } })?; }
        if m.has_audio {
            let mut a = AudioPatch { muted: Some(!t.placement.keep_audio), ..Default::default() };
            if t.placement.keep_audio && t.audio.voice { a.is_voice = Some(true); a.noise_reduction = Some(t.audio.noise_reduction); }
            if t.placement.keep_audio && t.placement.remove_silence { let e = b.f(0.02).max(1); a.fade_in = Some(e); a.fade_out = Some(e); }
            b.run(EditCommand::SetAudio { clip_id: id.clone(), audio: a })?;
            if t.placement.keep_audio && t.audio.clip_db != 0.0 { b.run(EditCommand::SetProperty { clip_id: id.clone(), property: "audio.volume_db".into(), value: t.audio.clip_db, frame: None })?; }
        }
        let camera = s.camera.or_else(|| if sec.cameras.is_empty() { None } else { Some(sec.cameras[n % sec.cameras.len()]) });
        if let Some(movement) = camera { b.run(EditCommand::ApplyCameraMove { clip_id: id.clone(), movement, amount: sec.camera_amount.clamp(0.01, 1.0), easing: keo_keyframes::Easing::EaseInOut, motion_blur: sec.motion_blur })?; }
        else if t.placement.punch_in > 0.0 && i % 2 == 1 { b.run(EditCommand::SetProperty { clip_id: id.clone(), property: "transform.scale".into(), value: 1.0 + t.placement.punch_in, frame: None })?; }
        for e in &sec.effects { if n % (e.every.max(1) as usize) == 0 { b.run(EditCommand::AddEffect { clip_id: id.clone(), effect: e.effect.clone(), params: e.params.clone() })?; } }
        if sec.grade != GradePatch::default() { b.run(EditCommand::SetGrade { clip_id: id.clone(), grade: sec.grade.clone() })?; }
        let cut = s.transition.clone().or_else(|| if sec.transitions.is_empty() || n % (sec.transition_every.max(1) as usize) != 0 { None } else { Some(sec.transitions[n / sec.transition_every.max(1) as usize % sec.transitions.len()].clone()) });
        let prev = b.p.seq().track(&main).unwrap().clips.iter().rev().nth(1).map(|c| c.duration).unwrap_or(0);
        if let Some(q) = cut.filter(|q| i > 0 && q.kind != "cut") {
            let dur = b.f(q.seconds).min(prev / 2).min((stop - start) * 2 / 3);
            if dur > 1 { b.run(EditCommand::SetTransition { clip_id: id.clone(), edge: Edge::In, transition: Some(Transition { direction: q.direction, intensity: q.intensity.clamp(0.0, 2.0), ..Transition::new(&q.kind, dur) }) })?; cuts.push(start + dur / 2); }
        }
        if i == 0 && t.look.fade_in > 0.0 { let dur = b.f(t.look.fade_in).min((stop - start) / 2).max(1); b.run(EditCommand::SetTransition { clip_id: id.clone(), edge: Edge::In, transition: Some(Transition::new("fade_black", dur)) })?; }
        if i + 1 == d.shots.len() && t.look.fade_out > 0.0 { let dur = b.f(t.look.fade_out).min((stop - start) / 2).max(1); b.run(EditCommand::SetTransition { clip_id: id.clone(), edge: Edge::Out, transition: Some(Transition::new("fade_black", dur)) })?; }
        match spans.last_mut() { Some(x) if x.0 == sec.id => x.2 = stop, _ => { b.run(EditCommand::AddMarker { frame: start, name: sec.name.clone(), color: String::new() })?; spans.push((sec.id.clone(), start, stop)); } }
        clips += 1;
    }
    let total = at;

    if t.look.grade != GradePatch::default() || !t.look.effects.is_empty() {
        let tr = b.track(TrackKind::Video, &name(Role::Look, "Look"))?;
        let id = b.run(EditCommand::AddAdjustment { start: 0, duration: total, track_id: Some(tr) })?;
        b.run(EditCommand::SetClip { clip_id: id.clone(), options: ClipPatch { name: Some("Look".into()), ..Default::default() } })?;
        if t.look.grade != GradePatch::default() { b.run(EditCommand::SetGrade { clip_id: id.clone(), grade: t.look.grade.clone() })?; }
        for e in &t.look.effects { b.run(EditCommand::AddEffect { clip_id: id.clone(), effect: e.effect.clone(), params: e.params.clone() })?; }
        clips += 1;
    }
    let when = |b: &B, m: &Moment| -> Option<(i64, i64)> {
        let (_, a, z) = spans.iter().find(|s| s.0 == m.section)?;
        let s = if m.offset < 0.0 { z + b.f(m.offset) } else { a + b.f(m.offset) }.clamp(*a, (z - 2).max(*a));
        let e = if m.seconds > 0.0 { (s + b.f(m.seconds)).min(total) } else { *z };
        (e - s >= b.f(0.3).max(2)).then_some((s, e - s))
    };
    let mut lanes = vec![];
    for g in &t.elements { if let Some((s, n)) = when(&b, &g.at) { let tr = b.room(&mut lanes, TrackKind::Video, &name(Role::Graphics, "Graphics"), s, s + n)?; let (x, y) = (g.at.x * b.k, g.at.y * b.k); let mut shape = g.shape.clone(); shape.draw_on = b.f(shape.draw_on as f64 / 30.0); b.run(EditCommand::AddShape { start: s, duration: n, track_id: Some(tr), shape, x, y })?; clips += 1; } }
    let mut lanes = vec![];
    let mut heads = vec![];
    for q in &t.titles {
        let words = d.texts.get(&q.slot).cloned().unwrap_or_else(|| t.slots.iter().find(|s| s.id == q.slot).map(|s| s.default.clone()).unwrap_or_default());
        if words.trim().is_empty() { continue; }
        let Some((s, n)) = when(&b, &q.at) else { continue };
        let tr = b.room(&mut lanes, TrackKind::Video, &name(Role::Titles, "Titles"), s, s + n)?;
        let (x, y) = (q.at.x * b.k, q.at.y * b.k);
        let mut text = q.text.clone();
        text.content = words; text.animation_frames = b.f(text.animation_frames as f64 / 30.0).min(n / 2).max(1);
        // Long words shrink instead of running out of the frame.
        let wide = b.p.settings.width as f64 / b.k * 0.9;
        let longest = text.content.lines().map(|l| l.chars().count()).max().unwrap_or(1) as f64 * (text.size * if text.uppercase { 0.7 } else { 0.56 } + text.tracking);
        if text.wrap_width <= 0.0 && longest > wide { let k = wide / longest; if k > 0.62 { text.size *= k; text.tracking *= k; } else { text.wrap_width = wide; text.size *= 0.8; } }
        b.run(EditCommand::AddText { start: s, duration: n, track_id: Some(tr), text, x, y })?;
        heads.push(s); clips += 1;
    }

    let asset = |b: &mut B, id: &str| -> Result<MediaAsset> {
        let a = sound(id)?;
        if let Some(m) = b.p.media.iter().find(|m| m.path == a.path) { return Ok(m.clone()); }
        b.run(EditCommand::AddMedia { asset: Box::new(a.clone()) })?;
        Ok(a)
    };
    let beds = [(music.map(|m| (true, m.to_string())).or(t.audio.music.clone().map(|m| (false, m))), Role::Music, "Music", t.audio.music_db), (t.audio.ambience.clone().map(|m| (false, m)), Role::Ambience, "Ambience", t.audio.ambience_db)];
    for (src, role, label, db) in beds {
        let Some((own, src)) = src else { continue };
        let m = if own { b.p.media(&src).filter(|m| m.has_audio || m.kind == keo_timeline::MediaKind::Audio).cloned().ok_or_else(|| KeoError::NotFound("music".into()))? } else { asset(&mut b, &src)? };
        let tr = b.track(TrackKind::Audio, &name(role, label))?;
        if let Some(x) = t.tracks.iter().find(|x| x.role == role) { b.run(EditCommand::SetTrack { track_id: tr.clone(), options: TrackPatch { volume_db: Some(x.volume_db), ducking_db: Some(x.ducking_db), ..Default::default() } })?; }
        let (len, mut s) = (b.f(m.duration).max(1), 0);
        while s < total {
            let n = len.min(total - s);
            let id = b.run(EditCommand::AddClip { media_id: m.id.clone(), track_id: Some(tr.clone()), start: s, duration: Some(n), source_in: Some(0), mode: PlaceMode::Overwrite })?;
            if db != 0.0 { b.run(EditCommand::SetProperty { clip_id: id.clone(), property: "audio.volume_db".into(), value: db, frame: None })?; }
            let (i, o) = (if s == 0 { b.f(t.audio.fade_in) } else { 0 }, if s + n >= total { b.f(t.audio.fade_out) } else { 0 });
            b.run(EditCommand::SetAudio { clip_id: id, audio: AudioPatch { fade_in: Some(i.min(n / 2)), fade_out: Some(o.min(n / 2)), ..Default::default() } })?;
            s += n; clips += 1;
        }
    }
    let mut lanes = vec![];
    for x in &t.audio.sfx {
        let spots: Vec<i64> = match x.at.as_str() { "transition" => cuts.clone(), "title" => heads.clone(), id => spans.iter().filter(|s| s.0 == id).map(|s| s.1).collect() };
        for s in spots.into_iter().step_by(x.every.max(1) as usize) {
            let m = asset(&mut b, &x.sound)?;
            let s = (s + b.f(x.offset)).max(0);
            let n = b.f(m.duration).min(total - s);
            if n < 2 { continue; }
            let tr = b.room(&mut lanes, TrackKind::Audio, &name(Role::Sfx, "SFX"), s, s + n)?;
            let id = b.run(EditCommand::AddClip { media_id: m.id, track_id: Some(tr), start: s, duration: Some(n), source_in: Some(0), mode: PlaceMode::Overwrite })?;
            if x.db != 0.0 { b.run(EditCommand::SetProperty { clip_id: id, property: "audio.volume_db".into(), value: x.db, frame: None })?; }
            clips += 1;
        }
    }
    Ok(Built { project: b.p, clips, notes })
}
