//! Shakes, zooms, lights, weather, retro and split effects, and the one-click filters.
//! `u.time` is seconds since the clip began and `u.prog` runs 0..1 through it, so previews and exports match.
use super::library::{c, e, s, t};
use super::EffectDef;

/// Shared shader helpers, only added to the effects that use them.
pub(super) const MOVE: &str = r#"
fn asp() -> vec2f { return vec2f(u.res.x / u.res.y, 1.0); }
fn turned(uv: vec2f, a: f32, z: f32) -> vec2f { let d = (uv - 0.5) * asp() / z; return vec2f(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a)) / asp() + 0.5; }
fn wob(x: f32, k: f32) -> f32 { return noise(vec2f(x, k)) * 2.0 - 1.0; }
fn lit(c: vec4f, g: vec3f) -> vec4f { return vec4f(c.a - (vec3f(c.a) - min(c.rgb, vec3f(c.a))) * (1.0 - clamp(g, vec3f(0.0), vec3f(1.0))), c.a); }
fn over(c: vec4f, g: vec3f, a: f32) -> vec4f { return vec4f(mix(c.rgb, g * c.a, clamp(a, 0.0, 1.0)), c.a); }
fn hue(h: f32) -> vec3f { return clamp(abs(fract(vec3f(h) + vec3f(0.0, 0.6667, 0.3333)) * 6.0 - 3.0) - 1.0, vec3f(0.0), vec3f(1.0)); }
"#;
pub(super) fn m(id: &str, name: &str, category: &str, about: &str, params: Vec<super::ParamDef>, body: &str) -> EffectDef {
    e(id, name, category, about, params, &[&format!("{MOVE}{body}")])
}

pub fn effects() -> Vec<EffectDef> {
    let amount = |v: f64| s("amount", "Amount", 0.0, 1.0, v, "");
    let speed = |v: f64| s("speed", "Speed", 0.1, 4.0, v, "");
    let bpm = |v: f64| s("bpm", "Tempo", 30.0, 240.0, v, "bpm");
    let size = |v: f64| s("size", "Size", 0.2, 3.0, v, "");
    vec![
        // Shake
        m("impact_shake", "Impact Shake", "Shake", "A hard hit that settles, again and again", vec![amount(0.5), bpm(60.0)],
          "fn fx(uv: vec2f) -> vec4f { let b = u.time * P(1) / 60.0; let k = P(0) * exp(-fract(b) * 5.0); let n = floor(u.time * 40.0); let o = vec2f(hash(vec2f(n, 1.0)) - 0.5, hash(vec2f(n, 7.0)) - 0.5) * 0.13 * k; return tex(turned(uv + o, (hash(vec2f(n, 3.0)) - 0.5) * 0.09 * k, 1.0 + 0.24 * k)); }"),
        m("earthquake", "Earthquake", "Shake", "Constant violent shaking", vec![amount(0.5), speed(1.5)],
          "fn fx(uv: vec2f) -> vec4f { let q = u.time * P(1) * 9.0; let o = vec2f(wob(q, 1.0), wob(q, 5.0)) * 0.05 * P(0); return tex(turned(uv + o, wob(q * 0.7, 9.0) * 0.06 * P(0), 1.0 + 0.2 * P(0))); }"),
        m("shake_vertical", "Vertical Shake", "Shake", "Shakes up and down", vec![amount(0.5), speed(1.5)],
          "fn fx(uv: vec2f) -> vec4f { let y = wob(u.time * P(1) * 9.0, 2.0) * 0.07 * P(0); return tex((uv - 0.5) / (1.0 + 0.16 * P(0)) + 0.5 + vec2f(0.0, y)); }"),
        m("shake_horizontal", "Side Shake", "Shake", "Shakes from side to side", vec![amount(0.5), speed(1.5)],
          "fn fx(uv: vec2f) -> vec4f { let x = wob(u.time * P(1) * 9.0, 4.0) * 0.07 * P(0); return tex((uv - 0.5) / (1.0 + 0.16 * P(0)) + 0.5 + vec2f(x, 0.0)); }"),
        m("shake_zoom", "Zoom Shake", "Shake", "Jolts closer and back", vec![amount(0.5), speed(1.5)],
          "fn fx(uv: vec2f) -> vec4f { let q = u.time * P(1) * 8.0; let z = 1.0 + 0.3 * P(0) * noise(vec2f(q, 3.0)); return tex((uv - 0.5) / z + 0.5 + vec2f(wob(q, 6.0), wob(q, 8.0)) * 0.012 * P(0)); }"),
        m("shake_blur", "Blur Shake", "Motion Shake", "Shaking with streaks, like a real camera", vec![amount(0.5), speed(1.5)],
          "fn fx(uv: vec2f) -> vec4f { let q = u.time * P(1) * 7.0; let o = vec2f(wob(q, 1.0), wob(q, 5.0)) * 0.05 * P(0); let d = vec2f(wob(q + 0.35, 1.0), wob(q + 0.35, 5.0)) * 0.05 * P(0) - o; var r = vec4f(0.0); let v = (uv - 0.5) / (1.0 + 0.22 * P(0)) + 0.5; for (var i = 0; i < 16; i++) { r += tex(v + o + d * (f32(i) / 15.0)); } return r / 16.0; }"),
        m("shake_colour", "Colour Shake", "Shake", "The colours shake apart", vec![amount(0.5), speed(1.5)],
          "fn fx(uv: vec2f) -> vec4f { let q = u.time * P(1) * 8.0; let k = 0.045 * P(0); let v = (uv - 0.5) / (1.0 + 0.14 * P(0)) + 0.5; let r = tex(v + vec2f(wob(q, 1.0), wob(q, 2.0)) * k); let g = tex(v + vec2f(wob(q, 3.0), wob(q, 4.0)) * k * 0.5); let b = tex(v + vec2f(wob(q, 5.0), wob(q, 6.0)) * k); return vec4f(r.r, g.g, b.b, max(g.a, max(r.a, b.a))); }"),
        m("shake_spin", "Spin Shake", "Shake", "Rocks around the middle", vec![amount(0.5), speed(1.2)],
          "fn fx(uv: vec2f) -> vec4f { let a = wob(u.time * P(1) * 7.0, 2.0) * 0.17 * P(0); return tex(turned(uv, a, 1.0 + 0.28 * P(0))); }"),
        // Zoom
        m("slow_push", "Slow Push In", "Zoom", "Moves closer through the whole clip", vec![s("amount", "Amount", 0.0, 1.0, 0.25, ""), t("reverse", "Pull Out", false)],
          "fn fx(uv: vec2f) -> vec4f { let q = select(u.prog, 1.0 - u.prog, P(1) > 0.5); return tex((uv - 0.5) / (1.0 + P(0) * q) + 0.5); }"),
        m("crash_zoom", "Crash Zoom", "Zoom", "Fast zoom with streaks on every beat", vec![amount(0.5), bpm(60.0)],
          "fn fx(uv: vec2f) -> vec4f { let b = fract(u.time * P(1) / 60.0); let k = P(0) * exp(-b * 7.0); var r = vec4f(0.0); let j = hash(uv * u.res); for (var i = 0; i < 20; i++) { let z = 1.0 + k * (0.45 + 0.4 * (f32(i) + j) / 20.0); r += tex((uv - 0.5) / z + 0.5); } return r / 20.0; }"),
        m("heartbeat_zoom", "Heartbeat Zoom", "Zoom", "Two quick beats, then rest", vec![amount(0.5), bpm(70.0)],
          "fn th(x: f32) -> f32 { return select(0.0, min(x * 22.0, 1.0) * exp(-x * 10.0), x > 0.0); }\nfn fx(uv: vec2f) -> vec4f { let b = fract(u.time * P(1) / 60.0); let z = 1.0 + 0.55 * P(0) * (th(b) + 0.7 * th(b - 0.22)); return tex((uv - 0.5) / z + 0.5); }"),
        m("wave_zoom", "Breathing Zoom", "Zoom", "Drifts closer and further away", vec![s("amount", "Amount", 0.0, 1.0, 0.3, ""), speed(0.6)],
          "fn fx(uv: vec2f) -> vec4f { return tex((uv - 0.5) / (1.0 + P(0) * 0.5 * (0.5 - 0.5 * cos(u.time * P(1) * 3.14159))) + 0.5); }"),
        m("fisheye", "Fisheye", "Zoom", "Round action-camera view", vec![s("amount", "Amount", 0.0, 1.0, 0.7, ""), t("round", "Black Edge", true)],
          "fn fx(uv: vec2f) -> vec4f { let d = (uv - 0.5) * asp() * 2.0; let r = length(d); let q = d * (1.0 + P(0) * r * r * 0.35) / (1.0 + P(0) * 0.35) ; let c = tex(q / asp() * 0.5 + 0.5); let k = select(1.0, 1.0 - smoothstep(1.42, 1.5, r), P(1) > 0.5); return vec4f(c.rgb * k, c.a); }"),
        m("mirror_zoom", "Echo Zoom", "Zoom", "Copies of the picture inside each other", vec![s("count", "Copies", 2.0, 8.0, 4.0, ""), s("size", "Step", 0.5, 0.95, 0.76, ""), s("spin", "Turn", -45.0, 45.0, 0.0, "°")],
          "fn fx(uv: vec2f) -> vec4f { var r = tex(uv); let n = i32(P(0)); for (var i = 1; i < n; i++) { let z = pow(P(1), f32(i)); let q = turned(uv, radians(P(2)) * f32(i), z); if (inside(q) > 0.5) { let c = tex(q); r = c + r * (1.0 - c.a); } } return r; }"),
        // Light
        m("sparkles", "Sparkles", "Light", "Twinkling stars of light", vec![amount(0.7), size(1.0), c("color", "Color", 0xfff1c4)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); var g = 0.0; for (var l = 0; l < 2; l++) { let n = (6.0 + f32(l) * 4.0) / P(1); let q = uv * asp() * n; let i = floor(q); for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let z = i + vec2f(f32(x), f32(y)); let h = hash(z + f32(l) * 31.0); if (h < 0.55) { continue; } let p = z + vec2f(hash(z + 3.0), hash(z + 11.0)); let d = abs(q - p); let tw = pow(max(sin(u.time * (1.5 + h * 3.0) + h * 40.0), 0.0), 3.0); g += tw * (0.010 / (d.x * d.y * 14.0 + dot(d, d) * 2.0 + 0.012)) * smoothstep(1.0, 0.1, length(d)); } } } return lit(c, col(P(2)) * g * P(0)); }"),
        m("bokeh", "Bokeh Lights", "Light", "Soft floating circles", vec![amount(0.6), size(1.0), c("color", "Color", 0xffc27a)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); var g = vec3f(0.0); for (var i = 0; i < 22; i++) { let f = f32(i); let h = vec2f(hash(vec2f(f, 1.0)), hash(vec2f(f, 2.0))); let p = fract(h + vec2f(0.02, -0.03) * u.time * (0.4 + h.x)) * 1.2 - 0.1; let r = (0.025 + 0.065 * hash(vec2f(f, 3.0))) * P(1); let d = distance(uv * asp(), p * asp()); let k = (1.0 - smoothstep(r * 0.86, r, d)) * (0.45 + 0.55 * smoothstep(r * 0.5, r, d)); g += mix(col(P(2)), hue(h.y), 0.18) * k * (0.35 + 0.35 * sin(u.time + f * 1.7)); } return lit(c, g * P(0)); }"),
        m("disco", "Disco Lights", "Light", "Coloured beams that sweep the room", vec![amount(0.6), speed(1.0)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); var g = vec3f(0.0); for (var i = 0; i < 6; i++) { let f = f32(i); let o = vec2f((f + 0.5) / 6.0, -0.08); let d = (uv - o) * asp(); let a = atan2(d.x, d.y) - sin(u.time * P(1) * (0.8 + f * 0.13) + f * 1.9) * 0.75; g += hue(f / 6.0 + u.time * 0.05) * exp(-a * a * 60.0) * smoothstep(1.4, 0.1, length(d)); } return lit(vec4f(c.rgb * (1.0 - 0.25 * P(0)), c.a), g * P(0) * 1.1); }"),
        m("spotlight", "Spotlight", "Light", "Bright circle, dark everywhere else", vec![s("x", "Position X", 0.0, 1.0, 0.5, ""), s("y", "Position Y", 0.0, 1.0, 0.45, ""), s("size", "Size", 0.05, 1.0, 0.34, ""), s("amount", "Darkness", 0.0, 1.0, 0.8, "")],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let d = distance(uv * asp(), vec2f(P(0), P(1)) * asp()); let k = 1.0 - smoothstep(P(2) * 0.7, P(2) * 1.25, d); return vec4f(min(c.rgb * mix(1.0 - P(3), 1.12, k), vec3f(c.a)), c.a); }"),
        m("flicker", "Light Flicker", "Light", "Like a failing lamp", vec![amount(0.6), speed(1.0)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let n = noise(vec2f(u.time * P(1) * 11.0, 2.0)) * noise(vec2f(u.time * P(1) * 27.0, 8.0)); return vec4f(c.rgb * (1.0 - P(0) * smoothstep(0.12, 0.5, n)), c.a); }"),
        m("lightning", "Lightning", "Light", "Bolts and flashes", vec![amount(0.8), speed(1.0), c("color", "Color", 0xbcd4ff)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let b = u.time * P(1) * 1.2 + 0.2; let n = floor(b); let q = fract(b); let k = exp(-q * 6.0) * (0.6 + 0.4 * step(0.5, fract(q * 13.0))); var x = 0.2 + 0.6 * hash(vec2f(n, 4.0)); var a = 0.5; var f = 3.0; for (var i = 0; i < 5; i++) { x += (noise(vec2f(uv.y * f, n * 7.0 + f32(i) * 3.0)) - 0.5) * a * 0.5; a *= 0.55; f *= 2.1; } let d = abs(uv.x - x) * asp().x; let g = (0.0035 / (d + 0.002) + 0.03 / (d + 0.12)) * smoothstep(1.0, 0.35, uv.y * 0.9); return lit(vec4f(c.rgb * (1.0 - 0.25 * P(0)), c.a), col(P(2)) * (g + 0.22) * k * P(0)); }"),
        m("rainbow_light", "Rainbow Light", "Light", "Prism colours drifting across", vec![amount(0.5), speed(0.6)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let x = uv.x + uv.y * 0.6 + 0.12 * sin(uv.y * 5.0 + u.time * P(1)); let g = exp(-pow((fract(x * 0.6 - u.time * P(1) * 0.15) - 0.5) * 4.2, 2.0)); return lit(c, hue(x * 1.3 - u.time * P(1) * 0.12) * g * P(0) * 0.85); }"),
        m("light_scan", "Light Sweep", "Light", "A bar of light passes over", vec![amount(0.7), speed(0.8), c("color", "Color", 0xffffff)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let x = fract(u.time * P(1) * 0.5) * 1.9 - 0.45; let d = uv.x + (uv.y - 0.5) * 0.4 - x; let g = exp(-d * d * 130.0) + 0.4 * exp(-d * d * 16.0); return lit(c, col(P(2)) * g * P(0)); }"),
        m("star_filter", "Star Filter", "Light", "Highlights stretch into crosses", vec![amount(0.7), s("length", "Length", 10.0, 260.0, 120.0, "px"), s("threshold", "Threshold", 0.3, 1.0, 0.75, "")],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); var g = vec3f(0.0); for (var i = -14; i <= 14; i++) { let f = f32(i) / 14.0; let w = pow(1.0 - abs(f), 2.0); let o = px(P(1)) * f; for (var k = 0; k < 2; k++) { let q = tex(uv + select(vec2f(o.x, o.y), vec2f(o.x, -o.y), k == 1) * 0.72).rgb; g += q * smoothstep(P(2), 1.0, luma(q)) * w; } } return lit(c, g * P(0) * 0.32); }"),
        m("dream_glow", "Dreamy Glow", "Light", "Soft, hazy brightness", vec![amount(0.5), s("radius", "Softness", 4.0, 80.0, 34.0, "px")],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); var b = vec3f(0.0); for (var i = 0; i < 36; i++) { let a = f32(i) * 2.39996; b += tex(uv + vec2f(cos(a), sin(a)) * px(P(1)) * sqrt((f32(i) + 0.5) / 36.0)).rgb; } b = b / 36.0; let r = lit(c, b * 0.62 * P(0)); return vec4f(mix(r.rgb, vec3f(luma(r.rgb)), -0.12 * P(0)), r.a); }"),
        m("party_strobe", "Party Strobe", "Light", "Colour flashes on the beat", vec![amount(0.6), bpm(120.0)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let b = u.time * P(1) / 60.0; let g = hue(hash(vec2f(floor(b), 3.0))); return vec4f(mix(c.rgb, luma(c.rgb) * g * 1.7 + g * 0.08 * c.a, P(0) * (0.35 + 0.65 * exp(-fract(b) * 4.0))), c.a); }"),
        // Retro
        m("retro_tv", "Retro TV", "Retro", "Curved glass, scan lines and colour dots", vec![amount(0.7), s("curve", "Curve", 0.0, 1.0, 0.5, "")],
          "fn fx(uv: vec2f) -> vec4f { let d = uv - 0.5; let q = 0.5 + d * (1.0 + dot(d, d) * 0.45 * P(1)); let k = inside(q); let s = px(3.0).x * P(0); let m = tex(q); var o = vec3f(tex(q + vec2f(s, 0.0)).r, m.g, tex(q - vec2f(s, 0.0)).b); let y = q.y * 1080.0 / 3.0; o *= 1.0 - 0.32 * P(0) * (0.5 + 0.5 * cos(y * 6.28318)); o *= 1.0 + 0.06 * P(0) * sin(u.time * 50.0); o *= 1.0 + 0.12 * P(0); let v = 1.0 - smoothstep(0.35, 0.78, length(d)) * 0.7 * P(0); return vec4f(min(o * v, vec3f(m.a)) * k, m.a); }"),
        m("super_8", "Super 8", "Retro", "Home movie: warm, jumpy and dusty", vec![amount(0.7), t("frame", "Film Frame", true)],
          "fn fx(uv: vec2f) -> vec4f { let f = floor(u.time * 18.0); let j = vec2f(hash(vec2f(f, 1.0)) - 0.5, hash(vec2f(f, 2.0)) - 0.5) * 0.008 * P(0); let c = tex(uv + j); var o = mix(c.rgb, luma(c.rgb) * vec3f(1.12, 0.95, 0.72), 0.55 * P(0)); o = o * (1.0 - 0.14 * P(0) * hash(vec2f(f, 5.0))) + 0.035 * P(0) * c.a; let g = hash3(vec3f(floor(uv * u.res / max(1.6 * unit(), 1.0)), f)) - 0.5; o += g * 0.12 * P(0) * c.a; let sc = step(abs(uv.x - hash(vec2f(floor(f / 5.0), 8.0))), 0.0008); o += sc * 0.3 * P(0) * c.a; if (P(1) > 0.5) { let d = abs(uv - 0.5) * asp() - vec2f(asp().x * 0.5, 0.5) + 0.075; let r = length(max(d, vec2f(0.0))); o *= 1.0 - smoothstep(0.045, 0.055, r); } return vec4f(clamp(o, vec3f(0.0), vec3f(c.a)), c.a); }"),
        m("dust", "Dust and Scratches", "Retro", "Specks and lines on old film", vec![amount(0.6), size(1.0)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let f = floor(u.time * 16.0); var g = 0.0; for (var i = 0; i < 26; i++) { let h = vec2f(hash(vec2f(f, f32(i))), hash(vec2f(f32(i), f + 9.0))); let r = (0.002 + 0.006 * hash(vec2f(f + f32(i), 2.0))) * P(1); g += 1.0 - smoothstep(r * 0.6, r, distance(uv * asp(), h * asp()) * (0.7 + 0.6 * noise(uv * 90.0))); } for (var i = 0; i < 3; i++) { let x = hash(vec2f(floor(f / 4.0), f32(i) + 20.0)) + 0.002 * sin(uv.y * 9.0); g += (1.0 - smoothstep(0.0005, 0.0018 * P(1), abs(uv.x - x))) * 0.7 * step(0.25, hash(vec2f(f, f32(i) + 40.0))); } return over(c, vec3f(0.93, 0.9, 0.83), g * P(0)); }"),
        m("camcorder", "Camcorder", "Retro", "Soft 1990s home video", vec![amount(0.7)],
          "fn fx(uv: vec2f) -> vec4f { let l = floor(uv.y * 480.0); let o = (hash(vec2f(l, floor(u.time * 30.0))) - 0.5) * 0.0025 * P(0); let q = vec2f(uv.x + o, uv.y); let d = px(3.5 * P(0)).x; let c = tex(q); let y = (luma(tex(q - vec2f(d * 0.4, 0.0)).rgb) + luma(tex(q + vec2f(d * 0.4, 0.0)).rgb)) * 0.5; var ch = vec3f(0.0); for (var i = -3; i <= 3; i++) { let t = tex(q + vec2f(d * f32(i) * 0.9 + d, 0.0)).rgb; ch += t - luma(t); } ch /= 7.0; var r = y + ch * 1.25; r = mix(r, r * vec3f(1.05, 1.0, 0.94) * 0.93 + 0.05 * c.a, P(0)); r *= 1.0 - 0.09 * P(0) * step(0.5, fract(l * 0.5)); return vec4f(clamp(mix(c.rgb, r, P(0)), vec3f(0.0), vec3f(c.a)), c.a); }"),
        m("photocopy", "Photocopy", "Retro", "High-contrast paper print", vec![s("threshold", "Darkness", 0.1, 0.9, 0.45, ""), s("mix", "Mix", 0.0, 1.0, 1.0, "")],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let l = luma(c.rgb) + (noise(uv * u.res / unit() * 0.5) - 0.5) * 0.28; let k = smoothstep(P(0) - 0.09, P(0) + 0.09, l); return vec4f(mix(c.rgb, mix(vec3f(0.08), vec3f(0.94, 0.92, 0.88), k) * c.a, P(1)), c.a); }"),
        // Glitch
        m("signal_loss", "Signal Loss", "Glitch", "The picture tears and rolls", vec![amount(0.6), speed(1.0)],
          "fn fx(uv: vec2f) -> vec4f { let n = floor(u.time * P(1) * 8.0); let on = step(0.35, hash(vec2f(n, 1.0))); let roll = on * step(0.8, hash(vec2f(n, 6.0))) * hash(vec2f(n, 9.0)) * P(0); let y = fract(uv.y + roll); let tear = (noise(vec2f(y * 22.0, n)) - 0.5) * (noise(vec2f(y * 5.0, n + 4.0))) * 0.3 * P(0) * on; let q = vec2f(fract(uv.x + tear), y); let c = tex(q); let g = hash3(vec3f(floor(uv * u.res / max(2.0 * unit(), 1.0)), floor(u.time * 30.0))); let st = smoothstep(0.62, 0.85, noise(vec2f(y * 8.0, n * 1.7))) * on * P(0); return vec4f(mix(vec3f(tex(q + vec2f(0.008 * P(0), 0.0)).r, c.g, tex(q - vec2f(0.008 * P(0), 0.0)).b), vec3f(g) * c.a, st * 0.7), c.a); }"),
        m("block_glitch", "Block Glitch", "Glitch", "Squares jump out of place", vec![amount(0.5), speed(1.2)],
          "fn fx(uv: vec2f) -> vec4f { let n = floor(u.time * P(1) * 9.0); var q = uv; for (var i = 0; i < 3; i++) { let g = vec2f(5.0, 4.0) * f32(i + 1); let z = floor(uv * g); let h = hash(z + n * 3.1 + f32(i) * 17.0); if (h > 1.0 - 0.3 * P(0)) { q += (vec2f(hash(z + n), hash(z + n + 5.0)) - 0.5) * 0.3; } } let c = tex(clamp(q, vec2f(0.0), vec2f(1.0))); let k = 0.006 * P(0); return vec4f(tex(q + vec2f(k, 0.0)).r, c.g, tex(q - vec2f(k, 0.0)).b, c.a); }"),
        m("scan_lines", "Scan Lines", "Glitch", "Thin moving lines", vec![amount(0.5), s("size", "Line Size", 2.0, 20.0, 5.0, "px"), speed(0.6)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let y = uv.y * u.res.y / (P(1) * unit()); let k = 0.5 + 0.5 * sin(y * 3.14159 + u.time * P(2) * 6.0); let b = smoothstep(0.93, 1.0, sin(uv.y * 2.5 - u.time * P(2) * 2.0)); return vec4f(min(c.rgb * (1.0 - P(0) * 0.7 * k + b * 0.35 * P(0)), vec3f(c.a)), c.a); }"),
        m("colour_glitch", "Colour Glitch", "Glitch", "Quick bursts of split colours", vec![amount(0.6), speed(1.0)],
          "fn fx(uv: vec2f) -> vec4f { let n = floor(u.time * P(1) * 10.0); let k = (0.25 + step(0.45, hash(vec2f(n, 2.0)))) * P(0) * 0.035; let a = hash(vec2f(n, 4.0)) * 6.28318; let d = vec2f(cos(a), sin(a) * 0.4) * k; let c = tex(uv); let r = tex(uv + d); let b = tex(uv - d); return vec4f(r.r, c.g, b.b, max(c.a, max(r.a, b.a))); }"),
        // Distortion
        m("swirl_warp", "Swirl", "Distortion", "Twists around the middle", vec![s("amount", "Amount", -1.0, 1.0, 0.45, ""), s("size", "Size", 0.1, 1.2, 0.7, ""), t("animate", "Keep Turning", false)],
          "fn fx(uv: vec2f) -> vec4f { let d = (uv - 0.5) * asp(); let k = max(0.0, 1.0 - length(d) / P(1)); let s = select(1.0, sin(u.time * 1.6), P(2) > 0.5); let a = P(0) * 6.0 * k * k * s; return AM(vec2f(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a)) / asp() + 0.5); }"),
        m("water_ripple", "Water Ripple", "Distortion", "Rings spread from the middle", vec![amount(0.5), speed(1.0)],
          "fn fx(uv: vec2f) -> vec4f { let d = (uv - 0.5) * asp(); let r = length(d); let o = normalize(d + 1e-5) * sin(r * 46.0 - u.time * P(1) * 9.0) * 0.022 * P(0) * smoothstep(0.0, 0.08, r); let c = AM(uv + o / asp()); let g = max(sin(r * 46.0 - u.time * P(1) * 9.0 + 0.9), 0.0) * 0.1 * P(0); return lit(c, vec3f(g)); }"),
        m("heat_haze", "Heat Haze", "Distortion", "Shimmering hot air", vec![amount(0.5), speed(1.0)],
          "fn fx(uv: vec2f) -> vec4f { let q = vec2f(uv.x * 9.0, uv.y * 16.0 + u.time * P(1) * 5.0); let o = vec2f(noise(q) - 0.5, noise(q + 19.0) - 0.5) * 0.026 * P(0); return AM(uv + o); }"),
        m("underwater", "Underwater", "Distortion", "Slow waves, blue light and caustics", vec![amount(0.7), speed(0.7), c("color", "Color", 0x1c7fb8)],
          "fn fx(uv: vec2f) -> vec4f { let q = u.time * P(1); let o = vec2f(sin(uv.y * 9.0 + q * 1.7), cos(uv.x * 8.0 + q * 1.3)) * 0.011 * P(0); let c = AM(uv + o); let w = uv * asp() * 5.0; let a = 1.0 - abs(noise(w + vec2f(q * 0.6, q * 0.3)) * 2.0 - 1.0); let b = 1.0 - abs(noise(w * 1.6 - vec2f(q * 0.4, -q * 0.5)) * 2.0 - 1.0); let g = pow(a * b, 5.0) * (1.0 - uv.y * 0.6); let r = mix(c.rgb, luma(c.rgb) * col(P(2)) * 1.7 + col(P(2)) * 0.1 * c.a, 0.55 * P(0)); return lit(vec4f(clamp(r, vec3f(0.0), vec3f(c.a)), c.a), vec3f(0.6, 0.9, 1.0) * g * 0.8 * P(0)); }"),
        m("frosted_glass", "Frosted Glass", "Distortion", "Seen through rough glass", vec![s("amount", "Amount", 0.0, 60.0, 18.0, "px"), s("size", "Grain", 1.0, 30.0, 5.0, "px")],
          "fn fx(uv: vec2f) -> vec4f { let z = floor(uv * u.res / max(P(1) * unit(), 1.0)); var r = vec4f(0.0); for (var i = 0; i < 6; i++) { let h = vec2f(hash(z + f32(i) * 3.0), hash(z + f32(i) * 7.0 + 1.0)) - 0.5; r += AM(uv + h * 2.0 * px(P(0))); } return r / 6.0; }"),
        m("reeded_glass", "Reeded Glass", "Distortion", "Upright glass ribs", vec![s("count", "Ribs", 4.0, 80.0, 24.0, ""), s("amount", "Amount", 0.0, 1.0, 0.6, "")],
          "fn fx(uv: vec2f) -> vec4f { let n = floor(P(0)); let f = fract(uv.x * n) - 0.5; let c = AM(vec2f(uv.x - f / n * 2.6 * P(1), uv.y)); return vec4f(min(c.rgb * (1.0 + (0.2 - abs(f + 0.12) * 0.62) * P(1)), vec3f(c.a)), c.a); }"),
        m("mosaic_glass", "Stained Glass", "Distortion", "Cells of solid colour with dark lines", vec![s("size", "Cell Size", 20.0, 260.0, 80.0, "px"), s("line", "Line", 0.0, 1.0, 0.5, "")],
          "fn fx(uv: vec2f) -> vec4f { let q = uv * u.res / (P(0) * unit()); let i = floor(q); var a = 9.0; var b = 9.0; var w = vec2f(0.0); for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let z = i + vec2f(f32(x), f32(y)); let p = z + 0.15 + 0.7 * vec2f(hash(z), hash(z + 41.0)); let d = distance(q, p); if (d < a) { b = a; a = d; w = p; } else if (d < b) { b = d; } } } let c = tex(clamp(w * P(0) * unit() / u.res, vec2f(0.0), vec2f(1.0))); return vec4f(c.rgb * mix(1.0, smoothstep(0.0, 0.12, b - a), P(1) * 1.0), c.a); }"),
        m("slices", "Sliced", "Distortion", "Strips slide out of line", vec![s("count", "Strips", 3.0, 40.0, 11.0, ""), amount(0.4), t("animate", "Moving", true)],
          "fn fx(uv: vec2f) -> vec4f { let n = floor(P(0)); let i = floor(uv.y * n); let k = select(1.0, sin(u.time * 2.2 + i * 1.7), P(2) > 0.5); return AM(vec2f(uv.x + (hash(vec2f(i, 3.0)) - 0.5) * 0.36 * P(1) * k + 0.03 * P(1) * k, uv.y)); }"),
        // Stylize
        m("sketch", "Pencil Sketch", "Stylize", "Drawn lines on paper", vec![amount(0.7), s("mix", "Keep Colour", 0.0, 1.0, 0.0, "")],
          "fn L(p: vec2f) -> f32 { return luma(tex(p).rgb); }\nfn fx(uv: vec2f) -> vec4f { let d = px(1.4); let c = tex(uv); let gx = L(uv + vec2f(d.x, -d.y)) + 2.0 * L(uv + vec2f(d.x, 0.0)) + L(uv + d) - L(uv - d) - 2.0 * L(uv - vec2f(d.x, 0.0)) - L(uv + vec2f(-d.x, d.y)); let gy = L(uv + vec2f(-d.x, d.y)) + 2.0 * L(uv + vec2f(0.0, d.y)) + L(uv + d) - L(uv - d) - 2.0 * L(uv - vec2f(0.0, d.y)) - L(uv + vec2f(d.x, -d.y)); let e = clamp(length(vec2f(gx, gy)) * (1.0 + 3.0 * P(0)), 0.0, 1.0); let l = luma(c.rgb); let p = uv * u.res / unit(); let h = step(0.72, fract((p.x + p.y) / 7.0)) * step(l, 0.45) + step(0.72, fract((p.x - p.y) / 7.0)) * step(l, 0.22); let v = clamp(1.0 - e - h * 0.45 * P(0), 0.0, 1.0); return vec4f(mix(vec3f(0.97, 0.96, 0.93), c.rgb / max(c.a, 0.001), P(1)) * v * c.a, c.a); }"),
        m("comic", "Comic", "Stylize", "Flat colours with ink outlines", vec![s("levels", "Colours", 2.0, 10.0, 5.0, ""), s("line", "Outline", 0.0, 1.0, 0.7, "")],
          "fn L(p: vec2f) -> f32 { return luma(tex(p).rgb); }\nfn fx(uv: vec2f) -> vec4f { let c = tex(uv); let d = px(1.8); let e = length(vec2f(L(uv + vec2f(d.x, 0.0)) - L(uv - vec2f(d.x, 0.0)), L(uv + vec2f(0.0, d.y)) - L(uv - vec2f(0.0, d.y)))); let n = floor(P(0)); let a = max(c.a, 0.001); var o = floor(pow(c.rgb / a, vec3f(0.85)) * n + 0.5) / n; o = mix(vec3f(luma(o)), o, 1.45); return vec4f(clamp(o * (1.0 - smoothstep(0.07, 0.17, e) * P(1)), vec3f(0.0), vec3f(1.0)) * c.a, c.a); }"),
        m("thermal", "Thermal Camera", "Stylize", "Heat colours", vec![s("mix", "Mix", 0.0, 1.0, 1.0, "")],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let l = luma(c.rgb) / max(c.a, 0.001); let o = clamp(vec3f(smoothstep(0.25, 0.65, l), smoothstep(0.5, 0.95, l), smoothstep(0.0, 0.25, l) - smoothstep(0.35, 0.6, l) + smoothstep(0.85, 1.0, l)), vec3f(0.0), vec3f(1.0)); return vec4f(mix(c.rgb, o * c.a, P(0)), c.a); }"),
        m("night_vision", "Night Vision", "Stylize", "Green goggles with noise", vec![amount(0.8), t("round", "Goggle Edge", true)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let n = hash3(vec3f(floor(uv * u.res / max(1.5 * unit(), 1.0)), floor(u.time * 24.0))) - 0.5; let l = pow(luma(c.rgb), 0.7) * 1.15 + n * 0.16; var o = vec3f(0.12, 1.0, 0.25) * l * (0.9 + 0.1 * sin(uv.y * u.res.y / unit() * 1.6)); if (P(1) > 0.5) { o *= 1.0 - smoothstep(0.46, 0.56, length((uv - 0.5) * asp())) * 0.94; } return vec4f(clamp(mix(c.rgb, o * c.a, P(0)), vec3f(0.0), vec3f(c.a)), c.a); }"),
        m("emboss", "Emboss", "Stylize", "Raised metal look", vec![s("amount", "Depth", 0.0, 4.0, 1.6, ""), s("mix", "Mix", 0.0, 1.0, 1.0, "")],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let d = px(1.6); let v = luma(tex(uv - d).rgb) - luma(tex(uv + d).rgb); return vec4f(mix(c.rgb, vec3f(clamp(0.5 + v * P(0), 0.0, 1.0)) * c.a, P(1)), c.a); }"),
        m("led_wall", "LED Wall", "Stylize", "The picture made of glowing dots", vec![s("size", "Dot Size", 4.0, 40.0, 12.0, "px")],
          "fn fx(uv: vec2f) -> vec4f { let q = px(P(0)); let z = floor(uv / q); let c = tex((z + 0.5) * q); let d = length(fract(uv / q) - 0.5); let k = 1.0 - smoothstep(0.3, 0.46, d); return vec4f(min(c.rgb * (k * 1.35 + 0.05), vec3f(c.a)), c.a); }"),
        m("colour_pop", "Colour Pop", "Color", "Keeps one colour and makes the rest grey", vec![c("color", "Keep", 0xe5402f), s("range", "Range", 0.02, 0.5, 0.16, "")],
          "fn cc(c: vec3f) -> vec2f { return vec2f(-0.1687 * c.r - 0.3313 * c.g + 0.5 * c.b, 0.5 * c.r - 0.4187 * c.g - 0.0813 * c.b); }\nfn fx(uv: vec2f) -> vec4f { let c = tex(uv); let a = cc(c.rgb / max(c.a, 0.001)); let b = cc(col(P(0))); let s = length(a); let k = (1.0 - smoothstep(P(1), P(1) * 1.8, distance(a / max(s, 0.02), b / max(length(b), 0.02)) * 0.5)) * smoothstep(0.03, 0.1, s); return vec4f(mix(vec3f(luma(c.rgb)), c.rgb, k), c.a); }"),
        // Split
        m("split_screen", "Split Screen", "Split", "The same picture side by side", vec![s("columns", "Columns", 1.0, 6.0, 3.0, ""), s("rows", "Rows", 1.0, 6.0, 1.0, ""), s("gap", "Gap", 0.0, 30.0, 6.0, "px")],
          "fn fx(uv: vec2f) -> vec4f { let n = floor(vec2f(P(0), P(1)) + 0.5); let f = fract(uv * n); let k = max(1.0 / n.x, 1.0 / n.y); let q = 0.5 + (f - 0.5) / n / k; let g = px(P(2)) * n * 0.5; let e = min(f, 1.0 - f); let c = tex(q); return select(c, vec4f(0.0, 0.0, 0.0, 1.0), e.x < g.x || e.y < g.y); }"),
        m("grid_repeat", "Repeat Grid", "Split", "Tiles the whole picture", vec![s("count", "Count", 2.0, 8.0, 3.0, ""), t("mirror", "Mirror Tiles", false)],
          "fn fx(uv: vec2f) -> vec4f { let q = uv * floor(P(0) + 0.5); if (P(1) > 0.5) { return AM(q); } return tex(fract(q)); }"),
        m("quad_mirror", "Four-way Mirror", "Split", "One corner reflected four times", vec![s("zoom", "Zoom", 0.5, 3.0, 1.0, "")],
          "fn fx(uv: vec2f) -> vec4f { let q = abs(uv - 0.5) / P(0); return AM(0.5 - q + vec2f(0.0)); }"),
        m("colour_panels", "Colour Panels", "Split", "Pop-art panels in different colours", vec![s("count", "Panels", 2.0, 6.0, 4.0, ""), amount(0.8)],
          "fn fx(uv: vec2f) -> vec4f { let n = floor(P(0) + 0.5); let i = floor(uv.x * n); let c = tex(uv); let g = hue(i / n + 0.05); let l = luma(c.rgb); return vec4f(mix(c.rgb, mix(g * 0.14, mix(g, vec3f(1.0), l * 0.55), l) * c.a, P(1)), c.a); }"),
        // Weather
        m("snow", "Snow", "Weather", "Falling snow", vec![amount(0.7), speed(1.0), size(1.0)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); var g = 0.0; for (var l = 1; l <= 4; l++) { let f = f32(l); let n = (5.0 + f * 4.0) / P(2); var q = uv * asp() * n; q.y -= u.time * P(1) * (2.6 - f * 0.25) ; q.x += sin(u.time * 0.6 + f * 2.0 + uv.y * 3.0) * 0.5; let z = floor(q); let h = hash(z + f * 13.0); let p = 0.25 + 0.5 * vec2f(hash(z + 3.0), hash(z + 8.0)); g += step(0.42, h) * (1.0 - smoothstep(0.03, 0.17, distance(fract(q), p))) * (1.1 - f * 0.16); } return over(c, vec3f(1.0), g * P(0)); }"),
        m("rain", "Rain", "Weather", "Heavy rain with a cool tint", vec![amount(0.6), speed(1.0), s("angle", "Slant", -30.0, 30.0, 8.0, "°")],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); var g = 0.0; for (var l = 0; l < 3; l++) { let f = f32(l); let n = vec2f(38.0 + f * 24.0, 2.6 + f); var q = uv * asp(); q.x += q.y * tan(radians(P(2))); q *= n; let col0 = floor(q.x); q.y -= u.time * P(1) * (9.0 + 4.0 * hash(vec2f(col0, f))) + hash(vec2f(col0, f + 5.0)) * 9.0; let h = hash(vec2f(col0, floor(q.y) + f * 7.0)); let e = fract(q); g += step(0.62, h) * (1.0 - smoothstep(0.02, 0.24, abs(e.x - 0.5))) * smoothstep(0.0, 0.5, e.y) * (1.0 - smoothstep(0.6, 0.72, e.y)) * (0.55 - f * 0.12); } let b = mix(c.rgb, luma(c.rgb) * vec3f(0.72, 0.86, 1.0), 0.35 * P(0)) * (1.0 - 0.14 * P(0)); return lit(vec4f(b, c.a), vec3f(0.75, 0.86, 1.0) * g * P(0)); }"),
        m("fog", "Fog", "Weather", "Drifting mist", vec![amount(0.6), speed(0.6), c("color", "Color", 0xdfe6ea)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let q = uv * vec2f(2.4, 3.6) + vec2f(u.time * P(1) * 0.22, 0.0); let n = noise(q) * 0.5 + noise(q * 2.1 + 7.0 + u.time * P(1) * 0.1) * 0.3 + noise(q * 4.7 + 3.0) * 0.2; return over(c, col(P(2)), smoothstep(0.22, 0.8, n) * (0.45 + 0.65 * uv.y) * P(0)); }"),
        m("fireflies", "Fireflies", "Weather", "Small glowing lights that wander", vec![amount(0.8), speed(0.7), c("color", "Color", 0xd8ff6a)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); var g = 0.0; for (var i = 0; i < 26; i++) { let f = f32(i); let q = u.time * P(1) * 0.35; let p = vec2f(noise(vec2f(q + f * 3.1, f)), noise(vec2f(q + f * 5.3, f + 40.0))) * 1.5 - 0.25; let d = distance(uv * asp(), p * asp()); g += (0.00016 / (d * d + 0.00012)) * (0.25 + 0.75 * pow(0.5 + 0.5 * sin(u.time * (1.0 + hash(vec2f(f, 2.0)) * 2.0) + f), 2.0)); } return lit(vec4f(c.rgb * (1.0 - 0.12 * P(0)), c.a), col(P(2)) * g * P(0) * 0.8); }"),
        m("embers", "Embers", "Weather", "Sparks rising from a fire", vec![amount(0.8), speed(1.0), c("color", "Color", 0xff7a1f)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); var g = 0.0; for (var l = 0; l < 3; l++) { let f = f32(l); var q = uv * asp() * (6.0 + f * 5.0); q.y += u.time * P(1) * (1.6 - f * 0.3); q.x += sin(q.y * 1.3 + u.time * 0.9 + f) * 0.35; let z = floor(q); let h = hash(z + f * 9.0); let p = 0.2 + 0.6 * vec2f(hash(z + 5.0), hash(z + 6.0)); let d = distance(fract(q), p); g += step(0.62, h) * (0.0035 / (d * d + 0.003)) * smoothstep(0.5, 0.15, d) * (0.6 + 0.4 * sin(u.time * 9.0 + h * 40.0)); } return lit(c, (col(P(2)) + vec3f(0.12)) * g * P(0) * (0.5 + 0.7 * uv.y)); }"),
        m("confetti", "Confetti", "Weather", "Paper pieces for a celebration", vec![amount(0.9), speed(1.0), size(1.0)],
          "fn fx(uv: vec2f) -> vec4f { var c = tex(uv); for (var l = 0; l < 3; l++) { let f = f32(l); var q = uv * asp() * (6.0 + f * 3.0) / P(2); q.y -= u.time * P(1) * (1.9 - f * 0.3); q.x += sin(u.time * 0.8 + f * 2.0 + floor(q.y) * 1.3) * 0.25; let z = floor(q); let h = hash(z + f * 21.0); if (h < 0.5) { continue; } let a = u.time * (1.0 + h * 3.0) + h * 30.0; let d = fract(q) - 0.3 - 0.4 * vec2f(hash(z + 2.0), hash(z + 4.0)); let r = vec2f(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a)); let w = 0.11 * abs(cos(a * 1.3)) + 0.015; let k = (1.0 - smoothstep(w, w + 0.02, abs(r.x))) * (1.0 - smoothstep(0.06, 0.08, abs(r.y))); c = over(c, hue(hash(z + 9.0)) * 0.85 + 0.12, k * P(0)); } return c; }"),
        m("petals", "Petals", "Weather", "Blossom drifting on the wind", vec![amount(0.9), speed(0.8), c("color", "Color", 0xffb3cc)],
          "fn fx(uv: vec2f) -> vec4f { var c = tex(uv); for (var l = 0; l < 3; l++) { let f = f32(l); var q = uv * asp() * (4.0 + f * 2.6); q -= vec2f(0.7, 1.1) * u.time * P(1) * (1.0 - f * 0.18); q.x += sin(u.time * 0.9 + floor(q.y) * 2.1) * 0.2; let z = floor(q); let h = hash(z + f * 15.0); if (h < 0.55) { continue; } let a = u.time * (0.6 + h) + h * 20.0; let d = fract(q) - 0.3 - 0.4 * vec2f(hash(z + 2.0), hash(z + 4.0)); let r = vec2f(d.x * cos(a) - d.y * sin(a), (d.x * sin(a) + d.y * cos(a)) / (0.45 + 0.5 * abs(sin(a * 0.8)))); let k = 1.0 - smoothstep(0.085, 0.1, length(r) + 0.05 * abs(r.x) / 0.1 * step(0.0, r.y)); c = over(c, col(P(2)) * (0.82 + 0.18 * smoothstep(-0.1, 0.1, r.y)), k * P(0)); } return c; }"),
        m("bubbles", "Bubbles", "Weather", "Soap bubbles floating up", vec![amount(0.8), speed(0.7), size(1.0)],
          "fn fx(uv: vec2f) -> vec4f { var c = tex(uv); for (var i = 0; i < 18; i++) { let f = f32(i); let h = hash(vec2f(f, 1.0)); let r = (0.02 + 0.055 * hash(vec2f(f, 2.0))) * P(2); let y = 1.15 - fract(h + u.time * P(1) * (0.07 + 0.08 * hash(vec2f(f, 5.0)))) * 1.3; let p = vec2f(hash(vec2f(f, 3.0)) + 0.03 * sin(u.time * 1.2 + f), y) * asp(); let d = (uv * asp() - p) / r; let e = length(d); if (e > 1.0) { continue; } let rim = smoothstep(0.62, 1.0, e) * (1.0 - smoothstep(0.96, 1.0, e)); let g = hue(e * 0.8 + d.x * 0.3 + h) * rim * 0.75 + vec3f(1.0) * exp(-dot(d - vec2f(-0.4, -0.45), d - vec2f(-0.4, -0.45)) * 22.0) + 0.05; c = lit(c, g * P(0)); } return c; }"),
        m("hearts", "Floating Hearts", "Weather", "Hearts that rise and fade", vec![amount(0.9), speed(0.8), c("color", "Color", 0xff3b5c)],
          "fn fx(uv: vec2f) -> vec4f { var c = tex(uv); for (var i = 0; i < 16; i++) { let f = f32(i); let h = hash(vec2f(f, 1.0)); let q = fract(h + u.time * P(1) * (0.12 + 0.1 * hash(vec2f(f, 5.0)))); let r = 0.022 + 0.04 * hash(vec2f(f, 2.0)); let p = vec2f(hash(vec2f(f, 3.0)) + 0.02 * sin(u.time * 2.0 + f), 1.1 - q * 1.25) * asp(); var d = (uv * asp() - p) / r; d.y = -d.y; d.y += 0.25 - sqrt(abs(d.x)) * 0.62; let k = 1.0 - smoothstep(0.82, 0.9, length(d)); c = over(c, mix(col(P(2)), vec3f(1.0, 0.75, 0.82), h * 0.4), k * P(0) * smoothstep(1.0, 0.6, q)); } return c; }"),
        m("starry_night", "Night Stars", "Weather", "Stars in the dark parts of the picture", vec![amount(0.8), size(1.0)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let q = uv * asp() * 42.0 / P(1); let z = floor(q); let h = hash(z); let d = distance(fract(q), 0.3 + 0.4 * vec2f(hash(z + 2.0), hash(z + 4.0))); let g = step(0.8, h) * (1.0 - smoothstep(0.02, 0.13, d)) * (0.55 + 0.45 * sin(u.time * (1.0 + h * 4.0) + h * 50.0)); return lit(c, vec3f(0.9, 0.95, 1.0) * g * P(0) * (1.0 - smoothstep(0.3, 0.75, luma(c.rgb)))); }"),
        // Overlay
        m("paper_texture", "Paper Texture", "Overlay", "Creased paper on top of the picture", vec![amount(0.6)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let p = uv * u.res / unit(); let n = noise(p * 0.35) * 0.5 + noise(p * 0.09) * 0.3 + noise(p * 0.9) * 0.2; let f = min(abs(noise(p * 0.006) - 0.5), abs(noise(p * 0.008 + 30.0) - 0.5)); let k = 0.78 + n * 0.32 - (1.0 - smoothstep(0.0, 0.012, f)) * 0.12; return vec4f(min(mix(c.rgb, (c.rgb * 0.92 + 0.05 * c.a) * k * vec3f(1.02, 1.0, 0.95), P(0)), vec3f(c.a)), c.a); }"),
        m("gradient_overlay", "Gradient Overlay", "Overlay", "Two colours laid over the picture", vec![c("top", "Top", 0x5b2be0), c("bottom", "Bottom", 0xff6a3d), s("amount", "Amount", 0.0, 1.0, 0.45, ""), s("angle", "Angle", -180.0, 180.0, 0.0, "°")],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let a = radians(P(3)); let k = clamp(dot(uv - 0.5, vec2f(-sin(a), cos(a))) + 0.5, 0.0, 1.0); let g = mix(col(P(0)), col(P(1)), k); let b = c.rgb / max(c.a, 0.001); let o = select(1.0 - 2.0 * (1.0 - b) * (1.0 - g), 2.0 * b * g, b < vec3f(0.5)); return vec4f(mix(b, clamp(o * 0.8 + g * 0.2, vec3f(0.0), vec3f(1.0)), P(2)) * c.a, c.a); }"),
        m("shadow_window", "Window Light", "Overlay", "Sunlight and shadows from a window", vec![amount(0.6), s("x", "Position", -0.5, 0.5, 0.0, ""), s("soft", "Softness", 0.0, 1.0, 0.4, "")],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); var q = (uv - 0.5) * asp(); q = vec2f(q.x + q.y * 0.45 - P(1), q.y - q.x * 0.12) + 0.004 * sin(u.time * 0.7); let s = 0.01 + 0.05 * P(2); let g = vec2f(abs(fract(q.x * 2.1 + 0.5) - 0.5), abs(fract(q.y * 1.7 + 0.5) - 0.5)); let k = smoothstep(0.05, 0.05 + s, g.x) * smoothstep(0.05, 0.05 + s, g.y) * (1.0 - smoothstep(0.66, 0.68 + s, abs(q.x))) * (1.0 - smoothstep(0.55, 0.58 + s, abs(q.y))); return vec4f(min(c.rgb * mix(vec3f(1.0), mix(vec3f(0.42, 0.42, 0.5), vec3f(1.22, 1.12, 0.94), k), P(0)), vec3f(c.a)), c.a); }"),
        m("soft_frame", "Blurred Frame", "Overlay", "Smaller picture on a blurred copy of itself", vec![s("size", "Picture Size", 0.4, 0.98, 0.8, ""), s("corner", "Corners", 0.0, 120.0, 28.0, "px"), s("dark", "Darken", 0.0, 1.0, 0.35, "")],
          "fn fx(uv: vec2f) -> vec4f { var b = vec4f(0.0); let v = (uv - 0.5) * 0.8 + 0.5; for (var i = 0; i < 40; i++) { let a = f32(i) * 2.39996; b += AM(v + vec2f(cos(a), sin(a)) * px(70.0) * sqrt((f32(i) + 0.5) / 40.0)); } b = b / 40.0; let back = vec4f(b.rgb * (1.0 - P(2)), b.a); let q = (uv - 0.5) / P(0) + 0.5; let r = P(1) * unit(); let d = abs(uv - 0.5) * u.res - u.res * 0.5 * P(0) + r; let e = length(max(d, vec2f(0.0))) - r; return mix(back, tex(q), 1.0 - smoothstep(-0.8, 0.8, e)); }"),
        m("border", "Border", "Overlay", "A solid edge around the picture", vec![s("size", "Width", 0.0, 160.0, 36.0, "px"), s("corner", "Corners", 0.0, 200.0, 0.0, "px"), c("color", "Color", 0xffffff)],
          "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let r = P(1) * unit(); let d = abs(uv - 0.5) * u.res - u.res * 0.5 + P(0) * unit() + r; let e = length(max(d, vec2f(0.0))) + min(max(d.x, d.y), 0.0) - r; return mix(vec4f(col(P(2)), 1.0), c, 1.0 - smoothstep(-0.8, 0.8, e)); }"),
        m("viewfinder", "Viewfinder", "Overlay", "Camera corners, centre mark and a blinking dot", vec![amount(0.9), c("color", "Color", 0xffffff)],
          "fn bar(p: vec2f, a: vec2f, b: vec2f) -> f32 { let c = (a + b) * 0.5; let h = abs(b - a) * 0.5 + 0.0016; let d = abs(p - c) - h; return 1.0 - smoothstep(0.0, 0.0012, max(d.x, d.y)); }\nfn fx(uv: vec2f) -> vec4f { let c = tex(uv); let s = asp(); let p = min(uv, 1.0 - uv) * s; var g = max(bar(p, vec2f(0.06, 0.06), vec2f(0.15, 0.06)), bar(p, vec2f(0.06, 0.06), vec2f(0.06, 0.13))); let q = abs(uv - 0.5) * s; g = max(g, max(bar(q, vec2f(0.012, 0.0), vec2f(0.034, 0.0)), bar(q, vec2f(0.0, 0.012), vec2f(0.0, 0.034)))); let dot0 = (1.0 - smoothstep(0.011, 0.0125, distance(uv * s, vec2f(0.095, 0.1)))) * step(fract(u.time), 0.6); let o = over(c, col(P(1)), g * P(0)); return over(o, vec3f(1.0, 0.16, 0.14), dot0 * P(0)); }"),
    ]
}

/// The parts every filter is made of. P(1), the power, pushes each part further in its own direction, so a filter keeps its character and shows it.
pub(super) const TONE: &str = r#"
fn sat(c: vec3f, s: f32) -> vec3f { return mix(vec3f(luma(c)), c, max(s + (s - 1.0) * 0.45 * P(1), 0.0)); }
fn con(c: vec3f, k: f32) -> vec3f { let x = clamp(c, vec3f(0.0), vec3f(1.0)); return mix(x, x * x * (3.0 - 2.0 * x), min(k * (1.0 + 0.5 * P(1)), max(k, 1.15))); }
fn lift(c: vec3f, lo: f32, hi: f32) -> vec3f { let w = 1.0 + 0.5 * P(1); let a = lo * w; return a + c * (1.0 - (1.0 - hi) * w - a); }
fn tone(c: vec3f, sh: vec3f, hi: vec3f) -> vec3f { let l = clamp(luma(c), 0.0, 1.0); let t = l * l * (3.0 - 2.0 * l); let w = 1.0 + 1.3 * P(1); let g = (sh * (1.0 - t) + hi * t) * w; return c + g - luma(g) * 0.4 * P(1); }
fn gam(c: vec3f, g: f32) -> vec3f { return pow(max(c, vec3f(0.0)), vec3f(pow(g, 1.0 + 0.5 * P(1)))); }
"#;
/// Clips coloured before this control existed keep the look they had.
pub(super) fn power() -> super::ParamDef { super::ParamDef { before: Some(0.0), ..s("power", "Power", 0.0, 2.0, 1.0, "") } }
/// A filter is one colour formula for `c`, 0..1, with a single strength control.
pub(super) fn f(id: &str, name: &str, category: &str, formula: &str) -> EffectDef {
    let mut d = e(&format!("filter_{id}"), name, category, "One-click colour filter", vec![s("strength", "Strength", 0.0, 1.0, 1.0, ""), power()],
        &[&format!("{TONE}fn fx(uv: vec2f) -> vec4f {{ let o = tex(uv); let c = clamp(o.rgb / max(o.a, 0.001), vec3f(0.0), vec3f(1.0)); let r = clamp({formula}, vec3f(0.0), vec3f(1.0)); return vec4f(mix(c, r, P(0)) * o.a, o.a); }}")]);
    d.group = "filter".into();
    d
}
pub fn filters() -> Vec<EffectDef> {
    vec![
        f("clear", "Clear", "Everyday", "sat(con(gam(c, 0.92), 0.22), 1.1)"),
        f("fresh", "Fresh", "Everyday", "tone(sat(gam(c, 0.88), 1.12), vec3f(-0.02, 0.02, 0.03), vec3f(-0.01, 0.02, 0.01))"),
        f("bright", "Bright Day", "Everyday", "tone(sat(gam(c, 0.78), 1.08), vec3f(0.0), vec3f(0.03, 0.02, -0.01))"),
        f("warm", "Warm", "Everyday", "tone(sat(c, 1.05), vec3f(0.03, 0.01, -0.03), vec3f(0.07, 0.03, -0.07))"),
        f("cool", "Cool", "Everyday", "tone(sat(c, 0.98), vec3f(-0.03, 0.0, 0.05), vec3f(-0.05, 0.01, 0.06))"),
        f("crisp", "Crisp", "Everyday", "sat(con(c, 0.55), 1.04)"),
        f("glow_skin", "Soft Skin Tone", "Portrait", "tone(sat(gam(c, 0.84), 0.94), vec3f(0.03, 0.01, 0.01), vec3f(0.03, 0.01, 0.0))"),
        f("peach", "Peach", "Portrait", "lift(tone(sat(gam(c, 0.86), 0.95), vec3f(0.05, 0.0, 0.01), vec3f(0.06, 0.01, -0.03)), 0.03, 0.99)"),
        f("rose", "Rose", "Portrait", "tone(sat(gam(c, 0.88), 0.92), vec3f(0.05, -0.01, 0.03), vec3f(0.05, -0.01, 0.02))"),
        f("milk", "Milk", "Portrait", "lift(sat(gam(c, 0.76), 0.82), 0.06, 1.0)"),
        f("bronze", "Bronze", "Portrait", "tone(sat(con(c, 0.3), 0.95), vec3f(0.03, 0.0, -0.03), vec3f(0.09, 0.04, -0.06))"),
        f("blockbuster", "Blockbuster", "Movie", "tone(sat(con(c, 0.45), 1.08), vec3f(-0.08, 0.02, 0.09), vec3f(0.09, 0.02, -0.07))"),
        f("thriller", "Thriller", "Movie", "tone(sat(con(gam(c, 1.2), 0.45), 0.6), vec3f(-0.03, 0.03, 0.04), vec3f(-0.02, 0.03, 0.0))"),
        f("western", "Western", "Movie", "tone(sat(con(c, 0.4), 0.72), vec3f(0.05, 0.02, -0.04), vec3f(0.12, 0.06, -0.1))"),
        f("sci_fi", "Sci-fi", "Movie", "tone(sat(con(c, 0.5), 0.8), vec3f(-0.06, 0.02, 0.1), vec3f(-0.06, 0.03, 0.07))"),
        f("romance", "Romance", "Movie", "lift(tone(sat(gam(c, 0.9), 0.95), vec3f(0.06, 0.0, 0.05), vec3f(0.07, 0.02, -0.02)), 0.03, 0.98)"),
        f("silver_screen", "Silver Screen", "Movie", "mix(con(vec3f(luma(c)), 0.6), con(c, 0.5), 0.45)"),
        f("tokyo", "Tokyo Night", "Night", "tone(sat(con(c, 0.45), 1.2), vec3f(0.02, -0.03, 0.14), vec3f(0.08, -0.04, 0.08))"),
        f("neon", "Neon", "Night", "tone(sat(con(c, 0.55), 1.45), vec3f(0.06, -0.05, 0.12), vec3f(0.0, 0.05, 0.08))"),
        f("midnight", "Midnight", "Night", "tone(sat(con(gam(c, 1.35), 0.3), 0.75), vec3f(-0.03, 0.0, 0.09), vec3f(-0.05, 0.0, 0.05))"),
        f("street", "Street Lamp", "Night", "tone(sat(con(gam(c, 1.1), 0.35), 0.9), vec3f(-0.01, 0.01, 0.04), vec3f(0.13, 0.05, -0.09))"),
        f("landscape", "Landscape", "Scenery", "sat(con(tone(c, vec3f(-0.02, 0.01, 0.02), vec3f(0.01, 0.01, 0.0)), 0.35), 1.28)"),
        f("forest", "Forest", "Scenery", "tone(sat(con(c, 0.3), 1.02), vec3f(-0.03, 0.03, 0.0), vec3f(0.01, 0.05, -0.05))"),
        f("ocean", "Ocean", "Scenery", "tone(sat(con(c, 0.25), 1.12), vec3f(-0.05, 0.03, 0.07), vec3f(-0.03, 0.03, 0.04))"),
        f("autumn", "Autumn", "Scenery", "tone(sat(con(c * vec3f(1.08, 0.97, 0.82), 0.25), 1.15), vec3f(0.03, 0.0, -0.02), vec3f(0.05, 0.01, -0.05))"),
        f("sunset", "Sunset", "Scenery", "tone(sat(c, 1.18), vec3f(0.06, -0.01, 0.05), vec3f(0.12, 0.02, -0.08))"),
        f("tasty", "Tasty", "Food", "tone(sat(con(gam(c, 0.88), 0.25), 1.25), vec3f(0.02, 0.0, -0.02), vec3f(0.05, 0.02, -0.04))"),
        f("cafe", "Café", "Food", "lift(tone(sat(c, 0.85), vec3f(0.05, 0.02, -0.02), vec3f(0.05, 0.03, -0.05)), 0.04, 0.97)"),
        f("bakery", "Bakery", "Food", "tone(sat(gam(c, 0.8), 1.05), vec3f(0.04, 0.02, -0.02), vec3f(0.06, 0.03, -0.06))"),
        f("polaroid", "Instant Photo", "Retro", "lift(tone(sat(con(c, 0.2), 0.85), vec3f(0.01, 0.03, 0.06), vec3f(0.06, 0.04, -0.06)), 0.07, 0.96)"),
        f("seventies", "Seventies", "Retro", "lift(tone(sat(c, 0.8), vec3f(0.08, 0.03, -0.03), vec3f(0.08, 0.04, -0.12)), 0.05, 0.95)"),
        f("nineties", "Nineties", "Retro", "lift(tone(sat(con(c, 0.3), 1.05), vec3f(-0.01, 0.03, 0.05), vec3f(0.04, -0.01, 0.02)), 0.05, 0.98)"),
        f("faded", "Faded", "Retro", "lift(sat(c, 0.68), 0.12, 0.93)"),
        f("expired", "Expired Film", "Retro", "lift(tone(sat(con(c, 0.3), 0.9), vec3f(0.03, -0.02, 0.09), vec3f(0.03, 0.07, -0.08)), 0.05, 0.96)"),
        f("mono", "Mono", "Black and White", "con(vec3f(luma(c)), 0.2)"),
        f("ink", "Ink", "Black and White", "con(con(vec3f(dot(c, vec3f(0.5, 0.4, 0.1))), 0.9), 0.5)"),
        f("silver", "Silver", "Black and White", "lift(vec3f(luma(c)), 0.05, 0.95) * vec3f(0.97, 1.0, 1.04)"),
        f("sepia", "Sepia", "Black and White", "luma(c) * vec3f(1.12, 0.94, 0.72) + vec3f(0.03, 0.01, 0.0)"),
        f("vaporwave", "Vaporwave", "Style", "tone(sat(con(c, 0.3), 1.2), vec3f(0.14, -0.04, 0.2), vec3f(0.05, 0.02, 0.1))"),
        f("infrared", "Infrared", "Style", "sat(vec3f(c.g * 1.1 + c.r * 0.25, c.r * 0.55 + c.g * 0.15, c.b * 0.9 + c.g * 0.1), 1.15)"),
        f("cross", "Cross Process", "Style", "vec3f(con(c, 0.75).r, con(c, 0.4).g * 1.04, c.b * 0.72 + 0.14)"),
        f("candy", "Candy", "Style", "lift(tone(sat(gam(c, 0.82), 1.35), vec3f(0.08, 0.0, 0.08), vec3f(0.03, 0.0, 0.04)), 0.04, 1.0)"),
    ]
}
