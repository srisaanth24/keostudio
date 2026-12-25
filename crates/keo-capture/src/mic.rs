//! The microphone. One thread owns the device and writes its sound to a file.
use crate::wav::Wav;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use keo_core::{KeoError, Result};
use parking_lot::Mutex;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize)]
pub struct Input { pub name: String, /// The one the system uses.
    pub usual: bool }
/// Microphones and other sound inputs. Listing them does not open any.
pub fn inputs() -> Vec<Input> {
    if crate::pretend() { return vec![Input { name: "Test tone".into(), usual: true }]; }
    let h = cpal::default_host();
    let usual = h.default_input_device().and_then(|d| d.name().ok());
    let mut v: Vec<Input> = h.input_devices().into_iter().flatten().filter_map(|d| d.name().ok()).map(|n| Input { usual: Some(&n) == usual.as_ref(), name: n }).collect();
    v.dedup_by(|a, b| a.name == b.name);
    v
}

#[derive(Default)]
struct Shared { queue: Mutex<Vec<f32>>, /// Sound is kept from the moment this is set.
    keep: AtomicBool, stop: AtomicBool, /// The device has delivered something.
    alive: AtomicBool, peak: AtomicU32, millis: AtomicU64, problem: Mutex<Option<String>>, format: Mutex<(u32, u16)> }
impl Shared {
    /// Called by the device with interleaved sound; only the first two channels are kept.
    fn take(&self, n: usize, get: impl Fn(usize) -> f32, channels: usize) {
        let (kept, mut top) = (channels.min(2), 0f32);
        let mut q = self.queue.lock();
        let keep = self.keep.load(Relaxed);
        for f in 0..n / channels { for c in 0..kept { let s = get(f * channels + c); top = top.max(s.abs()); if keep { q.push(s); } } }
        drop(q);
        self.peak.store(top.max(f32::from_bits(self.peak.load(Relaxed)) * 0.85).to_bits(), Relaxed);
        self.alive.store(true, Relaxed);
    }
}
/// What was recorded.
#[derive(Debug, Clone, Copy)]
pub struct Take { pub seconds: f64, /// The strongest sample, 0 to 1. Exactly zero means the system gave us silence.
    pub loudest: f32 }
pub struct Mic { s: Arc<Shared>, t: Option<JoinHandle<Result<Take>>> }

impl Mic {
    /// Open a microphone by name, or the usual one. Without a file it only measures the level.
    pub fn open(name: Option<&str>, file: Option<&Path>) -> Result<Self> {
        let s = Arc::new(Shared::default());
        let (s2, name, file) = (s.clone(), name.map(str::to_string), file.map(PathBuf::from));
        let t = std::thread::Builder::new().name("keo-mic".into()).spawn(move || { let r = run(&s2, name.as_deref(), file.as_deref()); if let Err(e) = &r { s2.problem.lock().get_or_insert(e.to_string()); } r })?;
        let mut m = Self { s, t: Some(t) };
        let from = Instant::now();
        while !m.s.alive.load(Relaxed) {
            if m.t.as_ref().is_some_and(|t| t.is_finished()) { m.stop()?; return Err(KeoError::Invalid("The microphone stopped straight away".into())); }
            if from.elapsed() > Duration::from_secs(6) { return Err(KeoError::Invalid("The microphone did not send any sound. Check that it is connected.".into())); }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(m)
    }
    /// Start keeping sound.
    pub fn keep(&self) { self.s.keep.store(true, Relaxed); }
    /// Level now, 0 to 1.
    pub fn level(&self) -> f32 { f32::from_bits(self.s.peak.load(Relaxed)) }
    pub fn seconds(&self) -> f64 { self.s.millis.load(Relaxed) as f64 / 1000.0 }
    /// Why it stopped on its own, such as being unplugged.
    pub fn problem(&self) -> Option<String> { self.s.problem.lock().clone() }
    pub fn stop(&mut self) -> Result<Take> {
        self.s.stop.store(true, Relaxed);
        match self.t.take() { Some(t) => t.join().unwrap_or_else(|_| Err(KeoError::Invalid("The microphone stopped unexpectedly".into()))), None => Ok(Take { seconds: 0.0, loudest: 0.0 }) }
    }
}
impl Drop for Mic { fn drop(&mut self) { self.s.stop.store(true, Relaxed); } }

fn run(s: &Arc<Shared>, name: Option<&str>, file: Option<&Path>) -> Result<Take> {
    let (_stream, mut tone) = if crate::pretend() { *s.format.lock() = (48000, 1); (None, Some((Instant::now(), 0usize))) } else { (Some(open(s, name)?), None) };
    let (rate, channels) = *s.format.lock();
    let mut out = file.map(|f| Wav::new(f, rate, channels)).transpose()?;
    let mut loudest = 0f32;
    loop {
        let last = s.stop.load(Relaxed);
        if let Some((from, sent)) = &mut tone {
            // A beep in the first tenth of every second makes timing easy to check.
            let upto = (from.elapsed().as_secs_f64() * 48000.0) as usize;
            let at = *sent;
            s.take(upto - at, |i| { let t = at + i; if t % 48000 < 4800 { (t as f32 * 440.0 * std::f32::consts::TAU / 48000.0).sin() * 0.5 } else { 0.001 } }, 1);
            *sent = upto;
        }
        let q = std::mem::take(&mut *s.queue.lock());
        for v in &q { loudest = loudest.max(v.abs()); }
        if let Some(w) = &mut out { w.write(&q)?; s.millis.store((w.seconds() * 1000.0) as u64, Relaxed); }
        if last || s.problem.lock().is_some() { break; }
        std::thread::sleep(Duration::from_millis(15));
    }
    Ok(Take { seconds: out.map(|w| w.finish()).transpose()?.unwrap_or(0.0), loudest })
}
fn open(s: &Arc<Shared>, name: Option<&str>) -> Result<cpal::Stream> {
    let bad = |e: String| KeoError::Invalid(format!("The microphone could not be opened: {e}"));
    let h = cpal::default_host();
    let dev = match name.filter(|n| !n.is_empty()) {
        Some(n) => h.input_devices().map_err(|e| bad(e.to_string()))?.find(|d| d.name().is_ok_and(|x| x == n)).ok_or_else(|| KeoError::NotFound(format!("microphone \"{n}\". Choose another one")))?,
        None => h.default_input_device().ok_or_else(|| KeoError::NotFound("microphone. Connect one and try again".into()))?,
    };
    let c = dev.default_input_config().map_err(|e| bad(e.to_string()))?;
    let n = c.channels() as usize;
    *s.format.lock() = (c.sample_rate().0, n.min(2) as u16);
    let (a, b) = (s.clone(), s.clone());
    let lost = move |_: cpal::StreamError| { b.problem.lock().get_or_insert("The microphone was disconnected".into()); };
    use cpal::SampleFormat::*;
    let st = match c.sample_format() {
        F32 => dev.build_input_stream(&c.config(), move |d: &[f32], _| a.take(d.len(), |i| d[i], n), lost, None),
        I16 => dev.build_input_stream(&c.config(), move |d: &[i16], _| a.take(d.len(), |i| d[i] as f32 / 32768.0, n), lost, None),
        I32 => dev.build_input_stream(&c.config(), move |d: &[i32], _| a.take(d.len(), |i| (d[i] as f64 / 2147483648.0) as f32, n), lost, None),
        U16 => dev.build_input_stream(&c.config(), move |d: &[u16], _| a.take(d.len(), |i| (d[i] as f32 - 32768.0) / 32768.0, n), lost, None),
        f => return Err(bad(format!("it uses a sound format KEO Studio does not know ({f})"))),
    }.map_err(|e| bad(e.to_string()))?;
    st.play().map_err(|e| bad(e.to_string()))?;
    Ok(st)
}
