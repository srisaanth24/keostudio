//! Built-in passes used to compose a frame. Each defines `fn fx(uv) -> vec4f`.

/// Brings HDR footage into the range of the canvas.
macro_rules! tone { () => { r#"
fn tone(c: vec3f, mode: f32) -> vec3f {
  var l: vec3f;
  if (mode < 1.5) { // HLG
    let a = 0.17883277; let b = 0.28466892; let k = 0.55991073;
    l = select((exp((c - k) / a) + b) / 12.0, c * c / 3.0, c <= vec3f(0.5)) ;
    l = l * pow(max(dot(l, vec3f(0.2627, 0.678, 0.0593)), 1e-5), 0.2) * 4.9;
  } else { // PQ
    let q = pow(max(c, vec3f(0.0)), vec3f(1.0 / 78.84375));
    l = pow(max(q - 0.8359375, vec3f(0.0)) / (18.8515625 - 18.6875 * q), vec3f(1.0 / 0.1593017578)) * 49.0;
  }
  let m = vec3f(1.6605 * l.r - 0.5876 * l.g - 0.0728 * l.b, -0.1246 * l.r + 1.1329 * l.g - 0.0083 * l.b, -0.0182 * l.r - 0.1006 * l.g + 1.1187 * l.b);
  let x = max(m, vec3f(0.0));
  let y = x * (1.0 + x / 16.0) / (1.0 + x * 0.55);
  return pow(clamp(y * 1.12, vec3f(0.0), vec3f(1.0)), vec3f(1.0 / 2.2));
}
"# } }

/// Places a source picture on the canvas with position, scale, rotation and shutter blur.
/// p: 0-1 size of the fitted picture in canvas pixels, 2 straight alpha, 3 HDR transfer, 4 blend to t_aux, 5 flip h, 6 flip v, 7 samples,
/// 8-15 x, y, sx, sy, rot, opacity, ax, ay at shutter open, 16-23 the same at shutter close.
pub const PLACE: &str = concat!(tone!(), r#"
fn fx(uv: vec2f) -> vec4f {
  let size = vec2f(P(0), P(1)); let n = i32(P(7)); var o = vec4f(0.0);
  for (var i = 0; i < n; i++) {
    let k = select(0.0, (f32(i) + hash(uv * u.res) * 0.9) / f32(n), n > 1);
    let a = mix(u.p[2], u.p[4], k); let b = mix(u.p[3], u.p[5], k);
    let d = (uv - 0.5) * u.res - a.xy; let c = cos(b.x); let s = sin(b.x);
    let q = vec2f(d.x * c + d.y * s, -d.x * s + d.y * c) / max(abs(a.zw), vec2f(1e-4)) + b.zw;
    let e = (size * 0.5 - abs(q)) * abs(a.zw) + 0.5;
    let cover = clamp(e.x, 0.0, 1.0) * clamp(e.y, 0.0, 1.0);
    if (cover <= 0.0) { continue; }
    var t = q / size + 0.5;
    if (P(5) > 0.5) { t.x = 1.0 - t.x; } if (P(6) > 0.5) { t.y = 1.0 - t.y; }
    var v = tex(t);
    if (P(4) > 0.0) { v = mix(v, orig(t), P(4)); }
    if (P(3) > 0.5) { v = vec4f(tone(v.rgb, P(3)), v.a); }
    if (P(2) > 0.5) { v = vec4f(v.rgb * v.a, v.a); }
    o += v * cover * b.y;
  }
  return o / f32(n);
}"#);

/// Places a picture on a plane in space. p: 0-6 as in PLACE, 7 samples, 8-19 and 20-31 the way from a canvas pixel to the picture
/// (three rows of four) at shutter open and close, 32-33 opacity at both, 34 whether it moves, 35 mirrored edges.
pub const SPACE: &str = concat!(tone!(), r#"
fn fx(uv: vec2f) -> vec4f {
  let size = vec2f(P(0), P(1)); let n = i32(P(7)); var o = vec4f(0.0);
  for (var i = 0; i < n; i++) {
    // Every sample also looks at another part of the pixel, which keeps steep surfaces from shimmering.
    let j = fract(f32(i) * vec2f(0.7548777, 0.5698403) + 0.5) - 0.5;
    let k = select(0.0, (f32(i) + hash(uv * u.res) * 0.9) / f32(n), P(34) > 0.5);
    let r0 = mix(u.p[2].xyz, u.p[5].xyz, k); let r1 = mix(u.p[3].xyz, u.p[6].xyz, k); let r2 = mix(u.p[4].xyz, u.p[7].xyz, k);
    let d = vec3f((uv - 0.5) * u.res + j, 1.0); let w = dot(r2, d);
    if (w <= 1e-9) { continue; }
    let q = vec2f(dot(r0, d), dot(r1, d)) / w;
    let gx = max(length((r0.xy - q.x * r2.xy) / w), 1e-6); let gy = max(length((r1.xy - q.y * r2.xy) / w), 1e-6);
    let e = (size * 0.5 - abs(q)) / vec2f(gx, gy) + 0.5;
    var cover = clamp(e.x, 0.0, 1.0) * clamp(e.y, 0.0, 1.0);
    if (P(35) > 0.5) { cover = 1.0; }
    if (cover <= 0.0) { continue; }
    var t = q / size + 0.5;
    if (P(35) > 0.5) { t = 1.0 - abs(2.0 * fract(t * 0.5) - 1.0); }
    if (P(5) > 0.5) { t.x = 1.0 - t.x; } if (P(6) > 0.5) { t.y = 1.0 - t.y; }
    var v = tex(t);
    if (P(4) > 0.0) { v = mix(v, orig(t), P(4)); }
    if (P(3) > 0.5) { v = vec4f(tone(v.rgb, P(3)), v.a); }
    if (P(2) > 0.5) { v = vec4f(v.rgb * v.a, v.a); }
    o += v * cover * mix(P(32), P(33), k);
  }
  return o / f32(n);
}"#);

/// Mode in P(0).
pub const BLEND: &str = r#"
fn bl(b: vec3f, s: vec3f, m: i32) -> vec3f {
  switch m {
    case 1: { return min(b + s, vec3f(1.0)); }
    case 2: { return b + s - b * s; }
    case 3: { return b * s; }
    case 4: { return select(1.0 - 2.0 * (1.0 - b) * (1.0 - s), 2.0 * b * s, b < vec3f(0.5)); }
    case 5: { return (1.0 - 2.0 * s) * b * b + 2.0 * s * b; }
    case 6: { return min(b, s); }
    case 7: { return max(b, s); }
    case 8: { return abs(b - s); }
    default: { return s; }
  }
}
fn fx(uv: vec2f) -> vec4f {
  let b = tex(uv); let s = orig(uv); let m = i32(P(0));
  if (m == 0) { return s + b * (1.0 - s.a); }
  let cb = b.rgb / max(b.a, 1e-4); let cs = s.rgb / max(s.a, 1e-4);
  return vec4f(s.a * (1.0 - b.a) * cs + s.a * b.a * bl(cb, cs, m) + (1.0 - s.a) * b.rgb, s.a + b.a * (1.0 - s.a));
}"#;

/// p: 0-9 sliders, 10 intensity, 11 LUT amount, 12-15 lift, 16-19 gamma, 20-23 gain, 24-47 HSL, 48 use curves, 49 use HSL.
pub const GRADE: &str = r#"
fn rgb2hsl(c: vec3f) -> vec3f { let mx = max(c.r, max(c.g, c.b)); let mn = min(c.r, min(c.g, c.b)); let l = (mx + mn) * 0.5; let d = mx - mn; if (d < 1e-5) { return vec3f(0.0, 0.0, l); } let s = d / (1.0 - abs(2.0 * l - 1.0) + 1e-5); var h = 0.0; if (mx == c.r) { h = (c.g - c.b) / d; h = h - 6.0 * floor(h / 6.0); } else if (mx == c.g) { h = (c.b - c.r) / d + 2.0; } else { h = (c.r - c.g) / d + 4.0; } return vec3f(h * 60.0, s, l); }
fn hsl2rgb(c: vec3f) -> vec3f { let h = (c.x - 360.0 * floor(c.x / 360.0)) / 60.0; let k = (1.0 - abs(2.0 * c.z - 1.0)) * c.y; let r = clamp(vec3f(abs(h - 3.0) - 1.0, 2.0 - abs(h - 2.0), 2.0 - abs(h - 4.0)), vec3f(0.0), vec3f(1.0)); return c.z + k * (r - 0.5); }
fn fx(uv: vec2f) -> vec4f {
  let s = tex(uv); if (s.a <= 0.0) { return s; }
  let base = s.rgb / s.a; var c = base;
  c = pow(max(c, vec3f(0.0)), vec3f(2.2)) * exp2(P(0));
  let t = P(4) / 100.0; let g = P(5) / 100.0;
  c *= vec3f(1.0 + t * 0.38 + g * 0.1, 1.0 - g * 0.22 + t * 0.03, 1.0 - t * 0.42 + g * 0.1);
  c = pow(max(c, vec3f(0.0)), vec3f(1.0 / 2.2));
  var l = luma(c);
  c += c * (P(7) / 100.0) * 0.75 * pow(1.0 - clamp(l, 0.0, 1.0), 3.0) + (P(7) / 100.0) * 0.10 * pow(1.0 - clamp(l, 0.0, 1.0), 4.0) * smoothstep(0.0, 0.1, l);
  let hi = smoothstep(0.4, 1.0, l); c = mix(c, select(1.0 - (1.0 - c) * (1.0 - P(6) / 100.0 * 0.55), c * (1.0 + P(6) / 100.0 * 0.4), P(6) < 0.0), hi);
  c += (P(8) / 100.0) * 0.18 * smoothstep(0.55, 1.0, l) + (P(9) / 100.0) * 0.14 * (1.0 - smoothstep(0.0, 0.45, l));
  let k = 1.0 + P(1) / 100.0 * select(0.7, 1.1, P(1) > 0.0); c = (c - 0.45) * k + 0.45;
  let lift = u.p[3]; let gm = u.p[4]; let gn = u.p[5];
  c = c * (1.0 + (gn.rgb + gn.a) * 0.6); c += (lift.rgb + lift.a) * 0.28 * (1.0 - clamp(c, vec3f(0.0), vec3f(1.0)));
  c = pow(max(c, vec3f(0.0)), 1.0 / max(vec3f(1.0) + (gm.rgb + gm.a) * 0.7, vec3f(0.1)));
  l = luma(c); let mx = max(c.r, max(c.g, c.b)); let mn = min(c.r, min(c.g, c.b)); let sat = clamp((mx - mn) / max(mx, 1e-3), 0.0, 1.0);
  c = mix(vec3f(l), c, max(1.0 + P(2) / 100.0 + P(3) / 100.0 * (1.0 - sat) * 0.9, 0.0));
  if (P(49) > 0.5) {
    var h = rgb2hsl(clamp(c, vec3f(0.0), vec3f(1.0))); var centers = array<f32, 9>(0.0, 30.0, 60.0, 120.0, 180.0, 240.0, 275.0, 315.0, 360.0); var a = vec3f(0.0);
    for (var i = 0; i < 8; i++) { if (h.x >= centers[i] && h.x <= centers[i + 1]) { let f = smoothstep(0.0, 1.0, (h.x - centers[i]) / (centers[i + 1] - centers[i])); let j = (i + 1) % 8; a = mix(vec3f(P(24 + i * 3), P(25 + i * 3), P(26 + i * 3)), vec3f(P(24 + j * 3), P(25 + j * 3), P(26 + j * 3)), f); } }
    a = a / 100.0 * smoothstep(0.02, 0.2, h.y); h.x += a.x * 45.0; h.y = clamp(h.y * (1.0 + a.y), 0.0, 1.0); h.z = clamp(h.z + a.z * 0.25 * h.y, 0.0, 1.0); c = hsl2rgb(h);
  }
  c = clamp(c, vec3f(0.0), vec3f(1.0));
  if (P(48) > 0.5) { let q = c * (255.0 / 256.0) + 0.5 / 256.0; c = vec3f(textureSampleLevel(t_curve, samp, vec2f(q.r, 0.5), 0.0).r, textureSampleLevel(t_curve, samp, vec2f(q.g, 0.5), 0.0).g, textureSampleLevel(t_curve, samp, vec2f(q.b, 0.5), 0.0).b); }
  if (P(11) > 0.0) { let n = f32(textureDimensions(t_lut).x); c = mix(c, textureSampleLevel(t_lut, samp, c * ((n - 1.0) / n) + 0.5 / n, 0.0).rgb, P(11)); }
  return vec4f(mix(base, c, P(10)) * s.a, s.a);
}"#;

/// Adds one shape to a mask. p: 0 shape, 1 mode, 2 inverted, 3 opacity, 4-7 centre and size in canvas pixels, 8 rotation, 9 feather, 10 radius, 11 points, 12 first; points from 16.
pub const MASK: &str = r#"
fn pt(i: i32) -> vec2f { return vec2f(P(16 + i * 2), P(17 + i * 2)); }
fn fx(uv: vec2f) -> vec4f {
  let d0 = (uv - 0.5) * u.res - vec2f(P(4), P(5)); let c = cos(P(8)); let s = sin(P(8));
  let q = vec2f(d0.x * c + d0.y * s, -d0.x * s + d0.y * c); let hs = vec2f(P(6), P(7)) * 0.5; var d = 0.0;
  if (P(0) < 0.5) { let r = min(P(10), min(hs.x, hs.y)); let e = abs(q) - hs + r; d = length(max(e, vec2f(0.0))) + min(max(e.x, e.y), 0.0) - r; }
  else if (P(0) < 1.5) { let k = length(q / hs); let m = length(q / (hs * hs)); d = select(k * (k - 1.0) / max(m, 1e-6), -min(hs.x, hs.y), k < 1e-4); }
  else { let n = i32(P(11)); d = 1e9; var sg = 1.0; var j = n - 1; for (var i = 0; i < n; i++) { let a = pt(i); let b = pt(j); let e = b - a; let w = q - a; let v = w - e * clamp(dot(w, e) / max(dot(e, e), 1e-6), 0.0, 1.0); d = min(d, dot(v, v)); let x = q.y >= a.y; let y = q.y < b.y; let z = e.x * w.y > e.y * w.x; if ((x && y && z) || (!x && !y && !z)) { sg = -sg; } j = i; } d = sg * sqrt(d); }
  let f = max(P(9), 1.0); var m = 1.0 - smoothstep(-f * 0.5, f * 0.5, d);
  if (P(2) > 0.5) { m = 1.0 - m; } m *= P(3);
  let o = select(tex(uv).r, select(0.0, 1.0, P(1) > 0.5), P(12) > 0.5); var r = 0.0;
  if (P(1) < 0.5) { r = max(o, m); } else if (P(1) < 1.5) { r = o * (1.0 - m); } else { r = o * m; }
  return vec4f(r, r, r, 1.0);
}"#;
pub const APPLY_MASK: &str = "fn fx(uv: vec2f) -> vec4f { return tex(uv) * matte(uv); }";
/// Adjustment layer: canvas in t_src, processed copy in t_aux, optional mask.
pub const ADJUST: &str = "fn fx(uv: vec2f) -> vec4f { return mix(tex(uv), orig(uv), P(0) * mix(1.0, matte(uv), P(1))); }";
/// Coloured, offset copy of a layer's alpha, for shadows and glows. p: 0 colour, 1-2 offset px, 3 strength.
pub const TINT: &str = "fn fx(uv: vec2f) -> vec4f { let a = texb(uv - vec2f(P(1), P(2)) / u.res).a * P(3); return vec4f(col(P(0)) * a, a); }";
pub const GAUSS_X: &str = "fn fx(uv: vec2f) -> vec4f { return gauss(uv, vec2f(1.0, 0.0), P(0)); }";
pub const GAUSS_Y: &str = "fn fx(uv: vec2f) -> vec4f { return gauss(uv, vec2f(0.0, 1.0), P(0)); }";
/// Put t_aux over t_src; P(0) scales the lower layer.
pub const OVER: &str = "fn fx(uv: vec2f) -> vec4f { let s = orig(uv); return s + min(tex(uv) * P(0), vec4f(1.0)) * (1.0 - s.a); }";
pub const SOLID: &str = "fn fx(uv: vec2f) -> vec4f { return vec4f(col(P(0)), 1.0) * P(1); }";
/// Final 8-bit output with dithering so gradients do not band.
pub const OUTPUT: &str = "fn fx(uv: vec2f) -> vec4f { let c = tex(uv); let d = (hash3(vec3f(uv * u.res, u.time)) - 0.5) / 255.0; return vec4f(clamp(c.rgb + d * step(0.004, c.r + c.g + c.b), vec3f(0.0), vec3f(1.0)), 1.0); }";
