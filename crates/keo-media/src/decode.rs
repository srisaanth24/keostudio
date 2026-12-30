//! Frame-accurate decoding. Each clip being shown keeps an FFmpeg process running ahead in the background.
use crate::{ffmpeg, input};
use keo_core::{machine, KeoError, Result};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::collections::HashMap;
use std::io::Read;
use std::process::{Child, Stdio};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::Arc;

#[derive(Debug)]
pub struct Frame { pub w: u32, pub h: u32, pub data: Vec<u8> }

#[derive(Debug, Clone, PartialEq)]
pub struct Source { pub path: String, /// Frames per second; zero for stills.
    pub fps: f64, pub duration: f64, pub width: u32, pub height: u32, /// Numbered pictures: pattern, first number and count.
    pub seq: Option<(String, u32, u32)> }
impl Source {
    /// Add this source as FFmpeg's input, starting `skip` pictures in for a sequence.
    pub fn open(&self, c: &mut std::process::Command, skip: u32) {
        match &self.seq {
            Some((p, first, _)) => { c.args(["-f", "image2", "-framerate", &format!("{:.6}", self.fps), "-start_number", &(first + skip).to_string()]).arg("-i").arg(input(p)); }
            None => { c.arg("-i").arg(input(&self.path)); }
        }
    }
    /// Cache key that changes when the file changes.
    pub fn key(&self) -> String { let k = crate::probe::fingerprint(&self.path); match &self.seq { Some((_, a, n)) => format!("{k}s{a}_{n}"), None => k } }
    pub fn last_frame(&self) -> i64 { ((self.duration * self.fps).round() as i64 - 1).max(0) }
}

/// Sequential reader starting at an exact frame.
pub struct Reader { child: Option<Child>, rx: Receiver<Frame>, /// Index of the next frame to arrive.
    pub next: i64, start: i64, /// How to open the same file again without the graphics card.
    plain: Option<(Source, u32, u32, String, usize)> }
/// Times the graphics card could not decode something the processor could.
static HW_BAD: AtomicU32 = AtomicU32::new(0);
/// Let the graphics card decode large video. Small video starts faster without it.
fn hardware(s: &Source) -> Option<&'static str> {
    let big = s.width as u64 * s.height as u64;
    if s.fps <= 0.0 || HW_BAD.load(Relaxed) >= 2 { return None; }
    if cfg!(target_os = "macos") { (big > 1920 * 1200).then_some("videotoolbox") } else if cfg!(windows) { (big > if machine::cores() <= 4 { 1280 * 720 } else { 1920 * 1200 }).then_some("d3d11va") } else { None }
}
impl Reader {
    pub fn open(s: &Source, start: i64, w: u32, h: u32, pix: &str, ahead: usize) -> Result<Self> { Self::with(s, start, w, h, pix, ahead, hardware(s)) }
    fn with(s: &Source, start: i64, w: u32, h: u32, pix: &str, ahead: usize, hw: Option<&str>) -> Result<Self> {
        let bpp = match pix { "gray" => 1, "rgb24" => 3, _ => 4 };
        let still = s.fps <= 0.0;
        let mut c = ffmpeg();
        if !still {
            if let Some(h) = hw { c.args(["-hwaccel", h]); }
            // Every decoding thread holds pictures of its own, so small computers use fewer.
            let n = machine::pick(machine::cores().clamp(2, 4), machine::cores().min(8), 0);
            if n > 0 { c.args(["-threads", &n.to_string()]); }
            // Half a frame early, so rounding can never skip the wanted frame.
            if start > 0 && s.seq.is_none() { c.args(["-ss", &format!("{:.6}", (start as f64 - 0.5) / s.fps)]); }
        }
        s.open(&mut c, start.max(0) as u32);
        c.args(["-map", "0:v:0", "-an", "-sn", "-dn"]);
        let scale = format!("scale={w}:{h}:flags=bilinear:out_range=pc,format={pix}");
        if still { c.args(["-frames:v", "1", "-vf", &scale]); } else { c.args(["-vf", &format!("setpts=PTS-STARTPTS,fps={:.6}:round=near,{scale}", s.fps)]); }
        c.args(["-f", "rawvideo", "-"]);
        let mut child = c.stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| KeoError::Media(format!("Could not start FFmpeg: {e}")))?;
        let mut out = child.stdout.take().unwrap();
        let (tx, rx) = sync_channel(ahead.max(1));
        let size = (w * h) as usize * bpp;
        std::thread::spawn(move || loop {
            let mut data = vec![0u8; size];
            if out.read_exact(&mut data).is_err() || tx.send(Frame { w, h, data }).is_err() { return; }
        });
        Ok(Self { child: Some(child), rx, next: start, start, plain: hw.map(|_| (s.clone(), w, h, pix.to_string(), ahead)) })
    }
}
impl Iterator for Reader {
    type Item = (i64, Frame);
    fn next(&mut self) -> Option<Self::Item> {
        let f = match self.rx.recv() {
            Ok(f) => f,
            Err(_) => {
                // Nothing at all came from the graphics card: an old driver, or a kind of video it does not know.
                if self.next != self.start { return None; }
                let (s, w, h, pix, ahead) = self.plain.take()?;
                *self = Self::with(&s, self.start, w, h, &pix, ahead, None).ok()?;
                let f = self.rx.recv().ok()?;
                HW_BAD.fetch_add(1, Relaxed);
                f
            }
        };
        self.next += 1;
        Some((self.next - 1, f))
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        let Some(mut c) = self.child.take() else { return };
        let _ = c.kill();
        if matches!(c.try_wait(), Ok(Some(_))) { return; }
        // On a busy computer the program can take a moment to go; nothing waits for it.
        let _ = std::thread::Builder::new().name("keo-close".into()).spawn(move || { let _ = c.wait(); });
    }
}

type Key = (String, u32, u32, i64);
/// A decoder that is being started by another thread, because starting a program can take longer than a frame lasts.
type Opening = std::thread::JoinHandle<Result<Reader>>;
struct Lane { reader: Option<Reader>, /// The frame it starts at, and the thread starting it.
    opening: Option<(i64, Opening)>, src: Source, w: u32, h: u32, last: i64, used: u64, /// Real last frame once the end was reached.
    end: Option<i64> }

/// Frame cache plus one running decoder per clip.
pub struct FramePool { lanes: HashMap<String, Lane>, cache: HashMap<Key, (Arc<Frame>, u64)>, bytes: usize, limit: usize, max_lanes: usize, tick: u64 }
impl FramePool {
    pub fn new(limit_mb: usize, max_lanes: usize) -> Self { Self { lanes: HashMap::new(), cache: HashMap::new(), bytes: 0, limit: limit_mb << 20, max_lanes, tick: 0 } }
    fn put(&mut self, k: Key, f: Frame) -> Arc<Frame> {
        let f = Arc::new(f);
        self.bytes += f.data.len();
        self.tick += 1;
        if let Some((old, _)) = self.cache.insert(k, (f.clone(), self.tick)) { self.bytes -= old.data.len(); }
        let limit = if keo_core::machine::tight() { (self.limit / 3).max(64 << 20).min(self.limit) } else { self.limit };
        if self.bytes > limit {
            let mut by_age: Vec<(u64, Key, usize)> = self.cache.iter().map(|(k, (f, t))| (*t, k.clone(), f.data.len())).collect();
            by_age.sort_by_key(|x| x.0);
            for (_, k, n) in by_age { if self.bytes <= limit * 3 / 4 { break; } self.cache.remove(&k); self.bytes -= n; }
        }
        f
    }
    /// Frame `idx` of `src`, scaled to w x h. Requests past the end return the last frame.
    pub fn get(&mut self, lane_id: &str, src: &Source, idx: i64, w: u32, h: u32) -> Result<Arc<Frame>> {
        self.tick += 1;
        let tick = self.tick;
        let still = src.fps <= 0.0;
        let mut idx = if still { 0 } else { idx.max(0) };
        if let Some(e) = self.lanes.get(lane_id).filter(|l| l.src == *src).and_then(|l| l.end) { idx = idx.min(e); }
        let key = |i: i64| (src.path.clone(), w, h, i);
        if let Some((f, t)) = self.cache.get_mut(&key(idx)) { *t = tick; let f = f.clone(); if let Some(l) = self.lanes.get_mut(lane_id) { l.last = idx; l.used = tick; } return Ok(f); }

        let mut lane = self.lanes.remove(lane_id).filter(|l| l.src == *src && l.w == w && l.h == h).unwrap_or_else(|| Lane { reader: None, opening: None, src: src.clone(), w, h, last: -1, used: tick, end: None });
        if let Some((_, o)) = lane.opening.take() { lane.reader = o.join().ok().and_then(Result::ok); }
        if let Some(r) = &lane.reader { if idx < r.next || idx > r.next + 40 { lane.reader = None; } }
        if lane.reader.is_none() {
            // Moving backwards: decode a run ending here so the next steps back come from the cache.
            let back = if lane.last > idx && lane.last - idx < 24 { 16 } else { 0 };
            lane.reader = Some(Reader::open(src, (idx - back).max(0), w, h, "rgba", 3)?);
        }
        let mut got = None;
        let mut tail = None;
        while got.is_none() {
            match lane.reader.as_mut().unwrap().next() {
                Some((i, f)) => { let a = self.put(key(i), f); if i == idx { got = Some(a); } else { tail = Some((i, a)); } }
                None => {
                    let start = lane.reader.as_ref().unwrap().next;
                    lane.reader = None;
                    if let Some((i, f)) = tail { lane.end = Some(i); got = Some(f); break; }
                    if start == 0 { return Err(KeoError::Media(format!("Could not decode {}", src.path))); }
                    // Asked for something past the end: find the true last frame.
                    if let Some((f, _)) = self.cache.get(&key(start - 1)) { lane.end = Some(start - 1); got = Some(f.clone()); break; }
                    let from = (start.min(src.last_frame() + 1) - 30).max(0);
                    if from >= start { return Err(KeoError::Media(format!("Could not decode {}", src.path))); }
                    lane.reader = Some(Reader::open(src, if start - from < 5 { 0 } else { from }, w, h, "rgba", 3)?);
                }
            }
        }
        lane.last = idx; lane.used = tick;
        if still { lane.reader = None; }
        self.lanes.insert(lane_id.to_string(), lane);
        // Decoders used longest ago are closed first; ones just started for a coming clip count as recent.
        while self.running() > self.max_lanes + 3 || self.lanes.values().filter(|l| l.reader.is_some()).count() > self.max_lanes {
            let Some(old) = self.lanes.iter().filter(|(_, l)| l.reader.is_some()).min_by_key(|(_, l)| l.used).map(|(k, _)| k.clone()) else { break };
            self.lanes.get_mut(&old).unwrap().reader = None;
        }
        Ok(got.unwrap())
    }
    /// True when this frame is still in memory.
    pub fn has(&self, src: &Source, idx: i64, w: u32, h: u32) -> bool { self.cache.contains_key(&(src.path.clone(), w, h, if src.fps <= 0.0 { 0 } else { idx.max(0) })) }
    /// Start decoding before a picture is needed, so playback does not stall at cuts. Never waits.
    pub fn prime(&mut self, lane_id: &str, src: &Source, idx: i64, w: u32, h: u32) {
        let still = src.fps <= 0.0;
        // Frames that are still in memory do not need a decoder; it starts where they end.
        let (mut at, first) = (if still { 0 } else { idx.max(0) }, if still { 0 } else { idx.max(0) });
        while self.cache.contains_key(&(src.path.clone(), w, h, at)) { at += 1; if still || at - first > 90 { return; } }
        if !still && at > src.last_frame() { return; }
        let ready = self.lanes.get(lane_id).is_some_and(|l| l.src == *src && l.w == w && l.h == h && (l.opening.as_ref().is_some_and(|o| o.0 <= at && at - o.0 < 40) || l.reader.as_ref().is_some_and(|r| r.next <= at && at - r.next < 40)));
        if ready || self.running() >= self.max_lanes + 3 { return; }
        let s = src.clone();
        let t = std::thread::Builder::new().name("keo-open".into()).spawn(move || Reader::open(&s, at, w, h, "rgba", 3));
        if let Ok(t) = t { self.tick += 1; self.lanes.insert(lane_id.into(), Lane { reader: None, opening: Some((at, t)), src: src.clone(), w, h, last: first - 1, used: self.tick, end: None }); }
    }
    fn running(&self) -> usize { self.lanes.values().filter(|l| l.reader.is_some() || l.opening.is_some()).count() }
    pub fn clear(&mut self) { self.lanes.clear(); self.cache.clear(); self.bytes = 0; }
    pub fn stop(&mut self) { for l in self.lanes.values_mut() { l.reader = None; l.opening = None; } self.lanes.retain(|_, l| l.end.is_some()); }
}
