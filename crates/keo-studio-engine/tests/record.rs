//! Recording into a project. A tone and a test picture stand in for the microphone and the screen.
//! Left out of release builds: the stand-ins do not exist there, and the test would open the real microphone.
#![cfg(debug_assertions)]
use keo_studio_engine::dispatch;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn root() -> PathBuf { let d = std::env::temp_dir().join(format!("keo-record-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d.canonicalize().unwrap() }
fn ok(c: &str, a: Value) -> Value { dispatch(c, a.clone()).unwrap_or_else(|e| panic!("{c} {a}: {e}")) }
fn task(id: &Value) -> Value { ok("status", json!({}))["tasks"].as_array().unwrap().iter().find(|t| t["id"] == *id).cloned().unwrap() }
fn end(v: &Value) -> Value { let t = Instant::now(); loop { let k = task(&v["task"]); if k["state"] != "running" { return k; } assert!(t.elapsed().as_secs() < 40, "{k}"); std::thread::sleep(Duration::from_millis(20)); } }
fn phase(p: &str) { let t = Instant::now(); loop { let n = ok("record_status", json!({})); if n["phase"] == p { return; } assert!(t.elapsed().as_secs() < 12, "waiting for {p}: {n}"); std::thread::sleep(Duration::from_millis(5)); } }
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }
fn tracks() -> Vec<Value> { let p = ok("state", json!({}))["project"].clone(); p["sequences"][0]["tracks"].as_array().unwrap().clone() }
fn clip(id: &Value) -> (Value, Value) { tracks().into_iter().find_map(|t| t["clips"].as_array().unwrap().iter().find(|c| c["id"] == *id).cloned().map(|c| (t.clone(), c))).expect("clip") }
fn files() -> Vec<String> { let d = root().join("projects"); let mut v = vec![]; fn walk(d: &std::path::Path, v: &mut Vec<String>) { for f in std::fs::read_dir(d).into_iter().flatten().flatten() { if f.path().is_dir() { walk(&f.path(), v); } else { v.push(f.file_name().to_string_lossy().into()); } } } walk(&d, &mut v); v.retain(|f| f.contains("ecording") || f.contains("Unfinished")); v.sort(); v }

#[test]
fn recording() {
    std::env::set_var("KEO_DATA_DIR", root().join("data"));
    std::env::set_var("KEO_TEST_CAPTURE", "1");
    std::fs::create_dir_all(root().join("projects")).unwrap();
    keo_provider::keys::use_memory();
    ok("set", json!({"key": "projects_folder", "value": root().join("projects")}));
    ok("new", json!({"name": "Film", "width": 1280, "height": 720, "fps": {"num": 30, "den": 1}}));
    // Music under the whole film, so the first sound track is taken.
    ok("add_sound", json!({"id": ok("library", json!({}))["sounds"].as_array().unwrap().iter().find(|s| s["name"] == "Clear Path").unwrap()["id"], "start": 0}));
    let music = tracks().iter().find(|t| t["clips"].as_array().unwrap().len() == 1).cloned().unwrap();

    let i = ok("record_info", json!({}));
    assert_eq!((&i["mic"], &i["screen"]), (&json!("ready"), &json!("ready")), "{i}");
    assert_eq!(i["mics"][0]["name"], "Test tone");
    ok("record_level", json!({"mic": "Test tone"}));

    // A voice, over the playing film.
    ok("loop", json!({"range": [0, 40]}));
    let v = ok("record_start", json!({"kind": "voice", "start": 60, "count": 0.3}));
    phase("counting"); phase("recording");
    assert_eq!(ok("status", json!({}))["playing"], true);
    assert_eq!(ok("busy", json!({}))["recording"], true);
    for (c, a) in [("record_start", json!({"kind": "voice"})), ("new", json!({"name": "Other"})), ("close", json!({}))] { assert!(dispatch(c, a).is_err(), "{c} during a recording"); }
    nap(1200);
    let l = ok("record_status", json!({})); assert!(l["seconds"].as_f64().unwrap() > 1.0, "{l}");
    ok("record_stop", json!({}));
    let k = end(&v); assert_eq!(k["state"], "done", "{k}"); assert_eq!(k["result"]["warn"], Value::Null, "{k}");
    let (t, c) = clip(&k["result"]["clip"]);
    assert_ne!(t["id"], music["id"], "it must not cover the music");
    assert_eq!(clip(&music["clips"][0]["id"]).1, music["clips"][0], "the music is untouched");
    let s = c["start"].as_i64().unwrap(); assert!((60..=75).contains(&s), "starts at {s}");
    let d = c["duration"].as_i64().unwrap(); assert!((32..=48).contains(&d), "{d} frames");
    assert_eq!(c["audio"]["is_voice"], true);
    let w = ok("status", json!({})); assert_eq!((&w["playing"], &w["frame"], &w["loop"]), (&json!(false), &json!(60), &json!([0, 40])), "the player is as it was");
    assert_eq!(ok("record_status", json!({})), Value::Null);
    // One step back removes it from the project; the file stays.
    ok("undo", json!({})); assert!(!tracks().iter().any(|t| t["clips"].as_array().unwrap().iter().any(|x| x["id"] == c["id"])));
    ok("redo", json!({}));
    // A second one at the same place gets a free track too.
    let v = ok("record_start", json!({"kind": "voice", "start": 60, "count": 0, "play": false})); phase("recording"); nap(500); ok("record_stop", json!({}));
    let k = end(&v); let (t2, c2) = clip(&k["result"]["clip"]); assert_ne!(t2["id"], t["id"]); assert_eq!(c2["start"], 60);
    assert_eq!(files(), ["Voice recording 2.wav", "Voice recording.wav"]);

    // Thrown away, while counting and while recording.
    for p in ["counting", "recording"] {
        let v = ok("record_start", json!({"kind": "voice", "count": if p == "counting" { 5.0 } else { 0.0 }, "play": false})); phase(p); nap(200); ok("record_cancel", json!({}));
        assert_eq!(end(&v)["state"], "cancelled");
    }
    let v = ok("record_start", json!({"kind": "screen", "count": 0})); phase("recording"); nap(300); ok("record_cancel", json!({})); assert_eq!(end(&v)["state"], "cancelled");
    assert_eq!(files().len(), 2, "{:?}", files());

    // The screen, with and without a voice, and without using the timeline.
    let v = ok("record_start", json!({"kind": "screen", "start": 30, "count": 0})); phase("recording"); nap(1500); ok("record_stop", json!({}));
    let k = end(&v); assert_eq!(k["state"], "done", "{k}"); assert_eq!(k["result"]["warn"], Value::Null, "{k}");
    let (t, c) = clip(&k["result"]["clip"]); assert_eq!((&t["kind"], &c["start"]), (&json!("video"), &json!(30)));
    let m = ok("state", json!({}))["project"]["media"].as_array().unwrap().iter().find(|m| m["id"] == k["result"]["media"]).cloned().unwrap();
    assert_eq!((&m["has_audio"], &m["width"], &m["fps"]), (&json!(true), &json!(1280), &json!(30.0)), "{m}");
    let before = tracks();
    let v = ok("record_start", json!({"kind": "screen", "sound": false, "place": false, "count": 0})); phase("recording"); nap(700); ok("record_stop", json!({}));
    let k = end(&v); assert_eq!((&k["state"], &k["result"]["clip"]), (&json!("done"), &Value::Null), "{k}"); assert_eq!(tracks(), before);
    assert_eq!(files(), ["Screen recording 2.mp4", "Screen recording.mp4", "Voice recording 2.wav", "Voice recording.wav"]);
    let _ = std::fs::remove_dir_all(root());
}
