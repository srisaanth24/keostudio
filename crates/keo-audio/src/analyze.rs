//! Beat, silence and loudness analysis.
use crate::{pcm::Pcm, RATE};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Beats { pub bpm: f64, /// Seconds.
    pub beats: Vec<f64>, /// Relative strength of each beat, 0..1.
    pub strength: Vec<f64> }

const HOP: i64 = 480; // 100 per second

pub fn beats(p: &Pcm) -> Beats {
    let n = (p.frames / HOP) as usize;
    if n < 200 { return Beats::default(); }
    // Onset strength: how much each of 40 frequency bands rises, on a log scale.
    const N: usize = 2048;
    let fft = realfft::RealFftPlanner::<f32>::new().plan_fft_forward(N);
    let (mut buf, mut spec) = (fft.make_input_vec(), fft.make_output_vec());
    let win: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (i as f32 / N as f32 * std::f32::consts::TAU).cos()).collect();
    let edge = |k: usize| ((40.0 * (12000.0f64 / 40.0).powf(k as f64 / 40.0)) / RATE as f64 * N as f64).round() as usize;
    let bands: Vec<(usize, usize)> = (0..40).map(|k| (edge(k).max(1), edge(k + 1).max(edge(k).max(1) + 1))).collect();
    let mut past: std::collections::VecDeque<[f32; 40]> = Default::default();
    let mut raw = Vec::with_capacity(n);
    for w in 0..n as i64 {
        // Centred so a hit is reported when it happens.
        for (i, b) in buf.iter_mut().enumerate() { let x = p.at(w * HOP + i as i64 - N as i64 / 2); *b = (x[0] + x[1]) * 0.5 * win[i]; }
        let _ = fft.process(&mut buf, &mut spec);
        let mut e = [0f32; 40];
        for (v, (a, b)) in e.iter_mut().zip(&bands) { *v = (1.0 + 60.0 * (spec[*a..*b].iter().map(|c| c.norm_sqr()).sum::<f32>()).sqrt() / N as f32 * 40.0).ln(); }
        let q = past.front().copied().unwrap_or(e);
        raw.push(e.iter().zip(q).map(|(a, b)| (a - b).max(0.0)).sum::<f32>() as f64);
        past.push_back(e);
        if past.len() > 3 { past.pop_front(); }
    }
    // Compare with the surroundings so loud and quiet sections count alike.
    let mut sum = vec![0.0; n + 1];
    for i in 0..n { sum[i + 1] = sum[i] + raw[i]; }
    let mut on: Vec<f64> = (0..n).map(|i| { let (a, b) = (i.saturating_sub(40), (i + 41).min(n)); (raw[i] - (sum[b] - sum[a]) / (b - a) as f64).max(0.0) }).collect();
    let mean = on.iter().sum::<f64>() / n as f64;
    let sd = (on.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64).sqrt().max(1e-9);
    if mean < 1e-6 { return Beats::default(); }
    for x in &mut on { *x = (*x - mean) / sd; }
    // Tempo by autocorrelation, preferring the comfortable range around 120 bpm.
    let score = |lag: usize| (lag..n).map(|i| on[i] * on[i - lag]).sum::<f64>() / (n - lag) as f64;
    // A true beat also repeats at two and four times its length.
    let mut best = (0.0, 50usize);
    for lag in 32..=100 {
        let bpm = 6000.0 / lag as f64;
        let w = (-0.5 * ((bpm / 115.0f64).log2() / 0.8).powi(2)).exp();
        let peak = |l: usize, r: usize| (l - r..=l + r).map(score).fold(f64::MIN, f64::max);
        let s = (score(lag) + 0.6 * peak(lag * 2, 1) + 0.6 * peak(lag * 4, 2)) * w;
        if s > best.0 { best = (s, lag); }
    }
    let period = best.1 as f64;
    // Dynamic programming: beats that are strong and evenly spaced.
    let (mut c, mut back) = (on.clone(), vec![usize::MAX; n]);
    for i in 0..n {
        let (a, b) = ((i as f64 - 2.0 * period).max(0.0) as usize, (i as f64 - period / 2.0).max(0.0) as usize);
        let mut m = (0.0, usize::MAX);
        for j in a..b { let v = c[j] - 100.0 * ((i - j) as f64 / period).ln().powi(2) / 4.0; if v > m.0 { m = (v, j); } }
        if m.1 != usize::MAX { c[i] += m.0; back[i] = m.1; }
    }
    let from = n.saturating_sub((period * 1.5) as usize);
    let mut i = (from..n).max_by(|a, b| c[*a].total_cmp(&c[*b])).unwrap();
    let mut idx = vec![i];
    while back[i] != usize::MAX { i = back[i]; idx.push(i); }
    idx.reverse();
    // Most music keeps one tempo. If an even grid fits the hits as well, use it so quiet passages do not drift.
    let near = |x: f64| { let i = x.round() as usize; (i.saturating_sub(2)..=i + 2).filter_map(|j| on.get(j)).fold(0.0f64, |m, v| m.max(*v)) };
    if idx.len() > 8 {
        // The span between the strongest hits gives a better period than the whole track.
        let rough = { let mut g: Vec<usize> = idx.windows(2).map(|w| w[1] - w[0]).collect(); g.sort(); let k = &g[g.len() / 4..g.len() * 3 / 4]; k.iter().sum::<usize>() as f64 / k.len().max(1) as f64 };
        let total = |p: f64, o: f64| { let mut x = o; let (mut s, mut c) = (0.0, 0); while x < n as f64 { s += near(x) - 0.15 * (x - x.round()).abs(); c += 1; x += p; } s / (c as f64).sqrt() };
        let mut b = (f64::MIN, rough, 0.0);
        for (span, dp, dx) in [(0.04, 0.05, 2.0), (0.0015, 0.002, 1.0)] {
            let c = b.1;
            let m = (c * span / dp).ceil() as i64;
            for i in -m..=m { let p = c + i as f64 * dp; let mut o = 0.0; while o < p { let s = total(p, o); if s > b.0 { b = (s, p, o); } o += dx; } }
        }
        let dp: f64 = idx.iter().map(|i| near(*i as f64)).sum::<f64>() / (idx.len() as f64).sqrt();
        if b.0 > dp * 0.72 { idx.clear(); let mut x = b.2; while x < n as f64 - 1.0 { idx.push(x.round() as usize); x += b.1; } }
    }
    let mx = idx.iter().map(|i| on[*i]).fold(1e-6, f64::max);
    let bpm = if idx.len() > 2 { 6000.0 * (idx.len() - 1) as f64 / (idx[idx.len() - 1] - idx[0]) as f64 } else { 6000.0 / period };
    Beats { bpm, strength: idx.iter().map(|i| (on[*i] / mx).clamp(0.0, 1.0)).collect(), beats: idx.iter().map(|i| *i as f64 / 100.0).collect() }
}

/// Parts with sound as (start, end) seconds. Pauses shorter than `min_pause` are kept.
pub fn active_ranges(p: &Pcm, threshold_db: f64, min_pause: f64, pad: f64) -> Vec<(f64, f64)> {
    let win = RATE as i64 / 50;
    let n = p.frames / win;
    let rms: Vec<f64> = (0..n).map(|w| { let s: f64 = (0..win).step_by(2).map(|i| { let x = p.at(w * win + i); ((x[0] + x[1]) * 0.5) as f64 }).map(|x| x * x).sum(); (s / (win / 2) as f64).sqrt() }).collect();
    let mut sorted = rms.clone();
    sorted.sort_by(f64::total_cmp);
    let loud = sorted.get((n as f64 * 0.95) as usize).copied().unwrap_or(0.0);
    let gate = (loud * 10f64.powf(threshold_db / 20.0)).max(0.0006);
    let mut out: Vec<(f64, f64)> = vec![];
    for (i, v) in rms.iter().enumerate() {
        if *v < gate { continue; }
        let (a, b) = (i as f64 / 50.0 - pad, (i + 1) as f64 / 50.0 + pad);
        match out.last_mut() { Some(l) if a - l.1 < min_pause - 2.0 * pad => l.1 = b, _ => out.push((a.max(0.0), b)) }
    }
    let end = p.frames as f64 / RATE as f64;
    if let Some(l) = out.last_mut() { l.1 = l.1.min(end); }
    out.retain(|r| r.1 - r.0 > 0.12 + 2.0 * pad);
    out
}
