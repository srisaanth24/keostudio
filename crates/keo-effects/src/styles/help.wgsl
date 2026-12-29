fn S() -> vec2f { return u.res / unit(); }
fn aa() -> f32 { return 0.7 / unit(); }
fn has() -> bool { return u.mb > 0.5; }
fn who(uv: vec2f) -> f32 { if (u.mb < 0.5) { return 1.0; } return smoothstep(0.3, 0.7, matte(uv)); }
fn part(d: f32) -> f32 { return smoothstep(aa(), -aa(), d); }
fn ln(d: f32, w: f32) -> f32 { return part(abs(d) - max(w, aa() * 0.6)); }
fn rot(p: vec2f, a: f32) -> vec2f { return vec2f(p.x * cos(a) - p.y * sin(a), p.x * sin(a) + p.y * cos(a)); }
fn st(c: vec4f) -> vec3f { return c.rgb / max(c.a, 0.001); }
fn ink_on(o: vec4f, c: vec3f, k: f32) -> vec4f { return vec4f(mix(st(o), clamp(c, vec3f(0.0), vec3f(1.0)), k) * o.a, o.a); }
fn gr(uv: vec2f, r: f32) -> vec2f { let d = max(px(r), 1.0 / u.res); let a = luma(tex(uv - d).rgb); let b = luma(tex(uv + vec2f(d.x, -d.y)).rgb); let c = luma(tex(uv + vec2f(-d.x, d.y)).rgb); let e = luma(tex(uv + d).rgb); return vec2f(b + e - a - c, c + e - a - b) * 0.5 * min(px(r).x / d.x, 1.0); }
fn ed(uv: vec2f, r: f32) -> f32 { return length(gr(uv, r)) * 0.85; }
fn sl(uv: vec2f, r: f32) -> f32 { var c = vec3f(0.0); for (var i = 0; i < 20; i++) { let a = f32(i) * 2.39996; c += tex(uv + vec2f(cos(a), sin(a)) * px(r) * sqrt((f32(i) + 0.5) / 20.0)).rgb; } return luma(c / 20.0); }
fn metal(uv: vec2f, q: vec2f, t: f32) -> f32 { let l = sl(uv, 13.0); let d = px(17.0); var g = vec2f(sl(uv + vec2f(d.x, 0.0), 13.0) - sl(uv - vec2f(d.x, 0.0), 13.0), sl(uv + vec2f(0.0, d.y), 13.0) - sl(uv - vec2f(0.0, d.y), 13.0)); if (has()) { let e = px(26.0); g += vec2f(close(uv + vec2f(e.x, 0.0), 24.0) - close(uv - vec2f(e.x, 0.0), 24.0), close(uv + vec2f(0.0, e.y), 24.0) - close(uv - vec2f(0.0, e.y), 24.0)) * 0.3; } let y = l * 1.5 - g.y * 0.9 + g.x * 0.6 + 0.35 * noise(q / 260.0 + vec2f(t, -t)) + t * 0.4; let b = 0.5 + 0.5 * sin(y * 6.2832); return mix(smoothstep(0.1, 0.9, b), smoothstep(0.05, 0.85, luma(tex(uv).rgb)), 0.5) + pow(max(b, 0.0), 12.0) * 0.4; }
fn rim(uv: vec2f, r: f32) -> f32 { if (u.mb < 0.5) { return 0.0; } let k = max(r, 0.9 / unit()); var a = 1.0; var b = 0.0; for (var i = 0; i < 8; i++) { let g = f32(i) * 0.7854; let m = who(uv + vec2f(cos(g), sin(g)) * px(k)); a = min(a, m); b = max(b, m); } return b - a; }
fn close(uv: vec2f, r: f32) -> f32 { if (u.mb < 0.5) { return 1.0; } var k = 0.0; for (var i = 0; i < 24; i++) { let a = f32(i) * 2.39996; k += who(uv + vec2f(cos(a), sin(a)) * px(r) * sqrt((f32(i) + 0.5) / 24.0)); } return k / 24.0; }
fn grow(uv: vec2f, r: f32) -> f32 { if (u.mb < 0.5) { return 1.0; } var k = who(uv); for (var i = 0; i < 20; i++) { let a = f32(i) * 0.31416; let d = vec2f(cos(a), sin(a)) * px(r); k = max(k, max(who(uv + d), who(uv + d * 0.55))); } return k; }
fn pick(c: vec3f, a: array<vec3f, 6>) -> vec3f { var b = a; var r = b[0]; var m = 9.0; for (var i = 0; i < 6; i++) { let d = b[i] - c; let e = dot(d, d) + 1.5 * pow(luma(d), 2.0); if (e < m) { m = e; r = b[i]; } } return r; }
fn frm(uv: vec2f) -> vec2f { let q = uv * S(); let z = S(); let d = min(q, z - q); return select(vec2f(d.y, q.x), vec2f(d.x, q.y), d.x < d.y); }
fn petal(p: vec2f, n: f32, r: f32) -> f32 { return length(p) - r * (0.66 + 0.34 * cos(atan2(p.y, p.x) * n)); }
fn leaf(p: vec2f, l: f32, w: f32) -> f32 { let t = clamp(p.x / l, -1.0, 1.0); return max(abs(p.y) - w * (1.0 - t * t), abs(p.x) - l) * 0.8; }
fn cellf(x: f32) -> f32 { return fract(x) - 0.5; }
fn fbm(p: vec2f) -> f32 { return noise(p) * 0.55 + noise(p * 2.1 + 7.0) * 0.3 + noise(p * 4.3 + 19.0) * 0.15; }
fn tint(v: f32, a: vec3f, b: vec3f, c: vec3f) -> vec3f { return mix(mix(a, b, smoothstep(0.0, 0.5, v)), c, smoothstep(0.5, 1.0, v)); }
fn lux(c: vec3f, k: f32) -> vec3f { let l = luma(c); return clamp(vec3f(l) + (c - l) * k, vec3f(0.0), vec3f(1.0)); }
// Climbing vines with leaves and flowers: distance to stem, leaf and flower, and a number for each flower.
fn garden(q: vec2f, s: f32, n: f32) -> vec4f {
  let p = q / s; let row = floor(p.x); let off = hash(vec2f(row, 3.0)) * 9.0; let y = p.y + off; let bend = sin(y * 2.4) * 0.15; let x = cellf(p.x) - bend;
  let t = y * 3.0; let side = select(-1.0, 1.0, fract(floor(t) * 0.5) > 0.25); let l = rot(vec2f(x - side * 0.17, cellf(t) / 3.0), side * 0.6);
  let f = vec2f(x, cellf(y * 0.8) / 0.8); let i = floor(y * 0.8);
  return vec4f((abs(x) - 0.016) * s, leaf(l, 0.17, 0.065) * s, petal(f, n, 0.21) * s, hash(vec2f(row, i)));
}
fn mid(q: vec2f, s: f32) -> f32 { let p = q / s; let row = floor(p.x); let y = p.y + hash(vec2f(row, 3.0)) * 9.0; return length(vec2f(cellf(p.x) - sin(y * 2.4) * 0.15, cellf(y * 0.8) / 0.8)) * s; }
fn cells(p: vec2f) -> vec4f { let i = floor(p); var a = 9.0; var b = 9.0; var id = vec2f(0.0); for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let z = i + vec2f(f32(x), f32(y)); let q = z + 0.15 + 0.7 * vec2f(hash(z + 2.0), hash(z + 9.0)); let d = distance(p, q); if (d < a) { b = a; a = d; id = z; } else if (d < b) { b = d; } } } return vec4f(hash(id + 4.0), hash(id + 7.0), b - a, a); }
fn arch(q: vec2f, z: vec2f, m: f32) -> f32 { let p = vec2f(abs(q.x - z.x * 0.5), q.y); let w = z.x * 0.5 - m; let top = m + z.y * 0.24 * pow(clamp(p.x / w, 0.0, 1.0), 2.2) + 14.0 * abs(sin(p.x / w * 11.0)); return max(max(p.x - w, top - p.y), p.y - (z.y - m)); }
fn HEAD() -> vec4f { return textureLoad(t_src, vec2i(0, 0), 0); }
fn part_of(a: f32, b: f32) -> f32 { return smoothstep(a, max(b, a + 0.01), u.prog); }
