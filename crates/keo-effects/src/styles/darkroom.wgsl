// Experimental photography and old printing.

### pinhole | Pinhole Camera | Darkroom | - | Soft all over, bright in the middle and dark round the edge
= amount | Amount | 0 | 1 | 1
= soft | Softness | 0 | 30 | 7 | px
= hole | Light Circle | 0.4 | 1.6 | 1
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let z = S(); let d = length((uv - 0.5) * z) / (min(z.x, z.y) * 0.5) / P(2); var b = vec4f(0.0); for (var i = 0; i < 24; i++) { let a = f32(i) * 2.39996; b += tex(uv + vec2f(cos(a), sin(a)) * px(P(1) * (0.6 + 0.8 * d)) * sqrt((f32(i) + 0.5) / 24.0)); } var r = lux(st(b / 24.0), 0.72); r = r * 0.82 * vec3f(1.05, 1.0, 0.86) + vec3f(0.05, 0.045, 0.03); r *= 0.12 + 1.02 * smoothstep(1.95, 0.35, d) * (0.98 + 0.02 * sin(u.time * 11.0)); let e = frm(uv).x; r *= smoothstep(6.0, 40.0, e + 12.0 * noise(q / 20.0)); return r + (hash(q + fract(u.time) * 50.0) - 0.5) * 0.09; }

### light_ribbon | Light Painting Ribbon | Darkroom | wants | Someone draws loops of light around the person in the dark
= amount | Amount | 0 | 1 | 1
= speed | Speed | 0.1 | 4 | 1
= color | Color | #ffb04a
= color2 | Second Color | #6a7bff
@head
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let z = S(); let h = HEAD(); let m = min(z.y, z.x * 1.2); let ctr = vec2f(h.x * z.x, min((h.y + h.z * 1.45) * z.y, z.y * 0.68)); var r = o * mix(0.2, 0.62, select(0.6, k, has())) * vec3f(0.85, 0.92, 1.15); var a = vec3f(0.0); var b = vec3f(0.0); var pp = vec2f(0.0); for (var i = 0; i <= 90; i++) { let s = f32(i) / 90.0; let t = s * 9.4 + u.time * 0.9 * P(1); let p = ctr + vec2f(cos(t) * (0.42 + 0.08 * sin(t * 0.31)), sin(t * 1.0 + 0.4) * 0.3 * cos(t * 0.23) + 0.12 * sin(t * 0.5)) * m; if (i > 0) { let ab = p - pp; let d = length(q - pp - ab * clamp(dot(q - pp, ab) / max(dot(ab, ab), 0.01), 0.0, 1.0)); let g = (exp(-d / 3.2) + 0.32 * exp(-d / 17.0)) * smoothstep(0.0, 0.25, s); let cc = mix(col(P(3)), col(P(2)), s) * g; if (sin(t + 0.4) > 0.0) { b = max(b, cc + vec3f(exp(-d / 1.8)) * 0.8); } else { a = max(a, cc + vec3f(exp(-d / 1.8)) * 0.8); } } pp = p; } let g2 = select(0.0, k, has()); r += a * (1.0 - g2) + b; r += o * (a + b) * 0.8 + col(P(2)) * o * 0.13; return r;
}

### panning_blur | Panning Motion Blur | Darkroom | wants | The person stays sharp while the world streaks past
= amount | Amount | 0 | 1 | 1
= length | Length | 20 | 500 | 210 | px
= angle | Angle | -90 | 90 | 0 | °
@plate
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let a = radians(P(2)); let d = vec2f(cos(a), sin(a)) * px(P(1)); var r = vec3f(0.0); let j = hash(uv * u.res); for (var i = 0; i < 36; i++) { r += st(tex(mir(uv + d * ((f32(i) + j) / 36.0 - 0.5)))); } r /= 36.0; if (!has()) { let m = smoothstep(0.55, 0.12, length((uv - 0.5) * vec2f(0.8, 0.6) * 1.6)); return mix(r, o, m); } var f = o; let e = d * 0.05; f = (o * 2.0 + st(orig(uv + e)) + st(orig(uv - e))) / 4.0; return mix(r, f, k); }

### star_trails | Star Trails | Darkroom | wants | Hours of turning stars above a night scene
= amount | Amount | 0 | 1 | 1
= trails | Trail Length | 0.05 | 1 | 0.45
= speed | Speed | 0 | 4 | 1
= horizon | Horizon | 0.2 | 1.2 | 0.72
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let z = S(); let p = q - vec2f(z.x * 0.56, z.y * 0.2); let r = length(p); let a = atan2(p.y, p.x) / 6.2832; let rg = floor(r / 8.5); var s = 0.0; var tc = vec3f(0.0); for (var i = 0; i < 2; i++) { let n = f32(i); let h = hash(vec2f(rg, 3.0 + n)); let f = fract(a + h + u.time * 0.006 * P(2)) ; let ln0 = P(1) * (0.25 + 0.5 * hash(vec2f(rg, 9.0 + n))); let on = smoothstep(0.0, 0.01, f) * smoothstep(ln0, ln0 * 0.75, f) * step(0.32, hash(vec2f(rg, 14.0 + n))); let w = ln(cellf(r / 8.5) * 8.5, 0.7 + 1.0 * h); s += w * on * (0.35 + 0.65 * h); tc += mix(vec3f(0.65, 0.78, 1.0), vec3f(1.0, 0.87, 0.7), hash(vec2f(rg, 20.0 + n))) * w * on * (0.3 + 0.7 * h); } let l = luma(o); var n0 = lux(o, 0.5) * vec3f(0.22, 0.28, 0.42) * 0.62; let sky = smoothstep(P(3), P(3) - 0.28, uv.y + 0.1 * (0.5 - l)); let bk = 1.0 - select(0.0, k, has()); let tr = smoothstep(0.22, 0.5, l); n0 = mix(n0, mix(vec3f(0.03, 0.05, 0.13), vec3f(0.12, 0.17, 0.3), uv.y) + tc * 1.25, sky * bk * mix(0.55, 1.0, tr)); let f = lux(o, 0.8) * vec3f(0.62, 0.62, 0.72); return mix(n0, f, 1.0 - bk);
}

### underwater_caustics | Underwater Caustics | Darkroom | - | Sunlight ripples over everything below the surface
= amount | Amount | 0 | 1 | 1
= size | Ripple Size | 0.4 | 2.5 | 1
= speed | Speed | 0.1 | 4 | 1
= water | Water | #0f9aa8
fn net(p0: vec2f, t: f32) -> f32 { var p = p0; var c = 1.0; for (var n = 1; n <= 4; n++) { let a = t * (1.0 - 3.5 / f32(n + 1)); p = p0 + vec2f(cos(a - p.x) + sin(a + p.y), sin(a - p.y) + cos(a + p.x)); c += 1.0 / length(vec2f(p0.x / (sin(p.x + a) / 0.005), p0.y / (cos(p.y + a) / 0.005))); } return pow(abs(1.17 - pow(c / 4.0, 1.4)), 8.0); }
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let t = u.time * P(2); let w = vec2f(sin(uv.y * 13.0 + t * 1.3), cos(uv.x * 11.0 + t)) * 0.0045; let i = st(tex(uv + w)); let g = q / (230.0 * P(1)); let v = noise(g * 2.0 + vec2f(t * 0.35, 0.0)); let v2 = noise(g * 2.0 + vec2f(7.0, -t * 0.3)); let n = cells(g * 1.6 + vec2f(v, v2) * 0.9 + t * 0.05); let n2 = cells(g * 1.25 + vec2f(v2, v) * 0.9 - t * 0.06 + 5.0); let cs = pow(1.0 - smoothstep(0.0, 0.42, n.z), 3.4) * 0.5 + pow(1.0 - smoothstep(0.0, 0.42, n2.z), 3.4) * 0.45; let wc = col(P(3)); var r = i * mix(vec3f(1.0), wc * 1.7 + 0.18, 0.62); r = mix(r, wc * (0.85 + 0.6 * (1.0 - uv.y)), 0.3); r += (0.25 + i) * cs * vec3f(0.75, 0.95, 0.9) * mix(0.75, 0.45, uv.y); let sf = smoothstep(0.17, 0.0, uv.y + 0.02 * sin(uv.x * 23.0 + t * 2.0)); r += vec3f(0.6, 0.85, 0.85) * sf * (0.3 + 0.5 * noise(vec2f(uv.x * 14.0 + t, uv.y * 60.0))); let ry = pow(noise(vec2f((uv.x + uv.y * 0.25) * 11.0, t * 0.3)), 3.0) * (1.0 - uv.y); return r + vec3f(0.5, 0.8, 0.8) * ry * 0.45; }

### uv_fluorescence | UV Fluorescence | Darkroom | wants | Lit only by a black light, with glowing whites and skin
= amount | Amount | 0 | 1 | 1
= glow | Glow | 0 | 2 | 1
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let l = luma(o); var g = vec3f(0.0); for (var i = 0; i < 16; i++) { let a = f32(i) * 2.39996; let s = tex(uv + vec2f(cos(a), sin(a)) * px(38.0) * sqrt(f32(i) / 16.0)).rgb; g += s * smoothstep(0.55, 0.95, luma(s)); } g /= 16.0; let sat = max(o.r, max(o.g, o.b)) - min(o.r, min(o.g, o.b)); let w = smoothstep(0.5, 0.95, l) * (1.0 - sat); let side = smoothstep(0.25, 0.75, uv.x + 0.08 * (l - 0.5)); var r = mix(vec3f(0.95, 0.1, 0.85), vec3f(0.12, 0.42, 1.0), side) * smoothstep(0.02, 0.85, l) * 1.25; r = mix(r, vec3f(0.3, 0.02, 0.75) * l * 1.6, smoothstep(0.45, 0.1, l) * 0.8); r += vec3f(0.55, 0.85, 1.0) * w * 0.9; r = mix(r * 0.32, r, select(1.0, k, has())); return r + vec3f(0.35, 0.35, 1.0) * luma(g) * 0.8 * P(1) + vec3f(0.03, 0.0, 0.08); }

### schlieren | Schlieren Airflow | Darkroom | wants | Shows warm air streaming off the person, as in a laboratory
= amount | Amount | 0 | 1 | 1
= size | Size | 0.4 | 2.5 | 1
= speed | Speed | 0.1 | 4 | 1
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let t = u.time * 0.5 * P(2); let r0 = 95.0 * P(1); let f = vec2f(fbm(q / (110.0 * P(1)) + vec2f(0.0, t * 1.6)), fbm(q / (110.0 * P(1)) + vec2f(8.0, t * 1.6))) - 0.5; let v = uv + f * px(70.0 * P(1)) + vec2f(0.0, px(26.0 * P(1)).y); let a = close(v, r0); let b = close(v + px(5.0), r0); let e = clamp((b - a) * 7.0, -1.0, 1.0); let bands = sin(a * 26.0 - t * 5.0); let on = smoothstep(0.02, 0.16, a) * (1.0 - k) * u.mb; var bg = mix(lux(o, 0.35), vec3f(luma(o)) * vec3f(0.92, 1.0, 1.04), 0.6); bg = mix(bg, vec3f(0.62, 0.66, 0.67), 0.25); if (!has()) { let n = fbm(q / (150.0 * P(1)) + vec2f(0.0, t)); let n2 = fbm((q + 6.0) / (150.0 * P(1)) + vec2f(0.0, t)); return bg + (n2 - n) * 6.5; } bg += (e * 0.75 + bands * 0.17) * on; return mix(bg, lux(o, 0.85), k); }

### ambrotype | Ambrotype Glass | Darkroom | - | A silver picture on dark glass with a rough, poured edge
= amount | Amount | 0 | 1 | 1
= damage | Damage | 0 | 1 | 0.6
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let l0 = dot(o, vec3f(0.12, 0.43, 0.45)); let s = l0 * l0 * (3.0 - 2.0 * l0); var r = mix(vec3f(0.045, 0.035, 0.03), vec3f(0.84, 0.78, 0.67), pow(clamp(mix(l0, s, 0.7), 0.0, 1.0), 0.86)); let e = frm(uv).x; let z = S(); let d = length((uv - 0.5) * vec2f(1.0, 1.1)); r *= 1.08 - 0.75 * smoothstep(0.32, 0.82, d); let pour = noise(vec2f(q.x / 240.0, q.y / 34.0)) * noise(q / 120.0); r += (pour - 0.25) * 0.14 * P(1); let sc = part(abs(cellf(q.x / 260.0 + 0.12 * noise(vec2f(q.y / 150.0, 1.0))) * 260.0) - 0.8) * step(0.62, noise(vec2f(floor(q.x / 260.0), q.y / 90.0))); r = mix(r, vec3f(0.9, 0.86, 0.76), sc * 0.55 * P(1)); let bl = cells(q / 100.0); r = mix(r, vec3f(0.05), part(bl.w * 100.0 - 7.0 * bl.x) * step(0.86, bl.y) * P(1)); let cn = min(q, z - q); let ce = cn.x + cn.y - 88.0; let ed0 = min(e - 26.0, ce) - 34.0 * (noise(q / 34.0) - 0.35) * P(1); r = mix(vec3f(0.055, 0.045, 0.04), r, smoothstep(-6.0, 9.0, ed0)); r = mix(r, vec3f(0.62, 0.55, 0.44), ln(ed0, 2.5) * 0.45); return r; }

### gum_bichromate | Gum Bichromate | Darkroom | - | Brushed pigment on rough paper, printed layer over layer
= amount | Amount | 0 | 1 | 1
= brush | Brush Edge | 0 | 1 | 0.7
= paper | Paper | #f0e6d2
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let g = noise(q / 3.2) * 0.6 + noise(q / 8.0) * 0.4; let s = px(3.0); let a = vec3f(st(tex(uv + s)).r, c.g, st(tex(uv - s)).b); var i = lux(a, 0.78); i = floor(i * 7.0 + g * 1.1) / 7.0; let pr = col(P(2)) * (0.93 + 0.1 * g); var r = pr * mix(vec3f(0.2, 0.17, 0.16), vec3f(1.0), i * 0.96 + 0.04); r = mix(r, pr, smoothstep(0.62, 0.85, g) * 0.3); let e = frm(uv); let br = noise(vec2f(e.x / 44.0, e.y / 9.0)) * 62.0 + noise(vec2f(e.y / 120.0, 3.0)) * 44.0; let m = smoothstep(-4.0, 8.0, e.x - 14.0 - br * P(1)); return mix(pr, r, m); }

### solarize | Solarization | Darkroom | - | The Sabattier effect: bright parts turn over and edges gain a line
= amount | Amount | 0 | 1 | 1
= turn | Turning Point | 0.2 | 0.9 | 0.72
= mono | Black and White | on
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let t = P(1); let v = mix(o, c, 0.4); let x = select(v, vec3f(luma(v)), P(2) > 0.5); let y = select(x / t, 1.0 - (x - t) / (1.0 - t) * 0.72, x > vec3f(t)); var r = y * y * (3.0 - 2.0 * y); let m = abs(luma(v) - t); r = mix(r, vec3f(1.0), smoothstep(0.05, 0.0, m) * 0.4); r = mix(r, vec3f(0.04), smoothstep(0.1, 0.24, ed(uv, 2.5)) * 0.6); return r * vec3f(0.97, 0.97, 1.0); }

### photogram | Photogram Rayograph | Darkroom | wants | Shapes laid on photo paper: a pale outline among leaves
= amount | Amount | 0 | 1 | 1
= size | Leaf Size | 0.4 | 2.5 | 1
= inner | Show Inside | 0 | 1 | 0.35
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let z = S(); var r = 0.11 + 0.05 * fbm(q / 60.0); let l = luma(c); var n = 0.0; for (var i = 0; i < 12; i++) { let a = f32(i); let h = vec2f(hash(vec2f(a, 1.0)), hash(vec2f(a, 2.0))); let sd = select(-1.0, 1.0, i % 2 == 0); let at0 = vec2f(0.5 + sd * (0.27 + 0.2 * h.x), (floor(a / 2.0) + 0.3 + 0.5 * h.y) / 6.0) * z; let p = rot(q - at0, h.x * 6.28 + 0.05 * sin(u.time * 0.6 + a)) / (1.35 * P(1)); var d = max(abs(p.y) - 1.4, abs(p.x) - 88.0); let t = clamp(floor(p.x / 21.0 + 0.5), -4.0, 4.0); let m = vec2f(p.x - t * 21.0, abs(p.y)); let sz = select(46.0 - (t + 4.0) * 4.6, 27.0 - (t + 4.0) * 1.6, h.y > 0.5); d = min(d, leaf(rot(m - vec2f(sz * 0.35, sz * 0.62), -1.0), sz * 0.72, select(5.0, 10.0, h.y > 0.5))); let s = part(d) * (0.72 + 0.25 * h.x); n = max(n, s + 0.14 * smoothstep(12.0, 0.0, d) * (1.0 - part(d))); } let bd = select(smoothstep(0.62, 0.3, l), k, has()); let ed0 = close(uv, 20.0); r = max(r, n * 0.95); r = mix(r, mix(0.76, 0.5 + 0.45 * (1.0 - l), P(2)) * mix(0.82, 1.08, ed0), bd * 0.93); r = max(r, n * bd * 0.95); r += rim(uv, 3.0) * 0.12; return vec3f(0.98, 0.97, 0.93) * r + (hash(q) - 0.5) * 0.04; }

### redscale | Redscale Film | Darkroom | - | Film loaded back to front: deep reds and burnt orange
= amount | Amount | 0 | 1 | 1
= exposure | Exposure | 0 | 1 | 0.45
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let l = dot(o, vec3f(0.35, 0.5, 0.15)); let e = l * mix(0.8, 1.35, P(1)); var r = vec3f(pow(clamp(e * 1.4, 0.0, 1.0), 0.72), pow(clamp(e, 0.0, 1.0), 1.5) * 0.74, pow(clamp(e, 0.0, 1.0), 2.9) * 0.42); r = mix(r, o * vec3f(1.15, 0.5, 0.25), 0.22); r += vec3f(0.3, 0.07, 0.0) * smoothstep(0.55, 0.0, uv.x + 0.12 * sin(uv.y * 5.0 + u.time * 0.4)) * 0.45; r *= 1.0 - 0.45 * smoothstep(0.42, 0.85, length(uv - 0.5)); return r + (hash(q + fract(u.time) * 60.0) - 0.5) * 0.075; }

### platinum_print | Platinum-Palladium Print | Darkroom | - | Long, velvety greys on warm paper with a brushed border
= amount | Amount | 0 | 1 | 1
= warm | Warmth | 0 | 1 | 0.5
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let l = pow(clamp(dot(o, vec3f(0.3, 0.55, 0.15)), 0.0, 1.0), 0.86); let t = 0.13 + 0.78 * mix(l, l * l * (3.0 - 2.0 * l), 0.25); let pr = mix(vec3f(0.93, 0.93, 0.92), vec3f(0.96, 0.92, 0.83), P(1)) * (0.97 + 0.04 * noise(q / 4.0)); let ink = mix(vec3f(0.12, 0.12, 0.13), vec3f(0.17, 0.13, 0.1), P(1)); let e = frm(uv); let br = noise(vec2f(e.y / 11.0, e.x / 50.0)) * 26.0; return mix(pr, mix(ink, pr, t), smoothstep(-3.0, 5.0, e.x - 14.0 - br)); }
