//! Uses a tone and a test picture. Every test starts with `dir()`, which switches them on, so no microphone or screen is opened.
//! Left out of release builds: the stand-ins do not exist there, and the test would open the real microphone.
#![cfg(debug_assertions)]
use keo_capture::{screen, wav::Wav, Mic, Shot};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn dir() -> PathBuf { std::env::set_var("KEO_TEST_CAPTURE", "1"); let d = std::env::temp_dir().join(format!("keo-capture-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d }
/// Sound as mono 48 kHz samples.
fn listen(f: &Path) -> Vec<f32> {
    let b = keo_media::run(keo_media::ffmpeg().arg("-i").arg(f).args(["-map", "0:a:0", "-af", "aresample=async=1:first_pts=0", "-ac", "1", "-ar", "48000", "-f", "f32le", "-"])).unwrap();
    b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()
}
fn first_loud(v: &[f32]) -> f64 { v.iter().position(|s| s.abs() > 0.1).expect("a beep") as f64 / 48000.0 }

#[test]
fn a_wav_is_readable_before_it_is_finished() {
    let f = dir().join("crash.wav");
    let mut w = Wav::new(&f, 48000, 2).unwrap();
    for _ in 0..30 { w.write(&vec![0.25; 9600]).unwrap(); }
    std::mem::forget(w); // The app is gone; nobody finishes the file.
    let v = listen(&f);
    assert!(v.len() > 48000 * 2, "only {} samples", v.len());
    // FFmpeg makes mono from two equal channels √2 louder.
    assert!((v[48000] - 0.25 * std::f32::consts::SQRT_2).abs() < 0.001, "{}", v[48000]);
}
#[test]
fn the_microphone_keeps_only_what_it_is_told_to() {
    let f = dir().join("voice.wav");
    let mut m = Mic::open(None, Some(&f)).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(m.seconds(), 0.0);
    m.keep();
    std::thread::sleep(Duration::from_millis(1500));
    assert!((m.seconds() - 1.5).abs() < 0.1, "{}", m.seconds());
    let t = m.stop().unwrap();
    assert!((t.seconds - 1.5).abs() < 0.1 && (t.loudest - 0.5).abs() < 0.01, "{t:?}");
    let v = listen(&f);
    assert!((v.len() as f64 / 48000.0 - t.seconds).abs() < 0.001);
    // The next beep starts one second after the microphone opened, 0.3 s of which was not kept.
    let quiet = v[4800 * 2..].to_vec();
    assert!((first_loud(&quiet) + 0.2 - 0.7).abs() < 0.06, "{}", first_loud(&quiet));
}
#[test]
fn a_screen_recording_ends_cleanly() {
    let f = dir().join("screen.mp4");
    let s = Shot::start(&f, screen::Look { screen: 1, pointer: true, clicks: false }).unwrap();
    let from = std::time::Instant::now();
    std::thread::sleep(Duration::from_millis(1500));
    let real = (s.stop().unwrap() - from).as_secs_f64();
    let p = keo_media::run(keo_media::ffprobe().args(["-show_entries", "format=duration:stream=width,height", "-of", "csv=p=0"]).arg(&f)).unwrap();
    let t = String::from_utf8(p).unwrap();
    assert!(t.contains("1280,720"), "{t}");
    let d: f64 = t.lines().last().unwrap().trim().parse().unwrap();
    // Starting takes 0.7 s, during which it is already recording, and the test picture is read 0.27 s ahead.
    assert!(d > real - 0.1 && d < real + 1.15, "{d} s for {real} s");
}
#[test]
fn a_recorder_that_fails_says_why() {
    let e = Shot::start(&dir().join("missing/all.mp4"), screen::Look { screen: 1, pointer: true, clicks: false }).map(|_| ()).unwrap_err().to_string();
    assert!(e.contains("could not be recorded"), "{e}");
}
#[test]
fn sound_lands_where_it_happened() {
    let d = dir();
    let (v, a) = (d.join("p.mp4"), d.join("s.wav"));
    keo_media::run(keo_media::ffmpeg().args(["-f", "lavfi", "-i", "testsrc2=s=320x180:r=30:d=4", "-c:v", "mpeg4", "-y"]).arg(&v)).unwrap();
    let mut w = Wav::new(&a, 48000, 1).unwrap();
    let s: Vec<f32> = (0..48000 * 4).map(|i| if (72000..76800).contains(&i) { (i as f32 * 0.0576).sin() * 0.6 } else { 0.0 }).collect();
    w.write(&s).unwrap(); w.finish().unwrap();
    // A beep 1.5 s into the sound.
    for (late, want) in [(0.0, 1.5), (0.4, 1.9), (-0.6, 0.9)] {
        let o = d.join(format!("j{late}.mp4"));
        screen::join(&v, &a, late, &o).unwrap();
        let got = first_loud(&listen(&o));
        assert!((got - want).abs() < 0.012, "late {late}: beep at {got}, wanted {want}");
    }
}
