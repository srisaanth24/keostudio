//! Decoded audio as memory-mapped 48 kHz stereo files, so hour-long clips cost almost no memory.
use crate::RATE;
use keo_core::{cache_dir, KeoError, Result};
use keo_media::{ffmpeg, input, probe::fingerprint, run};
use memmap2::Mmap;
use nnnoiseless::DenoiseState;
use parking_lot::{Condvar, Mutex};
use std::collections::HashMap;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub struct Pcm { map: Option<Mmap>, pub frames: i64 }
impl Pcm {
    pub fn open(p: &Path) -> Result<Self> {
        let f = std::fs::File::open(p)?;
        let len = f.metadata()?.len();
        // SAFETY: cache files are written once, renamed into place and never modified.
        let map = if len >= 4 { Some(unsafe { Mmap::map(&f)? }) } else { None };
        Ok(Self { map, frames: (len / 4) as i64 })
    }
    #[inline]
    pub fn at(&self, i: i64) -> [f32; 2] {
        if i < 0 || i >= self.frames { return [0.0; 2]; }
        let m = self.map.as_ref().unwrap();
        let o = i as usize * 4;
        [i16::from_le_bytes([m[o], m[o + 1]]) as f32 / 32768.0, i16::from_le_bytes([m[o + 2], m[o + 3]]) as f32 / 32768.0]
    }
    #[inline]
    pub fn lerp(&self, x: f64) -> [f32; 2] {
        let i = x.floor();
        let k = (x - i) as f32;
        let (a, b) = (self.at(i as i64), self.at(i as i64 + 1));
        [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
    }
}

/// Cleaned-up versions are separate cache files; the original is never changed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Variant { pub path: String, /// Percent.
    pub noise_reduction: u8, pub voice_isolation: bool }
impl Variant { pub fn plain(path: &str) -> Self { Self { path: path.into(), noise_reduction: 0, voice_isolation: false } } }

enum State { Working, Ready(Arc<Pcm>), Failed(String) }
#[derive(Default)]
pub struct Store { map: Mutex<HashMap<Variant, State>>, cv: Condvar }
/// Process-wide store shared by playback, waveforms and export.
pub fn store() -> &'static Store { static S: OnceLock<Store> = OnceLock::new(); S.get_or_init(Store::default) }

impl Store {
    /// Non-blocking lookup that starts decoding in the background when needed.
    pub fn get(&'static self, v: &Variant) -> Option<Arc<Pcm>> {
        let mut m = self.map.lock();
        match m.get(v) { Some(State::Ready(p)) => return Some(p.clone()), Some(_) => return None, None => {} }
        m.insert(v.clone(), State::Working);
        let v = v.clone();
        std::thread::spawn(move || self.work(v));
        None
    }
    fn work(&self, v: Variant) {
        let r = build(&v);
        self.map.lock().insert(v, match r { Ok(p) => State::Ready(Arc::new(p)), Err(e) => State::Failed(e.to_string()) });
        self.cv.notify_all();
    }
    /// Wait until the audio is decoded.
    pub fn wait(&'static self, v: &Variant) -> Result<Arc<Pcm>> {
        self.get(v);
        let mut m = self.map.lock();
        loop {
            match m.get(v) { Some(State::Ready(p)) => return Ok(p.clone()), Some(State::Failed(e)) => return Err(KeoError::Media(e.clone())), _ => {} }
            self.cv.wait(&mut m);
        }
    }
    pub fn failed(&self, v: &Variant) -> bool { matches!(self.map.lock().get(v), Some(State::Failed(_))) }
    pub fn forget(&self, path: &str) { self.map.lock().retain(|k, s| k.path != path || matches!(s, State::Working)); }
    pub fn busy(&self) -> usize { self.map.lock().values().filter(|s| matches!(s, State::Working)).count() }
}

fn build(v: &Variant) -> Result<Pcm> {
    let id = fingerprint(&v.path);
    let dir = cache_dir("audio");
    let base = dir.join(format!("{id}.pcm"));
    if !base.exists() { decode(&input(&v.path), None, &base)?; }
    let mut cur = base;
    if v.voice_isolation {
        let out = dir.join(format!("{id}_voice.pcm"));
        if !out.exists() {
            // Steady hiss first, then the speech network handles everything that changes.
            let pre = dir.join(format!("{id}_pre.pcm"));
            let floor = (noise_floor(&Pcm::open(&cur)?) + 8.0).clamp(-80.0, -20.0);
            decode(&cur.to_string_lossy(), Some(&format!("highpass=f=70,afftdn=nr=24:nf={floor:.1}")), &pre)?;
            isolate(&pre, &out)?;
            let _ = std::fs::remove_file(pre);
        }
        cur = out;
    }
    if v.noise_reduction > 0 {
        let out = dir.join(format!("{id}_{}nr{}.pcm", if v.voice_isolation { "v" } else { "" }, v.noise_reduction));
        if !out.exists() {
            let nr = 6.0 + v.noise_reduction as f64 / 100.0 * 34.0;
            let floor = (noise_floor(&Pcm::open(&cur)?) + 8.0).clamp(-80.0, -20.0);
            decode(&cur.to_string_lossy(), Some(&format!("highpass=f=60,afftdn=nr={nr:.1}:nf={floor:.1}")), &out)?;
        }
        cur = out;
    }
    Pcm::open(&cur)
}
fn decode(src: &str, filter: Option<&str>, out: &PathBuf) -> Result<()> {
    let tmp = out.with_extension(keo_core::new_id("tmp"));
    let mut c = ffmpeg();
    if filter.is_some() { c.args(["-f", "s16le", "-ar", "48000", "-ac", "2"]); }
    c.arg("-i").arg(src).args(["-map", "0:a:0", "-vn"]);
    // Keep sound aligned with picture when the audio stream starts late.
    c.args(["-af", filter.unwrap_or("aresample=48000:async=1:first_pts=0")]);
    run(c.args(["-ac", "2", "-ar", &RATE.to_string(), "-f", "s16le", "-y"]).arg(&tmp))?;
    std::fs::rename(tmp, out)?;
    Ok(())
}
/// Level in dB of the quietest tenth of the recording, which is the steady background noise.
fn noise_floor(p: &Pcm) -> f64 {
    let win = RATE as i64 / 20;
    let mut v: Vec<f64> = (0..p.frames / win).map(|w| ((0..win).step_by(3).map(|i| { let s = p.at(w * win + i); ((s[0] * s[0] + s[1] * s[1]) * 0.5) as f64 }).sum::<f64>() / (win as f64 / 3.0)).sqrt()).filter(|x| *x > 1e-5).collect();
    if v.is_empty() { return -80.0; }
    v.sort_by(f64::total_cmp);
    20.0 * v[v.len() / 10].log10()
}
/// Speech isolation with the RNNoise neural network, entirely on this computer.
fn isolate(src: &Path, out: &PathBuf) -> Result<()> {
    let p = Pcm::open(src)?;
    let tmp = out.with_extension(keo_core::new_id("tmp"));
    let mut w = BufWriter::new(std::fs::File::create(&tmp)?);
    let n = DenoiseState::FRAME_SIZE;
    let mut st = [DenoiseState::new(), DenoiseState::new()];
    let (mut ib, mut ob) = (vec![0f32; n], vec![vec![0f32; n]; 2]);
    let mut i = 0;
    // Gaps between words are held 14 dB down. The gate opens at once and closes slowly, so word endings survive.
    let (mut gate, mut hold) = (0.2f32, 0u32);
    // The network delays its output by one block; the first block is dropped to stay in sync.
    while i < p.frames + n as i64 {
        let mut vad = 0f32;
        for ch in 0..2 { for k in 0..n { ib[k] = p.at(i + k as i64)[ch] * 32767.0; } vad = vad.max(st[ch].process_frame(&mut ob[ch], &ib)); }
        if vad > 0.5 { hold = 30; } else { hold = hold.saturating_sub(1); }
        let goal = if hold > 0 { 1.0 } else { 0.2 };
        let g0 = gate;
        gate += (goal - gate) * if goal > gate { 0.8 } else { 0.12 };
        if i > 0 { for k in 0..n { let g = g0 + (gate - g0) * k as f32 / n as f32; for o in &ob { w.write_all(&((o[k] * g).clamp(-32768.0, 32767.0) as i16).to_le_bytes())?; } } }
        i += n as i64;
    }
    w.into_inner().map_err(|e| KeoError::Media(e.to_string()))?;
    std::fs::rename(tmp, out)?;
    Ok(())
}

/// Peak per window for drawing waveforms, 0..255.
pub fn peaks(p: &Pcm, per_sec: u32) -> Vec<u8> {
    let step = (RATE / per_sec.max(1)) as i64;
    (0..(p.frames + step - 1) / step).map(|w| {
        let mut m = 0f32;
        let mut i = w * step;
        while i < (w + 1) * step { let s = p.at(i); m = m.max(s[0].abs()).max(s[1].abs()); i += 3; }
        (m.sqrt() * 255.0) as u8
    }).collect()
}
