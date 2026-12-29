// Drawn and painted styles, and moods.

### scratchboard | Scratchboard | Illustration | wants | White scratches cut into black ink
= amount | Amount | 0 | 1 | 1
= size | Line Size | 0.4 | 2.5 | 1
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let l = luma(c) * mix(0.62, 1.12, select(1.0, k, has())); let s = 7.5 * P(1); let g = gr(uv, 9.0); let a = 0.7 + 1.1 * (g.x + g.y) + 0.5 * noise(q / 130.0); let v = rot(q, a); let w = rot(q, a + 1.1); let j = noise(q / 21.0) * 0.8; var x = ln(cellf(v.y / s + j) * s, 2.7 * smoothstep(0.22, 0.95, l)) * smoothstep(0.17, 0.3, l) * step(0.22, noise(vec2f(v.x / 36.0, floor(v.y / s + j)))); x = max(x, ln(cellf(w.y / s + j) * s, 2.2 * smoothstep(0.5, 1.0, l)) * step(0.5, l)); x = max(x, smoothstep(0.86, 0.98, l)); x = max(x, max(smoothstep(0.1, 0.2, ed(uv, 2.5)) * 0.85, rim(uv, 3.0))); return mix(vec3f(0.035, 0.035, 0.04), vec3f(0.95, 0.94, 0.9), x);
}

### stippling | Stippling Dotwork | Illustration | wants | Shaded with thousands of ink dots
= amount | Amount | 0 | 1 | 1
= size | Dot Size | 0.4 | 2.5 | 1
= ink | Ink | #17171c
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let l = clamp((luma(c) - 0.06) * 1.18 + select(0.0, 0.16 * (1.0 - k), has()), 0.0, 1.0); let s = 7.6 * P(1); var x = 0.0; for (var n = 0; n < 2; n++) { let g = rot(q, 0.5 + f32(n)) / s + f32(n) * 13.0; let i = floor(g); for (var j = 0; j < 4; j++) { let z = i + vec2f(f32(j % 2), f32(j / 2)) - step(vec2f(0.0), 0.5 - fract(g)); let p = z + 0.5 + (vec2f(hash(z), hash(z + 7.0)) - 0.5) * 0.8; let r = 0.6 * sqrt(clamp(1.0 - l - 0.12 * hash(z + 3.0), 0.0, 1.0)); x = max(x, part((distance(g, p) - r) * s)); } } x = max(x, max(smoothstep(0.1, 0.18, ed(uv, 2.5)), rim(uv, 3.0))); return mix(vec3f(0.975, 0.965, 0.94), col(P(2)), x);
}

### travel_poster | Vintage Travel Poster | Illustration | wants | Flat sunlit colours on a printed poster
= amount | Amount | 0 | 1 | 1
= levels | Colours | 3 | 10 | 5
= sun | Sun Rays | 0 | 1 | 0.6
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let z = S(); let e = frm(uv).x; let l = luma(c); let n = P(1); let lq = (floor(l * n) + smoothstep(0.35, 0.65, fract(l * n))) / n; var f = c * (lq + 0.04) / (l + 0.04); f = mix(lux(f, 1.15), tint(lq * 1.1, vec3f(0.11, 0.2, 0.24), vec3f(0.78, 0.47, 0.22), vec3f(1.0, 0.89, 0.62)), 0.5); var b = mix(lux(c * (lq + 0.04) / (l + 0.04), 0.9), tint(lq * 1.25, vec3f(0.12, 0.26, 0.26), vec3f(0.48, 0.55, 0.3), vec3f(1.0, 0.84, 0.5)), 0.7); let d = q - vec2f(z.x * 0.5, z.y * 0.3); let ry = step(0.5, fract(atan2(d.y, d.x) * 3.82 + u.time * 0.05)); b = mix(b, vec3f(1.0, 0.88, 0.56), (ry * 0.28 + part(length(d) - 250.0) * 0.5) * P(2) * smoothstep(0.75, 0.25, uv.y)); var r = mix(b, f, k); if (!has()) { r = f; } r = mix(r, vec3f(0.16, 0.12, 0.12), rim(uv, 3.0) * 0.8); r = mix(vec3f(0.96, 0.91, 0.78), r, part(38.0 - e)); return r * (0.94 + 0.09 * noise(q / 3.0)) ;
}

### pulp_cover | Pulp Magazine Cover | Illustration | wants | Hot painted colours on a worn paperback
= amount | Amount | 0 | 1 | 1
= wear | Wear | 0 | 1 | 0.6
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  var f = lux(c, 1.55); f = mix(f, f * f * (3.0 - 2.0 * f), 0.6) * vec3f(1.12, 1.0, 0.82); let g = gr(uv, 6.0); f += (g.x + g.y) * 0.35; f *= mix(0.62, 1.06, select(1.0, k, has())); f = mix(f, vec3f(0.08, 0.05, 0.06), max(smoothstep(0.14, 0.32, ed(uv, 3.0)) * 0.6, rim(uv, 3.5))); let v = rot(q, 0.6); f *= 0.93 + 0.14 * noise(vec2f(v.x / 40.0, v.y / 6.0)); let e = frm(uv).x; let fold = max(ln(cellf(q.x / 900.0 + 0.23) * 900.0 + 7.0 * noise(vec2f(q.y / 60.0, 1.0)), 1.6), ln(cellf(q.y / 760.0 + 0.4) * 760.0 + 7.0 * noise(vec2f(q.x / 60.0, 5.0)), 1.6)); let sc = step(0.77, noise(q / 9.0)) * step(0.55, fbm(q / 150.0)); let ew = smoothstep(26.0, 6.0, e - 34.0 * noise(q / 26.0)); f = mix(f, f * vec3f(1.0, 0.9, 0.68) + 0.05, 0.55); return mix(f, vec3f(0.92, 0.86, 0.72), clamp(fold * 0.6 + sc * 0.6 + ew, 0.0, 1.0) * P(1));
}

### atomic_age | Atomic Age 1950s | Illustration | wants | Starbursts and boomerangs in mid-century colours
= amount | Amount | 0 | 1 | 1
= size | Shape Size | 0.4 | 2 | 1
@smooth
fn star0(p: vec2f, r: f32) -> f32 { let a = atan2(p.y, p.x); let n = cellf(a / 0.7854 + 0.5) * 0.7854; let l = length(p); let t = l * abs(sin(n)); let rr = r * select(0.62, 1.0, fract(floor(a / 0.7854 + 0.5) * 0.5) > 0.25); return min(max(t - 2.4, l - rr), length(vec2f(l * cos(n) - rr, l * sin(n))) - r * 0.09); }
fn boom(p: vec2f, r: f32) -> f32 { let a = length(p) - r; let b = length(p - vec2f(r * 0.46, -r * 0.34)) - r * 0.98; return max(a, -b); }
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let l = luma(c); var f = lux(c, 1.0); let n = floor(l * 5.0 + 0.5) / 5.0; f = mix(f * (n + 0.06) / (l + 0.06), pick(c * 1.1, array<vec3f, 6>(vec3f(0.2, 0.17, 0.17), vec3f(0.86, 0.4, 0.22), vec3f(0.92, 0.7, 0.36), vec3f(0.97, 0.87, 0.72), vec3f(0.2, 0.5, 0.5), vec3f(0.6, 0.4, 0.22))), 0.4); let s = 330.0 * P(1); let row = floor(q.y / s); let gx = q.x / s + 0.5 * row; let i = vec2f(floor(gx), row); let p = vec2f(cellf(gx), cellf(q.y / s)) * s + (vec2f(hash(i), hash(i + 4.0)) - 0.5) * s * 0.3; let h = hash(i + 9.0); let t = u.time * 0.35; var b = vec3f(0.95, 0.9, 0.78); b = mix(b, vec3f(0.62, 0.8, 0.74), part(petal(q - S() * vec2f(0.32, 0.45), 1.5, S().x * 0.36))); var cc = vec3f(0.86, 0.33, 0.2); if (h > 0.66) { cc = vec3f(0.93, 0.68, 0.2); } else if (h > 0.4) { cc = vec3f(0.12, 0.46, 0.48); } let r0 = s * 0.27; let m = hash(i + 15.0); var d = 0.0; if (m < 0.45) { d = star0(rot(p, t * (h - 0.5) * 2.0), r0); } else if (m < 0.75) { d = boom(rot(p, h * 6.28 + sin(t + h * 9.0) * 0.3), r0 * 0.9); } else { d = min(length(p) - 12.0, abs(length(p * vec2f(1.0, 2.6)) - r0 * 0.9) * 0.5 - 2.4); d = min(d, abs(length(rot(p, 1.05) * vec2f(1.0, 2.6)) - r0 * 0.9) * 0.5 - 2.4); d = min(d, abs(length(rot(p, -1.05) * vec2f(1.0, 2.6)) - r0 * 0.9) * 0.5 - 2.4); } b = mix(b, cc, part(d)); var r = mix(b, f, k); if (!has()) { let e = frm(uv).x; r = mix(b, f, smoothstep(150.0, 154.0, e)); } r = mix(r, vec3f(0.17, 0.14, 0.15), max(rim(uv, 3.5), smoothstep(0.15, 0.3, ed(uv, 3.0)) * k * 0.45)); return r * (0.96 + 0.05 * noise(q / 3.0));
}

### flat_memphis | Corporate Memphis | Illustration | wants | Smooth flat shapes in cheerful app colours
= amount | Amount | 0 | 1 | 1
= sky | Sky | #bfe6f2
= hills | Hills | #3f9d7c
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  var a = vec4f(0.0); for (var i = 0; i < 24; i++) { let t = f32(i) * 2.39996; let v = uv + vec2f(cos(t), sin(t)) * px(9.0) * sqrt(f32(i) / 24.0); a += tex(v); } let m = st(a / 24.0); var f = pick(m * 1.16, array<vec3f, 6>(vec3f(0.18, 0.14, 0.42), vec3f(0.95, 0.42, 0.29), vec3f(0.99, 0.72, 0.36), vec3f(1.0, 0.8, 0.7), vec3f(0.18, 0.42, 0.78), vec3f(0.8, 0.86, 0.95))); let z = S(); let x = q.x; let dr = u.time * 14.0; var b = col(P(1)); let cl = min(length((vec2f(cellf((x + dr) / 700.0) * 700.0, q.y - z.y * 0.17)) * vec2f(0.55, 1.0)), length((vec2f(cellf((x + dr) / 700.0 + 0.12) * 700.0, q.y - z.y * 0.14)) * vec2f(0.8, 1.0))) - 44.0; b = mix(b, vec3f(1.0), part(cl)); for (var i = 0; i < 3; i++) { let n = f32(i); let y = z.y * (0.42 + 0.17 * n) + 70.0 * sin(x / (260.0 + 50.0 * n) + n * 2.1); let tx = cellf(x / 270.0 + n * 0.37); let tr = min(length(vec2f(tx * 270.0, (q.y - y + 120.0) * 0.72)) - 62.0, max(abs(tx * 270.0) - 7.0, max(y - 120.0 - q.y, q.y - y))); let cc = col(P(2)) * (1.22 - 0.24 * n) + vec3f(0.06, 0.06, 0.1) * (1.0 - n * 0.5); b = mix(b, cc * 0.86, part(tr)); b = mix(b, cc, part(y - q.y)); } var r = mix(b, f, k); if (!has()) { r = f; } return r;
}

### kawaii_sticker | Kawaii Pastel Sticker | Illustration | wants | A soft pastel sticker with a white edge and twinkling stars
= amount | Amount | 0 | 1 | 1
= room | Background | #ffd3e2
= edge | White Edge | 0 | 50 | 20 | px
@smooth
fn tw(p: vec2f, r: f32) -> f32 { let a = abs(p) / r; return pow(pow(a.x, 0.55) + pow(a.y, 0.55), 1.818) * r - r; }
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let l = luma(c); let n = floor(l * 5.0 + 0.5) / 5.0; var f = c * (n + 0.12) / (l + 0.12); f = lux(f, 1.3) * 0.62 + 0.4; f = mix(f, f * vec3f(1.04, 0.95, 0.99), 0.7); f = mix(f, vec3f(0.42, 0.27, 0.3), max(smoothstep(0.13, 0.3, ed(uv, 3.0)) * 0.55, rim(uv, 4.0) * 0.85)); if (!has()) { let e = frm(uv).x; return mix(vec3f(1.0), f, part(26.0 - e)); } let w = grow(uv, P(2)); let sh = grow(uv - px(9.0), P(2)); var b = col(P(1)); let i = floor(q / 210.0); let p = q - (i + 0.25 + 0.5 * vec2f(hash(i), hash(i + 3.0))) * 210.0; let bl = 0.6 + 0.4 * sin(u.time * 3.0 + hash(i) * 20.0); let kd = hash(i + 6.0); b = mix(b, mix(vec3f(1.0, 0.95, 0.7), vec3f(1.0), step(0.5, kd)), part(tw(p, (20.0 + 26.0 * kd) * bl))); b = mix(b, vec3f(1.0), part(length(p - vec2f(52.0, 34.0)) - 6.0) * 0.8); b *= 1.0 - 0.16 * sh; b = mix(b, vec3f(1.0), w); return mix(b, f, k);
}

### horror_hatching | Horror Manga Hatching | Illustration | wants | Dense black pen lines and heavy shadow
= amount | Amount | 0 | 1 | 1
= dread | Darkness | 0 | 1 | 0.55
= shiver | Shiver | 0 | 1 | 0.4
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q0: vec2f, k: f32) -> vec3f {
  let n = floor(u.time * 7.0); let q = q0 + vec2f(noise(q0 / 45.0 + n), noise(q0 / 45.0 + n + 40.0)) * 7.0 * P(2); let l = clamp((luma(c) - 0.05) * 1.25, 0.0, 1.0) * mix(1.0 - 0.6 * P(1), 1.12, select(1.0, k, has())); let d = q - S() * vec2f(0.5, 0.4); let s = 8.0; var x = 0.0; let w = noise(q / 34.0) * 1.1; let a = array<f32, 4>(0.75, -0.6, 0.12, 1.45); let th = array<f32, 4>(0.78, 0.56, 0.38, 0.22); for (var i = 0; i < 4; i++) { let v = rot(q, a[i]); let r = floor(v.y / s + w); x = max(x, ln(cellf(v.y / s + w) * s, 1.0 + 2.6 * smoothstep(th[i], th[i] - 0.4, l)) * smoothstep(th[i] + 0.03, th[i] - 0.05, l) * step(0.12, noise(vec2f(v.x / 60.0, r)))); } let rd = atan2(d.y, d.x) * 90.0; x = max(x, step(0.5, noise(vec2f(rd, 2.0))) * smoothstep(0.62, 1.05, length(d) / (S().y * 0.75) + 0.2 * noise(vec2f(rd, 7.0))) * P(1) * (1.0 - select(0.0, k, has()))); x = max(x, max(smoothstep(0.08, 0.15, ed(uv, 2.5)), rim(uv, 4.5))); x = max(x, smoothstep(0.13, 0.08, l)); return mix(vec3f(0.95, 0.945, 0.92), vec3f(0.03), x);
}

### liminal_space | Liminal Space | Illustration | wants | An empty place at a strange hour, lit by a flash
= amount | Amount | 0 | 1 | 0.9
= flash | Flash | 0 | 1 | 0.6
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let l = luma(o); var b = lux(o, 0.45) * vec3f(0.62, 0.75, 0.86); b = b * 0.45 + vec3f(0.015, 0.03, 0.045); let d = length((uv - vec2f(0.5, 0.55)) * vec2f(S().x / S().y, 1.0)); b *= smoothstep(1.15, 0.2, d) * 0.85 + 0.2; b += vec3f(0.1, 0.13, 0.13) * fbm(q / 300.0 + vec2f(u.time * 0.08, 0.0)) * smoothstep(0.2, 0.9, uv.y); let f = lux(o, 0.85) * vec3f(1.04, 1.02, 0.9) * mix(0.62, 1.12, P(1)); var r = mix(b, f, k); if (!has()) { r = mix(b, f, smoothstep(0.75, 0.1, d) * P(1)); } r *= 0.965 + 0.035 * sin(u.time * 50.0) * step(0.86, noise(vec2f(u.time * 3.0, 1.0))); return r + (hash(q + fract(u.time) * 91.0) - 0.5) * 0.07; }

### dreamcore | Dreamcore | Illustration | wants | Pink clouds drift through a soft, unreal place
= amount | Amount | 0 | 1 | 1
= clouds | Clouds | 0 | 1 | 0.7
= speed | Speed | 0 | 4 | 1
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  var g = vec3f(0.0); for (var i = 0; i < 16; i++) { let a = f32(i) * 2.39996; g += tex(uv + vec2f(cos(a), sin(a)) * px(34.0) * sqrt(f32(i) / 16.0)).rgb; } g /= 16.0; var f = mix(c, 1.0 - (1.0 - c) * (1.0 - g * 0.55), 0.75); f = lux(f, 1.15) * 0.86 + vec3f(0.1, 0.07, 0.12); var b = mix(f, mix(vec3f(0.65, 0.88, 0.95), vec3f(0.98, 0.78, 0.92), smoothstep(0.9, 0.0, uv.y)), 0.42); for (var i = 0; i < 6; i++) { let n = f32(i); let z = S(); let x = fract(hash(vec2f(n, 1.0)) + u.time * 0.012 * P(2) * (0.6 + n * 0.2)) * 1.5 - 0.25; let p = q - vec2f(x, 0.12 + 0.62 * hash(vec2f(n, 4.0))) * z; let s = 55.0 + 60.0 * hash(vec2f(n, 7.0)); let w = noise(p / 24.0 + n) * 14.0; var d = length(p * vec2f(0.62, 1.0)) - s * 0.55; d = min(d, length(p - vec2f(-s * 0.7, s * 0.12)) - s * 0.42); d = min(d, length(p - vec2f(s * 0.72, s * 0.14)) - s * 0.38); d = max(d + w, p.y - s * 0.42); let cl = mix(vec3f(1.0, 0.93, 0.98), vec3f(0.79, 0.62, 0.92), smoothstep(-s * 0.4, s * 0.4, p.y)); b = mix(b, cl, smoothstep(9.0, -9.0, d) * P(1)); } var r = mix(b, f, k); if (!has()) { r = mix(b, f, 0.55); } return r + (hash(q) - 0.5) * 0.03;
}

### dark_academia | Dark Academia | Illustration | - | Old libraries, tweed and candlelight
= amount | Amount | 0 | 1 | 0.9
= candle | Candlelight | 0 | 1 | 0.5
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let l = luma(o); var r = lux(o, 0.62); r = mix(r, tint(l, vec3f(0.07, 0.045, 0.03), vec3f(0.42, 0.29, 0.18), vec3f(0.93, 0.8, 0.6)), 0.5); r = mix(r, r * r * (3.0 - 2.0 * r), 0.7) * 0.86; let d = length((uv - 0.5) * vec2f(1.1, 1.0)); r *= 1.0 - 0.75 * smoothstep(0.3, 0.8, d); let fl = 0.8 + 0.2 * noise(vec2f(u.time * 5.0, 2.0)); r += vec3f(0.9, 0.48, 0.14) * smoothstep(0.8, 0.0, distance(uv, vec2f(0.08, 0.72))) * 0.36 * P(1) * fl; return r + (hash(q + fract(u.time) * 71.0) - 0.5) * 0.06; }

### goblincore | Goblincore | Illustration | wants | Damp moss, mushrooms and drifting spores
= amount | Amount | 0 | 1 | 1
= mushrooms | Mushrooms | 0 | 1 | 0.8
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let l = luma(o); let z = S(); var r = mix(lux(o, 1.05), tint(l, vec3f(0.05, 0.08, 0.03), vec3f(0.36, 0.38, 0.17), vec3f(0.92, 0.89, 0.62)), 0.42); r *= mix(0.72, 1.04, select(1.0, k, has())); let bk = 1.0 - select(0.0, k, has()); let ms = smoothstep(0.55, 0.75, fbm(q / 70.0)) * smoothstep(0.35, 1.0, uv.y); r = mix(r, vec3f(0.22, 0.32, 0.09) * (0.55 + 0.9 * noise(q / 6.0)), ms * bk * 0.7); for (var i = 0; i < 9; i++) { let n = f32(i); let h = 60.0 + 90.0 * hash(vec2f(n, 3.0)); let x = (n + 0.5 + (hash(vec2f(n, 5.0)) - 0.5) * 0.7) / 9.0 * z.x; let p = q - vec2f(x, z.y + 6.0); let s = h * 0.42; let stem = max(abs(p.x + 6.0 * sin(p.y / 40.0)) - s * 0.2, -p.y - h); let cap = max(length((p + vec2f(0.0, h)) * vec2f(1.0, 1.25)) - s, p.y + h - s * 0.12); if (P(1) * 1.05 > hash(vec2f(n, 8.0))) { r = mix(r, vec3f(0.86, 0.78, 0.6) * (0.65 + 0.35 * smoothstep(-s * 0.2, s * 0.2, -p.x)), part(stem)); r = mix(r, mix(vec3f(0.62, 0.17, 0.08), vec3f(0.78, 0.42, 0.18), step(0.55, hash(vec2f(n, 9.0)))) * (0.7 + 0.5 * smoothstep(s * 0.4, -s * 0.6, p.x + p.y + h)), part(cap)); let sp = cells((p + vec2f(0.0, h)) / (s * 0.5) + n); r = mix(r, vec3f(0.95, 0.9, 0.78), part(cap + 3.0) * part((sp.w - 0.2) * s * 0.5) * step(0.4, sp.x)); } } let i = floor(q / 90.0 + vec2f(0.0, u.time * 0.2)); let p = fract(q / 90.0 + vec2f(0.0, u.time * 0.2)) - 0.5 - 0.35 * vec2f(sin(u.time + hash(i) * 9.0), cos(u.time * 0.8 + hash(i + 2.0) * 9.0)); return r + vec3f(0.85, 0.9, 0.45) * smoothstep(0.07, 0.0, length(p)) * step(0.72, hash(i + 5.0)) * 0.6;
}

### fairycore | Fairycore | Illustration | wants | Glowing motes, little wings and flowers in golden light
= amount | Amount | 0 | 1 | 1
= sparkle | Sparkle | 0 | 1 | 0.8
= speed | Speed | 0 | 4 | 1
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  var g = vec3f(0.0); for (var i = 0; i < 16; i++) { let a = f32(i) * 2.39996; g += tex(uv + vec2f(cos(a), sin(a)) * px(46.0) * sqrt(f32(i) / 16.0)).rgb; } g /= 16.0; let z = S(); let bk = 1.0 - select(0.0, k, has()); var r = 1.0 - (1.0 - o * vec3f(1.0, 1.02, 0.94)) * (1.0 - g * g * vec3f(0.75, 0.72, 0.5)); r += vec3f(0.98, 0.93, 0.55) * smoothstep(0.9, 0.0, distance(uv, vec2f(0.2, 0.05))) * 0.32 * (0.4 + 0.6 * bk); for (var i = 0; i < 26; i++) { let n = f32(i); let t = u.time * P(2); let p = vec2f(fract(hash(vec2f(n, 1.0)) + 0.03 * sin(t * 0.6 + n * 2.0)), fract(hash(vec2f(n, 2.0)) - t * 0.02 * (0.5 + hash(vec2f(n, 6.0))))) * z; let d = q - p; let b = (0.5 + 0.5 * sin(t * 2.4 + n * 2.7)) * P(1); let l = length(d); if (i < 5) { let fl = 0.45 + 0.55 * abs(sin(t * 9.0 + n)); let w = vec2f(abs(d.x) / fl, d.y); let wing = min(leaf(rot(w - vec2f(15.0, -11.0), 0.75), 24.0, 11.0), leaf(rot(w - vec2f(11.0, 10.0), -0.7), 16.0, 8.0)); r += vec3f(1.0, 0.95, 0.6) * (part(wing) * 0.6 + exp(-l / 34.0) * 0.5) * P(1) * (0.35 + 0.65 * bk); } else { r += vec3f(1.0, 0.94, 0.62) * (exp(-l / 13.0) * 0.9 + part(l - 3.0)) * b * (0.4 + 0.6 * bk); } } for (var i = 0; i < 10; i++) { let n = f32(i); let s = 26.0 + 24.0 * hash(vec2f(n, 21.0)); let p = q - vec2f((n + hash(vec2f(n, 22.0))) / 10.0 * z.x, z.y - 14.0 - 95.0 * hash(vec2f(n, 23.0))); let d = petal(rot(p, n + 0.1 * sin(u.time + n)), 5.0, s); r = mix(r, mix(vec3f(0.98, 0.72, 0.86), vec3f(0.93, 0.85, 1.0), hash(vec2f(n, 24.0))) * (0.75 + 0.3 * length(p) / s), part(d) * bk); r = mix(r, vec3f(1.0, 0.86, 0.4), part(length(p) - s * 0.2) * bk); } return r;
}

### cassette_futurism | Cassette Futurism | Illustration | wants | Beige machines, warning stripes and an amber read-out
= amount | Amount | 0 | 1 | 1
= size | Panel Size | 0.5 | 2 | 1
= light | Lamp | #ff8a1f
fn rbox(p: vec2f, h: vec2f, r: f32) -> f32 { let d = abs(p) - h + r; return length(max(d, vec2f(0.0))) + min(max(d.x, d.y), 0.0) - r; }
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let bg = vec3f(0.87, 0.81, 0.69) * (0.96 + 0.05 * noise(q / 4.0)); let ink = vec3f(0.23, 0.2, 0.18); let lamp = col(P(2)); let s = P(1); let w = vec2f(290.0, 200.0) * s; let i = floor(q / w); let p = (q - (i + 0.5) * w) / s; let m = i32(floor(hash(i + 2.0) * 4.0)); let on = step(0.5, fract(u.time * 0.8 + hash(i))); var b = bg; let bd = rbox(p, vec2f(125.0, 80.0), 12.0); b = mix(b, mix(vec3f(0.72, 0.64, 0.52), vec3f(0.55, 0.5, 0.44), hash(i)), part(bd)); b = mix(b, ink, ln(bd, 2.4));
  if (m == 0) { let lb = rbox(p + vec2f(0.0, 12.0), vec2f(100.0, 48.0), 8.0); b = mix(b, vec3f(0.93, 0.88, 0.76), part(lb)); b = mix(b, lamp, part(max(abs(p.y + 38.0) - 7.0, lb))); b = mix(b, ink, part(rbox(p + vec2f(0.0, 6.0), vec2f(62.0, 22.0), 20.0))); let h = vec2f(abs(p.x) - 38.0, p.y + 6.0); let v = rot(h, u.time * 2.5); b = mix(b, vec3f(0.9), part(length(h) - 15.0)); b = mix(b, ink, part(max(length(h) - 11.0, -(abs(v.x) - 3.0))) * 0.6); b = mix(b, ink, part(max(abs(p.y - 62.0) - 12.0, abs(p.x) - 60.0 + p.y * 0.2)) * 0.5); }
  else if (m == 1) { let sc = rbox(p + vec2f(0.0, 12.0), vec2f(98.0, 48.0), 10.0); b = mix(b, vec3f(0.08, 0.06, 0.04), part(sc)); let y = p.y + 12.0 + 26.0 * sin(p.x / 13.0 + u.time * 5.0) * exp(-p.x * p.x / 3200.0); b += lamp * part(sc) * (exp(-abs(y) / 3.0) + 0.16 * ln(cellf(p.x / 24.0) * 24.0, 0.8) + 0.16 * ln(cellf(p.y / 24.0) * 24.0, 0.8)); b = mix(b, lamp * (0.35 + 0.75 * on), part(length(p - vec2f(-84.0, 60.0)) - 8.0)); }
  else if (m == 2) { let g = vec2f(cellf(p.x / 42.0) * 42.0, cellf(p.y / 42.0) * 42.0); let id = floor(p / 42.0) + i * 7.0; let bt = rbox(g, vec2f(16.0, 16.0), 5.0); let lt = step(0.7, hash(id + floor(u.time * 1.5))); b = mix(b, mix(mix(vec3f(0.92, 0.87, 0.77), vec3f(0.62, 0.2, 0.14), step(0.82, hash(id))), lamp * 1.1, lt), part(max(bt, bd + 12.0))); }
  else { let sp = length(vec2f(cellf(p.x / 13.0), cellf(p.y / 13.0))) * 13.0 - 3.6; b = mix(b, ink, part(max(sp, length(p + vec2f(48.0, 0.0)) - 58.0))); let a = p - vec2f(66.0, 0.0); b = mix(b, vec3f(0.95, 0.91, 0.82), part(length(a) - 40.0)); b = mix(b, ink, ln(length(a) - 40.0, 2.4)); let v = rot(a, 0.8 + 0.7 * sin(u.time * 1.7 + hash(i) * 9.0)); b = mix(b, vec3f(0.7, 0.15, 0.1), part(max(abs(v.x) - 2.2, max(v.y, -v.y - 34.0)))); }
  let f = mix(o, tint(luma(o), vec3f(0.16, 0.11, 0.09), vec3f(0.62, 0.45, 0.3), vec3f(0.99, 0.92, 0.78)), 0.28); var r = mix(b, f, k); let e = frm(uv); if (!has()) { r = mix(b, f, smoothstep(170.0, 173.0, e.x)); } r = mix(r, ink, rim(uv, 3.0) * 0.5); let st1 = step(0.0, sin((q.x + q.y) * 0.13)); return mix(r, mix(vec3f(0.12), vec3f(0.95, 0.68, 0.12), st1), part(abs(q.y - S().y + 13.0) - 13.0));
}

### afrofuturism | Afrofuturism | Illustration | wants | Glowing geometric circuits, deep violet and gold
= amount | Amount | 0 | 1 | 1
= glow | Glow | 0 | 2 | 1
= color | Light | #29e6ff
= color2 | Second Light | #b14bff
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let l = luma(c); let z = S(); var f = mix(c, tint(l, vec3f(0.05, 0.03, 0.13), vec3f(0.42, 0.24, 0.42), vec3f(1.0, 0.85, 0.66)), 0.36); let bk = 1.0 - select(0.0, k, has()); var b = tint(l * 0.95, vec3f(0.02, 0.02, 0.1), vec3f(0.09, 0.24, 0.48), vec3f(0.5, 0.78, 0.95)) * 0.85; var r = mix(b, f, 1.0 - bk); if (!has()) { r = mix(b, f, 0.6); } let s = 92.0; let p = q / s; let i = floor(p); let t = fract(p) - 0.5; let h = hash(i); var d = 9e3; if (h < 0.3) { d = abs(length(t - vec2f(0.5)) - 0.5); d = min(d, abs(length(t + vec2f(0.5)) - 0.5)); } else if (h < 0.55) { d = abs(length(t - vec2f(0.5, -0.5)) - 0.5); d = min(d, abs(length(t + vec2f(0.5, -0.5)) - 0.5)); } else if (h < 0.75) { d = min(abs(abs(t.x) + abs(t.y) - 0.36), abs(abs(t.x) + abs(t.y) - 0.2)); } else { d = min(abs(length(t) - 0.3), length(t) - 0.09); } let run = 0.45 + 0.55 * sin(u.time * 2.2 - (q.x + q.y) / 150.0 + h * 5.0); let gc = mix(col(P(2)), col(P(3)), 0.5 + 0.5 * sin(q.x / 260.0 + q.y / 190.0)); let e = ln(d * s, 1.7) + 0.4 * exp(-max(d, 0.0) * s / 7.0); let warm = smoothstep(0.02, 0.2, c.r - c.b) * smoothstep(0.62, 0.35, l) * smoothstep(0.08, 0.2, l); r += gc * e * max(run, 0.12) * P(1) * (bk * 0.5 + (1.0 - bk) * warm * 0.95); let rm = rim(uv, 3.0); let hl = (close(uv, 46.0)) * bk; r += gc * (hl * 0.65 + rm * 0.7) * P(1) * u.mb; r += vec3f(1.0, 0.78, 0.32) * smoothstep(0.12, 0.26, ed(uv, 3.0)) * (1.0 - bk) * 0.32 * P(1); return r;
}

### wabi_sabi | Wabi-Sabi | Illustration | wants | Quiet, faded colour on cracked plaster
= amount | Amount | 0 | 1 | 1
= cracks | Cracks | 0 | 1 | 0.6
= wall | Wall | #ddd0b8
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let wl = col(P(2)) * (0.86 + 0.2 * fbm(q / 170.0) + 0.07 * noise(q / 5.0)); let l = luma(o); var f = lux(o, 0.62); f = mix(f, wl * (0.42 + 0.72 * l), 0.3); var b = mix(wl, wl * (0.55 + 0.6 * l), 0.12); let a = cells(q / 430.0 + vec2f(noise(q / 80.0), noise(q / 80.0 + 6.0)) * 0.35); let ck = part(a.z * 215.0 - 3.2 * noise(q / 40.0)) * step(0.36, noise(q / 190.0 + 3.0)); var r = mix(b, f, select(1.0, k * (0.9 + 0.1 * noise(q / 9.0)), has())); r = mix(r, r * 0.45, ck * P(1)); r = mix(r, r + 0.08, part(a.z * 215.0 - 9.0) * (1.0 - ck) * P(1) * 0.5); let pt = smoothstep(0.69, 0.75, fbm(q / 120.0 + 11.0)); r = mix(r, wl * 0.86, pt * 0.45 * (1.0 - select(0.0, k, has()) * 0.8)); return r * (1.0 - 0.25 * smoothstep(0.4, 0.85, length(uv - 0.5))); }
