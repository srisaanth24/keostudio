// The picture made of, or set into, a real material.

### botanical_resin | Pressed Botanical Resin | Materials | wants | Set in a block of clear amber resin with pressed ferns and flowers
= amount | Amount | 0 | 1 | 1
= size | Plant Size | 0.4 | 2.5 | 1
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let z = S(); let e = frm(uv).x; let w = 46.0; let cl = max(k, 0.0); var b = mix(vec3f(0.93, 0.83, 0.55), o, 0.22); let s = P(1); let g = garden(q, 200.0 * s, 5.0); let v = rot(q + vec2f(60.0, 0.0), 0.35) / (260.0 * s); let fx0 = cellf(v.x) * 260.0 * s; let t = v.y * 13.0; let fr = part(max(leaf(vec2f(abs(fx0) - 34.0 * s, cellf(t) * 20.0 * s + abs(fx0) * 0.25), 40.0 * s, 7.0 * s), 0.0) - 0.5); 
  b = mix(b, vec3f(0.33, 0.45, 0.2), fr * 0.8); b = mix(b, vec3f(0.3, 0.38, 0.18), max(part(g.x), part(g.y)) * 0.8); b = mix(b, mix(vec3f(0.6, 0.35, 0.68), vec3f(0.95, 0.72, 0.25), step(0.5, g.w)), part(g.z + 5.0) * 0.88); b = mix(b, vec3f(0.55, 0.32, 0.1), part(mid(q, 200.0 * s) - 9.0 * s)); var f = o * vec3f(1.05, 0.99, 0.85) + vec3f(0.05, 0.035, 0.0); var r = mix(b * (0.8 + 0.2 * (1.0 - close(uv + px(-18.0), 34.0) * u.mb)), f, k); if (!has()) { r = mix(b, f, smoothstep(120.0, 260.0, e)); }
  let bu = cells(q / 74.0); let rb = 5.0 + 7.0 * bu.x; r += vec3f(0.5) * (ln(bu.w * 74.0 - rb, 1.2) + part(length(vec2f(bu.w * 74.0 - rb * 0.4, 2.0)) - 2.5) * 0.5) * step(0.72, bu.y) * (1.0 - 0.85 * select(0.0, k, has())); let hi = smoothstep(0.03, 0.0, abs(uv.x + uv.y * 0.35 - 0.36 - 0.05 * sin(u.time * 0.5))) * 0.17 + smoothstep(0.008, 0.0, abs(uv.x + uv.y * 0.35 - 0.44)) * 0.13; r += hi; r = mix(r, r * vec3f(0.82, 0.62, 0.35) + 0.1, smoothstep(w + 30.0, w, e)); r = mix(r, vec3f(1.0, 0.95, 0.8), ln(e - w - 3.0, 2.5) * 0.8);
  return mix(r, vec3f(0.93, 0.91, 0.86) * (0.86 + 0.14 * smoothstep(0.0, w, w - e)), part(e - w));
}

### terrarium | Terrarium Glass | Materials | wants | Your picture grows inside a glass jar with moss, soil and stones
= amount | Amount | 0 | 1 | 1
= zoom | Picture Size | 0.5 | 1.6 | 1
= room | Room | #f1efe9
fn fx(uv: vec2f) -> vec4f {
  let o = orig(uv); let z = S(); let q = uv * z - z * 0.5; let m = min(z.x, z.y) * 0.5; let p = q / m; let sh = smoothstep(-0.78, -0.5, p.y); let w = mix(0.5, 0.74, sh); let r = max(abs(p.x) - w, abs(p.y - 0.02) - 0.86); let jar = max(length(max(vec2f(abs(p.x) - w + 0.16, abs(p.y - 0.06) - 0.68), vec2f(0.0))) - 0.16, -p.y - 0.8); let g = P(1); let v = q / (z * g) / 0.82 + 0.5 + vec2f(0.0, -0.06); let bgc = col(P(2)) * (1.0 - 0.2 * smoothstep(0.8, 1.02, p.y + 0.12)) * (1.05 - 0.13 * length(p)); let a = m * aa() / m;
  var c = mix(vec3f(0.87, 0.92, 0.88), vec3f(0.72, 0.8, 0.72), smoothstep(-0.7, 0.7, p.y)); let ins = inside(clamp(v, vec2f(-1.0), vec2f(2.0))); let k = who(v); let pic = st(orig(mir(v))); c = mix(c, pic, select(1.0, k, has()) * ins); if (!has()) { c = pic; }
  let q2 = q + m; let hgt = 0.5 + 0.09 * fbm(vec2f(p.x * 4.0, 1.0)) + 0.05 * p.x * p.x; for (var i = 0; i < 9; i++) { let n = f32(i); let bx = (n / 8.0 - 0.5) * 1.35; let ln0 = 0.2 + 0.16 * hash(vec2f(n, 2.0)); let sw = 0.02 * sin(u.time * 1.1 + n); let t = clamp((hgt - p.y) / ln0, 0.0, 1.0); let cx = bx + (hash(vec2f(n, 5.0)) - 0.5) * 0.3 * t * t + sw * t; let d = abs(p.x - cx) - 0.05 * (1.0 - t) * (0.45 + 0.55 * abs(sin(t * 26.0))); let front = step(0.35, abs(bx)); c = mix(c, vec3f(0.24, 0.42, 0.16) * (0.7 + 0.7 * t), part(d * m) * step(0.01, t) * step(t, 0.99) * front); }
  let ms = noise(q2 / 9.0); if (p.y > hgt) { c = vec3f(0.25, 0.4, 0.12) * (0.55 + 0.9 * ms); let dp = p.y - hgt; if (dp > 0.09) { let cl = cells(q2 / 26.0); c = mix(vec3f(0.23, 0.15, 0.1), vec3f(0.42, 0.3, 0.2), cl.x) * (0.55 + 0.7 * ms); if (dp > 0.2) { c = mix(vec3f(0.5, 0.47, 0.43), vec3f(0.78, 0.74, 0.68), cl.y) * (0.45 + smoothstep(0.0, 0.25, cl.z)); } } }
  let ed0 = smoothstep(-0.13, 0.0, jar); c = mix(c, vec3f(0.75, 0.83, 0.8), ed0 * 0.55); c += smoothstep(0.03, 0.0, abs(p.x + w - 0.13)) * smoothstep(0.62, 0.2, abs(p.y)) * 0.45 + smoothstep(0.012, 0.0, abs(p.x - w + 0.09)) * smoothstep(0.5, 0.1, abs(p.y + 0.1)) * 0.4; var x = mix(bgc, c, part(jar * m)); x = mix(x, vec3f(0.5, 0.58, 0.56), ln(jar * m, 3.0) * 0.8); let lip = max(abs(p.x) - 0.54, abs(p.y + 0.83) - 0.055); x = mix(x, vec3f(0.8, 0.86, 0.84) + 0.2 * sin(p.y * 90.0) * 0.4, part(lip * m - 6.0) * 0.8); x = mix(x, vec3f(0.55, 0.62, 0.6), ln(lip * m - 6.0, 2.5) * 0.7);
  return ink_on(o, x, P(0));
}

### moss | Moss Living Art | Materials | wants | Overgrown with soft green moss and tiny leaves
= amount | Amount | 0 | 1 | 1
= size | Leaf Size | 0.4 | 2.5 | 1
= around | Also Behind | 0 | 1 | 0.45
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let a = cells(q / (15.0 * P(1))); let b = cells(q / (52.0 * P(1)) + 9.0); let l = luma(c); let h = smoothstep(0.0, 0.5, a.z) * (0.6 + 0.4 * a.x) + 0.3 * noise(q / 6.0) + 0.25 * smoothstep(0.0, 0.4, b.z); var g = tint(clamp(l * 0.95 + (a.y - 0.5) * 0.2, 0.0, 1.0), vec3f(0.08, 0.15, 0.04), vec3f(0.42, 0.56, 0.16), vec3f(0.86, 0.94, 0.5)); g = mix(g, vec3f(0.36, 0.33, 0.14), step(0.85, b.x) * 0.45); g *= 0.72 + 0.52 * h; let e = smoothstep(0.08, 0.2, ed(uv, 3.0)); g *= 1.0 - 0.45 * e; let m = select(1.0, max(k, P(2) * smoothstep(0.35, 0.6, fbm(q / 90.0))), has()); return mix(o * vec3f(0.85, 0.95, 0.8), g, m);
}

### stone_relief | Bas-Relief Stone | Materials | wants | Carved into a slab of pale stone, lit from one side
= amount | Amount | 0 | 1 | 1
= depth | Depth | 0 | 3 | 1.3
= angle | Light Angle | 0 | 360 | 225 | °
= stone | Stone | #c9b896
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let a = radians(P(2)); let l = vec2f(cos(a), sin(a)); let e = frm(uv).x; var g = gr(uv, 3.0) * 0.8 + gr(uv, 9.0) * 0.85; if (has()) { let d = px(9.0); g += vec2f(who(uv + vec2f(d.x, 0.0)) - who(uv - vec2f(d.x, 0.0)), who(uv + vec2f(0.0, d.y)) - who(uv - vec2f(0.0, d.y))) * 0.42; } g *= mix(0.55, 1.0, k); let n = vec2f(noise(q / 4.0) - noise(q / 4.0 + 0.5), noise(q / 4.0 + 9.0) - noise(q / 4.0 + 9.5)) * 0.13; var s = 0.74 - dot(g * P(1) + n, l) * 0.95; s += (luma(c) - 0.5) * 0.26; s *= 1.0 - 0.25 * (1.0 - close(uv + l * px(20.0), 30.0)) * 0.0; var r = col(P(3)) * s * (0.88 + 0.24 * fbm(q / 40.0)) * 1.18; r = mix(r, r * 0.72, step(0.78, noise(q / 7.0)) * 0.4); let w = 52.0; let q2 = uv * S() - S() * 0.5; let sd = dot(normalize(q2), -l) * 0.0; let bev = select(1.0, 1.16, e < w); r *= bev; r *= 1.0 - 0.5 * exp(-max(e - w, 0.0) / 9.0) * step(w, e); return r * (1.0 + 0.3 * ln(e - w, 2.5));
}

### liquid_chrome | Liquid Chrome | Materials | wants | Poured in mirror-bright metal
= amount | Amount | 0 | 1 | 1
= speed | Speed | 0 | 4 | 1
= person | Only the Person | off
= color | Tint | #f2f5fa
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let m = metal(uv, q, u.time * 0.35 * P(1)); var r = mix(vec3f(0.03, 0.04, 0.07), col(P(3)), clamp(m, 0.0, 1.0)); r += vec3f(0.0, 0.02, 0.06) * (1.0 - clamp(m, 0.0, 1.0)); let on = select(1.0, k, P(2) > 0.5); return mix(o, r, on);
}

### holo_foil | Holographic Foil | Materials | wants | Rainbow foil that shifts as if you tilt it
= amount | Amount | 0 | 1 | 1
= speed | Speed | 0 | 4 | 1
= keep | Keep Picture | 0 | 1 | 0.35
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let l = luma(c); let g = gr(uv, 6.0); let t = u.time * 0.12 * P(1); let v = fbm(q / 330.0 + vec2f(t, t * 0.7)) * 1.8 + (q.x + q.y) / 1300.0 + l * 0.55 + (g.x + g.y) * 1.4 + t; let h = 0.5 + 0.5 * cos(6.2832 * (vec3f(v) + vec3f(0.0, 0.33, 0.6))); var r = mix(vec3f(0.88, 0.88, 0.97), h, 0.5) * (0.5 + 0.78 * smoothstep(0.02, 0.9, l)); r = mix(r, r * mix(vec3f(0.7), c * 1.6, 0.75), P(2)); let sp = pow(0.5 + 0.5 * sin(v * 19.0), 12.0); r += sp * 0.28; r += step(0.985, hash(floor(q / 5.0))) * 0.45 * step(0.4, sin(v * 24.0)); return mix(r, vec3f(0.24, 0.2, 0.45), max(smoothstep(0.07, 0.2, ed(uv, 2.5)) * 0.75, rim(uv, 3.0) * 0.7));
}

### glass_card | Frosted Glassmorphism | Materials | wants | A frosted glass card floats behind the person, the rest softly blurred
= amount | Amount | 0 | 1 | 1
= size | Card Size | 0.3 | 1 | 0.72
= blur | Blur | 0 | 60 | 22 | px
= tint | Glass | #ffffff
fn soft0(uv: vec2f, r: f32) -> vec3f { var c = vec4f(0.0); let j = hash(uv * u.res) * 0.6; for (var i = 0; i < 40; i++) { let a = f32(i) * 2.39996 + j; c += tex(uv + vec2f(cos(a), sin(a)) * px(r) * sqrt((f32(i) + 0.5) / 40.0)); } return st(c / 40.0); }
fn box0(p: vec2f, h: vec2f, r: f32) -> f32 { let d = abs(p) - h + r; return length(max(d, vec2f(0.0))) + min(max(d.x, d.y), 0.0) - r; }
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let z = S(); let m = min(z.x, z.y) * P(1); let fl = 7.0 * sin(u.time * 0.8); let p = q - z * 0.5 - vec2f(0.0, fl); let a = box0(p, vec2f(m * 0.5, m * 0.54), 34.0); let b = box0(p - vec2f(-m * 0.56, m * -0.18 - fl * 2.0), vec2f(m * 0.24, m * 0.22), 26.0); let bg = soft0(uv, P(2)); let fr = soft0(uv, P(2) * 2.6); var r = bg * 0.95; let gl = mix(fr, col(P(3)), 0.2) * (1.0 + 0.12 * smoothstep(m * 0.5, -m * 0.5, p.x + p.y)); r = mix(r, r * 0.8, smoothstep(40.0, 0.0, max(a, 0.0)) * 0.45); r = mix(r, gl, part(b) * 0.9); r = mix(r, col(P(3)), ln(b, 1.6) * 0.6); r = mix(r, gl, part(a)); r = mix(r, col(P(3)), ln(a, 2.0) * 0.8); r += part(a) * smoothstep(14.0, 0.0, abs(p.x + p.y * 0.5 + m * 0.2)) * 0.1; if (!has()) { return mix(r, o, part(a + 22.0)); } return mix(r, o, k);
}

### jelly | Transparent Jelly | Materials | wants | Moulded in clear, wobbling fruit jelly
= amount | Amount | 0 | 1 | 1
= color | Flavour | #ff7a00
= wobble | Wobble | 0 | 2 | 0.6
= room | Room | #f6f3ea
@smooth
fn fx(uv: vec2f) -> vec4f {
  let o = orig(uv); let w = P(2) * 0.007; let v = uv + vec2f(sin(uv.y * 11.0 + u.time * 6.0), cos(uv.x * 9.0 + u.time * 5.0)) * w * (1.1 - uv.y); let c = st(tex(v)); let k = who(v); let l = luma(c); let q = v * S(); var g = gr(v, 4.0) + gr(v, 12.0) * 1.2; let kk = close(v, 34.0); let d = px(18.0); if (has()) { g += vec2f(who(v + vec2f(d.x, 0.0)) - who(v - vec2f(d.x, 0.0)), who(v + vec2f(0.0, d.y)) - who(v - vec2f(0.0, d.y))) * 0.3; } let j = col(P(1)); let sp = smoothstep(0.6, 1.0, 0.5 + 0.5 * sin((sl(v, 12.0) * 1.7 + g.x * 0.3 + g.y * 0.5) * 6.2832 + 0.6)); var r = mix(j * 0.42, j, smoothstep(0.05, 0.6, l)); r = mix(r, mix(j, vec3f(1.0, 0.95, 0.7), 0.6), smoothstep(0.5, 1.0, l) * 0.8); r = mix(r, min(j * 1.5 + 0.08, vec3f(1.0)), (1.0 - smoothstep(0.45, 1.0, kk)) * 0.6 * u.mb); r += sp * 0.24; let b = cells(q / 48.0); r += ln(b.w * 48.0 - 4.0 - 5.0 * b.x, 1.0) * step(0.75, b.y) * 0.4;
  let sh = who(v - vec2f(0.0, px(20.0).y) - vec2f(px(16.0).x, 0.0)); let bg = col(P(3)) * mix(vec3f(1.0), mix(j, vec3f(1.0), 0.45) * 0.92, close(uv - px(22.0), 46.0) * 0.6 * u.mb); return ink_on(o, mix(bg, r, k), P(0));
}

### kintsugi | Kintsugi Gold Ceramic | Materials | - | Broken like a bowl and joined again with veins of gold
= amount | Amount | 0 | 1 | 1
= size | Piece Size | 0.4 | 3 | 1
= grow | Cracks Appear | off
= gold | Gold | #e3b04b
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let s = 330.0 * P(1); let w = vec2f(noise(q / 55.0), noise(q / 55.0 + 30.0)) * 0.16; let a = cells(q / s + w); let l = luma(c); var r = mix(o, c, 0.5) * (0.96 + 0.08 * a.x); r = mix(r, r + 0.12, smoothstep(0.75, 1.0, noise(q / 260.0))); r += smoothstep(0.02, 0.0, abs(uv.x - uv.y * 0.4 - 0.2)) * 0.06; let on = select(1.0, smoothstep(0.0, 0.12, part_of(0.0, 0.7) * 1.3 - distance(uv, vec2f(0.5)) * 0.9), P(2) > 0.5); let wd = 4.5 * (0.6 + 0.9 * noise(q / 30.0)); let d = a.z * s * 0.5; let g = col(P(3)); let sh = 0.65 + 0.75 * pow(0.5 + 0.5 * sin((q.x + q.y) / 60.0 - u.time * 2.0 + noise(q / 20.0) * 4.0), 3.0); r = mix(r, r * 0.55, smoothstep(wd * 2.6, wd, d) * on); return mix(r, g * sh + vec3f(0.12) * smoothstep(wd * 0.5, 0.0, d), part(d - wd) * on);
}

### velvet_blacklight | Velvet Blacklight | Materials | wants | A black velvet poster glowing under ultraviolet light
= amount | Amount | 0 | 1 | 1
= glow | Glow | 0 | 2 | 1
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let l = luma(c); let v = gr(uv, 7.0); var h = tint(clamp(l * 1.25, 0.0, 1.0), vec3f(0.1, 0.0, 0.22), vec3f(0.55, 0.08, 0.95), vec3f(0.25, 0.75, 1.0)); let warm = clamp((c.r - c.b) * 2.2, 0.0, 1.0); h = mix(h, h * vec3f(1.5, 0.5, 0.95), warm * 0.55); let green = clamp((c.g - max(c.r, c.b)) * 5.0, 0.0, 1.0); h = mix(h, vec3f(0.05, 0.75, 0.55) * l * 1.6, green * 0.7); var b = h * mix(0.42, 1.0, select(1.0, k, has())) * smoothstep(0.08, 0.5, l + 0.1); b = b * (0.4 + 0.75 * noise(q / 3.2)) * (0.75 + 0.45 * noise(vec2f(q.x / 3.0, q.y / 14.0))); b += vec3f(0.35, 0.2, 1.0) * (abs(v.x) + abs(v.y)) * 1.1 * P(1); return b * 1.5 * (0.93 + 0.07 * sin(u.time * 9.0)) + vec3f(0.02, 0.0, 0.05);
}

### latte_art | Latte Art Foam | Materials | wants | Poured into the foam of a coffee cup
= amount | Amount | 0 | 1 | 1
= size | Cup Size | 0.6 | 1.3 | 1
= table | Table | #7a4a2a
@smooth
fn fx(uv: vec2f) -> vec4f {
  let o = orig(uv); let z = S(); let q = uv * z - z * 0.5; let R = min(z.x, z.y) * 0.45 * P(1); let r = length(q); let a = atan2(q.y, q.x); let gr0 = fbm(vec2f(q.x / 260.0, q.y / 12.0)); var c = col(P(2)) * (0.65 + 0.6 * gr0) * (0.9 + 0.1 * step(4.0, abs(cellf(q.y / 210.0)) * 210.0)); c *= 1.0 - 0.55 * smoothstep(R * 1.35, R * 0.95, length(q - vec2f(18.0, 26.0))); let hd = max(abs(length((q - vec2f(R * 1.1, R * 0.12)) * vec2f(1.0, 1.25)) - R * 0.24) - R * 0.06, 0.0); c = mix(c, vec3f(0.93, 0.91, 0.87), part(hd - 1.0)); c = mix(c, mix(vec3f(0.97, 0.96, 0.93), vec3f(0.75, 0.72, 0.68), smoothstep(R * 0.9, R * 1.1, r + q.y * 0.12)), part(r - R * 1.08));
  let sw = q + vec2f(sin(q.y / 60.0 + u.time * 0.4), cos(q.x / 60.0 + u.time * 0.4)) * 5.0; let v = uv; let t = st(tex(v + (sw - q) / z)); let l = luma(t); let k = who(v); let spi = sin(r / 26.0 - a * 2.0 + 3.0 * fbm(q / 170.0)); var f = mix(vec3f(0.56, 0.32, 0.15), vec3f(0.95, 0.85, 0.68), smoothstep(-0.3, 0.9, spi)); let p = tint(smoothstep(0.08, 0.85, l), vec3f(0.27, 0.13, 0.05), vec3f(0.7, 0.44, 0.22), vec3f(0.99, 0.94, 0.83)); f = mix(f, p, select(1.0, k, has())); f = mix(f, vec3f(0.3, 0.15, 0.06), rim(v, 3.0) * 0.6); let b = cells(q / 17.0); f += (ln(b.w * 17.0 - 3.5 * b.x, 0.8) * 0.16) * step(0.55, b.y); f *= 0.95 + 0.08 * noise(q / 5.0); f = mix(f, vec3f(0.4, 0.2, 0.08), smoothstep(R * 0.93, R, r) * 0.7); return ink_on(o, mix(c, f, part(r - R)), P(0));
}

### cake_frosting | Cake Frosting Piping | Materials | wants | Painted in buttercream with piped shells round the edge
= amount | Amount | 0 | 1 | 1
= size | Piping Size | 0.5 | 2 | 1
= cream | Cream | #fbf0da
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let s = 74.0 * P(1); let v = rot(q, 0.5); let st1 = noise(vec2f(v.x / 46.0, v.y / 7.0)); let g = gr(uv, 5.0); let cr = col(P(2)); var f = mix(lux(c, 1.12), cr, 0.17) * (0.84 + 0.3 * st1) + (g.x + g.y) * 0.3; var b = cr * (0.92 + 0.1 * noise(vec2f(q.x / 120.0, q.y / 11.0))); let i = floor(q / 60.0); let sp = q - (i + 0.2 + 0.6 * vec2f(hash(i), hash(i + 5.0))) * 60.0; let sr = rot(sp, hash(i + 2.0) * 6.28); b = mix(b, hue(hash(i + 8.0)) * 0.55 + 0.42, part(length(vec2f(max(abs(sr.x) - 8.0, 0.0), sr.y)) - 3.6) * step(0.45, hash(i + 11.0))); var r = mix(b, f, k); if (!has()) { r = f; } r *= 1.0 - 0.28 * rim(uv + px(-4.0), 7.0) ; let e = frm(uv); let t = cellf(e.y / s); let sh = length(vec2f((e.x - s * 0.56) / (s * 0.52), t * 1.75 + (e.x / s - 0.5) * 0.45)); let rg = 0.5 + 0.5 * sin(atan2(e.x - s * 1.2, t * s) * 13.0); var y = cr * (0.72 + 0.34 * (1.0 - sh) + 0.15 * rg); r *= 1.0 - 0.3 * smoothstep(1.28, 1.0, sh); r = mix(r, y, smoothstep(1.02, 0.97, sh)); let z = S(); let cn = min(q, z - q) - s * 1.25; let rr = length(cn); let an = atan2(cn.y, cn.x); let ro = 0.5 + 0.5 * sin(rr / s * 16.0 - an * 1.0); let rc = mix(cr, vec3f(0.97, 0.6, 0.66), step(0.5, hash(floor(q / z * 2.0) + 3.0))); return mix(r, rc * (0.7 + 0.36 * ro), part(rr - s * (0.98 + 0.05 * sin(an * 9.0))));
}

### gingerbread | Gingerbread Cookie | Materials | wants | Baked as a cookie and outlined with white icing
= amount | Amount | 0 | 1 | 1
= icing | Icing | 0 | 1 | 0.7
= room | Table | #f4efe6
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let l = luma(c); let m = grow(uv, 26.0); let nr = close(uv, 40.0); let tx = 0.85 + 0.25 * noise(q / 6.0) + 0.1 * noise(q / 2.5); let ck = mix(vec3f(0.5, 0.25, 0.1), vec3f(0.83, 0.52, 0.25), smoothstep(0.02, 0.75, l)) * tx; let ln1 = max(smoothstep(0.1, 0.17, ed(uv, 5.0)), 0.0); let ice = vec3f(0.99, 0.97, 0.93); var r = ck * mix(0.72, 1.0, smoothstep(0.3, 0.75, nr)); r = mix(r, ice * (0.92 + 0.1 * noise(q / 8.0)), max(ln1 * k * P(1), rim(uv, 5.0) * min(P(1) * 1.4, 1.0))); let i = floor(q / 46.0); let sp = q - (i + 0.5) * 46.0; r = mix(r, hue(hash(i + 3.0)) * 0.6 + 0.3, part(length(sp) - 5.0) * step(0.86, hash(i)) * k * P(1)); let sh = grow(uv - px(13.0), 26.0); var b = col(P(2)); let cb = cells(q / 60.0 + 4.0); b = mix(b, vec3f(0.62, 0.36, 0.16), part(cb.w * 60.0 - 5.0 * cb.x) * step(0.82, cb.y)); b *= 1.0 - 0.4 * sh; if (!has()) { return r; } return mix(b, r, m);
}

### street_chalk | 3D Chalk Street Art | Materials | wants | Drawn in chalk on worn asphalt that you look down on
= amount | Amount | 0 | 1 | 1
= tilt | Tilt | 0 | 1 | 0.6
= wear | Wear | 0 | 1 | 0.4
@smooth
fn fx(uv: vec2f) -> vec4f {
  let o = orig(uv); let z = S(); let y = uv.y; let per = mix(1.0, 0.55 + 0.45 * y, P(1)); let v = vec2f((uv.x - 0.5) / per * mix(1.0, 0.82, P(1)) + 0.5, mix(y, (y - 0.1) / 0.9, P(1))); let g = v * z; let a = noise(g / 2.6) * 0.6 + noise(g / 6.0) * 0.4; let cr = cells(g / 300.0 + vec2f(noise(g / 50.0), noise(g / 50.0 + 8.0)) * 0.2); var b = mix(vec3f(0.27, 0.28, 0.3), vec3f(0.46, 0.46, 0.47), a) * (0.88 + 0.3 * fbm(g / 200.0)); b = mix(b, vec3f(0.12), part(cr.z * 150.0 - 2.4) * 0.8); let c = st(tex(v)); let k = who(v); let pg = noise(vec2f(g.x + g.y, (g.x - g.y) * 0.22) / 7.0); let ch = smoothstep(P(2) * 0.55 - 0.05, P(2) * 0.55 + 0.45, a * 0.75 + pg * 0.35); var p = lux(c, 1.35) * 0.95 + 0.08; p = mix(p, vec3f(0.97), max(rim(v, 5.0), smoothstep(0.12, 0.3, ed(v, 3.0)) * 0.3)); let hl = select(0.55, 1.0, k > 0.5); let q0 = min(min(v.x, 1.0 - v.x) * z.x, min(v.y, 1.0 - v.y) * z.y); let fade = smoothstep(0.0, 70.0, q0 - 40.0 * noise(g / 60.0)); let m = select(1.0, max(k, 0.5 * smoothstep(0.42, 0.62, fbm(g / 120.0)) + 0.25), has()); return ink_on(o, mix(b, p, ch * m * fade * 0.95), P(0));
}

### perler_beads | Perler Bead Art | Materials | - | Ironed together from little plastic tubes
= amount | Amount | 0 | 1 | 1
= size | Bead Size | 10 | 60 | 22 | px
fn fx(uv: vec2f) -> vec4f {
  let o = orig(uv); let s = max(P(1), 4.0 / unit()); let q = uv * S(); let i = floor(q / s); let p = (q / s - i - 0.5) * 2.0; let c0 = (i + 0.5) * s / S(); var c = vec4f(0.0); for (var y = 0; y < 3; y++) { for (var x = 0; x < 3; x++) { c += tex(c0 + (vec2f(f32(x), f32(y)) - 1.0) * s * 0.28 / S()); } } var b = lux(st(c / 9.0), 1.35); b = floor(b * 7.0 + 0.5) / 7.0; let r = length(p); let a = 2.0 * aa() / s; let ring = smoothstep(1.0 + a, 0.96 - a, r) * smoothstep(0.34 - a, 0.42 + a, r); let sh = 0.86 + 0.3 * smoothstep(0.5, -0.8, p.x + p.y) + 0.25 * smoothstep(0.25, 0.0, abs(r - 0.72)) * smoothstep(0.2, 0.9, -(p.x + p.y) * 0.7); return ink_on(o, mix(b * 0.32, b * sh, ring), P(0));
}

### string_art | String and Nail Art | Materials | wants | Thread wound between nails on a wooden board
= amount | Amount | 0 | 1 | 1
= density | Threads | 0.4 | 2 | 1
= wood | Wood | #8a5a33
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f {
  let gn = fbm(vec2f(q.x / 420.0, q.y / 16.0) + noise(q / 300.0)); var w = col(P(2)) * (0.6 + 0.75 * gn); w *= 1.0 - 0.45 * ln(cellf(q.y / 270.0) * 270.0, 2.5); let l = luma(c); let s = 15.0 / P(1); var t = 0.0; var sh = 0.0; for (var i = 0; i < 6; i++) { let a = f32(i) * 0.5236 + 0.2; let v = rot(q, a); let n = floor(v.y / s); let j = (hash(vec2f(n, f32(i))) - 0.5) * s * 0.5; let d = cellf(v.y / s) * s + j + 3.0 * sin(v.x / 190.0 + n); let need = smoothstep(f32(i) / 7.0, f32(i) / 7.0 + 0.2, l + 0.1); t = max(t, ln(d, 1.25) * need); sh = max(sh, ln(d - 4.0, 2.0) * need); } let m = select(1.0, k, has()); var f = mix(w * (1.0 - 0.4 * sh * m), c, 0.3 * m); f = mix(f, min(lux(c, 1.25) * 1.35 + 0.12, vec3f(1.0)), t * m); let g = q / 34.0; let nl = length(vec2f(cellf(g.x), cellf(g.y))) * 34.0; let by = max(rim(uv, 16.0), smoothstep(0.1, 0.2, ed(uv, 14.0)) * m); f = mix(f, vec3f(0.1), part(length(vec2f(cellf(g.x) - 0.1, cellf(g.y) - 0.12)) * 34.0 - 6.0) * step(0.5, by) * 0.5); f = mix(f, vec3f(0.85, 0.83, 0.78) * (1.1 - nl * 0.09), part(nl - 5.5) * step(0.5, by)); return f;
}
