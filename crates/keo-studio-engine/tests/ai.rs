//! On-device AI from end to end. Uses a picture of people and a voice that come with macOS, so nothing personal is in the project.
#![cfg(target_os = "macos")]
use keo_studio_engine::dispatch;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const PEOPLE: &str = "/System/Library/Photos/Resources/FlexAudio/e5fc4933-8a24-410e-9e4a-ec155980a389.jpg";
fn root() -> PathBuf { let d = std::env::temp_dir().join(format!("keo-ai-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d }
fn ok(c: &str, a: Value) -> Value { dispatch(c, a.clone()).unwrap_or_else(|e| panic!("{c} {a}: {e}")) }
fn wait(v: Value) -> Value {
    let (id, t) = (v["task"].as_str().or(v.as_str()).unwrap_or_else(|| panic!("no task in {v}")).to_string(), Instant::now());
    loop {
        let s = ok("status", json!({}));
        let k = s["tasks"].as_array().unwrap().iter().find(|t| t["id"] == id).cloned().unwrap_or_else(|| panic!("task {id} is gone"));
        if k["state"] == "done" { return k["result"].clone(); }
        assert!(k["state"] == "running", "{k}");
        assert!(t.elapsed() < Duration::from_secs(180), "too slow: {k}");
        std::thread::sleep(Duration::from_millis(50));
    }
}
fn clips(s: &Value) -> Vec<Value> { let p = &s["project"]; p["sequences"][0]["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap().clone()).collect() }
fn place(file: &Path) -> String { wait(ok("import", json!({"paths": [file], "start": 0}))); clips(&ok("state", json!({}))).last().unwrap()["id"].as_str().unwrap().into() }

#[test]
fn people_are_found_followed_and_hidden_and_speech_becomes_captions() {
    std::env::set_var("KEO_DATA_DIR", root());
    ok("set", json!({"key": "auto_proxies", "value": false}));
    if Path::new(PEOPLE).exists() {
        // The camera drifts across a photo, so the people move through the frame.
        let f = root().join("people.mp4");
        keo_media::run(keo_media::ffmpeg().args(["-loop", "1", "-i", PEOPLE, "-t", "2", "-r", "30", "-vf", "scale=1600:900:force_original_aspect_ratio=increase,crop=1280:720:'(iw-1280)*t/2':'(ih-720)/2',format=yuv420p", "-c:v", "mpeg4", "-q:v", "3", "-y"]).arg(&f)).unwrap();
        ok("new", json!({"name": "People", "width": 1080, "height": 1920}));
        let c = place(&f);
        let r = wait(ok("track", json!({"clip": c, "frame": 0})));
        println!("tracked: {r}");
        let k = clips(&ok("state", json!({}))).into_iter().find(|x| x["id"] == json!(c)).unwrap();
        assert_eq!(k["tracking"][0]["count"], 60);
        println!("{}", wait(ok("follow", json!({"clip": c}))));
        let k = clips(&ok("state", json!({}))).into_iter().find(|x| x["id"] == json!(c)).unwrap();
        assert!(k["fit"] == "cover" && k["transform"]["x"]["keyframes"].as_array().unwrap().len() >= 2, "{}", k["transform"]);
        println!("{}", wait(ok("hide_face", json!({"clip": c}))));
        assert!(clips(&ok("state", json!({}))).iter().any(|x| x["source"]["type"] == "adjustment" && x["masks"][0]["x"]["keyframes"].as_array().is_some_and(|v| !v.is_empty())));
        for _ in 0..3 { ok("undo", json!({})); }
        assert!(clips(&ok("state", json!({}))).iter().all(|x| x["tracking"].as_array().is_none_or(|t| t.is_empty())));
    }
    let f = root().join("talk.aiff");
    assert!(std::process::Command::new("say").args(["-v", "Samantha", "-o"]).arg(&f).arg("Welcome to the studio. Today we are going to edit a video together.").status().unwrap().success());
    ok("new", json!({"name": "Talk"}));
    place(&f);
    let t = Instant::now();
    println!("{} in {:?}", wait(ok("captions", json!({"words": 6}))), t.elapsed());
    let words: Vec<String> = clips(&ok("state", json!({}))).iter().filter(|c| c["source"]["type"] == "text").map(|c| c["source"]["text"]["content"].as_str().unwrap().to_string()).collect();
    println!("{words:?}");
    let all = words.join(" ").to_lowercase();
    assert!(words.len() >= 2 && all.contains("welcome to the studio") && all.contains("edit a video together"), "{all}");
    let _ = std::fs::remove_dir_all(root());
}
