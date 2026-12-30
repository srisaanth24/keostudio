//! Smart tools that run on this computer without any AI service. Each one is a list of ordinary edits.
use crate::{library::source, tasks::Ctx, view::still};
use keo_audio::{analyze, pcm};
use keo_core::{cache_dir, invalid, KeoError, Rational, Result};
use keo_keyframes::{Easing, Keyframe};
use keo_media::analysis::{analyze as measure, Analysis};
use keo_motion_tracking::{vision, Mode, Region};
use keo_project::store;
use keo_timeline::*;
use serde_json::{json, Value};

pub fn clip<'a>(p: &'a Project, id: &str) -> Result<&'a Clip> { p.seq().clip(id).ok_or_else(|| KeoError::NotFound("That clip is no longer on the timeline".into())) }
pub fn media_of<'a>(p: &'a Project, c: &Clip) -> Result<&'a MediaAsset> {
    let m = c.media_id().and_then(|m| p.media(m)).ok_or_else(|| KeoError::Invalid(format!("\"{}\" is not a video, photo or sound clip", c.name)))?;
    if m.offline { return invalid(format!("{} is missing. Relink it in the Media tab first.", m.name)); }
    Ok(m)
}
/// Version of the shot measurements, stored with the results.
pub const SHOTS: &str = "keo-shots-2";
/// Shots, movement and faces. Measured once per file and remembered.
pub fn analysis(m: &MediaAsset, c: &Ctx, from: f64, span: f64) -> Result<Analysis> {
    let s = source(m);
    if let Some(a) = store().fact(&s.key(), "scenes", SHOTS) { return Ok(a); }
    let mut a = c.heavy(|| measure(&s, &|v| c.progress(from + v * span * 0.9)))?;
    if vision::available() && m.is_visual() {
        let n = a.shots.len();
        for s in a.shots.iter_mut().step_by((n / 40).max(1)) {
            c.check()?;
            if let Some((rgba, w, h)) = grab(m, (s.start + s.end) / 2.0) { s.faces = vision::faces(&rgba, w, h).map(|v| v.len() as u32).unwrap_or(0); }
        }
    }
    store().set_fact(&s.key(), "scenes", SHOTS, &a)?;
    crate::media::changed();
    Ok(a)
}
fn grab(m: &MediaAsset, secs: f64) -> Option<(Vec<u8>, u32, u32)> {
    let p = keo_media::thumbs::thumb(&source(m), secs).ok()?;
    let i = image::open(p).ok()?.to_rgba8();
    let (w, h) = i.dimensions();
    Some((i.into_raw(), w, h))
}
fn sound_of(m: &MediaAsset) -> Result<std::sync::Arc<pcm::Pcm>> {
    if !m.has_audio && m.kind != MediaKind::Audio { return invalid(format!("{} has no sound", m.name)); }
    pcm::store().wait(&pcm::Variant::plain(&m.path))
}
/// Spoken or otherwise audible parts in seconds.
pub fn active(m: &MediaAsset, threshold: f64, pause: f64, pad: f64) -> Result<Vec<(f64, f64)>> { Ok(analyze::active_ranges(&*sound_of(m)?, threshold, pause, pad)) }
pub fn beats(m: &MediaAsset) -> Result<analyze::Beats> {
    let f = cache_dir("analysis").join(format!("{}_beats.json", keo_media::probe::fingerprint(&m.path)));
    if let Some(v) = std::fs::read(&f).ok().and_then(|b| serde_json::from_slice::<(f64, Vec<f64>, Vec<f64>)>(&b).ok()) { return Ok(analyze::Beats { bpm: v.0, beats: v.1, strength: v.2 }); }
    let b = analyze::beats(&*sound_of(m)?);
    let _ = std::fs::write(&f, serde_json::to_vec(&(b.bpm, &b.beats, &b.strength))?);
    Ok(b)
}
/// Seconds in the source shown at each clip frame.
pub fn seconds(p: &Project, c: &Clip) -> Vec<f64> { (0..c.duration).map(|t| p.settings.fps.secs(time::source_pos(c, t as f64))).collect() }
/// Silent stretches of a clip in timeline frames.
pub fn silence(p: &Project, id: &str, threshold: f64, pause: f64, pad: f64) -> Result<Vec<(i64, i64)>> {
    let c = clip(p, id)?;
    let a = active(media_of(p, c)?, threshold, pause, pad)?;
    let mut out: Vec<(i64, i64)> = vec![];
    for (t, s) in seconds(p, c).iter().enumerate() {
        if a.iter().any(|r| *s >= r.0 && *s < r.1) { continue; }
        let f = c.start + t as i64;
        match out.last_mut() { Some(l) if l.1 == f => l.1 = f + 1, _ => out.push((f, f + 1)) }
    }
    out.retain(|r| r.1 - r.0 >= 2);
    Ok(out)
}
fn run(p: &mut Project, c: Vec<EditCommand>) -> Result<Vec<String>> { let (q, o) = ops::apply(p, &c)?; *p = q; Ok(o.created) }

pub fn remove_silence(p: &Project, ids: &[String], threshold: f64, pause: f64, pad: f64) -> Result<(Project, String)> {
    let mut q = p.clone();
    let (mut n, mut frames) = (0, 0);
    let mut ids = ids.to_vec();
    ids.sort_by_key(|i| std::cmp::Reverse(p.seq().clip(i).map(|c| c.start).unwrap_or(0)));
    for id in ids {
        for (a, b) in silence(p, &id, threshold, pause, pad)?.into_iter().rev() {
            let c = clip(&q, &id)?.clone();
            if a <= c.start && b >= c.end() { continue; }
            if b < c.end() { run(&mut q, vec![EditCommand::SplitClip { clip_id: id.clone(), frame: b }])?; }
            let dead = if a > c.start { run(&mut q, vec![EditCommand::SplitClip { clip_id: id.clone(), frame: a }])?.remove(0) } else { id.clone() };
            run(&mut q, vec![EditCommand::RemoveClips { clip_ids: vec![dead], ripple: true }])?;
            n += 1; frames += b - a;
        }
    }
    if n == 0 { return invalid("No silent parts longer than the chosen pause were found"); }
    Ok((q, format!("Removed {n} silent {} ({:.1} s)", if n == 1 { "part" } else { "parts" }, p.settings.fps.secs(frames as f64))))
}
/// Take pieces of time out of the whole timeline. Everything after them moves up together, so picture, sound and captions stay in step.
/// Music that runs under a cut plays on and ends earlier. Locked tracks are left alone.
pub fn cut_ranges(p: &Project, ranges: &[(i64, i64)]) -> Result<(Project, String)> {
    let end = p.seq().duration();
    let mut r: Vec<(i64, i64)> = ranges.iter().map(|(a, b)| ((*a).clamp(0, end), (*b).clamp(0, end))).filter(|(a, b)| b > a).collect();
    r.sort();
    let mut v: Vec<(i64, i64)> = vec![];
    for (a, b) in r { match v.last_mut() { Some(l) if a <= l.1 => l.1 = l.1.max(b), _ => v.push((a, b)) } }
    if v.is_empty() { return invalid("There is nothing to cut"); }
    let mut q = p.clone();
    let mut total = 0;
    for (a, b) in v.iter().rev().copied() {
        let d = b - a;
        let bed = |t: &Track, c: &Clip| t.kind == TrackKind::Audio && c.link.is_none() && !c.audio.is_voice && c.start < a && c.end() > b;
        let hit = |q: &Project, x: i64| -> Vec<String> { q.seq().tracks.iter().filter(|t| !t.locked).flat_map(|t| t.clips.iter().filter(move |c| c.start < x && c.end() > x && !bed(t, c)).map(|c| c.id.clone())).collect() };
        let beds: Vec<(String, i64)> = q.seq().tracks.iter().filter(|t| !t.locked).flat_map(|t| t.clips.iter().filter(|c| bed(t, c)).map(|c| (c.id.clone(), c.end() - d))).collect();
        // Linked clips are split together, so a second split of the same pair finds nothing left to do.
        for x in [b, a] { for id in hit(&q, x) { if q.seq().clip(&id).is_some_and(|c| c.start < x && c.end() > x) { run(&mut q, vec![EditCommand::SplitClip { clip_id: id, frame: x }])?; } } }
        let gone: Vec<String> = q.seq().tracks.iter().filter(|t| !t.locked).flat_map(|t| t.clips.iter().filter(|c| c.start >= a && c.end() <= b).map(|c| c.id.clone())).collect();
        if !gone.is_empty() { run(&mut q, vec![EditCommand::RemoveClips { clip_ids: gone, ripple: false }])?; }
        for (id, e) in beds { run(&mut q, vec![EditCommand::TrimClip { clip_id: id, start: None, end: Some(e), ripple: false }])?; }
        let s = q.seq_mut();
        for t in s.tracks.iter_mut().filter(|t| !t.locked) { for c in t.clips.iter_mut().filter(|c| c.start >= b) { c.start -= d; } }
        s.markers.retain(|m| m.frame < a || m.frame >= b);
        for m in s.markers.iter_mut().filter(|m| m.frame >= b) { m.frame -= d; }
        total += d;
    }
    let q = ops::apply(&q, &[])?.0;
    Ok((q, format!("Cut {} {} ({:.1} s)", v.len(), if v.len() == 1 { "part" } else { "parts" }, p.settings.fps.secs(total as f64))))
}
pub fn split_scenes(p: &Project, id: &str, a: &Analysis) -> Result<(Project, String)> {
    let c = clip(p, id)?;
    let secs = seconds(p, c);
    let mut cuts: Vec<i64> = a.shots.iter().skip(1).filter_map(|s| secs.windows(2).position(|w| (w[0] < s.start) != (w[1] < s.start)).map(|t| c.start + t as i64 + 1)).filter(|f| *f > c.start + 2 && *f < c.end() - 2).collect();
    cuts.sort(); cuts.dedup();
    if cuts.is_empty() { return invalid("This clip looks like one continuous shot"); }
    let mut q = p.clone();
    for f in cuts.iter().rev() { run(&mut q, vec![EditCommand::SplitClip { clip_id: id.into(), frame: *f }])?; }
    Ok((q, format!("Split into {} shots", cuts.len() + 1)))
}
/// Beat positions of a sound clip on the timeline.
pub fn beat_frames(p: &Project, id: &str) -> Result<(f64, Vec<i64>)> {
    let c = clip(p, id)?;
    let b = beats(media_of(p, c)?)?;
    let secs = seconds(p, c);
    let mut i = 0;
    let mut out = vec![];
    for (t, s) in secs.iter().enumerate() { while i < b.beats.len() && b.beats[i] <= *s { if t > 0 || (b.beats[i] - s).abs() < 0.05 { out.push(c.start + t as i64); } i += 1; } }
    out.dedup();
    Ok((b.bpm, out))
}
pub fn sync_to_beats(p: &Project, ids: &[String], music: &str, every: usize) -> Result<(Project, String)> {
    let (bpm, all) = beat_frames(p, music)?;
    let grid: Vec<i64> = all.iter().copied().step_by(every.max(1)).collect();
    if grid.len() < 2 { return invalid("No steady beat was found in that music"); }
    let mut q = p.clone();
    let mut v: Vec<(String, i64)> = ids.iter().filter(|i| *i != music).filter_map(|i| p.seq().clip(i).map(|c| (i.clone(), c.start))).collect();
    v.sort_by_key(|x| x.1);
    let mut n = 0;
    for (id, _) in &v {
        let c = clip(&q, id)?.clone();
        // Try the nearest beats first; footage may be too short for the later one.
        let mut near: Vec<i64> = grid.iter().copied().filter(|b| *b >= c.start + 6).collect();
        near.sort_by_key(|b| (b - c.end()).abs());
        for b in near.into_iter().take(3) {
            if b == c.end() { n += 1; break; }
            if run(&mut q, vec![EditCommand::TrimClip { clip_id: id.clone(), start: None, end: Some(b), ripple: true }]).is_ok() && clip(&q, id)?.end() == b { n += 1; break; }
        }
    }
    if n == 0 { return invalid("Select the video clips you want cut to the music"); }
    Ok((q, format!("{n} of {} cuts now land on the beat ({bpm:.0} BPM)", v.len())))
}
/// Bring clips to the same loudness. Without a target they follow the first one.
pub fn match_loudness(p: &Project, ids: &[String], target: Option<f64>) -> Result<(Project, String)> {
    let (mut v, mut moving, mut short, mut target) = (vec![], 0, 0, target);
    let mut list: Vec<&Clip> = ids.iter().filter_map(|i| p.seq().clip(i)).collect();
    list.sort_by_key(|c| c.start);
    for c in list {
        if c.audio.muted || !c.media_id().and_then(|m| p.media(m)).is_some_and(|m| m.has_audio || m.kind == MediaKind::Audio) { continue; }
        let m = media_of(p, c)?;
        // Heard with the clip's own clean-up, as it will be in the video.
        let s = pcm::store().wait(&pcm::Variant { path: m.path.clone(), noise_reduction: (c.audio.noise_reduction * 100.0).round() as u8, voice_isolation: c.audio.voice_isolation, background: c.audio.background_only })?;
        let t = seconds(p, c);
        let (a, b) = t.iter().fold((f64::MAX, 0f64), |(a, b), x| (a.min(*x), b.max(*x)));
        let Some((loud, peak)) = analyze::loudness(&s, a, b + p.settings.fps.secs(1.0)) else { continue };
        if !c.audio.volume_db.keyframes.is_empty() { moving += 1; continue; }
        let to = *target.get_or_insert(loud + c.audio.volume_db.value);
        // The output rounds off the highest peaks softly. More than 3 dB of that would be heard.
        let gain = (to - loud).min(3.0 - peak).clamp(-60.0, 20.0);
        if to - loud - gain > 0.5 { short += 1; }
        v.push((c.id.clone(), (gain * 10.0).round() / 10.0));
    }
    if v.is_empty() { return invalid(if moving > 0 { "The volume of these clips is already animated with keyframes. Remove the keyframes first." } else { "Select clips with sound first" }); }
    let mut q = p.clone();
    let n = v.len();
    run(&mut q, v.into_iter().map(|(clip_id, value)| EditCommand::SetProperty { clip_id, property: "audio.volume_db".into(), value, frame: None }).collect())?;
    let to = target.unwrap_or_default();
    let mut said = if n == short { format!("Made {n} {} as loud as possible. {to:.0} LUFS would distort the sound", if n == 1 { "clip" } else { "clips" }) } else { format!("{} {} now at {to:.0} LUFS", n - short, if n - short == 1 { "clip is" } else { "clips are" }) };
    if short > 0 && short < n { said += &format!(". {short} stayed quieter, because more would distort"); }
    if moving > 0 { said += &format!(". {moving} with volume keyframes stayed as they were"); }
    Ok((q, said))
}
/// Put a separate recording exactly under the camera clip that heard the same thing.
pub fn sync_sound(p: &Project, ids: &[String], mute: bool) -> Result<(Project, String)> {
    let v: Vec<&Clip> = ids.iter().filter_map(|i| p.seq().clip(i)).filter(|c| c.media_id().and_then(|m| p.media(m)).is_some_and(|m| m.has_audio || m.kind == MediaKind::Audio)).collect();
    let kind = |c: &Clip| c.media_id().and_then(|m| p.media(m)).map(|m| m.kind);
    let cam = *v.iter().find(|c| kind(c) == Some(MediaKind::Video)).ok_or_else(|| KeoError::Invalid("Select the camera clip and the separate recording together".into()))?;
    let mic = *v.iter().filter(|c| c.media_id() != cam.media_id()).max_by_key(|c| kind(c) == Some(MediaKind::Audio)).ok_or_else(|| KeoError::Invalid("Select the camera clip and the separate recording together".into()))?;
    let fps = p.settings.fps;
    let (sc, sm) = (seconds(p, cam), seconds(p, mic));
    for (c, s) in [(cam, &sc), (mic, &sm)] {
        let want = fps.secs((s.len().max(1) - 1) as f64);
        if ((s[s.len() - 1] - s[0]) - want).abs() > 0.1 { return invalid(format!("\"{}\" does not play at normal speed. Set its speed to 100% first.", c.name)); }
    }
    let d = analyze::lag(&*sound_of(media_of(p, cam)?)?, &*sound_of(media_of(p, mic)?)?).ok_or_else(|| KeoError::Invalid("These two recordings do not seem to hold the same sound, so nothing was moved".into()))?;
    let delta = cam.start + ((sm[0] - sc[0] - d) / fps.secs(1.0)).round() as i64 - mic.start;
    let mut q = p.clone();
    // A picture linked to the recording goes with it.
    let moving: Vec<Clip> = p.seq().tracks.iter().flat_map(|t| &t.clips).filter(|c| c.id == mic.id || (mic.link.is_some() && c.link == mic.link)).cloned().collect();
    for c in &moving {
        let (mut start, mut len) = (c.start + delta, c.duration);
        // What was recorded before the start of the timeline cannot be placed there.
        if start < 0 {
            if -start >= len { return invalid("The matching part of the recording is not in this clip. Make the clip longer and try again."); }
            run(&mut q, vec![EditCommand::TrimClip { clip_id: c.id.clone(), start: Some(c.start - start), end: None, ripple: false }])?;
            len += start; start = 0;
        }
        let home = q.seq().tracks.iter().find(|t| t.clips.iter().any(|x| x.id == c.id)).ok_or_else(|| KeoError::NotFound("track".into()))?;
        let (kind, free) = (home.kind, !home.clips.iter().any(|x| x.id != c.id && x.start < start + len && x.end() > start));
        let track_id = if free { None } else { run(&mut q, vec![EditCommand::AddTrack { kind, name: None, index: None }])?.into_iter().next() };
        run(&mut q, vec![EditCommand::MoveClip { clip_id: c.id.clone(), start, track_id, mode: Default::default() }])?;
    }
    if mute {
        // The camera's own sound may be on a linked clip of its own.
        let own = q.seq().tracks.iter().flat_map(|t| &t.clips).filter(|c| c.id == cam.id || (cam.link.is_some() && c.link == cam.link && c.media_id() == cam.media_id())).map(|c| EditCommand::SetAudio { clip_id: c.id.clone(), audio: AudioPatch { muted: Some(true), ..Default::default() } }).collect();
        run(&mut q, own)?;
    }
    Ok((q, format!("\"{}\" is in step with \"{}\"{}", mic.name, cam.name, if mute { ". The camera's own sound is muted" } else { "" })))
}
/// The clips at `frame` that can be a camera: moving pictures on tracks of their own.
fn cameras(p: &Project, frame: i64, not: &[String]) -> Vec<Clip> {
    p.seq().tracks.iter().filter(|t| t.kind == TrackKind::Video && !t.hidden && !not.contains(&t.id)).filter_map(|t| t.clips.iter().find(|c| c.start <= frame && c.end() > frame))
        .filter(|c| match &c.source { ClipSource::Media { media_id } => p.media(media_id).is_some_and(|m| m.kind == MediaKind::Video), ClipSource::Sequence { .. } => true, _ => false }).cloned().collect()
}
/// From `frame` until the next cut, show this camera and hide the others. Nothing is removed, so every choice can be changed later.
pub fn switch_camera(p: &Project, id: &str, frame: i64, not: &[String]) -> Result<(Project, String)> {
    let all = cameras(p, frame, not);
    let c = all.iter().find(|c| c.id == id).ok_or_else(|| KeoError::Invalid("Put the playhead where this camera is recording".into()))?;
    if all.len() < 2 { return invalid("Put the videos of two or more cameras above each other first"); }
    let name = c.name.clone();
    if all.iter().all(|x| x.enabled == (x.id == id)) { return Ok((p.clone(), format!("\"{name}\" is already shown here"))); }
    let mut q = p.clone();
    for x in &all {
        let piece = if x.start < frame { run(&mut q, vec![EditCommand::SplitClip { clip_id: x.id.clone(), frame }])?.remove(0) } else { x.id.clone() };
        run(&mut q, vec![EditCommand::SetClip { clip_id: piece, options: ClipPatch { enabled: Some(x.id == id), ..Default::default() } }])?;
    }
    Ok((q, format!("\"{name}\" from here")))
}
/// The sound of this camera stays for the whole video, on a track of its own, and the other cameras are silent.
pub fn one_sound(p: &Project, id: &str, not: &[String]) -> Result<Project> {
    let mine = clip(p, id)?.media_id().ok_or_else(|| KeoError::Invalid("This camera has no sound of its own".into()))?.to_string();
    let film = |c: &Clip| c.media_id().and_then(|m| p.media(m)).is_some_and(|m| m.kind == MediaKind::Video && m.has_audio);
    let l: Vec<&Clip> = p.seq().tracks.iter().filter(|t| t.kind == TrackKind::Video && !t.hidden && !not.contains(&t.id)).flat_map(|t| &t.clips).filter(|c| film(c) && !c.audio.muted).collect();
    if !l.iter().any(|c| c.media_id() == Some(mine.as_str())) { return invalid("The sound of this camera is muted, or already on its own track"); }
    let mut q = p.clone();
    // Pieces that are switched off keep their sound too, so nothing is missing from the track.
    for c in l { run(&mut q, vec![if c.media_id() == Some(mine.as_str()) { EditCommand::DetachAudio { clip_id: c.id.clone() } } else { EditCommand::SetAudio { clip_id: c.id.clone(), audio: AudioPatch { muted: Some(true), ..Default::default() } } }])?; }
    Ok(q)
}
/// Put the recordings of several cameras in step by what they heard, and keep one sound for all of them.
pub fn line_up_cameras(p: &Project, ids: &[String], c: &Ctx) -> Result<(Project, String)> {
    let kind = |id: &str| p.seq().clip(id).and_then(|c| c.media_id()).and_then(|m| p.media(m)).map(|m| m.kind);
    let (films, sounds): (Vec<&String>, Vec<&String>) = ids.iter().filter(|i| matches!(kind(i), Some(MediaKind::Video | MediaKind::Audio))).partition(|i| kind(i) == Some(MediaKind::Video));
    if films.len() + sounds.len() < 2 || films.is_empty() { return invalid("Select the clips of all cameras, and the separate sound if there is one"); }
    let file = |id: &str| p.seq().clip(id).and_then(|c| c.media_id());
    if ids.iter().enumerate().any(|(i, x)| ids[..i].iter().any(|y| file(x).is_some() && file(x) == file(y))) { return invalid("Two of these clips come from the same recording. Choose one clip from each camera, before cutting them"); }
    let first = films[0].clone();
    let mut q = p.clone();
    let rest: Vec<&String> = films[1..].iter().chain(&sounds).copied().collect();
    for (i, id) in rest.iter().enumerate() { c.check()?; q = sync_sound(&q, &[first.clone(), id.to_string()], false)?.0; c.progress((i + 1) as f64 / rest.len() as f64); }
    let quiet = |id: &str| EditCommand::SetAudio { clip_id: id.into(), audio: AudioPatch { muted: Some(true), ..Default::default() } };
    // A picture that is switched off is silent, so the sound that stays gets a track of its own.
    if sounds.is_empty() && q.seq().clip(&first).is_some_and(|c| !c.audio.muted) { run(&mut q, vec![EditCommand::DetachAudio { clip_id: first.clone() }])?; }
    let from = if sounds.is_empty() { 1 } else { 0 };
    run(&mut q, films[from..].iter().map(|i| quiet(i)).collect())?;
    Ok((q, format!("{} cameras are in step. Choose who is seen in Cameras", films.len())))
}
/// How many new pictures are made for each one in the recording, so slow motion never shows one twice.
fn between(fps: f64, source: f64, speed: f64) -> i64 { (fps / (source * speed).max(0.01) - 0.05).ceil().clamp(1.0, 8.0) as i64 }
/// Pictures needed for each recorded one, and the part of the file to work on: from and length in seconds. Fails when there is nothing to do.
pub fn slow_need(p: &Project, id: &str) -> Result<(usize, i64, f64, f64)> {
    let cl = clip(p, id)?;
    let m = media_of(p, cl)?;
    if m.is_still() || !m.is_visual() || m.sequence.is_some() { return invalid("Only video clips can play in slow motion"); }
    let (fps, source) = (p.settings.fps.fps(), if m.fps > 0.0 { m.fps } else { 30.0 });
    let speed = cl.speed.keyframes.iter().map(|k| k.value).chain([if cl.speed.animated() { f64::MAX } else { cl.speed.value }]).fold(f64::MAX, f64::min).max(0.05);
    let n = between(fps, source, speed);
    if n < 2 { return invalid("This clip already has a picture for every frame. Slow it down first, under Speed"); }
    let spare = fps.round() as i64;
    let (a, b) = ((cl.source_in - spare).max(0), cl.source_in + time::source_span(cl) + spare);
    let (from, len) = (p.settings.fps.secs(a as f64), p.settings.fps.secs((b - a) as f64).min((m.duration - p.settings.fps.secs(a as f64)).max(0.1)));
    if len > 60.0 { return invalid(format!("This works on up to one minute of recording at a time, and this clip uses {:.0} seconds. Split it and keep the slow part.", len)); }
    Ok((n as usize, a, from, len))
}
/// Slow motion with pictures worked out in between. Makes a new file of the part in use; the recording stays as it is.
pub fn smooth_slow(p: &Project, id: &str, c: &Ctx) -> Result<(Project, String)> {
    let (n, a, from, len) = slow_need(p, id)?;
    let cl = clip(p, id)?;
    let m = media_of(p, cl)?.clone();
    let source = if m.fps > 0.0 { m.fps } else { 30.0 };
    let out = crate::generated(&format!("{} smooth", m.name.rsplit_once('.').map(|x| x.0).unwrap_or(&m.name)), "mov")?;
    let side = p.settings.width.max(p.settings.height).max(640);
    c.heavy(|| keo_media::thumbs::between(&m.path, &out, from, len, source * n as f64, side, m.has_audio, &|v| c.progress(v)))?;
    let asset = keo_project::asset(&out.to_string_lossy())?;
    let media_id = asset.id.clone();
    let bin = m.bin.clone();
    let mut q = p.clone();
    run(&mut q, vec![EditCommand::AddMedia { asset: Box::new(MediaAsset { bin, ..asset }) }])?;
    for t in &mut q.sequences { for x in t.tracks.iter_mut().flat_map(|t| &mut t.clips) { if x.id == cl.id { x.source = ClipSource::Media { media_id: media_id.clone() }; x.source_in = cl.source_in - a; x.frame_blend = false; } } }
    Ok((q, if n == 2 { "One new picture between every two".into() } else { format!("{} new pictures between every two", n - 1) }))
}
struct Stats { mean: [f64; 3], low: f64, high: f64, luma: f64 }
fn stats(p: &Project, c: &Clip) -> Result<Stats> {
    let mut q = p.clone();
    let mut c = c.clone();
    let mid = c.start + c.duration / 2;
    c.transition_in = None; c.transition_out = None;
    c.animation_in = None; c.animation_out = None; c.animation_combo = None;
    let mut t = Track::new(TrackKind::Video, "V");
    t.clips = vec![c];
    q.seq_mut().tracks = vec![t];
    let d = still(&q, mid, 192, (192 * p.settings.height / p.settings.width.max(1)).max(2) & !1)?;
    let (mut m, mut l) = ([0.0; 3], vec![]);
    for x in d.chunks_exact(4) { for i in 0..3 { m[i] += x[i] as f64 / 255.0; } l.push((0.2126 * x[0] as f64 + 0.7152 * x[1] as f64 + 0.0722 * x[2] as f64) / 255.0); }
    let n = l.len().max(1) as f64;
    l.sort_by(f64::total_cmp);
    let at = |k: f64| l.get((n * k) as usize).copied().unwrap_or(0.0);
    Ok(Stats { mean: m.map(|v| v / n), low: at(0.02), high: at(0.98), luma: at(0.5) })
}
/// Balance exposure, contrast and white from the picture itself.
pub fn auto_color(p: &Project, ids: &[String]) -> Result<(Project, String)> {
    let mut q = p.clone();
    let mut n = 0;
    for id in ids {
        let c = clip(p, id)?;
        if !matches!(c.source, ClipSource::Media { .. }) || !p.media(c.media_id().unwrap_or("")).is_some_and(|m| m.is_visual()) { continue; }
        let mut d = c.clone();
        d.grade = Grade::default();
        let s = stats(p, &d)?;
        let g = (s.mean[0] + s.mean[1] + s.mean[2]) / 3.0;
        let ev = ((0.43 / s.luma.max(0.02)).log2() * 0.45).clamp(-0.9, 0.9);
        // Nothing in the picture comes near white: it was taken too dark, so it can be lifted further without losing light parts. A night stays a night.
        let room = (0.9 / s.high.max(0.3)).log2() * if s.luma < 0.1 { 0.6 } else { 1.5 };
        let ev = if room > 0.15 && s.luma < 0.45 { ev.max(room.min(1.5)) } else { ev };
        let r2 = |v: f64| (v * 100.0).round() / 100.0;
        run(&mut q, vec![EditCommand::SetGrade { clip_id: id.clone(), grade: GradePatch {
            exposure: Some(r2(ev)), contrast: Some(((0.86 - (s.high - s.low)) * 45.0).clamp(0.0, 26.0).round()),
            temperature: Some((((s.mean[2] - s.mean[0]) / g.max(0.05)) * 28.0).clamp(-22.0, 22.0).round()), tint: Some((((s.mean[1] - g) / g.max(0.05)) * 40.0).clamp(-16.0, 16.0).round()),
            highlights: Some(if s.high > 0.95 { -18.0 } else { 0.0 }), shadows: Some(if s.low < 0.03 { 12.0 } else { 0.0 }), vibrance: Some(8.0), ..Default::default() } }])?;
        n += 1;
    }
    if n == 0 { return invalid("Select a video or photo clip first"); }
    Ok((q, format!("Balanced colour on {n} {}", if n == 1 { "clip" } else { "clips" })))
}
/// Keep faces in frame after changing the project's shape.
pub fn reframe(p: &Project, ids: &[String]) -> Result<(Project, String)> {
    let mut q = p.clone();
    let (mut n, mut none) = (0, 0);
    for id in ids {
        let c = clip(p, id)?;
        let Ok(m) = media_of(p, c) else { continue };
        if !m.is_visual() { continue; }
        let secs = seconds(p, c);
        let mut at = vec![];
        for k in [0.15, 0.5, 0.85] { if let Some((d, w, h)) = grab(m, secs[(secs.len() as f64 * k) as usize]) { at.extend(vision::faces(&d, w, h)?.into_iter().max_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h))).map(|f| (f.x, f.y))); } }
        if at.is_empty() { none += 1; continue; }
        let k = at.len() as f64;
        let (fx, fy) = (at.iter().map(|a| a.0).sum::<f64>() / k, at.iter().map(|a| a.1).sum::<f64>() / k);
        let (cw, ch) = (p.settings.width as f64, p.settings.height as f64);
        let (kw, kh) = keo_render::kept(&c.crop);
        let (fx, fy) = (((fx - c.crop[0]) / kw).clamp(0.0, 1.0), ((fy - c.crop[1]) / kh).clamp(0.0, 1.0));
        let (w, h) = keo_render::fitted(Fit::Cover, m.width as f64 * kw, m.height as f64 * kh, cw, ch);
        let s = c.transform.scale.at(0.0);
        let lim = |full: f64, view: f64| ((full * s - view) / 2.0).max(0.0);
        let x = ((0.5 - fx) * w * s).clamp(-lim(w, cw), lim(w, cw));
        let y = ((0.42 - fy) * h * s).clamp(-lim(h, ch), lim(h, ch));
        run(&mut q, vec![EditCommand::SetClip { clip_id: id.clone(), options: ClipPatch { fit: Some(Fit::Cover), ..Default::default() } }, EditCommand::SetProperty { clip_id: id.clone(), property: "transform.x".into(), value: x.round(), frame: None }, EditCommand::SetProperty { clip_id: id.clone(), property: "transform.y".into(), value: y.round(), frame: None }])?;
        n += 1;
    }
    if n == 0 { return invalid(if none > 0 { "No faces were found in the selected clips" } else { "Select a video or photo clip first" }); }
    Ok((q, format!("Reframed {n} {} around faces{}", if n == 1 { "clip" } else { "clips" }, if none > 0 { format!("; {none} without a face left as they were") } else { String::new() })))
}

/// Where a source point lands in the frame, in project pixels from the centre.
fn place(p: &Project, m: &MediaAsset, c: &Clip, t: f64, x: f64, y: f64) -> (f64, f64) {
    let (kw, kh) = keo_render::kept(&c.crop);
    let (w, h) = keo_render::fitted(c.fit, m.width as f64 * kw, m.height as f64 * kh, p.settings.width as f64, p.settings.height as f64);
    let (x, y) = ((x - c.crop[0]) / kw, (y - c.crop[1]) / kh);
    let k = &c.transform;
    let s = k.scale.at(t);
    let (qx, qy) = (((x - 0.5) * w * if k.flip_h { -1.0 } else { 1.0 } - k.anchor_x.at(t)) * s * k.scale_x.at(t), ((y - 0.5) * h * if k.flip_v { -1.0 } else { 1.0 } - k.anchor_y.at(t)) * s * k.scale_y.at(t));
    let r = k.rotation.at(t).to_radians();
    (qx * r.cos() - qy * r.sin() + k.x.at(t), qx * r.sin() + qy * r.cos() + k.y.at(t))
}
/// The most prominent person around a frame of a clip: a face when one is large enough to follow, otherwise the whole person.
pub fn subject(p: &Project, id: &str, at: i64, prefer: Option<Mode>) -> Result<(Mode, Region, i64)> {
    let cl = clip(p, id)?;
    let m = media_of(p, cl)?;
    if !m.is_visual() { return invalid("Select a video clip first"); }
    let secs = seconds(p, cl);
    let here = (at - cl.start).clamp(0, cl.duration - 1);
    // Look here first, then further along the clip.
    for t in [here, here + cl.duration / 6, here + cl.duration / 3, cl.duration / 2, 0].into_iter().filter(|t| *t < cl.duration) {
        let Some((d, w, h)) = grab(m, secs[t as usize]) else { continue };
        let big = |v: Vec<vision::Face>| v.into_iter().max_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)));
        let (face, person) = (if prefer != Some(Mode::Person) { big(vision::faces(&d, w, h)?) } else { None }, if prefer != Some(Mode::Face) { big(vision::people(&d, w, h)?) } else { None });
        let r = |f: vision::Face| Region { x: f.x, y: f.y, w: f.w, h: f.h };
        match (face, person) {
            (Some(f), q) if f.h > 0.12 || q.is_none() => return Ok((Mode::Face, r(f), cl.start + t)),
            (_, Some(q)) => return Ok((Mode::Person, r(q), cl.start + t)),
            _ => {}
        }
    }
    invalid("No person was found in this clip. Choose Object, then draw a box around what to follow.")
}
/// Where something is in the source picture (0..1) for every frame of the clip from `at` to its end.
fn trace(p: &Project, id: &str, mode: Mode, region: Region, at: i64, c: &Ctx) -> Result<(i64, Vec<TrackSample>)> {
    let cl = clip(p, id)?;
    let m = media_of(p, cl)?;
    if m.is_still() || !m.is_visual() { return invalid("Motion tracking needs a video clip"); }
    let src = source(m);
    let idx: Vec<i64> = seconds(p, cl).iter().map(|s| ((s * m.fps) as i64).clamp(0, src.last_frame())).collect();
    let t0 = (at - cl.start).clamp(0, cl.duration - 1) as usize;
    let last = idx.iter().max().copied().unwrap_or(0);
    let start = idx[t0];
    let s = c.heavy(|| keo_motion_tracking::track(&src, start, last - start + 1, region, mode, &|v| c.progress(v)))?;
    Ok((t0 as i64, idx.iter().skip(t0).filter(|i| **i >= start).map(|i| s[((i - start) as usize).min(s.len() - 1)]).collect()))
}
/// Follow something in a clip. `at` is the frame where the region was drawn; tracking runs from there to the clip's end.
pub fn track(p: &Project, id: &str, mode: Mode, region: Region, at: i64, c: &Ctx) -> Result<TrackingData> {
    let cl = clip(p, id)?;
    let m = media_of(p, cl)?;
    let (t0, s) = trace(p, id, mode, region, at, c)?;
    let samples: Vec<TrackSample> = s.into_iter().enumerate().map(|(i, q)| { let (x, y) = place(p, m, cl, (t0 + i as i64) as f64, q.x, q.y); TrackSample { x, y, ..q } }).collect();
    let name = match mode { Mode::Point => "Point", Mode::Object => "Object", Mode::Planar => "Surface", Mode::Face => "Face", Mode::Person => "Person" };
    Ok(TrackingData { id: keo_core::new_id("trk"), name: format!("{name} {}", cl.tracking.len() + 1), mode: name.to_lowercase(), first_frame: t0, samples })
}
/// Move the frame so the main person stays in view for the whole clip, like a camera operator would.
pub fn follow(p: &Project, id: &str, c: &Ctx) -> Result<(Project, String)> {
    let cl = clip(p, id)?;
    let m = media_of(p, cl)?;
    let (mode, region, at) = subject(p, id, cl.start, None)?;
    let (t0, s) = trace(p, id, mode, region, at, c)?;
    if s.is_empty() { return invalid("Nothing could be followed in this clip"); }
    let (cw, ch) = (p.settings.width as f64, p.settings.height as f64);
    let (kw, kh) = keo_render::kept(&cl.crop);
    let (w, h) = keo_render::fitted(Fit::Cover, m.width as f64 * kw, m.height as f64 * kh, cw, ch);
    let mut z = cl.transform.scale.at(0.0).max(1.0);
    // Without room to move there is nothing to follow with, so zoom in a little.
    if (w * z - cw).max(h * z - ch) < cw.min(ch) * 0.12 { z *= 1.25; }
    let lim = |full: f64, view: f64| ((full * z - view) / 2.0).max(0.0);
    // An average over about a second keeps the move calm.
    let r = (p.settings.fps.fps() * 0.5).round().max(1.0) as usize;
    let calm = |f: &dyn Fn(&TrackSample) -> f64| -> Vec<(i64, f64)> { (0..s.len()).map(|i| { let v = &s[i.saturating_sub(r)..(i + r + 1).min(s.len())]; (t0 + i as i64, v.iter().map(f).sum::<f64>() / v.len() as f64) }).collect() };
    let x = calm(&|q| ((0.5 - (q.x - cl.crop[0]) / kw) * w * z).clamp(-lim(w, cw), lim(w, cw)));
    let y = calm(&|q| ((0.45 - (q.y - cl.crop[1]) / kh) * h * z).clamp(-lim(h, ch), lim(h, ch)));
    let tol = cw.min(ch) * 0.004;
    let set = |property: &str, value: f64| EditCommand::SetProperty { clip_id: id.into(), property: property.into(), value, frame: None };
    let keys = |property: &str, v: &[(i64, f64)]| EditCommand::SetKeyframes { clip_id: id.into(), property: property.into(), keyframes: simplify(v, tol) };
    let mut q = p.clone();
    run(&mut q, vec![EditCommand::SetClip { clip_id: id.into(), options: ClipPatch { fit: Some(Fit::Cover), ..Default::default() } }, EditCommand::SetKeyframes { clip_id: id.into(), property: "transform.scale".into(), keyframes: vec![] }, set("transform.scale", z), keys("transform.x", &x), keys("transform.y", &y)])?;
    Ok((q, format!("The frame now follows the {}", if mode == Mode::Face { "main face" } else { "main person" })))
}
/// Take the camera shake out of a clip. `strength` 0..1 says how calm the new path is.
pub fn steady(p: &Project, id: &str, strength: f64, c: &Ctx) -> Result<(Project, String)> {
    let cl = clip(p, id)?;
    let m = media_of(p, cl)?;
    if m.is_still() || !m.is_visual() { return invalid("Only video clips can be steadied"); }
    let src = source(m);
    let idx: Vec<i64> = seconds(p, cl).iter().map(|s| ((s * m.fps) as i64).clamp(0, src.last_frame())).collect();
    let (first, last) = (idx.iter().min().copied().unwrap_or(0), idx.iter().max().copied().unwrap_or(0));
    let moves = c.heavy(|| keo_motion_tracking::steady::camera(&src, first, last - first + 1, &|v| c.progress(v)))?;
    // The way the camera went, and a calm way close to it.
    let mut path = Vec::with_capacity(moves.len());
    let mut at = [0.0f64; 3];
    for q in &moves { at = [at[0] + q.x, at[1] + q.y, at[2] + q.turn]; path.push(at); }
    let spread = (m.fps * (0.25 + 1.25 * strength.clamp(0.0, 1.0))).max(1.0);
    let reach = (spread * 2.5) as i64;
    let n = path.len() as i64;
    // Mirrored at both ends, so a clip does not drift where it starts and stops.
    let get = |i: i64| -> [f64; 3] { let e = |a: usize, b: i64| std::array::from_fn(|k| 2.0 * path[a][k] - path[b.clamp(0, n - 1) as usize][k]); if i < 0 { e(0, -i) } else if i >= n { e(n as usize - 1, 2 * (n - 1) - i) } else { path[i as usize] } };
    let mut fix: Vec<[f64; 3]> = (0..n).map(|i| {
        let (mut sum, mut all) = ([0.0; 3], 0.0);
        for d in -reach..=reach { let w = (-0.5 * (d as f64 / spread).powi(2)).exp(); let v = get(i + d); for k in 0..3 { sum[k] += v[k] * w; } all += w; }
        std::array::from_fn(|k| sum[k] / all - path[i as usize][k])
    }).collect();
    // Enlarged just enough that no empty edge shows; very strong shake is softened rather than enlarged without end.
    let shape = m.width as f64 / m.height.max(1) as f64;
    let need = |q: &[f64; 3]| { let r = q[2].abs().to_radians(); (q[0].abs() * 2.0 + r / shape).max(q[1].abs() * 2.0 + r * shape) };
    let most = fix.iter().map(need).fold(0.0, f64::max);
    if most < 0.002 { return invalid("This clip is already steady"); }
    const ROOM: f64 = 0.28;
    if most > ROOM { for q in &mut fix { let k = need(q); if k > ROOM * 0.6 { let k2 = ROOM * 0.6 + (k - ROOM * 0.6) * (ROOM * 0.4) / (most - ROOM * 0.6); for v in q.iter_mut() { *v *= k2 / k; } } } }
    let zoom = 1.0 / (1.0 - most.min(ROOM));
    let samples = idx.iter().map(|i| { let q = fix[((i - first) as usize).min(fix.len() - 1)]; TrackSample { x: q[0], y: q[1], scale: zoom, rotation: q[2], confidence: 1.0 } }).collect();
    let mut v: Vec<TrackingData> = cl.tracking.iter().filter(|t| t.mode != STEADY).cloned().collect();
    v.push(TrackingData { id: keo_core::new_id("trk"), name: "Steady".into(), mode: STEADY.into(), first_frame: 0, samples });
    let (q, _) = ops::apply(p, &[EditCommand::SetTracking { clip_id: id.into(), tracking: v }])?;
    Ok((q, format!("The clip is steady now, enlarged by {:.0} %", (zoom - 1.0) * 100.0)))
}
/// Find the main face, follow it and cover it.
pub fn hide_face(p: &Project, id: &str, effect: &str, c: &Ctx) -> Result<(Project, String)> {
    let (_, region, at) = subject(p, id, clip(p, id)?.start, Some(Mode::Face))?;
    let d = track(p, id, Mode::Face, region, at, c)?;
    let cl = clip(p, id)?;
    let m = media_of(p, cl)?;
    // Faces are measured from brow to chin; cover the whole head.
    let t = (at - cl.start) as f64;
    let (a, b) = (place(p, m, cl, t, region.x - region.w * 0.8, region.y - region.h * 0.8), place(p, m, cl, t, region.x + region.w * 0.8, region.y + region.h * 0.8));
    let (tid, mut v) = (d.id.clone(), cl.tracking.clone());
    v.push(d);
    let (q, _) = ops::apply(p, &[EditCommand::SetTracking { clip_id: id.into(), tracking: v }])?;
    let (q, _) = hide_tracked(&q, id, &tid, effect, (a.0 - b.0).abs().max(24.0), (a.1 - b.1).abs().max(24.0))?;
    Ok((q, "The main face is covered and followed. Play the clip through to check it.".into()))
}
/// Fewest keyframes that stay within `tol` of every value.
fn simplify(v: &[(i64, f64)], tol: f64) -> Vec<Keyframe> {
    fn go(v: &[(i64, f64)], a: usize, b: usize, tol: f64, keep: &mut Vec<bool>) {
        if b <= a + 1 { return; }
        let (p, q) = (v[a], v[b]);
        let (i, d) = (a + 1..b).map(|i| { let k = (v[i].0 - p.0) as f64 / (q.0 - p.0) as f64; (i, (v[i].1 - (p.1 + (q.1 - p.1) * k)).abs()) }).max_by(|x, y| x.1.total_cmp(&y.1)).unwrap();
        if d > tol { keep[i] = true; go(v, a, i, tol, keep); go(v, i, b, tol, keep); }
    }
    if v.is_empty() { return vec![]; }
    let mut keep = vec![false; v.len()];
    keep[0] = true; keep[v.len() - 1] = true;
    go(v, 0, v.len() - 1, tol, &mut keep);
    v.iter().zip(keep).filter(|x| x.1).map(|(x, _)| Keyframe { frame: x.0, value: (x.1 * 1000.0).round() / 1000.0, easing: Easing::Linear }).collect()
}
/// Make a clip, or one of its masks, follow tracked motion.
pub fn attach(p: &Project, from: &str, tracking: &str, to: &str, mask: Option<&str>, scale: bool, rotation: bool) -> Result<Vec<EditCommand>> {
    let a = clip(p, from)?;
    let d = a.tracking.iter().find(|t| t.mode != STEADY && (t.id == tracking || tracking.is_empty())).ok_or_else(|| KeoError::NotFound("Track something in this clip first".into()))?;
    let b = clip(p, to)?;
    let first = a.start + d.first_frame;
    let span: Vec<(i64, TrackSample)> = d.samples.iter().enumerate().map(|(i, s)| (first + i as i64 - b.start, *s)).filter(|(f, _)| *f >= 0 && *f < b.duration).collect();
    let Some((f0, s0)) = span.first().copied() else { return invalid("These clips do not overlap in time") };
    let mut out = vec![];
    let mut key = |property: String, base: f64, f: &dyn Fn(&TrackSample) -> f64, tol: f64| {
        let v: Vec<(i64, f64)> = span.iter().map(|(t, s)| (*t, base + f(s))).collect();
        out.push(EditCommand::SetKeyframes { clip_id: to.into(), property, keyframes: simplify(&v, tol) });
    };
    if let Some(m) = mask {
        let k = b.masks.iter().find(|k| k.id == m).ok_or_else(|| KeoError::NotFound("mask".into()))?;
        // A mask sits on the thing it follows.
        key(format!("masks.{m}.x"), 0.0, &|s| s.x, 0.8);
        key(format!("masks.{m}.y"), 0.0, &|s| s.y, 0.8);
        if scale { for (n, v) in [("width", k.width.at(f0 as f64)), ("height", k.height.at(f0 as f64))] { key(format!("masks.{m}.{n}"), 0.0, &|s| v * s.scale / s0.scale, 1.0); } }
        if rotation { key(format!("masks.{m}.rotation"), k.rotation.at(f0 as f64), &|s| s.rotation - s0.rotation, 0.3); }
    } else {
        let t = &b.transform;
        key("transform.x".into(), t.x.at(f0 as f64), &|s| s.x - s0.x, 0.6);
        key("transform.y".into(), t.y.at(f0 as f64), &|s| s.y - s0.y, 0.6);
        if scale { let v = t.scale.at(f0 as f64); key("transform.scale".into(), 0.0, &|s| v * s.scale / s0.scale, 0.003); }
        if rotation { key("transform.rotation".into(), t.rotation.at(f0 as f64), &|s| s.rotation - s0.rotation, 0.2); }
    }
    Ok(out)
}
/// Blur or pixelate whatever was tracked, with an adjustment layer above the clip.
pub fn hide_tracked(p: &Project, from: &str, tracking: &str, effect: &str, w: f64, h: f64) -> Result<(Project, String)> {
    let a = clip(p, from)?;
    let (s, d) = (a.start, a.duration);
    let mut q = p.clone();
    let t = run(&mut q, vec![EditCommand::AddTrack { kind: TrackKind::Video, name: Some("Privacy".into()), index: None }])?.remove(0);
    let id = run(&mut q, vec![EditCommand::AddAdjustment { start: s, duration: d, track_id: Some(t) }])?.last().cloned().unwrap_or_default();
    run(&mut q, vec![EditCommand::AddEffect { clip_id: id.clone(), effect: effect.into(), params: Default::default() }, EditCommand::AddMask { clip_id: id.clone(), shape: MaskShape::Ellipse, x: 0.0, y: 0.0, width: w, height: h, feather: 24.0, inverted: false, mode: Default::default(), points: vec![] }])?;
    let m = clip(&q, &id)?.masks[0].id.clone();
    let c = attach(&q, from, tracking, &id, Some(&m), true, false)?;
    run(&mut q, c)?;
    Ok((q, "Hid the tracked area".into()))
}

/// Put a title between a person and what is behind them: the person is copied, cut out, onto a new track over the title.
pub fn text_behind(p: &Project, id: &str) -> Result<(Project, String)> {
    let (t, x) = p.seq().tracks.iter().enumerate().find_map(|(i, t)| t.clips.iter().find(|c| c.id == id).map(|c| (i, c))).ok_or_else(|| KeoError::NotFound("That clip is no longer on the timeline".into()))?;
    if p.seq().tracks[t].kind != TrackKind::Video || x.media_id().is_some() { return invalid("Select a title or element that lies over a person"); }
    let (a, b) = (x.start, x.end());
    let cut = |c: &Clip| c.effects.iter().any(|e| e.enabled && e.kind == "remove_background");
    let shown = |t: &Track| -> Vec<Clip> { if t.kind != TrackKind::Video || t.hidden { return vec![]; } t.clips.iter().filter(|c| c.start < b && c.end() > a && c.media_id().is_some()).cloned().collect() };
    let under = p.seq().tracks[..t].iter().rev().map(shown).find(|l| !l.is_empty()).ok_or_else(|| KeoError::Invalid("There is no video or picture under this title".into()))?;
    if p.seq().tracks[t + 1..].iter().any(|q| shown(q).iter().any(|c| cut(c) && under.iter().any(|u| u.media_id() == c.media_id()))) { return invalid("This is already behind the person"); }
    let mut q = p.clone();
    let track = run(&mut q, vec![EditCommand::AddTrack { kind: TrackKind::Video, name: Some("Person".into()), index: Some(t + 1) }])?.remove(0);
    for u in under {
        let c = run(&mut q, vec![EditCommand::DuplicateClips { clip_ids: vec![u.id.clone()], start: None, above: true }])?.remove(0);
        run(&mut q, vec![
            EditCommand::MoveClip { clip_id: c.clone(), start: u.start, track_id: Some(track.clone()), mode: Default::default() },
            EditCommand::TrimClip { clip_id: c.clone(), start: Some(a.max(u.start)), end: Some(b.min(u.end())), ripple: false },
        ])?;
        if !cut(&u) { run(&mut q, vec![EditCommand::AddEffect { clip_id: c, effect: "remove_background".into(), params: Default::default() }])?; }
    }
    Ok((q, "Put the title behind the person".into()))
}

/// Group words into short lines that respect pauses and sentence ends. Returns (start, end, text) in seconds.
pub fn lines(words: &[(String, f64, f64)], per: usize) -> Vec<(f64, f64, String)> {
    let mut out: Vec<(f64, f64, String)> = vec![];
    let mut n = 0;
    let mut end = true;
    for (w, a, b) in words {
        let gap = out.last().map(|l| a - l.1).unwrap_or(9.0);
        if end || n >= per.max(1) || gap > 0.7 { out.push((*a, *b, w.clone())); n = 1; } else { let l = out.last_mut().unwrap(); l.1 = *b; l.2 += " "; l.2 += w; n += 1; }
        end = w.ends_with(['.', '?', '!']) || (n >= 3 && w.ends_with(','));
    }
    // Stay up long enough to read, without touching the next line.
    for i in 0..out.len() { let next = out.get(i + 1).map(|l| l.0).unwrap_or(f64::MAX); out[i].1 = (out[i].1 + 0.25).max(out[i].0 + 0.7).min(next); }
    out
}
pub fn add_captions(p: &Project, l: &[(f64, f64, String)], offset: i64, style: &TextProps, y: f64) -> Result<(Project, String)> {
    if l.is_empty() { return invalid("No speech was found"); }
    let mut q = p.clone();
    let t = run(&mut q, vec![EditCommand::AddTrack { kind: TrackKind::Video, name: Some("Captions".into()), index: None }])?.remove(0);
    let f = p.settings.fps;
    let k = p.settings.width.min(p.settings.height) as f64 / 1080.0;
    let mut end = 0;
    let wrap = if style.wrap_width <= 0.0 && style.align == TextAlign::Center { 0.88 * p.settings.width as f64 / k } else { style.wrap_width };
    let c = l.iter().filter_map(|(a, b, s)| {
        let start = (offset + f.frame(*a)).max(end);
        let d = offset + f.frame(*b) - start;
        if d < 2 { return None; }
        end = start + d;
        Some(EditCommand::AddText { start, duration: d, track_id: Some(t.clone()), text: TextProps { content: s.clone(), wrap_width: wrap, ..style.clone() }, x: 0.0, y: y * k })
    }).collect();
    let n = run(&mut q, c)?.len();
    Ok((q, format!("Added {n} captions")))
}
fn stamp(s: &str) -> Option<f64> { let mut v = 0.0; for x in s.trim().replace(',', ".").split(':') { v = v * 60.0 + x.parse::<f64>().ok()?; } Some(v) }
/// Reads SRT and WebVTT.
pub fn read_srt(s: &str) -> Vec<(f64, f64, String)> {
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    s.trim_start_matches('\u{feff}').split("\n\n").filter_map(|b| {
        let mut l = b.lines().skip_while(|l| !l.contains("-->"));
        let (a, b) = l.next()?.split_once("-->")?;
        let text = l.map(|l| { let mut o = String::new(); let mut tag = false; for c in l.chars() { match c { '<' => tag = true, '>' if tag => tag = false, c if !tag => o.push(c), _ => {} } } o }).collect::<Vec<_>>().join("\n");
        let (a, b) = (stamp(a)?, stamp(b.split_whitespace().next()?)?);
        (b > a && !text.trim().is_empty()).then(|| (a, b, text.trim().to_string()))
    }).collect()
}
pub fn write_srt(p: &Project, track: &str) -> Result<String> {
    let t = p.seq().track(track).ok_or_else(|| KeoError::NotFound("track".into()))?;
    let s = |f: i64, r: Rational| { let ms = (r.secs(f as f64) * 1000.0).round() as i64; format!("{:02}:{:02}:{:02},{:03}", ms / 3600000, ms / 60000 % 60, ms / 1000 % 60, ms % 1000) };
    let v: Vec<String> = t.clips.iter().filter_map(|c| if let ClipSource::Text { text } = &c.source { Some((c, text)) } else { None }).enumerate().map(|(i, (c, x))| format!("{}\n{} --> {}\n{}\n", i + 1, s(c.start, p.settings.fps), s(c.end(), p.settings.fps), x.content)).collect();
    if v.is_empty() { return invalid("This track has no text to save as subtitles"); }
    Ok(v.join("\n"))
}
/// The same captions as WebVTT, for websites.
pub fn write_vtt(p: &Project, track: &str) -> Result<String> {
    let s = write_srt(p, track)?;
    Ok(format!("WEBVTT\n\n{}", s.lines().map(|l| if l.contains(" --> ") { l.replace(',', ".") } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n"))
}
pub fn analysis_json(a: &Analysis, speech: &[(f64, f64)]) -> Value {
    let r = |v: f64| (v * 100.0).round() / 100.0;
    let step = (a.shots.len() / 80).max(1);
    json!({"shots": a.shots.iter().step_by(step).map(|s| json!({"start": r(s.start), "end": r(s.end), "motion": r(s.motion), "brightness": r(s.brightness), "saturation": r(s.saturation), "sharpness": r(s.sharpness), "faces": s.faces, "most_movement_at": r(s.peak)})).collect::<Vec<_>>(), "shot_count": a.shots.len(), "sound_or_speech": speech.iter().take(80).map(|x| [r(x.0), r(x.1)]).collect::<Vec<_>>()})
}
