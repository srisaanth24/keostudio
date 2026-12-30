//! Clip animations: how a clip arrives (In), leaves (Out) or keeps moving (Combo).
//! Each one is a movement, a WGSL function `an(uv, q)` run on the placed clip, or both.
use keo_core::{invalid, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Slot { In, Out, Combo }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Animation {
    /// Animation id from the animation library.
    pub kind: String,
    /// Frames. For "combo" this is the length of one cycle, which repeats for the whole clip.
    pub duration: i64,
    /// Strength, 0..2.
    #[serde(default = "one")]
    pub intensity: f64,
    /// Frames of a combo cycle already played before the clip starts, so a cut does not restart it.
    #[serde(default, skip_serializing_if = "zero")]
    pub offset: i64,
}
fn one() -> f64 { 1.0 }
fn zero(v: &i64) -> bool { *v == 0 }
impl Animation {
    pub fn new(kind: &str, duration: i64) -> Self { Self { kind: kind.into(), duration, intensity: 1.0, offset: 0 } }
    pub fn validate(&self, slot: Slot) -> Result<()> {
        if get(slot, &self.kind).is_none() {
            return invalid(format!("Unknown animation \"{}\". Available: {}", self.kind, all().iter().filter(|a| a.fits(slot)).map(|a| a.id).collect::<Vec<_>>().join(", ")));
        }
        if self.duration < 1 { return invalid("An animation must last at least 1 frame"); }
        if !(0.0..=2.0).contains(&self.intensity) { return invalid("Animation intensity must be between 0 and 2"); }
        Ok(())
    }
}

/// How far a clip is from where it normally sits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// Distance off the screen: 1 is just out of sight.
    pub away: [f64; 2],
    /// Movement as a share of the picture's shorter side.
    pub shift: [f64; 2],
    pub scale: [f64; 2],
    /// Degrees.
    pub rotation: f64,
    pub opacity: f64,
    /// Pixels at 1080p.
    pub blur: f64,
}
pub const REST: Motion = Motion { away: [0.0; 2], shift: [0.0; 2], scale: [1.0; 2], rotation: 0.0, opacity: 1.0, blur: 0.0 };
impl Motion {
    pub fn and(self, o: Self) -> Self {
        let add = |a: [f64; 2], b: [f64; 2]| [a[0] + b[0], a[1] + b[1]];
        Self { away: add(self.away, o.away), shift: add(self.shift, o.shift), scale: [self.scale[0] * o.scale[0], self.scale[1] * o.scale[1]], rotation: self.rotation + o.rotation, opacity: self.opacity * o.opacity, blur: self.blur.max(o.blur) }
    }
}
/// For In and Out: `x` runs from 1 (hidden) to 0 (in place), `h` is the same after easing and `s` is 1 on the way in, -1 on the way out.
/// For Combo: `x` is the position in the cycle, 0..1. `k` is the intensity.
#[derive(Clone, Copy)]
pub struct Step { pub x: f64, pub h: f64, pub s: f64, pub k: f64 }
type Move = fn(Step) -> Motion;

#[derive(Clone, Copy, Serialize)]
pub struct AnimationDef {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    /// True for animations that repeat through the clip, false for In and Out.
    pub combo: bool,
    /// Length used when it is first added.
    pub seconds: f64,
    /// Whether intensity changes the result.
    pub adjustable: bool,
    #[serde(skip)] pub motion: Move,
    #[serde(skip)] pub code: &'static str,
    /// Shutter blur while it moves, 0..1.
    #[serde(skip)] pub shutter: f64,
}
impl AnimationDef { pub fn fits(&self, s: Slot) -> bool { self.combo == (s == Slot::Combo) } }

/// Everything the renderer needs for one animation at one moment.
#[derive(Clone, Copy)]
pub struct Active { pub def: &'static AnimationDef, pub step: Step }
/// The animation at a clip-relative frame, or nothing when the clip is at rest.
pub fn active(a: &Animation, slot: Slot, local: f64, length: i64) -> Option<Active> {
    let def = get(slot, &a.kind)?;
    let d = a.duration.max(1) as f64;
    let k = a.intensity.clamp(0.0, 2.0);
    let step = match slot {
        Slot::Combo => { let x = ((local + a.offset as f64) / d).rem_euclid(1.0); Step { x, h: 0.0, s: 1.0, k } }
        _ => {
            let x = if slot == Slot::In { 1.0 - (local + 1.0) / (d + 1.0) } else { 1.0 - (length as f64 - local) / (d + 1.0) }.min(1.0);
            if x <= 1e-9 { return None; }
            Step { x, h: x * x * x, s: if slot == Slot::In { 1.0 } else { -1.0 }, k }
        }
    };
    Some(Active { def, step })
}

fn back(x: f64, k: f64) -> f64 { let (s, u) = (1.9 * k, -x); 1.0 + (s + 1.0) * u * u * u + s * u * u }
fn bounce(x: f64) -> f64 {
    let p = 1.0 - x;
    let (n, d) = (7.5625, 2.75);
    1.0 - if p < 1.0 / d { n * p * p } else if p < 2.0 / d { let q = p - 1.5 / d; n * q * q + 0.75 } else if p < 2.5 / d { let q = p - 2.25 / d; n * q * q + 0.9375 } else { let q = p - 2.625 / d; n * q * q + 0.984375 }
}
/// Decaying swing: 1 at the hidden end, 0 at rest.
fn spring(x: f64) -> f64 { let p = 1.0 - x; x * (-5.0 * p).exp() * (p * 17.0).cos() }
fn quick(x: f64, by: f64) -> f64 { ((1.0 - x) * by).clamp(0.0, 1.0) }
fn thump(x: f64) -> f64 { let b = |t: f64| if t < 0.0 { 0.0 } else { (t * 26.0).min(1.0) * (-t * 11.0).exp() * 1.4 }; b(x) + 0.6 * b(x - 0.24) }
/// Unsteady hand movement that repeats every cycle.
fn hand(x: f64, a: f64, b: f64) -> f64 { let w = x * TAU; 0.5 * (w * a).sin() + 0.3 * (w * b + 1.3).sin() + 0.2 * (w * (a + b) + 4.1).sin() }
fn still(_: Step) -> Motion { REST }

/// Helpers for `an`: P(0..3) centre and size of the clip on screen, P(4) 1 in / -1 out, P(5) uneased position, `u.k` intensity.
/// `q` is 0 hidden to 1 in place, or the position in the cycle for combos.
pub const HELPERS: &str = r#"
fn mid() -> vec2f { return vec2f(P(0), P(1)); }
fn size() -> vec2f { return vec2f(P(2), P(3)); }
fn own(uv: vec2f) -> vec2f { return (uv - mid()) / size() + 0.5; }
fn edge(t: f32, q: f32, soft: f32) -> f32 { let e = select(1.0 - q, q, P(4) > 0.0) * (1.0 + soft); let k = smoothstep(e - soft, e, t); return select(k, 1.0 - k, P(4) > 0.0); }
fn turn(uv: vec2f, pivot: vec2f, ax: f32, ay: f32) -> vec4f {
  let d = (uv - pivot) * u.res; let f = 1.7 * min(u.res.x, u.res.y); var o = vec2f(0.0);
  if (abs(ax) > abs(ay)) { let c = cos(ax) * f - d.y * sin(ax); if (c * cos(ax) <= 0.0) { return vec4f(0.0); } let y = d.y * f / c; let z = f + y * sin(ax); if (z <= 0.0) { return vec4f(0.0); } o = vec2f(d.x * z / f, y); }
  else { let c = cos(ay) * f - d.x * sin(ay); if (c * cos(ay) <= 0.0) { return vec4f(0.0); } let x = d.x * f / c; let z = f + x * sin(ay); if (z <= 0.0) { return vec4f(0.0); } o = vec2f(x, d.y * z / f); }
  return A(o / u.res + pivot);
}
fn split(uv: vec2f, d: vec2f) -> vec4f { let r = A(uv + d); let g = A(uv); let b = A(uv - d); return vec4f(r.r, g.g, b.b, max(g.a, max(r.a, b.a))); }
fn torn(uv: vec2f, t: f32, v: f32) -> vec4f { let row = floor(uv.y * (8.0 + 20.0 * hash(vec2f(t, 2.0)))); let s = (hash(vec2f(row, t)) - 0.5) * 0.34 * v; return split(vec2f(uv.x + s, uv.y), vec2f(0.022 * v, 0.0)); }
fn grain(uv: vec2f, z: f32) -> f32 { let p = uv * u.res / (unit() * z); return noise(p) * 0.6 + noise(p * 2.7 + 9.0) * 0.4; }
"#;
pub const ENTRY: &str = "an(v.uv, u.prog)";

macro_rules! m { ($($k:ident : $v:expr),* $(,)?) => { Motion { $($k: $v,)* ..REST } }; }
const fn d(id: &'static str, name: &'static str, category: &'static str, seconds: f64, adjustable: bool, motion: Move, code: &'static str) -> AnimationDef { AnimationDef { id, name, category, combo: false, seconds, adjustable, motion, code, shutter: 0.0 } }
const fn c(id: &'static str, name: &'static str, category: &'static str, seconds: f64, motion: Move, code: &'static str) -> AnimationDef { AnimationDef { id, name, category, combo: true, seconds, adjustable: true, motion, code, shutter: 0.0 } }
const fn blurred(mut a: AnimationDef, shutter: f64) -> AnimationDef { a.shutter = shutter; a }

static LIBRARY: &[AnimationDef] = &[
    d("fade", "Fade", "Basic", 0.6, false, |t| m!(opacity: 1.0 - t.x), ""),
    d("slide_left", "Slide left", "Basic", 0.6, false, |t| m!(away: [t.h * t.s, 0.0]), ""),
    d("slide_right", "Slide right", "Basic", 0.6, false, |t| m!(away: [-t.h * t.s, 0.0]), ""),
    d("slide_up", "Slide up", "Basic", 0.6, false, |t| m!(away: [0.0, t.h * t.s]), ""),
    d("slide_down", "Slide down", "Basic", 0.6, false, |t| m!(away: [0.0, -t.h * t.s]), ""),
    d("rise", "Rise and fade", "Basic", 0.7, true, |t| m!(shift: [0.0, 0.16 * t.k * t.h * t.s], opacity: quick(t.x, 1.4)), ""),
    d("drop", "Drop and fade", "Basic", 0.7, true, |t| m!(shift: [0.0, -0.16 * t.k * t.h * t.s], opacity: quick(t.x, 1.4)), ""),
    d("corner_left", "From the left corner", "Basic", 0.7, false, |t| m!(away: [-t.h * t.s, t.h * t.s]), ""),
    d("corner_right", "From the right corner", "Basic", 0.7, false, |t| m!(away: [t.h * t.s, t.h * t.s]), ""),
    d("zoom_in", "Zoom in", "Zoom", 0.6, true, |t| { let z = if t.s > 0.0 { 1.0 - 0.5 * t.k.min(1.9) * t.h } else { 1.0 + 0.9 * t.k * t.h }; m!(scale: [z, z], opacity: quick(t.x, 1.8)) }, ""),
    d("zoom_out", "Zoom out", "Zoom", 0.6, true, |t| { let z = if t.s > 0.0 { 1.0 + 0.9 * t.k * t.h } else { 1.0 - 0.5 * t.k.min(1.9) * t.h }; m!(scale: [z, z], opacity: quick(t.x, 1.8)) }, ""),
    d("grow", "Grow", "Zoom", 0.5, false, |t| m!(scale: [1.0 - t.h, 1.0 - t.h]), ""),
    d("slam", "Slam", "Zoom", 0.45, true, |t| { let z = 1.0 + 2.2 * t.k * t.h; m!(scale: [z, z], blur: 26.0 * t.h, opacity: quick(t.x, 2.6)) }, ""),
    d("rush", "Rush", "Zoom", 0.5, true, |t| m!(opacity: quick(t.x, 2.4)), "fn an(uv: vec2f, q: f32) -> vec4f { var c = vec4f(0.0); let j = hash(uv * u.res) - 0.5; for (var i = 0; i < 28; i++) { let z = 1.0 - (1.0 - q) * 0.75 * min(u.k, 1.6) * (f32(i) + j) / 28.0; c += A(mid() + (uv - mid()) * z); } return c / 28.0; }"),
    d("zoom_blur", "Blur zoom", "Zoom", 0.6, true, |t| { let z = 1.0 + 1.2 * t.k * t.h; m!(scale: [z, z], blur: 40.0 * t.k * t.h, opacity: quick(t.x, 1.8)) }, ""),
    d("zoom_turn", "Zoom and turn", "Zoom", 0.7, true, |t| { let z = 1.0 + 1.4 * t.k * t.h; m!(scale: [z, z], rotation: -35.0 * t.k * t.h * t.s, opacity: quick(t.x, 2.0)) }, ""),
    d("pop", "Pop", "Bounce", 0.5, true, |t| { let z = back(t.x, t.k).max(0.0); m!(scale: [z, z]) }, ""),
    d("spring", "Spring", "Bounce", 0.9, true, |t| { let z = 1.0 - 0.75 * t.k.min(1.3) * spring(t.x); m!(scale: [z, z], opacity: quick(t.x, 6.0)) }, ""),
    d("jelly", "Jelly", "Bounce", 0.9, true, |t| { let v = 0.55 * t.k.min(1.7) * spring(t.x); m!(scale: [1.0 + v, 1.0 - v], opacity: quick(t.x, 7.0)) }, ""),
    d("bounce_down", "Bounce down", "Bounce", 0.9, false, |t| m!(away: [0.0, -bounce(t.x) * t.s]), ""),
    d("bounce_up", "Bounce up", "Bounce", 0.9, false, |t| m!(away: [0.0, bounce(t.x) * t.s]), ""),
    d("bounce_left", "Bounce left", "Bounce", 0.9, false, |t| m!(away: [bounce(t.x) * t.s, 0.0]), ""),
    d("bounce_right", "Bounce right", "Bounce", 0.9, false, |t| m!(away: [-bounce(t.x) * t.s, 0.0]), ""),
    d("elastic", "Elastic", "Bounce", 1.0, true, |t| m!(shift: [0.35 * t.k * spring(t.x) * t.s, 0.0], opacity: quick(t.x, 5.0)), ""),
    d("spin_left", "Spin left", "Spin", 0.7, true, |t| m!(rotation: 200.0 * t.k * t.h * t.s, scale: [1.0 - t.h, 1.0 - t.h]), ""),
    d("spin_right", "Spin right", "Spin", 0.7, true, |t| m!(rotation: -200.0 * t.k * t.h * t.s, scale: [1.0 - t.h, 1.0 - t.h]), ""),
    d("roll", "Roll", "Spin", 0.8, true, |t| m!(away: [-t.h * t.s, 0.0], rotation: -220.0 * t.k * t.h * t.s), ""),
    d("kick", "Kick", "Bounce", 0.6, true, |t| m!(shift: [0.0, 0.3 * t.k * spring(t.x) * t.s], scale: [1.0 + 0.35 * t.k * t.h; 2], opacity: quick(t.x, 6.0)), ""),
    d("stamp", "Stamp", "Bounce", 0.55, true, |t| { let z = 1.0 + 1.6 * t.k * t.h; m!(scale: [z, z], rotation: -14.0 * t.k * t.h * t.s, shift: [0.03 * t.k * t.x * (t.x * 60.0).sin(), 0.0], opacity: quick(t.x, 3.0)) }, ""),
    d("paper_drop", "Paper drop", "Spin", 1.1, true, |t| m!(shift: [0.16 * t.k * t.x * (t.x * 9.0).sin() * t.s, -0.75 * t.x * t.x * t.s], rotation: 24.0 * t.k * t.x * (t.x * 9.0).cos(), opacity: quick(t.x, 3.0)), ""),
    d("corkscrew", "Corkscrew", "Spin", 0.9, true, |t| { let z = 1.0 + 1.5 * t.h; m!(rotation: 360.0 * t.k * t.h * t.s, scale: [z, z], blur: 22.0 * t.h, opacity: quick(t.x, 2.4)) }, ""),
    d("sway", "Sway", "Spin", 1.0, true, |t| m!(rotation: 26.0 * t.k * spring(t.x) * t.s, opacity: quick(t.x, 5.0)), ""),
    d("blur", "Blur", "Blur", 0.6, true, |t| m!(blur: 64.0 * t.k * t.x, opacity: quick(t.x, 1.8)), ""),
    blurred(d("whip_left", "Whip left", "Blur", 0.4, false, |t| m!(away: [t.h * t.s, 0.0]), ""), 1.0),
    blurred(d("whip_right", "Whip right", "Blur", 0.4, false, |t| m!(away: [-t.h * t.s, 0.0]), ""), 1.0),
    blurred(d("whip_down", "Whip down", "Blur", 0.4, false, |t| m!(away: [0.0, -t.h * t.s]), ""), 1.0),
    d("defocus", "Defocus", "Blur", 0.9, true, |t| m!(opacity: quick(t.x, 2.2)), "fn an(uv: vec2f, q: f32) -> vec4f { let r = P(5) * P(5) * 60.0 * u.k * unit(); if (r < 0.4) { return A(uv); } var c = vec4f(0.0); var w = 0.0; for (var i = 0; i < 56; i++) { let a = f32(i) * 2.39996; let s = A(uv + vec2f(cos(a), sin(a)) * sqrt((f32(i) + 0.5) / 56.0) * r / u.res); let k = 1.0 + pow(luma(s.rgb), 5.0) * 14.0; c += s * k; w += k; } return c / w; }"),
    d("ghosts", "Ghosts", "Blur", 0.8, true, |t| m!(opacity: quick(t.x, 1.8)), "fn an(uv: vec2f, q: f32) -> vec4f { let k = (1.0 - q) * u.k; var c = A(uv) * 0.4; for (var i = 1; i < 4; i++) { let o = vec2f(0.13, 0.03) * k * f32(i); c += (A(uv + o) + A(uv - o)) * 0.1; } return c; }"),
    d("recoil", "Recoil", "Vibration", 0.6, true, |t| m!(shift: [0.0, 0.14 * t.k * spring(t.x)], rotation: 5.0 * t.k * spring(t.x), scale: [1.0 + 0.3 * t.k * t.x * t.x; 2], opacity: quick(t.x, 6.0)), ""),
    d("jitters", "Jitter", "Vibration", 0.6, true, |t| m!(shift: [0.035 * t.k * t.x * (t.x * 97.0).sin(), 0.035 * t.k * t.x * (t.x * 131.0).cos()], scale: [1.0 + 0.07 * t.k * t.x; 2], opacity: quick(t.x, 5.0)), ""),
    d("shake", "Shake", "Vibration", 0.6, true, |t| m!(shift: [0.09 * t.k * t.x * hand(t.x, 5.0, 8.0), 0.09 * t.k * t.x * hand(t.x, 7.0, 6.0)], scale: [1.0 + 0.14 * t.k * t.x, 1.0 + 0.14 * t.k * t.x], opacity: quick(t.x, 5.0)), ""),
    d("rattle", "Rattle", "Vibration", 0.6, true, |t| m!(rotation: 9.0 * t.k * t.x * (t.x * 34.0).sin(), opacity: quick(t.x, 5.0)), ""),
    d("shake_down", "Up and down shake", "Vibration", 0.6, true, |t| m!(shift: [0.0, 0.12 * t.k * t.x * (t.x * 38.0).sin()], scale: [1.0 + 0.2 * t.k * t.x; 2], opacity: quick(t.x, 5.0)), ""),
    d("shake_side", "Side shake", "Vibration", 0.6, true, |t| m!(shift: [0.1 * t.k * t.x * (t.x * 38.0).sin(), 0.0], scale: [1.0 + 0.2 * t.k * t.x; 2], opacity: quick(t.x, 5.0)), ""),
    d("flash", "Flash", "Light", 0.5, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let c = A(uv) * smoothstep(0.02, 0.4, q); let f = pow(1.0 - q, 1.6) * u.k; return vec4f(min(c.rgb + f * c.a, vec3f(c.a)), c.a); }"),
    d("light_sweep", "Light sweep", "Light", 0.8, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let x = t.x + (t.y - 0.5) * 0.3; let e = q * 1.5 - 0.25; let k = select(smoothstep(1.0 - e - 0.12, 1.0 - e + 0.12, x), 1.0 - smoothstep(e - 0.12, e + 0.12, x), P(4) > 0.0); let c = A(uv) * k; let g = exp(-pow((x - select(1.0 - e, e, P(4) > 0.0)) * 7.0, 2.0)) * u.k; return vec4f(min(c.rgb + vec3f(1.0, 0.9, 0.7) * g * c.a, vec3f(c.a)), c.a); }"),
    d("flicker", "Flicker on", "Light", 0.8, false, |t| m!(opacity: if t.x <= 0.12 { 1.0 } else { let b = (t.x * 23.0).sin() + (t.x * 51.0).sin(); if b > 0.25 { 0.95 - 0.5 * t.x } else { 0.12 * (1.0 - t.x) } }), ""),
    d("glow_in", "Glow", "Light", 0.8, true, |t| m!(opacity: quick(t.x, 1.6)), "fn an(uv: vec2f, q: f32) -> vec4f { let h = (1.0 - q) * u.k; if (h < 0.004) { return A(uv); } let c = A(uv); var b = vec4f(0.0); for (var i = 0; i < 28; i++) { let a = f32(i) * 2.39996; b += A(uv + vec2f(cos(a), sin(a)) * px(80.0 * h) * sqrt((f32(i) + 0.5) / 28.0)); } b = b / 28.0; let k = min(h * 1.6, 1.0); return vec4f(1.0 - (1.0 - c.rgb) * (1.0 - min(b.rgb * k * 1.3, vec3f(1.0))), max(c.a, b.a * k)); }"),
    d("burn", "Burn", "Light", 0.9, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let n = grain(uv, 150.0); let e = 1.0 - q; let k = smoothstep(e * 1.2 - 0.13, e * 1.2 - 0.09, n); let c = A(uv) * k; let g = exp(-pow((n - e * 1.2 + 0.08) * 11.0, 2.0)) * u.k * smoothstep(0.0, 0.12, e); return vec4f(min(c.rgb + vec3f(1.6, 0.65, 0.15) * g * c.a, vec3f(c.a)), c.a); }"),
    d("glitch", "Glitch", "Glitch", 0.5, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = floor(P(5) * 12.0); let row = floor(own(uv).y * 14.0); return torn(uv, t, P(5) * u.k) * step(hash(vec2f(row, t + 3.0)), q * 1.5); }"),
    d("rgb_split", "Colour split", "Glitch", 0.5, true, |t| m!(opacity: quick(t.x, 2.2)), "fn an(uv: vec2f, q: f32) -> vec4f { return split(uv, vec2f(0.16 * (1.0 - q) * u.k, 0.0)); }"),
    d("hologram", "Hologram", "Glitch", 0.8, true, |t| m!(opacity: quick(t.x, 1.7)), "fn an(uv: vec2f, q: f32) -> vec4f { let h = clamp(1.0 - q, 0.0, 1.0); let w = sin(uv.y * 90.0 + P(5) * 60.0) * 0.012 * h * u.k; let c = split(vec2f(uv.x + w, uv.y), vec2f(0.02 * h * u.k, 0.0)); let l = 1.0 - 0.6 * h * step(0.5, fract(uv.y * u.res.y / (unit() * 8.0))); return vec4f(mix(c.rgb, luma(c.rgb) * vec3f(0.35, 0.95, 1.0), h) * l, c.a * l); }"),
    d("pixelate", "Pixels", "Glitch", 0.6, true, |t| m!(opacity: quick(t.x, 3.0)), "fn an(uv: vec2f, q: f32) -> vec4f { let s = 1.0 + floor(P(5) * 90.0 * u.k); if (s < 2.0) { return A(uv); } let z = vec2f(s) * unit() / u.res; return A((floor((uv - mid()) / z) + 0.5) * z + mid()); }"),
    d("screen_on", "Old screen", "Glitch", 0.6, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let p = 1.0 - P(5); let v = max(smoothstep(0.3, 1.0, p), 0.006); let w = smoothstep(0.0, 0.4, p); let t = own(uv); if (abs(t.x - 0.5) > w * 0.5) { return vec4f(0.0); } let c = A(vec2f(uv.x, mid().y + (uv.y - mid().y) / v)); return vec4f(min(c.rgb + (1.0 - p) * u.k * c.a, vec3f(c.a)), c.a); }"),
    d("wipe_left", "Wipe left", "Reveal", 0.7, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { return A(uv) * edge(1.0 - own(uv).x, q, 0.03); }"),
    d("wipe_right", "Wipe right", "Reveal", 0.7, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { return A(uv) * edge(own(uv).x, q, 0.03); }"),
    d("wipe_up", "Wipe up", "Reveal", 0.7, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { return A(uv) * edge(1.0 - own(uv).y, q, 0.03); }"),
    d("wipe_down", "Wipe down", "Reveal", 0.7, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { return A(uv) * edge(own(uv).y, q, 0.03); }"),
    d("circle", "Circle", "Reveal", 0.7, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let r = length((uv - mid()) * u.res); let m = length(size() * u.res) * 0.51 * q; let s = 5.0 * unit(); return A(uv) * (1.0 - smoothstep(m - s, m + 0.01, r)) * step(0.001, q); }"),
    d("doors", "Doors", "Reveal", 0.7, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = abs(own(uv).x - 0.5) * 2.0; return A(uv) * (1.0 - smoothstep(q * 1.02 - 0.02, q * 1.02, t)); }"),
    d("blinds", "Blinds", "Reveal", 0.7, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { return A(uv) * edge(fract(own(uv).y * 9.0), q, 0.05); }"),
    d("clock", "Clock", "Reveal", 0.8, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let d = (uv - mid()) * u.res; let a = fract(atan2(d.x, -d.y) / 6.28318531 + 1.0); return A(uv) * edge(a, q, 0.006); }"),
    d("diagonal", "Diagonal", "Reveal", 0.7, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); return A(uv) * edge((t.x + t.y) * 0.5, q, 0.04); }"),
    d("diamond", "Diamond", "Reveal", 0.7, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = abs(own(uv) - 0.5); let e = q * 1.03; return A(uv) * (1.0 - smoothstep(e - 0.02, e, t.x + t.y)); }"),
    d("star", "Star", "Reveal", 0.8, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let d = (uv - mid()) * u.res / (length(size() * u.res) * 0.5); let a = abs(fract(atan2(d.x, -d.y) / 6.28318 * 5.0 + 0.5) - 0.5) * 2.0; let r = length(d) * (1.0 + 1.1 * a); let e = q * q * 2.2; return A(uv) * (1.0 - smoothstep(e - 0.015, e + 0.0001, r)); }"),
    d("scan", "Line scan", "Reveal", 0.8, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let k = edge(t.y, q, 0.004); let e = select(1.0 - q, q, P(4) > 0.0); let g = exp(-pow((t.y - e) * 90.0, 2.0)) * step(0.001, 1.0 - q) * step(0.001, q); let c = A(uv); return vec4f(min(c.rgb * k + vec3f(0.55, 0.85, 1.0) * g * c.a, vec3f(1.0)), c.a * max(k, g)); }"),
    d("tiles", "Tiles", "Reveal", 0.9, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let n = vec2f(10.0, 6.0); let t = own(uv) * n; let z = floor(t); let w = clamp(q * 2.0 - (z.x + z.y) / 14.0, 0.0, 1.0); let f = abs(fract(t) - 0.5) * 2.0; return A(uv) * step(max(f.x, f.y), w) * step(0.001, w); }"),
    d("ink", "Ink", "Reveal", 1.0, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let r = length(own(uv) - 0.5) * 1.1; let n = grain(uv, 110.0) * 0.45 + r * 0.7; let e = q * 1.35; return A(uv) * (1.0 - smoothstep(e - 0.08, e, n)); }"),
    d("dust", "Dust", "Reveal", 0.9, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let h = 1.0 - q; let z = floor(uv * u.res / (unit() * 5.0)); let n = hash(z); let o = vec2f(hash(z + 7.0) - 0.2, hash(z + 13.0) - 0.75) * h * 0.22 * u.k * P(4); return A(uv + o) * step(n, q * 1.05); }"),
    d("swirl", "Swirl", "3D", 0.8, true, |t| m!(opacity: quick(t.x, 2.0)), "fn an(uv: vec2f, q: f32) -> vec4f { let asp = vec2f(u.res.x / u.res.y, 1.0); let d = (uv - mid()) * asp; let a = (1.0 - q) * 7.0 * u.k * max(0.0, 1.0 - length(d)) * P(4); return A(vec2f(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a)) / asp + mid()); }"),
    d("flip_across", "Flip across", "3D", 0.7, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { return turn(uv, mid(), 0.0, (1.0 - q) * 1.6 * P(4)); }"),
    d("flip_over", "Flip over", "3D", 0.7, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { return turn(uv, mid(), (1.0 - q) * 1.6 * P(4), 0.0); }"),
    d("swing_door", "Swing door", "3D", 0.8, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { return turn(uv, mid() - vec2f(size().x * 0.5, 0.0), 0.0, (1.0 - q) * 1.6); }"),
    d("stand_up", "Stand up", "3D", 0.8, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { return turn(uv, mid() + vec2f(0.0, size().y * 0.5), -(1.0 - q) * 1.6, 0.0); }"),
    d("fly_through", "Fly in", "3D", 0.8, true, |t| m!(opacity: quick(t.x, 2.2)), "fn an(uv: vec2f, q: f32) -> vec4f { let h = (1.0 - q) * P(4); let v = (uv - mid()) / (1.0 + (1.0 - q) * 1.2 * u.k) + mid(); return turn(v, mid(), h * 0.9, 0.0); }"),
    d("snap", "Snap in", "Bounce", 0.45, true, |t| { let z = 1.0 + 0.6 * t.k * spring(t.x); m!(scale: [z, z], rotation: -10.0 * t.k * spring(t.x) * t.s, opacity: quick(t.x, 8.0)) }, ""),
    d("squash", "Drop and squash", "Bounce", 0.9, true, |t| { let v = 0.3 * t.k * (-((t.x - 0.45) * 7.0).powi(2)).exp() * t.x.min(0.2) * 5.0; m!(away: [0.0, -((t.x - 0.5).max(0.0) * 2.0).powi(2) * t.s], scale: [1.0 + v, 1.0 - v]) }, ""),
    d("boomerang", "Boomerang", "Spin", 0.9, true, |t| { let a = t.h * 2.4; m!(away: [-t.h * a.cos() * t.s, -0.5 * t.h * a.sin()], rotation: -300.0 * t.k * t.h * t.s, scale: [1.0 - 0.5 * t.h; 2]) }, ""),
    d("spiral_in", "Spiral", "Spin", 1.0, true, |t| { let a = t.x * TAU * 1.2; m!(shift: [0.45 * t.k * t.h * a.cos(), 0.45 * t.k * t.h * a.sin()], rotation: 260.0 * t.h * t.s, scale: [1.0 - t.h; 2]) }, ""),
    d("lean", "Lean and slide", "Basic", 0.7, true, |t| m!(away: [t.h * t.s, 0.0], rotation: 14.0 * t.k * t.h * t.s), ""),
    d("stretch_in", "Stretch", "Zoom", 0.6, true, |t| m!(scale: [1.0 + 1.8 * t.k * t.h, 1.0 - 0.8 * t.h], opacity: quick(t.x, 2.0)), ""),
    d("neon_on", "Neon outline", "Light", 1.0, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let c = A(uv); let d = px(2.2); let e = length(vec2f(luma(A(uv + vec2f(d.x, 0.0)).rgb) - luma(A(uv - vec2f(d.x, 0.0)).rgb), luma(A(uv + vec2f(0.0, d.y)).rgb) - luma(A(uv - vec2f(0.0, d.y)).rgb))); let g = smoothstep(0.03, 0.22, e) * mix(vec3f(0.2, 0.9, 1.0), vec3f(1.0, 0.25, 0.7), own(uv).x); let on = smoothstep(0.0, 0.3, q); let k = smoothstep(0.45, 1.0, q); return vec4f(mix(g * c.a * min(0.5 + 0.5 * u.k, 1.0), c.rgb, k), c.a) * on; }"),
    d("sparkle_in", "Sparkle", "Light", 0.9, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let z = floor(uv * u.res / (unit() * 26.0)); let h = hash(z); let k = smoothstep(h * 0.75, h * 0.75 + 0.2, q); let f = fract(uv * u.res / (unit() * 26.0)) - 0.5; let s = exp(-abs(f.x * f.y) * 160.0) * exp(-dot(f, f) * 9.0) * step(0.6, hash(z + 4.0)); let b = s * exp(-pow((q - h * 0.75 - 0.1) * 9.0, 2.0)) * u.k * step(0.001, 1.0 - q); let c = A(uv); return vec4f(min(c.rgb * k + vec3f(1.0, 0.95, 0.8) * b * c.a, vec3f(1.0)), c.a * max(k, min(b, 1.0))); }"),
    d("slices", "Slices", "Reveal", 0.8, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let n = floor(own(uv).y * 9.0); let h = clamp(1.0 - q, 0.0, 1.0); let s = select(-1.0, 1.0, n % 2.0 < 0.5) * h * 1.4; let v = uv + vec2f(s * size().x, 0.0); return A(v) * step(0.0, own(v).x) * step(own(v).x, 1.0); }"),
    d("bars_up", "Rising bars", "Reveal", 0.9, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let n = floor(t.x * 12.0) / 12.0; let k = clamp(q * 1.8 - n * 0.8, 0.0, 1.0); let y = pow(1.0 - k, 3.0); let v = vec2f(uv.x, uv.y - y * size().y); return A(v) * step(y, t.y); }"),
    d("honeycomb", "Honeycomb", "Reveal", 0.9, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let s = vec2f(1.0, 1.7320508); let p = (uv - mid()) * u.res / (unit() * 110.0) + 50.0; let a = p - s * floor(p / s) - s * 0.5; let b0 = p - s * 0.5; let b = b0 - s * floor(b0 / s) - s * 0.5; let g = select(b, a, dot(a, a) < dot(b, b)); let e = max(abs(g.x), dot(abs(g), vec2f(0.5, 0.8660254))) * 2.0; let r = length((p - g) - 50.0) / (length(size() * u.res) * 0.5 / (unit() * 110.0)); let k = clamp(q * 2.0 - r * 0.95, 0.0, 1.06); return A(uv) * (1.0 - smoothstep(k * 1.03 - 0.03, k * 1.03 + 0.001, e)); }"),
    d("brush", "Brush strokes", "Reveal", 1.0, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let y = t.y + (noise(vec2f(t.x * 5.0, 3.0)) - 0.5) * 0.06; let n = floor(y * 6.0); let x = mix(t.x, 1.0 - t.x, abs(n) % 2.0); let b = noise(vec2f(x * 4.0 + n * 7.0, y * 120.0)) * 0.12; return A(uv) * edge(clamp((n + x * 0.86 + b) / 7.2, 0.0, 1.0), q, 0.015); }"),
    d("cube_in", "Cube turn", "3D", 0.8, false, |t| m!(away: [0.55 * t.h * t.s, 0.0]), "fn an(uv: vec2f, q: f32) -> vec4f { return turn(uv, mid() - vec2f(size().x * 0.5 * P(4), 0.0), 0.0, -(1.0 - q) * 1.5 * P(4)); }"),
    d("tumble_in", "Tumble", "3D", 0.9, true, |t| m!(away: [0.0, -t.h * t.s], rotation: 24.0 * t.k * t.h * t.s), "fn an(uv: vec2f, q: f32) -> vec4f { return turn(uv, mid(), (1.0 - q) * 1.4 * P(4), 0.0); }"),

    blurred(d("whip_up", "Whip up", "Blur", 0.4, false, |t| m!(away: [0.0, t.h * t.s]), ""), 1.0),
    d("focus_in", "Focus pull", "Blur", 0.8, true, |t| { let z = 1.0 + 0.12 * t.k * t.h; m!(scale: [z, z], blur: 60.0 * t.k * t.h, opacity: quick(t.x, 1.8)) }, ""),
    d("drop_heavy", "Heavy drop", "Bounce", 0.8, true, |t| { let y = if t.x > 0.55 { 1.0 - ((1.0 - t.x) / 0.45).powi(2) } else { 0.12 * (t.x / 0.55 * PI).sin() * (t.x / 0.55) }; let q = 0.1 * t.k * (t.x * 9.0).sin().abs() * (1.0 - t.x) * t.x * 4.0; m!(away: [0.0, -y * t.s], scale: [1.0 + q, 1.0 - q]) }, ""),
    d("swing_in", "Swing on a string", "Spin", 1.0, true, |t| m!(rotation: 38.0 * t.k * t.x * (t.x * 9.0).cos(), shift: [0.0, -0.3 * t.h * t.s], opacity: quick(t.x, 2.5)), ""),
    d("zoom_punch_in", "Double punch in", "Zoom", 0.7, true, |t| { let n = if t.x > 0.66 { 0.34 } else if t.x > 0.33 { 0.16 } else { 0.0 }; let z = 1.0 + n * t.k; m!(scale: [z, z], opacity: quick(t.x, 10.0)) }, ""),
    d("card_flip_in", "Card from the back", "3D", 0.8, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let e = q; let c = turn(uv, mid(), 0.0, (1.0 - e) * 1.56 * P(4)) * smoothstep(0.02, 0.16, q); return vec4f(c.rgb * (0.4 + 0.6 * e), c.a); }"),
    d("fold_up", "Unfold", "3D", 0.9, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let e = q; let p = mid() + vec2f(0.0, size().y * 0.5); let c = turn(uv, p, (1.0 - e) * 1.55, 0.0) * smoothstep(0.02, 0.16, q); return vec4f(c.rgb * (0.45 + 0.55 * e), c.a); }"),
    d("curtain_in", "Curtain", "Reveal", 0.9, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let w = 0.03 * sin(t.y * 9.0 + q * 8.0) * (1.0 - q); return A(uv) * step(abs(t.x - 0.5) + w, select(0.0, 0.54 * q * q * (3.0 - 2.0 * q), q > 0.0) + step(1.0, q)); }"),
    d("heart", "Heart", "Reveal", 0.9, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = (own(uv) - vec2f(0.5, 0.46)) * size() * u.res / min(size().x * u.res.x, size().y * u.res.y); let p = vec2f(t.x, -t.y) / max(q * q * 1.7, 0.0001) * 1.6; let k = dot(p, p) - 1.0; let h = k * k * k - p.x * p.x * p.y * p.y * p.y; return A(uv) * max(step(h, 0.0), step(0.999, q)); }"),
    d("glitch_type", "Broken signal", "Glitch", 0.8, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let v = 1.0 - q; let n = floor(q * 16.0); let i = floor(own(uv) * vec2f(9.0, 14.0)); let h = hash(i + n * 2.3); let o = vec2f((hash(i + n) - 0.5) * 0.4 * v * u.k * step(0.45, h), 0.0); return split(uv + o, vec2f(0.025 * v * u.k, 0.0)) * step(h * 0.9, q * 1.4); }"),
    d("light_edges", "Light edges", "Light", 1.0, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let c = A(uv); let e = min(min(t.x, 1.0 - t.x), min(t.y, 1.0 - t.y)); let k = smoothstep(q * 0.62 + 0.02, q * 0.62 - 0.06, 0.5 - e) ; let g = exp(-abs(0.5 - e - q * 0.6) * 26.0) * (1.0 - q) * u.k; let a = c.a * max(1.0 - smoothstep(q * 0.62, q * 0.62 + 0.04, 0.5 - e), 0.0); let r = max(a, step(1.0, q) * c.a); return vec4f(min(c.rgb * r / max(c.a, 0.001) + vec3f(1.0, 0.85, 0.6) * g * inside(t), vec3f(1.0)), max(r, g * inside(t))); }"),
    d("smoke_in", "Smoke", "Reveal", 1.1, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let n = grain(uv + vec2f(0.0, (1.0 - q) * 0.1), 130.0); let v = (1.0 - q) * u.k; let c = A(uv + (vec2f(n, grain(uv + 3.0, 130.0)) - 0.5) * 0.16 * v); return c * smoothstep(0.0, 0.35, q * 1.4 - n + 0.0 + step(1.0, q)); }"),
    d("trampoline_in", "Trampoline", "Bounce", 1.0, true, |t| m!(shift: [0.0, -0.55 * t.k * bounce(t.x) * t.s], scale: [1.0 - 0.1 * t.k * spring(t.x), 1.0 + 0.2 * t.k * spring(t.x)], opacity: quick(t.x, 5.0)), ""),
    d("yo_yo", "Yo-yo", "Bounce", 1.0, true, |t| { let z = (1.0 - t.h * (1.0 + 0.6 * t.k * (t.x * 14.0).sin())).max(0.02); m!(scale: [z, z], shift: [0.0, -0.3 * t.k * t.h * t.s], opacity: quick(t.x, 4.0)) }, ""),
    d("tilt_land", "Tilt and land", "Spin", 0.8, true, |t| m!(shift: [0.3 * t.k * t.h * t.s, -0.4 * t.k * t.h], rotation: 32.0 * t.k * spring(t.x) * t.s, opacity: quick(t.x, 3.0)), ""),
    blurred(d("whip_corner", "Whip from the corner", "Blur", 0.4, false, |t| m!(away: [t.h * t.s, t.h * t.s]), ""), 1.0),
    d("double_focus", "Double focus", "Blur", 1.0, true, |t| m!(blur: 34.0 * t.k * (t.x * 7.0).sin().abs() * t.x, opacity: quick(t.x, 4.0), scale: [1.0 + 0.1 * t.k * t.x; 2]), ""),
    d("peel_up", "Peeled off", "Reveal", 0.9, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let o = own(uv); let e = (1.0 - q) * 1.25; let y = 1.0 - e; let r = 0.09; if (o.y < y - r) { return A(uv); } let d = (o.y - y) / r; if (d > 0.0) { return vec4f(0.0); } let a = acos(clamp(-d, 0.0, 1.0)); let v = mid() + (vec2f(o.x, y - r + (1.5708 - a) * r) - 0.5) * size(); let c = A(v); return vec4f(c.rgb * (1.0 - 0.45 * smoothstep(-1.0, 0.0, d)), c.a); }"),
    d("photo_develop", "Develop", "Reveal", 1.4, false, |t| m!(opacity: quick(t.x, 3.0)), "fn an(uv: vec2f, q: f32) -> vec4f { let c = A(uv); let l = luma(c.rgb); let k = smoothstep(0.1, 1.0, q + 0.25 * (c.a - l) * q); let s = mix(vec3f(l) * vec3f(1.0, 0.95, 0.84), c.rgb, smoothstep(0.45, 1.0, q)); return vec4f(mix(vec3f(0.82, 0.84, 0.78) * c.a, s, k), c.a); }"),
    d("wave_reveal", "Water wave", "Reveal", 1.0, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let o = own(uv); let k = 1.0 - q; let y = o.y + 0.05 * u.k * sin(o.x * 11.0 + q * 9.0) + 0.02 * sin(o.x * 27.0 - q * 13.0); let v = uv + vec2f(sin(o.y * 24.0 + q * 16.0) * 0.025 * k * u.k * sin(clamp(o.x, 0.0, 1.0) * 3.1416), 0.0); return A(v) * edge(1.0 - y, q, 0.06); }"),
    d("mosaic_grow", "Growing tiles", "Reveal", 1.0, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let o = own(uv); let n = vec2f(9.0 * size().x * u.res.x / max(size().y * u.res.y, 1.0), 9.0); let i = floor(o * n); let f = abs(fract(o * n) - 0.5) * 2.0; let d = length((i + 0.5) / n - 0.5) * 1.1; let k = clamp(q * 2.2 - d * 1.2 - 0.15 * hash(i), 0.0, 1.0); return A(uv) * step(max(f.x, f.y), k * 1.02); }"),
    c("bass", "Bass pump", "Beat", 0.6, |t| { let z = 1.0 + 0.16 * t.k * (-6.0 * t.x).exp() * (1.0 + 0.4 * (t.x * 50.0).cos()); m!(scale: [z, z], shift: [0.0, 0.012 * t.k * (-6.0 * t.x).exp() * (t.x * 70.0).sin()]) }, ""),
    c("step_beat", "Side step", "Beat", 1.0, |t| { let s = if t.x < 0.5 { 1.0 } else { -1.0 }; let v = s * (1.0 - (-9.0 * ((t.x * 2.0) % 1.0)).exp()); m!(shift: [0.04 * t.k * v, 0.0], rotation: 2.4 * t.k * v, scale: [1.0 + 0.12 * t.k; 2]) }, ""),
    c("camera_walk", "Walking camera", "Gentle", 2.0, |t| m!(shift: [0.012 * t.k * (t.x * TAU).sin(), 0.016 * t.k * (t.x * TAU * 2.0).cos()], rotation: 0.7 * t.k * (t.x * TAU).sin(), scale: [1.0 + 0.05 * t.k; 2]), ""),
    c("hover_3d", "Hover in 3D", "3D", 4.0, |t| m!(shift: [0.0, 0.02 * t.k * (t.x * TAU).sin()]), "fn an(uv: vec2f, q: f32) -> vec4f { let a = q * 12.5663706; let v = sin(a) * 0.3 * u.k; return select(turn(uv, mid(), v, 0.0), turn(uv, mid(), 0.0, v), q < 0.5); }"),
    c("shadow_loop", "Pulse of light", "Glitch", 1.2, still, "fn an(uv: vec2f, q: f32) -> vec4f { let c = A(uv); let t = own(uv) - 0.5; let r = length(t); let g = exp(-pow((r - q * 0.9) * 9.0, 2.0)) * (1.0 - q) * 0.8 * u.k; return vec4f(min(c.rgb + g * c.a, vec3f(c.a)), c.a); }"),
    c("pulse", "Heartbeat", "Beat", 1.0, |t| { let z = 1.0 + 0.12 * t.k * thump(t.x); m!(scale: [z, z]) }, ""),
    c("punch", "Punch", "Beat", 0.5, |t| { let z = 1.0 + 0.24 * t.k * (-7.0 * t.x).exp(); m!(scale: [z, z]) }, ""),
    c("hop", "Hop", "Beat", 0.8, |t| { let v = (t.x * TAU / 2.0).sin().abs(); m!(shift: [0.0, 0.05 * t.k * (1.0 - 2.0 * v)], scale: [1.0 + 0.11 * t.k; 2]) }, ""),
    c("rock", "Rock", "Beat", 1.0, |t| { let e = if t.x < 0.5 { 1.0 } else { -1.0 } * (-5.0 * ((t.x * 2.0) % 1.0)).exp(); m!(rotation: 5.0 * t.k * e, scale: [1.0 + 0.16 * t.k * e.abs(); 2]) }, ""),
    c("flash_beat", "Flash", "Beat", 0.5, still, "fn an(uv: vec2f, q: f32) -> vec4f { let c = A(uv); return vec4f(min(c.rgb + 0.7 * u.k * exp(-q * 7.0) * c.a, vec3f(c.a)), c.a); }"),
    c("bounce_loop", "Bounce", "Beat", 0.8, |t| { let v = 4.0 * t.x * (1.0 - t.x); m!(shift: [0.0, -0.09 * t.k * v], scale: [1.0 + 0.06 * t.k * (1.0 - v), 1.0 - 0.06 * t.k * (1.0 - v)]) }, ""),
    c("breathe", "Breathe", "Gentle", 3.0, |t| { let z = 1.0 + 0.05 * t.k * (1.0 - (t.x * TAU).cos()); m!(scale: [z, z]) }, ""),
    c("zoom_loop", "Zoom in and out", "Gentle", 4.0, |t| { let z = 1.0 + 0.17 * t.k * (1.0 - (t.x * TAU).cos()); m!(scale: [z, z]) }, ""),
    c("float", "Float", "Gentle", 3.0, |t| m!(shift: [0.0, 0.03 * t.k * (t.x * TAU).sin()], scale: [1.0 + 0.065 * t.k; 2]), ""),
    c("drift", "Drift", "Gentle", 5.0, |t| m!(shift: [0.035 * t.k * (t.x * TAU).cos(), 0.03 * t.k * (t.x * TAU).sin()], scale: [1.0 + 0.08 * t.k; 2]), ""),
    c("sway_loop", "Sway", "Gentle", 3.0, |t| m!(rotation: 3.5 * t.k * (t.x * TAU).sin(), scale: [1.0 + 0.14 * t.k; 2]), ""),
    c("orbit", "Circle around", "Gentle", 3.0, |t| m!(shift: [0.05 * t.k * (t.x * TAU).cos(), 0.05 * t.k * (t.x * TAU).sin()], scale: [1.0 + 0.12 * t.k; 2], rotation: 2.0 * t.k * (t.x * TAU).sin()), ""),
    c("fade_loop", "Fade in and out", "Gentle", 2.0, |t| m!(opacity: 1.0 - 0.42 * t.k * (1.0 - (t.x * TAU).cos()) / 2.0), ""),
    c("shake_loop", "Shake", "Shake", 1.0, |t| m!(shift: [0.03 * t.k * hand(t.x, 7.0, 11.0), 0.03 * t.k * hand(t.x, 9.0, 8.0)], scale: [1.0 + 0.07 * t.k; 2]), ""),
    c("quake", "Earthquake", "Shake", 0.6, |t| m!(shift: [0.045 * t.k * hand(t.x, 9.0, 13.0), 0.045 * t.k * hand(t.x, 11.0, 7.0)], rotation: 2.4 * t.k * hand(t.x, 8.0, 5.0), scale: [1.0 + 0.13 * t.k; 2]), ""),
    c("rattle_loop", "Rattle", "Shake", 0.5, |t| m!(rotation: 3.2 * t.k * (t.x * TAU * 3.0).sin(), scale: [1.0 + 0.1 * t.k; 2]), ""),
    c("wobble", "Wobble", "Shake", 0.9, |t| { let v = 0.055 * t.k * (t.x * TAU).sin(); m!(scale: [1.0 + 0.055 * t.k + v, 1.0 + 0.055 * t.k - v]) }, ""),
    c("spin_loop", "Spin", "3D", 3.0, |t| m!(rotation: 360.0 * t.x, scale: [1.0 - 0.25 * t.k.min(2.0); 2]), ""),
    c("tilt", "Tilt side to side", "3D", 3.0, still, "fn an(uv: vec2f, q: f32) -> vec4f { return turn(uv, mid(), 0.0, sin(q * 6.28318531) * 0.42 * u.k); }"),
    c("nod", "Tilt up and down", "3D", 3.0, still, "fn an(uv: vec2f, q: f32) -> vec4f { return turn(uv, mid(), sin(q * 6.28318531) * 0.42 * u.k, 0.0); }"),
    c("glitch_loop", "Glitch bursts", "Glitch", 2.0, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = floor(q * 24.0); let v = step(0.62, hash(vec2f(floor(q * 8.0), 5.0))) * u.k * 0.55; if (v <= 0.0) { return A(uv); } return torn(uv, t, v); }"),
    c("split_loop", "Colour pulse", "Glitch", 1.0, still, "fn an(uv: vec2f, q: f32) -> vec4f { return split(uv, vec2f(0.03 * u.k * exp(-5.0 * q), 0.0)); }"),
    c("wave", "Wave", "Glitch", 2.0, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = uv + vec2f(sin(uv.y * 14.0 + q * 6.28318531), cos(uv.x * 11.0 + q * 6.28318531)) * 0.012 * u.k; return A(mid() + (t - mid()) * (1.0 - 0.03 * u.k)); }"),
    c("glow", "Glow", "Glitch", 2.0, still, "fn an(uv: vec2f, q: f32) -> vec4f { let c = A(uv); let g = 0.5 - 0.5 * cos(q * 6.28318531); return vec4f(min(c.rgb * (1.0 + 0.45 * u.k * g), vec3f(c.a)), c.a); }"),
    c("beat_drop", "Beat drop", "Beat", 1.0, |t| { let v = (-6.0 * t.x).exp(); m!(shift: [0.0, 0.05 * t.k * v * (t.x * 40.0).cos()], scale: [1.0 + 0.1 * t.k + 0.14 * t.k * v; 2], blur: 10.0 * t.k * v * v) }, ""),
    c("double_punch", "Double punch", "Beat", 1.0, |t| { let v = (-11.0 * t.x).exp() + if t.x > 0.25 { 0.7 * (-11.0 * (t.x - 0.25)).exp() } else { 0.0 }; m!(scale: [1.0 + 0.22 * t.k * v; 2]) }, ""),
    c("pendulum", "Pendulum", "Gentle", 2.4, |t| { let v = (t.x * TAU).sin(); m!(rotation: 7.0 * t.k * v, shift: [-0.05 * t.k * v, 0.0], scale: [1.0 + 0.26 * t.k; 2]) }, ""),
    c("figure_eight", "Figure of eight", "Gentle", 4.0, |t| m!(shift: [0.05 * t.k * (t.x * TAU).sin(), 0.03 * t.k * (t.x * TAU * 2.0).sin()], scale: [1.0 + 0.12 * t.k; 2]), ""),
    c("jitter", "Stop motion", "Shake", 1.0, |t| { let n = (t.x * 8.0).floor() / 8.0; m!(shift: [0.02 * t.k * hand(n, 3.0, 5.0), 0.02 * t.k * hand(n, 5.0, 2.0)], rotation: 1.8 * t.k * hand(n, 2.0, 7.0), scale: [1.0 + 0.08 * t.k; 2]) }, ""),
    c("coin", "Coin flip", "3D", 2.5, |t| { let z = 1.0 - 0.18 * t.k * (t.x * TAU).sin().abs(); m!(scale: [z, z]) }, "fn an(uv: vec2f, q: f32) -> vec4f { let a = q * 6.28318531; let c = turn(uv, mid(), 0.0, atan2(sin(a), abs(cos(a)))); return vec4f(c.rgb * (0.72 + 0.28 * abs(cos(a))), c.a); }"),
    c("flicker_loop", "Flicker", "Glitch", 1.2, |t| m!(opacity: 1.0 - 0.4 * t.k * (((t.x * 11.0).floor() * 12.9898).sin() * 43758.5453).rem_euclid(1.0).powi(2)), ""),
    c("shine_loop", "Shine", "Glitch", 2.0, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let c = A(uv); let g = exp(-pow((t.x + (t.y - 0.5) * 0.35 - (q * 2.2 - 0.6)) * 8.0, 2.0)) * 0.6 * u.k; return vec4f(min(c.rgb + g * c.a, vec3f(c.a)), c.a); }"),
    c("micro_jitter", "Micro jitter", "Shake", 1.0, |t| m!(shift: [0.008 * t.k * hand(t.x, 17.0, 23.0), 0.008 * t.k * hand(t.x, 19.0, 29.0)], scale: [1.0 + 0.02 * t.k; 2]), ""),
    c("recoil_beat", "Recoil on the beat", "Beat", 0.6, |t| m!(shift: [0.0, 0.05 * t.k * thump(t.x)], rotation: 1.6 * t.k * thump(t.x), scale: [1.0 + 0.12 * t.k * thump(t.x); 2]), ""),
    c("side_knock", "Side knock", "Shake", 0.9, |t| m!(shift: [0.09 * t.k * (-t.x * 5.0).exp() * (t.x * 4.0 * TAU).sin(), 0.0], scale: [1.0 + 0.07 * t.k; 2]), ""),
    c("drift_zoom", "Drift and zoom", "Gentle", 6.0, |t| m!(shift: [0.04 * t.k * (t.x * TAU).sin(), 0.02 * t.k * (t.x * TAU * 2.0).sin()], scale: [1.0 + 0.1 * t.k * (1.0 - (t.x * TAU).cos()) / 2.0 + 0.04 * t.k; 2]), ""),
    c("focus_breath", "Focus breath", "Gentle", 4.0, |t| m!(blur: 16.0 * t.k * (0.5 - 0.5 * (t.x * TAU).cos()).powi(4), scale: [1.0 + 0.03 * t.k * (0.5 - 0.5 * (t.x * TAU).cos()); 2]), ""),
    c("running", "Running", "Shake", 0.74, |t| m!(shift: [0.02 * t.k * (t.x * TAU).sin(), 0.035 * t.k * (t.x * TAU).cos().abs()], rotation: 1.8 * t.k * (t.x * TAU).sin(), scale: [1.0 + 0.09 * t.k; 2]), ""),
    c("trampoline_loop", "Trampoline", "Beat", 0.8, |t| { let y = 4.0 * t.x * (1.0 - t.x); let q = (-t.x * 12.0).exp() + (-(1.0 - t.x) * 14.0).exp(); m!(shift: [0.0, -0.12 * t.k * y], scale: [1.0 + 0.12 * t.k * q + 0.06, 1.0 - 0.12 * t.k * q + 0.06]) }, ""),
    c("metronome", "Metronome", "Beat", 1.0, |t| { let s = if t.x < 0.5 { 1.0 } else { -1.0 }; let p = (t.x * 2.0).fract(); m!(rotation: 7.0 * t.k * s * (1.0 - 2.0 * (1.0 - p).powi(4)), scale: [1.0 + 0.16 * t.k; 2]) }, ""),
    c("lazy_eight", "Handheld film", "Gentle", 5.0, |t| m!(shift: [0.018 * t.k * hand(t.x, 2.0, 3.0), 0.022 * t.k * hand(t.x, 3.0, 5.0)], rotation: 1.0 * t.k * hand(t.x, 1.0, 4.0), scale: [1.0 + 0.06 * t.k; 2]), ""),
    c("boat_ride", "On a boat", "Gentle", 4.0, |t| m!(shift: [0.0, 0.035 * t.k * (t.x * TAU).sin()], rotation: 3.2 * t.k * (t.x * TAU + 0.9).sin(), scale: [1.0 + 0.12 * t.k; 2]), ""),
    c("three_steps", "Closer in three", "Beat", 2.0, |t| { let n = (t.x * 4.0).floor().min(3.0); let p = (t.x * 4.0).fract(); let z = 1.0 + 0.16 * t.k * (n - 1.0 + (1.0 - (1.0 - p).powi(5))).clamp(0.0, 3.0) * if n == 0.0 { 0.0 } else { 1.0 }; m!(scale: [z, z]) }, ""),
    c("tremor_hits", "Tremor", "Shake", 1.2, |t| { let e = (-t.x * 4.0).exp(); m!(shift: [0.05 * t.k * e * (t.x * 90.0).sin(), 0.05 * t.k * e * (t.x * 113.0).cos()], rotation: 2.4 * t.k * e * (t.x * 71.0).sin(), scale: [1.0 + 0.1 * t.k; 2]) }, ""),
    // Version 0.16
    d("swing_corner", "Hang from a corner", "Bounce", 1.1, true, |t| m!(rotation: 75.0 * t.k * spring(t.x) * t.s, shift: [0.16 * t.k * spring(t.x), 0.1 * t.k * spring(t.x).abs()], opacity: quick(t.x, 7.0)), ""),
    d("yoyo_in", "Yo-yo", "Bounce", 1.1, true, |t| m!(away: [0.0, -t.h], rotation: 300.0 * t.k * t.h, scale: [1.0 - 0.3 * t.h; 2]), ""),
    d("skid_stop", "Skid and stop", "Bounce", 0.8, true, |t| { let q = 1.0 - t.x; let e = (1.0 - (q / 0.55).min(1.0)).powi(2); let r = if q > 0.55 { (-(q - 0.55) * 11.0).exp() * ((q - 0.55) * 34.0).cos() * (1.0 - ((q - 0.55) / 0.45).powi(6)) } else { 1.0 }; m!(away: [-e, 0.0], rotation: 7.0 * t.k * r * t.x.sqrt().min(1.0), scale: [1.0 + 0.1 * t.k * r * t.x.sqrt(), 1.0 - 0.1 * t.k * r * t.x.sqrt()]) }, ""),
    d("balloon_up", "Balloon", "Bounce", 1.4, true, |t| m!(away: [0.0, t.x * t.x], shift: [0.05 * t.k * t.x * (t.x * 9.0).sin(), 0.0], rotation: 7.0 * t.k * t.x * (t.x * 9.0).cos()), ""),
    d("pop_twist", "Pop with a twist", "Bounce", 0.7, true, |t| m!(scale: [back(t.x, 1.0).max(0.001); 2], rotation: -120.0 * t.k * t.h, opacity: quick(t.x, 8.0)), ""),
    d("zoom_overshoot", "Too close, then back", "Zoom", 0.8, true, |t| { let q = 1.0 - t.x; let z = if q < 0.45 { 0.25 + (1.0 + 0.45 * t.k - 0.25) * (1.0 - (1.0 - q / 0.45).powi(3)) } else { 1.0 + 0.45 * t.k * (1.0 - (q - 0.45) / 0.55).powi(3) }; m!(scale: [z; 2], opacity: quick(t.x, 5.0)) }, ""),
    d("zoom_whirl", "Whirl from far away", "Zoom", 1.0, true, |t| m!(scale: [(1.0 - t.h).max(0.001); 2], rotation: 540.0 * t.k * t.h, blur: 14.0 * t.h, opacity: quick(t.x, 6.0)), ""),
    d("zoom_wide_first", "Wide, then tall", "Zoom", 0.8, false, |t| { let q = 1.0 - t.x; let a = 1.0 - (1.0 - (q / 0.5).min(1.0)).powi(3); let b = 1.0 - (1.0 - ((q - 0.42) / 0.58).clamp(0.0, 1.0)).powi(3); m!(scale: [a.max(0.001), (0.015 + 0.985 * b).max(0.001)]) }, ""),
    d("spin_drop", "Spin and drop", "Spin", 0.9, true, |t| m!(away: [0.0, -t.h], rotation: 200.0 * t.k * t.h * t.s), ""),
    d("spin_coin_flat", "Spinning plate", "Spin", 1.2, true, |t| m!(rotation: 720.0 * t.k * t.h, scale: [(1.0 - t.h * 0.75).max(0.001); 2], opacity: quick(t.x, 5.0)), ""),
    d("blur_pull", "Out of the fog", "Blur", 1.2, true, |t| m!(blur: 90.0 * t.k * t.h, opacity: quick(t.x, 1.6), scale: [1.0 + 0.12 * t.h; 2]), ""),
    d("blur_streak_in", "Streak in", "Blur", 0.7, true, |t| m!(opacity: quick(t.x, 5.0)), "fn an(uv: vec2f, q: f32) -> vec4f { let k = pow(1.0 - q, 2.0) * u.k; var c = vec4f(0.0); for (var i = 0; i < 24; i++) { let f = f32(i) / 23.0 - 0.5; c += A(uv + vec2f(f * 0.9 * k + 0.35 * k * P(4), 0.0)); } return c / 24.0; }"),
    d("bubble_soft", "Soft bubble", "Blur", 0.9, true, |t| m!(scale: [1.0 - 0.6 * t.h; 2], blur: 40.0 * t.k * t.h, opacity: quick(t.x, 2.6)), ""),
    d("light_burn_in", "Burn in", "Light", 1.0, true, |t| m!(opacity: quick(t.x, 4.0)), "fn an(uv: vec2f, q: f32) -> vec4f { let c = A(uv); let k = pow(1.0 - q, 1.4) * u.k; let g = c.rgb * (1.0 + 7.0 * k) + vec3f(1.0, 0.55, 0.2) * k * 0.9 * c.a; return vec4f(min(g, vec3f(c.a)), c.a); }"),
    d("light_lamp", "Lamp switches on", "Light", 0.9, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let c = A(uv); let n = step(0.45, noise(vec2f(q * 34.0, 3.0))); let k = select(n * 0.75 * step(0.12, q), 1.0, q > 0.6); return vec4f(c.rgb * mix(0.04, 1.0, k), c.a) * smoothstep(0.0, 0.05, q); }"),
    d("light_rainbow_edge", "Rainbow edge", "Light", 1.0, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let x = t.x + (t.y - 0.5) * 0.25; let e = select(1.0 - q, q, P(4) > 0.0) * 1.5 - 0.25; let c = A(uv); let d = x - e; let s = select(smoothstep(-0.02, 0.02, d), 1.0 - smoothstep(-0.02, 0.02, d), P(4) > 0.0); let h = clamp(abs(fract(vec3f(d * 4.0) + vec3f(0.0, 0.6667, 0.3333)) * 6.0 - 3.0) - 1.0, vec3f(0.0), vec3f(1.0)); let g = exp(-d * d * 90.0) * u.k * step(0.001, 1.0 - q); return vec4f(min(c.rgb * s + h * g * c.a, vec3f(c.a)), c.a * max(s, min(g, 1.0))); }"),
    d("glitch_blocks_in", "Blocks fall into place", "Glitch", 0.9, true, |t| m!(opacity: quick(t.x, 6.0)), "fn an(uv: vec2f, q: f32) -> vec4f { let i = floor(own(uv) * vec2f(9.0, 6.0)); let k = clamp((1.0 - q) * 2.0 - hash(i), 0.0, 1.0) * u.k; let o = vec2f(hash(i + 3.0) - 0.5, hash(i + 8.0) - 0.5) * 0.7 * k; let c = split(uv + o, vec2f(0.02 * k, 0.0)); return c * (1.0 - 0.7 * step(0.6, k)); }"),
    d("glitch_scan_build", "Built line by line", "Glitch", 1.0, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let l = floor(t.y * 60.0) / 60.0; let k = clamp(q * 1.5 - 0.5 * l, 0.0, 1.0); let o = vec2f((hash(vec2f(l * 97.0, 3.0)) - 0.5) * 1.6 * pow(1.0 - k, 3.0) * u.k, 0.0); return split(uv + o, vec2f(0.015 * (1.0 - k) * u.k, 0.0)) * smoothstep(0.0, 0.25, k); }"),
    d("glitch_flash_poses", "Three quick poses", "Glitch", 0.6, true, |t| { let q = 1.0 - t.x; let n = (q * 4.0).floor(); if n >= 3.0 { REST } else { let v = [[-0.28, 0.12, 1.5, 14.0], [0.25, -0.1, 0.7, -9.0], [-0.06, 0.03, 1.18, 4.0]][n as usize]; m!(shift: [v[0] * t.k, v[1] * t.k], scale: [1.0 + (v[2] - 1.0) * t.k.min(1.6); 2], rotation: v[3] * t.k, opacity: if (q * 4.0).fract() < 0.14 { 0.0 } else { 1.0 }) } }, ""),
    d("reveal_blinds_diagonal", "Slanted blinds", "Reveal", 0.9, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let x = (t.x + t.y * 0.6) * 7.0; let w = clamp(q * 1.7 - 0.7 * floor(x) / 11.0, 0.0, 1.0); return A(uv) * step(fract(x), w) * step(0.0001, w); }"),
    d("reveal_circles", "Many circles", "Reveal", 0.9, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let n = vec2f(max(round(9.0 * size().x * u.res.x / (size().y * u.res.y)), 1.0), 9.0); let t = own(uv) * n; let i = floor(t); let w = clamp(q * 1.8 - 0.8 * hash(i), 0.0, 1.0) * 0.75; return A(uv) * smoothstep(w, w - 0.05, length(fract(t) - 0.5)) * step(0.001, w); }"),
    d("reveal_iris_square", "Turning window", "Reveal", 0.9, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let a = (1.0 - q) * 2.4; let d = (own(uv) - 0.5) * vec2f(size().x * u.res.x / (size().y * u.res.y), 1.0); let r = vec2f(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a)); let m = length(vec2f(size().x * u.res.x / (size().y * u.res.y), 1.0)) * 0.72; return A(uv) * smoothstep(0.004, -0.004, max(abs(r.x), abs(r.y)) - m * q); }"),
    d("reveal_paint_drip", "Paint runs down", "Reveal", 1.2, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let h = noise(vec2f(t.x * 11.0, 2.0)) * 0.7 + noise(vec2f(t.x * 37.0, 7.0)) * 0.3; let y = select(1.0 - t.y, t.y, P(4) > 0.0); let e = q * (1.35 + 0.7 * h) - 0.35 * h; return A(uv) * smoothstep(0.006, -0.006, y - e) * step(0.001, q); }"),
    d("reveal_zip", "Unzip", "Reveal", 1.0, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let e = q * 1.7; let w = max(e - t.y, 0.0) * 0.75; let teeth = 0.012 * step(0.5, fract(t.y * 26.0)); return A(uv) * smoothstep(0.004, -0.004, abs(t.x - 0.5) - w - teeth * step(0.001, w)) * step(0.0005, w); }"),
    d("reveal_weave", "Woven strips", "Reveal", 1.0, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let n = vec2f(12.0, 8.0); let i = floor(t * n); let v = (i.x + i.y) % 2.0 < 0.5; let k = select(i.x / n.x, i.y / n.y, v); let x = select(select(t.y, 1.0 - t.y, i.x % 2.0 < 0.5), select(t.x, 1.0 - t.x, i.y % 2.0 < 0.5), v); return A(uv) * smoothstep(0.01, -0.01, x - clamp(q * 1.6 - 0.6 * k, 0.0, 1.0) * 1.03) * step(0.001, q); }"),
    d("reveal_ripple", "Drop of water", "Reveal", 1.1, true, still, "fn an(uv: vec2f, q: f32) -> vec4f { let d = (uv - mid()) * vec2f(u.res.x / u.res.y, 1.0); let r = length(d); let m = length(size() * vec2f(u.res.x / u.res.y, 1.0)) * 0.55; let e = q * m * 1.15; let w = sin((r - e) * 60.0) * exp(-abs(r - e) * 9.0) * (1.0 - q) * 0.05 * u.k; return A(uv + d / max(r, 0.001) * w) * smoothstep(0.02, -0.02, r - e); }"),
    d("page_curl_in", "Folded paper opens", "3D", 1.0, false, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let i = min(floor(t.x * 4.0), 3.0); let w = cos((1.0 - q) * 1.5); let x = (uv.x - mid().x) / max(w, 0.001); let s = own(vec2f(mid().x + x, uv.y)); let j = clamp(floor(s.x * 4.0), 0.0, 3.0); let f = fract(s.x * 4.0) - 0.5; let g = select(f, -f, j % 2.0 < 0.5); let y = (uv.y - mid().y) * (1.0 + g * 0.28 * sin((1.0 - q) * 1.5)) + mid().y; let c = A(vec2f(mid().x + x, y)); return vec4f(c.rgb * (1.0 - (0.35 + 0.5 * g) * (1.0 - q)), c.a) * step(0.0, s.x) * step(s.x, 1.0) * smoothstep(0.0, 0.06, q); }"),
    d("tilt_shuffle", "Dealt card", "3D", 0.9, true, |t| m!(away: [t.h * 0.9, -t.h * 0.7], rotation: 70.0 * t.k * t.h), "fn an(uv: vec2f, q: f32) -> vec4f { return turn(uv, mid(), (1.0 - q) * (1.0 - q) * 1.1 * u.k, 0.0); }"),
    d("swing_gate", "Garden gate", "3D", 1.3, true, |t| m!(opacity: quick(t.x, 9.0)), "fn an(uv: vec2f, q: f32) -> vec4f { let a = 1.5 * exp(-4.5 * q) * cos(q * 11.0) * (1.0 - q * q * q) * min(u.k, 1.0); let c = turn(uv, mid() - vec2f(size().x * 0.5, 0.0), 0.0, a); return vec4f(c.rgb * (1.0 - 0.4 * abs(a)), c.a); }"),
    d("deep_fall", "Falls from the camera", "3D", 0.9, true, |t| m!(scale: [1.0 + 2.6 * t.h; 2], opacity: quick(t.x, 3.5), blur: 12.0 * t.h), "fn an(uv: vec2f, q: f32) -> vec4f { let e = 1.0 - q; return turn(uv, mid(), -0.9 * e * e * u.k, 0.35 * e * e * u.k); }"),
    c("lantern", "Lantern in the wind", "Gentle", 4.0, |t| m!(rotation: 5.0 * t.k * (t.x * TAU).sin() + 1.6 * t.k * (t.x * TAU * 3.0).sin(), shift: [0.02 * t.k * (t.x * TAU).sin(), 0.008 * t.k * (t.x * TAU * 2.0).cos()], scale: [1.0 + 0.08 * t.k; 2]), ""),
    c("hot_air", "Weightless", "Gentle", 7.0, |t| m!(shift: [0.035 * t.k * (t.x * TAU).cos(), 0.045 * t.k * (t.x * TAU).sin()], rotation: 2.5 * t.k * (t.x * TAU * 2.0).sin(), scale: [1.0 + 0.05 * t.k + 0.03 * t.k * (t.x * TAU).sin(); 2]), ""),
    c("slow_lean", "Slow lean", "Gentle", 6.0, |t| m!(rotation: 4.0 * t.k * (t.x * TAU).sin(), scale: [1.0 + 0.12 * t.k + 0.05 * t.k * (t.x * TAU * 2.0).cos(); 2]), ""),
    c("side_to_side", "Side to side", "Gentle", 5.0, |t| m!(shift: [0.07 * t.k * (t.x * TAU).sin(), 0.0], scale: [1.0 + 0.15 * t.k; 2]), ""),
    c("beat_corners", "Corner to corner", "Beat", 2.0, |t| { let n = (t.x * 4.0).floor() as usize % 4; let q = (t.x * 4.0).fract(); let e = 1.0 - (1.0 - q).powi(5); let p = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]; let (a, b) = (p[(n + 3) % 4], p[n]); m!(shift: [0.06 * t.k * (a[0] + (b[0] - a[0]) * e), 0.06 * t.k * (a[1] + (b[1] - a[1]) * e)], scale: [1.0 + 0.2 * t.k; 2]) }, ""),
    c("beat_tilt_punch", "Tilt and punch", "Beat", 1.2, |t| { let s = if t.x < 0.5 { 1.0 } else { -1.0 }; let q = (t.x * 2.0).fract(); let e = (-q * 6.0).exp(); m!(rotation: 6.0 * t.k * s * e, scale: [1.0 + 0.06 * t.k + 0.26 * t.k * e; 2]) }, ""),
    c("beat_squeeze", "Squeeze", "Beat", 0.7, |t| { let e = (-t.x * 6.0).exp() * (t.x * 24.0).cos(); m!(scale: [1.0 + 0.1 * t.k + 0.22 * t.k * e, 1.0 + 0.1 * t.k - 0.2 * t.k * e]) }, ""),
    c("beat_stairs", "Up the stairs", "Beat", 2.0, |t| { let n = (t.x * 4.0).floor(); let q = (t.x * 4.0).fract(); let e = 1.0 - (1.0 - q).powi(6); let y = if n < 3.0 { n + e } else { 3.0 * (1.0 - e) }; m!(shift: [0.0, 0.09 * t.k - 0.06 * t.k * y], scale: [1.0 + 0.22 * t.k; 2]) }, ""),
    c("beat_rgb", "Colour kick", "Beat", 0.6, |t| m!(scale: [1.0 + 0.1 * t.k * thump(t.x); 2]), "fn an(uv: vec2f, q: f32) -> vec4f { let k = exp(-q * 7.0) * u.k; return split(uv, vec2f(0.035, 0.012) * k); }"),
    c("beat_flash_white", "Camera flash", "Beat", 1.0, |t| m!(scale: [1.0 + 0.08 * t.k * (-t.x * 8.0).exp(); 2]), "fn an(uv: vec2f, q: f32) -> vec4f { let c = A(uv); return vec4f(min(c.rgb + exp(-q * 9.0) * 0.8 * u.k * c.a, vec3f(c.a)), c.a); }"),
    c("spin_steps", "Quarter turns", "Spin", 4.0, |t| { let n = (t.x * 4.0).floor(); let q = ((t.x * 4.0).fract() * 2.2).min(1.0); let e = 1.0 - (1.0 - q).powi(4); m!(rotation: 90.0 * (n + e), scale: [1.0 - 0.22 * t.k * ((t.x * 4.0).fract() * PI).sin(); 2]) }, ""),
    c("spin_wobble", "Spinning top", "Spin", 2.0, |t| m!(rotation: 9.0 * t.k * (t.x * TAU).sin(), shift: [0.025 * t.k * (t.x * TAU * 2.0).cos(), 0.012 * t.k * (t.x * TAU * 2.0).sin()], scale: [1.0 + 0.14 * t.k; 2]), ""),
    c("cube_sway", "Showcase turn", "3D", 5.0, still, "fn an(uv: vec2f, q: f32) -> vec4f { let a = sin(q * 6.2831853) * 0.62 * u.k; let c = turn(uv, mid(), 0.0, a); let t = own(uv); let g = exp(-pow((t.x - 0.5 + a * 0.9) * 4.0, 2.0)) * 0.2 * abs(a); return vec4f(min(c.rgb * (1.0 - 0.22 * abs(a)) + g * c.a, vec3f(c.a)), c.a); }"),
    c("float_tilt", "Phone in the air", "3D", 6.0, |t| m!(shift: [0.0, 0.03 * t.k * (t.x * TAU).sin()], rotation: 3.0 * t.k * (t.x * TAU + 1.0).sin()), "fn an(uv: vec2f, q: f32) -> vec4f { return turn(uv, mid(), 0.0, 0.42 * u.k * cos(q * 6.2831853)); }"),
    c("nod_3d", "Bow", "3D", 3.0, still, "fn an(uv: vec2f, q: f32) -> vec4f { let a = pow(0.5 - 0.5 * cos(q * 6.2831853), 2.0) * 0.75 * u.k; let c = turn(uv, mid() + vec2f(0.0, size().y * 0.5), a, 0.0); return vec4f(c.rgb * (1.0 - 0.3 * a), c.a); }"),
    c("glitch_rows_loop", "Slipping rows", "Glitch", 1.5, still, "fn an(uv: vec2f, q: f32) -> vec4f { let n = floor(q * 12.0); let r = floor(own(uv).y * 14.0); let k = step(0.72, hash(vec2f(r, n))) * (hash(vec2f(n, r + 4.0)) - 0.5) * 0.22 * u.k * step(0.35, hash(vec2f(n, 9.0))); return split(uv + vec2f(k, 0.0), vec2f(abs(k) * 0.12, 0.0)); }"),
    c("glitch_hologram_loop", "Weak signal", "Glitch", 2.0, still, "fn an(uv: vec2f, q: f32) -> vec4f { let t = own(uv); let j = step(0.86, hash(vec2f(floor(q * 20.0), 2.0))); let c = split(uv + vec2f(0.03 * j * sin(t.y * 40.0), 0.0) * u.k, vec2f(0.006 + 0.02 * j, 0.0) * u.k); let l = 1.0 - 0.28 * min(u.k, 1.0) * (0.5 + 0.5 * sin(t.y * 260.0)); return vec4f(c.rgb * l * mix(vec3f(1.0), vec3f(0.72, 1.0, 1.08), min(u.k, 1.0)), c.a) * (1.0 - 0.35 * j * min(u.k, 1.0)); }"),
    c("light_breath", "Glow in and out", "Light", 3.0, still, "fn an(uv: vec2f, q: f32) -> vec4f { let c = A(uv); let k = (0.5 - 0.5 * cos(q * 6.2831853)) * u.k; var g = vec4f(0.0); for (var i = 0; i < 20; i++) { let a = f32(i) * 2.39996; g += A(uv + vec2f(cos(a), sin(a) * u.res.x / u.res.y) * 0.03 * sqrt((f32(i) + 0.5) / 20.0)); } g /= 20.0; return vec4f(min(c.rgb + g.rgb * 0.75 * k * (1.0 - 0.4 * luma(c.rgb)) + g.rgb * (1.0 - c.a) * k, vec3f(max(c.a, g.a * min(k, 1.0)))), max(c.a, g.a * min(k, 1.0))); }"),
    c("light_police_loop", "Red and blue", "Light", 1.0, still, "fn an(uv: vec2f, q: f32) -> vec4f { let c = A(uv); let t = own(uv); let a = step(q, 0.5) * step(0.4, fract(q * 6.0)); let b = step(0.5, q) * step(0.4, fract(q * 6.0)); let g = vec3f(1.0, 0.08, 0.1) * a * (1.0 - t.x) + vec3f(0.1, 0.25, 1.0) * b * t.x; return vec4f(min(c.rgb + g * 0.75 * u.k * c.a, vec3f(c.a)), c.a); }"),
    c("shake_impact_loop", "Hit every beat", "Shake", 0.8, |t| { let e = (-t.x * 7.0).exp(); m!(shift: [0.07 * t.k * e * (t.x * 70.0).sin(), 0.05 * t.k * e * (t.x * 83.0).cos()], scale: [1.0 + 0.05 * t.k + 0.18 * t.k * e; 2]) }, ""),
    c("shake_nervous", "Nervous", "Shake", 1.2, |t| { let g = ((t.x * TAU).sin() * 0.5 + 0.5).powi(3); m!(shift: [0.06 * t.k * g * hand(t.x, 23.0, 31.0), 0.06 * t.k * g * hand(t.x, 29.0, 19.0)], rotation: 3.6 * t.k * g * hand(t.x, 13.0, 21.0), scale: [1.0 + 0.12 * t.k; 2]) }, ""),
];
pub fn all() -> &'static [AnimationDef] { LIBRARY }
/// The ones the newest version brought stand at the end, from this one on.
pub fn is_new(id: &str) -> bool { LIBRARY.iter().skip_while(|a| a.id != "swing_corner").any(|a| a.id == id) }
pub fn get(slot: Slot, id: &str) -> Option<&'static AnimationDef> { LIBRARY.iter().find(|a| a.id == id && a.fits(slot)) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_are_unique_and_every_entry_ends_at_rest() {
        let mut ids: Vec<_> = LIBRARY.iter().map(|a| a.id).collect();
        ids.sort(); ids.dedup();
        assert_eq!(ids.len(), LIBRARY.len());
        for a in LIBRARY.iter().filter(|a| !a.combo) {
            for s in [1.0, -1.0] {
                let m = (a.motion)(Step { x: 0.0, h: 0.0, s, k: 1.0 });
                let f = [m.away[0], m.away[1], m.shift[0], m.shift[1], m.scale[0] - 1.0, m.scale[1] - 1.0, m.rotation, m.opacity - 1.0, m.blur];
                assert!(f.iter().all(|v| v.abs() < 1e-6), "{} does not settle: {f:?}", a.id);
            }
            assert!(a.adjustable || a.code.is_empty() || !a.code.contains("u.k"), "{} hides its intensity", a.id);
        }
        for a in LIBRARY.iter().filter(|a| a.combo) {
            for x in 0..50 { let m = (a.motion)(Step { x: x as f64 / 50.0, h: 0.0, s: 1.0, k: 2.0 }); assert!(m.scale[0] > 0.0 && m.scale[1] > 0.0 && m.away == [0.0; 2]); }
        }
    }
    #[test]
    fn timing_and_checks() {
        let a = Animation::new("fade", 10);
        assert!(active(&a, Slot::In, 10.0, 60).is_none() && active(&a, Slot::Out, 49.0, 60).is_none());
        assert!((active(&a, Slot::In, 0.0, 60).unwrap().step.x - active(&a, Slot::Out, 59.0, 60).unwrap().step.x).abs() < 1e-9);
        assert!(a.validate(Slot::Combo).is_err() && a.validate(Slot::Out).is_ok());
        assert!(Animation::new("pulse", 10).validate(Slot::In).is_err());
        assert!(Animation::new("fade", 0).validate(Slot::In).is_err());
        assert!(Animation { intensity: 3.0, ..Animation::new("pop", 10) }.validate(Slot::In).is_err());
        let c = Animation { offset: 5, ..Animation::new("pulse", 20) };
        assert!((active(&c, Slot::Combo, 25.0, 90).unwrap().step.x - 0.5).abs() < 1e-9);
    }
}
