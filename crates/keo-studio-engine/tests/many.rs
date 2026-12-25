//! Large imports. In a file of its own because each test program has one open project.
use keo_studio_engine::dispatch;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn ok(c: &str, a: Value) -> Value { dispatch(c, a.clone()).unwrap_or_else(|e| panic!("{c} {a}: {e}")) }

/// Many files at once must not make the app wait.
#[test]
fn a_thousand_files() {
    let root: PathBuf = std::env::temp_dir().join(format!("keo-many-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::env::set_var("KEO_DATA_DIR", root.join("data"));
    ok("new", json!({"name": "Many", "width": 1280, "height": 720, "fps": {"num": 30, "den": 1}, "path": root.join("Many.keo")}));
    let one = root.join("one.jpg");
    keo_media::run(keo_media::ffmpeg().args(["-f", "lavfi", "-i", "testsrc=s=640x360", "-frames:v", "1", "-y"]).arg(&one)).unwrap();
    let d = root.join("many");
    std::fs::create_dir_all(&d).unwrap();
    for i in 0..1000 { let mut b = std::fs::read(&one).unwrap(); b.extend(format!("{i}").bytes()); std::fs::write(d.join(format!("photo {}{}.jpg", ["a", "b", "c", "d"][i % 4], i * 7)), b).unwrap(); }
    let t = Instant::now();
    let k = ok("import", json!({"paths": [d], "options": {"sequences": false}}));
    let mut worst = Duration::ZERO;
    while ok("status", json!({}))["tasks"].as_array().unwrap().iter().any(|x| x["id"] == k["task"] && x["state"] == "running") { let a = Instant::now(); ok("status", json!({})); ok("state", json!({})); worst = worst.max(a.elapsed()); std::thread::sleep(Duration::from_millis(50)); }
    assert_eq!(ok("state", json!({}))["project"]["media"].as_array().unwrap().len(), 1000);
    let a = Instant::now(); ok("media_index", json!({}));
    println!("1000 files in {:?}, slowest answer {worst:?}, index {:?}", t.elapsed(), a.elapsed());
    assert!(worst < Duration::from_millis(300));
}
