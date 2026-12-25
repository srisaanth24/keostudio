//! Telling files apart: exact checksums, and picture fingerprints that survive resizing and recompression.
use crate::decode::{Reader, Source};
use keo_core::{KeoError, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;

/// SHA-256 of the whole file as hex.
pub fn checksum(path: &str, go: &dyn Fn(f64) -> bool) -> Result<String> {
    let mut f = std::fs::File::open(path)?;
    let total = f.metadata()?.len().max(1) as f64;
    let (mut h, mut b, mut done) = (Sha256::new(), vec![0u8; 1 << 20], 0u64);
    loop { let n = f.read(&mut b)?; if n == 0 { break; } h.update(&b[..n]); done += n as u64; if !go(done as f64 / total) { return Err(KeoError::Cancelled); } }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// What a frame looks like: 64 brightness steps and the average colour.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Look { pub bits: u64, pub rgb: [u8; 3] }
impl Look {
    fn of(d: &[u8]) -> Self {
        let l = |p: usize| 299 * d[p * 3] as i32 + 587 * d[p * 3 + 1] as i32 + 114 * d[p * 3 + 2] as i32;
        let mut bits = 0u64;
        // A step must be visible, or noise in flat areas would decide the bit.
        for y in 0..8 { for x in 0..8 { bits = bits << 1 | (l(y * 9 + x + 1) - l(y * 9 + x) > 1500) as u64; } }
        Self { bits, rgb: [0, 1, 2].map(|c| (d.iter().skip(c).step_by(3).map(|v| *v as u32).sum::<u32>() / 72) as u8) }
    }
    /// 0 alike .. 1 unrelated.
    pub fn distance(&self, o: &Look) -> f64 { ((self.bits ^ o.bits).count_ones() as f64 / 32.0).max(self.rgb.iter().zip(o.rgb).map(|(a, b)| a.abs_diff(b) as f64 / 96.0).fold(0.0, f64::max)).min(1.0) }
}
/// Fingerprint of a picture, or of eight moments spread over a video.
pub fn looks(s: &Source) -> Result<Vec<Look>> {
    let n = if s.fps > 0.0 { 8 } else { 1 };
    let mut out = vec![];
    for i in 0..n {
        let at = (s.last_frame() as f64 * (i as f64 + 0.5) / n as f64) as i64;
        if let Some((_, f)) = Reader::open(s, at, 9, 8, "rgb24", 1)?.next() { out.push(Look::of(&f.data)); }
    }
    if out.is_empty() { return Err(KeoError::Media("No picture could be read".into())); }
    Ok(out)
}
/// How alike two fingerprints are, 0..1.
pub fn alike(a: &[Look], b: &[Look]) -> f64 {
    if a.len() != b.len() || a.is_empty() { return 0.0; }
    1.0 - a.iter().zip(b).map(|(x, y)| x.distance(y)).sum::<f64>() / a.len() as f64
}

/// Fine detail in the sharpest parts of a frame, 0 blurred .. 1 crisp.
pub fn focus(s: &Source, secs: f64) -> Option<f64> {
    let k = (960.0 / s.width.max(s.height).max(1) as f64).min(1.0);
    let (w, h) = (((s.width as f64 * k) as u32).max(32) & !1, ((s.height as f64 * k) as u32).max(32) & !1);
    let (_, f) = Reader::open(s, (secs * s.fps) as i64, w, h, "gray", 1).ok()?.next()?;
    let (w, h, d) = (w as usize, h as usize, f.data);
    let at = |x: usize, y: usize| d[y * w + x] as f64;
    let (tx, ty) = (w / 8, h / 6);
    let mut v: Vec<f64> = vec![];
    for j in 0..6 { for i in 0..8 {
        let (mut lap, mut sum, mut sq, mut n) = (0.0, 0.0, 0.0, 0.0);
        for y in (j * ty).max(1)..((j + 1) * ty).min(h - 1) { for x in (i * tx).max(1)..((i + 1) * tx).min(w - 1) { let c = at(x, y); lap += (4.0 * c - at(x - 1, y) - at(x + 1, y) - at(x, y - 1) - at(x, y + 1)).powi(2); sum += c; sq += c * c; n += 1.0; } }
        let var = sq / n - (sum / n) * (sum / n);
        // Flat sky or wall says nothing about focus.
        if var > 40.0 { v.push((lap / n / var).sqrt()); }
    } }
    if v.is_empty() { return None; }
    v.sort_by(f64::total_cmp);
    Some((v[v.len() * 3 / 4] / 0.55).min(1.0))
}
