//! Mixes any range of a sequence. Playback and export use the same code, so they sound identical.
use crate::{pcm::*, voice::{self, Voice}, RATE};
use keo_core::{Id, Result};
use keo_timeline::*;
use std::collections::HashMap;
use std::sync::Arc;

/// One clip placed in absolute time, after nested sequences are flattened.
struct Item { clip: Clip, variant: Variant, offset: i64, clip_from: i64, clip_to: i64, track_db: f64, /// The track in the open sequence it belongs to, and where that sits between left and right.
    track: Id, pan: f64, ducking: f64, voice: bool, /// Frames this clip keeps sounding under the next clip's transition.
    tail: i64, /// Frames of crossfade from the previous clip.
    head: i64 }
#[derive(Clone, Copy, Default)]
pub(crate) struct Biquad { b: [f32; 3], a: [f32; 2], z: [[f32; 2]; 2] }
impl Biquad {
    pub(crate) fn set(&mut self, kind: u8, f: f64, db: f64) {
        let a = 10f64.powf(db / 40.0);
        let w = 2.0 * std::f64::consts::PI * f / RATE as f64;
        let (s, c) = w.sin_cos();
        let al = s / 2.0 * std::f64::consts::SQRT_2;
        let q = 2.0 * a.sqrt() * al;
        let (b0, b1, b2, a0, a1, a2) = match kind {
            0 => (a * ((a + 1.0) - (a - 1.0) * c + q), 2.0 * a * ((a - 1.0) - (a + 1.0) * c), a * ((a + 1.0) - (a - 1.0) * c - q), (a + 1.0) + (a - 1.0) * c + q, -2.0 * ((a - 1.0) + (a + 1.0) * c), (a + 1.0) + (a - 1.0) * c - q),
            2 => (a * ((a + 1.0) + (a - 1.0) * c + q), -2.0 * a * ((a - 1.0) + (a + 1.0) * c), a * ((a + 1.0) + (a - 1.0) * c - q), (a + 1.0) - (a - 1.0) * c + q, 2.0 * ((a - 1.0) - (a + 1.0) * c), (a + 1.0) - (a - 1.0) * c - q),
            // Lets through what is above, or below, a pitch.
            3 => ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al),
            4 => ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al),
            _ => { let al = s / 1.6; (1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a) }
        };
        self.b = [(b0 / a0) as f32, (b1 / a0) as f32, (b2 / a0) as f32];
        self.a = [(a1 / a0) as f32, (a2 / a0) as f32];
    }
    #[inline]
    pub(crate) fn run(&mut self, x: f32, ch: usize) -> f32 {
        let z = &mut self.z[ch];
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

pub struct Mixer { items: Vec<Item>, fps: f64, eq: HashMap<String, [Biquad; 3]>, voices: HashMap<String, Voice>, grains: HashMap<String, Grain>, duck: f32, expect: i64, /// How loud each track was in the last block, left and right.
    pub levels: HashMap<Id, [f32; 2]> }
fn db(v: f64) -> f32 { if v <= -60.0 { 0.0 } else { 10f64.powf(v / 20.0) as f32 } }

impl Mixer {
    pub fn new(p: &Project, seq: &str) -> Self {
        let mut items = vec![];
        if let Some(s) = p.sequence(seq) { collect(p, s, 0, (0, i64::MAX), 0.0, 0.0, None, 0, &mut items); }
        Self { items, fps: p.settings.fps.fps(), eq: HashMap::new(), voices: HashMap::new(), grains: HashMap::new(), duck: 1.0, expect: -1, levels: HashMap::new() }
    }
    /// Current ducking gain, 1 when music is at full level.
    pub fn duck_gain(&self) -> f32 { self.duck }
    /// Swap in an edited project while playing, keeping filter state.
    pub fn update(&mut self, p: &Project, seq: &str) { let n = Self::new(p, seq); self.items = n.items; self.fps = n.fps; }
    /// Decode everything this mix needs. Used before export.
    pub fn prepare(&self) -> Result<()> { for i in &self.items { store().wait(&i.variant)?; } Ok(()) }

    fn needed(&self, pos: i64, n: i64) -> impl Iterator<Item = &Item> {
        let spf = RATE as f64 / self.fps;
        self.items.iter().filter(move |i| ((i.clip_to + i.offset + i.tail) as f64 * spf) as i64 > pos && (((i.clip_from + i.offset) as f64 * spf) as i64) < pos + n)
    }
    /// Start reading the sounds of the next `n` samples, and wait for them a little while.
    pub fn wait(&self, pos: i64, n: i64, most: std::time::Duration, stop: &dyn Fn() -> bool) {
        let t = std::time::Instant::now();
        loop {
            let missing = self.needed(pos, n).filter(|i| store().get(&i.variant).is_none() && !store().failed(&i.variant)).count();
            if missing == 0 || stop() || t.elapsed() >= most { return; }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    /// Every sound in the mix, nearest to `pos` first.
    pub fn sounds(&self, pos: i64) -> Vec<Variant> {
        let spf = RATE as f64 / self.fps;
        let mut l: Vec<(i64, &Variant)> = self.items.iter().map(|i| { let (a, b) = (((i.clip_from + i.offset) as f64 * spf) as i64, ((i.clip_to + i.offset) as f64 * spf) as i64); (if a <= pos && b > pos { 0 } else if a > pos { a - pos } else { (pos - b) * 4 }, &i.variant) }).collect();
        l.sort_by_key(|x| x.0);
        let mut seen = std::collections::HashSet::new();
        l.into_iter().filter(|x| seen.insert(x.1)).map(|x| x.1.clone()).collect()
    }

    /// Interleaved stereo for `n` samples starting at sample `pos`.
    pub fn mix(&mut self, pos: i64, n: usize) -> Vec<f32> {
        if pos != self.expect { self.voices.clear(); self.grains.clear(); for q in self.eq.values_mut() { for b in q { b.z = Default::default(); } } }
        self.expect = pos + n as i64;
        let (mut main, mut under) = (vec![0f32; n * 2], vec![0f32; n * 2]);
        let mut voice = 0f32;
        let any_voice = self.items.iter().any(|i| i.voice && i.ducking == 0.0);
        let any_duck = self.items.iter().any(|i| i.ducking > 0.0);
        let mut depth: f64 = 0.0;
        let spf = RATE as f64 / self.fps;
        let mut buf = vec![0f32; n * 2];
        self.levels.clear();
        for it in &self.items {
            let (a, b) = (((it.clip_from + it.offset) as f64 * spf) as i64, ((it.clip_to + it.offset + it.tail) as f64 * spf) as i64);
            // Echo and room go on for a while after the clip.
            let ring = if voice::rings(&it.clip.audio) { (voice::RING * RATE as f64) as i64 } else { 0 };
            if b + ring <= pos || a >= pos + n as i64 { continue; }
            let Some(pcm) = store().get(&it.variant) else { continue };
            buf.iter_mut().for_each(|x| *x = 0.0);
            render(it, &pcm, pos, &mut buf, self.fps, (a, b), self.grains.entry(it.clip.id.clone()).or_default());
            let c = &it.clip.audio;
            if c.eq_low != 0.0 || c.eq_mid != 0.0 || c.eq_high != 0.0 {
                let q = self.eq.entry(it.clip.id.clone()).or_default();
                q[0].set(0, 120.0, c.eq_low); q[1].set(1, 1000.0, c.eq_mid); q[2].set(2, 8000.0, c.eq_high);
                for (i, x) in buf.iter_mut().enumerate() { for b in q.iter_mut() { *x = b.run(*x, i & 1); } }
            }
            if voice::active(c) { self.voices.entry(it.clip.id.clone()).or_default().run(c, pos, &mut buf); }
            if it.ducking > 0.0 { depth = depth.max(it.ducking); }
            else if any_duck && (it.voice || !any_voice) { voice += buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32; }
            let to = if it.ducking > 0.0 { &mut under } else { &mut main };
            for (o, x) in to.iter_mut().zip(&buf) { *o += x; }
            let l = self.levels.entry(it.track.clone()).or_default();
            for (i, x) in buf.iter().enumerate() { l[i & 1] = l[i & 1].max(x.abs()); }
        }
        // Music drops quickly when speech starts and returns gently.
        let goal = if voice.sqrt() > 0.012 { db(-depth) } else { 1.0 };
        let secs = n as f32 / RATE as f32;
        let k = 1.0 - (-secs / if goal < self.duck { 0.06 } else { 0.45 }).exp();
        let next = self.duck + (goal - self.duck) * k;
        for i in 0..n {
            let g = self.duck + (next - self.duck) * i as f32 / n as f32;
            for ch in 0..2 { main[i * 2 + ch] = limit(main[i * 2 + ch] + under[i * 2 + ch] * g); }
        }
        self.duck = next;
        main
    }
}
/// Transparent below -1.5 dB, then rounds off instead of clipping.
#[inline]
fn limit(x: f32) -> f32 { let a = x.abs(); if a <= 0.84 { x } else { x.signum() * (0.84 + 0.159 * ((a - 0.84) / 0.159).tanh()) } }

#[allow(clippy::too_many_arguments)]
fn collect(p: &Project, s: &Sequence, offset: i64, window: (i64, i64), gain: f64, ducking: f64, outer: Option<(&str, f64)>, depth: u32, out: &mut Vec<Item>) {
    if depth > 8 { return; }
    let solo = s.tracks.iter().any(|t| t.solo);
    for t in &s.tracks {
        if t.muted || (solo && !t.solo) { continue; }
        for (i, c) in t.clips.iter().enumerate() {
            if !c.enabled || c.audio.muted { continue; }
            let duck = ducking.max(t.ducking_db);
            // Sound inside a nested clip belongs to the track the nested clip is on.
            let (track, pan) = outer.map(|(id, v)| (id, v + t.pan)).unwrap_or((t.id.as_str(), t.pan));
            match &c.source {
                ClipSource::Sequence { sequence_id } => if let Some(inner) = p.sequence(sequence_id) {
                    let at = offset + c.start - c.source_in;
                    let w = ((offset + c.start).max(window.0), (offset + c.end()).min(window.1));
                    collect(p, inner, at, w, gain + t.volume_db + c.audio.volume_db.value, duck, Some((track, pan)), depth + 1, out);
                },
                ClipSource::Media { media_id } => {
                    let Some(m) = p.media(media_id).filter(|m| m.has_audio || m.kind == MediaKind::Audio) else { continue };
                    if m.offline { continue; }
                    let from = (c.start).max(window.0 - offset);
                    let to = (c.end()).min(window.1.saturating_sub(offset));
                    if to <= from { continue; }
                    let next = t.clips.get(i + 1).filter(|n| n.start == c.end()).and_then(|n| n.transition_in.as_ref()).map(|t| t.duration).unwrap_or(0);
                    let head = if i > 0 && t.clips[i - 1].end() == c.start { c.transition_in.as_ref().map(|t| t.duration).unwrap_or(0) } else { 0 };
                    let mut clip = c.clone();
                    clip.effects.clear(); clip.tracking.clear();
                    out.push(Item { variant: Variant { path: m.path.clone(), noise_reduction: (c.audio.noise_reduction * 100.0).round() as u8, voice_isolation: c.audio.voice_isolation, background: c.audio.background_only }, clip, offset, clip_from: from, clip_to: to, track: track.into(), pan, track_db: gain + t.volume_db, ducking: duck, voice: c.audio.is_voice, tail: next, head });
                }
                _ => {}
            }
        }
    }
}

/// The two overlapping pieces that are playing: their number, and where each one starts in the source.
#[derive(Clone, Copy)]
struct Grain { k: i64, old: f64, new: f64 }
impl Default for Grain { fn default() -> Self { Self { k: i64::MIN, old: 0.0, new: 0.0 } } }
const HOP: f64 = 1200.0;
/// Moves the start of a piece a little so its waves run on from the piece before it. Without this, voices sound rough.
fn align(pcm: &Pcm, want: f64, go_on: f64, step: f64) -> f64 {
    const N: usize = 90;
    let mono = |at: f64| { let v = pcm.at(at.round() as i64); v[0] + v[1] };
    let old: [f32; N] = std::array::from_fn(|i| mono(go_on + i as f64 * 8.0 * step));
    if old.iter().all(|v| v.abs() < 1e-4) { return want; }
    let score = |d: f64| { let (mut s, mut e) = (0f32, 1e-6f32); for (i, o) in old.iter().enumerate() { let v = mono(want + d + i as f64 * 8.0 * step); s += v * o; e += v * v; } s / e.sqrt() };
    let mut best = (0.0, score(0.0));
    for i in -50..=50 { let d = i as f64 * 8.0; let s = score(d); if s > best.1 { best = (d, s); } }
    for i in -7..=7 { let d = best.0 + i as f64; let s = score(d); if s > best.1 { best = (d, s); } }
    want + best.0
}
fn render(it: &Item, pcm: &Pcm, pos: i64, buf: &mut [f32], fps: f64, (a, b): (i64, i64), grain: &mut Grain) {
    let c = &it.clip;
    let spf = RATE as f64 / fps;
    let start = (it.offset + c.start) as f64 * spf;
    let n = buf.len() / 2;
    let normal = !c.speed.animated() && (c.speed.value - 1.0).abs() < 1e-6 && !c.reverse;
    let src0 = c.source_in as f64 * spf;
    // Source sample for a time given in samples since the clip started.
    let map = |s: f64| time::source_pos(c, s / spf) * spf;
    let pitch = (c.audio.pitch / 12.0).exp2();
    let shifted = c.audio.pitch != 0.0;
    let (mut g0, mut g1, mut pan) = (0f32, 0f32, 0f32);
    let gain_at = |s: f64| -> f32 {
        let f = s / spf;
        let mut g = db(c.audio.volume_db.at(f) + it.track_db) as f64;
        let len = c.duration as f64;
        let curve = |x: f64| (x.clamp(0.0, 1.0) * std::f64::consts::FRAC_PI_2).sin();
        if c.audio.fade_in > 0 { g *= curve(f / c.audio.fade_in as f64); }
        if c.audio.fade_out > 0 { g *= curve((len - f) / c.audio.fade_out as f64); }
        if it.head > 0 { g *= curve(f / it.head as f64); }
        if f > len { g *= if it.tail > 0 { curve(1.0 - (f - len) / it.tail as f64) } else { 0.0 }; }
        g as f32
    };
    for i in 0..n {
        let t = pos + i as i64;
        let rel = t as f64 - start;
        if i % 64 == 0 { g0 = gain_at(rel); g1 = gain_at(rel + 64.0); pan = (c.audio.pan.at(rel / spf) + it.pan).clamp(-1.0, 1.0) as f32; }
        if t < a || t >= b { continue; }
        let s = if normal && !shifted { pcm.at((src0 + rel).round() as i64) }
        else if c.preserve_pitch || shifted {
            // Overlapping grains keep the pitch while the read position moves at the clip's speed.
            let k = (rel / HOP).floor() as i64;
            let dir = if c.reverse { -pitch } else { pitch };
            if grain.k != k {
                let old = if grain.k == k - 1 { grain.new } else { map(((k - 1) as f64 * HOP).max(0.0)) };
                *grain = Grain { k, old, new: align(pcm, map(k as f64 * HOP), old + dir * HOP, dir) };
            }
            let x = rel - k as f64 * HOP;
            let w = (0.5 - 0.5 * (std::f64::consts::PI * x / HOP).cos()) as f32;
            let (p, q) = (pcm.lerp(grain.old + dir * (x + HOP)), pcm.lerp(grain.new + dir * x));
            [p[0] * (1.0 - w) + q[0] * w, p[1] * (1.0 - w) + q[1] * w]
        } else { pcm.lerp(map(rel)) };
        let s = match c.audio.channels { Channels::Stereo => s, Channels::Left => [s[0]; 2], Channels::Right => [s[1]; 2], Channels::Both => [(s[0] + s[1]) * 0.5; 2], Channels::Swap => [s[1], s[0]] };
        let g = g0 + (g1 - g0) * (i % 64) as f32 / 64.0;
        buf[i * 2] = s[0] * g * (1.0 - pan.max(0.0));
        buf[i * 2 + 1] = s[1] * g * (1.0 + pan.min(0.0));
    }
}

/// Mix a whole range into a 16-bit WAV file.
pub fn write_wav(p: &Arc<Project>, seq: &str, from: i64, to: i64, out: &std::path::Path, stop: &dyn Fn() -> bool) -> Result<()> {
    use std::io::Write;
    let mut m = Mixer::new(p, seq);
    m.prepare()?;
    let spf = RATE as f64 / p.settings.fps.fps();
    let (a, b) = ((from as f64 * spf).round() as i64, (to as f64 * spf).round() as i64);
    let mut w = std::io::BufWriter::new(std::fs::File::create(out)?);
    w.write_all(&wav_header((b - a) as u32))?;
    let mut at = a;
    while at < b {
        if stop() { return Err(keo_core::KeoError::Cancelled); }
        let n = (b - at).min(1024) as usize;
        for x in m.mix(at, n) { w.write_all(&((x * 32767.0) as i16).to_le_bytes())?; }
        at += n as i64;
    }
    w.flush()?;
    Ok(())
}
pub fn wav_header(frames: u32) -> Vec<u8> {
    let n = frames.saturating_mul(4);
    let mut h = Vec::with_capacity(44);
    h.extend(b"RIFF"); h.extend(n.saturating_add(36).to_le_bytes()); h.extend(b"WAVEfmt "); h.extend(16u32.to_le_bytes());
    h.extend(1u16.to_le_bytes()); h.extend(2u16.to_le_bytes()); h.extend(RATE.to_le_bytes()); h.extend((RATE * 4).to_le_bytes()); h.extend(4u16.to_le_bytes()); h.extend(16u16.to_le_bytes());
    h.extend(b"data"); h.extend(n.to_le_bytes());
    h
}
