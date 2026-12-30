//! Playback. The sound card is the clock, so picture follows sound and never drifts.
use crate::{mixer::Mixer, RATE};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use keo_timeline::Project;
use parking_lot::Mutex;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering::*};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Shared { queue: Mutex<VecDeque<f32>>, /// Samples handed over before the newest block, the size of that block and when it was taken.
    clock: Mutex<(i64, i64, Option<Instant>)>, /// Nothing is heard and time stands still until this is set.
    go: AtomicBool, /// The sound card is open and the first sounds are mixed.
    ready: AtomicBool, last: AtomicI64, stop: AtomicBool, silent: AtomicBool, peaks: [AtomicU32; 2], next: Mutex<Option<Arc<Project>>>, /// How loud each track is, block by block, with the sample each block starts at.
    tracks: Mutex<VecDeque<(i64, HashMap<String, [f32; 2]>)>> }
pub struct Player { s: Arc<Shared>, start: i64, began: Mutex<Option<Instant>>, fps: f64, gain: Arc<AtomicU32> }

impl Player {
    /// Start playing at once.
    pub fn start(p: Arc<Project>, seq: String, frame: i64, volume: f32) -> Self { let q = Self::hold(p, seq, frame, volume); q.go(); q }
    /// Get everything ready but wait for [`Player::go`], so the picture can be ready too.
    pub fn hold(p: Arc<Project>, seq: String, frame: i64, volume: f32) -> Self {
        let fps = p.settings.fps.fps();
        let s = Arc::new(Shared { queue: Mutex::new(VecDeque::new()), clock: Mutex::new((0, 0, None)), go: AtomicBool::new(false), ready: AtomicBool::new(false), last: AtomicI64::new(0), stop: AtomicBool::new(false), silent: AtomicBool::new(false), peaks: Default::default(), next: Mutex::new(None), tracks: Default::default() });
        let start = (frame as f64 * RATE as f64 / fps).round() as i64;
        let gain = Arc::new(AtomicU32::new(volume.to_bits()));
        let (s2, g2) = (s.clone(), gain.clone());
        if std::thread::Builder::new().name("keo-audio".into()).spawn(move || run(s2, p, seq, start, g2)).is_err() { s.silent.store(true, Relaxed); s.ready.store(true, Relaxed); }
        Self { s, start, began: Mutex::new(None), fps, gain }
    }
    pub fn go(&self) { self.began.lock().get_or_insert_with(Instant::now); self.s.go.store(true, Relaxed); }
    pub fn started(&self) -> bool { self.s.go.load(Relaxed) }
    pub fn ready(&self) -> bool { self.s.ready.load(Relaxed) }
    /// Current timeline position in frames. Never runs backwards.
    pub fn position(&self) -> f64 {
        let n = if !self.started() { 0 } else if self.s.silent.load(Relaxed) { (self.began.lock().map(|b| b.elapsed().as_secs_f64()).unwrap_or(0.0) * RATE as f64) as i64 } else {
            // The card takes sound in blocks; between two of them time goes on evenly.
            let (base, block, at) = *self.s.clock.lock();
            base + at.map(|t| (t.elapsed().as_secs_f64() * RATE as f64) as i64).unwrap_or(0).min(block)
        };
        let n = n.max(self.s.last.fetch_max(n, Relaxed));
        (self.start + n) as f64 * self.fps / RATE as f64
    }
    pub fn update(&self, p: Arc<Project>) { *self.s.next.lock() = Some(p); }
    pub fn set_volume(&self, v: f32) { self.gain.store(v.to_bits(), Relaxed); }
    /// How loud every track is at this moment.
    pub fn tracks(&self) -> HashMap<String, [f32; 2]> {
        let at = (self.position() / self.fps * RATE as f64) as i64;
        let mut q = self.s.tracks.lock();
        while q.len() > 1 && q[1].0 <= at { q.pop_front(); }
        q.iter().take(3).fold(HashMap::new(), |mut m, (_, l)| { for (k, v) in l { let o: &mut [f32; 2] = m.entry(k.clone()).or_default(); for i in 0..2 { o[i] = o[i].max(v[i]); } } m })
    }
    pub fn peaks(&self) -> [f32; 2] { [f32::from_bits(self.s.peaks[0].load(Relaxed)), f32::from_bits(self.s.peaks[1].load(Relaxed))] }
}
impl Drop for Player { fn drop(&mut self) { self.s.stop.store(true, Relaxed); } }

/// The first use of the sound card can take seconds while the system wakes it. Doing that early, without playing anything, keeps Play quick.
pub fn wake() { if let Some(d) = cpal::default_host().default_output_device() { if let Ok(c) = d.default_output_config() { if c.sample_format() == cpal::SampleFormat::F32 { drop(d.build_output_stream(&c.config(), |o: &mut [f32], _: &_| o.fill(0.0), |_| {}, None)); } } } }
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
        if !s.go.load(Relaxed) { out.fill(0.0); return; }
        let mut q = s.queue.lock();
        let g = f32::from_bits(gain.load(Relaxed));
        let (mut n, mut pk) = (0i64, [0f32; 2]);
        for f in out.chunks_mut(ch) {
            frac += step;
            while frac >= 1.0 { frac -= 1.0; if q.len() >= 2 { cur = [q.pop_front().unwrap(), q.pop_front().unwrap()]; n += 1; } else { cur = [0.0; 2]; } }
            for (i, o) in f.iter_mut().enumerate() { *o = match i { 0 | 1 => cur[i] * g, _ => 0.0 }; if ch == 1 { *o = (cur[0] + cur[1]) * 0.5 * g; } }
            for i in 0..2 { pk[i] = pk[i].max(cur[i].abs()); }
        }
        { let mut c = s.clock.lock(); *c = (c.0 + c.1, n, Some(Instant::now())); }
        for i in 0..2 { let old = f32::from_bits(s.peaks[i].load(Relaxed)); s.peaks[i].store(pk[i].max(old * 0.86).to_bits(), Relaxed); }
    }, |_| {}, None).ok()?;
    st.play().ok()?;
    Some(st)
}
fn run(s: Arc<Shared>, p: Arc<Project>, seq: String, start: i64, gain: Arc<AtomicU32>) {
    let t = Instant::now(); let say = |w: &str| if std::env::var_os("KEO_TRACE").is_some() { eprintln!("sound: {w} at {:?}", t.elapsed()); };
    let mut m = Mixer::new(&p, &seq);
    let mut at = start;
    let fill = |m: &mut Mixer, at: &mut i64| { let b = m.mix(*at, 512); { let mut t = s.tracks.lock(); t.push_back((*at, m.levels.clone())); while t.len() > 64 { t.pop_front(); } } *at += 512; s.queue.lock().extend(b); };
    m.wait(start, RATE as i64 * 2, Duration::ZERO, &|| true);
    say("mixer");
    let stream = open(&s, gain);
    say("card");
    if stream.is_none() { s.silent.store(true, Relaxed); }
    m.wait(start, RATE as i64 * 2, Duration::from_millis(1200), &|| s.stop.load(Relaxed));
    for _ in 0..8 { fill(&mut m, &mut at); }
    say("mixed");
    s.ready.store(true, Relaxed);
    while !s.stop.load(Relaxed) {
        if let Some(p) = s.next.lock().take() { m.update(&p, &seq); }
        if stream.is_some() && s.queue.lock().len() < 4800 * 2 { fill(&mut m, &mut at); } else { std::thread::sleep(Duration::from_millis(4)); }
    }
}
