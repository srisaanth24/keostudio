fn tr(uv: vec2f, p: f32) -> vec4f {
  if (p > 0.5) {
    let k = (p - 0.5) * 2.0;
    return B(uv) * smoothstep(0.0, 0.8, k);
  }
  let k = p * 2.0;
  let h = max(pow(1.0 - k, 3.0), 0.004);
  let w = 1.0 - smoothstep(0.7, 1.0, k);
  let q = vec2f((uv.x - 0.5) / max(w, 0.002) + 0.5, (uv.y - 0.5) / h + 0.5);
  if (q.x < 0.0 || q.y < 0.0 || q.x > 1.0 || q.y > 1.0) { return vec4f(0.0, 0.0, 0.0, 1.0); }
  let c = A(q);
  return vec4f(mix(c.rgb, vec3f(1.0), k * k * 0.9), 1.0);
}
