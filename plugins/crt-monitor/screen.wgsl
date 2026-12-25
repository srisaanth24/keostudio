// P(0) curvature, P(1) scanlines, P(2) phosphor mask
fn fx(uv: vec2f) -> vec4f {
  var d = uv * 2.0 - 1.0;
  d *= 1.0 + P(0) * 0.12 * dot(d.yx * d.yx, vec2f(1.0));
  let q = d * 0.5 + 0.5;
  if (q.x < 0.0 || q.y < 0.0 || q.x > 1.0 || q.y > 1.0) { return vec4f(0.0, 0.0, 0.0, 1.0); }
  let c = tex(q);
  let line = 1.0 - P(1) * 0.45 * (0.5 + 0.5 * cos(q.y * 540.0 * 6.28318));
  let x = i32(floor(q.x * u.res.x / unit() / 2.0)) % 3;
  let m = mix(vec3f(1.0), vec3f(f32(x == 0), f32(x == 1), f32(x == 2)) * 1.6 + 0.35, P(2) * 0.6);
  return vec4f(c.rgb * line * m * 1.12, c.a);
}
