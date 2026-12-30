//! Built-in effects. Shader helpers (`tex`, `orig`, `matte`, `P`, `px`, `hash`, `noise`, `luma`, `col`) come from the renderer prelude.
//! Colours are premultiplied. Pixel parameters are in 1080p pixels, so previews and exports match.
use super::{EffectDef, ParamDef, ParamKind};

pub(super) fn s(id: &str, name: &str, min: f64, max: f64, default: f64, unit: &str) -> ParamDef {
    ParamDef { id: id.into(), name: name.into(), min, max, default, unit: unit.into(), kind: ParamKind::Slider, before: None }
}
pub(super) fn t(id: &str, name: &str, on: bool) -> ParamDef {
    ParamDef { id: id.into(), name: name.into(), min: 0.0, max: 1.0, default: on as i32 as f64, unit: String::new(), kind: ParamKind::Toggle, before: None }
}
pub(super) fn c(id: &str, name: &str, rgb: u32) -> ParamDef {
    ParamDef { id: id.into(), name: name.into(), min: 0.0, max: 16777215.0, default: rgb as f64, unit: String::new(), kind: ParamKind::Color, before: None }
}
pub(super) fn e(id: &str, name: &str, category: &str, description: &str, params: Vec<ParamDef>, passes: &[&str]) -> EffectDef {
    EffectDef { id: id.into(), name: name.into(), category: category.into(), description: description.into(), params, passes: passes.iter().map(|p| p.to_string()).collect(), needs_matte: false, wants_matte: false, plugin: None, group: "effect".into() }
}

/// One axis of a Gaussian. `r` is an expression for the radius in 1080p pixels.
fn gauss(axis: &str, r: &str) -> String {
    format!("fn fx(uv: vec2f) -> vec4f {{ return gauss(uv, {axis}, {r}); }}")
}

pub fn all() -> Vec<EffectDef> {
    let gx = gauss("vec2f(1.0,0.0)", "P(0)");
    let gy = gauss("vec2f(0.0,1.0)", "P(0)");
    let mix_strength = |k: &str| format!("fn fx(uv: vec2f) -> vec4f {{ return mix(orig(uv), tex(uv), {k}); }}");
    let glow_pick = "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let l = luma(c.rgb); return vec4f(c.rgb * smoothstep(P(2) - 0.12, P(2) + 0.12, l), 0.0); }";
    let (glx, gly) = (gauss("vec2f(1.0,0.0)", "P(1)"), gauss("vec2f(0.0,1.0)", "P(1)"));
    let glow_mix = "fn fx(uv: vec2f) -> vec4f { let o = orig(uv); let g = tex(uv).rgb * P(0) * 1.6 * col(P(3)); return vec4f(1.0 - (1.0 - min(o.rgb, vec3f(1.0))) * (1.0 - min(g, vec3f(1.0))), max(o.a, luma(g) * 0.0 + o.a)); }";

    let mut v = vec![
        // Blur
        e("gaussian_blur", "Gaussian Blur", "Blur", "Smooth, even blur", vec![s("radius", "Radius", 0.0, 120.0, 14.0, "px"), s("mix", "Mix", 0.0, 1.0, 1.0, "")], &[&gx, &gy, &mix_strength("P(1)")]),
        e("directional_blur", "Directional Blur", "Blur", "Blur along one angle", vec![s("length", "Length", 0.0, 300.0, 50.0, "px"), s("angle", "Angle", -180.0, 180.0, 0.0, "°")],
          &["fn fx(uv: vec2f) -> vec4f { let a = radians(P(1)); let d = vec2f(cos(a), sin(a)) * px(P(0)); var c = vec4f(0.0); for (var i = 0; i < 40; i++) { c += tex(uv + d * ((f32(i) + 0.5) / 40.0 - 0.5)); } return c / 40.0; }"]),
        e("motion_blur", "Motion Blur", "Blur", "Streaks that pulse with movement across the frame", vec![s("intensity", "Intensity", 0.0, 1.0, 0.5, ""), s("angle", "Angle", -180.0, 180.0, 0.0, "°"), s("samples", "Samples", 4.0, 64.0, 24.0, "")],
          &["fn fx(uv: vec2f) -> vec4f { let a = radians(P(1)); let d = vec2f(cos(a), sin(a)) * px(P(0) * 160.0); let n = i32(P(2)); var c = vec4f(0.0); var w = 0.0; for (var i = 0; i < n; i++) { let x = (f32(i) + 0.5) / f32(n) - 0.5; let k = 1.0 - abs(x) * 1.4; c += tex(uv + d * x) * k; w += k; } return c / w; }"]),
        e("radial_blur", "Radial Blur", "Blur", "Spin blur around a point", vec![s("amount", "Amount", 0.0, 60.0, 12.0, "°"), s("center_x", "Center X", 0.0, 1.0, 0.5, ""), s("center_y", "Center Y", 0.0, 1.0, 0.5, "")],
          &["fn fx(uv: vec2f) -> vec4f { let c = vec2f(P(1), P(2)); let asp = vec2f(u.res.x / u.res.y, 1.0); let d = (uv - c) * asp; var o = vec4f(0.0); for (var i = 0; i < 40; i++) { let a = radians(P(0)) * ((f32(i) + 0.5) / 40.0 - 0.5); o += tex(c + vec2f(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a)) / asp); } return o / 40.0; }"]),
        e("zoom_blur", "Zoom Blur", "Blur", "Blur outwards from a point", vec![s("amount", "Amount", 0.0, 1.0, 0.25, ""), s("center_x", "Center X", 0.0, 1.0, 0.5, ""), s("center_y", "Center Y", 0.0, 1.0, 0.5, "")],
          &["fn fx(uv: vec2f) -> vec4f { let c = vec2f(P(1), P(2)); var o = vec4f(0.0); for (var i = 0; i < 40; i++) { o += tex(c + (uv - c) * (1.0 - P(0) * (f32(i) + hash(uv * u.res)) / 40.0)); } return o / 40.0; }"]),
        e("tilt_shift", "Tilt Shift", "Blur", "Miniature look with a sharp band", vec![s("radius", "Blur", 0.0, 60.0, 16.0, "px"), s("center", "Focus Position", 0.0, 1.0, 0.55, ""), s("range", "Focus Range", 0.02, 0.8, 0.22, "")],
          &["fn fx(uv: vec2f) -> vec4f { let r = P(0) * smoothstep(P(2) * 0.5, P(2) * 0.5 + 0.3, abs(uv.y - P(1))); return gauss(uv, vec2f(1.0, 0.0), r); }", "fn fx(uv: vec2f) -> vec4f { let r = P(0) * smoothstep(P(2) * 0.5, P(2) * 0.5 + 0.3, abs(uv.y - P(1))); return gauss(uv, vec2f(0.0, 1.0), r); }"]),
        // Light
        e("glow", "Cinematic Glow", "Light", "Soft bloom from the highlights", vec![s("intensity", "Intensity", 0.0, 2.0, 0.65, ""), s("radius", "Radius", 0.0, 120.0, 24.0, "px"), s("threshold", "Threshold", 0.0, 1.0, 0.6, ""), c("color", "Color", 0xffe6c8)], &[glow_pick, &glx, &gly, glow_mix]),
        e("light_leak", "Light Leak", "Light", "Drifting warm film leak", vec![s("intensity", "Intensity", 0.0, 1.0, 0.55, ""), s("speed", "Speed", 0.0, 3.0, 0.6, ""), c("color", "Color", 0xff7a2e)],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let t = u.time * P(1); let a = smoothstep(0.75, 0.0, distance(uv, vec2f(1.05 + 0.18 * sin(t * 0.7), 0.3 + 0.35 * sin(t)))); let b = smoothstep(0.6, 0.0, distance(uv, vec2f(-0.08 + 0.12 * cos(t * 0.9), 0.75 + 0.2 * cos(t * 0.6)))); let g = (a * col(P(2)) + b * col(P(2)).rbg * 0.6) * P(0); return vec4f(1.0 - (1.0 - min(c.rgb, vec3f(1.0))) * (1.0 - g * c.a), c.a); }"]),
        e("lens_flare", "Lens Flare", "Light", "Anamorphic streak and ghosts", vec![s("intensity", "Intensity", 0.0, 2.0, 0.8, ""), s("x", "Position X", 0.0, 1.0, 0.7, ""), s("y", "Position Y", 0.0, 1.0, 0.3, ""), c("color", "Color", 0x7fb4ff)],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let asp = vec2f(u.res.x / u.res.y, 1.0); let p = vec2f(P(1), P(2)); let d = (uv - p) * asp; let k = col(P(3)); var g = k * 0.012 / (dot(d, d) + 0.012) ; g += k * exp(-abs(d.y) * 90.0) * exp(-abs(d.x) * 1.8) * 0.8; for (var i = 1; i < 5; i++) { let q = mix(p, vec2f(1.0) - p, f32(i) * 0.3); let r = distance(uv * asp, q * asp); g += k.gbr * smoothstep(0.03 * f32(i) + 0.01, 0.03 * f32(i), r) * 0.09; } g *= P(0); return vec4f(c.rgb + g * c.a * (1.0 - c.rgb * 0.6), c.a); }"]),
        e("god_rays", "Light Rays", "Light", "Volumetric rays from the highlights", vec![s("intensity", "Intensity", 0.0, 2.0, 0.7, ""), s("length", "Length", 0.0, 1.0, 0.5, ""), s("x", "Source X", 0.0, 1.0, 0.5, ""), s("y", "Source Y", 0.0, 1.0, 0.1, "")],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let p = vec2f(P(2), P(3)); var g = vec3f(0.0); for (var i = 0; i < 48; i++) { let f = (f32(i) + hash(uv * u.res)) / 48.0; let q = tex(mix(uv, p, f * P(1))).rgb; g += q * smoothstep(0.6, 0.95, luma(q)) * (1.0 - f); } g = g / 20.0 * P(0); return vec4f(1.0 - (1.0 - min(c.rgb, vec3f(1.0))) * (1.0 - min(g, vec3f(1.0)) * c.a), c.a); }"]),
        // Film
        e("film_grain", "Film Grain", "Film", "Organic moving grain", vec![s("amount", "Amount", 0.0, 1.0, 0.25, ""), s("size", "Size", 1.0, 6.0, 1.6, "px")],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let q = floor(uv * u.res / max(P(1) * unit(), 1.0)); let n = hash3(vec3f(q, floor(u.time * 24.0))) + hash3(vec3f(q + 17.0, floor(u.time * 24.0) + 3.0)) - 1.0; let l = luma(c.rgb); return vec4f(c.rgb + n * P(0) * 0.32 * (1.0 - abs(l - 0.45)) * c.a, c.a); }"]),
        e("noise", "Noise", "Film", "Coloured digital noise", vec![s("amount", "Amount", 0.0, 1.0, 0.2, ""), t("color", "Colour", true)],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let q = floor(uv * u.res); let s = floor(u.time * 30.0); let n = vec3f(hash3(vec3f(q, s)), hash3(vec3f(q + 31.0, s)), hash3(vec3f(q + 57.0, s))) - 0.5; return vec4f(c.rgb + mix(vec3f(n.x), n, P(1)) * P(0) * c.a, c.a); }"]),
        e("vignette", "Vignette", "Film", "Darken the edges", vec![s("amount", "Amount", -1.0, 1.0, 0.45, ""), s("size", "Size", 0.1, 1.5, 0.75, ""), s("softness", "Softness", 0.05, 1.0, 0.55, "")],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let d = length((uv - 0.5) * vec2f(1.15, 1.0)) * 1.41421; let v = smoothstep(P(1) - P(2) * 0.5, P(1) + P(2) * 0.5, d); return vec4f(c.rgb * (1.0 - v * P(0)), c.a); }"]),
        e("old_film", "Old Film", "Film", "Scratches, flicker and dust", vec![s("amount", "Amount", 0.0, 1.0, 0.6, ""), s("sepia", "Sepia", 0.0, 1.0, 0.5, "")],
          &["fn fx(uv0: vec2f) -> vec4f { let f = floor(u.time * 14.0); let uv = uv0 + vec2f(0.0, (hash(vec2f(f, 3.0)) - 0.5) * 0.006 * P(0)); let c = tex(uv); var g = mix(c.rgb, luma(c.rgb) * vec3f(1.08, 0.92, 0.7), P(1)); g *= 1.0 - (hash(vec2f(f, 9.0)) * 0.22) * P(0); let sx = hash(vec2f(f, 1.0)); g += step(abs(uv.x - sx), 0.0007) * 0.35 * P(0) * c.a; let q = floor(uv * vec2f(u.res.x / u.res.y, 1.0) * 90.0); let dst = step(0.9985, hash(q + f)); g = mix(g, vec3f(0.06) * c.a, dst * P(0)); return vec4f(g, c.a); }"]),
        e("vhs", "VHS", "Film", "Tape tracking, bleed and scanlines", vec![s("amount", "Amount", 0.0, 1.0, 0.55, ""), s("scanlines", "Scanlines", 0.0, 1.0, 0.4, "")],
          &["fn fx(uv: vec2f) -> vec4f { let f = floor(u.time * 24.0); let w = noise(vec2f(uv.y * 14.0, u.time * 3.0)) - 0.5; let band = smoothstep(0.96, 1.0, sin(uv.y * 3.0 + u.time * 1.3)); let o = vec2f((w * 0.006 + band * 0.03 * (hash(vec2f(floor(uv.y * 240.0), f)) - 0.5)) * P(0), 0.0); let q = uv + o; let b = px(vec2f(5.0, 0.0).x) * P(0); let c = tex(q); var r = vec3f(tex(q + vec2f(b.x, 0.0)).r, c.g, tex(q - vec2f(b.x, 0.0)).b); r *= 1.0 - P(1) * 0.35 * (0.5 + 0.5 * sin(uv.y * 1500.0)); r += (hash3(vec3f(floor(uv * u.res * 0.5), f)) - 0.5) * 0.12 * P(0) * c.a; return vec4f(r, c.a); }"]),
        e("letterbox", "Letterbox", "Film", "Cinematic bars", vec![s("ratio", "Aspect Ratio", 1.0, 3.0, 2.39, ":1"), s("open", "Open", 0.0, 1.0, 0.0, "")],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let a = u.res.x / u.res.y; let h = min(a / P(0), 1.0); let keep = mix(h, 1.0, P(1)); if (abs(uv.y - 0.5) * 2.0 > keep) { return vec4f(0.0, 0.0, 0.0, 1.0); } return c; }"]),
        // Stylize
        e("sharpen", "Sharpen", "Stylize", "Unsharp mask", vec![s("amount", "Amount", 0.0, 3.0, 0.8, ""), s("radius", "Radius", 0.5, 6.0, 1.5, "px")],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let d = px(P(1)); let b = (tex(uv + vec2f(d.x, 0.0)) + tex(uv - vec2f(d.x, 0.0)) + tex(uv + vec2f(0.0, d.y)) + tex(uv - vec2f(0.0, d.y))) * 0.25; return vec4f(clamp(c.rgb + (c.rgb - b.rgb) * P(0), vec3f(0.0), vec3f(max(c.a, 0.0))), c.a); }"]),
        e("pixelate", "Pixelate", "Stylize", "Mosaic blocks", vec![s("size", "Block Size", 2.0, 160.0, 24.0, "px")],
          &["fn fx(uv: vec2f) -> vec4f { let q = px(P(0)); return tex((floor(uv / q) + 0.5) * q); }"]),
        e("posterize", "Posterize", "Stylize", "Fewer tonal steps", vec![s("levels", "Levels", 2.0, 24.0, 6.0, "")],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let a = max(c.a, 0.0001); let n = floor(P(0)); return vec4f(floor(c.rgb / a * n + 0.5) / n * a, c.a); }"]),
        e("halftone", "Halftone", "Stylize", "Comic dot print", vec![s("size", "Dot Size", 3.0, 40.0, 10.0, "px"), s("mix", "Mix", 0.0, 1.0, 1.0, "")],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let s = P(0) * unit(); let p = uv * u.res; let r = vec2f(p.x * 0.7071 - p.y * 0.7071, p.x * 0.7071 + p.y * 0.7071) / s; let d = length(fract(r) - 0.5); let l = luma(c.rgb) / max(c.a, 0.001); let k = smoothstep(0.05, -0.05, d - sqrt(clamp(1.0 - l, 0.0, 1.0)) * 0.7); let o = mix(vec3f(0.98, 0.95, 0.93), vec3f(0.05), k) * c.a; return vec4f(mix(c.rgb, o, P(1)), c.a); }"]),
        e("edge_glow", "Neon Edges", "Stylize", "Glowing outlines", vec![s("intensity", "Intensity", 0.0, 4.0, 1.6, ""), c("color", "Color", 0x35e0d0), s("mix", "Keep Image", 0.0, 1.0, 0.35, "")],
          &["fn fx(uv: vec2f) -> vec4f { let d = px(1.5); let c = tex(uv); let gx = luma(tex(uv + vec2f(d.x, 0.0)).rgb) - luma(tex(uv - vec2f(d.x, 0.0)).rgb); let gy = luma(tex(uv + vec2f(0.0, d.y)).rgb) - luma(tex(uv - vec2f(0.0, d.y)).rgb); let e = clamp(length(vec2f(gx, gy)) * P(0) * 3.0, 0.0, 1.0); return vec4f(c.rgb * P(2) + col(P(1)) * e * c.a, c.a); }"]),
        e("oil_paint", "Oil Paint", "Stylize", "Painterly smoothing", vec![s("radius", "Brush Size", 1.0, 8.0, 4.0, "px")],
          &["fn fx(uv: vec2f) -> vec4f { var best = vec4f(0.0); var bv = 1e9; let r = 4; for (var k = 0; k < 4; k++) { let sx = select(-1.0, 1.0, (k & 1) == 1); let sy = select(-1.0, 1.0, k > 1); var m = vec4f(0.0); var q = vec3f(0.0); for (var i = 0; i <= r; i++) { for (var j = 0; j <= r; j++) { let c = tex(uv + px(P(0) * 0.5) * vec2f(f32(i) * sx, f32(j) * sy)); m += c; q += c.rgb * c.rgb; } } m /= 25.0; let va = q / 25.0 - m.rgb * m.rgb; let s = va.x + va.y + va.z; if (s < bv) { bv = s; best = m; } } return best; }"]),
        e("invert", "Invert", "Stylize", "Negative image", vec![s("mix", "Mix", 0.0, 1.0, 1.0, "")], &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); return vec4f(mix(c.rgb, vec3f(c.a) - c.rgb, P(0)), c.a); }"]),
        // Color
        e("black_white", "Black & White", "Color", "Monochrome with contrast", vec![s("mix", "Mix", 0.0, 1.0, 1.0, ""), s("contrast", "Contrast", 0.5, 2.0, 1.15, "")],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let g = clamp((luma(c.rgb) - 0.5 * c.a) * P(1) + 0.5 * c.a, 0.0, c.a); return vec4f(mix(c.rgb, vec3f(g), P(0)), c.a); }"]),
        e("duotone", "Duotone", "Color", "Map tones to two colours", vec![c("shadows", "Shadows", 0x1b1464), c("highlights", "Highlights", 0xffc48a), s("mix", "Mix", 0.0, 1.0, 1.0, "")],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let l = clamp(luma(c.rgb) / max(c.a, 0.001), 0.0, 1.0); return vec4f(mix(c.rgb, mix(col(P(0)), col(P(1)), l) * c.a, P(2)), c.a); }"]),
        e("color_shift", "Hue Shift", "Color", "Rotate every hue", vec![s("hue", "Hue", -180.0, 180.0, 40.0, "°"), s("speed", "Cycle Speed", 0.0, 2.0, 0.0, "")],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let a = radians(P(0) + u.time * P(1) * 360.0); let k = vec3f(0.57735); return vec4f(clamp(c.rgb * cos(a) + cross(k, c.rgb) * sin(a) + k * dot(k, c.rgb) * (1.0 - cos(a)), vec3f(0.0), vec3f(c.a)), c.a); }"]),
        // Distortion
        e("chromatic_aberration", "Chromatic Aberration", "Distortion", "Split colour channels at the edges", vec![s("amount", "Amount", 0.0, 40.0, 7.0, "px"), t("radial", "Radial", true)],
          &["fn fx(uv: vec2f) -> vec4f { let d = select(px(vec2f(P(0), 0.0).x) * vec2f(1.0, 0.0), (uv - 0.5) * px(P(0)) * 2.0, P(1) > 0.5); let c = tex(uv); let r = tex(uv + d); let b = tex(uv - d); return vec4f(r.r, c.g, b.b, max(c.a, max(r.a, b.a))); }"]),
        e("lens_distortion", "Lens Distortion", "Distortion", "Bulge or pinch like a wide lens", vec![s("amount", "Amount", -1.0, 1.0, 0.3, ""), s("zoom", "Zoom", 0.5, 2.0, 1.0, "")],
          &["fn fx(uv: vec2f) -> vec4f { let asp = vec2f(u.res.x / u.res.y, 1.0); let d = (uv - 0.5) * asp / P(1); let r = dot(d, d); let q = d * (1.0 + P(0) * r) / (1.0 + max(P(0), 0.0) * 0.25) / asp + 0.5; return texb(q); }"]),
        e("wave", "Wave", "Distortion", "Rippling displacement", vec![s("amount", "Amount", 0.0, 80.0, 14.0, "px"), s("frequency", "Frequency", 1.0, 40.0, 8.0, ""), s("speed", "Speed", 0.0, 5.0, 1.0, "")],
          &["fn fx(uv: vec2f) -> vec4f { let a = px(P(0)); let t = u.time * P(2) * 6.2831; return tex(uv + vec2f(sin(uv.y * P(1) * 6.2831 + t) * a.x, cos(uv.x * P(1) * 4.0 + t * 0.8) * a.y * 0.5)); }"]),
        e("glitch", "Glitch", "Distortion", "Digital block displacement", vec![s("intensity", "Intensity", 0.0, 1.0, 0.5, ""), s("speed", "Speed", 1.0, 30.0, 12.0, "")],
          &["fn fx(uv: vec2f) -> vec4f { let t = floor(u.time * P(1)); let row = floor(uv.y * (6.0 + 22.0 * hash(vec2f(t, 1.0)))); let on = step(1.0 - P(0) * 0.6, hash(vec2f(row, t))); let sh = (hash(vec2f(row, t + 5.0)) - 0.5) * 0.25 * P(0) * on; let q = vec2f(uv.x + sh, uv.y); let s = 0.012 * P(0) * (0.3 + on); let c = tex(q); return vec4f(tex(q + vec2f(s, 0.0)).r, c.g, tex(q - vec2f(s, 0.0)).b, c.a); }"]),
        e("mirror", "Mirror", "Distortion", "Reflect one half onto the other", vec![t("vertical", "Vertical", false), t("flip", "Swap Side", false)],
          &["fn fx(uv: vec2f) -> vec4f { var q = uv; let f = P(1) > 0.5; if (P(0) > 0.5) { if ((q.y > 0.5) != f) { q.y = 1.0 - q.y; } } else { if ((q.x > 0.5) != f) { q.x = 1.0 - q.x; } } return tex(q); }"]),
        e("kaleidoscope", "Kaleidoscope", "Distortion", "Repeating radial segments", vec![s("segments", "Segments", 2.0, 24.0, 6.0, ""), s("rotation", "Rotation", -180.0, 180.0, 0.0, "°")],
          &["fn fx(uv: vec2f) -> vec4f { let asp = vec2f(u.res.x / u.res.y, 1.0); let d = (uv - 0.5) * asp; let n = 6.28318 / floor(P(0)); var a = atan2(d.y, d.x) + radians(P(1)); a = abs((a - n * floor(a / n)) - n * 0.5); return tex(abs(fract((vec2f(cos(a), sin(a)) * length(d) / asp + 0.5) * 0.5) * 2.0 - 1.0 + 1e-4)); }"]),
        // Motion
        e("camera_shake", "Camera Shake", "Motion Shake", "Handheld movement", vec![s("amount", "Amount", 0.0, 100.0, 16.0, "px"), s("speed", "Speed", 0.1, 12.0, 3.0, ""), s("rotation", "Rotation", 0.0, 8.0, 0.6, "°")],
          &["fn fx(uv: vec2f) -> vec4f { let t = u.time * P(1); let o = vec2f(noise(vec2f(t, 1.3)) - 0.5, noise(vec2f(t, 7.9)) - 0.5) * 2.0 * px(P(0)); let a = radians((noise(vec2f(t, 4.4)) - 0.5) * 2.0 * P(2)); let asp = vec2f(u.res.x / u.res.y, 1.0); let z = 1.0 + 2.2 * max(px(P(0)).x, px(P(0)).y) + radians(P(2)) * 0.9; let d = (uv - 0.5) * asp / z; return tex(vec2f(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a)) / asp + 0.5 + o); }"]),
        e("pulse", "Beat Pulse", "Motion", "Rhythmic zoom punch", vec![s("amount", "Amount", 0.0, 0.5, 0.08, ""), s("bpm", "Tempo", 40.0, 220.0, 120.0, "bpm")],
          &["fn fx(uv: vec2f) -> vec4f { let b = fract(u.time * P(1) / 60.0); let z = 1.0 + P(0) * exp(-b * 6.0); return tex((uv - 0.5) / z + 0.5); }"]),
        e("strobe", "Strobe", "Motion", "Flashing exposure", vec![s("rate", "Rate", 1.0, 20.0, 6.0, "Hz"), s("intensity", "Intensity", 0.0, 1.0, 0.5, "")],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let k = step(0.5, fract(u.time * P(0))) * P(1); return vec4f(mix(c.rgb, vec3f(c.a), k), c.a); }"]),
        // Keying
        e("chroma_key", "Chroma Key", "Keying", "Remove a green or blue screen", vec![c("color", "Key Color", 0x00c040), s("tolerance", "Tolerance", 0.0, 1.0, 0.32, ""), s("softness", "Softness", 0.01, 0.6, 0.12, ""), s("spill", "Spill Removal", 0.0, 1.0, 0.7, "")],
          &["fn cc(c: vec3f) -> vec2f { return vec2f(-0.1687 * c.r - 0.3313 * c.g + 0.5 * c.b, 0.5 * c.r - 0.4187 * c.g - 0.0813 * c.b); }\nfn fx(uv: vec2f) -> vec4f { let c = tex(uv); let r = c.rgb / max(c.a, 0.001); let k = col(P(0)); let d = distance(cc(r), cc(k)); let a = smoothstep(P(1) * 0.7, P(1) * 0.7 + P(2), d); var o = r; if (k.g > k.b) { o.g = mix(o.g, min(o.g, max(o.r, o.b)), P(3)); } else { o.b = mix(o.b, min(o.b, max(o.r, o.g)), P(3)); } return vec4f(o * a * c.a, a * c.a); }"]),
        e("luma_key", "Luma Key", "Keying", "Remove dark or bright areas", vec![s("threshold", "Threshold", 0.0, 1.0, 0.15, ""), s("softness", "Softness", 0.01, 0.6, 0.1, ""), t("invert", "Remove Brights", false)],
          &["fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let l = luma(c.rgb) / max(c.a, 0.001); var a = smoothstep(P(0), P(0) + P(1), l); if (P(2) > 0.5) { a = 1.0 - a; } return c * a; }"]),
    ];
    let mut rb = e("remove_background", "Remove Background", "Keying", "Cut out people using on-device segmentation", vec![s("feather", "Feather", 0.0, 1.0, 0.25, ""), t("invert", "Keep Background", false)],
        &["fn fx(uv: vec2f) -> vec4f { var m = 0.0; let d = px(1.0 + P(0) * 5.0); for (var i = -1; i <= 1; i++) { for (var j = -1; j <= 1; j++) { m += matte(uv + vec2f(f32(i), f32(j)) * d); } } m = smoothstep(0.25, 0.75, m / 9.0); if (P(1) > 0.5) { m = 1.0 - m; } return tex(uv) * m; }"]);
    rb.needs_matte = true;
    v.push(rb);
    let mut bb = e("background_blur", "Background Blur", "Blur", "Keep people sharp and blur what is behind them", vec![s("radius", "Radius", 0.0, 80.0, 22.0, "px"), s("feather", "Edge Feather", 0.0, 1.0, 0.3, "")],
        &["fn fx(uv: vec2f) -> vec4f { let k = 1.0 - matte(uv) * 0.98; let c = tex(uv); return vec4f(c.rgb * k, k); }",
          "fn fx(uv: vec2f) -> vec4f { return gauss(uv, vec2f(1.0, 0.0), P(0)); }", "fn fx(uv: vec2f) -> vec4f { return gauss(uv, vec2f(0.0, 1.0), P(0)); }",
          "fn fx(uv: vec2f) -> vec4f { let b = tex(uv); let o = orig(uv); let m = smoothstep(0.5 - 0.1 - P(1) * 0.4, 0.5 + 0.1 + P(1) * 0.4, matte(uv)); return vec4f(mix(b.rgb / max(b.a, 0.001) * o.a, o.rgb, m), o.a); }"]);
    bb.needs_matte = true;
    v.push(bb);
    v
}
