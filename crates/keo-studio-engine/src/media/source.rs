//! The Media Preview: plays one file by itself, without putting it on the timeline.
//! It shows a small temporary project, so the source looks and sounds exactly as it will in the edit.
use crate::view::view;
use keo_core::{KeoError, Rational, Result};
use keo_timeline::*;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::sync::Arc;

struct Source { media: MediaAsset, proxy: bool, full: bool, /// Negative plays backwards.
    rate: f64, project: Arc<Project>, /// Timeline position to return to.
    back: i64 }
static S: Mutex<Option<Source>> = Mutex::new(None);

fn rate_of(m: &MediaAsset) -> Rational { if m.kind == MediaKind::Video { Rational::from_f64(m.fps.clamp(1.0, 120.0)) } else { Rational::new(30, 1) } }
fn frames(m: &MediaAsset) -> i64 { if m.is_still() { 1 } else { ((m.duration * rate_of(m).fps() + 1e-3).floor() as i64).max(1) } }
fn build(m: &MediaAsset, proxy: bool, rate: f64) -> Result<Arc<Project>> {
    let even = |v: u32| (v.clamp(64, 8192) / 2) * 2;
    let st = ProjectSettings { width: if m.is_visual() { even(m.width) } else { 1280 }, height: if m.is_visual() { even(m.height) } else { 720 }, fps: rate_of(m), ..Default::default() };
    let mut p = Project::new("source", st);
    let mut x = m.clone();
    x.proxy_off = !proxy; x.bin = None; x.tags = vec![];
    p = ops::apply(&p, &[EditCommand::AddMedia { asset: Box::new(x) }, EditCommand::AddClip { media_id: m.id.clone(), track_id: None, start: 0, duration: None, source_in: None, mode: Default::default() }])?.0;
    if !m.is_still() { for t in &mut p.seq_mut().tracks { for c in &mut t.clips { c.duration = ((frames(m) as f64 / rate.abs()).floor() as i64).max(1); c.speed = rate.abs().into(); c.reverse = rate < 0.0; } } }
    Ok(Arc::new(p))
}
/// The parts of an asset that change the picture or sound.
fn same(a: &MediaAsset, b: &MediaAsset) -> bool { a.path == b.path && a.duration == b.duration && a.proxy == b.proxy && a.offline == b.offline && a.width == b.width && a.sequence == b.sequence }

impl Source {
    fn secs(&self, frame: i64) -> f64 { let f = rate_of(&self.media).fps(); let t = frame as f64 * self.rate.abs() / f; if self.rate < 0.0 { ((frames(&self.media) - 1) as f64 / f - t).max(0.0) } else { t } }
    fn frame(&self, secs: f64) -> i64 { let f = rate_of(&self.media).fps(); let n = frames(&self.media) - 1; let at = ((secs * f + 1e-3).floor() as i64).clamp(0, n); (if self.rate < 0.0 { n - at } else { at } as f64 / self.rate.abs()).round() as i64 }
    fn here(&self) -> f64 { let w = view().want.lock(); self.secs(w.play.as_ref().map(|p| p.position() as i64).unwrap_or(w.frame).max(0)) }
    /// Rebuild for another speed or quality, staying at the same moment.
    fn again(&mut self, proxy: bool, rate: f64) -> Result<()> { let t = self.here(); self.project = build(&self.media, proxy, rate)?; self.proxy = proxy; self.rate = rate; let f = self.frame(t); view().with(|w| { w.play = None; w.frame = f; }); self.show(); Ok(()) }
    fn show(&self) { let side = if self.full { self.media.width.max(self.media.height).min(8192) } else { 0 }; view().with(|w| { w.full = side; w.force_proxy = self.proxy; }); view().show(Some(self.project.clone())); }
}
/// What the preview should show while a source is open. None when it is closed or its file has gone from the project.
pub fn current(p: &Project) -> Option<Arc<Project>> {
    let mut g = S.lock();
    let s = g.as_mut()?;
    let Some(m) = p.media(&s.media.id) else { drop(g); close(true); return None };
    let old = std::mem::replace(&mut s.media, m.clone());
    if s.proxy && m.proxy.is_none() { s.proxy = false; }
    if !same(m, &old) { s.project = build(m, s.proxy, s.rate).ok()?; }
    Some(s.project.clone())
}
pub fn open(p: &Project, id: &str, secs: Option<f64>) -> Result<Value> {
    let m = super::asset(p, id)?;
    let mut g = S.lock();
    if let Some(s) = g.as_ref().filter(|s| s.media.id == id) { if let Some(t) = secs { let f = s.frame(t); view().with(|w| { w.play = None; w.frame = f; }); } drop(g); return Ok(status()); }
    let back = g.as_ref().map(|s| s.back).unwrap_or_else(|| { let w = view().want.lock(); w.play.as_ref().map(|p| p.position() as i64).unwrap_or(w.frame) });
    let s = Source { project: build(&m, false, 1.0)?, media: m, proxy: false, full: false, rate: 1.0, back };
    let f = s.frame(secs.unwrap_or(0.0));
    view().with(|w| { w.play = None; w.loop_range = None; w.stop_at = None; w.frame = f; w.other = true; });
    s.show();
    *g = Some(s);
    drop(g);
    Ok(status())
}
/// Something was added from the player, so the timeline carries on after it.
pub fn moved(frame: i64) { if let Some(s) = S.lock().as_mut() { s.back = frame; } }
pub fn is_open() -> bool { S.lock().is_some() }
/// Go back to the timeline. The caller shows the project again.
pub fn close(restore: bool) { if let Some(s) = S.lock().take() { view().with(|w| { w.play = None; w.loop_range = None; w.stop_at = None; w.full = 0; w.force_proxy = false; w.other = false; if restore { w.frame = s.back; } }); } }
fn with<R>(f: impl FnOnce(&mut Source) -> Result<R>) -> Result<R> { f(S.lock().as_mut().ok_or_else(|| KeoError::Invalid("Choose something in the Media tab first".into()))?) }
pub fn seek(secs: f64) -> Result<Value> { with(|s| { if s.rate != 1.0 { s.again(s.proxy, 1.0)?; } let f = s.frame(secs); view().with(|w| w.stop_at = None); view().seek(f); Ok(Value::Null) }) }
pub fn play(on: bool, rate: f64, range: bool, repeat: bool) -> Result<Value> {
    with(|s| {
        if !on { view().play(false); if s.rate != 1.0 { s.again(s.proxy, 1.0)?; } view().with(|w| { w.loop_range = None; w.stop_at = None; }); return Ok(Value::Null); }
        if s.media.is_still() { return Ok(Value::Null); }
        let rate = if rate.abs() < 0.1 { 1.0 } else { rate.clamp(-8.0, 8.0) };
        if rate != s.rate { s.again(s.proxy, rate)?; }
        let end = s.project.seq().duration();
        let (a, b) = match s.media.marks.filter(|_| range) { Some((a, b)) => { let (x, y) = (s.frame(a), s.frame(b)); (x.min(y), x.max(y).min(end)) } None => (0, end) };
        view().with(|w| { w.play = None; w.loop_range = (repeat && b > a + 1).then_some((a, b)); w.stop_at = (range && !repeat).then_some((a, b)); if w.frame < a || w.frame >= b - 1 { w.frame = a; } });
        view().play(true);
        Ok(Value::Null)
    })
}
pub fn options(proxy: Option<bool>, full: Option<bool>) -> Result<Value> {
    with(|s| { if let Some(f) = full { s.full = f; } let p = proxy.unwrap_or(s.proxy); if p && s.media.proxy.is_none() { return keo_core::invalid("Make a proxy for this file first"); } let r = s.rate; s.again(p, r) })?;
    Ok(status())
}
pub fn status() -> Value { S.lock().as_ref().map(|s| json!({"media": s.media.id, "fps": rate_of(&s.media), "frames": frames(&s.media), "rate": s.rate, "proxy": s.proxy, "full": s.full, "width": s.media.width, "height": s.media.height})).unwrap_or(Value::Null) }
pub fn now() -> Result<(MediaAsset, f64)> { with(|s| Ok((s.media.clone(), s.here()))) }
/// One frame of the original at its own size.
pub fn picture(m: &MediaAsset, secs: f64) -> Result<(Vec<u8>, u32, u32)> {
    if !m.is_visual() { return keo_core::invalid("Sound has no picture to capture"); }
    let p = build(m, false, 1.0)?;
    let f = ((secs * rate_of(m).fps() + 1e-3).floor() as i64).clamp(0, frames(m) - 1);
    let (w, h) = (p.settings.width, p.settings.height);
    Ok((crate::view::still(&p, f, w, h)?, w, h))
}
