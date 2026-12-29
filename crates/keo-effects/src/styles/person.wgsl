// Things that happen to, around or behind the person, and tricks with the whole picture.

### squish_inflate | Squish and Inflate | VFX | wants | The person swells up and squashes down like a balloon
= amount | Amount | 0 | 1 | 0.6
= speed | Speed | 0.1 | 4 | 1
@plate
@head
fn fx(uv: vec2f) -> vec4f { let h = HEAD(); let t = u.time * 2.6 * P(1); let s = sin(t) * P(0); let c = vec2f(h.x, 1.0); let d = uv - c; let as0 = asp(); let sx = 1.0 + 0.3 * s; let sy = 1.0 - 0.2 * s; var v = c + d / vec2f(sx, sy); let m = vec2f(h.x, h.y + h.z * 0.6); let e = (v - m) * as0; let r = length(e) / max(h.z * 1.15, 0.05); v = m + e / as0 * (1.0 - 0.34 * max(s, 0.0) * exp(-r * r * 1.2) + 0.12 * max(-s, 0.0) * exp(-r * r)); if (!has()) { return orig(mir(v)); } let k = who(v) * inside(vec2f(v.x, 0.5)); return mix(select(tex(uv), tex(uv + px(3.0)), max(uv.x * u.res.x, uv.y * u.res.y) < 1.6), orig(v), k); }

### crumble_dust | Crumble to Dust | VFX | needs | The person breaks into dust that the wind carries off
= amount | Dust | 0 | 1 | 0.8
= start | Begins At | 0 | 1 | 0.15
= end | Gone At | 0 | 1 | 0.95
= angle | Wind | -180 | 180 | -160 | °
@plate
fn fx(uv: vec2f) -> vec4f {
  let q = uv * S(); let a = radians(P(3)); let w = vec2f(cos(a), sin(a)); let g = mix(0.02, 1.1, clamp((u.prog - P(1)) / max(P(2) - P(1), 0.02), 0.0, 1.0)); let bg = tex(uv); let o = orig(uv); let f0 = dot((uv - 0.5), w) * -1.25 + 0.5 + 0.16 * (fbm(q / 90.0) - 0.5) * 2.0; let gone = smoothstep(g + 0.02, g - 0.02, 1.0 - (1.0 - f0)); var r = mix(bg, o, who(uv) * (1.0 - gone)); let edge0 = smoothstep(0.07, 0.0, abs(f0 - g)) * who(uv); r = vec4f(r.rgb * (1.0 - edge0 * 0.35), r.a);
  for (var i = 0; i < 16; i++) { let n = f32(i); let ag = (n + 0.5) / 16.0; let sz = mix(9.0, 4.5, ag); let cu = vec2f(noise(q / 120.0 + n + u.time * 0.4), noise(q / 120.0 + 30.0 + n - u.time * 0.4)) - 0.5; let v = q - w * ag * 430.0 - cu * 260.0 * ag; let ce = (floor(v / sz) + 0.5) * sz; let s = ce / S(); let fs = dot((s - 0.5), w) * -1.25 + 0.5 + 0.16 * (fbm(ce / 90.0) - 0.5) * 2.0; let born = g - fs; let on = smoothstep(0.03, 0.0, abs(born - ag * 0.42)) * who(s) * inside(s) * step(1.0 - P(0) * (0.85 - 0.6 * ag), hash(ce + n)); let d = length(v - ce) - sz * 0.42; r = mix(r, orig(s) * vec4f(vec3f(0.85), 1.0), part(d) * on); } return r;
}

### cake_slice | Turn to Cake | VFX | needs | A knife cuts through and the person is cake inside
= amount | Opening | 0 | 1 | 0.5
= at | Cut Position | 0.2 | 0.9 | 0.54
= start | Cut At | 0 | 1 | 0.2
= cream | Cream | #fff4e2
= jam | Jam | #c2183c
@plate
fn fx(uv: vec2f) -> vec4f {
  let z = S(); let q = uv * z; let t = part_of(P(2), P(2) + 0.3); let sw = part_of(max(P(2) - 0.12, 0.0), P(2) + 0.02); let n = normalize(vec2f(1.0, 0.34)); let m = vec2f(-n.y, n.x); let c = vec2f(P(1), 0.62) * z; let gap = t * P(0) * 340.0; let d = dot(q - c, n); let bg = tex(uv); var r = bg; if (d < 0.0) { r = mix(bg, orig(uv), who(uv)); }
  let sh = q - n * gap + m * t * -8.0; let v = sh / z; if (d > gap) { r = mix(r, orig(v), who(v) * inside(v)); } let e = q - n * d; let kb = who(clamp((e - n * 3.0) / z, vec2f(0.0), vec2f(1.0))); if (d >= 0.0 && d <= gap && gap > 1.0) { let y = dot(q - c, m) + d * 0.16; let cr = noise(q / 6.0) * 0.5 + noise(q / 15.0) * 0.5; let f = fract(y / 190.0 + 0.25); var s = mix(vec3f(0.93, 0.76, 0.44), vec3f(0.99, 0.87, 0.6), cr) * (0.88 + 0.12 * cr); s = mix(s, s * 0.8, step(0.8, cr)); if (f > 0.42 && f < 0.6) { s = col(P(3)) * (0.93 + 0.07 * cr); } else if (f > 0.6 && f < 0.7) { s = col(P(4)) * (0.8 + 0.4 * cr); } else if (f > 0.7 && f < 0.82) { s = col(P(3)) * (0.93 + 0.07 * cr); } s *= 1.0 - 0.2 * smoothstep(0.0, gap, d); let rm = who(clamp((e + m * 16.0) / z, vec2f(0.0), vec2f(1.0))) * who(clamp((e - m * 16.0) / z, vec2f(0.0), vec2f(1.0))); s = mix(col(P(3)), s, rm); r = mix(r, vec4f(s, 1.0) * bg.a, kb); }
  let ky = dot(q - c, m); let kp = mix(-1.0, 1.0, sw) * z.y; if (sw > 0.01 && t < 0.35) { r = mix(r, vec4f(0.92, 0.95, 1.0, 1.0), ln(d, 3.0) * smoothstep(0.0, 200.0, kp + 200.0 - ky) * (1.0 - t * 2.8)); } return r;
}

### freeze_shatter | Freeze and Shatter | VFX | - | Frost creeps in, then the picture breaks like ice
= amount | Frost | 0 | 1 | 0.85
= freeze | Frozen At | 0 | 1 | 0.4
= shatter | Shatters At | 0 | 1 | 0.65
= size | Piece Size | 0.4 | 2.5 | 1
fn fx(uv: vec2f) -> vec4f {
  let z = S(); let q = uv * z; let fr = part_of(0.0, P(1)); let bt = clamp((u.prog - P(2)) / max(1.0 - P(2), 0.05), 0.0, 1.0); let b = bt * bt * 0.9 + bt * 0.25 * step(0.001, bt); let c = z * vec2f(0.5, 0.45); let s = 175.0 * P(3); var v = (q - c) / (1.0 + b * 1.4) + c - vec2f(0.0, b * b * 260.0); let ce = cells(v / s); let w = (ce.xy - 0.5) * b * 210.0; v += w; let keep = smoothstep(b * 0.75, b * 0.75 + 0.02, ce.z + 0.02 * step(b, 0.0001)); let p = v / z; let o = orig(p) * inside(p); let l = luma(st(o)); let vein = cells(v / 60.0 + noise(v / 40.0) * 0.6).z; let vn2 = noise(vec2f(v.x + v.y, (v.x - v.y) * 0.18) / 9.0); let e = min(min(p.x, 1.0 - p.x) * z.x, min(p.y, 1.0 - p.y) * z.y); let cover = smoothstep(0.0, 0.35, fr * 1.4 - 0.35 - 0.6 * smoothstep(0.0, 420.0, e) + 0.4 * (fbm(v / 90.0) - 0.4)) * step(0.001, fr); var ice = mix(mix(vec3f(l), st(o), 0.25) * vec3f(0.7, 1.0, 1.28), vec3f(0.86, 0.96, 1.0), 0.14 + 0.26 * vn2); ice += vec3f(0.5) * (1.0 - smoothstep(0.0, 0.06, vein)); var r = mix(st(o), ice, cover * P(0)); let ck = part_of(P(1), P(2)); r = mix(r, vec3f(0.95, 0.99, 1.0), (1.0 - smoothstep(0.0, 0.025, ce.z)) * ck * step(cells(v / s).x * 0.7, ck)); r += vec3f(0.35, 0.45, 0.5) * smoothstep(b * 0.75 + 0.09, b * 0.75, ce.z) * step(0.001, b); return vec4f(clamp(r, vec3f(0.0), vec3f(1.0)) * o.a, o.a) * keep * (1.0 - smoothstep(0.82, 1.0, bt));
}

### liquid_metal | Liquid Metal Morph | VFX | needs | Chrome flows up over the person until they are all metal
= amount | Amount | 0 | 1 | 1
= start | Begins At | 0 | 1 | 0.1
= end | Covered At | 0 | 1 | 0.7
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let m = metal(uv, q, u.time * 0.4); let r = mix(vec3f(0.03, 0.04, 0.07), vec3f(0.95, 0.97, 1.0), clamp(m, 0.0, 1.0)); let f = 1.15 - part_of(P(1), P(2)) * 1.4; let w = uv.y - f - 0.05 * sin(q.x / 46.0 + u.time * 3.0) - 0.07 * (noise(vec2f(q.x / 40.0, u.time)) - 0.5); let on = smoothstep(0.0, 0.008, w) * k; return mix(o, r + vec3f(0.8) * smoothstep(0.02, 0.0, abs(w - 0.008)), on); }

### outfit_recolour | Outfit Colour Scan | VFX | needs | A beam passes over the person and their clothes change colour
= amount | Amount | 0 | 1 | 1
= color | New Colour | #2f6df6
= color2 | Beam | #37f0ff
= start | Begins At | 0 | 1 | 0.15
= end | Done At | 0 | 1 | 0.7
@head
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let h = HEAD(); let chin = h.y + h.z * 1.12; let l = luma(o); let sk = smoothstep(0.42, 0.55, l) * smoothstep(0.06, 0.14, o.r - o.b) * smoothstep(0.42, 0.33, o.r - o.b) * step(o.b, o.g) * step(o.g, o.r) * smoothstep(0.72, 0.8, o.r); let hx = abs(uv.x - h.x) * S().x / S().y; let cl = k * smoothstep(chin - 0.02, chin + 0.05, uv.y + max(hx - h.z * 0.62, 0.0) * 0.9) * (1.0 - sk); let nc = col(P(1)); let r = mix(nc * (0.2 + 1.5 * l), vec3f(1.0), smoothstep(0.6, 1.1, l) * 0.6); let y = mix(1.15, -0.15, part_of(P(3), P(4))) + (uv.x - 0.5) * 0.22; let on = smoothstep(0.0, 0.006, uv.y - y); var a = mix(o, r, cl * on); let d = abs(uv.y - y) * S().y; return a + col(P(2)) * (exp(-d / 5.0) + 0.35 * exp(-d / 46.0)) * mix(0.35, 1.0, k) * step(0.001, part_of(P(3), P(4))) * step(part_of(P(3), P(4)), 0.999); }

### infinite_zoom | Infinite Zoom | VFX | - | The picture holds itself, and you fall through it for ever
= speed | Speed | 0.1 | 3 | 0.6
= size | Inner Size | 0.2 | 0.7 | 0.42
= edge | Frame | 0 | 14 | 4 | px
= color | Frame Color | #ffffff
fn fx(uv: vec2f) -> vec4f { let k = P(1); let z = exp(log(k) * (1.0 - fract(u.time * P(0)))) / k; var p = (uv - 0.5) / z; var r = vec4f(0.0); var s = z; for (var i = 0; i < 6; i++) { let d = 0.5 - max(abs(p.x), abs(p.y)); if (d < 0.0) { if (i == 0) { r = tex(mir(p + 0.5)); } break; } r = tex(p + 0.5); let e = min((0.5 - abs(p.x)) * S().x, (0.5 - abs(p.y)) * S().y) * s; r = mix(r, vec4f(col(P(3)), 1.0) * r.a, part(e - P(2)) * step(0.01, P(2))); p = p / k; s = s * k; } return r; }

### parallax_25d | 3D Parallax (2.5D) | VFX | needs | A still picture gains depth as the camera drifts past the person
= amount | Depth | 0 | 1 | 0.6
= speed | Speed | 0 | 3 | 0.7
= zoom | Push In | 0 | 0.5 | 0.12
@plate
fn fx(uv: vec2f) -> vec4f { let t = u.time * P(1); let m = vec2f(sin(t), 0.35 * sin(t * 0.8 + 1.0)) * 0.045 * P(0); let pu = P(2) * (0.5 - 0.5 * cos(t * 0.5)); let bg = tex((uv - 0.5) / (1.1 + pu * 0.3) + 0.5 + m * 0.55); let v = (uv - vec2f(0.5, 1.0)) / (1.07 + pu) + vec2f(0.5, 1.0) - m; let k = who(v) * inside(vec2f(v.x, 0.5)); return mix(bg, orig(v), k); }

### camera_orbit | Camera Orbit | VFX | needs | The camera seems to circle the person
= amount | Angle | 0 | 1 | 0.6
= speed | Speed | 0.1 | 3 | 0.6
@plate
fn fx(uv: vec2f) -> vec4f { let a = sin(u.time * 1.5 * P(1)) * 0.5 * P(0); let d = uv - 0.5; let w = 1.0 + d.x * a * 0.75; let b = vec2f(d.x / w / 1.34 + a * 0.24, d.y / w / 1.3) + 0.5; let bg = tex(mir(b)); let p = uv - vec2f(0.5, 1.0); let q = 1.0 - p.x * a * 0.55; let v = vec2f(p.x / (cos(a * 0.9) * 1.06) / q + a * 0.02, p.y / 1.06 / q) + vec2f(0.5, 1.0); let k = who(v) * inside(vec2f(v.x, 0.5)); let e = who(v + vec2f(px(26.0).x * sign(a), 0.0)); let o = orig(v); let l = 1.0 + a * (0.5 - e) * 0.5 * -1.0 + (v.x - 0.5) * a * 0.7; return mix(bg, vec4f(min(o.rgb * l, vec3f(o.a)), o.a), k); }

### relight_sweep | Relighting Sweep | VFX | wants | A warm light travels round the person and the shadows follow
= amount | Amount | 0 | 1 | 0.8
= speed | Speed | 0 | 3 | 0.7
= color | Light | #ffc46b
= color2 | Shadow | #223a78
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let t = u.time * 1.4 * P(1); let l = vec2f(cos(t), -0.45 + 0.25 * sin(t * 0.7)); let d = px(80.0); var n = vec2f(0.0); if (has()) { n = vec2f(close(uv - vec2f(d.x, 0.0), 95.0) - close(uv + vec2f(d.x, 0.0), 95.0), close(uv - vec2f(0.0, d.y), 95.0) - close(uv + vec2f(0.0, d.y), 95.0)); } let f = clamp(0.5 + dot(n, l) * 1.1 - dot(gr(uv, 14.0), l) * 0.14 + l.x * (uv.x - 0.5) * 1.3, 0.0, 1.0); let bg = clamp(0.5 + l.x * (uv.x - 0.5) * 1.1, 0.0, 1.0); let s = mix(bg, f, select(0.0, k, has())); let lit0 = 1.0 - (1.0 - o) * (1.0 - col(P(2)) * o * 0.7 - col(P(2)) * 0.05); let dk = o * mix(vec3f(0.36), col(P(3)) * 1.25, 0.45); let y = smoothstep(0.24, 0.78, s); return mix(dk, lit0, y) + col(P(2)) * 0.32 * smoothstep(0.62, 0.0, distance(uv, vec2f(0.5 + 0.55 * l.x, 0.16))) * (1.0 - 0.7 * select(0.0, k, has())); }

### object_removal | Object Removal | VFX | - | Covers a small object with what is around it. Best on an even background; move the area with keyframes
= x | Center X | 0 | 1 | 0.5
= y | Center Y | 0 | 1 | 0.5
= w | Width | 0.01 | 0.6 | 0.14
= h | Height | 0.01 | 0.6 | 0.2
= soft | Soft Edge | 0 | 1 | 0.3
= show | Show the Area | off
fn fx(uv: vec2f) -> vec4f { let o = tex(uv); let c = vec2f(P(0), P(1)); let r = vec2f(P(2), P(3)) * 0.5; let p = (uv - c) / r; let l = length(p); if (P(5) > 0.5) { return vec4f(mix(o.rgb, vec3f(0.2, 0.9, 1.0) * o.a, select(0.0, 0.3, l < 1.0) + ln((l - 1.0) * min(r.x * S().x, r.y * S().y), 2.5)), o.a); } if (l >= 1.0) { return o; } var s = vec4f(0.0); var w = 0.0; for (var i = 0; i < 40; i++) { let a = f32(i) * 0.15708; let d = vec2f(cos(a), sin(a)); let e = c + d * r * 1.06; let k = 1.0 / pow(distance(d, p) + 0.02, 2.2) * inside(e); s += (tex(e) + tex(c + d * r * 1.13) + tex(c + d * r * 1.2)) / 3.0 * k; w += k; } var f = s / max(w, 0.0001); let side = select(-1.0, 1.0, inside(c + vec2f(r.x * 3.2, 0.0)) > 0.5); let v = uv + vec2f(side * r.x * 2.15, 0.0); let dt = tex(v) - (tex(v + px(9.0)) + tex(v - px(9.0)) + tex(v + vec2f(px(9.0).x, -px(9.0).y)) + tex(v + vec2f(-px(9.0).x, px(9.0).y))) / 4.0; f = vec4f(clamp(f.rgb + dt.rgb * 0.8, vec3f(0.0), vec3f(f.a)), f.a); return mix(f, o, smoothstep(1.0 - 0.6 * P(4) - 0.01, 1.0, l)); }

### living_photo | Living Cinemagraph | VFX | wants | The person stays still while the background sways and leaves drift by
= amount | Sway | 0 | 1 | 0.6
= leaves | Leaves | 0 | 1 | 0.7
= speed | Speed | 0.1 | 3 | 1
= color | Leaf Color | #e07a1f
@plate
fn fx(uv: vec2f) -> vec4f { let q = uv * S(); let t = u.time * P(2); let w = vec2f(sin(t * 1.3 + q.y / 240.0 + 2.0 * noise(q / 300.0)), 0.5 * cos(t * 1.1 + q.x / 210.0)) * px(13.0) * P(0) * (1.0 - uv.y * 0.6); let bk = tex(mir(uv + w)); var r = mix(bk, orig(uv), select(0.35, who(uv), has())); for (var i = 0; i < 18; i++) { let n = f32(i); let h = vec3f(hash(vec2f(n, 1.0)), hash(vec2f(n, 2.0)), hash(vec2f(n, 3.0))); if (h.z > P(1) * 1.02) { continue; } let f = fract(h.x + t * (0.07 + 0.05 * h.y)); let p = q - vec2f((f * 1.2 - 0.1) * S().x, (h.y * 0.9 + 0.16 * f + 0.05 * sin(t * 1.7 + n * 3.0)) * S().y); let z = 10.0 + 13.0 * h.z; let g = rot(p, n + t * (1.0 + h.x) * 1.4); let d = leaf(vec2f(g.x, g.y / (0.35 + 0.65 * abs(sin(t * 1.6 + n)))), z * 1.5, z * 0.7); let front = step(0.45, h.x); let a = part(d) * mix(1.0 - select(0.0, who(uv), has()), 1.0, front); r = mix(r, vec4f(col(P(3)) * (0.65 + 0.6 * h.y) * (1.0 - 0.3 * ln(g.y, 1.0)), 1.0) * r.a, a * 0.94); } return r; }

### galaxy_silhouette | Galaxy Silhouette | VFX | needs | The person becomes a window onto the stars
= amount | Amount | 0 | 1 | 1
= speed | Speed | 0 | 4 | 1
= color | Nebula | #7a3cff
= color2 | Core | #ffb27a
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let t = u.time * 0.03 * P(1); let p = rot((q - S() * vec2f(0.5, 0.62)) / 430.0, -0.5); let e = vec2f(p.x, p.y * 2.3); let r = length(e); let a = atan2(e.y, e.x) + 2.2 * log(r + 0.12) - t * 6.0; let n = fbm(p * 4.0 + t); let arm = pow(0.5 + 0.5 * cos(a * 2.0), 2.0) * exp(-r * 1.7) * (0.5 + n); var g = vec3f(0.012, 0.014, 0.05) + col(P(2)) * (fbm(p * 2.3 + 4.0 + t) * 0.42 * smoothstep(0.35, 0.85, fbm(p * 1.6 + 9.0)) + arm * 0.95) + vec3f(0.1, 0.28, 0.6) * arm * 0.7 + col(P(3)) * (exp(-r * 5.5) * 1.25 + arm * 0.25); for (var i = 0; i < 3; i++) { let s = 26.0 + 22.0 * f32(i); let v = q / s + f32(i) * 19.0 + t * 3.0; let id = floor(v); let d = length(fract(v) - 0.2 - 0.6 * vec2f(hash(id), hash(id + 3.0))) * s; let b = hash(id + 7.0); g += vec3f(0.9, 0.95, 1.0) * (part(d - 1.7) + 0.5 * exp(-d / 3.5)) * step(0.72, b) * (0.55 + 0.45 * sin(u.time * 3.0 + b * 60.0)); } g += vec3f(0.6, 0.65, 1.0) * rim(uv, 3.0) * 0.6; return mix(o, g, k); }

### sky_replacement | Sky Replacement | VFX | wants | Finds the bright sky and puts a new one there
= amount | Amount | 0 | 1 | 1
= top | Sky Above | #1a1046
= low | Sky Below | #d56aa8
= stars | Stars | 0 | 1 | 0.8
= clouds | Clouds | 0 | 1 | 0.6
= reach | Sky Starts Above | 0.2 | 1 | 0.6
= pick | How Bright | 0.2 | 0.95 | 0.74
@smooth
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let l = luma(c); let mx = max(c.r, max(c.g, c.b)); let mn = min(c.r, min(c.g, c.b)); let blue = smoothstep(0.02, 0.16, c.b - c.r) * smoothstep(0.25, 0.5, l); let br = smoothstep(P(6) - 0.12, P(6) + 0.1, l) * (1.0 - smoothstep(0.35, 0.6, mx - mn)); let m = clamp(max(blue, br), 0.0, 1.0) * smoothstep(P(5) + 0.12, P(5) - 0.12, uv.y) * (1.0 - select(0.0, max(k, close(uv, 9.0)), has())); let y = clamp(uv.y / max(P(5), 0.05), 0.0, 1.0); let t = u.time * 0.04; let n = fbm(vec2f(q.x / 420.0 + t, q.y / 150.0)); let mw = exp(-pow((uv.y - 0.32 + (uv.x - 0.5) * 0.5) * 5.0, 2.0)); var s = mix(col(P(1)), col(P(2)), y * y); s += vec3f(0.45, 0.35, 0.65) * mw * fbm(q / 90.0 + 5.0) * P(3) * 0.8; let v = q / 20.0; let id = floor(v); let d = length(fract(v) - 0.2 - 0.6 * vec2f(hash(id), hash(id + 3.0))) * 20.0; s += vec3f(1.0) * (part(d - 1.5) + 0.35 * exp(-d / 2.5)) * step(0.8, hash(id + 6.0)) * P(3) * (0.6 + 0.4 * sin(u.time * 2.5 + hash(id) * 40.0)); s = mix(s, mix(col(P(2)), vec3f(1.0), 0.45), smoothstep(0.48, 0.78, n) * P(4) * 0.75); let g = mix(o, o * (col(P(2)) * 0.75 + 0.42), 0.4); return mix(g, s, m); }

### spark_portal | Spark Portal Ring | VFX | wants | A ring of flying sparks burns open behind the person
= amount | Amount | 0 | 1 | 1
= size | Ring Size | 0.3 | 1.6 | 1
= speed | Speed | 0.1 | 4 | 1
= color | Color | #ff9a2e
@head
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let z = S(); let h = HEAD(); let ctr = vec2f(h.x * z.x, clamp((h.y + h.z * 0.85) * z.y, z.y * 0.4, z.y * 0.55)); let p = q - ctr; let r = length(p); let R = min(z.x, z.y) * 0.44 * P(1); let a = atan2(p.y, p.x); let t = u.time * P(2); let wv = (noise(vec2f(a * 9.0 + 20.0, t * 3.0)) - 0.5) * 16.0; let d = r - R - wv; var g = exp(-abs(d) / 5.0) * 1.3 + 0.55 * exp(-abs(d) / 26.0); let cc = col(P(3)); var s = 0.0; for (var i = 0; i < 4; i++) { let n = f32(i); let rows = 150.0; let ta = (a + t * (1.1 + 0.3 * n) + max(d, 0.0) * 0.0032) / 6.2832 * rows; let id = floor(ta); let ph = fract(t * (0.9 + 0.6 * hash(vec2f(id, n))) + hash(vec2f(id, n + 5.0))); let at0 = ph * 210.0 * (0.4 + 0.6 * hash(vec2f(id, n + 9.0))); let ls = 26.0 * (1.0 - ph) + 5.0; let x = cellf(ta) * 6.2832 * r / rows; s += ln(x, 1.0) * smoothstep(ls, 0.0, abs(d - at0)) * (1.0 - ph) * step(0.35, hash(vec2f(id, n + 2.0))); } let glow = cc * g + mix(cc, vec3f(1.0, 0.95, 0.75), 0.6) * s * 1.5 + vec3f(1.0, 0.9, 0.7) * exp(-abs(d) / 2.2); let ins = part(d); var b = o; b = mix(b, b * 0.55 + cc * 0.06, ins * 0.6); let bk = 1.0 - select(0.0, k, has()); return b * mix(1.0, 0.82, bk) + glow * bk + cc * rim(uv, 7.0) * 0.12 + o * cc * (1.0 - bk) * 0.16; }

### laser_eyes | Laser Eyes | VFX | needs | Two red beams shoot from the eyes. Set the height once and it stays with the head
= amount | Amount | 0 | 1 | 1
= height | Eye Height | -0.5 | 0.5 | 0
= side | Eye Side | -0.5 | 0.5 | 0
= gap | Eye Distance | 0.1 | 0.6 | 0.4
= angle | Angle | -180 | 180 | 12 | °
= color | Color | #ff1f1f
@head
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let z = S(); let h = HEAD(); let w = h.z * z.y; let e = vec2f(h.x * z.x + P(2) * w, h.y * z.y + w * (0.53 + P(1))); let a = radians(P(4)); let d = vec2f(cos(a), sin(a)); let n = vec2f(-d.y, d.x); let cc = col(P(5)); let fl = 0.86 + 0.14 * sin(u.time * 43.0) * sin(u.time * 17.0); var g = vec3f(0.0); for (var i = 0; i < 2; i++) { let p = q - e - vec2f((f32(i) - 0.5) * P(3) * w, 0.0); let x = dot(p, d); let y = abs(dot(p, n)); let wd = w * 0.022 * (1.0 + max(x, 0.0) / z.x * 2.2) * fl; let on = smoothstep(-wd, wd, x); g += (cc * exp(-y / (wd * 2.6)) * 1.25 + vec3f(1.0, 0.85, 0.8) * exp(-y * y / (wd * wd * 0.5))) * on; let r = length(p); g += cc * exp(-r / (w * 0.075)) * 1.6 + vec3f(1.0, 0.9, 0.85) * exp(-r * r / (w * w * 0.0011)); } return o * (1.0 - 0.18) + g * h.w + o * cc * 0.12; }

### slit_scan | Slit-Scan Warp | VFX | - | Thin bands of the picture stretch sideways like pulled threads
= amount | Amount | 0 | 1 | 0.6
= bands | Bands | 2 | 30 | 11
= speed | Speed | 0 | 4 | 0.7
fn fx(uv: vec2f) -> vec4f { let t = u.time * P(2); let y = uv.y * P(1) + 0.6 * sin(uv.x * 3.0 + t); let i = floor(y); let f = (fract(y) - 0.5) * 2.0; let h = hash(vec2f(i, 3.0)); let w = (0.18 + 0.5 * h); let c = 0.5 + 0.32 * sin(t * 1.3 + i * 2.4); let d = uv.x - c; let s = select(-1.0, 1.0, h > 0.5); let on = part((abs(f) - w * 0.7) * S().y / P(1) * 0.5) * smoothstep(0.0, 0.06, d * s) * step(1.0 - P(0) * 0.95, hash(vec2f(i, floor(t * 0.5) + 8.0)) + 0.15); let x = select(uv.x, c + d * 0.05 + 0.012 * sin(d * 16.0 + t * 3.0), d * s > 0.0); let q = vec2f(x, uv.y + 0.014 * sin(uv.x * 11.0 + t * 2.0 + i)); return mix(tex(uv), tex(mir(q)), on); }

### scifi_hud | Sci-Fi HUD | VFX | wants | Brackets lock onto the head while instruments run round the edge
= amount | Amount | 0 | 1 | 0.95
= color | Color | #39e6e0
= speed | Speed | 0.1 | 4 | 1
@head
fn seg(p: vec2f, a: vec2f, b: vec2f) -> f32 { let d = b - a; return length(p - a - d * clamp(dot(p - a, d) / max(dot(d, d), 0.001), 0.0, 1.0)); }
fn brk(p: vec2f, h: vec2f, l: f32) -> f32 { let a = abs(p); let d = abs(max(a.x - h.x, a.y - h.y)); return max(d, max(h.x - l - a.x, h.y - l - a.y)); }
fn look(uv: vec2f, o: vec3f, c: vec3f, q: vec2f, k: f32) -> vec3f { let z = S(); let h = HEAD(); let t = u.time * P(2); let w = h.z * z.y; let hc = vec2f(h.x * z.x, (h.y + h.z * 0.7) * z.y); let p = q - hc; let pu = 1.0 + 0.03 * sin(t * 3.0); var g = ln(max(brk(p, vec2f(w * 0.66, w * 0.8) * pu, w * 0.2), 0.0), 2.6); g = max(g, 0.5 * ln(max(brk(p, vec2f(w * 0.74, w * 0.88) * pu, w * 0.07), 0.0), 1.4)); let sy = sin(t * 1.6) * w * 0.76; g = max(g, 0.55 * smoothstep(3.0, 0.0, abs(p.y - sy)) * step(abs(p.x), w * 0.64)); let r = length(p); let a = atan2(p.y, p.x); g = max(g, 0.55 * ln(r - w * 1.2, 1.6) * step(0.15, sin(a * 3.0 + t))); g = max(g, 0.45 * part(abs(r - w * 1.28) - 9.0) * step(0.25, abs(cellf(a * 15.0)) * 2.0 - 0.45) * step(0.0, sin(a - t * 0.7))); g = max(g, ln(max(brk(q - z * 0.5, z * 0.5 - 42.0, 90.0), 0.0), 3.0));
  for (var i = 0; i < 2; i++) { let sd = select(-1.0, 1.0, i == 1); let s = hc + vec2f(sd * w * 0.66, (f32(i) - 0.5) * w * 0.7); let e = s + vec2f(sd * w * 0.34, -w * 0.18 + f32(i) * w * 0.36); let bx = q - e - vec2f(sd * 92.0, 0.0); g = max(g, ln(seg(q, s, e), 1.5)); let b = max(abs(bx.x) - 90.0, abs(bx.y) - 30.0); g = max(g, max(ln(b, 1.6), 0.16 * part(b))); let row = floor((bx.y + 22.0) / 15.0); let len = 30.0 + 110.0 * noise(vec2f(row * 3.0 + f32(i) * 9.0, t * 1.5)); g = max(g, 0.85 * part(max(abs(cellf((bx.y + 22.0) / 15.0)) * 15.0 - 3.0, max(-bx.x - 78.0, bx.x + 78.0 - len))) * step(b, -5.0)); }
  let rd = q - vec2f(150.0, z.y - 150.0); let rr = length(rd); let ra = atan2(rd.y, rd.x); g = max(g, part(rr - 80.0) * (max(ln(rr - 78.0, 1.6), max(ln(rr - 44.0, 1.0), ln(min(abs(rd.x), abs(rd.y)), 0.8) * 0.5)) + 0.5 * pow(fract((ra - t * 1.2) / 6.2832), 5.0))); let bq = q - vec2f(z.x - 70.0, z.y * 0.5); g = max(g, 0.75 * part(max(abs(cellf(bq.y / 16.0)) * 16.0 - 4.0, max(abs(bq.y) - 170.0, max(bq.x - 8.0, -bq.x - 56.0 * noise(vec2f(floor(bq.y / 16.0), t * 2.0))))))); let bs = o * vec3f(0.82, 0.93, 0.96) * (0.95 + 0.05 * sin(q.y * 1.4)); return mix(bs, col(P(1)), g * 0.9) + col(P(1)) * g * 0.22; }

### screen_pump | Screen Pump Zoom | VFX | - | The picture pumps on the beat and sends out rings of glass
= amount | Amount | 0 | 1 | 0.6
= bpm | Tempo | 30 | 240 | 110 | bpm
fn fx(uv: vec2f) -> vec4f { let b = fract(u.time * P(1) / 60.0); let e = exp(-b * 4.5); let d = (uv - 0.5) * asp(); let r = length(d); let w = b * 1.15; let g = exp(-pow((r - w) * 15.0, 2.0)) * (1.0 - b); let g2 = exp(-pow((r - w * 0.72) * 19.0, 2.0)) * (1.0 - b) * 0.6; let n = d / max(r, 0.001) / asp(); let v = (uv - 0.5) / (1.0 + 0.22 * P(0) * e) + 0.5 - n * (g + g2) * 0.05 * P(0); let s = n * (g + g2) * 0.012 * P(0); let c = vec4f(tex(mir(v + s)).r, tex(mir(v)).g, tex(mir(v - s)).b, tex(mir(v)).a); return vec4f(min(c.rgb + vec3f(0.2) * (g + g2) * P(0) * c.a, vec3f(c.a)), c.a); }
