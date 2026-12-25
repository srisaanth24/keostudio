//! What a recording contains: speech, music, background noise, silence, peaks and clipping. Runs entirely on this computer.
use crate::{pcm::Pcm, RATE};
use keo_core::{KeoError, Result};
use nnnoiseless::DenoiseState;
use serde::{Deserialize, Serialize};

pub type Range = (f64, f64);
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Heard {
    /// All ranges are in seconds.
    pub speech: Vec<Range>, pub music: Vec<Range>, pub noise: Vec<Range>, pub silence: Vec<Range>,
    /// Loudest sample in dBFS.
    pub peak_db: f64,
    /// Average level of the parts with sound, in dBFS.
    pub level_db: f64,
    /// Level of the quietest tenth, in dBFS.
    pub floor_db: f64,
    /// Moments where the recording was too loud and got flattened.
    pub clipped: Vec<f64>, pub clips: u32,
}

const BLOCK: i64 = 480;
fn db(v: f64) -> f64 { 20.0 * v.max(1e-5).log10() }
/// Join neighbours closer than `gap` and drop what is shorter than `min`.
fn ranges(on: &[bool], step: f64, gap: f64, min: f64) -> Vec<Range> {
    let mut out: Vec<Range> = vec![];
    for (i, _) in on.iter().enumerate().filter(|x| *x.1) { let (a, b) = (i as f64 * step, (i + 1) as f64 * step); match out.last_mut() { Some(l) if a - l.1 <= gap => l.1 = b, _ => out.push((a, b)) } }
    out.retain(|r| r.1 - r.0 >= min);
    out
}

/// How strongly 40 ms of sound repeats at the pitch of a voice (75 to 400 Hz): near 1 for vowels, low for noise.
fn periodic(p: &Pcm, at: i64) -> f64 {
    const N: usize = 320;
    // 8 kHz is plenty for pitch. The difference removes rumble that would look periodic.
    let v: Vec<f64> = (0..=N + 107).map(|i| (0..6).map(|k| { let x = p.at(at + i as i64 * 6 + k); (x[0] + x[1]) as f64 }).sum::<f64>()).collect();
    let d: Vec<f64> = v.windows(2).map(|w| w[1] - w[0]).collect();
    let e = |o: usize| d[o..o + N].iter().map(|x| x * x).sum::<f64>();
    let e0 = e(0);
    if e0 < 1e-3 { return 0.0; }
    (20..107).map(|l| d[..N].iter().zip(&d[l..]).map(|(a, b)| a * b).sum::<f64>() / (e0 * e(l)).sqrt().max(1e-9)).fold(0.0, f64::max)
}

/// `gain` undoes level changes made while decoding: 1.414 for one-channel files, 1 otherwise.
pub fn listen(p: &Pcm, gain: f32, go: &dyn Fn(f64) -> bool) -> Result<Heard> {
    let n = (p.frames / BLOCK) as usize;
    let mut h = Heard { peak_db: -100.0, level_db: -100.0, floor_db: -100.0, ..Default::default() };
    if n < 10 { return Ok(h); }
    let mut st = DenoiseState::new();
    let (mut ib, mut ob) = ([0f32; BLOCK as usize], [0f32; BLOCK as usize]);
    let (mut rms, mut voice) = (Vec::with_capacity(n), Vec::with_capacity(n));
    let (mut peak, mut last_clip) = (0f32, -10.0);
    let mut flat = [0u32; 2];
    for b in 0..n {
        if b % 1000 == 0 && !go(b as f64 / n as f64 * 0.8) { return Err(KeoError::Cancelled); }
        let mut sum = 0f64;
        for k in 0..BLOCK as usize {
            let x = p.at(b as i64 * BLOCK + k as i64).map(|v| v * gain);
            for c in 0..2 {
                peak = peak.max(x[c].abs());
                // Three full-scale samples in a row do not happen in an undamaged recording.
                if x[c].abs() >= 0.9995 { flat[c] += 1; if flat[c] == 3 { let t = b as f64 / 100.0; if t - last_clip > 0.25 { h.clips += 1; last_clip = t; if h.clipped.len() < 200 { h.clipped.push(t); } } } } else { flat[c] = 0; }
            }
            let m = (x[0] + x[1]) * 0.5; ib[k] = m.clamp(-1.0, 1.0) * 32767.0; sum += (m * m) as f64;
        }
        voice.push(st.process_frame(&mut ob, &ib));
        rms.push((sum / BLOCK as f64).sqrt());
    }
    let mut sorted = rms.clone();
    sorted.sort_by(f64::total_cmp);
    h.peak_db = db(peak as f64); h.floor_db = db(sorted[n / 10]);
    let loud = sorted[n * 95 / 100];
    let quiet = (loud * 0.02).max(0.0008);
    let hush = ranges(&rms.iter().map(|v| *v < quiet).collect::<Vec<_>>(), 0.01, 0.05, 0.4);
    let sound: Vec<f64> = rms.iter().copied().filter(|v| *v >= quiet).collect();
    if !sound.is_empty() { h.level_db = db((sound.iter().map(|v| v * v).sum::<f64>() / sound.len() as f64).sqrt()); }
    // One look per half second: is the sound made of steady tones, as music is, or spread out like noise?
    const N: usize = 4096;
    let fft = realfft::RealFftPlanner::<f32>::new().plan_fft_forward(N);
    let (mut buf, mut spec) = (fft.make_input_vec(), fft.make_output_vec());
    let secs = n as f64 / 100.0;
    let steps = (secs * 2.0) as usize;
    let inside = |v: &[Range], t: f64| v.iter().any(|r| t >= r.0 && t < r.1);
    let (mut tonal, mut pitched, mut spoken) = (vec![0f64; steps], vec![0f64; steps], vec![0f64; steps]);
    let mut prev: Vec<usize> = vec![];
    for i in 0..steps {
        if i % 200 == 0 && !go(0.8 + i as f64 / steps as f64 * 0.2) { return Err(KeoError::Cancelled); }
        let mut held = 0.0;
        for q in 0..4 {
            let at = i as i64 * RATE as i64 / 2 + q * RATE as i64 / 8;
            for (k, b) in buf.iter_mut().enumerate() { let x = p.at(at + k as i64); *b = (x[0] + x[1]) * 0.5 * (0.5 - 0.5 * (k as f32 / N as f32 * std::f32::consts::TAU).cos()); }
            let _ = fft.process(&mut buf, &mut spec);
            let m: Vec<f32> = spec[6..430].iter().map(|c| c.norm()).collect(); // 70 Hz .. 5 kHz
            let mean = m.iter().sum::<f32>() / m.len() as f32;
            let top: Vec<usize> = (1..m.len() - 1).filter(|k| m[*k] > mean * 5.0 && m[*k] >= m[k - 1] && m[*k] >= m[k + 1]).collect();
            // Notes stay on the same pitch between looks; a voice glides.
            if !top.is_empty() { held += top.iter().filter(|k| prev.iter().any(|q| q.abs_diff(**k) <= if **k > 150 { 1 } else { 0 })).count() as f64 / top.len() as f64; }
            prev = top;
        }
        pitched[i] = (0..10).filter(|q| periodic(p, i as i64 * RATE as i64 / 2 + q * RATE as i64 / 20) > 0.5).count() as f64 / 10.0;
        tonal[i] = held / 4.0;
        spoken[i] = voice[i * 50..((i + 1) * 50).min(n)].iter().filter(|v| **v > 0.6).count() as f64 / 50.0;
    }
    // Judged over a few seconds, because single notes and syllables look alike.
    let wide = |v: &[f64], i: usize, r: usize| { let s = &v[i.saturating_sub(r)..(i + r + 1).min(v.len())]; s.iter().sum::<f64>() / s.len() as f64 };
    let music: Vec<bool> = (0..steps).map(|i| wide(&tonal, i, 4) > 0.36 && !inside(&hush, i as f64 / 2.0 + 0.25)).collect();
    // The speech network is also fooled by music and rain. Measured on both: music holds its pitch (0.48 and up, speech below 0.12),
    // and rain or crackle almost never repeats at the pitch of a voice.
    let speech: Vec<bool> = (0..steps).map(|i| spoken[i] > 0.3 && wide(&spoken, i, 3) > 0.3 && wide(&tonal, i, 4) < 0.28 && wide(&pitched, i, 4) > 0.38).collect();
    h.speech = ranges(&speech, 0.5, 1.0, 0.5);
    h.music = ranges(&music, 0.5, 1.5, 3.0);
    let rest: Vec<bool> = (0..steps).map(|i| { let t = i as f64 / 2.0 + 0.25; !inside(&hush, t) && !inside(&h.speech, t) && !inside(&h.music, t) }).collect();
    h.noise = ranges(&rest, 0.5, 0.5, 1.0);
    h.silence = hush;
    Ok(h)
}
