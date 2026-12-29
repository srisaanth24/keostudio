//! Exports real files and reads them back.
use keo_core::Rational;
use keo_export::*;
use keo_timeline::{ops::apply, *};
use serde_json::{json, Value};
use std::sync::{Arc, Once};

fn dir() -> std::path::PathBuf { static O: Once = Once::new(); let d = std::env::temp_dir().join(format!("keo-export-{}", std::process::id())); O.call_once(|| { std::fs::create_dir_all(&d).unwrap(); std::env::set_var("KEO_DATA_DIR", d.join("data")); }); d }
fn project() -> Arc<Project> {
    let d = dir();
    let mut p = Project::new("x", ProjectSettings { width: 1280, height: 720, fps: Rational::new(30, 1), ..Default::default() });
    let tone = keo_audio::synth::file(keo_audio::synth::SOUNDS[0].id).unwrap();
    let mut m = keo_media::probe::probe(&tone.to_string_lossy()).unwrap();
    m["id"] = json!("tone"); m["name"] = json!("tone");
    p.media.push(serde_json::from_value(m).unwrap());
    let _ = d;
    let mut run = |v: Value| { p = apply(&p, &[serde_json::from_value(v).unwrap()]).unwrap().0; };
    run(json!({"operation":"add_solid","start":0,"duration":15,"color":"#d02040"}));
    run(json!({"operation":"add_solid","start":15,"duration":30,"color":"#2060c0"}));
    run(json!({"operation":"add_clip","media_id":"tone","start":0,"duration":45}));
    Arc::new(p)
}
fn info(path: &std::path::Path) -> Value { let o = keo_media::ffprobe().args(["-of", "json", "-show_streams", "-count_frames", "-show_format"]).arg(path).output().unwrap(); serde_json::from_slice(&o.stdout).unwrap() }
fn pixel(path: &std::path::Path, n: i64) -> [u8; 3] { let o = keo_media::ffmpeg().arg("-i").arg(path).args(["-vf", &format!("select=eq(n\\,{n}),scale=in_color_matrix=bt709,format=rgb24"), "-frames:v", "1", "-f", "rawvideo", "-"]).output().unwrap(); let i = o.stdout.len() / 6 * 3; [o.stdout[i], o.stdout[i + 1], o.stdout[i + 2]] }

#[test]
fn every_codec_writes_a_correct_file() {
    let p = project();
    assert!(formats().iter().any(|f| f.codec == Codec::H264));
    std::thread::scope(|s| for (codec, name, ext) in [(Codec::H264, "h264", "mp4"), (Codec::H265, "hevc", "mp4"), (Codec::Av1, "av1", "mp4"), (Codec::Prores, "prores", "mov")] {
        let p = p.clone();
        s.spawn(move || {
            let path = dir().join(format!("{name}.{ext}"));
            let o = Options { path: path.to_string_lossy().into(), codec, container: if ext == "mov" { Container::Mov } else { Container::Mp4 }, height: 720, ..Default::default() };
            export(&p, &p.active_sequence, &o, &mut |_, _| true).unwrap();
            let i = info(&path);
            let v = i["streams"].as_array().unwrap().iter().find(|s| s["codec_type"] == "video").unwrap().clone();
            assert_eq!((v["codec_name"].as_str().unwrap(), v["width"].as_i64().unwrap(), v["height"].as_i64().unwrap(), v["nb_read_frames"].as_str().unwrap(), v["r_frame_rate"].as_str().unwrap()), (name, 1280, 720, "45", "30/1"));
            assert_eq!(v["color_space"], "bt709", "{name}");
            assert!(i["streams"].as_array().unwrap().iter().any(|s| s["codec_type"] == "audio"));
            assert!((i["format"]["duration"].as_str().unwrap().parse::<f64>().unwrap() - 1.5).abs() < 0.06);
            for (n, want) in [(14, [0xd0, 0x20, 0x40]), (15, [0x20, 0x60, 0xc0])] { let c = pixel(&path, n); assert!(c.iter().zip(want).all(|(a, b)| (*a as i32 - b).abs() <= 6), "{name} frame {n}: {c:?}"); }
        });
    });
}
#[test]
fn queue_rate_change_cancel_and_safety() {
    let p = project();
    let path = dir().join("q24.mp4");
    let o = Options { path: path.to_string_lossy().into(), height: 360, fps: Some(Rational::new(24000, 1001)), audio: false, range: Some((0, 30)), ..Default::default() };
    let id = queue().add(p.clone(), &p.active_sequence, o.clone()).unwrap();
    assert!(queue().add(p.clone(), &p.active_sequence, o.clone()).is_err());
    let wait = |id: &str| loop { let j = queue().list().into_iter().find(|j| j.id == id).unwrap(); if !matches!(j.state, State::Waiting | State::Rendering) { break j; } std::thread::sleep(std::time::Duration::from_millis(20)); };
    let j = wait(&id);
    assert_eq!(j.state, State::Done, "{}", j.error);
    let i = info(&path);
    assert_eq!((i["streams"][0]["nb_read_frames"].as_str().unwrap(), i["streams"][0]["width"].as_i64().unwrap()), ("24", 640));
    // Cancelling leaves the earlier file alone and no partial file behind.
    let before = std::fs::read(&path).unwrap();
    assert!(matches!(export(&p, &p.active_sequence, &o, &mut |d, _| d < 3), Err(keo_core::KeoError::Cancelled)));
    assert_eq!(before, std::fs::read(&path).unwrap());
    assert!(!std::fs::read_dir(dir()).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with(".q24")));
    // Source media can never be the target.
    let mut bad = o.clone(); bad.path = p.media[0].path.clone();
    assert!(check(&p, &p.active_sequence, &bad).is_err());
    let mut big = o; big.height = 4320;
    assert!(check(&p, &p.active_sequence, &big).is_err());
    big.codec = Codec::H265;
    assert!(check(&p, &p.active_sequence, &big).is_ok());
}
#[test]
fn clip_animations_are_in_the_exported_file() {
    let mut p = (*project()).clone();
    let id = p.seq().tracks.iter().flat_map(|t| &t.clips).find(|c| c.start == 0 && matches!(c.source, ClipSource::Solid { .. })).unwrap().id.clone();
    for v in [json!({"operation":"set_animation","clip_id":id,"slot":"in","animation":{"kind":"slide_left","duration":7}}), json!({"operation":"set_animation","clip_id":id,"slot":"out","animation":{"kind":"grow","duration":7}})] { p = apply(&p, &[serde_json::from_value(v).unwrap()]).unwrap().0; }
    let path = dir().join("animated.mp4");
    let p = Arc::new(p);
    export(&p, &p.active_sequence, &Options { path: path.to_string_lossy().into(), height: 720, ..Default::default() }, &mut |_, _| true).unwrap();
    let red = |n: i64, x: usize, y: usize| { let o = keo_media::ffmpeg().arg("-i").arg(&path).args(["-vf", &format!("select=eq(n\\,{n}),format=rgb24"), "-frames:v", "1", "-f", "rawvideo", "-"]).output().unwrap(); o.stdout[(y * 1280 + x) * 3] };
    // It slides in from the right: the left edge fills last. It leaves by shrinking: the middle empties last.
    let v = [red(0, 20, 360), red(1, 1200, 360), red(7, 20, 360), red(14, 20, 20), red(13, 640, 360)];
    assert!(v[0] < 30 && v[1] > 190 && v[2] > 190 && v[3] < 30 && v[4] > 190, "{v:?}");
}

#[test]
fn a_gif_and_sound_alone_are_written() {
    let p = project();
    let gif = dir().join("loop.gif");
    export(&p, &p.active_sequence, &Options { path: gif.to_string_lossy().into(), codec: Codec::Gif, container: Container::Gif, height: 240, fps: Some(keo_core::Rational::new(10, 1)), ..Default::default() }, &mut |_, _| true).unwrap();
    let i = info(&gif);
    assert_eq!((i["streams"].as_array().unwrap().len(), i["streams"][0]["codec_name"].as_str().unwrap(), i["streams"][0]["nb_read_frames"].as_str().unwrap()), (1, "gif", "15"));
    let c = pixel(&gif, 2); assert!(c.iter().zip([0xd0, 0x20, 0x40]).all(|(a, b)| (*a as i32 - b).abs() <= 14), "{c:?}");
    for (ext, container, codec) in [("m4a", Container::M4a, "aac"), ("wav", Container::Wav, "pcm_s16le")] {
        let f = dir().join(format!("only.{ext}"));
        export(&p, &p.active_sequence, &Options { path: f.to_string_lossy().into(), codec: Codec::Sound, container, ..Default::default() }, &mut |_, _| true).unwrap();
        let i = info(&f);
        assert_eq!((i["streams"].as_array().unwrap().len(), i["streams"][0]["codec_name"].as_str().unwrap()), (1, codec));
        assert!((i["format"]["duration"].as_str().unwrap().parse::<f64>().unwrap() - 1.5).abs() < 0.08);
    }
}
