//! Playback. The sound card is the clock, so picture follows sound and never drifts.
use crate::{mixer::Mixer, RATE};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use keo_timeline::Project;
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering::*};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Shared { queue: Mutex<VecDeque<f32>>, played: AtomicI64, stop: AtomicBool, silent: AtomicBool, peaks: [AtomicU32; 2], next: Mutex<Option<Arc<Project>>> }
pub struct Player { s: Arc<Shared>, start: i64, began: Instant, fps: f64, gain: Arc<AtomicU32> }

impl Player {
    pub fn start(p: Arc<Project>, seq: String, frame: i64, volume: f32) -> Self {
        let fps = p.settings.fps.fps();
        let s = Arc::new(Shared { queue: Mutex::new(VecDeque::new()), played: AtomicI64::new(0), stop: AtomicBool::new(false), silent: AtomicBool::new(false), peaks: Default::default(), next: Mutex::new(None) });
        let start = (frame as f64 * RATE as f64 / fps).round() as i64;
        let gain = Arc::new(AtomicU32::new(volume.to_bits()));
        let (s2, g2) = (s.clone(), gain.clone());
        std::thread::Builder::new().name("keo-audio".into()).spawn(move || run(s2, p, seq, start, g2)).ok();
        Self { s, start, began: Instant::now(), fps, gain }
    }
    /// Current timeline position in frames.
    pub fn position(&self) -> f64 {
        let n = if self.s.silent.load(Relaxed) { (self.began.elapsed().as_secs_f64() * RATE as f64) as i64 } else { self.s.played.load(Relaxed) };
        (self.start + n) as f64 * self.fps / RATE as f64
    }
    pub fn update(&self, p: Arc<Project>) { *self.s.next.lock() = Some(p); }
    pub fn set_volume(&self, v: f32) { self.gain.store(v.to_bits(), Relaxed); }
    pub fn peaks(&self) -> [f32; 2] { [f32::from_bits(self.s.peaks[0].load(Relaxed)), f32::from_bits(self.s.peaks[1].load(Relaxed))] }
}
impl Drop for Player { fn drop(&mut self) { self.s.stop.store(true, Relaxed); } }

fn open(s: &Arc<Shared>, gain: Arc<AtomicU32>) -> Option<cpal::Stream> {
    let dev = cpal::default_host().default_output_device()?;
    let want = dev.supported_output_configs().ok()?.find(|c| c.channels() >= 2 && c.sample_format() == cpal::SampleFormat::F32 && c.min_sample_rate().0 <= RATE && c.max_sample_rate().0 >= RATE).map(|c| c.with_sample_rate(cpal::SampleRate(RATE)));
    let cfg = match want { Some(c) => c, None => dev.default_output_config().ok().filter(|c| c.sample_format() == cpal::SampleFormat::F32)? };
    let ch = cfg.channels() as usize;
    let step = RATE as f64 / cfg.sample_rate().0 as f64;
    let s = s.clone();
    let mut frac = 0.0f64;
    let mut cur = [0f32; 2];
    let st = dev.build_output_stream(&cfg.config(), move |out: &mut [f32], _| {
        let mut q = s.queue.lock();
        let g = f32::from_bits(gain.load(Relaxed));
        let (mut n, mut pk) = (0i64, [0f32; 2]);
        for f in out.chunks_mut(ch) {
            frac += step;
            while frac >= 1.0 { frac -= 1.0; if q.len() >= 2 { cur = [q.pop_front().unwrap(), q.pop_front().unwrap()]; n += 1; } else { cur = [0.0; 2]; } }
            for (i, o) in f.iter_mut().enumerate() { *o = match i { 0 | 1 => cur[i] * g, _ => 0.0 }; if ch == 1 { *o = (cur[0] + cur[1]) * 0.5 * g; } }
            for i in 0..2 { pk[i] = pk[i].max(cur[i].abs()); }
        }
        s.played.fetch_add(n, Relaxed);
        for i in 0..2 { let old = f32::from_bits(s.peaks[i].load(Relaxed)); s.peaks[i].store(pk[i].max(old * 0.86).to_bits(), Relaxed); }
    }, |_| {}, None).ok()?;
    st.play().ok()?;
    Some(st)
}
fn run(s: Arc<Shared>, p: Arc<Project>, seq: String, start: i64, gain: Arc<AtomicU32>) {
    let mut m = Mixer::new(&p, &seq);
    let mut at = start;
    let fill = |m: &mut Mixer, at: &mut i64| { let b = m.mix(*at, 512); *at += 512; s.queue.lock().extend(b); };
    for _ in 0..8 { fill(&mut m, &mut at); }
    let stream = open(&s, gain);
    if stream.is_none() { s.silent.store(true, Relaxed); }
    while !s.stop.load(Relaxed) {
        if let Some(p) = s.next.lock().take() { m.update(&p, &seq); }
        if stream.is_some() && s.queue.lock().len() < 4800 * 2 { fill(&mut m, &mut at); } else { std::thread::sleep(Duration::from_millis(4)); }
    }
}
