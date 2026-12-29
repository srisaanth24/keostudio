//! How the camera itself moved, for steadying shaky footage. Runs on this computer.
use super::{flatten, patch, search, Gray, Patch, VIEWS};
use keo_core::{KeoError, Result};
use keo_media::decode::{Reader, Source};

/// Movement of the picture from one frame to the next: sideways and up in shares of its width and height, and turn in degrees.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Shift { pub x: f64, pub y: f64, pub turn: f64 }

fn middle(v: &mut [f64]) -> f64 { if v.is_empty() { return 0.0; } v.sort_by(f64::total_cmp); v[v.len() / 2] }
/// The movement most points agree on. People and cars that go their own way are left out.
fn agree(p: &[(f64, f64, f64, f64)]) -> Option<(f64, f64, f64)> {
    if p.len() < 5 { return None; }
    let (mx, my) = (middle(&mut p.iter().map(|q| q.2).collect::<Vec<_>>()), middle(&mut p.iter().map(|q| q.3).collect::<Vec<_>>()));
    let (mut dx, mut dy, mut a) = (mx, my, 0.0);
    for limit in [4.0, 2.0, 1.2] {
        let near: Vec<_> = p.iter().filter(|q| { let (ex, ey) = (q.2 - (dx - a * q.1), q.3 - (dy + a * q.0)); (ex * ex + ey * ey).sqrt() < limit }).collect();
        if near.len() * 4 < p.len() || near.len() < 4 { break; }
        let n = near.len() as f64;
        let (cx, cy) = (near.iter().map(|q| q.0).sum::<f64>() / n, near.iter().map(|q| q.1).sum::<f64>() / n);
        let (ux, uy) = (near.iter().map(|q| q.2).sum::<f64>() / n, near.iter().map(|q| q.3).sum::<f64>() / n);
        let (mut up, mut down) = (0.0, 0.0);
        for q in &near { let (x, y) = (q.0 - cx, q.1 - cy); up += x * (q.3 - uy) - y * (q.2 - ux); down += x * x + y * y; }
        a = if down > 1.0 { up / down } else { 0.0 };
        (dx, dy) = (ux + a * cy, uy - a * cx);
    }
    Some((dx, dy, a))
}
/// One entry for every frame from `first`; the first entry is always still.
pub fn camera(src: &Source, first: i64, count: i64, progress: &dyn Fn(f64) -> bool) -> Result<Vec<Shift>> {
    if count < 2 { return Err(KeoError::Invalid("This clip is too short to steady".into())); }
    let h = 216u32.min(src.height.max(2)) & !1;
    let w = ((src.width as f64 / src.height as f64 * h as f64 / 2.0).round() as u32 * 2).max(2);
    let (fw, fh) = (w as f64, h as f64);
    let half = 9.0;
    let grid: Vec<(f64, f64)> = (0..5).flat_map(|j| (0..8).map(move |i| ((i as f64 + 0.5) / 8.0, (j as f64 + 0.5) / 5.0))).map(|(x, y)| (18.0 + x * (fw - 36.0), 18.0 + y * (fh - 36.0))).collect();
    let mut last: Option<Vec<Option<Patch>>> = None;
    let (mut vx, mut vy) = (0.0, 0.0);
    let mut out = vec![];
    for (i, f) in Reader::open(src, first, w, h, "rgb24", 6)?.take(count as usize) {
        let n = i - first;
        if n % 8 == 0 && !progress(n as f64 / count as f64) { return Err(KeoError::Cancelled); }
        let g = Gray { w: w as usize, h: h as usize, d: flatten(&f.data, &VIEWS[0]) };
        let mut s = Shift::default();
        if let Some(old) = &last {
            let found = |vx: f64, vy: f64, reach: f64| -> Vec<(f64, f64, f64, f64)> { old.iter().zip(&grid).filter_map(|(p, (x, y))| { let (a, b, q) = search(&g, p.as_ref()?, x + vx, y + vy, half, reach); (q > 0.7).then_some((x - fw / 2.0, y - fh / 2.0, a - x, b - y)) }).collect() };
            // Usually a frame moves like the one before; a jolt needs a wider look.
            let near = found(vx, vy, 5.4);
            let m = agree(&near).filter(|_| near.len() * 2 >= old.iter().filter(|p| p.is_some()).count()).or_else(|| agree(&found(0.0, 0.0, 16.2)));
            if let Some((x, y, a)) = m { (vx, vy) = (x, y); s = Shift { x: x / fw, y: y / fh, turn: a.to_degrees() }; } else { (vx, vy) = (0.0, 0.0); }
        }
        out.push(s);
        last = Some(grid.iter().map(|(x, y)| patch(&g, *x, *y, half)).collect());
    }
    if out.len() < 2 { return Err(KeoError::Media("This video could not be read".into())); }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_background_wins_over_someone_walking() {
        let mut p: Vec<(f64, f64, f64, f64)> = (0..30).map(|i| { let (x, y) = ((i % 6) as f64 * 40.0 - 100.0, (i / 6) as f64 * 40.0 - 80.0); let a = 0.01; (x, y, 3.0 - a * y, -2.0 + a * x) }).collect();
        for q in p.iter_mut().take(9) { q.2 += 9.0; q.3 -= 4.0; }
        let (x, y, a) = agree(&p).unwrap();
        assert!((x - 3.0).abs() < 0.05 && (y + 2.0).abs() < 0.05 && (a - 0.01).abs() < 0.0005, "{x} {y} {a}");
    }
}
