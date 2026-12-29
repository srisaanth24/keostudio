//! The everyday tools that editors share: steadying, voice effects, GIFs and sound alone.
use keo_studio_engine::{blob, dispatch};
use serde_json::{json, Value};
use std::{path::PathBuf, time::{Duration, Instant}};

fn root() -> PathBuf { let d = std::env::temp_dir().join(format!("keo-basics-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d }
fn ok(c: &str, a: Value) -> Value { dispatch(c, a.clone()).unwrap_or_else(|e| panic!("{c} {a}: {e}")) }
fn wait(v: Value) -> Value {
    let (id, t) = (v["task"].as_str().expect("task").to_string(), Instant::now());
    loop {
        let s = ok("status", json!({}));
        let k = s["tasks"].as_array().unwrap().iter().find(|t| t["id"] == id).cloned().unwrap();
        match k["state"].as_str().unwrap() { "done" => return k["result"].clone(), "running" => {} _ => panic!("{k}") }
        assert!(t.elapsed().as_secs() < 100, "{k}");
        std::thread::sleep(Duration::from_millis(30));
    }
}
fn clips() -> Vec<Value> { let s = ok("state", json!({})); let p = &s["project"]; p["sequences"].as_array().unwrap().iter().find(|q| q["id"] == p["active_sequence"]).unwrap()["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap().clone()).collect() }
/// How much the picture changes from one frame to the next, on average.
fn unrest(tag: &str) -> f64 {
    let d = root().join(tag); std::fs::create_dir_all(&d).unwrap();
    for i in 0..40 { std::fs::write(d.join(format!("{i:03}.jpg")), blob("still", json!({"frame": 10 + i, "size": 640})).unwrap()).unwrap(); }
    let o = keo_media::ffmpeg().args(["-v", "error", "-i"]).arg(d.join("%03d.jpg")).args(["-vf", "crop=iw*0.6:ih*0.6,scale=192:108,format=gray", "-f", "rawvideo", "-"]).output().unwrap().stdout;
    let f: Vec<&[u8]> = o.chunks_exact(192 * 108).collect(); assert_eq!(f.len(), 40);
    f.windows(2).map(|w| w[0].iter().zip(w[1]).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / w[0].len() as f64).sum::<f64>() / 39.0
}

#[test]
fn the_basics_do_what_they_say() {
    std::env::set_var("KEO_DATA_DIR", root()); keo_provider::keys::use_memory();
    let v = root().join("shaky.mp4");
    // One detailed picture of soft blobs, seen by a hand that shakes.
    let (w, h, mut seed) = (960usize, 540usize, 7u32);
    let mut rnd = || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 16) as f64 / 65535.0 };
    let mut light = vec![0.0f64; w * h];
    for _ in 0..900 {
        let (cx, cy, r, v) = (rnd() * w as f64, rnd() * h as f64, 5.0 + rnd() * 16.0, rnd() * 220.0 - 110.0);
        for y in (cy - r * 2.0).max(0.0) as usize..((cy + r * 2.0) as usize).min(h) { for x in (cx - r * 2.0).max(0.0) as usize..((cx + r * 2.0) as usize).min(w) { light[y * w + x] += v * (-((x as f64 - cx).powi(2) + (y as f64 - cy).powi(2)) / (r * r)).exp(); } }
    }
    let rgba: Vec<u8> = light.iter().flat_map(|l| { let v = (120.0 + l).clamp(0.0, 255.0) as u8; [v, v, (v as f64 * 0.8) as u8, 255] }).collect();
    let pic = root().join("blobs.png"); std::fs::write(&pic, keo_render::png(&rgba, w as u32, h as u32).unwrap()).unwrap();
    keo_media::run(keo_media::ffmpeg().args(["-loop", "1", "-framerate", "30", "-i"]).arg(&pic).args(["-f", "lavfi", "-i", "aevalsrc='0.3*sin(2*PI*300*t)':s=48000:d=4", "-t", "4", "-vf", "crop=800:450:80+13*sin(n*1.3)+9*sin(n*0.63):45+11*sin(n*1.1+1)+7*cos(n*0.7),format=yuv420p", "-y"]).arg(&v)).unwrap();
    ok("new", json!({"name": "Basics", "width": 1280, "height": 720, "fps": {"num": 30, "den": 1}}));
    wait(ok("import", json!({"paths": [v], "start": 0})));
    let id = clips()[0]["id"].as_str().unwrap().to_string();

    let before = unrest("before");
    wait(ok("steady", json!({"clip": id, "strength": 0.6})));
    let after = unrest("after");
    assert!(after < before * 0.4, "the shake went from {before:.2} to {after:.2}");
    // Again replaces the first one, and undo takes it away.
    wait(ok("steady", json!({"clip": id, "strength": 1.0})));
    assert_eq!(clips()[0]["tracking"].as_array().unwrap().len(), 1);
    ok("undo", json!({})); ok("undo", json!({}));
    assert!(clips()[0]["tracking"].as_array().is_none_or(|t| t.is_empty()));

    ok("edit", json!({"commands": [{"operation": "set_audio", "clip_id": id, "audio": {"pitch": 40, "echo": 0.5, "reverb": 3, "through": "robot"}}]}));
    let a = clips()[0]["audio"].clone();
    assert_eq!((a["pitch"].clone(), a["echo"].clone(), a["reverb"].clone(), a["through"].clone()), (json!(12.0), json!(0.5), json!(1.0), json!("robot")));

    // An emoji is drawn in colour, next to letters of two other scripts.
    let made = ok("edit", json!({"commands": [{"operation": "add_text", "start": 0, "duration": 60, "text": {"content": "\u{1F525}", "size": 300.0}}]}));
    let png = root().join("emoji.png"); ok("save_frame", json!({"path": png, "frame": 30}));
    let o = keo_media::ffmpeg().args(["-v", "error", "-i"]).arg(&png).args(["-vf", "crop=60:60,scale=1:1:flags=area,format=rgb24", "-f", "rawvideo", "-"]).output().unwrap().stdout;
    assert!(o[0] > 150 && o[0] as i32 - o[2] as i32 > 60, "{o:?} {}", made["created"]);

    for (codec, container, ext) in [("gif", "gif", "gif"), ("sound", "m4a", "m4a"), ("sound", "wav", "wav")] {
        let to = ok("export_place", json!({"name": "Basics", "dir": root().to_string_lossy(), "ext": ext}));
        assert!(to.as_str().unwrap().ends_with(ext), "{to} {codec} {container}");
    }
}
