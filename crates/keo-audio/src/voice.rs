//! Voice effects: what a sound comes through, echo and room. Each clip keeps its own state, so sound flows on between blocks.
use crate::{mixer::Biquad, RATE};
use keo_timeline::{AudioProps, Through};

const ECHO: usize = RATE as usize * 28 / 100;
/// Seconds a clip rings on after its end.
pub const RING: f64 = 2.5;
/// Prime-like lengths keep the echoes of the room from lining up.
const COMBS: [usize; 6] = [1422, 1491, 1557, 1617, 1277, 1356];
const PASSES: [usize; 2] = [556, 441];
pub struct Voice { band: [Biquad; 4], echo: Vec<[f32; 2]>, at: usize, combs: Vec<Vec<f32>>, soft: Vec<f32>, passes: Vec<Vec<f32>>, spot: usize }
impl Default for Voice {
    fn default() -> Self {
        let line = |n: usize| vec![0f32; n];
        Self { band: Default::default(), echo: vec![[0.0; 2]; ECHO], at: 0, combs: (0..12).map(|i| line(COMBS[i % 6] * RATE as usize / 48_000 + (i / 6) * 25)).collect(), soft: line(12), passes: (0..4).map(|i| line(PASSES[i % 2] * RATE as usize / 48_000 + (i / 2) * 25)).collect(), spot: 0 }
    }
}
pub fn active(a: &AudioProps) -> bool { a.through != Through::Clean || rings(a) }
pub fn rings(a: &AudioProps) -> bool { a.echo > 0.0 || a.reverb > 0.0 }
impl Voice {
    /// `pos` is the first sample of the block in the whole mix, so the robot hums evenly.
    pub fn run(&mut self, a: &AudioProps, pos: i64, buf: &mut [f32]) {
        use Through::*;
        let (low, high, drive, gain) = match a.through { Telephone => (380.0, 3000.0, 2.2, 0.8), Radio => (260.0, 4600.0, 3.0, 0.62), Megaphone => (550.0, 3600.0, 7.0, 0.5), Robot => (90.0, 6000.0, 1.5, 1.0), Underwater => (40.0, 520.0, 1.0, 1.5), Clean => (0.0, 0.0, 1.0, 1.0) };
        if a.through != Clean {
            for (i, b) in self.band.iter_mut().enumerate() { b.set(if i < 2 { 3 } else { 4 }, if i < 2 { low } else { high }, 0.0); }
            for (i, x) in buf.iter_mut().enumerate() {
                let mut v = *x;
                if a.through == Robot { let t = (pos + i as i64 / 2) as f64 / RATE as f64; let p = std::f64::consts::TAU * t; v = v * 0.35 + v * ((p * 62.0).sin() as f32) * 1.5; }
                for b in &mut self.band { v = b.run(v, i & 1); }
                if a.through == Underwater { let t = (pos + i as i64 / 2) as f64 / RATE as f64; v *= 0.8 + 0.2 * (t * 9.0).sin() as f32; }
                *x = (v * drive).tanh() * gain;
            }
        }
        if a.echo > 0.0 {
            let (wet, back) = (a.echo as f32 * 0.75, 0.25 + a.echo as f32 * 0.4);
            for f in buf.chunks_exact_mut(2) { let old = self.echo[self.at]; self.echo[self.at] = [f[0] + old[0] * back, f[1] + old[1] * back]; f[0] += old[0] * wet; f[1] += old[1] * wet; self.at = (self.at + 1) % ECHO; }
        }
        if a.reverb > 0.0 {
            let k = a.reverb as f32;
            let (back, wet) = (0.7 + 0.24 * k, k * 0.5);
            for f in buf.chunks_exact_mut(2) {
                let dry = (f[0] + f[1]) * 0.12;
                for ch in 0..2 {
                    let mut s = 0.0;
                    for i in ch * 6..ch * 6 + 6 { let l = &mut self.combs[i]; let j = self.spot % l.len(); let y = l[j]; self.soft[i] = y * 0.7 + self.soft[i] * 0.3; l[j] = dry + self.soft[i] * back; s += y; }
                    for i in ch * 2..ch * 2 + 2 { let l = &mut self.passes[i]; let j = self.spot % l.len(); let y = l[j]; let v = y - s * 0.5; l[j] = s + y * 0.5; s = v; }
                    f[ch] = f[ch] * (1.0 - wet * 0.35) + s * wet;
                }
                self.spot = self.spot.wrapping_add(1);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn tone(hz: f64) -> Vec<f32> { (0..48_000).flat_map(|i| { let v = (i as f64 / RATE as f64 * hz * std::f64::consts::TAU).sin() as f32 * 0.5; [v, v] }).collect() }
    fn loud(b: &[f32]) -> f32 { (b.iter().map(|x| x * x).sum::<f32>() / b.len() as f32).sqrt() }
    #[test]
    fn a_telephone_drops_the_deep_sounds() {
        let a = AudioProps { through: Through::Telephone, ..Default::default() };
        let (mut deep, mut mid) = (tone(80.0), tone(1000.0));
        Voice::default().run(&a, 0, &mut deep); Voice::default().run(&a, 0, &mut mid);
        assert!(loud(&deep) < loud(&mid) * 0.2, "{} {}", loud(&deep), loud(&mid));
    }
    #[test]
    fn echo_and_room_ring_on_and_die_away() {
        for a in [AudioProps { echo: 0.6, ..Default::default() }, AudioProps { reverb: 1.0, ..Default::default() }] {
            let mut v = Voice::default();
            let mut b = tone(440.0); v.run(&a, 0, &mut b);
            assert!(b.iter().all(|x| x.is_finite() && x.abs() < 3.0));
            let mut q = vec![0f32; 48_000]; v.run(&a, 48_000, &mut q);
            assert!(loud(&q) > 0.01, "nothing rings on");
            for _ in 0..12 { q.iter_mut().for_each(|x| *x = 0.0); v.run(&a, 0, &mut q); }
            assert!(loud(&q) < 0.01, "it never ends: {}", loud(&q));
        }
    }
}
