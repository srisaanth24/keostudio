//! Compare detected beats with the known tempo of the built-in music.
use keo_audio::{analyze, pcm, synth};
fn main() {
    for s in synth::SOUNDS.iter().filter(|s| s.category == "music") {
        let p = pcm::store().wait(&pcm::Variant::plain(&synth::file(s.id).unwrap().to_string_lossy())).unwrap();
        let b = analyze::beats(&p);
        let per = 60.0 / s.bpm;
        let off: Vec<f64> = b.beats.iter().map(|x| { let k = (x / per).fract(); if k > 0.5 { (k - 1.0) * per } else { k * per } }).collect();
        println!("{:18} true {:5} found {:6.2} worst offset {:.3}s", s.id, s.bpm, b.bpm, off.iter().fold(0.0f64, |m, v| m.max(v.abs())));
    }
}
