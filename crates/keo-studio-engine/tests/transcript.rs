//! The transcript: written once per file, kept through edits, corrected, cut from and turned into captions. Uses the computer's own voice.
#![cfg(target_os = "macos")]
use keo_studio_engine::dispatch;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Instant;

fn root() -> PathBuf { let d = std::env::temp_dir().join(format!("keo-words-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d }
fn ok(c: &str, a: Value) -> Value { dispatch(c, a.clone()).unwrap_or_else(|e| panic!("{c} {a}: {e}")) }
fn wait(v: Value) -> Value {
    let (id, t) = (v["task"].clone(), Instant::now());
    loop {
        let k = ok("status", json!({}))["tasks"].as_array().unwrap().iter().find(|t| t["id"] == id).cloned().unwrap();
        match k["state"].as_str().unwrap() { "done" => return k["result"].clone(), "running" => {} _ => panic!("{k}") }
        assert!(t.elapsed().as_secs() < 180, "{k}");
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
}
fn tracks() -> Vec<Value> { ok("state", json!({}))["project"]["sequences"][0]["tracks"].as_array().unwrap().clone() }
fn clips(kind: &str) -> Vec<Value> { tracks().into_iter().filter(|t| t["kind"] == kind).flat_map(|t| t["clips"].as_array().unwrap().clone()).collect() }
fn end(c: &Value) -> i64 { c["start"].as_i64().unwrap() + c["duration"].as_i64().unwrap() }
fn words(v: &Value) -> Vec<(u64, String, i64, i64)> { v["parts"].as_array().unwrap().iter().flat_map(|p| serde_json::from_value::<Vec<(u64, String, i64, i64)>>(p["words"].clone()).unwrap()).collect() }

#[test]
fn the_transcript_follows_the_edit() {
    std::env::set_var("KEO_DATA_DIR", root());
    if !std::env::var_os("KEO_MODELS_DIR").is_some_and(|d| PathBuf::from(d).join("speech.bin").exists()) { eprintln!("no speech model, skipped"); return; }
    let (say, video, bed) = (root().join("say.aiff"), root().join("talk.mp4"), root().join("bed.wav"));
    assert!(std::process::Command::new("say").args(["-r", "150", "-o"]).arg(&say).arg("Welcome to the garden. Today we plant tomatoes. Remember to water them every morning.").status().unwrap().success());
    keo_media::run(keo_media::ffmpeg().args(["-f", "lavfi", "-i", "testsrc2=s=320x180:r=30:d=9", "-i"]).arg(&say).args(["-af", "apad", "-shortest", "-c:v", "mpeg4", "-c:a", "aac", "-y"]).arg(&video)).unwrap();
    keo_media::run(keo_media::ffmpeg().args(["-f", "lavfi", "-i", "sine=f=220:d=9", "-y"]).arg(&bed)).unwrap();
    ok("new", json!({"name": "Words", "width": 640, "height": 360, "fps": 30, "path": root().join("words.keo")}));
    wait(ok("import", json!({"paths": [video], "start": 0})));
    let v = ok("transcript", json!({}));
    assert_eq!((v["parts"].as_array().unwrap().len(), v["todo"].as_array().unwrap().len()), (0, 1), "{v}");
    println!("{}", wait(ok("transcript_make", json!({"language": "en"}))));
    let v = ok("transcript", json!({}));
    let w = words(&v);
    let all = w.iter().map(|w| w.1.to_lowercase()).collect::<Vec<_>>().join(" ");
    println!("{w:?}");
    assert!(all.contains("garden") && all.contains("tomatoes") && all.contains("morning"), "{all}");
    assert!(w.windows(2).all(|x| x[0].2 <= x[1].2 && x[0].3 > x[0].2));
    // Correct a word.
    let g = w.iter().find(|x| x.1.to_lowercase().contains("garden")).unwrap();
    ok("transcript_fix", json!({"media": v["parts"][0]["media"], "index": g.0, "text": "Garden!"}));
    assert!(words(&ok("transcript", json!({}))).iter().any(|x| x.1 == "Garden!"));
    // Music runs under the sentence that is cut away.
    wait(ok("import", json!({"paths": [bed], "start": 0})));
    let long = clips("video")[0]["duration"].as_i64().unwrap();
    let (a, b) = (w.iter().find(|x| x.1.eq_ignore_ascii_case("today")).unwrap().2, w.iter().find(|x| x.1.eq_ignore_ascii_case("remember")).unwrap().2);
    let r = ok("transcript_cut", json!({"ranges": [[a, b]]}));
    assert!(r["message"].as_str().unwrap().starts_with("Cut 1 part"));
    let v2 = words(&ok("transcript", json!({})));
    let left = v2.iter().map(|w| w.1.to_lowercase()).collect::<Vec<_>>().join(" ");
    assert!(!left.contains("tomatoes") && left.contains("morning") && left.contains("garden"), "{left}");
    let film = clips("video");
    assert!(film.len() == 2 && end(&film[0]) == a && film[1]["start"] == a && end(&film[1]) == long - (b - a), "{film:?}");
    let music: Vec<Value> = clips("audio").into_iter().filter(|c| c["name"].as_str().unwrap().contains("bed")).collect();
    assert!(music.len() == 1 && music[0]["start"] == 0, "the music plays on");
    // One step back brings it all back.
    ok("undo", json!({}));
    assert_eq!(clips("video").len(), 1);
    ok("transcript_captions", json!({"style": "cap_box", "words": 5}));
    let t: Vec<String> = clips("video").into_iter().filter_map(|c| c["source"]["text"]["content"].as_str().map(str::to_string)).collect();
    assert!(t.len() >= 3 && t.join(" ").contains("Garden!"), "{t:?}");
    let f = root().join("words.srt");
    ok("transcript_save", json!({"path": f}));
    assert!(std::fs::read_to_string(&f).unwrap().contains(" --> "));
    // Voice and background on tracks of their own.
    let c = clips("video").into_iter().find(|c| c["source"]["type"] == "media").unwrap();
    let n = clips("audio").len();
    ok("edit", json!({"commands": [{"operation": "separate_audio", "clip_id": c["id"]}]}));
    let s = clips("audio");
    assert!(s.len() == n + 2 && s.iter().any(|c| c["audio"]["voice_isolation"] == true) && s.iter().any(|c| c["audio"]["background_only"] == true));
    assert!(clips("video").iter().find(|x| x["id"] == c["id"]).unwrap()["audio"]["muted"] == true);
    // The transcript is still there, once.
    assert_eq!(words(&ok("transcript", json!({}))).len(), w.len());
}
