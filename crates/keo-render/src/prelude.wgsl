struct U { p: array<vec4f, 24>, res: vec2f, time: f32, mb: f32, dir: vec2f, k: f32, prog: f32 };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var t_src: texture_2d<f32>;
@group(0) @binding(3) var t_aux: texture_2d<f32>;
@group(0) @binding(4) var t_matte: texture_2d<f32>;
@group(0) @binding(5) var t_lut: texture_3d<f32>;
@group(0) @binding(6) var t_curve: texture_2d<f32>;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V { let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)); return V(vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0), p); }
fn P(i: i32) -> f32 { return u.p[i / 4][i % 4]; }
fn unit() -> f32 { return min(u.res.x, u.res.y) / 1080.0; }
fn px(v: f32) -> vec2f { return vec2f(v * unit()) / u.res; }
fn tex(uv: vec2f) -> vec4f { return textureSampleLevel(t_src, samp, uv, 0.0); }
fn orig(uv: vec2f) -> vec4f { return textureSampleLevel(t_aux, samp, uv, 0.0); }
fn matte(uv: vec2f) -> f32 { return textureSampleLevel(t_matte, samp, uv, 0.0).r; }
fn inside(uv: vec2f) -> f32 { return step(0.0, min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y))); }
fn texb(uv: vec2f) -> vec4f { return tex(uv) * inside(uv); }
fn mir(uv: vec2f) -> vec2f { let t = uv - 2.0 * floor(uv / 2.0); return 1.0 - abs(t - 1.0); }
fn A(uv: vec2f) -> vec4f { return tex(uv) * inside(uv); }
fn B(uv: vec2f) -> vec4f { return orig(uv) * inside(uv); }
fn AM(uv: vec2f) -> vec4f { return tex(mir(uv)); }
fn BM(uv: vec2f) -> vec4f { return orig(mir(uv)); }
fn luma(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
fn col(v: f32) -> vec3f { let i = u32(v); return vec3f(f32((i >> 16u) & 255u), f32((i >> 8u) & 255u), f32(i & 255u)) / 255.0; }
fn hash3(p: vec3f) -> f32 { var q = fract(p * vec3f(0.1031, 0.1030, 0.0973)); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
fn hash(p: vec2f) -> f32 { return hash3(vec3f(p, 1.7)); }
fn noise(p: vec2f) -> f32 { let i = floor(p); let f = fract(p); let s = f * f * (3.0 - 2.0 * f); return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), s.x), mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), s.x), s.y); }
fn gauss(uv: vec2f, axis: vec2f, radius: f32) -> vec4f {
  let r = radius * unit();
  if (r < 0.3) { return tex(uv); }
  let n = clamp(ceil(r), 1.0, 32.0); let st = r / n; let sg = r * 0.5;
  var c = tex(uv); var w = 1.0;
  for (var i = 1.0; i <= n; i += 1.0) { let x = i * st; let g = exp(-0.5 * x * x / (sg * sg)); let d = axis * x / u.res; c += (tex(uv + d) + tex(uv - d)) * g; w += 2.0 * g; }
  return c / w;
}
