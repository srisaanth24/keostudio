//! The engine as the interface uses it: commands in, project out.
use keo_studio_engine::{blob, dispatch, tools};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn root() -> PathBuf { let d = std::env::temp_dir().join(format!("keo-engine-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d }
fn setup() { static O: std::sync::Once = std::sync::Once::new(); O.call_once(|| { std::env::set_var("KEO_DATA_DIR", root()); keo_provider::keys::use_memory(); }); }
fn ok(c: &str, a: Value) -> Value { dispatch(c, a.clone()).unwrap_or_else(|e| panic!("{c} {a}: {e}")) }
fn wait(v: Value) -> Value {
    let id = v["task"].as_str().expect("task").to_string();
    let t = Instant::now();
    loop {
        let s = ok("status", json!({}));
        let k = s["tasks"].as_array().unwrap().iter().find(|t| t["id"] == id).cloned().unwrap();
        match k["state"].as_str().unwrap() { "done" => return k["result"].clone(), "running" => {} _ => panic!("{k}") }
        assert!(t.elapsed().as_secs() < 100, "{k}");
        std::thread::sleep(Duration::from_millis(30));
    }
}
fn media(name: &str, args: &[&str]) -> String {
    let f = root().join(name);
    if !f.exists() { let mut c = keo_media::ffmpeg(); c.args(args).arg("-y").arg(&f); keo_media::run(&mut c).unwrap(); }
    f.to_string_lossy().into_owned()
}
fn clips(s: &Value) -> Vec<Value> { let p = &s["project"]; p["sequences"].as_array().unwrap().iter().find(|q| q["id"] == p["active_sequence"]).unwrap()["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap().clone()).collect() }
fn edit(c: Value) -> Value { ok("edit", json!({"commands": c})) }

#[test]
fn a_whole_editing_session() {
    setup();
    let s = ok("new", json!({"name": "Test", "width": 1280, "height": 720, "fps": {"num": 30, "den": 1}}));
    assert_eq!((s["dirty"].clone(), s["open"].clone()), (json!(false), json!(true)));
    // Three colours, with sound that pauses in the middle.
    let v = media("shots.mp4", &["-f", "lavfi", "-i", "testsrc2=s=1280x720:r=30:d=2", "-f", "lavfi", "-i", "mandelbrot=s=1280x720:r=30,trim=duration=2,hue=h=120", "-f", "lavfi", "-i", "color=c=orange:s=1280x720:r=30:d=2", "-f", "lavfi", "-i", "aevalsrc='0.4*sin(440*2*PI*t)*(lt(t,2)+gt(t,4))':d=6:s=48000", "-filter_complex", "[0][1][2]concat=n=3:v=1:a=0,format=yuv420p[v]", "-map", "[v]", "-map", "3:a", "-c:v", "h264_videotoolbox", "-b:v", "6M", "-c:a", "aac"]);
    let r = wait(ok("import", json!({"paths": [v], "start": 0})));
    assert_eq!((r["added"].clone(), r["errors"].clone()), (json!(1), json!([])));
    let s = ok("state", json!({}));
    let c = clips(&s);
    assert_eq!((c.len(), c[0]["duration"].clone(), s["dirty"].clone()), (1, json!(180), json!(true)));
    let id = c[0]["id"].as_str().unwrap().to_string();

    // Smart tools become ordinary, undoable edits.
    let m = wait(ok("scenes", json!({"clip": id})));
    let shots = clips(&ok("state", json!({})));
    assert_eq!(shots.iter().map(|c| c["start"].as_i64().unwrap()).collect::<Vec<_>>(), [0, 60, 120], "{m}");
    ok("undo", json!({}));
    wait(ok("silence", json!({"clips": [id], "pause": 0.5, "padding": 0.1})));
    let d: i64 = clips(&ok("state", json!({}))).iter().map(|c| c["duration"].as_i64().unwrap()).sum();
    assert!((120..=135).contains(&d), "{d}");
    ok("undo", json!({}));
    assert_eq!(clips(&ok("state", json!({}))).len(), 1);
    wait(ok("auto_color", json!({"clips": [id]})));
    assert_ne!(clips(&ok("state", json!({})))[0]["grade"]["vibrance"], json!(0.0));

    // Music, beats and cutting to them.
    let s = ok("add_sound", json!({"id": "music_epic", "start": 0, "duration": 180}));
    let music = s["created"][0].as_str().unwrap().to_string();
    ok("edit", json!({"commands": [{"operation": "split_clip", "clip_id": id, "frame": 50}]}));
    let v: Vec<Value> = clips(&ok("state", json!({}))).iter().filter(|c| c["id"] != music.as_str()).map(|c| c["id"].clone()).collect();
    wait(ok("beat_sync", json!({"clips": v, "music": music, "every": 2})));
    let end = clips(&ok("state", json!({}))).iter().find(|c| c["id"] == id).unwrap()["duration"].as_i64().unwrap();
    assert!((end - 45).abs() <= 2 || (end - 60).abs() <= 2, "beat at 120 BPM every 2: {end}");

    // Copy, paste, saved looks, freeze frame.
    ok("copy", json!({"clips": [id]}));
    let s = ok("paste", json!({"start": 400}));
    let pasted = s["created"][0].clone();
    ok("edit", json!({"commands": [{"operation": "add_effect", "clip_id": id, "effect": "vignette"}]}));
    let l = ok("look_save", json!({"clip": id, "name": "Mine"}));
    ok("look_apply", json!({"id": l[0]["id"], "clips": [pasted]}));
    assert_eq!(clips(&ok("state", json!({}))).iter().find(|c| c["id"] == pasted).unwrap()["effects"][0]["kind"], "vignette");
    let before = clips(&ok("state", json!({}))).len();
    ok("freeze", json!({"clip": pasted, "frame": 410, "seconds": 1.0}));
    assert_eq!(clips(&ok("state", json!({}))).len(), before + 2);

    // Preview pictures and playback that keeps time.
    ok("seek", json!({"frame": 10}));
    let t = Instant::now();
    let mut f = vec![];
    let at = |f: &[u8], i: usize| i32::from_le_bytes(f[i * 4..i * 4 + 4].try_into().unwrap());
    while t.elapsed().as_secs() < 5 { f = blob("frame", json!({"after": 0})).unwrap(); if f.len() > 40 && at(&f, 5) == 10 { break; } }
    assert_eq!((f.len(), at(&f, 5)), (40 + (at(&f, 2) * at(&f, 3) * 4) as usize, 10));
    ok("volume", json!({"value": 0.0}));
    ok("seek", json!({"frame": 0}));
    ok("play", json!({"on": true}));
    // Opening the sound device can take a moment.
    let t = Instant::now();
    while ok("status", json!({}))["frame"].as_i64().unwrap() < 3 { assert!(t.elapsed().as_secs() < 10); std::thread::sleep(Duration::from_millis(10)); }
    let a = ok("status", json!({}))["frame"].as_i64().unwrap();
    std::thread::sleep(Duration::from_millis(1000));
    let b = ok("status", json!({}))["frame"].as_i64().unwrap();
    ok("play", json!({"on": false}));
    assert!((b - a - 30).abs() <= 4, "one second of playback moved {} frames", b - a);

    // Templates build an editable sequence and leave the manual edit alone.
    let old = ok("state", json!({}))["project"]["active_sequence"].clone();
    wait(ok("template_apply", json!({"id": "cinematic-documentary", "seconds": 8, "texts": {"title": "HELLO"}})));
    let s = ok("state", json!({}));
    assert_ne!(s["project"]["active_sequence"], old);
    let v: Vec<String> = clips(&s).iter().map(|c| format!("{} {}+{} {}", c["name"], c["start"], c["duration"], c["source"]["text"]["content"])).collect();
    assert!(v.len() > 5 && s["project"].to_string().contains("HELLO"), "{v:#?}");
    ok("undo", json!({}));
    assert_eq!(ok("state", json!({}))["project"]["active_sequence"], old);

    // Files: save, versions, restore, recovery, archive.
    let s = ok("save", json!({}));
    assert_eq!(s["dirty"], false);
    ok("version_add", json!({"name": "One"}));
    edit(json!([{"operation": "remove_clips", "clip_ids": [id]}]));
    let v = ok("versions", json!({}))["versions"][0]["id"].clone();
    ok("version_restore", json!({"id": v}));
    assert!(clips(&ok("state", json!({}))).iter().any(|c| c["id"] == id.as_str()));
    let out = root().join("a.keoz");
    wait(ok("archive", json!({"path": out})));
    wait(ok("open", json!({"path": out})));
    assert!(clips(&ok("state", json!({}))).len() > 4);
    assert!(ok("home", json!({}))["recents"].as_array().unwrap().len() >= 2);

    // Going on with a project on another device, and coming back with it.
    let s = ok("state", json!({})); let (one, there) = (s["project"]["id"].as_str().unwrap().to_string(), s["path"].as_str().unwrap().to_string());
    ok("save", json!({}));
    let list = ok("project_contents", json!({}));
    assert!(list["media"].as_array().unwrap().iter().all(|m| m["missing"] == false && m["size"].as_u64().unwrap() > 0), "{list:#}");
    let trip = root().join("trip.keoz");
    let t = wait(ok("archive", json!({"path": trip, "media": "all", "view": {"frame": 12}})));
    assert_eq!(t["left_out"], json!([]));
    let k = ok("project_peek", json!({"path": trip}));
    assert!(k["here"]["path"] == there.as_str() && k["project"] == one.as_str() && k["clips"].as_u64().unwrap() > 4 && k["away"] == json!([]), "{k:#}");
    let count = clips(&s).len(); let last = clips(&s)[0]["id"].clone();
    edit(json!([{"operation": "remove_clips", "clip_ids": [last]}])); ok("save", json!({}));
    // "Keep both" leaves the project here alone.
    let t = wait(ok("project_import", json!({"path": trip, "mode": "copy"})));
    let s = ok("state", json!({}));
    assert!(clips(&s).len() == count && s["project"]["id"] != one.as_str() && s["path"] != there.as_str() && s["dirty"] == false && t["view"]["frame"] == 12, "{t:#}");
    // "Update" goes on with it, keeps what was here as a version and copies no file a second time.
    wait(ok("project_import", json!({"path": trip, "mode": "update"})));
    let s = ok("state", json!({}));
    assert!(clips(&s).len() == count && s["project"]["id"] == one.as_str() && s["path"] == there.as_str());
    assert!(s["project"]["media"].as_array().unwrap().iter().all(|m| m["offline"] == false && !m["path"].as_str().unwrap().contains("From another device")), "{s:#}");
    assert!(ok("versions", json!({}))["versions"][0]["name"].as_str().unwrap().contains("another device"));

    // Export through the queue.
    let mp4 = root().join("out.mp4");
    // The dialog asks before a file is chosen: good settings must not be reported as a problem.
    let ask = |height: i32| json!({"options": {"path": "", "container": "mp4", "codec": "h264", "height": height, "fps": null, "bitrate": 0, "hardware": true, "prores_profile": "standard", "audio": true, "audio_bitrate": 192, "range": null}});
    assert!(ok("export_estimate", ask(360))["problem"].is_null());
    assert!(ok("export_estimate", ask(100))["problem"].is_string());
    ok("export", json!({"options": {"path": mp4, "container": "mp4", "codec": "h264", "height": 360, "fps": null, "bitrate": 0, "hardware": true, "prores_profile": "standard", "audio": true, "audio_bitrate": 192, "range": [0, 30]}}));
    let t = Instant::now();
    loop { let j = ok("status", json!({}))["exports"][0].clone(); if j["state"] == "done" { break; } assert!(j["state"] != "failed" && t.elapsed().as_secs() < 60, "{j}"); std::thread::sleep(Duration::from_millis(50)); }
    assert!(mp4.metadata().unwrap().len() > 5000);

    // Nothing reaches an AI service before consent and a key.
    assert!(dispatch("ai_ask", json!({"mode": "edit", "prompt": "x"})).unwrap_err().contains("Connect an AI provider"));
    ok("set", json!({"key": "provider", "value": "openai"}));
    assert!(dispatch("ai_ask", json!({"mode": "edit", "prompt": "x"})).unwrap_err().contains("Allow sending data"));
    assert!(dispatch("captions", json!({"engine": "openai"})).unwrap_err().contains("Allow sending data"));
    assert!(dispatch("set", json!({"key": "connected.openai", "value": true})).is_err());

    // Plugins compile, appear in the library and leave when removed.
    let p = ok("plugin_example", json!({}));
    assert_eq!(p["plugins"][0]["error"], "");
    assert!(ok("library", json!({})).to_string().contains("crt-monitor:power-off"));
    ok("plugin_enable", json!({"id": "crt-monitor", "on": false}));
    assert!(!ok("library", json!({})).to_string().contains("crt-monitor:power-off"));
    ok("plugin_remove", json!({"id": "crt-monitor"}));

    // The draft lifecycle is covered with a mock service in `ai.rs`; here the sample project opens.
    wait(ok("sample", json!({})));
    assert!(clips(&ok("state", json!({}))).len() >= 11);
}
#[test]
fn captions_and_subtitles() {
    let w = |s: &str, a: f64| (s.to_string(), a, a + 0.3);
    let l = tools::lines(&[w("Hello", 0.0), w("there.", 0.4), w("This", 0.8), w("is", 1.1), w("a", 1.4), w("test", 1.7), w("again", 3.0)], 3);
    assert_eq!(l.iter().map(|x| x.2.as_str()).collect::<Vec<_>>(), ["Hello there.", "This is a", "test", "again"]);
    assert!(l.windows(2).all(|x| x[0].1 <= x[1].0));
    let s = "1\r\n00:00:01,000 --> 00:00:02,500\r\n<i>Hi</i> you\r\n\r\n2\r\n00:00:03,000 --> 00:00:04,000\r\nTwo\r\nlines\r\n";
    let r = tools::read_srt(s);
    assert_eq!(r, [(1.0, 2.5, "Hi you".to_string()), (3.0, 4.0, "Two\nlines".to_string())]);
    let p = keo_timeline::Project::new("x", Default::default());
    let (q, _) = tools::add_captions(&p, &r, 0, &Default::default(), 300.0).unwrap();
    let t = q.seq().tracks.iter().find(|t| t.name == "Captions").unwrap();
    assert_eq!(tools::read_srt(&tools::write_srt(&q, &t.id).unwrap()), r);
}

/// Every cover in the panels is the real effect at work, 16 frames side by side.
#[test]
fn every_library_entry_has_a_moving_preview() {
    setup();
    let l = ok("library", json!({}));
    let mut todo: Vec<(&str, String)> = vec![];
    for (kind, list) in [("effect", "effects"), ("transition", "transitions"), ("look", "looks"), ("text", "texts")] { for x in l[list].as_array().unwrap() { todo.push((kind, x["id"].as_str().unwrap().into())); } }
    for x in l["animations"].as_array().unwrap() { let id = x["id"].as_str().unwrap(); if x["combo"] == true { todo.push(("animation", format!("combo:{id}"))); } else { todo.push(("animation", format!("in:{id}"))); todo.push(("animation", format!("out:{id}"))); } }
    assert!(todo.len() > 450);
    let mut seen = std::collections::HashSet::new();
    for (kind, id) in todo {
        let b = blob("picture", json!({"kind": kind, "id": id, "moving": true})).unwrap_or_else(|e| panic!("{kind} {id}: {e}"));
        // A JPEG drawn now, or a smaller WebP that came with the app.
        assert!((b.len() > 4000 && b[..2] == [0xff, 0xd8]) || (b.len() > 1500 && b.starts_with(b"RIFF")), "{kind} {id} is empty");
        assert!(seen.insert(b) || kind == "text" || id.ends_with("person_tools"), "{kind} {id} looks the same as another one");
    }
}
