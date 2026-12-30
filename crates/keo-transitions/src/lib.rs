//! Transition library. Each transition is a WGSL function `tr(uv, p)` mixing `A(uv)` (outgoing) and `B(uv)` (incoming).
pub mod animation;
mod bold;
mod lively;
mod more;
mod rich;
mod vivid;
mod wild;

use keo_core::{invalid, Result};
use keo_keyframes::Easing;
use parking_lot::RwLock;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};

#[derive(Debug, Clone, Serialize)]
pub struct TransitionDef {
    pub id: String,
    pub name: String,
    pub category: String,
    #[serde(skip)]
    pub code: String,
    /// Whether the direction setting changes the result.
    pub directional: bool,
    pub plugin: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Direction { #[default] Left, Right, Up, Down }
impl Direction {
    pub fn vector(self) -> [f32; 2] {
        match self { Self::Left => [-1.0, 0.0], Self::Right => [1.0, 0.0], Self::Up => [0.0, -1.0], Self::Down => [0.0, 1.0] }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Transition {
    /// Transition id from the transition library.
    pub kind: String,
    /// Length in frames.
    pub duration: i64,
    #[serde(default = "ease")]
    pub easing: Easing,
    #[serde(default)]
    pub direction: Direction,
    /// Strength of the movement or distortion, 0..2.
    #[serde(default = "one")]
    pub intensity: f64,
    #[serde(default = "yes")]
    pub motion_blur: bool,
}
fn ease() -> Easing { Easing::EaseInOut }
fn one() -> f64 { 1.0 }
fn yes() -> bool { true }
impl Transition {
    pub fn new(kind: &str, duration: i64) -> Self {
        Self { kind: kind.into(), duration, easing: ease(), direction: Direction::Left, intensity: 1.0, motion_blur: true }
    }
    pub fn validate(&self) -> Result<()> {
        if get(&self.kind).is_none() {
            return invalid(format!("Unknown transition \"{}\". Available: {}", self.kind, all().iter().map(|t| t.id.clone()).collect::<Vec<_>>().join(", ")));
        }
        if self.duration < 1 { return invalid("Transition duration must be at least 1 frame"); }
        Ok(())
    }
}

fn registry() -> &'static RwLock<Vec<Arc<TransitionDef>>> {
    static R: OnceLock<RwLock<Vec<Arc<TransitionDef>>>> = OnceLock::new();
    R.get_or_init(|| RwLock::new(library().into_iter().chain(more::all()).chain(bold::all()).chain(lively::all()).chain(vivid::all()).chain(rich::all()).chain(wild::all()).map(Arc::new).collect()))
}
/// The ones the newest version brought, shown together under "New".
pub fn is_new(id: &str) -> bool {
    static N: OnceLock<std::collections::HashSet<String>> = OnceLock::new();
    N.get_or_init(|| wild::all().into_iter().map(|t| t.id).collect()).contains(id)
}
pub fn all() -> Vec<Arc<TransitionDef>> { registry().read().clone() }
pub fn get(id: &str) -> Option<Arc<TransitionDef>> { registry().read().iter().find(|e| e.id == id).cloned() }
pub fn register(def: TransitionDef) -> Result<()> {
    let mut r = registry().write();
    if r.iter().any(|e| e.id == def.id && e.plugin.is_none()) { return invalid(format!("\"{}\" is a built-in transition id", def.id)); }
    r.retain(|e| e.id != def.id);
    r.push(Arc::new(def));
    Ok(())
}
pub fn unregister_plugin(plugin: &str) { registry().write().retain(|e| e.plugin.as_deref() != Some(plugin)); }

/// Helpers available to `tr`: A(uv), B(uv) clamp to transparent outside; AM/BM mirror at the edges;
/// `u.dir` direction, `u.k` intensity, `u.mb` motion blur 0/1, `u.res`, `u.time`, `hash`, `noise`, `luma`.
fn library() -> Vec<TransitionDef> {
    let t = |id: &str, name: &str, category: &str, directional: bool, code: &str| TransitionDef { id: id.into(), name: name.into(), category: category.into(), code: code.into(), directional, plugin: None };
    vec![
        t("cross_dissolve", "Cross Dissolve", "Basic", false, "fn tr(uv: vec2f, p: f32) -> vec4f { return mix(A(uv), B(uv), p); }"),
        t("fade_black", "Fade to Black", "Basic", false, "fn tr(uv: vec2f, p: f32) -> vec4f { if (p < 0.5) { let a = A(uv); return vec4f(a.rgb * (1.0 - p * 2.0), a.a); } let b = B(uv); return vec4f(b.rgb * (p * 2.0 - 1.0), b.a); }"),
        t("fade_white", "Fade to White", "Basic", false, "fn tr(uv: vec2f, p: f32) -> vec4f { if (p < 0.5) { let a = A(uv); return vec4f(mix(a.rgb, vec3f(a.a), p * 2.0), a.a); } let b = B(uv); return vec4f(mix(vec3f(b.a), b.rgb, p * 2.0 - 1.0), b.a); }"),
        t("wipe", "Wipe", "Basic", true, "fn tr(uv: vec2f, p: f32) -> vec4f { let d = dot(uv - 0.5, -u.dir) + 0.5; let k = smoothstep(p * 1.04 - 0.04, p * 1.04, 1.0 - (1.0 - d)); return mix(B(uv), A(uv), k); }"),
        t("circle_reveal", "Circle Reveal", "Basic", false, "fn tr(uv: vec2f, p: f32) -> vec4f { let asp = vec2f(u.res.x / u.res.y, 1.0); let r = length((uv - 0.5) * asp); let m = length(asp * 0.5) * 1.05; return mix(B(uv), A(uv), smoothstep(p * m - 0.012, p * m + 0.004, r)); }"),
        t("slide", "Slide", "Slide", true, "fn tr(uv: vec2f, p: f32) -> vec4f { let q = uv - u.dir * (p - 1.0); let b = B(q); let i = step(0.0, min(min(q.x, q.y), min(1.0 - q.x, 1.0 - q.y))); let a = A(uv); return mix(a * (1.0 - 0.35 * p * vec4f(1.0, 1.0, 1.0, 0.0)), b, i); }"),
        t("push", "Push", "Slide", true, "fn tr(uv: vec2f, p: f32) -> vec4f { let n = select(1, 16, u.mb > 0.5); let bl = sin(p * 3.14159) * 0.06 * u.k; var c = vec4f(0.0); for (var i = 0; i < n; i++) { let o = p + bl * (f32(i) / f32(n) - 0.5); let q = uv - u.dir * o; c += A(q) + B(q + u.dir); } return c / f32(n); }"),
        t("whip_pan", "Whip Pan", "Camera", true, "fn tr(uv: vec2f, p: f32) -> vec4f { let trv = 2.0; let v = sin(p * 3.14159); var c = vec4f(0.0); let n = select(1, 32, u.mb > 0.5); for (var i = 0; i < n; i++) { let o = p * trv + v * 0.4 * u.k * (f32(i) / 32.0 - 0.5); let a = AM(uv - u.dir * o); let b = BM(uv - u.dir * (o - trv)); c += mix(a, b, smoothstep(0.42, 0.58, p)); } return c / f32(n); }"),
        t("zoom_in", "Zoom In", "Zoom", false, "fn tr(uv: vec2f, p: f32) -> vec4f { let v = sin(p * 3.14159) * 0.22 * u.k * u.mb; var c = vec4f(0.0); for (var i = 0; i < 24; i++) { let s = v * (f32(i) / 24.0); let a = AM(0.5 + (uv - 0.5) / (1.0 + p * 2.2 * u.k) * (1.0 - s)); let b = BM(0.5 + (uv - 0.5) * (1.0 + (1.0 - p) * 0.9 * u.k) * (1.0 - s)); c += mix(a, b, smoothstep(0.35, 0.65, p)); } return c / 24.0; }"),
        t("zoom_out", "Zoom Out", "Zoom", false, "fn tr(uv: vec2f, p: f32) -> vec4f { let v = sin(p * 3.14159) * 0.22 * u.k * u.mb; var c = vec4f(0.0); for (var i = 0; i < 24; i++) { let s = v * (f32(i) / 24.0); let a = AM(0.5 + (uv - 0.5) * (1.0 + p * 0.9 * u.k) * (1.0 - s)); let b = BM(0.5 + (uv - 0.5) / (1.0 + (1.0 - p) * 2.2 * u.k) * (1.0 - s)); c += mix(a, b, smoothstep(0.35, 0.65, p)); } return c / 24.0; }"),
        t("spin", "Spin", "Camera", true, "fn rot(uv: vec2f, a: f32, z: f32) -> vec2f { let asp = vec2f(u.res.x / u.res.y, 1.0); let d = (uv - 0.5) * asp / z; return vec2f(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a)) / asp + 0.5; }\nfn tr(uv: vec2f, p: f32) -> vec4f { let sg = select(1.0, -1.0, u.dir.x + u.dir.y > 0.0); let v = sin(p * 3.14159); var c = vec4f(0.0); let n = select(1, 24, u.mb > 0.5); for (var i = 0; i < n; i++) { let b = v * 0.35 * (f32(i) / 24.0 - 0.5); let z = 1.0 + v * 0.4; let a = AM(rot(uv, sg * (p * 3.14159 * u.k + b), z)); let d = BM(rot(uv, sg * ((p - 1.0) * 3.14159 * u.k + b), z)); c += mix(a, d, smoothstep(0.42, 0.58, p)); } return c / f32(n); }"),
        t("camera_roll", "Camera Roll", "Camera", true, "fn tr(uv: vec2f, p: f32) -> vec4f { let k = u.k * 0.12 * sin(p * 3.14159); let y = uv.y - 0.5; let d = u.dir * p * 1.5; let q = uv + vec2f(y * k * 3.0, (uv.x - 0.5) * k); var c = vec4f(0.0); for (var i = 0; i < 20; i++) { let o = u.dir * sin(p * 3.14159) * 0.2 * u.mb * (f32(i) / 20.0 - 0.5); c += mix(AM(q - d + o), BM(q - d + u.dir * 1.5 + o), smoothstep(0.4, 0.6, p)); } return c / 20.0; }"),
        t("camera_shake", "Impact Shake", "Camera", false, "fn tr(uv: vec2f, p: f32) -> vec4f { let v = sin(p * 3.14159) * 0.06 * u.k; let o = vec2f(noise(vec2f(p * 24.0, 1.0)) - 0.5, noise(vec2f(p * 24.0, 9.0)) - 0.5) * 2.0 * v; let q = (uv - 0.5) * (1.0 - v) + 0.5 + o; return mix(AM(q), BM(q), step(0.5, p)); }"),
        t("glitch", "Glitch", "Glitch", false, "fn tr(uv: vec2f, p: f32) -> vec4f { let t = floor(p * 14.0); let v = sin(p * 3.14159) * u.k; let row = floor(uv.y * (8.0 + 20.0 * hash(vec2f(t, 2.0)))); let s = (hash(vec2f(row, t)) - 0.5) * 0.3 * v; let q = vec2f(uv.x + s, uv.y); let k = step(hash(vec2f(row, t + 3.0)), p); let e = 0.02 * v; let r = mix(AM(q + vec2f(e, 0.0)), BM(q + vec2f(e, 0.0)), k); let g = mix(AM(q), BM(q), k); let b = mix(AM(q - vec2f(e, 0.0)), BM(q - vec2f(e, 0.0)), k); return vec4f(r.r, g.g, b.b, g.a); }"),
        t("rgb_split", "RGB Split", "Glitch", true, "fn tr(uv: vec2f, p: f32) -> vec4f { let d = u.dir * sin(p * 3.14159) * 0.09 * u.k; let r = mix(AM(uv + d), BM(uv + d), smoothstep(0.2, 0.6, p)); let g = mix(AM(uv), BM(uv), smoothstep(0.3, 0.7, p)); let b = mix(AM(uv - d), BM(uv - d), smoothstep(0.4, 0.8, p)); return vec4f(r.r, g.g, b.b, g.a); }"),
        t("pixelate", "Pixelate", "Glitch", false, "fn tr(uv: vec2f, p: f32) -> vec4f { let s = 1.0 + floor(sin(p * 3.14159) * 60.0 * u.k); let q = vec2f(s) * (unit()) / u.res; let c = select(uv, (floor(uv / q) + 0.5) * q, s > 1.5); return mix(A(c), B(c), smoothstep(0.35, 0.65, p)); }"),
        t("blur_dissolve", "Blur Dissolve", "Light", false, "fn tr(uv: vec2f, p: f32) -> vec4f { let r = sin(p * 3.14159) * 0.05 * u.k; var c = vec4f(0.0); for (var i = 0; i < 40; i++) { let a = f32(i) * 2.39996; let d = vec2f(cos(a), sin(a) * u.res.x / u.res.y) * sqrt(f32(i) / 40.0) * r; c += mix(AM(uv + d), BM(uv + d), p); } return c / 40.0; }"),
        t("flash", "Flash", "Light", false, "fn tr(uv: vec2f, p: f32) -> vec4f { let c = mix(A(uv), B(uv), smoothstep(0.35, 0.5, p)); let f = pow(max(1.0 - abs(p - 0.42) * 2.4, 0.0), 2.0) * u.k; return vec4f(min(c.rgb + f * c.a, vec3f(c.a)), c.a); }"),
        t("light_leak", "Light Leak", "Light", false, "fn tr(uv: vec2f, p: f32) -> vec4f { let c = mix(A(uv), B(uv), smoothstep(0.3, 0.7, p)); let x = p * 1.8 - 0.4; let g = exp(-pow((uv.x + (uv.y - 0.5) * 0.35 - x) * 3.0, 2.0)) * sin(p * 3.14159) * u.k; let h = vec3f(1.0, 0.55, 0.18) * g + vec3f(1.0, 0.25, 0.35) * g * g * 0.6; return vec4f(1.0 - (1.0 - min(c.rgb, vec3f(1.0))) * (1.0 - min(h, vec3f(1.0)) * c.a), c.a); }"),
        t("film_burn", "Film Burn", "Light", false, "fn tr(uv: vec2f, p: f32) -> vec4f { let n = noise(uv * vec2f(5.0, 4.0) + 3.0) * 0.6 + noise(uv * 14.0) * 0.4; let e = p * 1.5 - 0.25; let k = smoothstep(e - 0.05, e + 0.02, n); let c = mix(B(uv), A(uv), k); let g = exp(-pow((n - e) * 9.0, 2.0)) * smoothstep(0.0, 0.1, p) * smoothstep(1.0, 0.9, p) * u.k; return vec4f(min(c.rgb + vec3f(1.6, 0.7, 0.2) * g * c.a, vec3f(c.a)), c.a); }"),
        t("luma_fade", "Luma Fade", "Light", false, "fn tr(uv: vec2f, p: f32) -> vec4f { let a = A(uv); let l = luma(a.rgb); let k = smoothstep(p * 1.3 - 0.3, p * 1.3, l); return mix(B(uv), a, k); }"),
        t("stretch", "Stretch", "Distort", true, "fn tr(uv: vec2f, p: f32) -> vec4f { let v = sin(p * 3.14159) * u.k; let d = u.dir; let ax = dot(uv - 0.5, d); let q = uv + d * (-p * 1.2 - ax * v * 0.7); let r = uv + d * ((1.0 - p) * 1.2 - ax * v * 0.7); return mix(AM(q), BM(r), smoothstep(0.4, 0.6, p)); }"),
        t("ripple", "Ripple", "Distort", false, "fn tr(uv: vec2f, p: f32) -> vec4f { let d = uv - 0.5; let r = length(d); let o = normalize(d + 1e-5) * sin(r * 40.0 - p * 18.0) * 0.03 * sin(p * 3.14159) * u.k; return mix(AM(uv + o), BM(uv + o), smoothstep(0.3, 0.7, p)); }"),
        t("swirl", "Swirl", "Distort", false, "fn sw(uv: vec2f, k: f32) -> vec2f { let d = uv - 0.5; let a = k * 5.0 * max(0.0, 0.75 - length(d)); return vec2f(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a)) + 0.5; }\nfn tr(uv: vec2f, p: f32) -> vec4f { return mix(AM(sw(uv, p * u.k)), BM(sw(uv, (p - 1.0) * u.k)), smoothstep(0.35, 0.65, p)); }"),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn unique_and_valid() {
        let a = super::all();
        assert!(a.len() >= 20);
        let mut ids: Vec<_> = a.iter().map(|t| t.id.clone()).collect();
        ids.sort(); ids.dedup();
        assert_eq!(ids.len(), a.len());
        assert!(super::Transition::new("nope", 5).validate().is_err());
        assert!(super::Transition::new("whip_pan", 0).validate().is_err());
    }
}
