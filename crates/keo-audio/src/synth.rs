//! KEO's own sound library, synthesised on this computer: royalty-free music beds and sound effects.
use crate::{mixer::wav_header, RATE};
use keo_core::{data_dir, KeoError, Result};
use serde::Serialize;
use std::f64::consts::TAU;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize)]
pub struct Sound { pub id: &'static str, pub name: &'static str, pub category: &'static str, pub seconds: f64, pub bpm: f64 }
const fn s(id: &'static str, name: &'static str, category: &'static str, seconds: f64, bpm: f64) -> Sound { Sound { id, name, category, seconds, bpm } }
pub const SOUNDS: &[Sound] = &[
    s("music_cinematic", "Cinematic Rise", "music", 64.0, 90.0), s("music_piano", "Emotional Piano", "music", 64.0, 72.0), s("music_epic", "Epic Trailer", "music", 64.0, 120.0), s("music_ambient", "Ambient Atmosphere", "music", 64.0, 60.0),
    s("music_upbeat", "Upbeat Day", "music", 60.0, 120.0), s("music_lofi", "Lo-fi Evening", "music", 64.0, 80.0), s("music_synthwave", "Night Drive", "music", 64.0, 105.0), s("music_tension", "Tension Build", "music", 48.0, 100.0), s("music_trap", "Hard Cut", "music", 56.0, 140.0), s("music_corporate", "Clear Path", "music", 60.0, 112.0),
    s("whoosh", "Whoosh", "sfx", 0.8, 0.0), s("whoosh_deep", "Deep Whoosh", "sfx", 1.3, 0.0), s("impact", "Impact", "sfx", 2.2, 0.0), s("boom", "Sub Boom", "sfx", 3.0, 0.0), s("riser", "Riser", "sfx", 3.0, 0.0), s("reverse_hit", "Reverse Swell", "sfx", 1.6, 0.0),
    s("click", "Click", "sfx", 0.08, 0.0), s("pop", "Pop", "sfx", 0.18, 0.0), s("shutter", "Camera Shutter", "sfx", 0.3, 0.0), s("glitch", "Glitch", "sfx", 0.7, 0.0), s("ding", "Bell Ding", "sfx", 2.0, 0.0), s("typing", "Typing", "sfx", 2.0, 0.0),
    s("swish", "Quick Swish", "sfx", 0.35, 0.0), s("swoosh_up", "Rising Swoosh", "sfx", 0.90, 0.0), s("spin", "Spinning By", "sfx", 1.40, 0.0), s("slam", "Slam", "sfx", 1.20, 0.0), s("drum_hit", "Drum Hit", "sfx", 0.60, 0.0), s("double_hit", "Double Hit", "sfx", 1.10, 0.0), s("heartbeat", "Heartbeat", "sfx", 2.00, 0.0), s("tick", "Clock Ticks", "sfx", 4.00, 0.0), s("beep", "Beep", "sfx", 0.25, 0.0), s("camera_beep", "Focus Beeps", "sfx", 0.35, 0.0), s("notification", "Message", "sfx", 0.90, 0.0), s("success", "Success", "sfx", 1.30, 0.0), s("wrong", "Wrong Answer", "sfx", 0.80, 0.0), s("coin", "Coin", "sfx", 0.80, 0.0), s("bubble", "Bubble", "sfx", 0.30, 0.0), s("sparkle", "Sparkle", "sfx", 1.80, 0.0), s("tape_stop", "Tape Stop", "sfx", 1.20, 0.0), s("static", "TV Static", "sfx", 1.20, 0.0), s("drop", "Bass Drop", "sfx", 2.40, 0.0), s("riser_long", "Long Riser", "sfx", 6.00, 0.0), s("paper", "Page Turn", "sfx", 0.60, 0.0),
    s("whip", "Whip", "sfx", 0.45, 0.0), s("spring", "Spring", "sfx", 0.90, 0.0), s("zip", "Zip", "sfx", 0.40, 0.0), s("rewind", "Tape Rewind", "sfx", 1.40, 0.0), s("projector", "Film Projector", "sfx", 4.00, 0.0), s("train_pass", "Train Passing", "sfx", 4.00, 0.0), s("chime", "Three Chimes", "sfx", 2.60, 0.0), s("countdown", "Countdown", "sfx", 3.60, 0.0),
    s("mountain_wind", "Mountain Wind", "ambient", 30.0, 0.0), s("stream", "Mountain Stream", "ambient", 30.0, 0.0), s("wind", "Wind", "ambient", 30.0, 0.0), s("rain", "Rain", "ambient", 30.0, 0.0), s("ocean", "Ocean Waves", "ambient", 30.0, 0.0), s("room", "Room Tone", "ambient", 30.0, 0.0), s("vinyl", "Vinyl Crackle", "ambient", 30.0, 0.0), s("fire", "Campfire", "ambient", 30.0, 0.0), s("night", "Night Crickets", "ambient", 30.0, 0.0), s("cafe_hum", "Machine Hum", "ambient", 30.0, 0.0), s("train_ride", "Train Ride", "ambient", 30.0, 0.0),
    s("music_house", "Rooftop House", "music", 62.0, 124.0), s("music_waltz", "Snowfall Waltz", "music", 60.0, 96.0), s("music_dark", "Deep Cave", "music", 64.0, 60.0), s("music_arcade", "Pocket Arcade", "music", 60.0, 128.0), s("music_retro", "Seventies Groove", "music", 64.0, 105.0),
    s("whoosh_air", "Soft Whoosh", "sfx", 1.10, 0.0), s("whoosh_fire", "Fire Whoosh", "sfx", 1.50, 0.0), s("whoosh_double", "Two Whooshes", "sfx", 1.00, 0.0), s("whoosh_hit", "Whoosh and Hit", "sfx", 2.20, 0.0), s("impact_metal", "Metal Hit", "sfx", 2.40, 0.0), s("impact_glass", "Glass Break", "sfx", 1.60, 0.0),
    s("impact_far", "Far Thud", "sfx", 2.60, 0.0), s("riser_steps", "Riser in Steps", "sfx", 4.00, 0.0), s("riser_drums", "Drums Build Up", "sfx", 4.00, 0.0), s("downer", "Falling Down", "sfx", 2.40, 0.0), s("laser", "Laser", "sfx", 0.45, 0.0), s("power_up", "Power Up", "sfx", 1.30, 0.0),
    s("power_down", "Power Down", "sfx", 1.50, 0.0), s("tap", "Soft Tap", "sfx", 0.12, 0.0), s("toggle", "Switch", "sfx", 0.22, 0.0), s("marimba", "Wooden Notes", "sfx", 1.80, 0.0), s("harp", "Harp Run", "sfx", 3.00, 0.0), s("level_up", "Level Up", "sfx", 1.00, 0.0),
    s("game_over", "Game Over", "sfx", 1.70, 0.0), s("gong", "Gong", "sfx", 5.00, 0.0), s("clap", "Clap", "sfx", 0.45, 0.0), s("finger_snap", "Finger Snap", "sfx", 0.30, 0.0), s("drum_roll", "Drum Roll", "sfx", 3.00, 0.0), s("cymbal_swell", "Cymbal Swell", "sfx", 3.00, 0.0),
    s("scratch", "Record Scratch", "sfx", 0.70, 0.0), s("radio_tune", "Tuning a Radio", "sfx", 2.60, 0.0), s("phone_ring", "Old Phone", "sfx", 3.00, 0.0), s("door_knock", "Knock on a Door", "sfx", 1.20, 0.0), s("footsteps", "Footsteps", "sfx", 3.20, 0.0), s("thunder", "Thunder", "sfx", 5.00, 0.0),
    s("splash", "Splash", "sfx", 1.50, 0.0), s("focus_ring", "Lens Turning", "sfx", 0.90, 0.0), s("film_advance", "Film Winder", "sfx", 1.10, 0.0), s("alarm", "Alarm Clock", "sfx", 2.00, 0.0), s("stamp", "Rubber Stamp", "sfx", 0.50, 0.0), s("sonar", "Sonar", "sfx", 3.00, 0.0),
    s("bird_morning", "Birds in the Morning", "ambient", 30.00, 0.0), s("storm", "Thunderstorm", "ambient", 30.00, 0.0), s("city_far", "City Far Away", "ambient", 30.00, 0.0), s("underwater", "Under Water", "ambient", 30.00, 0.0), s("cave", "Drops in a Cave", "ambient", 30.00, 0.0), s("space_hum", "Deep Space", "ambient", 30.00, 0.0),
];

/// Path of the rendered WAV, creating it the first time.
pub fn file(id: &str) -> Result<PathBuf> {
    let d = SOUNDS.iter().find(|x| x.id == id).ok_or_else(|| KeoError::NotFound(format!("sound {id}")))?;
    let dir = data_dir().join("sounds");
    std::fs::create_dir_all(&dir)?;
    let out = dir.join(format!("{}.wav", d.name));
    if out.exists() { return Ok(out); }
    let mut b = vec![[0f32; 2]; (d.seconds * RATE as f64) as usize];
    if d.category == "music" { music(d, &mut b) } else { effect(d.id, &mut b) }
    let peak = b.iter().flatten().fold(1e-6f32, |m, x| m.max(x.abs()));
    let level = match d.category { "music" => 0.72, "ambient" => 0.35, _ => 0.85 };
    let mut raw = wav_header(b.len() as u32);
    for f in &b { for x in f { raw.extend(((x / peak * level * 32767.0) as i16).to_le_bytes()); } }
    let tmp = out.with_extension(keo_core::new_id("tmp"));
    std::fs::write(&tmp, raw)?;
    std::fs::rename(tmp, &out)?;
    Ok(out)
}

struct Rng(u32);
impl Rng { fn next(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; self.0 as f64 / u32::MAX as f64 * 2.0 - 1.0 } }
/// State-variable filter; returns (low, band).
#[derive(Default)]
struct Svf { l: f64, b: f64 }
impl Svf { fn run(&mut self, x: f64, hz: f64, q: f64) -> (f64, f64) { let f = 2.0 * (std::f64::consts::PI * hz.clamp(20.0, 9000.0) / RATE as f64).sin(); self.l += f * self.b; let h = x - self.l - q * self.b; self.b += f * h; (self.l, self.b) } }

fn effect(id: &str, b: &mut [[f32; 2]]) {
    let n = b.len() as f64;
    let (mut r, mut f, mut g) = (Rng(0x9e3779b9), Svf::default(), Svf::default());
    let mut ph = 0.0;
    let mut hold = (0usize, 0.0, 1.0);
    for i in 0..b.len() {
        let t = i as f64 / RATE as f64;
        let x = i as f64 / n;
        let w = r.next();
        let (mut l, mut rr);
        match id {
            "whoosh" | "whoosh_deep" => { let deep = id == "whoosh_deep"; let e = (x * std::f64::consts::PI).sin().powf(2.2); let hz = if deep { 120.0 + 900.0 * e } else { 350.0 + 3800.0 * e }; let y = f.run(w, hz, 0.5).1 * e; let pan = x * 0.8 - 0.4; l = y * (1.0 - pan); rr = y * (1.0 + pan); }
            "impact" => { ph += TAU * (38.0 + 90.0 * (-t * 14.0).exp()) / RATE as f64; let y = ph.sin() * (-t * 2.6).exp() + f.run(w, 1800.0 * (-t * 6.0).exp() + 90.0, 0.9).0 * (-t * 5.0).exp() * 0.9; l = y.tanh(); rr = l; }
            "boom" => { ph += TAU * (30.0 + 40.0 * (-t * 5.0).exp()) / RATE as f64; l = (ph.sin() * 1.5).tanh() * (-t * 1.4).exp(); rr = l; }
            "riser" => { let e = x.powf(1.8); ph += TAU * (110.0 * 2f64.powf(x * 3.0)) / RATE as f64; let y = f.run(w, 200.0 + 6000.0 * e, 0.35).1 * e + (ph.sin() + (ph * 1.007).sin()) * 0.2 * e; let trem = 0.7 + 0.3 * (TAU * t * (4.0 + 12.0 * x)).sin(); l = y * trem; rr = y * (1.4 - trem * 0.6); if x > 0.985 { let k = (1.0 - x) / 0.015; l *= k; rr *= k; } }
            "reverse_hit" => { let e = x.powf(3.5); l = f.run(w, 300.0 + 3500.0 * x, 0.6).0 * e; rr = g.run(r.next(), 300.0 + 3500.0 * x, 0.6).0 * e; if x > 0.99 { let k = (1.0 - x) * 100.0; l *= k; rr *= k; } }
            "click" => { l = (w * 0.4 + (TAU * 2400.0 * t).sin()) * (-t * 160.0).exp(); rr = l; }
            "pop" => { ph += TAU * (300.0 + 700.0 * (t * 9.0).min(1.0)) / RATE as f64; l = ph.sin() * (-t * 32.0).exp() * (t * 900.0).min(1.0); rr = l; }
            "shutter" => { let a = |at: f64| if t >= at { (-(t - at) * 90.0).exp() } else { 0.0 }; l = f.run(w, 3200.0, 0.7).1 * (a(0.0) + a(0.055) * 0.7 + a(0.13) * 1.1); rr = l; }
            "glitch" => { if hold.0 == 0 { hold = ((300.0 + 2600.0 * r.next().abs()) as usize, r.next(), 60.0 + 2400.0 * r.next().abs()); } hold.0 -= 1; let y = if hold.1 > 0.15 { (TAU * hold.2 * t).sin().signum() * 0.5 } else if hold.1 > -0.35 { w } else { 0.0 }; l = y; rr = if hold.1 > 0.5 { -y } else { y * 0.7 }; }
            "ding" => { l = [1.0, 2.76, 5.4, 8.93].iter().enumerate().map(|(k, m)| (TAU * 880.0 * m * t).sin() * (-t * (2.0 + 2.5 * k as f64)).exp() / (k + 1) as f64).sum(); rr = l; }
            "typing" => { let slot = 0.115; let k = (t / slot) as u32; let o = (k.wrapping_mul(2654435761) >> 16) as f64 / 65536.0; let u = t % slot - o * 0.05; l = if u > 0.0 { f.run(w, 2200.0 + 1500.0 * o, 0.5).1 * (-u * 170.0).exp() * (0.6 + 0.4 * o) } else { 0.0 }; rr = l * (0.7 + 0.5 * o); }
            "swish" => { let e = (x * std::f64::consts::PI).sin().powf(3.0); let y = f.run(w, 1800.0 + 5200.0 * x, 0.4).1 * e; l = y * (1.4 - x); rr = y * (0.4 + x); }
            "swoosh_up" => { let e = x.powf(1.4) * ((1.0 - x) * 9.0).min(1.0); let y = f.run(w, 260.0 + 5200.0 * x * x, 0.35).1 * e; l = y; rr = g.run(r.next(), 300.0 + 5200.0 * x * x, 0.35).1 * e; }
            "spin" => { let e = (x * std::f64::consts::PI).sin(); let a = TAU * (3.0 + 5.0 * x) * t; let y = f.run(w, 500.0 + 1800.0 * (0.5 + 0.5 * a.sin()), 0.4).1 * e; l = y * (1.0 + a.cos()); rr = y * (1.0 - a.cos()); }
            "slam" => { ph += TAU * (45.0 + 160.0 * (-t * 30.0).exp()) / RATE as f64; l = (ph.sin() * 1.8).tanh() * (-t * 6.0).exp() + f.run(w, 2600.0 * (-t * 12.0).exp() + 300.0, 0.7).1 * (-t * 14.0).exp() * 1.3; rr = l; }
            "drum_hit" => { ph += TAU * (60.0 + 120.0 * (-t * 26.0).exp()) / RATE as f64; l = ph.sin() * (-t * 9.0).exp() + w * (-t * 60.0).exp() * 0.25; rr = l; }
            "double_hit" => { let u = if t > 0.22 { t - 0.22 } else { t }; let v = if t > 0.22 { 1.0 } else { 0.7 }; l = v * ((TAU * (48.0 * u + 4.0 * (1.0 - (-u * 24.0).exp()))).sin() * (-u * 6.0).exp() + f.run(w, 1200.0, 0.8).0 * (-u * 16.0).exp() * 0.7); rr = l; }
            "heartbeat" => { let u = t % 1.0; let one = |a: f64, v: f64| if u >= a { let q = u - a; v * (TAU * (42.0 * q + 1.6 * (1.0 - (-q * 40.0).exp()))).sin() * (-q * 15.0).exp() } else { 0.0 }; l = one(0.0, 1.0) + one(0.24, 0.75); rr = l; }
            "tick" => { let u = t % 0.5; let hz = if (t / 0.5) as u32 % 2 == 0 { 2600.0 } else { 2000.0 }; l = (TAU * hz * u).sin() * (-u * 130.0).exp() + w * (-u * 300.0).exp() * 0.4; rr = l; }
            "beep" => { l = (TAU * 1000.0 * t).sin(); rr = l; }
            "camera_beep" => { let u = t % 0.14; l = if t < 0.28 && u < 0.07 { (TAU * 2700.0 * t).sin() } else { 0.0 }; rr = l; }
            "notification" => { let one = |a: f64, hz: f64| if t >= a { let q = t - a; ((TAU * hz * q).sin() + 0.3 * (TAU * hz * 2.0 * q).sin()) * (-q * 7.0).exp() * (q * 400.0).min(1.0) } else { 0.0 }; l = one(0.0, 880.0) + one(0.13, 1318.5); rr = l; }
            "success" => { let one = |a: f64, hz: f64| if t >= a { let q = t - a; ((TAU * hz * q).sin() + 0.25 * (TAU * hz * 3.0 * q).sin()) * (-q * 4.5).exp() * (q * 300.0).min(1.0) } else { 0.0 }; l = one(0.0, 523.25) + one(0.1, 659.25) + one(0.2, 783.99) + one(0.3, 1046.5); rr = l; }
            "wrong" => { let u = if t > 0.32 { t - 0.32 } else { t }; let hz = if t > 0.32 { 116.5 } else { 155.6 }; l = ((TAU * hz * t).sin().signum() * 0.6 + (TAU * hz * 1.5 * t).sin() * 0.4) * (u * 200.0).min(1.0) * (1.0 - (u / 0.46)).clamp(0.0, 1.0).powf(0.4); l = f.run(l, 1400.0, 0.9).0; rr = l; }
            "coin" => { let hz = if t < 0.075 { 987.8 } else { 1318.5 }; l = ((TAU * hz * t).sin() + 0.35 * (TAU * hz * 3.0 * t).sin()) * (-(t - 0.075).max(0.0) * 6.0).exp(); rr = l; }
            "bubble" => { ph += TAU * (380.0 + 1100.0 * x * x) / RATE as f64; l = ph.sin() * (x * std::f64::consts::PI).sin(); rr = l; }
            "sparkle" => { let slot = 0.075; let k = (t / slot) as usize; let mut y = 0.0; for j in 0..6usize { if k >= j { let c = k - j; let at = c as f64 * slot; let hz = 1760.0 * 2f64.powf([0.0, 4.0, 7.0, 12.0, 16.0, 19.0, 24.0, 19.0, 12.0, 16.0, 7.0, 12.0][c % 12] / 12.0); if at < 1.0 { y += (TAU * hz * (t - at)).sin() * (-(t - at) * 11.0).exp(); } } } l = y; rr = y * 0.8; }
            "tape_stop" => { let v = (1.0 - x).powf(1.3); ph += TAU * 220.0 * v / RATE as f64; l = [1.0, 1.5, 2.0].iter().map(|m| (ph * m).sin().signum() * 0.3).sum::<f64>(); l = f.run(l, 300.0 + 3600.0 * v, 0.8).0 * (v * 6.0).min(1.0); rr = l; }
            "static" => { l = f.run(w, 6200.0, 1.2).1 * (0.8 + 0.2 * (TAU * 50.0 * t).sin()); rr = g.run(r.next(), 6200.0, 1.2).1; }
            "drop" => { ph += TAU * (28.0 + 190.0 * (-t * 2.2).exp()) / RATE as f64; l = (ph.sin() * 2.0).tanh() * (1.0 - x).powf(0.7); rr = l; }
            "riser_long" => { let e = x.powf(2.2); ph += TAU * (65.4 * 2f64.powf(x * 4.0)) / RATE as f64; let y = f.run(w, 160.0 + 7200.0 * e, 0.35).1 * e * 0.8 + ((ph).sin() + (ph * 1.004).sin() + (ph * 1.498).sin()) * 0.16 * e; let q = 0.65 + 0.35 * (TAU * t * (2.0 + 14.0 * x * x)).sin(); l = y * q; rr = y * (1.3 - q * 0.6); }
            "paper" => { let e = (x * 14.0).min(1.0) * (1.0 - x).powf(1.6); if r.next() > 0.985 { hold.1 = r.next().abs(); } hold.1 *= 0.995; l = f.run(w, 2600.0 + 2600.0 * x, 0.7).1 * e * (0.45 + hold.1); rr = l * (0.6 + 0.6 * x); }
            "fire" => { if r.next() > 0.9997 { hold.1 = r.next() * 2.4; } hold.1 *= 0.9; let m = 0.6 + 0.4 * (TAU * t * 0.3).sin() * (TAU * t * 0.17).sin(); l = f.run(w, 420.0, 0.7).0 * 0.9 * m + hold.1; rr = g.run(r.next(), 460.0, 0.7).0 * 0.9 * m + hold.1 * 0.6; }
            "night" => { let e = |rate: f64, at: f64| { let u = (t * rate + at).fract(); if u < 0.45 { (TAU * 14.0 * u / 0.45).sin().max(0.0) } else { 0.0 } }; let (a, c) = (f.run(w, 4600.0, 0.16).1 * e(0.9, 0.0), g.run(r.next(), 3900.0, 0.16).1 * e(0.7, 0.4)); hold.1 += (r.next() - hold.1) * 0.05; l = a + c * 0.4 + hold.1 * 0.5; rr = c + a * 0.4 + hold.1 * 0.5; }
            "cafe_hum" => { let deep = f.run(w, 110.0, 0.3).1; let air = g.run(r.next(), 900.0, 0.9).0; l = deep * (0.9 + 0.1 * (TAU * 0.7 * t).sin()) + air * 0.4; rr = deep * 0.95 + air * 0.45; }
            "train_ride" => { let u = t % 1.25; let clack = |a: f64| if u >= a { (-(u - a) * 34.0).exp() } else { 0.0 }; let k = clack(0.0) + clack(0.16) * 0.8; l = f.run(w, 260.0 + 1500.0 * k, 0.7).0 * (0.55 + 1.6 * k); rr = g.run(r.next(), 280.0 + 1400.0 * k, 0.7).0 * (0.55 + 1.5 * k); }
            "whip" => { let e = (t * 9.0).min(1.0).powi(3) * if t > 0.13 { (-(t - 0.13) * 26.0).exp() } else { 1.0 }; let crack = if t > 0.12 { (-(t - 0.12) * 90.0).exp() } else { 0.0 }; l = f.run(w, 900.0 + 5200.0 * (t * 7.0).min(1.0), 0.4).1 * e + w * crack * 0.9; rr = l * 0.85; }
            "spring" => { let hz = 210.0 * (1.0 + 0.5 * (-t * 5.0).exp() * (TAU * (9.0 * t + 9.0 * t * t)).sin()); ph += TAU * hz / RATE as f64; l = (ph.sin() + 0.4 * (ph * 2.0).sin() + 0.2 * (ph * 3.0).sin()) * (-t * 4.6).exp() * (t * 300.0).min(1.0); rr = l; }
            "zip" => { let slot = 0.009 - 0.004 * x; let u = t % slot; l = (f.run(w, 2400.0 + 3800.0 * x, 0.6).1 * 1.2 + (TAU * (1400.0 + 1600.0 * x) * u).sin() * 0.5) * (-u * 420.0).exp() * (x * 12.0).min(1.0) * ((1.0 - x) * 9.0).min(1.0); rr = l; }
            "rewind" => { let e = (x * 10.0).min(1.0) * ((1.0 - x) * 12.0).min(1.0); ph += TAU * (900.0 + 1500.0 * x + 340.0 * (TAU * 17.0 * t).sin()) / RATE as f64; l = (ph.sin() * 0.35 + f.run(w, 3000.0 + 1800.0 * x, 0.5).1 * 0.7) * e; rr = l * 0.92; }
            "projector" => { let u = t % (1.0 / 18.0); let e = (x * 12.0).min(1.0) * ((1.0 - x) * 8.0).min(1.0); l = (f.run(w, 1900.0, 0.5).1 * ((-u * 170.0).exp() + 0.6 * (-(u - 0.024).abs() * 260.0).exp()) + g.run(w, 260.0, 0.5).1 * 0.18) * e; rr = l * 0.95; }
            "train_pass" => { let q = (x - 0.45) * 3.2; let near = 1.0 / (1.0 + q * q * 2.2); let u = t % 0.42; let k = (-u * 40.0).exp() + 0.8 * (-(u - 0.11).max(0.0) * 44.0).exp() * if u > 0.11 { 1.0 } else { 0.0 }; let y = (f.run(w, 240.0 + 1500.0 * near + 900.0 * k, 0.6).0 * (0.6 + 1.3 * k)) * near * ((1.0 - x) * 6.0).min(1.0); let p = (q * 0.8).tanh() * 0.5 + 0.5; l = y * (1.25 - p); rr = y * (0.25 + p); }
            "chime" => { let one = |a: f64, hz: f64| if t >= a { let q = t - a; ((TAU * hz * q).sin() + 0.35 * (TAU * hz * 2.76 * q).sin() * (-q * 5.0).exp()) * (-q * 2.4).exp() * (q * 400.0).min(1.0) } else { 0.0 }; let (a, b, c) = (one(0.0, 659.3), one(0.26, 784.0), one(0.52, 1046.5)); let out = (6.0 * (1.0 - x)).min(1.0); l = (a + 0.8 * b + 0.7 * c) * out; rr = (0.7 * a + 0.8 * b + c) * out; }
            "countdown" => { let k = (t / 1.0).floor(); let u = t - k; let (hz, long) = if k >= 3.0 { (1320.0, 0.5) } else { (880.0, 0.13) }; l = if u < long { (TAU * hz * u).sin() * (u * 300.0).min(1.0) * ((long - u) * 120.0).min(1.0) } else { 0.0 }; rr = l; }
            "mountain_wind" => { let m = 0.45 + 0.35 * (TAU * t / 15.0).sin() + 0.2 * (TAU * t * 0.2 + 2.0).sin(); let whistle = (0.5 + 0.5 * (TAU * t / 10.0 + 1.0).sin()).powi(3); l = f.run(w, 180.0 + 460.0 * m, 0.3).1 * (0.4 + m) + g.run(w, 760.0 + 300.0 * m, 0.03).1 * whistle * 0.12; rr = l * (0.85 + 0.15 * (TAU * t / 7.5).sin()); }
            "stream" => { if r.next() > 0.9988 { hold.2 = 500.0 + 1500.0 * r.next().abs(); hold.1 = 1.0; } hold.1 *= 0.9975; ph += TAU * hold.2 * (1.2 - 0.2 * hold.1) / RATE as f64; let y = f.run(w, 1500.0, 0.8).1; l = y * 0.55 + ph.sin() * hold.1 * hold.1 * 0.22; rr = g.run(r.next(), 1900.0, 0.8).1 * 0.55 + ph.sin() * hold.1 * hold.1 * 0.16; }
            "wind" => { let m = 0.5 + 0.3 * (TAU * t * 0.11).sin() + 0.2 * (TAU * t * 0.27 + 1.0).sin(); l = f.run(w, 220.0 + 700.0 * m, 0.25).1 * (0.3 + m); rr = g.run(r.next(), 250.0 + 650.0 * m, 0.25).1 * (0.3 + m); }
            "rain" => { l = f.run(w, 5200.0, 1.1).1 * 0.5; rr = g.run(r.next(), 5600.0, 1.1).1 * 0.5; if r.next() > 0.9993 { hold.1 = r.next(); } hold.1 *= 0.992; l += hold.1 * w * 0.8; rr += hold.1 * w * 0.5; }
            "ocean" => { let m = (TAU * t / 9.5).sin() * 0.5 + 0.5; let e = 0.15 + m * m; l = f.run(w, 250.0 + 1600.0 * m, 0.8).0 * e; rr = g.run(r.next(), 250.0 + 1500.0 * ((TAU * t / 9.5 - 0.4).sin() * 0.5 + 0.5), 0.8).0 * e; }
            "vinyl" => { if r.next() > 0.9996 { hold.1 = r.next() * 2.0; } hold.1 *= 0.86; l = hold.1 + f.run(w, 900.0, 0.9).1 * 0.05; rr = l * 0.9; }
            "whoosh_air" => { let e = (x * std::f64::consts::PI).sin().powi(2); l = f.run(w, 700.0 + 1500.0 * e, 0.9).1 * e * (1.3 - x * 0.6); rr = g.run(r.next(), 700.0 + 1500.0 * e, 0.9).1 * e * (0.7 + x * 0.6); }
            "whoosh_fire" => { let e = (x * std::f64::consts::PI).sin().powf(1.6); if r.next() > 0.998 { hold.1 = r.next(); } hold.1 *= 0.96; l = (f.run(w, 240.0 + 1300.0 * e, 0.6).0 * 1.6 + hold.1 * 0.5) * e; rr = (g.run(r.next(), 260.0 + 1200.0 * e, 0.6).0 * 1.6 + hold.1 * 0.3) * e; }
            "whoosh_double" => { let u = (t % 0.42) / 0.42; let e = if t < 0.84 { (u * std::f64::consts::PI).sin().powi(3) } else { 0.0 }; let y = f.run(w, 600.0 + 4200.0 * u, 0.45).1 * e; let p = if t < 0.42 { 0.6 } else { -0.6 }; l = y * (1.0 + p); rr = y * (1.0 - p); }
            "whoosh_hit" => { let e = (t / 0.7).min(1.0).powi(3) * if t > 0.7 { 0.0 } else { 1.0 }; let q = (t - 0.7).max(0.0); let k = if t > 0.7 { 1.0 } else { 0.0 }; l = f.run(w, 300.0 + 4000.0 * e, 0.5).1 * e + k * ((TAU * (42.0 * q + 3.4 * (1.0 - (-q * 22.0).exp()))).sin() * 1.5).tanh() * (-q * 3.4).exp(); rr = l; }
            "impact_metal" => { l = [1.0, 1.47, 2.09, 2.56, 3.39, 4.08].iter().enumerate().map(|(k, m)| (TAU * 174.0 * m * t + k as f64).sin() * (-t * (2.2 + k as f64 * 0.9)).exp()).sum::<f64>() * 0.4 + w * (-t * 70.0).exp(); rr = l * 0.92; }
            "impact_glass" => { if r.next() > 0.9991 - 0.0004 * (1.0 - x) { hold.2 = 2400.0 + 5200.0 * r.next().abs(); hold.1 = (1.0 - x).powi(2); } hold.1 *= 0.9988; l = w * (-t * 34.0).exp() + (TAU * hold.2 * t).sin() * hold.1 * 0.7; rr = l * 0.8 + w * (-t * 26.0).exp() * 0.2; }
            "impact_far" => { ph += TAU * (34.0 + 26.0 * (-t * 8.0).exp()) / RATE as f64; l = ph.sin() * (-t * 2.0).exp() * (t * 60.0).min(1.0) + f.run(w, 260.0, 0.7).0 * (-t * 3.0).exp() * 0.8; rr = l * 0.96; }
            "riser_steps" => { let k = (x * 16.0).floor(); let u = (x * 16.0).fract(); let hz = 130.8 * 2f64.powf(k / 8.0); l = f.run(2.0 * (hz * t).fract() - 1.0, 400.0 + 5200.0 * x, 0.6).0 * (1.0 - u * 0.7) * (0.25 + 0.75 * x) * (u * 40.0).min(1.0); rr = l; }
            "riser_drums" => { let q = 4.0 * x + 14.0 * x * x; let u = q.fract() / (4.0 + 28.0 * x) * 4.0; l = ((TAU * (70.0 * u + 1.8 * (1.0 - (-u * 60.0).exp()))).sin() * (-u * 14.0).exp() + f.run(w, 2400.0, 0.8).1 * (-u * 26.0).exp() * 0.8) * (0.3 + 0.7 * x); rr = l; }
            "downer" => { let e = (1.0 - x).powf(1.2); ph += TAU * (900.0 * 2f64.powf(-x * 4.2)) / RATE as f64; l = (ph.sin() + 0.5 * (ph * 1.006).sin()) * 0.5 * e + f.run(w, 200.0 + 3800.0 * e, 0.5).1 * e * 0.5; rr = l; }
            "laser" => { ph += TAU * (220.0 + 2800.0 * (-t * 13.0).exp()) / RATE as f64; l = ph.sin().signum() * 0.4 * (1.0 - x) + ph.sin() * 0.5 * (1.0 - x); rr = l; }
            "power_up" => { ph += TAU * (90.0 + 700.0 * x * x) / RATE as f64; l = f.run(2.0 * (ph / TAU).fract() - 1.0, 300.0 + 4200.0 * x, 0.5).0 * (x * 5.0).min(1.0) * ((1.0 - x) * 6.0).min(1.0) * (0.75 + 0.25 * (TAU * 18.0 * t).sin()); rr = l; }
            "power_down" => { let v = (1.0 - x).powi(2); ph += TAU * (40.0 + 520.0 * v) / RATE as f64; l = f.run(2.0 * (ph / TAU).fract() - 1.0, 180.0 + 3200.0 * v, 0.6).0 * (1.0 - x).sqrt(); rr = l; }
            "tap" => { l = (TAU * 520.0 * t).sin() * (-t * 70.0).exp() + w * (-t * 400.0).exp() * 0.3; rr = l; }
            "toggle" => { let one = |a: f64, hz: f64| if t >= a { (TAU * hz * (t - a)).sin() * (-(t - a) * 120.0).exp() } else { 0.0 }; l = one(0.0, 1500.0) + one(0.075, 2300.0) + w * (-t * 500.0).exp() * 0.4; rr = l; }
            "marimba" => { let one = |a: f64, hz: f64| if t >= a { let q = t - a; ((TAU * hz * q).sin() + 0.3 * (TAU * hz * 3.93 * q).sin() * (-q * 22.0).exp()) * (-q * 6.5).exp() * (q * 500.0).min(1.0) } else { 0.0 }; l = one(0.0, 523.3) + one(0.14, 659.3) + one(0.28, 784.0) + one(0.42, 1046.5); rr = l; }
            "harp" => { let one = |a: f64, hz: f64| if t >= a { let q = t - a; ((TAU * hz * q).sin() + 0.4 * (TAU * hz * 2.0 * q).sin() * (-q * 4.0).exp() + 0.15 * (TAU * hz * 3.0 * q).sin() * (-q * 8.0).exp()) * (-q * 2.6).exp() * (q * 500.0).min(1.0) } else { 0.0 }; l = one(0.0, 261.6) + one(0.075, 293.7) + one(0.15, 329.6) + one(0.225, 392.0) + one(0.3, 440.0) + one(0.375, 523.3) + one(0.45, 587.3) + one(0.525, 659.3) + one(0.6, 784.0) + one(0.675, 880.0) + one(0.75, 1046.5); rr = l; }
            "level_up" => { let one = |a: f64, hz: f64| if t >= a { let q = t - a; ((TAU * hz * q).sin().signum() * 0.35 + (TAU * hz * q).sin() * 0.3) * (-q * 6.0).exp() * (q * 500.0).min(1.0) } else { 0.0 }; l = one(0.0, 392.0) + one(0.08, 523.3) + one(0.16, 659.3) + one(0.24, 784.0) + one(0.32, 1046.5); rr = l; }
            "game_over" => { let one = |a: f64, hz: f64| if t >= a { let q = t - a; ((TAU * hz * q).sin().signum() * 0.35 + (TAU * hz * q).sin() * 0.3) * (-q * 3.4).exp() * (q * 500.0).min(1.0) } else { 0.0 }; l = one(0.0, 523.3) + one(0.25, 466.2) + one(0.5, 415.3) + one(0.75, 311.1); rr = l; }
            "gong" => { l = [1.0, 1.51, 1.99, 2.44, 2.93, 3.6, 4.27].iter().enumerate().map(|(k, m)| (TAU * 92.0 * m * t + 0.6 * (TAU * 0.7 * t + k as f64).sin()).sin() * (-t * (0.6 + 0.22 * k as f64)).exp() * (t * (30.0 - 3.0 * k as f64)).min(1.0)).sum::<f64>() * 0.3; rr = l * 0.95; }
            "clap" => { let e: f64 = [0.0, 0.011, 0.023].iter().map(|a| if t >= *a { (-(t - a) * 170.0).exp() } else { 0.0 }).sum::<f64>() + if t > 0.03 { (-(t - 0.03) * 22.0).exp() * 0.7 } else { 0.0 }; l = f.run(w, 1300.0, 0.6).1 * e; rr = g.run(r.next(), 1400.0, 0.6).1 * e; }
            "finger_snap" => { l = f.run(w, 2100.0, 0.25).1 * ((-t * 55.0).exp() + 0.5 * (-(t - 0.012).abs() * 300.0).exp()); rr = l * 0.9; }
            "drum_roll" => { let u = t % 0.052; let e = 0.35 + 0.65 * x; let q = (t - 2.55).max(0.0); let hit = if t > 2.55 { (-q * 7.0).exp() } else { 0.0 }; l = if t < 2.55 { f.run(w, 1700.0, 0.7).1 * (-u * 40.0).exp() * e } else { (f.run(w, 3200.0, 0.8).1 + (TAU * 70.0 * q).sin() * 1.4) * hit }; rr = l; }
            "cymbal_swell" => { let e = if x < 0.72 { (x / 0.72).powi(3) } else { (-(x - 0.72) * 9.0).exp() }; l = (f.run(w, 7600.0, 0.5).1 + [3130.0, 4270.0, 5390.0, 6710.0].iter().map(|h| (TAU * h * t).sin()).sum::<f64>() * 0.05) * e; rr = g.run(r.next(), 7200.0, 0.5).1 * e; }
            "scratch" => { let v = (TAU * 2.6 * t).sin(); let hz = 260.0 + 2300.0 * v.abs(); l = (f.run(w, hz, 0.22).1 + 0.3 * (TAU * hz * 0.5 * t).sin()) * v.abs().sqrt() * (1.0 - x).sqrt(); rr = l; }
            "radio_tune" => { let c = (TAU * 0.9 * t).sin() * (TAU * 0.37 * t + 1.0).sin(); ph += TAU * (700.0 + 1500.0 * c.abs()) / RATE as f64; l = f.run(w, 2400.0, 0.7).1 * (0.35 + 0.65 * c.abs()) + ph.sin() * (1.0 - c.abs()).powi(4) * 0.5; rr = l * 0.95; }
            "phone_ring" => { let on = if t % 1.5 < 0.95 { 1.0 } else { 0.0 }; let u = (t % 1.5) % 0.045; l = ((TAU * 1480.0 * t).sin() + 0.8 * (TAU * 1760.0 * t).sin() + 0.4 * (TAU * 3900.0 * t).sin()) * (0.35 + (-u * 60.0).exp()) * on * 0.5; rr = l; }
            "door_knock" => { let one = |a: f64| if t >= a { let q = t - a; ((TAU * 165.0 * q).sin() + 0.7 * (TAU * 290.0 * q).sin()) * (-q * 38.0).exp() } else { 0.0 }; let k = one(0.0) + one(0.2) + one(0.4); l = k + f.run(w, 900.0, 0.8).0 * k.abs() * 0.5; rr = l; }
            "footsteps" => { let u = t % 0.53; let side = if ((t / 0.53) as u32) % 2 == 0 { 0.25 } else { -0.25 }; let y = f.run(w, 700.0, 0.7).0 * (-u * 34.0).exp() * 1.3 + g.run(w, 2600.0, 0.6).1 * if u > 0.07 { (-(u - 0.07) * 46.0).exp() * 0.5 } else { 0.0 }; l = y * (1.0 + side); rr = y * (1.0 - side); }
            "thunder" => { let c = (-t * 9.0).exp() + 0.8 * (-(t - 0.35).abs() * 7.0).exp() + 0.6 * (-(t - 1.1).abs() * 3.0).exp() + 0.35 * (-t * 0.7).exp(); l = f.run(w, 90.0 + 1500.0 * (-t * 3.0).exp(), 0.7).0 * c * 2.0; rr = g.run(r.next(), 90.0 + 1300.0 * (-t * 2.6).exp(), 0.7).0 * c * 2.0; }
            "splash" => { if r.next() > 0.9985 { hold.2 = 500.0 + 1700.0 * r.next().abs(); hold.1 = 1.0 - x; } hold.1 *= 0.9982; ph += TAU * hold.2 * (1.3 - 0.3 * hold.1) / RATE as f64; l = f.run(w, 700.0 + 3800.0 * (-t * 5.0).exp(), 0.7).1 * (-t * 4.4).exp() * 1.4 + ph.sin() * hold.1 * hold.1 * 0.3; rr = l * 0.9; }
            "focus_ring" => { let u = t % 0.036; l = f.run(w, 2700.0, 0.4).1 * ((-u * 240.0).exp() * 0.8 + 0.2) * (x * std::f64::consts::PI).sin(); rr = l * 0.9; }
            "film_advance" => { let u = t % 0.058; let q = (t - 0.92).max(0.0); l = if t < 0.88 { f.run(w, 1500.0 + 1200.0 * x, 0.5).1 * (-u * 95.0).exp() } else if t > 0.92 { f.run(w, 2100.0, 0.5).1 * (-q * 70.0).exp() * 1.6 } else { 0.0 }; rr = l; }
            "alarm" => { let u = t % 0.5; let on = if u < 0.36 && (u % 0.12) < 0.075 { 1.0 } else { 0.0 }; hold.1 += (on - hold.1) * 0.01; l = ((TAU * 2050.0 * t).sin() + 0.3 * (TAU * 4100.0 * t).sin()) * hold.1; rr = l; }
            "stamp" => { let q = (t - 0.05).max(0.0); let k = if t > 0.05 { 1.0 } else { 0.0 }; l = f.run(w, 1500.0, 0.8).1 * (-t * 120.0).exp() * 0.4 + k * ((TAU * 95.0 * q).sin() * (-q * 30.0).exp() + g.run(w, 700.0, 0.9).0 * (-q * 45.0).exp()); rr = l; }
            "sonar" => { let u = t % 1.5; let v = if t > 1.5 { 0.45 } else { 1.0 }; l = (TAU * 1180.0 * u).sin() * (-u * 3.0).exp() * (u * 200.0).min(1.0) * v; rr = l * 0.9; }
            "bird_morning" => { let one = |rate: f64, at: f64, base: f64| { let c = t * rate + at; let k = c.floor(); let u = c.fract(); let q = (k * 12.9898).sin().abs(); if q > 0.35 && u < 0.4 { let v = u / 0.4; (TAU * (base + 900.0 * (TAU * (3.0 + 5.0 * q) * v).sin()) * (u / rate)).sin() * (v * std::f64::consts::PI).sin().powi(2) } else { 0.0 } }; let (p, q) = (one(0.9, 0.0, 3200.0), one(0.63, 0.4, 4100.0)); let air = f.run(w, 500.0, 0.8).0 * 0.12; l = p * 0.5 + q * 0.2 + air; rr = p * 0.2 + q * 0.5 + air; }
            "storm" => { let c = t % 11.0; let e = (c * 3.0).min(1.0) * (-c * 0.8).exp(); l = f.run(w, 90.0 + 300.0 * e, 0.7).0 * e * 2.6 + w * 0.16; rr = g.run(r.next(), 90.0 + 280.0 * e, 0.7).0 * e * 2.6 + r.next() * 0.16; }
            "city_far" => { let m = 0.7 + 0.3 * (TAU * t / 15.0).sin(); hold.1 += (f.run(w, 170.0, 0.6).0 - hold.1) * 0.6; let car = (0.5 + 0.5 * (TAU * t / 7.5).sin()).powi(6); l = hold.1 * m + g.run(r.next(), 520.0, 0.7).1 * (0.12 + 0.5 * car); rr = hold.1 * m * 0.95 + g.b * (0.12 + 0.35 * car); }
            "underwater" => { if r.next() > 0.99985 { hold.2 = 240.0 + 500.0 * r.next().abs(); hold.1 = 1.0; } hold.1 *= 0.9996; ph += TAU * hold.2 * (1.7 - 0.7 * hold.1) / RATE as f64; let y = f.run(w, 130.0 + 60.0 * (TAU * t / 10.0).sin(), 0.4).0 * 1.4; l = y + ph.sin() * hold.1 * hold.1 * 0.25; rr = g.run(r.next(), 140.0, 0.4).0 * 1.4 + ph.sin() * hold.1 * hold.1 * 0.16; }
            "cave" => { let one = |every: f64, at: f64, hz: f64| { let u = (t + at) % every; (0..4).map(|k| { let q = u - k as f64 * 0.19; if q > 0.0 { (TAU * (hz + 500.0 * (-q * 60.0).exp()) * q).sin() * (-q * 26.0).exp() * 0.5f64.powi(k) } else { 0.0 } }).sum::<f64>() }; let (p, q) = (one(3.0, 0.4, 900.0), one(5.0, 2.1, 1250.0)); let air = f.run(w, 150.0, 0.5).0 * 0.35; l = p + q * 0.4 + air; rr = p * 0.5 + q + air; }
            "space_hum" => { let m = 0.6 + 0.4 * (TAU * t / 15.0).sin(); let deep = (TAU * 41.0 * t + 2.0 * (TAU * 0.13 * t).sin()).sin() * 0.16; l = deep + f.run(w, 130.0 + 190.0 * m, 0.45).0 * 0.8; rr = deep + g.run(r.next(), 320.0 - 190.0 * m, 0.45).0 * 0.8; }
            _ => { l = f.run(w, 180.0, 0.9).0 * 0.4; rr = g.run(r.next(), 180.0, 0.9).0 * 0.4; }
        }
        // Loops fade at the ends so they never click.
        let edge = (t * 400.0).min((n / RATE as f64 - t) * 60.0).clamp(0.0, 1.0);
        b[i] = [(l * edge) as f32, (rr * edge) as f32];
    }
}

fn hz(m: f64) -> f64 { 440.0 * 2f64.powf((m - 69.0) / 12.0) }
struct Song<'a> { b: &'a mut [[f32; 2]], wet: Vec<[f32; 2]>, r: Rng }
impl Song<'_> {
    fn add(&mut self, at: f64, len: f64, vol: f64, pan: f64, send: f64, mut f: impl FnMut(f64, &mut Rng) -> f64) {
        let a = (at * RATE as f64) as usize;
        for i in 0..(len * RATE as f64) as usize {
            if a + i >= self.b.len() { break; }
            let y = f(i as f64 / RATE as f64, &mut self.r) * vol;
            let o = [(y * (1.0 - pan)) as f32, (y * (1.0 + pan)) as f32];
            for c in 0..2 { self.b[a + i][c] += o[c]; self.wet[a + i][c] += o[c] * send as f32; }
        }
    }
    fn kick(&mut self, t: f64, v: f64) { let mut p = 0.0; self.add(t, 0.42, v, 0.0, 0.02, move |t, _| { p += TAU * (46.0 + 130.0 * (-t * 32.0).exp()) / RATE as f64; p.sin() * (-t * 8.5).exp() }); }
    fn snare(&mut self, t: f64, v: f64) { let mut f = Svf::default(); self.add(t, 0.26, v, 0.0, 0.25, move |t, r| f.run(r.next(), 2600.0, 0.9).1 * (-t * 17.0).exp() + (TAU * 185.0 * t).sin() * (-t * 26.0).exp() * 0.6); }
    fn hat(&mut self, t: f64, v: f64, open: bool) { let mut l = 0.0; self.add(t, if open { 0.3 } else { 0.06 }, v, 0.15, 0.05, move |t, r| { let x = r.next(); let y = x - l; l = x; y * (-t * if open { 13.0 } else { 70.0 }).exp() }); }
    fn piano(&mut self, t: f64, m: f64, len: f64, v: f64) { let f = hz(m); self.add(t, len + 1.2, v, (m - 64.0) / 90.0, 0.35, move |t, _| { let e = (t * 500.0).min(1.0) * (-t * (0.9 + f / 900.0)).exp() * if t > len { (-(t - len) * 6.0).exp() } else { 1.0 }; e * ((TAU * f * t).sin() + 0.45 * (TAU * f * 2.001 * t).sin() * (-t * 2.0).exp() + 0.18 * (TAU * f * 3.003 * t).sin() * (-t * 4.0).exp()) }); }
    fn pad(&mut self, t: f64, m: f64, len: f64, v: f64, bright: f64) { let f = hz(m); let mut s = Svf::default(); self.add(t, len + 0.8, v, ((m as i64 % 5) as f64 - 2.0) * 0.12, 0.45, move |t, _| { let e = (t / (len * 0.3).min(1.2)).min(1.0) * if t > len { 1.0 - (t - len) / 0.8 } else { 1.0 }; let w = |d: f64| { let p = (f * d * t).fract(); 2.0 * p - 1.0 }; s.run((w(1.0) + w(1.0042) + w(0.9961)) / 3.0, bright * (0.7 + 0.3 * (TAU * 0.13 * t).sin()), 1.2).0 * e }); }
    fn pluck(&mut self, t: f64, m: f64, v: f64, pan: f64) { let f = hz(m); let mut s = Svf::default(); self.add(t, 0.5, v, pan, 0.3, move |t, _| s.run(2.0 * (f * t).fract() - 1.0, 300.0 + 4200.0 * (-t * 13.0).exp(), 0.7).0 * (-t * 7.0).exp()); }
    fn bass(&mut self, t: f64, m: f64, len: f64, v: f64) { let f = hz(m); let mut s = Svf::default(); self.add(t, len, v, 0.0, 0.0, move |t, _| { let e = (t * 200.0).min(1.0) * ((len - t) * 60.0).clamp(0.0, 1.0); (s.run(2.0 * (f * t).fract() - 1.0, 260.0 + 500.0 * (-t * 6.0).exp(), 0.9).0 + (TAU * f * t).sin() * 0.7) * e }); }
    fn hit(&mut self, t: f64, v: f64) { let (mut p, mut s) = (0.0, Svf::default()); self.add(t, 1.8, v, 0.0, 0.5, move |t, r| { p += TAU * (42.0 + 70.0 * (-t * 16.0).exp()) / RATE as f64; ((p.sin() * 1.4).tanh() + s.run(r.next(), 700.0, 1.0).0 * (-t * 7.0).exp()) * (-t * 2.8).exp() }); }
}
fn music(d: &Sound, b: &mut [[f32; 2]]) {
    let beat = 60.0 / d.bpm;
    let bars = (d.seconds / (beat * 4.0)).round() as usize;
    // Chords as (root, minor).
    let prog: &[(i32, bool)] = match d.id { "music_piano" => &[(57, true), (53, false), (60, false), (55, false)], "music_epic" | "music_tension" => &[(50, true), (46, false), (53, false), (48, false)], "music_ambient" => &[(53, false), (57, true), (48, false), (55, false)], "music_upbeat" | "music_corporate" => &[(48, false), (55, false), (57, true), (53, false)], "music_house" => &[(57, true), (52, true), (53, false), (55, false)], "music_waltz" => &[(57, true), (50, true), (53, false), (52, true)], "music_dark" => &[(50, true), (50, true), (46, false), (45, true)], "music_arcade" => &[(48, false), (57, true), (53, false), (55, false)], "music_retro" => &[(52, true), (57, true), (50, false), (55, false)], "music_lofi" => &[(50, true), (55, false), (48, false), (57, true)], "music_synthwave" => &[(57, true), (53, false), (48, false), (55, false)], "music_trap" => &[(49, true), (49, true), (45, false), (47, false)], _ => &[(52, true), (48, false), (55, false), (50, false)] };
    let len = b.len();
    let mut s = Song { b, wet: vec![[0.0; 2]; len], r: Rng(0x1234567 ^ d.id.len() as u32) };
    for bar in 0..bars {
        let t = bar as f64 * beat * 4.0;
        let x = bar as f64 / bars as f64;
        let (root, minor) = prog[bar % 4];
        let third = root + if minor { 3 } else { 4 };
        let tri = [root as f64, third as f64, root as f64 + 7.0];
        let build = (x * 1.25).min(1.0);
        let ending = bar + 1 == bars;
        let bt = |k: f64| t + k * beat;
        match d.id {
            "music_piano" => { for (k, i) in [0usize, 1, 2, 1, 2, 1, 2, 1].iter().enumerate() { if !(ending && k > 0) { s.piano(bt(k as f64 * 0.5), tri[*i] + if k > 3 { 12.0 } else { 0.0 }, beat, 0.16); } } s.piano(t, root as f64 - 12.0, beat * 4.0, 0.2); if bar >= 4 { let mel = [12.0, 14.0, 7.0, 12.0][bar % 4]; s.piano(bt(1.0), root as f64 + mel + 12.0, beat * 1.5, 0.17); for n in tri { s.pad(t, n, beat * 4.0, 0.035 + 0.05 * x, 900.0); } } }
            "music_ambient" => { for n in tri { s.pad(t, n, beat * 4.0, 0.1, 650.0 + 300.0 * x); s.pad(t, n + 12.0, beat * 4.0, 0.045, 1400.0); } let k = (bar * 7 + 3) % 3; s.piano(bt(1.0 + (bar % 3) as f64), tri[k] + 24.0, beat * 2.0, 0.07); }
            "music_epic" | "music_cinematic" | "music_tension" => {
                for n in tri { s.pad(t, n, beat * 4.0, 0.06 + 0.07 * build, 500.0 + 2200.0 * build); }
                s.bass(t, root as f64 - 24.0, beat * 3.9, 0.12 + 0.12 * build);
                let from = if d.id == "music_cinematic" { bars / 3 } else { bars / 5 };
                if bar >= from && !ending { for k in 0..8 { let v = 0.1 + 0.11 * build; s.pluck(bt(k as f64 * 0.5), tri[[0, 2, 1, 2][k % 4]] + if k % 2 == 1 { 12.0 } else { 0.0 }, v, if k % 2 == 0 { -0.25 } else { 0.25 }); } }
                if bar >= bars / 2 || ending { s.hit(t, 0.4 + 0.25 * build); if !ending { s.kick(bt(1.5), 0.3); s.hit(bt(2.0), 0.3); if d.id != "music_cinematic" { for k in 0..4 { s.snare(bt(3.0 + k as f64 * 0.25), 0.08 + 0.05 * k as f64); } } } }
                if d.id == "music_tension" && !ending { for k in 0..16 { s.hat(bt(k as f64 * 0.25), 0.03 + 0.06 * build, false); } }
            }
            "music_lofi" => { for (i, n) in tri.iter().chain(&[root as f64 + if minor { 10.0 } else { 11.0 }]).enumerate() { s.piano(t + 0.012 * i as f64, *n, beat * 2.0, 0.11); s.piano(bt(2.5) + 0.012 * i as f64, *n, beat, 0.08); } s.bass(t, root as f64 - 12.0, beat * 1.4, 0.2); s.bass(bt(2.5), root as f64 - 12.0, beat, 0.17); if bar >= 2 && !ending { s.kick(t, 0.5); s.kick(bt(2.5), 0.42); s.snare(bt(1.0), 0.2); s.snare(bt(3.0), 0.2); for k in 0..8 { s.hat(bt(k as f64 * 0.5 + if k % 2 == 1 { 0.08 } else { 0.0 }), 0.05, false); } } }
            "music_trap" => { s.pad(t, tri[0], beat * 4.0, 0.06, 700.0); s.pad(t, tri[1], beat * 4.0, 0.05, 700.0); for k in [0.0, 0.75, 1.5, 2.25, 3.0, 3.5] { s.pluck(bt(k), tri[(k * 4.0) as usize % 3] + 24.0, 0.09, 0.2); } if bar >= 2 && !ending { s.kick(t, 0.6); s.kick(bt(1.75), 0.5); s.bass(t, root as f64 - 12.0, beat * 1.6, 0.34); s.bass(bt(1.75), root as f64 - 12.0, beat, 0.3); s.snare(bt(2.0), 0.36); for k in 0..16 { s.hat(bt(k as f64 * 0.25), 0.07, false); } if bar % 2 == 1 { for k in 0..6 { s.hat(bt(3.0 + k as f64 / 6.0), 0.08, false); } } } }
            "music_house" => { if !ending { for k in 0..4 { if bar >= 2 { s.kick(bt(k as f64), 0.55); } s.hat(bt(k as f64 + 0.5), 0.09, true); } } if bar >= 4 && !ending { s.snare(bt(1.0), 0.2); s.snare(bt(3.0), 0.2); } for k in [0.0, 0.75, 1.5, 2.5, 3.25] { if !ending || k == 0.0 { for n in tri { s.piano(bt(k), n + 12.0, beat * 0.3, 0.07); } } } for k in 0..8 { if k % 2 == 1 && !ending { s.bass(bt(k as f64 * 0.5), root as f64 - 12.0, beat * 0.4, 0.24); } } for n in tri { s.pad(t, n + 12.0, beat * 4.0, 0.03 + 0.03 * build, 1800.0); } }
            "music_waltz" => { for w in 0..2 { let t0 = w as f64 * 2.0; let third = 2.0 / 3.0; s.piano(bt(t0), root as f64 - 12.0, beat * 1.8, 0.18); if !ending { for k in 1..3 { for n in tri { s.piano(bt(t0 + third * k as f64), n, beat * 0.4, 0.07); } } } if bar >= 2 && !ending { let m = [[12.0, 19.0, 15.0], [14.0, 12.0, 7.0], [16.0, 14.0, 12.0], [11.0, 14.0, 19.0]][(bar + w) % 4]; for (k, n) in m.iter().enumerate() { if (bar + k) % 3 != 2 { s.piano(bt(t0 + third * k as f64), root as f64 + n, beat, 0.12); } } } } if bar >= 6 { for n in tri { s.pad(t, n + 12.0, beat * 4.0, 0.035, 1500.0); } } }
            "music_dark" => { s.pad(t, root as f64 - 12.0, beat * 4.0, 0.16, 380.0 + 300.0 * x); s.pad(t, tri[1], beat * 4.0, 0.05, 700.0); if bar % 2 == 0 { s.hit(t, 0.3 + 0.2 * build); } if bar >= 3 && !ending { s.piano(bt([1.0, 2.5, 3.0][bar % 3]), tri[(bar * 5) % 3] + 24.0, beat * 2.0, 0.06); } }
            "music_arcade" => { let sq = |s: &mut Song, at: f64, m: f64, len: f64, v: f64, pan: f64| { let f = hz(m); s.add(at, len, v, pan, 0.08, move |t, _| if (f * t).fract() < 0.25 { 1.0 } else { -0.33 } * (1.0 - t / len).max(0.0).sqrt() * (t * 600.0).min(1.0)); }; for k in 0..16 { if !ending || k == 0 { sq(&mut s, bt(k as f64 * 0.25), tri[k % 3] + 12.0 + if k % 8 > 3 { 12.0 } else { 0.0 }, beat * 0.22, 0.07, 0.25); } } for k in 0..8 { if !ending { s.bass(bt(k as f64 * 0.5), root as f64 - 12.0, beat * 0.4, 0.22); } } if bar >= 4 && !ending { let m = [[24.0, 19.0, 21.0, 16.0], [24.0, 26.0, 19.0, 21.0], [28.0, 26.0, 24.0, 19.0], [26.0, 23.0, 19.0, 23.0]][bar % 4]; for (k, n) in m.iter().enumerate() { sq(&mut s, bt(k as f64), root as f64 + n - if root > 52 { 12.0 } else { 0.0 }, beat * 0.8, 0.1, -0.2); } } if bar >= 2 && !ending { for k in 0..4 { s.kick(bt(k as f64), 0.4); s.hat(bt(k as f64 + 0.5), 0.07, false); } s.snare(bt(1.0), 0.2); s.snare(bt(3.0), 0.2); } }
            "music_retro" => { for k in [0.0, 0.75, 1.5, 2.0, 2.75, 3.5] { if !ending || k == 0.0 { s.bass(bt(k), root as f64 - 12.0 + if k == 1.5 || k == 3.5 { 12.0 } else { 0.0 }, beat * 0.42, 0.26); } } if !ending { for k in [0.5, 1.5, 2.25, 3.5] { for n in tri { s.pluck(bt(k), n + 12.0, 0.07, 0.25); } } for k in 0..16 { s.hat(bt(k as f64 * 0.25), if k % 4 == 2 { 0.08 } else { 0.035 }, k % 8 == 6); } if bar >= 2 { s.kick(t, 0.5); s.kick(bt(1.75), 0.35); s.kick(bt(2.5), 0.4); s.snare(bt(1.0), 0.24); s.snare(bt(3.0), 0.24); } } for n in tri { s.pad(t, n + 12.0, beat * 4.0, 0.04, 1500.0); } }
            _ => { // upbeat, corporate, synthwave
                let wave = d.id == "music_synthwave";
                for n in tri { s.pad(t, n, beat * 4.0, 0.06, if wave { 1500.0 } else { 1100.0 }); }
                for k in 0..8 { let n = if wave { root as f64 - 12.0 + if k % 2 == 1 { 12.0 } else { 0.0 } } else { root as f64 - 12.0 }; if (wave || k % 2 == 0) && !ending { s.bass(bt(k as f64 * 0.5), n, beat * 0.45, 0.22); } }
                for k in 0..8 { if !ending { s.pluck(bt(k as f64 * 0.5), tri[[0, 1, 2, 1, 2, 0, 1, 2][k]] + if wave { 24.0 } else { 12.0 }, 0.12, if k % 2 == 0 { -0.3 } else { 0.3 }); } }
                if bar >= 2 && !ending { for k in 0..4 { if d.id != "music_corporate" || k % 2 == 0 { s.kick(bt(k as f64), 0.5); } } s.snare(bt(1.0), 0.26); s.snare(bt(3.0), 0.26); for k in 0..8 { s.hat(bt(k as f64 * 0.5), 0.06, k % 4 == 3); } }
            }
        }
    }
    // Small stereo reverb: four damped combs per side.
    let wet = std::mem::take(&mut s.wet);
    for ch in 0..2 {
        for (k, d0) in [1423usize, 1777, 2131, 2557].iter().enumerate() {
            let d1 = d0 * 2 + ch * 41 + k;
            let mut line = vec![0f32; d1];
            let mut lp = 0f32;
            for i in 0..len { let y = line[i % d1]; lp += (y - lp) * 0.45; line[i % d1] = wet[i][ch] + lp * 0.8; s.b[i][ch] += y * 0.22; }
        }
    }
    let tail = (1.5 * RATE as f64) as usize;
    for i in 0..tail.min(len) { let k = i as f32 / tail as f32; for c in 0..2 { s.b[len - 1 - i][c] *= k; } }
}
