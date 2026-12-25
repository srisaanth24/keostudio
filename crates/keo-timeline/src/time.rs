//! Mapping between timeline time and source time, including speed ramps and reverse.
use crate::model::Clip;

/// Source frames consumed after `t` clip frames (integral of speed).
pub fn consumed(c: &Clip, t: f64) -> f64 {
    if !c.speed.animated() { return t * c.speed.value.max(0.01); }
    if t <= 0.0 { return t * c.speed.at(0.0).max(0.01); }
    // Trapezoid per frame; speed curves are smooth so this is accurate to well under a frame.
    let n = t.floor() as i64;
    let v = |f: f64| c.speed.at(f).max(0.01);
    let mut s = 0.0;
    let mut a = v(0.0);
    for i in 0..n { let b = v((i + 1) as f64); s += (a + b) * 0.5; a = b; }
    let r = t - n as f64;
    s + r * (a + v(t)) * 0.5
}
/// Source position (sequence-rate frames, fractional) shown at clip frame `t`.
pub fn source_pos(c: &Clip, t: f64) -> f64 {
    let p = consumed(c, t);
    if c.reverse { (c.source_in as f64 + consumed(c, c.duration as f64) - 1.0 - p).max(0.0) } else { (c.source_in as f64 + p).max(0.0) }
}
/// Source frames used by the whole clip.
pub fn source_span(c: &Clip) -> i64 { consumed(c, c.duration as f64).round().max(1.0) as i64 }
