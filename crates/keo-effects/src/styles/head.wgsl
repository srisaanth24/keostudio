// Looks for the head once and keeps it in the first pixel: middle, top, width as a share of the height, found.
fn fx(uv: vec2f) -> vec4f {
  if (max(uv.x * u.res.x, uv.y * u.res.y) > 1.5) { return tex(uv); }
  if (!has()) { return vec4f(0.5, 0.16, 0.4, 1.0); }
  var top = -1.0; let wide = u.res.x / u.res.y;
  for (var y = 0; y < 120; y++) { let v = (f32(y) + 0.5) / 120.0; var n = 0.0; var c = 0.0; for (var x = 0; x < 72; x++) { let h = (f32(x) + 0.5) / 72.0; let m = who(vec2f(h, v)); n += m; c += m * h; }
    if (n < 1.5) { continue; } if (top < 0.0) { top = v; } let w = n / 72.0 * wide; if (v - top >= w * 0.5) { return vec4f(c / n, top, w, 1.0); } }
  return vec4f(0.5, 0.16, 0.4, 1.0);
}
