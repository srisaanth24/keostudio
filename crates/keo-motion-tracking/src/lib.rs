//! Motion tracking and on-device person/face detection.
use keo_core::{KeoError, Result};
use keo_media::decode::{Reader, Source};
use keo_timeline::TrackSample;
use serde::{Deserialize, Serialize};
pub mod language;
pub mod steady;
pub mod vision;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode { /// Follow a small patch.
    Point, /// Follow a region including its size.
    Object, /// Follow a flat surface: position, size and rotation.
    Planar, /// Follow a person's face.
    Face, /// Follow a whole person by their outline, even when they turn away.
    Person }

/// Area to follow, normalised to the source picture (centre and size, 0..1).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Region { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }

/// Ways to turn a colour picture into one channel: brightness, and two colour differences.
const VIEWS: [[f32; 4]; 3] = [[0.299, 0.587, 0.114, 0.0], [0.5, -0.5, 0.0, 128.0], [-0.25, -0.25, 0.5, 128.0]];
fn flatten(rgb: &[u8], v: &[f32; 4]) -> Vec<u8> { rgb.chunks_exact(3).map(|c| (c[0] as f32 * v[0] + c[1] as f32 * v[1] + c[2] as f32 * v[2] + v[3]).clamp(0.0, 255.0) as u8).collect() }
/// How much detail an area holds.
fn contrast(g: &Gray, cx: f64, cy: f64, w: f64, h: f64) -> f32 {
    let v: Vec<f32> = (0..24 * 24).map(|i| g.at(cx + ((i % 24) as f64 / 23.0 - 0.5) * w, cy + ((i / 24) as f64 / 23.0 - 0.5) * h)).collect();
    let m = v.iter().sum::<f32>() / v.len() as f32;
    (v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / v.len() as f32).sqrt()
}

struct Gray { w: usize, h: usize, d: Vec<u8> }
impl Gray {
    #[inline]
    fn at(&self, x: f64, y: f64) -> f32 {
        let (x, y) = (x.clamp(0.0, self.w as f64 - 1.001), y.clamp(0.0, self.h as f64 - 1.001));
        let (i, j) = (x as usize, y as usize);
        let (u, v) = ((x - i as f64) as f32, (y - j as f64) as f32);
        let p = |a: usize, b: usize| self.d[b * self.w + a] as f32;
        (p(i, j) * (1.0 - u) + p(i + 1, j) * u) * (1.0 - v) + (p(i, j + 1) * (1.0 - u) + p(i + 1, j + 1) * u) * v
    }
}
const N: usize = 17;
type Patch = [f32; N * N];
/// Sample a square patch; returns it with zero mean and unit length, or `None` when it is flat.
fn patch(g: &Gray, cx: f64, cy: f64, half: f64) -> Option<Patch> {
    let mut p = [0f32; N * N];
    let step = 2.0 * half / (N - 1) as f64;
    for j in 0..N { for i in 0..N { p[j * N + i] = g.at(cx - half + i as f64 * step, cy - half + j as f64 * step); } }
    let m = p.iter().sum::<f32>() / p.len() as f32;
    let mut e = 0.0;
    for x in &mut p { *x -= m; e += *x * *x; }
    if e < 60.0 { return None; }
    let k = 1.0 / e.sqrt();
    for x in &mut p { *x *= k; }
    Some(p)
}
fn ncc(a: &Patch, b: &Patch) -> f32 { a.iter().zip(b).map(|(x, y)| x * y).sum() }

/// Best match for `t` around (x, y): coarse grid, then sub-pixel refinement.
fn search(g: &Gray, t: &Patch, x: f64, y: f64, half: f64, radius: f64) -> (f64, f64, f32) {
    let score = |x: f64, y: f64| patch(g, x, y, half).map(|p| ncc(t, &p)).unwrap_or(-1.0);
    let mut b = (x, y, score(x, y));
    let mut step = (half / 5.0).max(1.0);
    let n = (radius / step).ceil() as i32;
    let (ox, oy) = (x, y);
    for j in -n..=n { for i in -n..=n { let (a, c) = (ox + i as f64 * step, oy + j as f64 * step); let s = score(a, c); if s > b.2 { b = (a, c, s); } } }
    while step > 0.06 {
        step *= 0.5;
        let (cx, cy) = (b.0, b.1);
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)] { let (a, c) = (cx + dx * step, cy + dy * step); let s = score(a, c); if s > b.2 { b = (a, c, s); } }
    }
    b
}

/// Follow `region` for `count` source frames from `first`. Positions are normalised 0..1; scale and rotation are relative to the first frame.
pub fn track(src: &Source, first: i64, count: i64, region: Region, mode: Mode, progress: &dyn Fn(f64) -> bool) -> Result<Vec<TrackSample>> {
    if count < 1 { return Err(KeoError::Invalid("Nothing to track".into())); }
    let h = 360u32.min(src.height.max(2)) & !1;
    let w = ((src.width as f64 / src.height as f64 * h as f64 / 2.0).round() as u32 * 2).max(2);
    let (fw, fh) = (w as f64, h as f64);
    if matches!(mode, Mode::Face | Mode::Person) { return found(src, first, count, region, w, h, mode, progress); }
    let mut out: Vec<TrackSample> = vec![];
    // Feature points: one for point tracking, a grid for regions.
    let (rw, rh) = (region.w * fw, region.h * fh);
    let half = if mode == Mode::Point { (rw.min(rh) / 2.0).clamp(6.0, 26.0) } else { (rw.min(rh) / 7.0).clamp(6.0, 20.0) };
    struct Feat { ox: f64, oy: f64, x: f64, y: f64, first: Patch, cur: Patch, ok: bool }
    let mut feats: Vec<Feat> = vec![];
    let (mut cx, mut cy, mut sc, mut rot) = (region.x * fw, region.y * fh, 1.0f64, 0.0f64);
    let (mut vx, mut vy) = (0.0, 0.0);
    // The area as a whole keeps the small points on the object when its surroundings move differently.
    let whole = rw.min(rh) / 2.0;
    let mut area: Option<(Patch, Patch)> = None;
    let mut view = 0;
    for (i, f) in Reader::open(src, first, w, h, "rgb24", 6)?.take(count as usize) {
        let n = i - first;
        if n % 10 == 0 && !progress(n as f64 / count as f64) { return Err(KeoError::Cancelled); }
        let flat = |v: usize| Gray { w: w as usize, h: h as usize, d: flatten(&f.data, &VIEWS[v]) };
        // An object can match its surroundings in brightness and still stand out in colour.
        if n == 0 { let c = |v: usize| contrast(&flat(v), cx, cy, rw.max(half * 2.0), rh.max(half * 2.0)) * if v == 0 { 1.5 } else { 1.0 }; view = (0..VIEWS.len()).max_by(|a, b| c(*a).total_cmp(&c(*b))).unwrap(); }
        let g = flat(view);
        if n == 0 {
            let k: i32 = if mode == Mode::Point { 0 } else { 2 };
            for a in -k..=k { for b in -k..=k {
                let (ox, oy) = if k == 0 { (0.0, 0.0) } else { (b as f64 / k as f64 * (rw / 2.0 - half * 0.6).max(0.0), a as f64 / k as f64 * (rh / 2.0 - half * 0.6).max(0.0)) };
                if let Some(p) = patch(&g, cx + ox, cy + oy, half) { feats.push(Feat { ox, oy, x: cx + ox, y: cy + oy, first: p, cur: p, ok: true }); }
            } }
            if mode != Mode::Point { area = patch(&g, cx, cy, whole).map(|p| (p, p)); }
            if feats.is_empty() { return Err(KeoError::Invalid("That area has no visible detail to follow. Choose a spot with contrast.".into())); }
            out.push(TrackSample { x: region.x, y: region.y, scale: 1.0, rotation: 0.0, confidence: 1.0 });
            continue;
        }
        let radius = (fh * 0.035 + (vx * vx + vy * vy as f64).sqrt() * 0.8).min(fh * 0.16);
        let mut conf = 0.0;
        let mut anchor = None;
        if let Some((first, cur)) = &mut area {
            let half = whole * sc;
            let mut b = search(&g, first, cx + vx, cy + vy, half, radius);
            if b.2 < 0.8 { let c = search(&g, cur, cx + vx, cy + vy, half, radius); if c.2 > b.2 + 0.05 { b = c; } }
            if b.2 > 0.55 { anchor = Some(b); if b.2 < 0.9 { if let Some(p) = patch(&g, b.0, b.1, half) { *cur = p; } } }
        }
        let near = if anchor.is_some() { (half * 0.35).max(3.0) } else { radius };
        for q in &mut feats {
            let (px, py) = match anchor { Some((ax, ay, _)) => (ax + (q.ox * rot.cos() - q.oy * rot.sin()) * sc, ay + (q.ox * rot.sin() + q.oy * rot.cos()) * sc), None => (q.x + vx, q.y + vy) };
            // The recent look follows gradual change; the first look stops slow drift.
            let (x, y, s) = search(&g, &q.cur, px, py, half * sc.clamp(0.4, 2.5), near);
            let (x2, y2, s2) = search(&g, &q.first, x, y, half * sc.clamp(0.4, 2.5), 2.5);
            let (x, y, s) = if s2 > 0.72 { (x2, y2, s2.max(s)) } else { (x, y, s) };
            q.ok = s > 0.55;
            if q.ok { q.x = x; q.y = y; if s2 < 0.86 { if let Some(p) = patch(&g, x, y, half * sc.clamp(0.4, 2.5)) { q.cur = p; } } }
            conf += s.max(0.0) as f64;
        }
        conf /= feats.len() as f64;
        if area.is_some() { conf = conf.min(anchor.map_or(0.4, |a| a.2 as f64)); }
        // Points that disagree with the majority are ignored.
        let mut dx: Vec<f64> = feats.iter().filter(|q| q.ok).map(|q| q.x - (cx + (q.ox * rot.cos() - q.oy * rot.sin()) * sc)).collect();
        let mut dy: Vec<f64> = feats.iter().filter(|q| q.ok).map(|q| q.y - (cy + (q.ox * rot.sin() + q.oy * rot.cos()) * sc)).collect();
        if dx.is_empty() {
            // Hidden for a moment: keep moving the same way and look again on the next frame.
            cx += vx; cy += vy; vx *= 0.85; vy *= 0.85;
            for q in &mut feats { q.x = cx + (q.ox * rot.cos() - q.oy * rot.sin()) * sc; q.y = cy + (q.ox * rot.sin() + q.oy * rot.cos()) * sc; }
        } else {
            dx.sort_by(f64::total_cmp); dy.sort_by(f64::total_cmp);
            let (mx, my) = (dx[dx.len() / 2], dy[dy.len() / 2]);
            let good: Vec<&Feat> = feats.iter().filter(|q| q.ok && (q.x - (cx + (q.ox * rot.cos() - q.oy * rot.sin()) * sc) - mx).abs() < half && (q.y - (cy + (q.ox * rot.sin() + q.oy * rot.cos()) * sc) - my).abs() < half).collect();
            let (ox, oy) = (cx, cy);
            let before = sc;
            if mode == Mode::Point || good.len() < 4 { cx += mx; cy += my; }
            else {
                // Least-squares similarity transform from the starting layout.
                let m = good.len() as f64;
                let avg = |f: &dyn Fn(&Feat) -> f64| good.iter().map(|q| f(q)).sum::<f64>() / m;
                let (ax, ay, bx, by) = (avg(&|q| q.ox), avg(&|q| q.oy), avg(&|q| q.x), avg(&|q| q.y));
                let (mut a, mut b, mut d) = (0.0, 0.0, 0.0);
                for q in &good { let (u, v, x, y) = (q.ox - ax, q.oy - ay, q.x - bx, q.y - by); a += u * x + v * y; b += u * y - v * x; d += u * u + v * v; }
                if d > 1.0 { let (a, b) = (a / d, b / d); sc = (a * a + b * b).sqrt().clamp(0.1, 10.0); rot = if mode == Mode::Planar { b.atan2(a) } else { 0.0 }; }
                cx = bx - (ax * rot.cos() - ay * rot.sin()) * sc; cy = by - (ax * rot.sin() + ay * rot.cos()) * sc;
            }
            // The points may refine the area's position, not replace it.
            if let Some((ax, ay, _)) = anchor { if (cx - ax).hypot(cy - ay) > half * 0.5 { cx = ax; cy = ay; sc = before; } }
            (vx, vy) = ((cx - ox) * 0.7 + vx * 0.3, (cy - oy) * 0.7 + vy * 0.3);
            for q in feats.iter_mut().filter(|q| !q.ok || (q.x - (cx + (q.ox * rot.cos() - q.oy * rot.sin()) * sc)).abs() > half) { q.x = cx + (q.ox * rot.cos() - q.oy * rot.sin()) * sc; q.y = cy + (q.ox * rot.sin() + q.oy * rot.cos()) * sc; }
        }
        out.push(TrackSample { x: cx / fw, y: cy / fh, scale: sc, rotation: rot.to_degrees(), confidence: conf.min(1.0) });
    }
    if out.is_empty() { return Err(KeoError::Media("No frames could be read for tracking".into())); }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn found(src: &Source, first: i64, count: i64, region: Region, w: u32, h: u32, mode: Mode, progress: &dyn Fn(f64) -> bool) -> Result<Vec<TrackSample>> {
    if !vision::available() { return Err(KeoError::Invalid("The files for finding people are missing. Reinstall KEO Studio.".into())); }
    let mut raw: Vec<Option<vision::Face>> = vec![];
    let mut last = (region.x, region.y);
    for (i, f) in Reader::open(src, first, w, h, "rgba", 4)?.take(count as usize) {
        if (i - first) % 5 == 0 && !progress((i - first) as f64 / count as f64) { return Err(KeoError::Cancelled); }
        let seen = if mode == Mode::Face { vision::faces(&f.data, w, h)? } else { vision::people(&f.data, w, h)? };
        let near = seen.into_iter().min_by(|a, b| { let d = |q: &vision::Face| (q.x - last.0).powi(2) + (q.y - last.1).powi(2); d(a).total_cmp(&d(b)) });
        if let Some(q) = near { last = (q.x, q.y); }
        raw.push(near);
    }
    let Some(base) = raw.iter().flatten().next().copied() else { return Err(KeoError::Invalid(if mode == Mode::Face { "No face was found in this clip" } else { "No person was found in this clip" }.into())) };
    // Fill short gaps, then smooth detector jitter.
    let mut cur = base;
    let filled: Vec<(vision::Face, bool)> = raw.iter().map(|q| match q { Some(q) => { cur = *q; (*q, true) } None => (cur, false) }).collect();
    Ok((0..filled.len()).map(|i| {
        let (mut s, mut k) = ([0.0; 3], 0.0);
        for j in i.saturating_sub(3)..(i + 4).min(filled.len()) { let g = (-0.5 * ((i as f64 - j as f64) / 1.5).powi(2)).exp(); let q = filled[j].0; for (a, b) in s.iter_mut().zip([q.x, q.y, q.h]) { *a += b * g; } k += g; }
        TrackSample { x: s[0] / k, y: s[1] / k, scale: s[2] / k / base.h, rotation: 0.0, confidence: if filled[i].1 { 1.0 } else { 0.3 } }
    }).collect())
}
