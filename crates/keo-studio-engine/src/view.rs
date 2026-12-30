//! The preview: one thread draws whatever frame is wanted, and follows the sound card while playing.
use keo_audio::player::Player;
use keo_core::machine;
use keo_render::Renderer;
use keo_timeline::Project;
use parking_lot::{Condvar, Mutex};
use std::collections::VecDeque;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

pub struct Want { pub project: Option<Arc<Project>>, pub frame: i64, /// Longest side; zero adapts to the computer.
    pub quality: u32, pub proxies: bool, pub play: Option<Player>, pub loop_range: Option<(i64, i64)>, pub volume: f32, rev: u64, /// Longest side when a source is viewed at its own size; zero for the usual size.
    pub full: u32, /// A file from Media is shown instead of the timeline, so positions belong to it.
    pub other: bool, /// Show the proxy even at sizes where the original would be used.
    pub force_proxy: bool, /// Play from here to here once, then stop.
    pub stop_at: Option<(i64, i64)>, /// Changed when a different timeline is shown, so old pictures are not reused.
    pub ends: i64 }
#[derive(Clone)]
pub struct Picture { /// The request it was drawn for, and whether it was drawn while playing.
    rev: u64, play: bool, pub serial: u32, pub frame: i64, pub w: u32, pub h: u32, pub data: Arc<Vec<u8>>, pub ms: f32 }
pub struct View { pub want: Mutex<Want>, wake: Condvar, /// The picture on show, then the ones drawn ahead of it.
    out: Mutex<VecDeque<Picture>>, ready: Condvar, pub problems: Mutex<Vec<String>>, pub error: Mutex<String> }

pub fn view() -> &'static View {
    static V: OnceLock<View> = OnceLock::new();
    static T: std::sync::Once = std::sync::Once::new();
    let v = V.get_or_init(|| View { want: Mutex::new(Want { project: None, frame: 0, quality: 0, proxies: true, play: None, loop_range: None, volume: 1.0, rev: 0, full: 0, other: false, force_proxy: false, stop_at: None, ends: 0 }), wake: Condvar::new(), out: Default::default(), ready: Condvar::new(), problems: Default::default(), error: Default::default() });
    T.call_once(|| { std::thread::Builder::new().name("keo-preview".into()).spawn(|| draw(view())).expect("preview thread"); });
    v
}
impl View {
    /// Change what is wanted and draw again.
    pub fn with<R>(&self, f: impl FnOnce(&mut Want) -> R) -> R { let mut w = self.want.lock(); let r = f(&mut w); w.rev += 1; self.wake.notify_all(); r }
    pub fn show(&self, p: Option<Arc<Project>>) {
        self.with(|w| { if let (Some(pl), Some(p)) = (&w.play, &p) { pl.update(p.clone()); } if p.is_none() { w.play = None; } w.ends = p.as_ref().map(|p| p.seq().duration()).unwrap_or(0); w.project = p.clone(); });
        self.problems.lock().clear();
        let at = self.want.lock().frame;
        sounds::ready(p, at);
    }
    pub fn seek(&self, frame: i64) {
        let v = self.want.lock().volume;
        self.with(|w| { w.frame = frame.max(0); if w.play.is_some() { if let Some(p) = w.project.clone() { w.play = None; let s = p.active_sequence.clone(); w.play = Some(Player::hold(p, s, w.frame, v)); } } });
    }
    pub fn play(&self, on: bool) {
        self.with(|w| {
            if !on { if let Some(p) = w.play.take() { w.frame = (p.position() as i64).clamp(0, (w.ends - 1).max(0)); } return; }
            if w.play.is_some() { return; }
            let Some(p) = w.project.clone() else { return };
            let (a, b) = w.loop_range.or(w.stop_at).unwrap_or((0, w.ends));
            if w.frame < a || w.frame >= b - 1 { w.frame = a; }
            if w.ends > 0 { let s = p.active_sequence.clone(); w.play = Some(Player::hold(p, s, w.frame, w.volume)); }
        });
    }
    /// Wait briefly for a picture newer than `after`. Returns a small header followed by RGBA pixels.
    pub fn picture(&self, after: u32, wait: Duration) -> Vec<u8> {
        let end = Instant::now() + wait;
        let (p, playing, pos, pk, other) = loop {
            let (play, pos, pk, other, rev, fps) = { let w = self.want.lock(); let o = if w.other { 1.0 } else { 0.0f32 }; match &w.play { Some(p) => (true, p.position(), p.peaks(), o, w.rev, w.project.as_ref().map(|p| p.settings.fps.fps()).unwrap_or(30.0)), None => (false, w.frame as f64, [0.0; 2], o, w.rev, 30.0) } };
            let mut o = self.out.lock();
            let now = pos as i64;
            // While playing, the newest picture whose moment has come; otherwise simply the last one drawn.
            // One from just before an edit will do: edits can come faster than pictures.
            if play { while o.len() > 1 && o[1].frame <= now { o.pop_front(); } }
            let p = if play { o.front().filter(|p| !p.play || (p.frame <= now && (p.rev == rev || now - p.frame <= fps as i64))) } else { o.back().filter(|p| !p.play) };
            let left = end.saturating_duration_since(Instant::now());
            if let Some(p) = p.filter(|p| p.serial != after) { break (Some(p.clone()), play, now, pk, other); }
            if left.is_zero() { break (None, play, now, pk, other); }
            // Wake up exactly when the next picture is due.
            let due = o.iter().find(|p| play && p.play && p.frame > now).map(|p| Duration::from_secs_f64(((p.frame as f64 - pos) / fps).clamp(0.0005, 0.5)));
            self.ready.wait_for(&mut o, due.unwrap_or(left).min(left));
        };
        let new = p.as_ref().filter(|p| p.w > 0);
        let (w, h) = new.map(|p| (p.w, p.h)).unwrap_or((0, 0));
        let mut v = Vec::with_capacity(40 + new.map(|p| p.data.len()).unwrap_or(0));
        for x in [p.as_ref().map(|p| p.serial).unwrap_or(after), playing as u32, w, h] { v.extend(x.to_le_bytes()); }
        for x in [pos as i32, p.as_ref().map(|p| p.frame).unwrap_or(0) as i32] { v.extend(x.to_le_bytes()); }
        for x in [pk[0], pk[1], p.as_ref().map(|p| p.ms).unwrap_or(0.0), other] { v.extend(x.to_le_bytes()); }
        if let Some(p) = new { v.extend_from_slice(&p.data); }
        v
    }
}
/// Longest side of the picture while nothing plays, and at most while playing.
fn sides() -> (f64, f64) { (machine::pick(960.0, 1280.0, 1600.0), machine::pick(720.0, 960.0, 1280.0)) }
/// How many pictures are drawn before they are due, so one slow picture is never seen.
fn depth(fps: f64) -> usize { ((fps * machine::pick(0.2, 0.16, 0.2)).ceil() as usize).clamp(4, 12) }
fn draw(v: &'static View) {
    let mut r: Option<Renderer> = None;
    let mut cold = true;
    let mut serial = 0u32;
    // Last frame drawn while playing, the request it was for, and when playback began to be prepared.
    let (mut seen, mut last, mut held) = (0u64, i64::MIN, None::<Instant>);
    let (mut scale, mut slow, mut fast) = (1.0f64, 0u32, 0u32);
    loop {
        let (p, frame, side, playing, proxies, rev, new) = {
            let mut w = v.want.lock();
            let (frame, new);
            loop {
                if let Some(pl) = &w.play {
                    let pos = pl.position() as i64;
                    let (a, b) = w.loop_range.or(w.stop_at).unwrap_or((0, w.ends));
                    if pos >= b {
                        if w.loop_range.is_some() { let (p, vol) = (w.project.clone().unwrap(), w.volume); w.play = None; let s = p.active_sequence.clone(); w.play = Some(Player::hold(p, s, a, vol)); w.frame = a; w.rev += 1; }
                        else { w.play = None; w.frame = (b - 1).max(0); w.stop_at = None; w.rev += 1; }
                        continue;
                    }
                    let fresh = w.rev != seen;
                    if fresh { last = i64::MIN; }
                    let fps = w.project.as_ref().map(|p| p.settings.fps.fps()).unwrap_or(30.0);
                    let deep = depth(fps);
                    // Behind: continue at the present moment. Otherwise draw the next picture, up to a few ahead.
                    let next = if last < pos { pos } else { last + 1 };
                    let ahead = v.out.lock().iter().filter(|p| p.play && p.rev == w.rev && p.frame > pos).count();
                    if !pl.started() {
                        let since = held.get_or_insert_with(Instant::now).elapsed();
                        let full = !fresh && (ahead + 1 >= deep.min(5) || next >= b);
                        if (full && pl.ready()) || since > Duration::from_millis(2500) { if std::env::var_os("KEO_TRACE").is_some() { eprintln!("start after {since:?}, picture {full}, sound {}", pl.ready()); } pl.go(); held = None; v.ready.notify_all(); }
                    } else { held = None; }
                    if next < b && ahead < deep { frame = next; new = fresh; break; }
                    v.wake.wait_for(&mut w, Duration::from_millis(3));
                } else {
                    held = None;
                    if w.rev != seen { frame = w.frame; new = true; break; }
                    // Nothing has changed for a moment: get the project's shaders ready one at a time, then let go of the decoders.
                    let wait = if cold { Duration::from_millis(120) } else { Duration::from_secs(4) };
                    if v.wake.wait_for(&mut w, wait).timed_out() {
                        let Some(r) = &mut r else { cold = false; continue };
                        if !cold { r.idle(); continue; }
                        let p = w.project.clone();
                        drop(w);
                        cold = p.is_some_and(|p| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.warm(&p, &p.active_sequence))).unwrap_or(false));
                        w = v.want.lock();
                    }
                }
            }
            seen = w.rev;
            (w.project.clone(), frame, if w.full > 0 { w.full } else { w.quality }, w.play.is_some(), w.proxies || w.force_proxy, w.rev, new)
        };
        cold = true;
        if playing { last = frame; }
        // Pictures drawn ahead for an earlier request are dropped. After a jump back they would never be due and would hold up the rest.
        let push = |x: Picture, alone: bool| { let mut o = v.out.lock(); if alone { o.clear(); } else if o.back().is_some_and(|b| b.rev != x.rev) { o.truncate(1); } o.push_back(x); v.ready.notify_all(); };
        serial = serial.wrapping_add(1).max(1);
        let Some(p) = p else {
            push(Picture { rev, play: false, serial, frame: 0, w: 0, h: 0, data: Default::default(), ms: 0.0 }, true);
            if let Some(r) = &mut r { r.clear(); }
            continue;
        };
        if r.is_none() { match Renderer::new(machine::pick(112, 288, 512)) { Ok(x) => { r = Some(x); v.error.lock().clear(); } Err(e) => { *v.error.lock() = e.to_string(); std::thread::sleep(Duration::from_secs(2)); continue; } } }
        let q = r.as_mut().unwrap();
        q.proxies = proxies;
        if new && playing { q.restart(); }
        if !playing { scale = 1.0; }
        let (rest, most) = sides();
        let max = if side == 0 { if playing { most * scale } else { rest } } else { side as f64 * if playing { scale } else { 1.0 } };
        let (w, h) = keo_render::preview_size(&p.settings, max as u32);
        // Footage is decoded at one size whatever the picture size, so pressing Play or lowering the quality does not start every decoder again.
        q.basis = Some(keo_render::preview_size(&p.settings, if side == 0 { rest.min(1280.0) as u32 } else { side }));
        if side == 0 && !playing && rest > 1280.0 { q.basis = None; }
        if new { if playing { q.begin(&p, &p.active_sequence, frame, w, h); } else { q.jump(&p, &p.active_sequence, frame, w, h); } }
        let t = Instant::now();
        // A mistake while drawing one frame must not end the preview for good.
        // Photos, plain titles and gaps look the same from one frame to the next. Using the last picture again saves the graphics card and the battery.
        let same = if playing && !new && q.problems.is_empty() && p.seq().steady(&p, frame) { v.out.lock().back().filter(|x| x.play && x.rev == rev && x.frame == frame - 1 && (x.w, x.h) == (w, h)).map(|x| x.data.clone()) } else { None };
        let done = match same { Some(d) => Ok(Ok(d)), None => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| q.render(&p, &p.active_sequence, frame, w, h).map(Arc::new))) };
        let Ok(done) = done else { r = None; *v.error.lock() = "This frame could not be drawn. Your project is safe.".into(); continue; };
        match done {
            Ok(d) => {
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                push(Picture { rev, play: playing, serial, frame, w, h, data: d, ms: ms as f32 }, !playing);
                v.error.lock().clear();
                if playing {
                    // Lower the picture size, never the timing, when the computer cannot keep up over a while. One slow picture is covered by those drawn ahead.
                    let budget = 1000.0 / p.settings.fps.fps();
                    if ms > budget * 0.92 { slow += 1; fast = 0; } else { slow = slow.saturating_sub(1); fast = if ms < budget * 0.45 { fast + 1 } else { 0 }; }
                    if slow > 14 && scale > 0.4 { scale *= 0.75; slow = 0; } else if fast > 150 && scale < 1.0 { scale = (scale / 0.75).min(1.0); fast = 0; }
                    q.look_ahead(&p, &p.active_sequence, frame, w, h);
                }
            }
            Err(e) => { *v.error.lock() = e.to_string(); }
        }
        if !q.problems.is_empty() { let mut l = v.problems.lock(); for m in q.problems.drain(..) { if !l.contains(&m) { l.push(m); } } }
    }
}
/// Reads the project's sounds one after another in the background, nearest to the playhead first, so pressing Play does not have to wait for them.
mod sounds {
    use super::*;
    static NEXT: Mutex<Option<(Arc<Project>, i64)>> = Mutex::new(None);
    static WAKE: Condvar = Condvar::new();
    pub fn ready(p: Option<Arc<Project>>, frame: i64) {
        static T: std::sync::Once = std::sync::Once::new();
        *NEXT.lock() = p.map(|p| (p, frame));
        WAKE.notify_one();
        T.call_once(|| { let _ = std::thread::Builder::new().name("keo-sounds".into()).spawn(|| { keo_audio::player::wake(); loop {
            let (p, frame) = { let mut n = NEXT.lock(); loop { if let Some(x) = n.take() { break x; } WAKE.wait(&mut n); } };
            let at = (frame as f64 * keo_audio::RATE as f64 / p.settings.fps.fps()) as i64;
            for s in keo_audio::mixer::Mixer::new(&p, &p.active_sequence).sounds(at) {
                if NEXT.lock().is_some() { break; }
                let _ = keo_audio::pcm::store().wait(&s);
            }
        } }); });
    }
}

/// What one camera saw, for the Cameras panel. It keeps its own small store and uses the light copies, so it never disturbs the preview.
pub fn angle(p: &Project, clip: &str, frame: i64, w: u32, h: u32) -> keo_core::Result<Vec<u8>> {
    static R: Mutex<Option<Renderer>> = Mutex::new(None);
    let mut q = p.clone();
    let (t, i) = q.seq().find(clip).ok_or_else(|| keo_core::KeoError::NotFound(format!("clip {clip}")))?;
    let (seq, s) = (q.active_sequence.clone(), q.seq_mut());
    let mut track = s.tracks.swap_remove(t);
    let mut c = track.clips.swap_remove(i);
    (c.enabled, c.transition_in, c.transition_out, track.hidden) = (true, None, None, false);
    track.clips = vec![c]; s.tracks = vec![track];
    let mut g = R.lock();
    if g.is_none() { *g = Some(Renderer::new(24)?); }
    let r = g.as_mut().unwrap();
    r.proxies = true;
    let out = r.render(&q, &seq, frame, w, h);
    r.problems.clear();
    r.idle();
    out
}
/// Draw one frame away from the preview, for thumbnails, stills and AI.
pub fn still(p: &Project, frame: i64, w: u32, h: u32) -> keo_core::Result<Vec<u8>> {
    static R: Mutex<Option<Renderer>> = Mutex::new(None);
    let mut g = R.lock();
    if g.is_none() { *g = Some(Renderer::new(48)?); }
    let r = g.as_mut().unwrap();
    let out = r.render(p, &p.active_sequence, frame, w, h);
    r.problems.clear();
    r.idle();
    out
}
