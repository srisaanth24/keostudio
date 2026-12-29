// Traditional and folk art: a palette and brushwork for the picture, an ornamented ground behind the person and a border.

### madhubani | Madhubani (Mithila) | Folk Art | wants | Ink outlines, earthy colours and flowering vines from Mithila
= amount | Amount | 0 | 1 | 1
= size | Pattern Size | 0.4 | 2.5 | 1
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  var f = pick(c * 1.08, array<vec3f, 6>(vec3f(0.13, 0.08, 0.07), vec3f(0.68, 0.19, 0.12), vec3f(0.89, 0.58, 0.2), vec3f(0.96, 0.84, 0.66), vec3f(0.2, 0.4, 0.28), vec3f(0.17, 0.33, 0.46)));
  f = mix(f, c * 1.1, 0.22); let h = ln(cellf((q.x + q.y) / 17.0) * 17.0, 1.6) * (1.0 - smoothstep(0.35, 0.5, luma(c))); f = mix(f, vec3f(0.86, 0.6, 0.3), h * 0.45);
  let g = garden(q, 175.0 * P(1), 6.0); var b = vec3f(0.96, 0.89, 0.73); let d = vec3f(0.1, 0.07, 0.05);
  b = mix(b, vec3f(0.24, 0.42, 0.24), part(g.y)); b = mix(b, d, ln(g.y, 2.6)); b = mix(b, d, part(g.x)); b = mix(b, mix(vec3f(0.78, 0.2, 0.14), vec3f(0.92, 0.6, 0.16), step(0.5, g.w)), part(g.z)); b = mix(b, d, ln(g.z, 2.8)); b = mix(b, vec3f(0.96, 0.8, 0.3), part(mid(q, 175.0 * P(1)) - 13.0 * P(1)));
  var r = mix(b, f, k); r = mix(r, d, max(smoothstep(0.1, 0.22, ed(uv, 3.0)) * k * 0.9, rim(uv, 5.0)));
  let e = frm(uv); let w = 62.0; let tri = abs(cellf(e.y / 46.0)) * 2.0 * 30.0; var z = select(vec3f(0.7, 0.18, 0.12), vec3f(0.95, 0.86, 0.66), e.x - 16.0 > tri); z = mix(z, vec3f(0.2, 0.4, 0.3), part(length(vec2f(e.x - 45.0, cellf(e.y / 46.0) * 46.0 )) - 7.0)); z = mix(z, d, max(ln(e.x - 8.0, 3.0), ln(e.x - w, 4.0)));
  return mix(r, z, part(e.x - w));
}

### warli | Warli Tribal Art | Folk Art | wants | White rice-paste figures on a red mud wall
= amount | Amount | 0 | 1 | 1
= size | Pattern Size | 0.4 | 2.5 | 1
= wall | Wall | #8f2f20
@smooth
fn man(p: vec2f, t: f32) -> f32 { let s = sin(t); let a = max(abs(p.x) - max(0.0, (-p.y + 4.0) * 0.55), max(-p.y - 26.0, p.y - 2.0)); let b = max(abs(p.x) - max(0.0, (p.y + 2.0) * 0.55), max(-p.y - 2.0, p.y - 20.0)); let h = length(p - vec2f(0.0, -36.0)) - 8.0; let l = min(sdl(p, vec2f(-6.0, 20.0), vec2f(-12.0 - 6.0 * s, 46.0)), sdl(p, vec2f(6.0, 20.0), vec2f(12.0 + 6.0 * s, 46.0))) - 2.0; let m = min(sdl(p, vec2f(-14.0, -24.0), vec2f(-26.0, -10.0 + 9.0 * s)), sdl(p, vec2f(14.0, -24.0), vec2f(26.0, -10.0 - 9.0 * s))) - 1.8; return min(min(a, b), min(h, min(l, m))); }
fn sdl(p: vec2f, a: vec2f, b: vec2f) -> f32 { let d = b - a; return length(p - a - d * clamp(dot(p - a, d) / dot(d, d), 0.0, 1.0)); }
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let w = vec3f(0.97, 0.93, 0.86); let wall = col(P(2)) * (0.86 + 0.28 * fbm(q / 60.0)); let l = luma(c); let hat = 11.0;
  var f = max(ln(cellf((q.x + q.y) / hat) * hat, mix(0.2, 3.6, smoothstep(0.15, 0.75, l))) * smoothstep(0.12, 0.3, l), smoothstep(0.05, 0.12, ed(uv, 3.0))); f = max(f, rim(uv, 6.0));
  let s = 1.25 * P(1); let z = S(); let row = floor(q.y / (190.0 * s)); let gx = q.x / (110.0 * s) + 0.5 * row; let id = vec2f(floor(gx), row); let p = vec2f(cellf(gx) * 110.0, cellf(q.y / (190.0 * s)) * 190.0); let kind = hash(id + 3.0);
  var b = 0.0; if (kind < 0.5) { b = part(man(p - vec2f(0.0, 10.0), u.time * 2.0 + kind * 30.0)); } else if (kind < 0.8) { let t = p - vec2f(0.0, 60.0); let n = floor(-t.y / 15.0); let r = t + vec2f(0.0, n * 15.0); b = max(part(max(abs(t.x) - 1.8, max(t.y, -t.y - 118.0))), part(max(abs(abs(r.x) * 0.55 + r.y) - 1.6, max(abs(t.x) - 34.0 * smoothstep(125.0, 30.0, -t.y), max(t.y + 26.0, -t.y - 118.0))))); } else { let r = length(p); b = max(part(r - 17.0), part(max(abs(cellf(atan2(p.y, p.x) * 2.546) * r * 0.39) - 1.6, max(22.0 - r, r - 38.0)))); }
  let e = frm(uv); let tri = max(abs(cellf(e.y / 44.0)) * 44.0 * 1.5 - (52.0 - e.x) * 0.95, max(20.0 - e.x, e.x - 52.0)); var a = mix(b, f, select(0.0, k, has())); if (!has()) { a = f; }
  a = a * step(66.0, e.x); a = max(a, max(part(tri), max(ln(e.x - 12.0, 2.5), ln(e.x - 62.0, 2.5))));
  return mix(wall, w, a * (0.86 + 0.14 * noise(q / 5.0)));
}

### tanjore | Tanjore Gold Leaf | Folk Art | wants | Rich colour under a raised golden arch set with gems, as painted in Thanjavur
= amount | Amount | 0 | 1 | 1
= wall | Curtain | #8e1420
= shine | Shine | 0 | 1 | 0.7
@smooth
@head
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let z = S(); let h = HEAD(); var f = lux(mix(o, c, 0.7), 1.35) * vec3f(1.07, 1.0, 0.9); f = mix(f, f * f * (3.0 - 2.0 * f), 0.5); f = mix(f, vec3f(0.2, 0.08, 0.04), rim(uv, 4.0));
  let r = q - vec2f(h.x * z.x, h.y * z.y + h.z * z.y * 0.5); var b = col(P(1)) * (0.7 + 0.3 * smoothstep(-0.4, 0.4, sin(q.x / 34.0))) * (1.1 - 0.5 * uv.y);
  let sweep = 0.5 + 0.5 * sin((q.x + q.y) / 190.0 - u.time * 1.4); let halo = h.z * z.y * 0.92; let gold0 = vec3f(0.86, 0.63, 0.24);
  let m = arch(q, z, 92.0); let y = q / 30.0; let em = sin(length(fract(y) - 0.5) * 17.0) * 0.5 + 0.5; let g = mix(vec3f(0.5, 0.3, 0.07), vec3f(1.0, 0.87, 0.5), em * 0.55 + 0.3 * noise(q / 18.0) + 0.45 * P(2) * pow(sweep, 5.0));
  b = mix(b, mix(vec3f(0.98, 0.84, 0.5), gold0, smoothstep(0.0, 1.0, length(r) / halo)), part(length(r) - halo)); b = mix(b, vec3f(1.0, 0.93, 0.66), ln(length(r) - halo, 5.0)); b = mix(b, g, max(part(abs(length(r) - halo - 24.0) - 11.0) * step(0.0, cellf(atan2(r.y, r.x) * 7.0)), 0.0));
  var p = mix(b, f, k); if (!has()) { p = f; } p = mix(p, g, part(-m)); p = mix(p, vec3f(1.0, 0.9, 0.6), ln(m, 5.0)); p = mix(p, vec3f(0.32, 0.16, 0.03), ln(m + 11.0, 2.5));
  let e = frm(uv); let gem = vec2f(e.x - 46.0, cellf(e.y / 108.0) * 108.0); let id = floor(e.y / 108.0); let gc = select(vec3f(0.05, 0.5, 0.3), vec3f(0.75, 0.04, 0.12), fract(id * 0.5) > 0.25); let gl = length(gem) - 19.0;
  p = mix(p, vec3f(0.36, 0.2, 0.05), part(gl - 5.0)); p = mix(p, gc * (0.75 + 0.9 * smoothstep(12.0, 0.0, length(gem + vec2f(6.0, 6.0)))), part(gl)); return mix(p, vec3f(0.3, 0.16, 0.04), ln(e.x - 5.0, 6.0));
}

### kalamkari | Kalamkari | Folk Art | wants | Hand-drawn cloth with madder red and indigo flowers
= amount | Amount | 0 | 1 | 1
= size | Pattern Size | 0.4 | 2.5 | 1
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let cloth = vec3f(0.93, 0.86, 0.73); let weave = 0.95 + 0.05 * sin(q.x * 1.3) * sin(q.y * 1.3); let l = luma(c); var f = mix(c, tint(l, vec3f(0.22, 0.12, 0.1), vec3f(0.74, 0.46, 0.28), vec3f(1.0, 0.93, 0.8)), 0.42) * 1.12 + 0.04;
  let s = 210.0 * P(1); let g = garden(q, s, 8.0); let g2 = garden(q + vec2f(s * 0.5, s * 0.7), s * 0.72, 5.0); let d = vec3f(0.26, 0.12, 0.09); var b = cloth;
  b = mix(b, vec3f(0.35, 0.42, 0.3), part(g2.y)); b = mix(b, vec3f(0.24, 0.3, 0.5), part(g2.z + 6.0)); b = mix(b, vec3f(0.85, 0.72, 0.45), part(g2.z + 26.0 * P(1))); b = mix(b, d, max(part(g2.x), max(ln(g2.y, 1.8), ln(g2.z + 6.0, 2.0))));
  b = mix(b, vec3f(0.3, 0.38, 0.32), part(g.y)); b = mix(b, vec3f(0.66, 0.2, 0.16), part(g.z)); b = mix(b, vec3f(0.86, 0.55, 0.42), part(g.z + 15.0 * P(1))); b = mix(b, vec3f(0.22, 0.27, 0.46), part(g.z + 28.0 * P(1))); b = mix(b, d, max(part(g.x), max(ln(g.y, 2.0), max(ln(g.z, 2.2), ln(g.z + 15.0 * P(1), 1.6)))));
  let dark = 1.0 - smoothstep(0.2, 0.55, l); let dots = part(length(vec2f(cellf(q.x / 20.0), cellf(q.y / 20.0 + 0.5 * floor(q.x / 20.0)))) * 20.0 - 3.6); f = mix(f, cloth, dots * dark * 0.35); var r = mix(b, f, k); if (!has()) { let e = frm(uv).x; r = mix(b, f, smoothstep(70.0, 90.0, e)); }
  return mix(r, d, max(smoothstep(0.12, 0.28, ed(uv, 2.5)) * k * 0.6, rim(uv, 4.0))) * weave;
}

### patachitra | Patachitra | Folk Art | wants | Bold flat figures and a flower border, as painted in Odisha
= amount | Amount | 0 | 1 | 1
= size | Pattern Size | 0.4 | 2.5 | 1
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let d = vec3f(0.07, 0.05, 0.05); var f = pick(c * 1.12, array<vec3f, 6>(vec3f(0.07, 0.05, 0.06), vec3f(0.76, 0.16, 0.1), vec3f(0.96, 0.66, 0.2), vec3f(0.98, 0.82, 0.5), vec3f(0.12, 0.34, 0.36), vec3f(0.55, 0.3, 0.13))); f = mix(f, lux(c, 1.4), 0.15);
  let s = 150.0 * P(1); let g = garden(q, s, 5.0); var b = vec3f(0.95, 0.84, 0.58); b = mix(b, vec3f(0.25, 0.42, 0.2), part(g.y)); b = mix(b, vec3f(0.42, 0.25, 0.14), part(g.x - 3.0)); b = mix(b, vec3f(0.84, 0.24, 0.16), part(g.z + 10.0)); b = mix(b, d, max(ln(g.y, 1.8), ln(g.z + 10.0, 1.8)));
  var r = mix(b, f, k); r = mix(r, d, max(smoothstep(0.1, 0.22, ed(uv, 3.0)) * k * 0.9, rim(uv, 5.0)));
  let e = frm(uv); let w = 92.0; let p = vec2f(e.x - 46.0, cellf(e.y / 74.0) * 74.0); let id = fract(floor(e.y / 74.0) * 0.5) > 0.25; var z = vec3f(0.7, 0.13, 0.09); z = mix(z, vec3f(0.22, 0.44, 0.24), part(leaf(rot(vec2f(p.x, cellf(e.y / 74.0 + 0.5) * 74.0), 0.8), 24.0, 9.0))); z = mix(z, select(vec3f(0.98, 0.75, 0.7), vec3f(0.98, 0.86, 0.5), id), part(petal(p, 5.0, 25.0))); z = mix(z, vec3f(0.8, 0.2, 0.2), part(length(p) - 7.0)); z = mix(z, vec3f(0.96, 0.78, 0.3), max(ln(e.x - 10.0, 4.0), ln(e.x - 82.0, 4.0))); z = mix(z, d, max(ln(e.x - w, 3.0), ln(e.x - 3.0, 4.0)));
  return mix(r, z, part(e.x - w));
}

### mughal_miniature | Mughal Miniature | Folk Art | wants | Soft gouache on aged paper with a fine flower border
= amount | Amount | 0 | 1 | 1
= size | Pattern Size | 0.4 | 2.5 | 1
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let l = luma(c); let paper = vec3f(0.89, 0.8, 0.62); var f = mix(lux(c, 0.75), tint(l, vec3f(0.25, 0.22, 0.2), vec3f(0.66, 0.56, 0.42), vec3f(0.98, 0.93, 0.8)), 0.4); f = f * 0.86 + 0.12;
  var b = mix(lux(c, 0.6), mix(vec3f(0.6, 0.66, 0.5), vec3f(0.93, 0.86, 0.68), smoothstep(0.75, 0.1, uv.y)), 0.62); let g = garden(q, 130.0 * P(1), 5.0); b = mix(b, vec3f(0.36, 0.45, 0.3), part(g.y) * 0.6 * smoothstep(0.35, 0.8, uv.y)); b = mix(b, vec3f(0.85, 0.5, 0.5), part(g.z + 13.0) * 0.8 * smoothstep(0.35, 0.8, uv.y));
  var r = mix(b, f, k); if (!has()) { r = f; } r = mix(r, vec3f(0.3, 0.17, 0.1), max(smoothstep(0.08, 0.3, ed(uv, 2.0)) * 0.6, rim(uv, 2.5) * 0.8)); r *= 0.93 + 0.1 * fbm(q / 9.0);
  let e = frm(uv); let w = 104.0; let m = garden(vec2f(e.x + 26.0, e.y), 104.0, 6.0); var z = vec3f(0.2, 0.33, 0.36); z = mix(z, vec3f(0.55, 0.64, 0.42), part(m.y)); z = mix(z, vec3f(0.82, 0.68, 0.36), part(m.x)); z = mix(z, vec3f(0.89, 0.6, 0.5), part(m.z)); z = mix(z, vec3f(0.95, 0.85, 0.6), part(m.z + 14.0)); z = mix(z, paper, part(e.x - 15.0)); z = mix(z, vec3f(0.78, 0.6, 0.28), max(ln(e.x - 15.0, 3.0), max(ln(e.x - w, 6.0), ln(e.x - 91.0, 2.0))));
  return mix(r, z, part(e.x - w - 4.0));
}

### gond | Gond Dot and Line | Folk Art | wants | Shapes filled with rows of fine dashes and dots, from central India
= amount | Amount | 0 | 1 | 1
= size | Dash Size | 0.4 | 2.5 | 1
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let d = vec3f(0.08, 0.06, 0.07); let v = gr(uv, 16.0); let fl = 0.9 * sin(q.x / 160.0) + 0.7 * cos(q.y / 130.0) + 3.0 * v.x; let p = rot(q, fl * 0.35) / (17.0 * P(1)); let row = floor(p.y); let x = p.x * 0.62 + 0.5 * row; let dash = part(length(vec2f(max(abs(cellf(x)) / 0.62 - 0.36, 0.0), cellf(p.y))) * 17.0 * P(1) - 3.9 * P(1));
  let l = luma(c); var f = lux(c, 1.55) * 1.12; let fi = mix(f, mix(vec3f(0.99, 0.9, 0.62), d, step(0.42, l)), dash * 0.8);
  let g = garden(q, 210.0, 5.0); var b = mix(vec3f(0.96, 0.91, 0.76), lux(c, 1.3), 0.12); let bl = mix(vec3f(0.12, 0.4, 0.3), vec3f(0.12, 0.35, 0.55), step(0.5, g.w)); b = mix(b, mix(bl, vec3f(0.95, 0.86, 0.45), dash), part(g.y - 4.0)); b = mix(b, mix(vec3f(0.78, 0.26, 0.12), vec3f(1.0, 0.86, 0.5), dash), part(g.z)); b = mix(b, mix(vec3f(0.33, 0.2, 0.13), vec3f(0.9, 0.7, 0.4), dash), part(g.x - 7.0)); b = mix(b, d, max(ln(g.y - 4.0, 2.2), ln(g.z, 2.2)));
  let r = mix(b, fi, k); return mix(r, d, max(smoothstep(0.09, 0.2, ed(uv, 3.0)) * k, rim(uv, 5.0)));
}

### pichwai | Pichwai | Folk Art | wants | Pink lotuses on a deep night garden, as on temple cloths of Nathdwara
= amount | Amount | 0 | 1 | 1
= size | Pattern Size | 0.4 | 2.5 | 1
@smooth
fn lotus(p: vec2f, r: f32) -> vec2f { var a = 9e3; var b = 9e3; for (var i = -3; i <= 3; i++) { let t = f32(i) * 0.42; let w = rot(p, -t) + vec2f(0.0, r * 0.45); let d = leaf(vec2f(w.y, w.x), r * 0.55, r * 0.17); if (abs(i) % 2 == 0) { a = min(a, d); } else { b = min(b, d); } } return vec2f(a, b); }
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  var f = lux(c, 1.25) * vec3f(1.05, 1.0, 0.95); let s = 215.0 * P(1); let row = floor(q.y / (s * 0.8)); let gx = q.x / s + 0.5 * row; let id = vec2f(floor(gx), row); let p = vec2f(cellf(gx) * s, cellf(q.y / (s * 0.8)) * s * 0.8 + sin(u.time * 0.8 + id.x * 2.0) * 4.0); let r = s * (0.27 + 0.1 * hash(id));
  var b = mix(vec3f(0.05, 0.13, 0.26), vec3f(0.06, 0.28, 0.24), uv.y); let lf = length(vec2f(p.x, (p.y - r * 0.75) * 2.1)) - r * 1.05; b = mix(b, vec3f(0.13, 0.43, 0.27), part(lf)); b = mix(b, vec3f(0.32, 0.6, 0.36), max(ln(lf, 2.0), part(lf) * ln(cellf(atan2(p.y - r * 0.75, p.x) * 3.0) * 16.0, 1.4))); let m = lotus(p - vec2f(0.0, r * 0.25), r); b = mix(b, vec3f(0.98, 0.75, 0.82), part(m.y)); b = mix(b, vec3f(0.8, 0.3, 0.48), ln(m.y, 1.8)); b = mix(b, vec3f(0.94, 0.5, 0.65), part(m.x)); b = mix(b, vec3f(1.0, 0.88, 0.9), ln(m.x, 2.0)); b = mix(b, vec3f(0.95, 0.85, 0.5), part(length(vec2f(cellf(gx + 0.5) * s, cellf(q.y / (s * 0.8) + 0.5) * s * 0.8)) - 5.0));
  var z0 = mix(b, f, k); if (!has()) { z0 = f; } z0 = mix(z0, vec3f(0.95, 0.75, 0.35), rim(uv, 4.0)); let e = frm(uv); let w = 88.0; let t = vec2f(cellf(e.y / 88.0) * 88.0, e.x - 48.0); let n = lotus(t, 32.0); var z = vec3f(0.45, 0.08, 0.1); z = mix(z, vec3f(0.97, 0.66, 0.74), part(n.y)); z = mix(z, vec3f(0.9, 0.38, 0.52), part(n.x)); z = mix(z, vec3f(0.2, 0.45, 0.25), part(leaf(vec2f(e.x - 45.0, cellf(e.y / 88.0 + 0.5) * 88.0), 22.0, 8.0))); z = mix(z, vec3f(0.93, 0.74, 0.34), max(ln(e.x - 9.0, 4.0), ln(e.x - w, 5.0)));
  return mix(z0, z, part(e.x - w));
}

### papel_picado | Mexican Papel Picado | Folk Art | wants | Cut from one sheet of tissue paper with a scalloped edge
= amount | Amount | 0 | 1 | 1
= paper | Paper | #f7f5ef
= behind | Behind | #22384a
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let z = S(); let l = luma(c); let wv = sin(uv.x * 9.0 + u.time * 1.6) * 5.0; let y = q.y + wv; var f = smoothstep(0.33, 0.37, l); f = min(f, 1.0 - smoothstep(0.1, 0.16, ed(uv, 3.0))); f = max(f, rim(uv, 9.0));
  let s = 52.0; let g = vec2f(q.x + y, q.x - y) / s; let h = max(abs(cellf(g.x)), abs(cellf(g.y))) * s; var b = 1.0 - part(h - 19.0); let fw = vec2f(cellf(q.x / 330.0) * 330.0, cellf(y / 330.0 + 0.5) * 330.0); let pt = length(fw); b = mix(b, 1.0, part(pt - 92.0)); b = mix(b, 0.0, part(petal(fw, 8.0, 80.0)) * (1.0 - part(petal(fw, 8.0, 52.0)))); b = mix(b, 0.0, part(pt - 16.0));
  var a = mix(b, f, k); if (!has()) { a = f; } let bot = z.y - 74.0; let sc = cellf(q.x / 116.0) * 116.0; let dn = y - bot; a = mix(a, 1.0, part(-dn - 2.0) * part(y - z.y) * step(0.0, dn)); let cir = length(vec2f(sc, dn - 6.0)) - 56.0; let e = min(q.x - 26.0, min(z.x - 26.0 - q.x, y - 26.0)); a = mix(a, 1.0, part(e - 24.0)); if (dn > -26.0) { a = 1.0 - part(petal(vec2f(sc, dn - 8.0), 3.0, 26.0)); if (dn > 6.0) { a *= part(cir); } } a *= part(-e);
  let sh = 0.93 + 0.07 * sin(uv.x * 9.0 + u.time * 1.6 + 1.2); return mix(col(P(2)), col(P(1)) * sh, a);
}

### huichol_yarn | Huichol Yarn Art | Folk Art | wants | Bright yarn pressed into wax, thread beside thread
= amount | Amount | 0 | 1 | 1
= size | Yarn Size | 0.4 | 2.5 | 1
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let w = 11.0 * P(1); let l = luma(c); let g = garden(q, 260.0, 8.0); let sun = petal(vec2f(cellf(q.x / 420.0) * 420.0, cellf(q.y / 360.0 + 0.3) * 360.0), 12.0, 105.0); var b = hue(0.78 + 0.1 * sin(q.x / 210.0) + 0.09 * cos(q.y / 150.0)) * vec3f(0.75, 0.55, 0.85); var d = q.y + 26.0 * sin(q.x / 90.0);
  if (sun < 0.0) { b = tint(-sun / 80.0, vec3f(0.9, 0.2, 0.15), vec3f(1.0, 0.65, 0.1), vec3f(1.0, 0.92, 0.4)); d = sun; } else if (g.z < 0.0) { b = tint(-g.z / 46.0, vec3f(0.95, 0.2, 0.5), vec3f(1.0, 0.75, 0.2), vec3f(0.2, 0.7, 0.9)); d = g.z; } else if (g.y < 0.0) { b = vec3f(0.2, 0.75, 0.35); d = g.y; }
  var f = lux(c, 1.6) * 1.25; f = mix(f, mix(hue(l * 0.55 + 0.86), vec3f(1.0), 0.2) * (0.3 + 0.8 * l), 0.2); b = mix(vec3f(luma(b)), b, 0.82) + 0.04; let v = l * 260.0 + (q.x * 0.35 + q.y) * 0.8; let fd = mix(b, f, k); let di = mix(d, v, step(0.5, k)); let t = cellf(di / w); let tw = 0.5 + 0.5 * sin((q.x - q.y) / w * 3.0 + t * 5.0);
  var r = fd * (0.62 + 0.6 * (1.0 - 4.0 * t * t)) * (0.86 + 0.2 * tw); r = mix(r, vec3f(0.1, 0.05, 0.16), rim(uv, 4.0) * 0.8); let e = frm(uv); let n = floor(e.x / 14.0); let z = hue(n * 0.19 + 0.02) * (0.6 + 0.5 * (1.0 - 4.0 * pow(cellf(e.x / 14.0), 2.0))); return mix(r, z, step(e.x, 42.0));
}

### dot_painting | Aboriginal Dot Art | Folk Art | wants | Rings and trails of ochre dots, inspired by Central Desert painting
= amount | Amount | 0 | 1 | 1
= size | Dot Size | 0.4 | 2.5 | 1
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let s = 400.0; let i = floor(q / s); var a = 9e3; var ctr = vec2f(0.0); var id = 0.0; for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let n = i + vec2f(f32(x), f32(y)); let p = (n + 0.25 + 0.5 * vec2f(hash(n + 1.0), hash(n + 5.0))) * s; let d = distance(p, q); if (d < a) { a = d; ctr = p; id = hash(n + 8.0); } } }
  let w = 19.0 * P(1); let v = q - ctr; let ring = floor(a / w); let cnt = max(floor(6.2832 * (ring + 0.5)), 1.0); let t = cellf(atan2(v.y, v.x) / 6.2832 * cnt); let dot0 = length(vec2f(cellf(a / w) * w, t * 6.2832 * (ring + 0.5) * w / cnt)) - w * 0.36; let m = i32(ring) % 5;
  var pc = vec3f(0.95, 0.88, 0.74); if (m == 1) { pc = vec3f(0.85, 0.45, 0.14); } else if (m == 2) { pc = vec3f(0.95, 0.72, 0.25); } else if (m == 3) { pc = vec3f(0.62, 0.18, 0.09); } var b = mix(vec3f(0.24, 0.09, 0.05), vec3f(0.42, 0.16, 0.07), id); b = mix(b, pc, part(dot0)); b = mix(b, vec3f(0.96, 0.9, 0.78), part(a - w * 0.9));
  let g = 14.0 * P(1); let pt = vec2f(q.x / g + 0.5 * floor(q.y / g), q.y / g); let dt = part(length(vec2f(cellf(pt.x), cellf(pt.y))) * g - g * 0.33); let l = luma(c); var f = mix(c, tint(l, vec3f(0.16, 0.06, 0.04), vec3f(0.75, 0.38, 0.15), vec3f(1.0, 0.88, 0.65)), 0.45); f = mix(f * 0.86, min(f * 1.35 + 0.05, vec3f(1.0)), dt); var r = mix(b, f, k); if (!has()) { r = f; let e = frm(uv).x; r = mix(b, f, smoothstep(110.0, 140.0, e)); } return mix(r, vec3f(0.96, 0.9, 0.78), part(abs(close(uv, 26.0) - 0.22) * 60.0 - 8.0) * step(0.5, u.mb) * dt);
}

### ndebele | Ndebele Geometric | Folk Art | wants | Bold house-wall shapes with thick black lines from southern Africa
= amount | Amount | 0 | 1 | 1
= size | Pattern Size | 0.4 | 2.5 | 1
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let z = S(); let s = P(1); let p = abs(q - z * 0.5) / s; let v = p.x * 0.72 + p.y; let n = floor(v / 105.0); let vv = floor(p.x / 58.0) * 58.0 * 0.72 + p.y; let i = i32(floor(vv / 105.0)) % 5; let d = vec3f(0.06);
  var b = vec3f(0.97, 0.96, 0.93); if (i == 0) { b = vec3f(0.98, 0.76, 0.12); } else if (i == 1) { b = vec3f(0.12, 0.38, 0.72); } else if (i == 3) { b = vec3f(0.85, 0.2, 0.14); } else if (i == 4) { b = vec3f(0.16, 0.55, 0.35); } b = mix(b, d, max(ln(cellf(vv / 105.0 + 0.5) * 105.0, 5.0), ln(cellf(p.x / 58.0 + 0.5) * 58.0, 4.0) * step(vv - floor(vv / 105.0) * 105.0, 42.0)));
  var f = lux(c, 1.2) * 1.04; var r = mix(b, f, k); if (!has()) { r = f; } r = mix(r, d, rim(uv, 7.0)); let e = frm(uv); let w = 84.0; let t = cellf(e.y / 84.0) * 84.0; let id = i32(floor(e.y / 84.0)) % 4; var y = vec3f(0.97, 0.96, 0.93); let tr = abs(t) - (e.x - 8.0) * 0.55; var tc = vec3f(0.85, 0.2, 0.14); if (id == 1) { tc = vec3f(0.12, 0.38, 0.72); } else if (id == 2) { tc = vec3f(0.98, 0.76, 0.12); } else if (id == 3) { tc = vec3f(0.16, 0.55, 0.35); } y = mix(y, tc, part(tr)); y = mix(y, d, max(ln(tr, 4.0), max(ln(abs(t) - 42.0, 4.0), max(ln(e.x - w, 6.0), ln(e.x - 4.0, 6.0))))); return mix(r, y, part(e.x - w));
}

### gongbi | Chinese Gongbi | Folk Art | wants | Fine brush lines and thin washes on silk, with bamboo and far hills
= amount | Amount | 0 | 1 | 1
= mist | Mist | 0 | 1 | 0.6
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let z = S(); let silk = vec3f(0.86, 0.79, 0.64) * (0.94 + 0.06 * sin(q.x * 0.9) * sin(q.y * 0.9) + 0.06 * fbm(q / 160.0)); var f = lux(c, 0.82); f = mix(f, silk, 0.22) * 1.05; var b = silk;
  for (var i = 0; i < 3; i++) { let y = 0.36 + 0.15 * f32(i) - 0.16 * fbm(vec2f(uv.x * (3.0 + f32(i)) * z.x / z.y + f32(i) * 9.0, 2.0)); let m = smoothstep(y, y + 0.006, uv.y) * smoothstep(y + 0.26 - 0.08 * P(1), y, uv.y); b = mix(b, vec3f(0.42, 0.46, 0.4), m * (0.28 + 0.14 * f32(i))); }
  var a = 0.0; for (var i = 0; i < 4; i++) { let n = f32(i); let x = z.x * 0.03 + n * 58.0 + 12.0 * sin(q.y / 260.0 + n) + 5.0 * sin(u.time * 0.7 + n + q.y / 400.0); let w = 6.0 + 3.0 * hash(vec2f(n, 1.0)); let jt = abs(cellf(q.y / 150.0 + n * 0.37)) * 150.0; a = max(a, part(abs(q.x - x) - w) * step(2.5, 75.0 - jt) * (0.35 + 0.2 * fract(n * 0.5) * 2.0)); let t = q.y / 95.0 + n * 0.31; let sd = select(-1.0, 1.0, fract(floor(t) * 0.5) > 0.25); for (var j = 0; j < 3; j++) { let g = rot(vec2f((q.x - x) * sd, cellf(t) * 95.0), -0.25 - 0.45 * f32(j)); a = max(a, part(leaf(g - vec2f(52.0, 0.0), 48.0, 7.0)) * 0.55 * smoothstep(0.75, 0.35, uv.y)); } } b = mix(b, vec3f(0.2, 0.27, 0.2), a);
  var r = mix(b, f, k); if (!has()) { r = f; } r = mix(r, vec3f(0.22, 0.15, 0.12), max(smoothstep(0.07, 0.24, ed(uv, 1.6)) * k * 0.75, rim(uv, 2.2) * 0.85)); let sl = max(abs(q.x - z.x + 74.0) - 26.0, abs(q.y - z.y + 92.0) - 40.0); let gl = vec2f(q.x - z.x + 74.0, q.y - z.y + 92.0); r = mix(r, vec3f(0.72, 0.13, 0.1), part(sl)); return mix(r, silk, part(sl + 8.0) * max(ln(cellf(gl.y / 18.0) * 18.0, 2.0), ln(abs(gl.x) - 9.0, 2.0) * step(0.0, sin(gl.y / 7.0))));
}

### persian_illumination | Persian Illumination | Folk Art | wants | A lapis and gold page border with a pointed arch, like an old manuscript
= amount | Amount | 0 | 1 | 1
= size | Pattern Size | 0.4 | 2.5 | 1
= paint | Page | #1f3f86
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let z = S(); let cream = vec3f(0.95, 0.89, 0.74) * (0.95 + 0.07 * fbm(q / 70.0)); let gold = vec3f(0.86, 0.66, 0.3) * (0.85 + 0.35 * noise(q / 11.0 + u.time * 0.3)); var f = mix(lux(c, 1.1), cream, 0.08); var r = mix(cream, f, k); if (!has()) { r = f; } r = mix(r, vec3f(0.35, 0.2, 0.12), rim(uv, 2.5) * 0.8);
  let m = arch(q, z, 150.0); let s = 118.0 * P(1); let v = abs(q - z * 0.5); let g = garden(v, s, 6.0); let sp = v / (s * 0.9); let cur = ln((length(fract(sp) - 0.5) - 0.33) * s * 0.9, 2.2); var p = col(P(2)); p = mix(p, gold, cur); p = mix(p, vec3f(0.4, 0.66, 0.7), part(g.y)); p = mix(p, vec3f(0.85, 0.35, 0.3), part(g.z)); p = mix(p, vec3f(0.98, 0.88, 0.7), part(g.z + 11.0)); p = mix(p, gold, ln(g.z, 2.2)); r = mix(r, p, part(-m)); r = mix(r, gold, max(ln(m, 6.0), ln(m + 16.0, 2.0)));
  let e = frm(uv); let t = vec2f(e.x - 30.0, cellf(e.y / 58.0) * 58.0); var y = vec3f(0.1, 0.2, 0.42); y = mix(y, gold, part(petal(t, 4.0, 19.0))); y = mix(y, vec3f(0.75, 0.2, 0.18), part(length(t) - 5.0)); y = mix(y, gold, max(ln(e.x - 55.0, 4.0), ln(e.x - 5.0, 5.0))); return mix(r, y, part(e.x - 58.0));
}

### egyptian_papyrus | Egyptian Hieroglyph | Folk Art | wants | Flat wall-painting colours on papyrus between columns of signs
= amount | Amount | 0 | 1 | 1
= size | Sign Size | 0.4 | 2.5 | 1
@smooth
fn sdl(p: vec2f, a: vec2f, b: vec2f) -> f32 { let d = b - a; return length(p - a - d * clamp(dot(p - a, d) / dot(d, d), 0.0, 1.0)); }
fn sign0(p: vec2f, n: i32) -> f32 {
  switch n {
    case 0: { return min(abs(length(vec2f(p.x * 1.3, p.y + 13.0)) - 10.0) - 2.4, min(sdl(p, vec2f(0.0, -2.0), vec2f(0.0, 27.0)), sdl(p, vec2f(-14.0, 5.0), vec2f(14.0, 5.0))) - 2.6); }
    case 1: { return min(max(abs(length(p - vec2f(0.0, 10.0)) - 24.0) - 2.4, p.y - 2.0), min(max(abs(length(p + vec2f(0.0, 14.0)) - 24.0) - 2.4, -p.y - 4.0), length(p + vec2f(0.0, 2.0)) - 7.0)); }
    case 2: { return abs(p.y - 5.0 * sign(cellf(p.x / 14.0)) * (abs(cellf(p.x / 7.0)) * 4.0 - 1.0)) * 0.6 - 2.0 + max(0.0, abs(p.x) - 24.0); }
    case 3: { return min(length(p) - 5.0, abs(length(p) - 17.0) - 2.4); }
    case 4: { return min(leaf(rot(p - vec2f(3.0, -3.0), -0.5), 22.0, 8.0), min(length(p - vec2f(20.0, -18.0)) - 6.0, min(sdl(p, vec2f(20.0, -18.0), vec2f(29.0, -15.0)), sdl(p, vec2f(2.0, 4.0), vec2f(2.0, 24.0))) - 1.8)); }
    case 5: { return max(abs(p.x) * 0.8 + abs(p.y - 10.0) * 0.0 - (p.y + 22.0) * 0.42, abs(p.y) - 22.0); }
    default: { return min(leaf(vec2f(p.y + 4.0, p.x - 3.0), 24.0, 8.0), sdl(p, vec2f(0.0, 8.0), vec2f(0.0, 27.0)) - 2.0); }
  }
}
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let z = S(); let fib = 0.93 + 0.07 * noise(vec2f(q.x / 90.0, q.y / 3.0)) + 0.06 * noise(vec2f(q.x / 3.5, q.y / 110.0)) - 0.03; let pap = vec3f(0.9, 0.79, 0.55) * fib; let ink = vec3f(0.17, 0.11, 0.08);
  var f = pick(c * 1.15, array<vec3f, 6>(vec3f(0.1, 0.09, 0.1), vec3f(0.62, 0.23, 0.13), vec3f(0.85, 0.6, 0.22), vec3f(0.93, 0.76, 0.52), vec3f(0.1, 0.33, 0.42), vec3f(0.72, 0.45, 0.28))) * fib; f = mix(f, c, 0.12);
  let s = 78.0 * P(1); let cx = q.x / s; let n = floor(z.x / s); let edge0 = min(floor(cx), n - 1.0 - floor(cx)); let p = vec2f(cellf(cx), cellf(q.y / s)) * 78.0; var b = pap; let id = i32(floor(hash(vec2f(floor(cx), floor(q.y / s))) * 7.0)) % 7; var sc = ink; if (id % 3 == 1) { sc = vec3f(0.6, 0.2, 0.12); } else if (id % 3 == 2) { sc = vec3f(0.08, 0.32, 0.42); } b = mix(b, sc, part(sign0(p, id)) * 0.92); b = mix(b, ink, ln(abs(p.x) - 39.0, 1.8) * 0.7);
  var r = mix(b, f, k); if (!has()) { r = mix(b, f, step(1.5, edge0)); } r = mix(r, ink, max(smoothstep(0.1, 0.22, ed(uv, 3.0)) * k * 0.9, rim(uv, 5.0)));
  let e = frm(uv); let ip = i32(floor(e.y / 40.0)) % 4; var y = vec3f(0.62, 0.22, 0.13); if (ip == 1) { y = vec3f(0.9, 0.75, 0.42); } else if (ip == 2) { y = vec3f(0.08, 0.34, 0.44); } else if (ip == 3) { y = vec3f(0.86, 0.58, 0.18); } y = mix(y * fib, ink, max(ln(abs(cellf(e.y / 40.0)) * 40.0 - 20.0, 2.0), max(ln(e.x - 38.0, 3.0), ln(e.x - 4.0, 5.0)))); return mix(r, y, part(e.x - 38.0));
}

### byzantine_icon | Byzantine Gold Icon | Folk Art | wants | Dark, warm paint and a halo on worn gold leaf
= amount | Amount | 0 | 1 | 1
= halo | Halo Size | 0.4 | 2 | 1
= wear | Wear | 0 | 1 | 0.5
@smooth
@head
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let z = S(); let h = HEAD(); let l = luma(c); var f = mix(c, tint(l, vec3f(0.12, 0.05, 0.03), vec3f(0.55, 0.28, 0.13), vec3f(0.95, 0.76, 0.46)), 0.6); f = mix(f, f * f * 1.35, 0.35); f += vec3f(0.5, 0.36, 0.16) * ln(cellf(l * 11.0) * 9.0, 0.8) * smoothstep(0.35, 0.6, l) * 0.35;
  let lf = floor(q / 190.0); let sq = 0.93 + 0.12 * hash(lf); let seam = ln(max(abs(cellf(q.x / 190.0)), abs(cellf(q.y / 190.0))) * 190.0 - 95.0, 1.5); let sw = pow(0.5 + 0.5 * sin((q.x + q.y * 0.6) / 420.0 - u.time * 0.8), 6.0); var g = mix(vec3f(0.62, 0.42, 0.13), vec3f(0.93, 0.72, 0.33), fbm(q / 130.0) + 0.35 * sw) * sq * (1.0 - 0.12 * seam);
  let r = q - vec2f(h.x * z.x, (h.y + h.z * 0.62) * z.y); let rad = h.z * z.y * 0.98 * P(1); let a = atan2(r.y, r.x); g = mix(g, g * 1.16 + 0.03, part(length(r) - rad)); g = mix(g, vec3f(0.45, 0.16, 0.08), ln(length(r) - rad, 4.0)); g = mix(g, vec3f(0.5, 0.3, 0.08), ln(length(r) - rad + 24.0, 2.0)); g = mix(g, vec3f(0.5, 0.3, 0.08), part(length(vec2f(length(r) - rad + 12.0, cellf(a * 9.0) * 0.11 * rad)) - 4.5));
  let cr = smoothstep(0.62, 0.7, fbm(q / 26.0)) * P(2); g = mix(g, vec3f(0.36, 0.17, 0.08), cr * 0.7); var y = mix(g, f, k); if (!has()) { y = f; } y = mix(y, vec3f(0.12, 0.05, 0.03), max(smoothstep(0.08, 0.2, ed(uv, 3.0)) * k * 0.7, rim(uv, 4.0))); let cv = cells(q / 46.0).z; y *= 1.0 - 0.3 * P(2) * (1.0 - smoothstep(0.0, 0.05, cv)); let e = frm(uv); y = mix(y, g * 0.8, part(e.x - 48.0)); return mix(y, vec3f(0.4, 0.13, 0.07), max(ln(e.x - 50.0, 5.0), part(e.x - 10.0)));
}
