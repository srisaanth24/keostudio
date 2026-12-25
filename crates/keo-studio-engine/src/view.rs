//! The preview: one thread draws whatever frame is wanted, and follows the sound card while playing.
use keo_audio::player::Player;
use keo_core::machine;
use keo_render::Renderer;
use keo_timeline::Project;
use parking_lot::{Condvar, Mutex};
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
pub struct Picture { pub serial: u32, pub frame: i64, pub w: u32, pub h: u32, pub data: Arc<Vec<u8>>, pub ms: f32 }
pub struct View { pub want: Mutex<Want>, wake: Condvar, out: Mutex<Picture>, ready: Condvar, pub problems: Mutex<Vec<String>>, pub error: Mutex<String> }

pub fn view() -> &'static View {
    static V: OnceLock<View> = OnceLock::new();
    static T: std::sync::Once = std::sync::Once::new();
    let v = V.get_or_init(|| View { want: Mutex::new(Want { project: None, frame: 0, quality: 0, proxies: true, play: None, loop_range: None, volume: 1.0, rev: 0, full: 0, other: false, force_proxy: false, stop_at: None, ends: 0 }), wake: Condvar::new(), out: Mutex::new(Picture { serial: 0, frame: 0, w: 0, h: 0, data: Default::default(), ms: 0.0 }), ready: Condvar::new(), problems: Default::default(), error: Default::default() });
    T.call_once(|| { std::thread::Builder::new().name("keo-preview".into()).spawn(|| draw(view())).expect("preview thread"); });
    v
}
impl View {
    /// Change what is wanted and draw again.
    pub fn with<R>(&self, f: impl FnOnce(&mut Want) -> R) -> R { let mut w = self.want.lock(); let r = f(&mut w); w.rev += 1; self.wake.notify_all(); r }
    pub fn show(&self, p: Option<Arc<Project>>) {
        self.with(|w| { if let (Some(pl), Some(p)) = (&w.play, &p) { pl.update(p.clone()); } if p.is_none() { w.play = None; } w.ends = p.as_ref().map(|p| p.seq().duration()).unwrap_or(0); w.project = p; });
        self.problems.lock().clear();
    }
    pub fn seek(&self, frame: i64) {
        let v = self.want.lock().volume;
        self.with(|w| { w.frame = frame.max(0); if w.play.is_some() { if let Some(p) = w.project.clone() { w.play = None; let s = p.active_sequence.clone(); w.play = Some(Player::start(p, s, w.frame, v)); } } });
    }
    pub fn play(&self, on: bool) {
        self.with(|w| {
            if !on { if let Some(p) = w.play.take() { w.frame = (p.position() as i64).clamp(0, (w.ends - 1).max(0)); } return; }
            if w.play.is_some() { return; }
            let Some(p) = w.project.clone() else { return };
            let (a, b) = w.loop_range.or(w.stop_at).unwrap_or((0, w.ends));
            if w.frame < a || w.frame >= b - 1 { w.frame = a; }
            if w.ends > 0 { let s = p.active_sequence.clone(); w.play = Some(Player::start(p, s, w.frame, w.volume)); }
        });
    }
    /// Wait briefly for a picture newer than `after`. Returns a small header followed by RGBA pixels.
    pub fn picture(&self, after: u32, wait: Duration) -> Vec<u8> {
        let mut o = self.out.lock();
        if o.serial == after { self.ready.wait_for(&mut o, wait); }
        let p = o.clone();
        drop(o);
        let (playing, pos, pk, other) = { let w = self.want.lock(); let o = if w.other { 1.0 } else { 0.0f32 }; match &w.play { Some(p) => (1u32, p.position() as i64, p.peaks(), o), None => (0, w.frame, [0.0; 2], o) } };
        let new = p.serial != after && p.w > 0;
        let mut v = Vec::with_capacity(40 + if new { p.data.len() } else { 0 });
        for x in [p.serial, playing, if new { p.w } else { 0 }, if new { p.h } else { 0 }] { v.extend(x.to_le_bytes()); }
        for x in [pos as i32, p.frame as i32] { v.extend(x.to_le_bytes()); }
        for x in [pk[0], pk[1], p.ms, other] { v.extend(x.to_le_bytes()); }
        if new { v.extend_from_slice(&p.data); }
        v
    }
}
fn draw(v: &'static View) {
    let mut r: Option<Renderer> = None;
    let mut cold = true;
    let (mut seen, mut last, mut scale, mut slow, mut fast) = (0u64, -1i64, 1.0f64, 0u32, 0u32);
    loop {
        let (p, frame, side, playing, proxies) = {
            let mut w = v.want.lock();
            loop {
                if let Some(pl) = &w.play {
                    let pos = pl.position() as i64;
                    let (a, b) = w.loop_range.or(w.stop_at).unwrap_or((0, w.ends));
                    if pos >= b {
                        if w.loop_range.is_some() { let (p, vol) = (w.project.clone().unwrap(), w.volume); w.play = None; let s = p.active_sequence.clone(); w.play = Some(Player::start(p, s, a, vol)); w.frame = a; }
                        else { w.play = None; w.frame = (b - 1).max(0); w.stop_at = None; w.rev += 1; }
                        continue;
                    }
                    if pos != last || w.rev != seen { break; }
                    v.wake.wait_for(&mut w, Duration::from_millis(3));
                } else {
                    if w.rev != seen { break; }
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
            let playing = w.play.is_some();
            let f = w.play.as_ref().map(|p| p.position() as i64).unwrap_or(w.frame);
            (w.project.clone(), f, if w.full > 0 { w.full } else { w.quality }, playing, w.proxies || w.force_proxy)
        };
        last = frame; cold = true;
        let Some(p) = p else {
            let mut o = v.out.lock(); o.serial += 1; o.w = 0; o.h = 0; o.data = Default::default(); v.ready.notify_all();
            if let Some(r) = &mut r { r.clear(); }
            continue;
        };
        if r.is_none() { match Renderer::new(machine::pick(112, 288, 512)) { Ok(x) => { r = Some(x); v.error.lock().clear(); } Err(e) => { *v.error.lock() = e.to_string(); std::thread::sleep(Duration::from_secs(2)); continue; } } }
        let q = r.as_mut().unwrap();
        q.proxies = proxies;
        if !playing { scale = 1.0; }
        let max = if side == 0 { if playing { machine::pick(720.0, 960.0, 1280.0) * scale } else { machine::pick(960.0, 1280.0, 1600.0) } } else { side as f64 * scale };
        let (w, h) = keo_render::preview_size(&p.settings, max as u32);
        let t = Instant::now();
        // A mistake while drawing one frame must not end the preview for good.
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| q.render(&p, &p.active_sequence, frame, w, h)));
        let Ok(done) = done else { r = None; *v.error.lock() = "This frame could not be drawn. Your project is safe.".into(); continue; };
        match done {
            Ok(d) => {
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                let mut o = v.out.lock();
                *o = Picture { serial: o.serial.wrapping_add(1), frame, w, h, data: Arc::new(d), ms: ms as f32 };
                v.ready.notify_all();
                drop(o);
                v.error.lock().clear();
                if playing {
                    // Lower the picture size, never the timing, when the computer cannot keep up.
                    let budget = 1000.0 / p.settings.fps.fps();
                    if ms > budget * 0.95 { slow += 1; fast = 0; } else { slow = slow.saturating_sub(1); fast = if ms < budget * 0.45 { fast + 1 } else { 0 }; }
                    if slow > 5 && scale > 0.4 { scale *= 0.75; slow = 0; } else if fast > 90 && scale < 1.0 { scale = (scale / 0.75).min(1.0); fast = 0; }
                    q.look_ahead(&p, &p.active_sequence, frame, w, h);
                }
            }
            Err(e) => { *v.error.lock() = e.to_string(); }
        }
        if !q.problems.is_empty() { let mut l = v.problems.lock(); for m in q.problems.drain(..) { if !l.contains(&m) { l.push(m); } } }
    }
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
