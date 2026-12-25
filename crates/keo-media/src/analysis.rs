//! On-device footage analysis: shot boundaries and simple visual measurements per shot.
use crate::decode::{Reader, Source};
use keo_core::{KeoError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Shot {
    /// Seconds.
    pub start: f64,
    pub end: f64,
    /// 0 still .. 1 very active.
    pub motion: f64,
    pub brightness: f64,
    pub saturation: f64,
    pub sharpness: f64,
    /// Faces in the middle frame, when the platform can count them.
    #[serde(default)] pub faces: u32,
    /// Uneven camera movement, 0 steady .. 1 very shaky.
    #[serde(default)] pub shake: f64,
    /// Steady camera travel in frame widths per second.
    #[serde(default)] pub travel: f64,
    /// Share of the picture that is pure black or pure white.
    #[serde(default)] pub crushed: f64,
    #[serde(default)] pub blown: f64,
    /// Moment with the most movement, in seconds.
    pub peak: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Analysis { pub shots: Vec<Shot> }

const W: usize = 64;
const H: usize = 36;

pub fn analyze(s: &Source, progress: &dyn Fn(f64) -> bool) -> Result<Analysis> {
    if s.fps <= 0.0 { return Ok(Analysis { shots: vec![Shot { start: 0.0, end: 0.0, motion: 0.0, brightness: 0.5, saturation: 0.5, sharpness: 0.5, faces: 0, shake: 0.0, travel: 0.0, crushed: 0.0, blown: 0.0, peak: 0.0 }] }); }
    let total = (s.duration * s.fps).max(1.0);
    let mut prev: Option<Vec<u8>> = None;
    let mut prev_hist = [0f32; 48];
    let mut stats: Vec<[f64; 9]> = vec![]; // frame difference, histogram difference, brightness, saturation, sharpness, camera x, camera y, black, white
    let mut lines: Option<(Vec<f64>, Vec<f64>)> = None;
    for (i, f) in Reader::open(s, 0, W as u32, H as u32, "rgb24", 16)? {
        if i % 60 == 0 && !progress((i as f64 / total).min(1.0)) { return Err(KeoError::Cancelled); }
        let d = f.data;
        let mut hist = [0f32; 48];
        let (mut br, mut sat, mut sh, mut diff, mut black, mut white) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let (mut cols, mut rows) = (vec![0.0; W], vec![0.0; H]);
        let l = |p: usize| 0.299 * d[p * 3] as f64 + 0.587 * d[p * 3 + 1] as f64 + 0.114 * d[p * 3 + 2] as f64;
        for p in 0..W * H {
            let c = &d[p * 3..p * 3 + 3];
            for k in 0..3 { hist[k * 16 + (c[k] >> 4) as usize] += 1.0; }
            let (mx, mn) = (c.iter().max().unwrap(), c.iter().min().unwrap());
            let y = l(p); cols[p % W] += y / H as f64; rows[p / W] += y / W as f64; if *mx < 6 { black += 1.0; } if *mn > 250 { white += 1.0; }
            br += y; sat += if *mx > 0 { (mx - mn) as f64 / *mx as f64 } else { 0.0 };
            if p % W > 0 && p >= W { sh += (l(p) - l(p - 1)).abs() + (l(p) - l(p - W)).abs(); }
            if let Some(q) = &prev { diff += (c[0].abs_diff(q[p * 3]) as f64 + c[1].abs_diff(q[p * 3 + 1]) as f64 + c[2].abs_diff(q[p * 3 + 2]) as f64) / 3.0; }
        }
        let n = (W * H) as f64;
        let hd: f32 = if prev.is_some() { hist.iter().zip(&prev_hist).map(|(a, b)| (a - b).abs()).sum::<f32>() / (n as f32 * 6.0) } else { 0.0 };
        let (dx, dy) = lines.as_ref().map(|(c, r)| (drift(c, &cols) / W as f64, drift(r, &rows) / H as f64)).unwrap_or((0.0, 0.0));
        stats.push([diff / n / 255.0, hd as f64, br / n / 255.0, sat / n, (sh / n / 40.0).min(1.0), dx, dy, black / n, white / n]);
        lines = Some((cols, rows));
        prev_hist = hist;
        prev = Some(d);
    }
    if stats.is_empty() { return Err(KeoError::Media("No frames could be analysed".into())); }
    // A cut is a frame that differs far more than its neighbours do.
    let min_len = (s.fps * 0.4) as usize;
    let mut cuts = vec![0usize];
    for i in 1..stats.len() {
        let score = stats[i][0] * 1.3 + stats[i][1];
        let near = (i.saturating_sub(8)..(i + 9).min(stats.len())).filter(|j| *j != i && *j > 0).map(|j| stats[j][0] * 1.3 + stats[j][1]);
        let (sum, n) = near.fold((0.0, 0.0), |(s, n), v| (s + v, n + 1.0));
        if score > 0.16 && score > 3.0 * sum / f64::max(n, 1.0) + 0.04 && i - cuts.last().unwrap() >= min_len { cuts.push(i); }
    }
    cuts.push(stats.len());
    let shots = cuts.windows(2).map(|w| {
        let r = &stats[w[0]..w[1]];
        let avg = |k: usize, skip: usize| r.iter().skip(skip).map(|x| x[k]).sum::<f64>() / (r.len() - skip).max(1) as f64;
        let peak = r.iter().enumerate().skip(1).max_by(|a, b| a.1[0].total_cmp(&b.1[0])).map(|(i, _)| i).unwrap_or(0);
        // Movement left after removing the smooth part of the camera path is shake.
        let (mut jitter, mut path, mut n) = (0.0, [0.0f64; 2], 0.0);
        for i in 4..r.len().saturating_sub(3) { for k in 0..2 { let near = r[i - 3..i + 4].iter().map(|x| x[5 + k]).sum::<f64>() / 7.0; jitter += (r[i][5 + k] - near).abs(); path[k] += r[i][5 + k]; } n += 1.0; }
        let n: f64 = f64::max(n, 1.0);
        let travel = (path[0].hypot(path[1]) / n * s.fps).min(4.0);
        Shot { shake: (jitter / n * s.fps / 30.0 / 0.012).min(1.0), travel, crushed: avg(7, 0), blown: avg(8, 0), start: w[0] as f64 / s.fps, end: w[1] as f64 / s.fps, motion: (avg(0, 1.min(r.len() - 1)) * s.fps / 30.0 * 14.0).min(1.0), brightness: avg(2, 0), saturation: avg(3, 0), sharpness: avg(4, 0), faces: 0, peak: (w[0] + peak) as f64 / s.fps }
    }).collect();
    Ok(Analysis { shots })
}

/// How far a brightness profile moved, in samples with a fraction. Zero when the picture has too little detail to tell.
fn drift(a: &[f64], b: &[f64]) -> f64 {
    const R: i64 = 5;
    let n = a.len() as i64;
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let (ma, mb) = (mean(a), mean(b));
    let cost = |k: i64| (R..n - R).map(|i| (a[i as usize] - ma - b[(i + k) as usize] + mb).powi(2)).sum::<f64>() / (n - 2 * R) as f64;
    let v: Vec<f64> = (-R..=R).map(cost).collect();
    let i = (0..v.len()).min_by(|x, y| v[*x].total_cmp(&v[*y])).unwrap();
    let spread = a.iter().map(|x| (x - ma).powi(2)).sum::<f64>() / n as f64;
    if spread < 4.0 || v[i] > spread * 0.5 || i == 0 || i == v.len() - 1 { return 0.0; }
    let (l, m, r) = (v[i - 1], v[i], v[i + 1]);
    let f = if l + r - 2.0 * m > 1e-9 { 0.5 * (l - r) / (l + r - 2.0 * m) } else { 0.0 };
    (i as i64 - R) as f64 + f
}
