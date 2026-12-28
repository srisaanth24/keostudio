//! Rough handling: a long timeline, fast edits while playing, damaged files and a graphics driver that restarts.
use keo_studio_engine::{blob, dispatch};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn root() -> PathBuf { let d = std::env::temp_dir().join(format!("keo-stress-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d }
fn ok(c: &str, a: Value) -> Value { dispatch(c, a.clone()).unwrap_or_else(|e| panic!("{c} {}: {e}", a.to_string().chars().take(300).collect::<String>())) }
fn finish(v: Value) -> Value {
    let (id, t) = (v["task"].as_str().expect("task").to_string(), Instant::now());
    loop {
        let s = ok("status", json!({}));
        let k = s["tasks"].as_array().unwrap().iter().find(|t| t["id"] == id).cloned().unwrap();
        if k["state"] != "running" { return k; }
        assert!(t.elapsed().as_secs() < 240, "{k}");
        std::thread::sleep(Duration::from_millis(30));
    }
}
fn video(name: &str, w: u32, h: u32, secs: u32) -> String {
    let f = root().join(name);
    keo_media::run(keo_media::ffmpeg().args(["-f", "lavfi", "-i", &format!("testsrc2=s={w}x{h}:r=30:d={secs}"), "-f", "lavfi", "-i", &format!("sine=f=330:d={secs}"), "-c:v", "mpeg4", "-q:v", "5", "-c:a", "aac", "-shortest", "-y"]).arg(&f)).unwrap();
    f.to_string_lossy().into_owned()
}
fn clips(s: &Value) -> Vec<Value> { s["project"]["sequences"][0]["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap().clone()).collect() }
/// Newest picture: serial, width and height.
fn picture(after: u32, wait: u64) -> (u32, u32, u32) { let b = blob("frame", json!({"after": after, "wait": wait})).unwrap(); let u = |i: usize| u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap()); (u(0), u(2), u(3)) }
fn drawn(after: u32) -> u32 { let t = Instant::now(); loop { let (s, w, _) = picture(after, 200); if s != after && w > 0 { return s; } assert!(t.elapsed().as_secs() < 20, "the preview stopped: {}", ok("status", json!({}))); } }

#[test]
fn long_timelines_fast_edits_bad_files_and_lost_graphics() {
    std::env::set_var("KEO_DATA_DIR", root());
    keo_provider::keys::use_memory();
    ok("set", json!({"key": "auto_proxies", "value": false}));
    ok("set", json!({"key": "power", "value": "light"}));
    assert_eq!(ok("about", json!({}))["level"], "light");
    ok("new", json!({"name": "Stress", "width": 1280, "height": 720}));
    let good = video("good.mp4", 640, 360, 8);
    assert_eq!(finish(ok("import", json!({"paths": [good], "start": 0})))["state"], "done");
    let id = ok("state", json!({}))["project"]["media"][0]["id"].clone();

    // Damaged files are refused or shown as a problem. Nothing stops working.
    let bytes = std::fs::read(&good).unwrap();
    for (name, data) in [("empty.mp4", &[][..]), ("text.mp4", b"this is not a video".as_slice()), ("cut.mp4", &bytes[..bytes.len() / 3]), ("noise.mov", &bytes[bytes.len() / 2..])] {
        let f = root().join(name); std::fs::write(&f, data).unwrap();
        if let Ok(t) = dispatch("import", json!({"paths": [f], "start": 100000})) { if t["task"].is_string() { finish(t); } }
    }
    ok("seek", json!({"frame": 0}));
    let mut serial = drawn(0);

    // Six hundred clips on several tracks.
    let t = Instant::now();
    let mut c = vec![];
    for _ in 0..5 { c.push(json!({"operation": "add_track", "kind": "video"})); }
    ok("edit", json!({"commands": c}));
    let tracks: Vec<String> = ok("state", json!({}))["project"]["sequences"][0]["tracks"].as_array().unwrap().iter().filter(|t| t["kind"] == "video").map(|t| t["id"].as_str().unwrap().into()).collect();
    let add: Vec<Value> = (0..600).map(|i| json!({"operation": "add_clip", "media_id": id, "track_id": tracks[i % tracks.len()], "start": (i / tracks.len()) * 40, "duration": 40, "source_in": i % 150})).collect();
    ok("edit", json!({"commands": add}));
    let made = clips(&ok("state", json!({})));
    assert!(made.len() >= 600, "{}", made.len());
    println!("600 clips in {:.2} s", t.elapsed().as_secs_f64());

    // Jumping back and forth while it plays shows the new place each time.
    ok("seek", json!({"frame": 3000}));
    ok("play", json!({"on": true}));
    for f in [2400, 900, 2700, 60, 40, 1500, 0] {
        std::thread::sleep(Duration::from_millis(400));
        ok("seek", json!({"frame": f}));
        let t = Instant::now();
        let mut last = 0;
        loop {
            let b = blob("frame", json!({"after": last, "wait": 200})).unwrap();
            let u = |i: usize| i32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
            if u(2) > 0 && u(5) >= f && u(5) < f + 200 { break; }
            last = u(0) as u32;
            assert!(t.elapsed().as_secs() < 8, "no picture after jumping to {f}, last was {}", u(5));
        }
    }
    ok("play", json!({"on": false}));

    // Edit, undo and redo quickly while it plays.
    ok("seek", json!({"frame": 0}));
    ok("play", json!({"on": true}));
    let (t, mut seed, mut worst) = (Instant::now(), 7u64, 0.0f64);
    for i in 0..400 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let k = &made[(seed >> 33) as usize % made.len()]["id"];
        let c = match i % 8 {
            0 => json!({"operation": "split_clip", "clip_id": k, "frame": (seed >> 40) % 4000}),
            1 => json!({"operation": "remove_clips", "clip_ids": [k]}),
            2 => json!({"operation": "add_effect", "clip_id": k, "effect": "gaussian_blur"}),
            3 => json!({"operation": "duplicate_clips", "clip_ids": [k]}),
            4 => json!({"operation": "set_property", "clip_id": k, "property": "transform.scale", "value": 1.0 + (seed >> 60) as f64 / 10.0}),
            5 => json!({"operation": "set_clip", "clip_id": k, "options": {"crop": [0.1, 0.1, 0.2, 0.0]}}),
            _ => Value::Null,
        };
        let one = Instant::now();
        if c.is_null() { let _ = dispatch(if i % 8 == 6 { "undo" } else { "redo" }, json!({})); } else { let _ = dispatch("edit", json!({"commands": [c]})); }
        worst = worst.max(one.elapsed().as_secs_f64());
        if i % 25 == 0 { ok("seek", json!({"frame": (seed >> 45) % 3000})); }
        if i % 100 == 50 { keo_render::gpu::gpu().unwrap().lose(false); }
    }
    println!("400 edits in {:.2} s, slowest {:.0} ms", t.elapsed().as_secs_f64(), worst * 1000.0);
    assert!(worst < 2.0);
    serial = drawn(serial);
    ok("play", json!({"on": false}));

    // The driver restarts in the middle of an export and while the preview is used.
    let out = root().join("out.mp4");
    ok("export", json!({"options": {"path": out, "height": 360, "range": [0, 150]}}));
    let t = Instant::now();
    let mut hit = 0;
    loop {
        let j = ok("status", json!({}))["exports"].as_array().unwrap().last().unwrap().clone();
        if j["state"] == "done" { break; }
        assert!(j["state"] == "waiting" || j["state"] == "rendering", "{j}");
        if hit < 2 && j["done"].as_i64().unwrap() > 30 * (hit + 1) { keo_render::gpu::gpu().unwrap().lose(false); hit += 1; ok("seek", json!({"frame": hit * 20})); }
        assert!(t.elapsed().as_secs() < 240, "{j}");
        std::thread::sleep(Duration::from_millis(10));
    }
    let long = keo_project::asset(&out.to_string_lossy()).unwrap().duration;
    println!("export with {hit} restarts: {long:.2} s of video");
    assert!((long - 5.0).abs() < 0.2);
    ok("seek", json!({"frame": 33}));
    drawn(serial);
    let _ = std::fs::remove_dir_all(root());
}
