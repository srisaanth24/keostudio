use keo_audio::{analyze, listen, mixer::*, pcm::*, synth, RATE};
use keo_core::Rational;
use keo_timeline::*;
use serde_json::json;
use std::sync::{Arc, Once};

fn init() { static O: Once = Once::new(); O.call_once(|| std::env::set_var("KEO_DATA_DIR", std::env::temp_dir().join(format!("keo-audio-{}", std::process::id())))); }
fn project(files: &[(&str, f64)]) -> Project {
    let mut p = Project::new("a", ProjectSettings { fps: Rational::new(30, 1), ..Default::default() });
    for (i, (f, d)) in files.iter().enumerate() { p.media.push(serde_json::from_value(json!({"id": format!("a{i}"), "name": f, "path": f, "kind": "audio", "duration": d, "has_audio": true})).unwrap()); }
    p
}
fn cmd(p: &Project, v: serde_json::Value) -> (Project, String) { let (q, o) = apply(p, &[serde_json::from_value(v).unwrap()]).unwrap(); (q, o.created.first().cloned().unwrap_or_default()) }
use keo_timeline::ops::apply;
fn tone(hz: u32, secs: f64) -> String {
    init();
    let p = keo_core::data_dir().join(format!("t{hz}_{secs}.wav"));
    keo_media::run(keo_media::ffmpeg().args(["-f", "lavfi", "-i", &format!("sine=f={hz}:r=48000:d={secs}"), "-af", "volume=6", "-ac", "2", "-y"]).arg(&p)).unwrap();
    p.to_string_lossy().into()
}
fn rms(b: &[f32]) -> f32 { (b.iter().map(|x| x * x).sum::<f32>() / b.len() as f32).sqrt() }
fn pitch(b: &[f32]) -> f64 { let z = b.chunks(2).collect::<Vec<_>>().windows(2).filter(|w| w[0][0] <= 0.0 && w[1][0] > 0.0).count(); z as f64 * RATE as f64 / (b.len() / 2) as f64 }

#[test]
fn fades_speed_and_pitch() {
    let f = tone(440, 6.0);
    let (p, id) = cmd(&project(&[(&f, 6.0)]), json!({"operation":"add_clip","media_id":"a0","start":30}));
    let mut m = Mixer::new(&p, &p.active_sequence); m.prepare().unwrap();
    assert_eq!(rms(&m.mix(0, 4800)), 0.0);
    let base = rms(&m.mix(96000, 9600));
    assert!(base > 0.2);
    let (q, _) = cmd(&p, json!({"operation":"set_audio","clip_id":id,"audio":{"fade_in":30}}));
    let mut m = Mixer::new(&q, &q.active_sequence);
    assert!(rms(&m.mix(48000, 480)) < base * 0.05);
    let (q, _) = cmd(&p, json!({"operation":"set_speed","clip_id":id,"speed":0.5}));
    assert_eq!(q.seq().duration(), 30 + 360);
    let hz = pitch(&Mixer::new(&q, &q.active_sequence).mix(96000, 48000));
    assert!((hz - 440.0).abs() < 60.0, "pitch kept: {hz}");
    let (q, _) = cmd(&q, json!({"operation":"set_clip","clip_id":id,"options":{"preserve_pitch":false}}));
    let hz = pitch(&Mixer::new(&q, &q.active_sequence).mix(96000, 48000));
    assert!((hz - 220.0).abs() < 4.0, "pitch follows speed: {hz}");
}
#[test]
fn ducking_eq_and_solo() {
    let (v, u) = (tone(300, 3.0), tone(1000, 9.0));
    let (p, _) = cmd(&project(&[(&v, 3.0), (&u, 9.0)]), json!({"operation":"add_clip","media_id":"a0","start":90}));
    let (p, music) = cmd(&p, json!({"operation":"add_clip","media_id":"a1","start":0}));
    let t = p.seq().tracks[p.seq().find(&music).unwrap().0].id.clone();
    let (q, _) = cmd(&p, json!({"operation":"set_track","track_id":t,"options":{"ducking_db":18}}));
    let mut m = Mixer::new(&q, &q.active_sequence); m.prepare().unwrap();
    let mut lv = vec![];
    for i in 0..(9 * RATE as i64 / 1024) { m.mix(i * 1024, 1024); lv.push(m_duck(&m)); }
    let at = |s: f64| lv[(s * RATE as f64 / 1024.0) as usize];
    assert!(at(2.5) > 0.99 && at(4.5) < 0.2 && at(8.5) > 0.9, "{} {} {}", at(2.5), at(4.5), at(8.5));
    let (q, _) = cmd(&p, json!({"operation":"set_track","track_id":t,"options":{"solo":true}}));
    assert!((pitch(&Mixer::new(&q, &q.active_sequence).mix(4 * 48000, 48000)) - 1000.0).abs() < 5.0);
    let flat = rms(&Mixer::new(&p, &p.active_sequence).mix(48000, 24000));
    let (q, _) = cmd(&p, json!({"operation":"set_audio","clip_id":music,"audio":{"eq_mid":-18}}));
    assert!(rms(&Mixer::new(&q, &q.active_sequence).mix(48000, 24000)) < flat * 0.3);
}
#[test]
fn track_pan_levels_and_channels() {
    init();
    // The left side holds 300 Hz, the right side 1000 Hz.
    let f = keo_core::data_dir().join("two.wav");
    keo_media::run(keo_media::ffmpeg().args(["-f", "lavfi", "-i", "aevalsrc='0.4*sin(2*PI*300*t)|0.4*sin(2*PI*1000*t)':d=4:s=48000", "-y"]).arg(&f)).unwrap();
    let (p, id) = cmd(&project(&[(f.to_str().unwrap(), 4.0)]), json!({"operation":"add_clip","media_id":"a0","start":0}));
    let track = p.seq().tracks[p.seq().find(&id).unwrap().0].id.clone();
    let hear = |p: &Project| { let mut m = Mixer::new(p, &p.active_sequence); m.prepare().unwrap(); let b = m.mix(48000, 24000); let side = |i: usize| b.iter().skip(i).step_by(2).flat_map(|x| [*x, *x]).collect::<Vec<f32>>(); (side(0), side(1), m.levels[&track]) };
    let (l, r, _) = hear(&p);
    assert!((pitch(&l) - 300.0).abs() < 5.0 && (pitch(&r) - 1000.0).abs() < 5.0);
    for (how, a, b) in [("left", 300.0, 300.0), ("right", 1000.0, 1000.0), ("swap", 1000.0, 300.0)] {
        let (l, r, _) = hear(&cmd(&p, json!({"operation":"set_audio","clip_id":id,"audio":{"channels":how}})).0);
        assert!((pitch(&l) - a).abs() < 5.0 && (pitch(&r) - b).abs() < 5.0, "{how}");
    }
    let (l, r, _) = hear(&cmd(&p, json!({"operation":"set_audio","clip_id":id,"audio":{"channels":"both"}})).0);
    assert!(l == r && rms(&l) > 0.15);
    let (l, r, v) = hear(&cmd(&p, json!({"operation":"set_track","track_id":track,"options":{"pan":1.0}})).0);
    assert!(rms(&l) < 1e-4 && rms(&r) > 0.2 && v[0] < 1e-4 && (v[1] - 0.4).abs() < 0.02, "{v:?}");
}
fn m_duck(m: &Mixer) -> f32 { m.duck_gain() }
#[test]
fn finds_beats_and_pauses() {
    init();
    let f = synth::file("music_upbeat").unwrap().to_string_lossy().into_owned();
    let pcm = store().wait(&Variant::plain(&f)).unwrap();
    let b = analyze::beats(&pcm);
    assert!((b.bpm - 120.0).abs() < 2.0 || (b.bpm - 60.0).abs() < 1.0, "{}", b.bpm);
    let out = keo_core::data_dir().join("pause.wav");
    keo_media::run(keo_media::ffmpeg().args(["-f", "lavfi", "-i", "aevalsrc='0.5*sin(2*PI*300*t)*(lt(t,2)+between(t,4,6))':d=7:s=48000", "-y"]).arg(&out)).unwrap();
    let r = analyze::active_ranges(&store().wait(&Variant::plain(&out.to_string_lossy())).unwrap(), -30.0, 0.5, 0.1);
    assert_eq!(r.len(), 2);
    assert!((r[1].0 - 3.9).abs() < 0.06 && (r[0].1 - 2.1).abs() < 0.06, "{r:?}");
}
#[test]
fn cleanup_and_wav() {
    init();
    let noisy = keo_core::data_dir().join("noisy.wav");
    keo_media::run(keo_media::ffmpeg().args(["-f", "lavfi", "-i", "anoisesrc=d=3:a=0.05:r=48000", "-ac", "2", "-y"]).arg(&noisy)).unwrap();
    let path = noisy.to_string_lossy().into_owned();
    let lvl = |v: Variant| { let p = store().wait(&v).unwrap(); let b: Vec<f32> = (48000..96000).flat_map(|i| p.at(i)).collect(); rms(&b) };
    let raw = lvl(Variant::plain(&path));
    assert!(lvl(Variant { path: path.clone(), noise_reduction: 100, voice_isolation: false, background: false }) < raw * 0.5);
    assert!(lvl(Variant { path: path.clone(), noise_reduction: 0, voice_isolation: true, background: false }) < raw * 0.5);
    let (p, _) = cmd(&project(&[(&path, 3.0)]), json!({"operation":"add_clip","media_id":"a0","start":0}));
    let out = keo_core::data_dir().join("mix.wav");
    write_wav(&Arc::new(p.clone()), &p.active_sequence, 0, 90, &out, &|| false).unwrap();
    assert_eq!(std::fs::metadata(&out).unwrap().len(), 44 + 3 * 48000 * 4);
}
#[test]
fn every_library_sound_renders() {
    init();
    std::thread::scope(|s| for d in synth::SOUNDS.chunks(7) { s.spawn(move || for x in d { let f = synth::file(x.id).unwrap(); let p = store().wait(&Variant::plain(&f.to_string_lossy())).unwrap(); let b: Vec<f32> = (0..p.frames).step_by(11).flat_map(|i| p.at(i)).collect(); assert!(rms(&b) > 0.003, "{} is silent", x.id); assert!((p.frames as f64 / RATE as f64 - x.seconds).abs() < 0.05); }); });
}

/// A computer voice over music: the background keeps the music and loses most of the voice, and voice plus background is the whole again.
#[cfg(target_os = "macos")]
#[test]
fn voice_and_background_come_apart() {
    init();
    let d = keo_core::data_dir();
    let (say, voice, bed, mix) = (d.join("v.aiff"), d.join("v.wav"), d.join("bed.wav"), d.join("vb.wav"));
    if !std::process::Command::new("say").arg("-o").arg(&say).arg("Every morning we open the shop, sweep the floor and put the kettle on before anyone arrives.").status().is_ok_and(|s| s.success()) { return; }
    let ff = |a: &[&str], i: &[&std::path::Path], o: &std::path::Path| { let mut c = keo_media::ffmpeg(); for x in i { c.arg("-i").arg(x); } keo_media::run(c.args(a).args(["-ar", "48000", "-ac", "2", "-y"]).arg(o)).unwrap(); };
    ff(&["-af", "volume=0.8,adelay=1000:all=1,apad=pad_dur=1"], &[&say], &voice);
    let song = synth::file("music_upbeat").unwrap();
    ff(&["-af", "volume=0.35", "-t", "7"], &[&song], &bed);
    ff(&["-filter_complex", "[0][1]amix=inputs=2:normalize=0:duration=shortest"], &[&voice, &bed], &mix);
    let get = |p: &std::path::Path, b: bool| store().wait(&Variant { background: b, ..Variant::plain(&p.to_string_lossy()) }).unwrap();
    let (v, m) = (get(&voice, false), get(&bed, false));
    let level = |p: &keo_audio::pcm::Pcm| { let b: Vec<f32> = (48000 * 5 / 4..48000 * 5).step_by(3).flat_map(|i| p.at(i)).collect(); rms(&b) };
    // Alone, the voice nearly disappears and the music stays.
    let (gone, kept) = (level(&get(&voice, true)) / level(&v), level(&get(&bed, true)) / level(&m));
    eprintln!("voice left {:.1} dB, music left {:.1} dB", 20.0 * gone.log10(), 20.0 * kept.log10());
    assert!(gone < 0.32 && kept > 0.55, "{gone} {kept}");
    // Still in time: the background of the mix lines up with the music.
    let b = get(&mix, true);
    let fit = |o: i64| (48000..48000 * 5).step_by(5).map(|i| (b.at(i + o)[0] * m.at(i)[0]) as f64).sum::<f64>();
    let best = (-600..600).step_by(4).max_by(|a, b| fit(*a).total_cmp(&fit(*b))).unwrap();
    assert!(best.abs() <= 8, "off by {best}");
    assert_eq!(b.frames, get(&mix, false).frames);
}

#[cfg(target_os = "macos")]
#[test]
fn tells_speech_music_noise_and_silence_apart() {
    init();
    let d = keo_core::data_dir();
    let voice = d.join("say.aiff");
    let r = std::process::Command::new("say").args(["-o"]).arg(&voice).arg("Welcome back to the workshop. Today we are going to build a small wooden table, and I will show you every single step along the way so that you can follow at home.").status().unwrap();
    assert!(r.success());
    let hear = |p: &std::path::Path| listen::listen(&store().wait(&Variant::plain(&p.to_string_lossy())).unwrap(), 1.0, &|_| true).unwrap();
    let total = |v: &[(f64, f64)]| v.iter().map(|r| r.1 - r.0).sum::<f64>();
    let v = hear(&voice);
    assert!(total(&v.speech) > 6.0 && total(&v.music) < 1.0, "{v:?}");
    let list: Vec<_> = synth::SOUNDS.iter().filter(|s| s.category != "sfx").collect();
    let wrong: Vec<String> = std::thread::scope(|t| list.chunks(4).map(|c| t.spawn(move || c.iter().filter_map(|x| {
        let m = hear(&synth::file(x.id).unwrap());
        let (mu, sp) = (total(&m.music) / x.seconds, total(&m.speech) / x.seconds);
        ((x.category == "music" && mu < 0.5) || (x.category == "ambient" && mu > 0.3) || sp > 0.1).then(|| format!("{} music {mu:.2} speech {sp:.2}", x.id))
    }).collect::<Vec<_>>())).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().unwrap()).collect());
    assert!(wrong.is_empty(), "{wrong:?}");
    // Talking over quiet music and in rain is still talking.
    for (bed, g) in [("music_upbeat", 0.15), ("rain", 0.4)] {
        let f = d.join(format!("{bed}_talk.wav"));
        keo_media::run(keo_media::ffmpeg().arg("-i").arg(&voice).arg("-i").arg(synth::file(bed).unwrap()).args(["-filter_complex", &format!("[1]volume={g}[b];[0]aresample=48000,volume=1.6[a];[a][b]amix=2:duration=first:normalize=0"), "-y"]).arg(&f)).unwrap();
        let m = hear(&f); assert!(total(&m.speech) > 5.0, "{bed} {m:?}");
    }
    let mix = d.join("mix.wav");
    keo_media::run(keo_media::ffmpeg().args(["-f", "lavfi", "-i", "anoisesrc=d=5:c=pink:a=0.2:r=48000", "-f", "lavfi", "-i", "anullsrc=r=48000:cl=mono:d=3", "-f", "lavfi", "-i", "sine=f=300:r=48000:d=2,volume=40", "-filter_complex", "[0][1][2]concat=n=3:v=0:a=1", "-y"]).arg(&mix)).unwrap();
    let x = listen::listen(&store().wait(&Variant::plain(&mix.to_string_lossy())).unwrap(), std::f32::consts::SQRT_2, &|_| true).unwrap();
    assert!(total(&x.noise) > 3.5 && total(&x.speech) < 0.6, "{x:?}");
    assert!((total(&x.silence) - 3.0).abs() < 0.3 && x.clips > 0 && x.peak_db > -0.1 && x.clipped[0] > 7.9, "{x:?}");
}

/// Bursts like syllables: noise that comes and goes irregularly.
fn babble(name: &str, seed: u64, secs: f64, change: impl Fn(usize, f32) -> f32) -> std::path::PathBuf {
    init();
    let (mut r, n) = (seed, (secs * RATE as f64) as usize);
    let mut next = || { r ^= r << 13; r ^= r >> 7; r ^= r << 17; (r >> 40) as f32 / (1u32 << 24) as f32 };
    let (mut v, mut level, mut left, mut low) = (Vec::with_capacity(n * 4), 0f32, 0usize, 0f32);
    for i in 0..n {
        if left == 0 { left = 2400 + (next() * 14000.0) as usize; level = if next() < 0.35 { 0.0 } else { 0.1 + next() * 0.5 }; }
        left -= 1; low += ((next() * 2.0 - 1.0) * level - low) * 0.3;
        v.extend(change(i, low).to_le_bytes());
    }
    let (raw, out) = (keo_core::data_dir().join(format!("{name}.f32")), keo_core::data_dir().join(format!("{name}.wav")));
    std::fs::create_dir_all(keo_core::data_dir()).unwrap();
    std::fs::write(&raw, v).unwrap();
    keo_media::run(keo_media::ffmpeg().args(["-f", "f32le", "-ar", "48000", "-ac", "1", "-i"]).arg(&raw).args(["-c:a", "pcm_f32le", "-ac", "2", "-y"]).arg(&out)).unwrap();
    out
}
#[test]
fn loudness_agrees_with_ffmpeg() {
    for (name, f) in [("talk", babble("talk", 77, 20.0, |i, x| if i > 480000 { x * 0.2 } else { x })), ("tone", tone(997, 5.0).into())] {
        let s = store().wait(&Variant::plain(&f.to_string_lossy())).unwrap();
        let (l, peak) = analyze::loudness(&s, 0.0, 1e9).unwrap();
        let o = keo_media::ffmpeg().args(["-loglevel", "info", "-i"]).arg(&f).args(["-af", "ebur128=peak=sample", "-f", "null", "-"]).output().unwrap();
        let t = String::from_utf8_lossy(&o.stderr).to_string();
        let read = |k: &str| t.rsplit(k).next().unwrap().split_whitespace().next().unwrap().parse::<f64>().unwrap();
        println!("{name}: {l:.2} LUFS, peak {peak:.2}; FFmpeg {} and {}", read("I:"), read("Peak:"));
        assert!((l - read("I:")).abs() < 0.15 && (peak - read("Peak:")).abs() < 0.15, "{name}");
    }
    let quiet = babble("nothing", 5, 3.0, |_, _| 0.0);
    assert!(analyze::loudness(&store().wait(&Variant::plain(&quiet.to_string_lossy())).unwrap(), 0.0, 9.0).is_none());
}
#[test]
fn two_recordings_of_one_sound_are_lined_up() {
    let open = |f: std::path::PathBuf| store().wait(&Variant::plain(&f.to_string_lossy())).unwrap();
    // The camera is far away: quieter, duller, with hiss and an echo. The recorder is close.
    let cam = open(babble("cam", 901, 40.0, { let s = std::cell::RefCell::new((vec![0f32; 4800], 0f32, 7u32)); move |i, x| { let mut s = s.borrow_mut(); let e = s.0[i % 4800]; s.0[i % 4800] = x; s.1 += (x * 0.25 + e * 0.12 - s.1) * 0.2; s.2 = s.2.wrapping_mul(1664525).wrapping_add(1013904223); s.1 + (s.2 >> 8) as f32 / 16777216.0 * 0.012 } }));
    let whole = babble("near", 901, 40.0, |_, x| x);
    for (from, len, want) in [(7.3, 20.0, -7.3), (0.0, 40.0, 0.0)] {
        let f = keo_core::data_dir().join(format!("near{from}.wav"));
        keo_media::run(keo_media::ffmpeg().args(["-ss", &from.to_string(), "-t", &len.to_string(), "-i"]).arg(&whole).arg("-y").arg(&f)).unwrap();
        let b = open(f);
        let t = std::time::Instant::now();
        let d = analyze::lag(&cam, &b).expect("the same sound");
        println!("{d} s, {:?}", t.elapsed());
        assert!((d - want).abs() < 0.012, "{d}, wanted {want}");
        assert!((analyze::lag(&b, &cam).unwrap() + want).abs() < 0.012);
    }
    let other = open(babble("other", 4242, 30.0, |_, x| x));
    assert_eq!(analyze::lag(&cam, &other), None, "different sounds");
    assert_eq!(analyze::lag(&cam, &open(babble("still", 5, 9.0, |_, _| 0.0))), None);
}
