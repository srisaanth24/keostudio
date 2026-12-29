//! Captions translated on this computer. Needs the speech files in KEO_MODELS_DIR and the translator's model at KEO_TRANSLATOR; skipped without them.
#![cfg(target_os = "macos")]
use keo_studio_engine::dispatch;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Instant;

fn root() -> PathBuf { let d = std::env::temp_dir().join(format!("keo-tongue-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d }
fn ok(c: &str, a: Value) -> Value { dispatch(c, a.clone()).unwrap_or_else(|e| panic!("{c} {a}: {e}")) }
fn wait(v: Value) -> Value {
    let (id, t) = (v["task"].clone(), Instant::now());
    loop {
        let k = ok("status", json!({}))["tasks"].as_array().unwrap().iter().find(|t| t["id"] == id).cloned().unwrap();
        match k["state"].as_str().unwrap() { "done" => return k["result"].clone(), "running" => {} _ => panic!("{k}") }
        assert!(t.elapsed().as_secs() < 300, "{k}");
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
}
fn shown() -> Vec<(i64, i64, String)> { ok("state", json!({}))["project"]["sequences"][0]["tracks"].as_array().unwrap().iter().filter(|t| t["hidden"] != true).flat_map(|t| t["clips"].as_array().unwrap().clone()).filter(|c| c["source"]["type"] == "text").map(|c| (c["start"].as_i64().unwrap(), c["duration"].as_i64().unwrap(), c["source"]["text"]["content"].as_str().unwrap().to_string())).collect() }
fn letters(s: &str, a: u32, b: u32) -> usize { s.chars().filter(|c| (a..b).contains(&(*c as u32))).count() }

#[test]
fn captions_change_language_without_the_internet() {
    std::env::set_var("KEO_DATA_DIR", root());
    let (Some(model), true) = (std::env::var_os("KEO_TRANSLATOR").map(PathBuf::from), std::env::var_os("KEO_MODELS_DIR").is_some_and(|d| PathBuf::from(d).join("keo-translate").exists())) else { eprintln!("no translator, skipped"); return; };
    // Without the model it says so and changes nothing.
    ok("new", json!({"name": "Tongues", "width": 640, "height": 360, "fps": 30, "path": root().join("t.keo")}));
    let srt = root().join("a.srt");
    std::fs::write(&srt, "1\n00:00:00,000 --> 00:00:01,000\nSo the server was\n\n2\n00:00:01,000 --> 00:00:02,000\nat one hundred percent.\n\n3\n00:00:02,000 --> 00:00:04,000\nDon't forget to subscribe!\n\n4\n00:00:06,000 --> 00:00:08,000\nThank you for watching.\n").unwrap();
    ok("srt_import", json!({"path": srt}));
    assert!(dispatch("translate_captions", json!({"language": "hi"})).unwrap_err().to_string().contains("offline translator"));
    let place = keo_local_ai::translate::Model::path();
    std::fs::create_dir_all(place.parent().unwrap()).unwrap(); std::os::unix::fs::symlink(model, &place).unwrap();
    assert!(ok("translator", json!({}))["ready"] == true && ok("translator_auto", json!({})).is_null());
    let first = shown();
    for (l, a, b) in [("hi", 0x900, 0x980), ("ta", 0xB80, 0xC00), ("ta-latn", 0x61, 0x7B), ("es", 0x61, 0x7B), ("ja", 0x3040, 0xA000), ("th", 0xE00, 0xE80)] {
        let t = Instant::now();
        let r = wait(ok("translate_captions", json!({"language": l})));
        let s = shown();
        println!("{l} {:.1}s {} {s:?}", t.elapsed().as_secs_f64(), r["message"]);
        assert_eq!(s.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), first.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), "same timing");
        assert!(s.iter().all(|x| letters(&x.2.to_lowercase(), a, b) > 0), "{l} {s:?}");
        ok("undo", json!({}));
        assert_eq!(shown(), first);
    }
    // Speech in one language, captions in another.
    let say = root().join("say.aiff");
    if !std::process::Command::new("say").args(["-v", "Lekha", "-o"]).arg(&say).arg("नमस्ते दोस्तों, आज हम टमाटर का सूप बनाएंगे। यह बहुत आसान है।").status().unwrap().success() { return; }
    ok("new", json!({"name": "Heard", "width": 640, "height": 360, "fps": 30, "path": root().join("h.keo")}));
    wait(ok("import", json!({"paths": [say], "start": 0})));
    for (into, want) in [("en", "soup"), ("es", "sopa")] {
        let t = Instant::now();
        let r = wait(ok("captions", json!({"language": "hi", "into": into})));
        let s = shown();
        println!("{into} {:.1}s {r} {s:?}", t.elapsed().as_secs_f64());
        assert!(s.iter().any(|x| x.2.to_lowercase().contains(want)), "{s:?}");
        ok("undo", json!({}));
    }
    wait(ok("captions", json!({"language": "hi"})));
    println!("own {:?}", shown());
    assert!(shown().iter().all(|x| letters(&x.2, 0x900, 0x980) > 0));
}
