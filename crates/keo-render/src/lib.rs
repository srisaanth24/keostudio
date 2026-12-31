//! GPU compositor. Turns a project and a frame number into pixels; preview and export share this code.
pub mod demo;
pub mod gpu;
pub mod lut;
mod passes;
pub mod space;
pub mod vector;

use gpu::*;
use keo_core::{KeoError, Result};
use keo_media::decode::{FramePool, Source};
use keo_timeline::{time::source_pos, *};
use keo_transitions::animation::{self, Active, Slot, REST};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc};

const FX: &str = "fx(v.uv)";

pub struct Renderer {
    g: &'static Gpu,
    /// The frame drawn before while nothing plays, and whether decoders are being opened after a jump.
    stood: i64, jumping: bool,
    media: FramePool,
    rasters: HashMap<u64, (Img, u64)>,
    luts: HashMap<String, std::result::Result<Img, String>>,
    curves: HashMap<u64, Img>,
    /// The cut-out, whether anybody is in it, and when it was last used.
    mattes: HashMap<(String, i64, [u64; 4]), (Img, bool, u64)>,
    /// Pictures that never change stay on the graphics card.
    stills: HashMap<(String, u32, u32, [u64; 4]), (Img, u64)>,
    tick: u64,
    /// Text drawn ahead of time by another thread.
    early: Arc<Early>,
    warmed: std::collections::HashSet<u64>,
    /// Size that decides how large footage is decoded, when it differs from the picture's own. Keeping it fixed lets decoders carry on while the picture size changes.
    pub basis: Option<(u32, u32)>,
    /// Use lightweight proxy files where they exist.
    pub proxies: bool,
    /// Export mode: a clip that cannot be drawn is an error instead of a placeholder.
    pub strict: bool,
    /// Higher-quality person segmentation.
    pub best_matte: bool,
    /// Problems met while drawing the last frame.
    pub problems: Vec<String>,
}
struct Ctx<'a> { p: &'a Project, w: u32, h: u32, depth: u32, /// The 3D camera over this layer and its own frame.
    cam: Option<(&'a Clip, f64)> }
/// A clip's picture before it is placed: size on the canvas in pixels and how to read it.
struct Picture { a: Img, b: Option<(Img, f32)>, w: f32, h: f32, straight: bool, hdr: f32, matte: Option<(Img, bool)> }

fn raster_key(svg: &str, w: u32, h: u32) -> u64 { keo_core::hash64(svg) ^ ((w as u64) << 32 | h as u64).wrapping_mul(0x9E3779B97F4A7C15) }
/// Letters are drawn by the processor, which can take longer than one picture may. This does it a little ahead, on a thread of its own.
#[derive(Default)]
struct Early { jobs: parking_lot::Mutex<Jobs>, wake: parking_lot::Condvar, running: AtomicBool }
#[derive(Default)]
struct Jobs { queue: VecDeque<(Box<TextProps>, u32, u32, i64, i64)>, asked: HashSet<u64>, done: HashMap<u64, vector::Raster>, order: VecDeque<u64>, seen: HashSet<u64> }
impl Early {
    fn want(self: &Arc<Self>, id: &str, t: &TextProps, w: u32, h: u32, local: i64, duration: i64) {
        // Everything that changes how the text looks at this moment.
        let k = keo_core::hash64(&format!("{id}|{w}|{h}|{local}|{duration}|{}|{}|{}|{}", t.content, t.size, t.color, t.font));
        let mut j = self.jobs.lock();
        if j.queue.len() > 40 || !j.asked.insert(k) { return; }
        if j.asked.len() > 4000 { j.asked.clear(); j.asked.insert(k); }
        j.queue.push_back((Box::new(t.clone()), w, h, local, duration));
        self.wake.notify_one();
        if !self.running.swap(true, Relaxed) {
            let me = Arc::downgrade(self);
            if std::thread::Builder::new().name("keo-text".into()).spawn(move || work(me)).is_err() { self.running.store(false, Relaxed); }
        }
    }
    fn take(&self, k: u64) -> Option<vector::Raster> { let mut j = self.jobs.lock(); j.seen.insert(k); if j.seen.len() > 4000 { j.seen.clear(); } j.done.remove(&k) }
    fn clear(&self) { *self.jobs.lock() = Jobs::default(); }
}
fn work(me: std::sync::Weak<Early>) {
    loop {
        // Ends together with the renderer it belongs to.
        let Some(e) = me.upgrade() else { return };
        let job = { let mut j = e.jobs.lock(); if j.queue.is_empty() { e.wake.wait_for(&mut j, std::time::Duration::from_millis(400)); } j.queue.pop_front() };
        let Some((t, w, h, local, duration)) = job else { continue };
        let (svg, _) = vector::text_svg(&t, w, h, local as f64, duration);
        let k = raster_key(&svg, w, h);
        // Text that is not moving gives the same picture every time.
        { let mut j = e.jobs.lock(); if !j.seen.insert(k) { continue; } }
        let Ok(q) = std::panic::catch_unwind(|| vector::raster(&svg, w, h)) else { continue };
        if let Ok(q) = q {
            let mut j = e.jobs.lock();
            j.done.insert(k, q); j.order.push_back(k);
            while j.done.len() > 40 { let Some(o) = j.order.pop_front() else { break }; if j.done.remove(&o).is_some() { j.seen.remove(&o); } }
            while j.order.len() > 400 { j.order.pop_front(); }
        }
    }
}

impl Renderer {
    pub fn new(cache_mb: usize) -> Result<Self> {
        Ok(Self { stood: i64::MIN / 2, jumping: false, g: gpu()?, media: FramePool::new(cache_mb, keo_core::machine::pick(3, 6, 8)), rasters: Default::default(), luts: Default::default(), curves: Default::default(), mattes: Default::default(), stills: Default::default(), early: Default::default(), basis: None, tick: 0, warmed: Default::default(), proxies: false, strict: false, best_matte: false, problems: vec![] })
    }
    /// Release decoders and cached pictures.
    pub fn clear(&mut self) { self.media.clear(); self.rasters.clear(); self.stills.clear(); self.early.clear(); self.mattes.clear(); self.luts.clear(); self.g.trim(); }
    pub fn idle(&mut self) { self.media.stop(); }
    /// Playback starts from somewhere else, so what was prepared for the old place is let go.
    pub fn restart(&mut self) { self.early.clear(); }

    /// Render one frame as tightly packed RGBA.
    pub fn render(&mut self, p: &Project, seq: &str, frame: i64, w: u32, h: u32) -> Result<Vec<u8>> {
        for left in (0..3).rev() {
            self.renew()?;
            let g = self.g;
            // The graphics library panics on some calls to a device that has just gone.
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.draw(p, seq, frame, w, h))).unwrap_or_else(|e| if g.gone() { Err(KeoError::Render("The graphics driver restarted".into())) } else { std::panic::resume_unwind(e) });
            match r {
                // The driver restarted or memory ran out: let go of everything and draw the same frame again.
                Err(e) if left > 0 && (g.gone() || e.to_string().contains("graphics memory")) => { self.drop_pictures(); g.trim(); }
                r => return r,
            }
        }
        unreachable!()
    }
    fn drop_pictures(&mut self) { self.rasters.clear(); self.stills.clear(); self.mattes.clear(); self.luts.clear(); self.curves.clear(); }
    /// Move to a new graphics device if the old one was lost.
    fn renew(&mut self) -> Result<()> { if self.g.gone() { self.drop_pictures(); self.g = gpu()?; } Ok(()) }
    fn draw(&mut self, p: &Project, seq: &str, frame: i64, w: u32, h: u32) -> Result<Vec<u8>> {
        self.tick += 1;
        self.problems.clear();
        let s = p.sequence(seq).ok_or_else(|| KeoError::NotFound(format!("sequence {seq}")))?;
        let mut r = Recorder::new(self.g);
        let bg = r.pass(passes::SOLID, FX, Uniforms::new(&[vector::color_u32(&p.settings.background) as f32, 1.0]), Inputs::default(), w, h, FMT)?;
        let c = Ctx { p, w, h, depth: 0, cam: None };
        let img = self.sequence(&mut r, &c, s, frame as f64, bg)?;
        let mut u = Uniforms::new(&[]);
        u.time = (frame % 997) as f32;
        let out = r.pass(passes::OUTPUT, FX, u, Inputs { src: Some(&img), ..Default::default() }, w, h, OUT)?;
        let px = r.read(&out)?;
        if self.rasters.len() > 48 { let t = self.tick; self.rasters.retain(|_, v| t - v.1 < 24); }
        let most = keo_core::machine::pick(12, 32, 64);
        if self.stills.len() > most { let mut t: Vec<u64> = self.stills.values().map(|v| v.1).collect(); t.sort_unstable(); let cut = t[t.len() - most * 3 / 4]; self.stills.retain(|_, v| v.1 >= cut); }
        if self.mattes.len() > 48 { let t = self.tick; self.mattes.retain(|_, v| t - v.2 < 24); }
        Ok(px)
    }
    /// Get one more of the project's shaders ready, so that playback does not stop where an effect first appears. False when all are.
    pub fn warm(&mut self, p: &Project, seq: &str) -> bool {
        let Some(s) = p.sequence(seq) else { return false };
        let g = self.g;
        // A shader that does not compile is reported when its clip is drawn, not here.
        let mut one = |body: &str, entry: &str| !g.has(body, entry, FMT) && self.warmed.insert(keo_core::hash64(body)) && { let _ = g.pipeline(body, entry, FMT); true };
        for b in [passes::GRADE, passes::MASK, passes::APPLY_MASK, passes::BLEND, passes::ADJUST, passes::GAUSS_X, passes::GAUSS_Y] { if one(b, FX) { return true; } }
        for c in s.tracks.iter().filter(|t| t.kind == TrackKind::Video && !t.hidden).flat_map(|t| &t.clips) {
            if (c.three_d || space::deep(c)) && one(passes::SPACE, FX) { return true; }
            for e in c.effects.iter().filter(|e| e.enabled) { if let Some(d) = keo_effects::get(&e.kind) { for q in &d.passes { if one(q, FX) { return true; } } } }
            for q in [&c.transition_in, &c.transition_out].into_iter().flatten() { if let Some(d) = keo_transitions::get(&q.kind) { if one(&d.code, "tr(v.uv, u.prog)") { return true; } } }
            for (a, slot) in slots(c) { if let Some(d) = animation::get(slot, &a.kind).filter(|d| !d.code.is_empty()) { if one(&format!("{}{}", animation::HELPERS, d.code), animation::ENTRY) { return true; } } }
        }
        false
    }
    /// Get what is needed soon ready in the background: decoders for clips about to start, also inside nested timelines, and moving text.
    pub fn look_ahead(&mut self, p: &Project, seq: &str, frame: i64, w: u32, h: u32) {
        let Some(s) = p.sequence(seq) else { return };
        let ahead = (p.settings.fps.fps() * 1.2) as i64;
        self.coming(p, s, frame as f64, ahead, w, h, 0, false);
    }
    /// After a jump every layer needs a new decoder. They are opened side by side here, instead of one after another while drawing.
    pub fn jump(&mut self, p: &Project, seq: &str, frame: i64, w: u32, h: u32) {
        let far = (frame - std::mem::replace(&mut self.stood, frame)).abs() > 24;
        let Some(s) = p.sequence(seq).filter(|_| far) else { return };
        self.jumping = true;
        self.coming(p, s, frame as f64, 0, w, h, 0, true);
        self.jumping = false;
    }
    /// Playback starts here. Every layer gets a decoder that goes on where the pictures in memory end.
    pub fn begin(&mut self, p: &Project, seq: &str, frame: i64, w: u32, h: u32) { if let Some(s) = p.sequence(seq) { self.coming(p, s, frame as f64, 0, w, h, 0, true); } }
    /// `now` is true when even the clips showing at `f` are not ready yet, as at the start of a nested timeline.
    #[allow(clippy::too_many_arguments)]
    fn coming(&mut self, p: &Project, s: &Sequence, f: f64, ahead: i64, w: u32, h: u32, depth: u32, now: bool) {
        if depth > 3 { return; }
        let at = f.floor() as i64;
        for t in s.tracks.iter().filter(|t| t.kind == TrackKind::Video && !t.hidden) {
            let from = t.clips.partition_point(|c| c.end() <= at);
            for c in t.clips[from..].iter().take_while(|c| c.start <= at + ahead).filter(|c| c.enabled) {
                let begun = c.start <= at;
                let local = if begun { f - c.start as f64 } else { 0.0 };
                match &c.source {
                    ClipSource::Media { .. } if !begun || now => if let Some((src, idx, dw, dh, _)) = self.locate(p, c, local, w, h) {
                        if src.fps <= 0.0 && self.stills.contains_key(&(src.path.clone(), dw, dh, c.crop.map(f64::to_bits))) { continue; }
                        if !(self.jumping && self.media.has(&src, idx, dw, dh)) { self.media.prime(&c.id, &src, idx, dw, dh); }
                    },
                    ClipSource::Sequence { sequence_id } => if let Some(i) = p.sequence(sequence_id) {
                        let left = if begun { ahead } else { ahead - (c.start - at) };
                        self.coming(p, i, source_pos(c, local), left, w, h, depth + 1, !begun || now);
                    },
                    // The next few pictures of moving text, or the first ones of text that appears soon.
                    ClipSource::Text { text } if !self.jumping => { let a = local as i64; for i in 0..if begun { 8 } else { 6 } { if a + i < c.duration { self.early.want(&c.id, text, w, h, a + i, c.duration); } } }
                    _ => {}
                }
            }
        }
    }

    fn sequence(&mut self, r: &mut Recorder, x: &Ctx, s: &Sequence, f: f64, mut canvas: Img) -> Result<Img> {
        if x.depth > 8 { return Ok(canvas); }
        let at = f.floor() as i64;
        // The front camera of this moment moves the layers beneath it.
        let cam = s.tracks.iter().enumerate().rev().filter(|(_, t)| t.kind == TrackKind::Video && !t.hidden).find_map(|(n, t)| t.clip_at(at).map(|i| &t.clips[i]).filter(|c| c.enabled && c.camera.is_some()).map(|c| (n, c)));
        let (seen, plain) = (Ctx { cam: cam.map(|(_, c)| (c, f - c.start as f64)), ..*x }, Ctx { cam: None, ..*x });
        for (row, t) in s.tracks.iter().enumerate().filter(|(_, t)| t.kind == TrackKind::Video && !t.hidden) {
            let x = if cam.is_some_and(|(n, _)| row < n) { &seen } else { &plain };
            let Some(i) = t.clip_at(at) else { continue };
            let c = &t.clips[i];
            if !c.enabled { continue; }
            let local = f - c.start as f64;
            if c.camera.is_some() && c.effects.iter().all(|e| !e.enabled) && c.grade.is_neutral() { continue; }
            if matches!(c.source, ClipSource::Adjustment) { canvas = self.adjustment(r, x, c, local, canvas)?; continue; }
            let mut layer = self.guarded(r, x, c, local)?;
            let mut tr = None;
            if let Some(q) = c.transition_in.as_ref().filter(|q| local < q.duration as f64) {
                let prev = i.checked_sub(1).map(|j| &t.clips[j]).filter(|a| a.end() == c.start && a.enabled && !matches!(a.source, ClipSource::Adjustment));
                let from = match prev { Some(a) => self.guarded(r, x, a, f - a.start as f64)?, None => None };
                tr = Some((q, from, layer.take(), (local + 1.0) / (q.duration as f64 + 1.0)));
            } else if let Some(q) = c.transition_out.as_ref() {
                let left = c.duration as f64 - local;
                let joined = t.clips.get(i + 1).is_some_and(|n| n.start == c.end() && n.transition_in.is_some());
                if !joined && left <= q.duration as f64 { tr = Some((q, layer.take(), None, 1.0 - left / (q.duration as f64 + 1.0))); }
            }
            if let Some((q, a, b, p)) = tr {
                let Some(def) = keo_transitions::get(&q.kind) else { self.problem(format!("Transition \"{}\" is not installed", q.kind))?; layer = b.or(a); if let Some(l) = layer { canvas = self.blend(r, x, canvas, &l, c.blend)?; } continue };
                let mut u = Uniforms::new(&[]);
                u.prog = q.easing.apply(p) as f32; u.dir = q.direction.vector(); u.k = q.intensity.clamp(0.0, 3.0) as f32; u.mb = q.motion_blur as i32 as f32; u.time = (f / x.p.settings.fps.fps()) as f32;
                let empty = r.pass(passes::SOLID, FX, Uniforms::new(&[0.0, 0.0]), Inputs::default(), x.w, x.h, FMT)?;
                layer = Some(r.pass(&def.code, "tr(v.uv, u.prog)", u, Inputs { src: Some(a.as_ref().unwrap_or(&empty)), aux: Some(b.as_ref().unwrap_or(&empty)), ..Default::default() }, x.w, x.h, FMT)?);
            }
            if let Some(l) = layer { canvas = self.blend(r, x, canvas, &l, c.blend)?; }
        }
        Ok(canvas)
    }
    fn blend(&mut self, r: &mut Recorder, x: &Ctx, canvas: Img, l: &Img, m: BlendMode) -> Result<Img> {
        r.pass(passes::BLEND, FX, Uniforms::new(&[m as i32 as f32]), Inputs { src: Some(&canvas), aux: Some(l), ..Default::default() }, x.w, x.h, FMT)
    }
    fn problem(&mut self, m: String) -> Result<()> { if self.strict { return Err(KeoError::Render(m)); } if !self.problems.contains(&m) { self.problems.push(m); } Ok(()) }
    fn guarded(&mut self, r: &mut Recorder, x: &Ctx, c: &Clip, local: f64) -> Result<Option<Img>> {
        match self.layer(r, x, c, local) {
            Err(e) if !self.strict => {
                self.problem(format!("{}: {e}", c.name))?;
                let t = TextProps { content: format!("Media unavailable\n{}", c.name), size: 46.0, weight: 500, color: "#ffb4ab".into(), background: Some("#3a1210".into()), background_opacity: 1.0, ..Default::default() };
                let (svg, _) = vector::text_svg(&t, x.w, x.h, 0.0, 1);
                self.raster(&svg, x.w, x.h).map(Some)
            }
            o => o,
        }
    }
    fn raster(&mut self, svg: &str, w: u32, h: u32) -> Result<Img> {
        let k = raster_key(svg, w, h);
        let tick = self.tick;
        if let Some((i, t)) = self.rasters.get_mut(&k) { *t = tick; return Ok(i.clone()); }
        let q = match self.early.take(k) { Some(q) => q, None => vector::raster(svg, w, h)? };
        let i = self.g.upload(q.w, q.h, &q.data, OUT, false);
        self.rasters.insert(k, (i.clone(), tick));
        Ok(i)
    }

    /// Which decoded frame a clip shows, and at what size to decode it. The last value is the fraction towards the next frame.
    fn locate(&self, p: &Project, c: &Clip, local: f64, w: u32, h: u32) -> Option<(Source, i64, u32, u32, f32)> {
        let m = p.media(c.media_id()?)?;
        let (w, h) = self.basis.unwrap_or((w, h));
        if !m.is_visual() || m.kind == MediaKind::Svg { return None; }
        let still = m.is_still();
        let proxy = m.playable_proxy().filter(|_| self.proxies && !still && w.max(h) <= 1280).filter(|q| std::path::Path::new(q).exists());
        let (mw, mh) = (m.width.max(2), m.height.max(2));
        let src = Source { path: proxy.cloned().unwrap_or_else(|| m.path.clone()), fps: if still { 0.0 } else { m.fps }, duration: m.duration, width: mw, height: mh, seq: m.sequence.as_ref().filter(|_| proxy.is_none()).map(|q| (q.pattern.clone(), q.start, q.count)) };
        let (kw, kh) = kept(&c.crop);
        let (fw, fh) = fitted(c.fit, mw as f64 * kw, mh as f64 * kh, w as f64, h as f64);
        let (fw, fh) = (fw / kw, fh / kh);
        let zoom = c.transform.scale.keyframes.iter().map(|k| k.value).fold(c.transform.scale.value, f64::max).clamp(1.0, 2.5);
        let k = (fw * zoom / mw as f64).max(fh * zoom / mh as f64).min(if proxy.is_some() { 960.0 / mw.max(mh) as f64 } else { 1.0 }).min(8192.0 / mw.max(mh) as f64);
        let even = |v: f64| ((v / 2.0).round() as u32 * 2).max(2);
        let pos = source_pos(c, local) * m.fps / p.settings.fps.fps();
        let idx = (pos + 1e-3).floor();
        Some((src, idx as i64, even(mw as f64 * k), even(mh as f64 * k), (pos - idx).clamp(0.0, 1.0) as f32))
    }
    fn picture(&mut self, r: &mut Recorder, x: &Ctx, c: &Clip, local: f64) -> Result<Option<(Picture, vector::TextMotion)>> {
        let still = vector::TextMotion::REST;
        let full = |a: Img| Picture { w: x.w as f32, h: x.h as f32, a, b: None, straight: false, hdr: 0.0, matte: None };
        Ok(Some(match &c.source {
            ClipSource::Media { media_id } => {
                let m = x.p.media(media_id).ok_or_else(|| KeoError::NotFound("media".into()))?;
                if m.kind == MediaKind::Audio { return Ok(None); }
                if m.offline { return Err(KeoError::Media("file is missing".into())); }
                if m.kind == MediaKind::Svg {
                    let k = keo_core::hash64(&format!("svg|{}|{}|{}", keo_media::probe::fingerprint(&m.path), x.w, x.h));
                    let tick = self.tick;
                    if let Some((i, t)) = self.rasters.get_mut(&k) { *t = tick; return Ok(Some((full(i.clone()), still))); }
                    let q = vector::svg_file(&m.path, x.w, x.h)?;
                    let i = self.g.upload(q.w, q.h, &q.data, OUT, false);
                    self.rasters.insert(k, (i.clone(), tick));
                    return Ok(Some((full(i), still)));
                }
                let (src, idx, dw, dh, frac) = self.locate(x.p, c, local, x.w, x.h).ok_or_else(|| KeoError::Media("no picture".into()))?;
                // An effect that only likes a cut-out still works on the whole picture without one.
                let must = c.effects.iter().any(|e| e.enabled && keo_effects::get(&e.kind).is_some_and(|d| d.needs_matte));
                let needs = c.effects.iter().any(|e| e.enabled && keo_effects::get(&e.kind).is_some_and(|d| d.needs_matte || d.wants_matte));
                let hdr = match m.transfer.as_str() { "arib-std-b67" => 1.0, "smpte2084" => 2.0, _ => 0.0 };
                let (kw, kh) = kept(&c.crop);
                let (fw, fh) = fitted(c.fit, m.width.max(1) as f64 * kw, m.height.max(1) as f64 * kh, x.w as f64, x.h as f64);
                let straight = src.fps <= 0.0 || matches!(m.codec.as_str(), "prores" | "png" | "qtrle" | "vp9" | "vp8" | "gif");
                let held = (src.path.clone(), dw, dh, c.crop.map(f64::to_bits));
                if src.fps <= 0.0 && !needs {
                    let tick = self.tick;
                    if let Some((i, t)) = self.stills.get_mut(&held) { *t = tick; return Ok(Some((Picture { a: i.clone(), b: None, w: fw as f32, h: fh as f32, straight, hdr, matte: None }, still))); }
                }
                let f = self.media.get(&c.id, &src, idx, dw, dh)?;
                let keep = src.fps <= 0.0;
                let show = |g: &'static Gpu, f: &keo_media::decode::Frame| { let (d, w, h) = cropped(&f.data, f.w, f.h, 4, &c.crop); g.upload(w, h, &d, OUT, !keep) };
                let a = show(self.g, &f);
                r.keep.push(a.clone());
                if keep { self.stills.insert(held, (a.clone(), self.tick)); }
                let mut b = None;
                if c.frame_blend && frac > 0.02 && src.fps > 0.0 {
                    let n = self.media.get(&c.id, &src, idx + 1, dw, dh)?;
                    let t = show(self.g, &n);
                    r.keep.push(t.clone());
                    b = Some((t, frac));
                }
                let matte = if needs {
                    let k = (src.path.clone(), if src.fps > 0.0 { idx } else { 0 }, c.crop.map(f64::to_bits));
                    let tick = self.tick;
                    if let Some((i, some, t)) = self.mattes.get_mut(&k) { *t = tick; Some((i.clone(), *some)) } else {
                        match keo_motion_tracking::vision::person_matte(&f.data, f.w, f.h, self.best_matte) {
                            Err(e) if must => return Err(e),
                            Err(_) => None,
                            Ok(q) => {
                                let (d, w, h) = cropped(&q.data, q.w, q.h, 1, &c.crop);
                                let i = self.g.upload(w, h, &d, wgpu::TextureFormat::R8Unorm, false);
                                let some = d.iter().filter(|v| **v > 128).count() * 200 > d.len();
                                self.mattes.insert(k, (i.clone(), some, tick));
                                Some((i, some))
                            }
                        }
                    }
                } else { None };
                (Picture { a, b, w: fw as f32, h: fh as f32, straight, hdr, matte }, still)
            }
            ClipSource::Text { text } => {
                let (svg, mv) = vector::text_svg(text, x.w, x.h, local, c.duration);
                let mut a = self.raster(&svg, x.w, x.h)?;
                let k = x.w.min(x.h) as f32 / 1080.0;
                if text.shadow > 0.0 { let (s, c) = (text.shadow_angle as f32).to_radians().sin_cos(); let d = text.shadow_distance as f32 * k; a = self.under(r, x, a, vector::color_u32(&text.shadow_color), [d * c, d * s], text.shadow_blur as f32, 1.0, text.shadow as f32)?; }
                if text.glow > 0.0 { a = self.under(r, x, a, vector::color_u32(text.glow_color.as_ref().unwrap_or(&text.color)), [0.0; 2], 46.0, 2.2, text.glow as f32)?; }
                (full(a), mv)
            }
            ClipSource::Shape { shape } => {
                let svg = vector::shape_svg(shape, x.w, x.h, local)?;
                let mut a = self.raster(&svg, x.w, x.h)?;
                if shape.shadow > 0.0 { let d = shape.shadow_distance as f32 * 0.7071 * x.w.min(x.h) as f32 / 1080.0; a = self.under(r, x, a, vector::color_u32(&shape.shadow_color), [d, d], shape.shadow_blur as f32, 1.0, shape.shadow as f32)?; }
                if shape.glow > 0.0 { let q = shape.stroke.as_ref().or(shape.fill.as_ref()).map(|c| vector::color_u32(c)).unwrap_or(0xffffff); a = self.under(r, x, a, q, [0.0; 2], 50.0, 2.4, shape.glow as f32)?; }
                (full(a), still)
            }
            ClipSource::Solid { color } => (full(r.pass(passes::SOLID, FX, Uniforms::new(&[vector::color_u32(color) as f32, 1.0]), Inputs::default(), x.w, x.h, FMT)?), still),
            ClipSource::Sequence { sequence_id } => {
                let s = x.p.sequence(sequence_id).ok_or_else(|| KeoError::NotFound("sequence".into()))?;
                let e = r.pass(passes::SOLID, FX, Uniforms::new(&[0.0, 0.0]), Inputs::default(), x.w, x.h, FMT)?;
                let i = Ctx { p: x.p, w: x.w, h: x.h, depth: x.depth + 1, cam: None };
                (full(self.sequence(r, &i, s, source_pos(c, local).min((s.duration() - 1).max(0) as f64), e)?), still)
            }
            ClipSource::Adjustment => return Ok(None),
        }))
    }
    /// Soft coloured copy beneath a layer, for shadows and glows.
    #[allow(clippy::too_many_arguments)]
    fn under(&mut self, r: &mut Recorder, x: &Ctx, a: Img, color: u32, off: [f32; 2], blur: f32, boost: f32, strength: f32) -> Result<Img> {
        let mut t = r.pass(passes::TINT, FX, Uniforms::new(&[color as f32, off[0], off[1], strength.min(1.0)]), Inputs { src: Some(&a), ..Default::default() }, x.w, x.h, FMT)?;
        for b in [passes::GAUSS_X, passes::GAUSS_Y] { t = r.pass(b, FX, Uniforms::new(&[blur]), Inputs { src: Some(&t), ..Default::default() }, x.w, x.h, FMT)?; }
        r.pass(passes::OVER, FX, Uniforms::new(&[boost * strength.max(1.0)]), Inputs { src: Some(&t), aux: Some(&a), ..Default::default() }, x.w, x.h, FMT)
    }
    /// Draw a clip on a transparent canvas: grade, effects, masks, then position.
    fn layer(&mut self, r: &mut Recorder, x: &Ctx, c: &Clip, local: f64) -> Result<Option<Img>> {
        let Some((pic, mv)) = self.picture(r, x, c, local)? else { return Ok(None) };
        let k = x.w as f64 / x.p.settings.width as f64;
        let unit = x.w.min(x.h) as f64 / 1080.0;
        let playing = self.animations(c, local)?;
        // Size of the clip on screen, including any turn, so animations travel exactly far enough.
        let span = |t: &Transform, f: f64| { let (s, a) = (t.scale.at(f) * mv.scale, t.rotation.at(f).to_radians()); let (w, h) = (pic.w as f64 * (s * t.scale_x.at(f)).abs(), pic.h as f64 * (s * t.scale_y.at(f)).abs()); (w * a.cos().abs() + h * a.sin().abs(), w * a.sin().abs() + h * a.cos().abs()) };
        let calm = c.tracking.iter().find(|t| t.mode == STEADY && !t.samples.is_empty());
        let tf = |f: f64| -> [f32; 8] {
            let t = &c.transform; let s = t.scale.at(f) * mv.scale;
            let (mut x0, mut y0) = (t.x.at(f) * k + mv.dx * unit, t.y.at(f) * k + mv.dy * unit);
            let m = if playing.is_empty() { REST } else { moves(c, f) };
            if m.away != [0.0; 2] {
                let (w, h) = span(t, f);
                let far = |v: f64, at: f64, size: f64, canvas: f64| v * ((canvas + size) * 0.5 - at * v.signum()).max(0.0);
                (x0, y0) = (x0 + far(m.away[0], x0, w, x.w as f64), y0 + far(m.away[1], y0, h, x.h as f64));
            }
            x0 += m.shift[0] * unit * 1080.0; y0 += m.shift[1] * unit * 1080.0;
            // Steadied footage moves against the camera shake, a little enlarged so its edges stay outside.
            let (mut s, mut lean) = (s, 0.0);
            if let Some(q) = calm {
                let i = (f - q.first_frame as f64).clamp(0.0, q.samples.len() as f64 - 1.0);
                let (a, b, w) = (&q.samples[i.floor() as usize], &q.samples[i.ceil() as usize], i.fract());
                let mix = |a: f64, b: f64| a + (b - a) * w;
                s *= a.scale; lean = mix(a.rotation, b.rotation);
                let (sn, cs) = t.rotation.at(f).to_radians().sin_cos();
                let (kw, kh) = kept(&c.crop);
                let (dx, dy) = (mix(a.x, b.x) / kw * pic.w as f64 * s * t.scale_x.at(f) * if t.flip_h { -1.0 } else { 1.0 }, mix(a.y, b.y) / kh * pic.h as f64 * s * t.scale_y.at(f) * if t.flip_v { -1.0 } else { 1.0 });
                if t.flip_h != t.flip_v { lean = -lean; }
                x0 += dx * cs - dy * sn; y0 += dx * sn + dy * cs;
            }
            [x0 as f32, y0 as f32, (s * t.scale_x.at(f) * m.scale[0] * mv.wide) as f32, (s * t.scale_y.at(f) * m.scale[1]) as f32, (t.rotation.at(f) + m.rotation + mv.turn + lean).to_radians() as f32, (t.opacity.at(f) * mv.opacity * m.opacity).clamp(0.0, 1.0) as f32, (t.anchor_x.at(f) * k) as f32, (t.anchor_y.at(f) * k) as f32]
        };
        const ID: [f32; 8] = [0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 0.0];
        let (mut a, mut b) = (tf(local), tf(local));
        let shutter = playing.iter().map(|a| a.def.shutter).fold(c.motion_blur, f64::max);
        // In space: turned or moved in depth by itself, or seen by a camera.
        let cam = x.cam.filter(|_| c.three_d);
        let deep = cam.is_some() || space::deep(c);
        let shutter = shutter.max(cam.map(|q| q.0.motion_blur).unwrap_or(0.0));
        let t3 = |f: f64| { let t = &c.transform; (t.z.at(f) * k, t.rotation_x.at(f), t.rotation_y.at(f)) };
        let view = |f: f64| space::View::new(cam.map(|(q, l)| (q, l + f - local)), x.w as f64, x.h as f64, k);
        let way = |f: f64, p: &[f32; 8]| { let (z, tilt, turn) = t3(f); view(f).back(p, z, tilt, turn) };
        let half = if shutter > 0.0 { shutter.min(1.0) * 0.5 } else { 0.0 };
        let soft = mv.blur.max(moves(c, local).blur);
        if shutter > 0.0 { let h = shutter.min(1.0) * 0.5; a = tf(local - h); b = tf(local + h); }
        let moving = a[..5].iter().zip(&b[..5]).any(|(p, q)| (p - q).abs() > 1e-4);
        let place = |r: &mut Recorder, i: &Img, b2: Option<&(Img, f32)>, w: f32, h: f32, straight: bool, hdr: f32, flip: bool, a: [f32; 8], b: [f32; 8], n: f32| {
            let mut u = [0f32; 24];
            u[..8].copy_from_slice(&[w, h, straight as i32 as f32, hdr, b2.map(|x| x.1).unwrap_or(0.0), (flip && c.transform.flip_h) as i32 as f32, (flip && c.transform.flip_v) as i32 as f32, n]);
            u[8..16].copy_from_slice(&a); u[16..24].copy_from_slice(&b);
            r.pass(passes::PLACE, FX, Uniforms::new(&u), Inputs { src: Some(i), aux: b2.map(|x| &x.0), ..Default::default() }, x.w, x.h, FMT)
        };
        let n = if moving { 20.0 } else { 1.0 };
        // Puts the picture on its plane in space. Nothing is drawn when it is seen from its edge or from behind the camera.
        let stand = |r: &mut Recorder, i: &Img, b2: Option<&(Img, f32)>, w: f32, h: f32, straight: bool, hdr: f32, flip: bool| -> Result<Img> {
            let (Some(m0), Some(m1)) = (way(local - half, &a), way(local + half, &b)) else { return r.pass(passes::SOLID, FX, Uniforms::new(&[0.0, 0.0]), Inputs::default(), x.w, x.h, FMT) };
            let big = m0.iter().chain(&m1).flatten().fold(1e-12f64, |s, v| s.max(v.abs()));
            let turns = m0.iter().flatten().zip(m1.iter().flatten()).any(|(p, q)| (p - q).abs() / big > 1e-7);
            let mut u = [0f32; 36];
            u[..8].copy_from_slice(&[w, h, straight as i32 as f32, hdr, b2.map(|x| x.1).unwrap_or(0.0), (flip && c.transform.flip_h) as i32 as f32, (flip && c.transform.flip_v) as i32 as f32, if turns { 20.0 } else { 4.0 }]);
            for (o, m) in [(8, &m0), (20, &m1)] { for (i, row) in m.iter().enumerate() { for (j, v) in row.iter().enumerate() { u[o + i * 4 + j] = (v / big) as f32; } } }
            u[32] = a[5]; u[33] = b[5]; u[34] = turns as i32 as f32; u[35] = c.mirror_edges as i32 as f32;
            let mut l = r.pass(passes::SPACE, FX, Uniforms::new(&u), Inputs { src: Some(i), aux: b2.map(|x| &x.0), ..Default::default() }, x.w, x.h, FMT)?;
            let far = view(local).softness(a[0] as f64, a[1] as f64, t3(local).0, unit);
            if far > 0.4 { for q in [passes::GAUSS_X, passes::GAUSS_Y] { l = r.pass(q, FX, Uniforms::new(&[far as f32]), Inputs { src: Some(&l), ..Default::default() }, x.w, x.h, FMT)?; } }
            Ok(l)
        };
        let staged = c.effects.iter().any(|e| e.enabled) || !c.masks.is_empty() || soft > 0.0;
        if !staged {
            // One resampling step straight from the source keeps zooms crisp.
            let l = if deep { stand(r, &pic.a, pic.b.as_ref(), pic.w, pic.h, pic.straight, pic.hdr, true)? } else { place(r, &pic.a, pic.b.as_ref(), pic.w, pic.h, pic.straight, pic.hdr, true, a, b, n)? };
            let l = self.grade(r, x, &c.grade, local, l)?;
            return self.animate(r, x, &playing, local, l, &tf(local), span(&c.transform, local)).map(Some);
        }
        let mut l = place(r, &pic.a, pic.b.as_ref(), pic.w, pic.h, pic.straight, pic.hdr, true, ID, ID, 1.0)?;
        let matte = match &pic.matte { Some((m, some)) => Some((place(r, m, None, pic.w, pic.h, false, 0.0, true, ID, ID, 1.0)?, *some)), None => None };
        l = self.grade(r, x, &c.grade, local, l)?;
        l = self.effects(r, x, c, local, l, matte.as_ref())?;
        if soft > 0.0 { for q in [passes::GAUSS_X, passes::GAUSS_Y] { l = r.pass(q, FX, Uniforms::new(&[soft as f32]), Inputs { src: Some(&l), ..Default::default() }, x.w, x.h, FMT)?; } }
        if let Some(m) = self.mask(r, x, c, local)? { l = r.pass(passes::APPLY_MASK, FX, Uniforms::new(&[]), Inputs { src: Some(&l), matte: Some(&m), ..Default::default() }, x.w, x.h, FMT)?; }
        if deep { l = stand(r, &l, None, x.w as f32, x.h as f32, false, 0.0, false)?; } else if a != ID || b != ID { l = place(r, &l, None, x.w as f32, x.h as f32, false, 0.0, false, a, b, n)?; }
        self.animate(r, x, &playing, local, l, &tf(local), span(&c.transform, local)).map(Some)
    }
    /// The clip animations playing at this moment.
    fn animations(&mut self, c: &Clip, local: f64) -> Result<Vec<Active>> {
        let mut out = vec![];
        for (a, slot) in slots(c) {
            if animation::get(slot, &a.kind).is_none() { self.problem(format!("Animation \"{}\" is not available in this version", a.kind))?; }
            out.extend(animation::active(a, slot, local, c.duration));
        }
        Ok(out)
    }
    /// The part of each animation that changes pixels rather than position.
    #[allow(clippy::too_many_arguments)]
    fn animate(&mut self, r: &mut Recorder, x: &Ctx, playing: &[Active], local: f64, mut l: Img, at: &[f32; 8], span: (f64, f64)) -> Result<Img> {
        for a in playing.iter().filter(|a| !a.def.code.is_empty()) {
            let (w, h, s) = (x.w as f32, x.h as f32, a.step);
            let combo = a.def.combo;
            let mut u = Uniforms::new(&[0.5 + at[0] / w, 0.5 + at[1] / h, (span.0 as f32 / w).max(1e-4), (span.1 as f32 / h).max(1e-4), s.s as f32, s.x as f32]);
            u.k = s.k as f32; u.prog = if combo { s.x } else { 1.0 - s.h } as f32; u.time = (local / x.p.settings.fps.fps()) as f32;
            l = r.pass(&format!("{}{}", animation::HELPERS, a.def.code), animation::ENTRY, u, Inputs { src: Some(&l), ..Default::default() }, x.w, x.h, FMT)?;
        }
        Ok(l)
    }
    fn adjustment(&mut self, r: &mut Recorder, x: &Ctx, c: &Clip, local: f64, canvas: Img) -> Result<Img> {
        let mut l = self.grade(r, x, &c.grade, local, canvas.clone())?;
        l = self.effects(r, x, c, local, l, None)?;
        let m = self.mask(r, x, c, local)?;
        let fade = |t: &Option<keo_transitions::Transition>, d: f64| t.as_ref().map(|t| t.easing.apply(d / t.duration as f64)).unwrap_or(1.0);
        let op = c.transform.opacity.at(local) * fade(&c.transition_in, local + 1.0) * fade(&c.transition_out, c.duration as f64 - local);
        r.pass(passes::ADJUST, FX, Uniforms::new(&[op as f32, m.is_some() as i32 as f32]), Inputs { src: Some(&canvas), aux: Some(&l), matte: m.as_ref(), ..Default::default() }, x.w, x.h, FMT)
    }
    fn effects(&mut self, r: &mut Recorder, x: &Ctx, c: &Clip, local: f64, mut l: Img, matte: Option<&(Img, bool)>) -> Result<Img> {
        for e in c.effects.iter().filter(|e| e.enabled) {
            let Some(d) = keo_effects::get(&e.kind) else { self.problem(format!("Effect \"{}\" is not installed", e.kind))?; continue };
            if d.needs_matte && matte.is_none() { self.problem(format!("{} works on photo and video clips", d.name))?; continue; }
            let vals = e.values(&d, local);
            let first = l.clone();
            for q in &d.passes {
                let mut u = Uniforms::new(&vals);
                u.time = (local / x.p.settings.fps.fps()) as f32;
                u.prog = (local / c.duration.max(1) as f64) as f32;
                // 1 when there is somebody to work on. Effects that need a person leave an empty picture alone; the others style all of it.
                u.mb = matte.is_some_and(|m| m.1 || d.needs_matte) as i32 as f32;
                l = r.pass(q, FX, u, Inputs { src: Some(&l), aux: Some(&first), matte: matte.map(|m| &m.0), ..Default::default() }, x.w, x.h, FMT)?;
            }
        }
        Ok(l)
    }
    fn mask(&mut self, r: &mut Recorder, x: &Ctx, c: &Clip, f: f64) -> Result<Option<Img>> {
        let k = x.w as f64 / x.p.settings.width as f64;
        let mut m: Option<Img> = None;
        for q in &c.masks {
            let mut u = vec![q.shape as i32 as f32, q.mode as i32 as f32, q.inverted as i32 as f32, q.opacity.at(f).clamp(0.0, 1.0) as f32, (q.x.at(f) * k) as f32, (q.y.at(f) * k) as f32, (q.width.at(f) * k).max(0.5) as f32, (q.height.at(f) * k).max(0.5) as f32, q.rotation.at(f).to_radians() as f32, (q.feather.at(f) * k) as f32, (q.corner_radius * k) as f32, q.points.len() as f32, m.is_none() as i32 as f32, 0.0, 0.0, 0.0];
            // Points within one unit of the centre are shares of the mask's size, so width and height still change the shape.
            let (pw, ph) = if q.points.iter().flatten().all(|v| v.abs() <= 1.0) { (q.width.at(f) * k, q.height.at(f) * k) } else { (k, k) };
            u.extend(q.points.iter().take(32).flat_map(|p| [(p[0] * pw) as f32, (p[1] * ph) as f32]));
            m = Some(r.pass(passes::MASK, FX, Uniforms::new(&u), Inputs { src: m.as_ref(), ..Default::default() }, x.w, x.h, FMT)?);
        }
        Ok(m)
    }
    fn grade(&mut self, r: &mut Recorder, x: &Ctx, g: &Grade, f: f64, l: Img) -> Result<Img> {
        let amount = g.intensity.at(f).clamp(0.0, 1.0);
        if g.is_neutral() || amount == 0.0 { return Ok(l); }
        let lut = match &g.lut { None => None, Some(id) => {
            let gp = self.g;
            let q = self.luts.entry(id.clone()).or_insert_with(|| lut::load(id).map(|(n, d)| gp.upload3d(n, &d)).map_err(|e| e.to_string())).clone();
            match q { Ok(i) => Some(i), Err(e) => { self.problem(e)?; None } }
        } };
        let curves = [&g.curve_master, &g.curve_r, &g.curve_g, &g.curve_b];
        let curve = if curves.iter().any(|c| !c.is_empty()) {
            let key = keo_core::hash64(&format!("{curves:?}"));
            if self.curves.len() > 64 { self.curves.clear(); }
            let gp = self.g;
            Some(self.curves.entry(key).or_insert_with(|| {
                let t = curves.map(|c| lut::curve_table(c));
                let d: Vec<u8> = (0..256).flat_map(|i| { let m = |c: usize| t[0][t[c][i] as usize]; [m(1), m(2), m(3), 255] }).collect();
                gp.upload(256, 1, &d, OUT, false)
            }).clone())
        } else { None };
        let hsl = g.hsl.iter().flatten().any(|v| *v != 0.0);
        let mut u: Vec<f32> = [g.exposure, g.contrast, g.saturation, g.vibrance, g.temperature, g.tint, g.highlights, g.shadows, g.whites, g.blacks, amount, if lut.is_some() { g.lut_intensity } else { 0.0 }].iter().map(|v| *v as f32).collect();
        for w in [&g.lift, &g.gamma, &g.gain] { u.extend(w.iter().map(|v| *v as f32)); }
        u.extend(g.hsl.iter().flatten().map(|v| *v as f32));
        u.extend([curve.is_some() as i32 as f32, hsl as i32 as f32]);
        r.pass(passes::GRADE, FX, Uniforms::new(&u), Inputs { src: Some(&l), lut: lut.as_ref(), curve: curve.as_ref(), ..Default::default() }, x.w, x.h, FMT)
    }
}

fn slots(c: &Clip) -> impl Iterator<Item = (&animation::Animation, Slot)> { [(&c.animation_combo, Slot::Combo), (&c.animation_in, Slot::In), (&c.animation_out, Slot::Out)].into_iter().filter_map(|(a, s)| a.as_ref().map(|a| (a, s))) }
fn moves(c: &Clip, f: f64) -> animation::Motion { slots(c).filter_map(|(a, s)| animation::active(a, s, f, c.duration)).fold(REST, |m, a| m.and((a.def.motion)(a.step))) }

/// Compile what an effect, transition or animation needs before anybody uses it. Ids of animations are like "in:pop".
pub fn prepare(kind: &str, id: &str) -> Result<()> {
    let g = gpu()?;
    match kind {
        "effect" => for q in keo_effects::get(id).iter().flat_map(|e| &e.passes) { g.pipeline(q, FX, FMT)?; },
        "transition" => if let Some(t) = keo_transitions::get(id) { g.pipeline(&t.code, "tr(v.uv, u.prog)", FMT)?; },
        "animation" => if let Some(a) = id.split_once(':').and_then(|(s, id)| animation::get(match s { "in" => Slot::In, "out" => Slot::Out, _ => Slot::Combo }, id)).filter(|a| !a.code.is_empty()) { g.pipeline(&format!("{}{}", animation::HELPERS, a.code), animation::ENTRY, FMT)?; },
        _ => {}
    }
    Ok(())
}
/// Compile a plugin shader without drawing, so mistakes surface when it is installed.
pub fn check_shader(body: &str, transition: bool) -> Result<()> { gpu()?.pipeline(body, if transition { "tr(v.uv, u.prog)" } else { FX }, FMT).map(|_| ()) }

/// How much of the width and height a crop leaves.
pub fn kept(c: &[f64; 4]) -> (f64, f64) { ((1.0 - c[0] - c[2]).max(0.02), (1.0 - c[1] - c[3]).max(0.02)) }
/// The part of a picture a crop leaves, without copying when nothing is cropped.
fn cropped<'a>(d: &'a [u8], w: u32, h: u32, bpp: usize, c: &[f64; 4]) -> (std::borrow::Cow<'a, [u8]>, u32, u32) {
    if *c == [0.0; 4] { return (d.into(), w, h); }
    let cut = |n: u32, a: f64, b: f64| { let x = ((n as f64 * a).round() as u32).min(n - 1); (x as usize, ((n as f64 * (1.0 - b)).round() as u32).clamp(x + 1, n) as usize) };
    let ((x0, x1), (y0, y1)) = (cut(w, c[0], c[2]), cut(h, c[1], c[3]));
    let mut o = Vec::with_capacity((x1 - x0) * (y1 - y0) * bpp);
    for y in y0..y1 { o.extend_from_slice(&d[(y * w as usize + x0) * bpp..(y * w as usize + x1) * bpp]); }
    (o.into(), (x1 - x0) as u32, (y1 - y0) as u32)
}
pub fn fitted(f: Fit, w: f64, h: f64, cw: f64, ch: f64) -> (f64, f64) {
    let k = match f { Fit::Stretch => return (cw, ch), Fit::Cover => (cw / w).max(ch / h), Fit::Contain => (cw / w).min(ch / h) };
    (w * k, h * k)
}
/// Largest even size with the project's shape whose longer side is at most `max`.
pub fn preview_size(s: &ProjectSettings, max: u32) -> (u32, u32) {
    let k = (max as f64 / s.width.max(s.height) as f64).min(1.0);
    let e = |v: u32| ((v as f64 * k / 2.0).round() as u32 * 2).max(2);
    (e(s.width), e(s.height))
}
pub fn jpeg(rgba: &[u8], w: u32, h: u32, quality: u8) -> Result<Vec<u8>> {
    let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).encode(&rgb, w, h, image::ExtendedColorType::Rgb8).map_err(|e| KeoError::Render(e.to_string()))?;
    Ok(out)
}
pub fn png(rgba: &[u8], w: u32, h: u32) -> Result<Vec<u8>> {
    use image::ImageEncoder;
    let mut out = vec![];
    image::codecs::png::PngEncoder::new(&mut out).write_image(rgba, w, h, image::ExtendedColorType::Rgba8).map_err(|e| KeoError::Render(e.to_string()))?;
    Ok(out)
}
