//! The Media module end to end, on real files.
use keo_studio_engine::{blob, dispatch};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn root() -> PathBuf { let d = std::env::temp_dir().join(format!("keo-media-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d.canonicalize().unwrap() }
fn ok(c: &str, a: Value) -> Value { dispatch(c, a.clone()).unwrap_or_else(|e| panic!("{c} {a}: {e}")) }
fn wait(v: Value) -> Value { let id = v["task"].as_str().expect("task").to_string(); until(&id).unwrap_or_else(|e| panic!("{e}")) }
fn until(id: &str) -> Result<Value, String> {
    let t = Instant::now();
    loop {
        let k = ok("status", json!({}))["tasks"].as_array().unwrap().iter().find(|t| t["id"] == id).cloned().unwrap();
        match k["state"].as_str().unwrap() { "done" => return Ok(k["result"].clone()), "running" => {} _ => return Err(k.to_string()) }
        assert!(t.elapsed().as_secs() < 100, "{k}");
        std::thread::sleep(Duration::from_millis(20));
    }
}
fn settle() { let t = Instant::now(); while ok("status", json!({}))["imports"]["open"] != 0 { assert!(t.elapsed().as_secs() < 90, "{}", ok("import_queue", json!({}))); std::thread::sleep(Duration::from_millis(30)); } }
fn make(f: &Path, args: &[&str]) -> String { std::fs::create_dir_all(f.parent().unwrap()).unwrap(); if !f.exists() { let mut c = keo_media::ffmpeg(); c.args(args).arg("-y").arg(f); keo_media::run(&mut c).unwrap(); } f.to_string_lossy().into_owned() }
fn state() -> Value { ok("state", json!({})) }
fn media() -> Vec<Value> { state()["project"]["media"].as_array().unwrap().clone() }
fn named(n: &str) -> Value { media().into_iter().find(|m| m["name"] == n).unwrap_or_else(|| panic!("{n} not in {:?}", media().iter().map(|m| m["name"].clone()).collect::<Vec<_>>())) }
fn id(n: &str) -> String { named(n)["id"].as_str().unwrap().into() }
fn clips() -> Vec<Value> { let p = &state()["project"]; p["sequences"].as_array().unwrap().iter().find(|q| q["id"] == p["active_sequence"]).unwrap()["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap().clone()).collect() }
fn about(n: &str) -> Value { ok("media_index", json!({}))["items"][id(n)].clone() }

#[test]
fn the_media_module() {
    std::env::set_var("KEO_DATA_DIR", root().join("data"));
    keo_provider::keys::use_memory();
    ok("new", json!({"name": "Film", "width": 1280, "height": 720, "fps": {"num": 30, "den": 1}, "path": root().join("Film.keo")}));
    let d = root().join("Card");
    let two = make(&d.join("Day 1/two shots.mp4"), &["-f", "lavfi", "-i", "testsrc2=s=1280x720:r=30:d=2", "-f", "lavfi", "-i", "mandelbrot=s=1280x720:r=30,trim=duration=2,hue=h=120", "-f", "lavfi", "-i", "sine=f=440:d=4", "-filter_complex", "[0][1]concat=n=2:v=1:a=0,format=yuv420p[v]", "-map", "[v]", "-map", "2:a", "-c:v", "h264_videotoolbox", "-b:v", "6M", "-c:a", "aac"]);
    make(&d.join("Day 1/tone.wav"), &["-f", "lavfi", "-i", "sine=f=220:d=3"]);
    make(&d.join("Day 2/%03d.png"), &["-f", "lavfi", "-i", "testsrc=s=320x240:r=24:d=0.5"]);
    std::fs::write(d.join("notes.txt"), "not media").unwrap();
    std::fs::copy(&two, d.join("Day 2/again.mp4")).unwrap();
    std::fs::write(d.join("Day 2/broken.mp4"), "nonsense").unwrap();
    let before = std::fs::metadata(&two).unwrap().modified().unwrap();

    // A folder comes in with its structure, numbered pictures as one clip, one broken file reported, and one undo step.
    let opts = json!({"copy": false, "structure": true, "proxies": false, "analysis": false, "duplicates": true, "sequences": true, "sequence_fps": 24});
    let r = wait(ok("import", json!({"paths": [d], "options": opts})));
    assert_eq!((r["added"].clone(), r["errors"].as_array().unwrap().len()), (json!(4), 1), "{r}");
    settle();
    let p = state()["project"].clone();
    let bins: Vec<(String, bool)> = p["bins"].as_array().unwrap().iter().map(|b| (b["name"].as_str().unwrap().into(), b["parent"].is_null())).collect();
    assert!(bins.contains(&("Card".into(), true)) && bins.contains(&("Day 1".into(), false)) && bins.len() == 3, "{bins:?}");
    let seq = media().into_iter().find(|m| !m["sequence"].is_null()).unwrap();
    assert_eq!((seq["sequence"]["count"].clone(), seq["duration"].clone()), (json!(12), json!(0.5)));
    let q = ok("import_queue", json!({}));
    assert_eq!(q.as_array().unwrap().iter().filter(|i| i["state"] == "completed").count(), 4, "{q}");
    let bad = q.as_array().unwrap().iter().find(|i| i["state"] == "failed").unwrap().clone();
    assert!(bad["name"] == "broken.mp4" && !bad["error"].as_str().unwrap().is_empty());
    let undo = state()["undo"].clone();
    ok("undo", json!({}));
    assert_eq!(media().len(), 0, "{undo}");
    ok("redo", json!({}));
    assert_eq!(media().len(), 4);
    // Fixing the file and trying again finishes the job.
    std::fs::copy(d.join("Day 1/tone.wav"), root().join("fixed.wav")).unwrap();
    make(&root().join("good.mp4"), &["-f", "lavfi", "-i", "color=c=gray:s=640x360:r=25:d=2", "-pix_fmt", "yuv420p"]);
    std::fs::copy(root().join("good.mp4"), d.join("Day 2/broken.mp4")).unwrap();
    ok("import_retry", json!({}));
    settle();
    assert_eq!(media().len(), 5);
    ok("import_clear", json!({}));
    assert_eq!(ok("import_queue", json!({})), json!([]));

    // The inspector's facts.
    let m = ok("media_details", json!({"media": id("two shots.mp4")}));
    assert_eq!((m["video"]["codec"].clone(), m["audio"][0]["codec"].clone()), (json!("h264"), json!("aac")), "{m}");

    // Preview without touching the timeline; In and Out; back where the timeline was.
    ok("edit", json!({"commands": [{"operation": "add_clip", "media_id": id("broken.mp4"), "start": 0}]}));
    ok("seek", json!({"frame": 7}));
    let s = ok("source_open", json!({"media": id("two shots.mp4")}));
    assert_eq!((s["frames"].clone(), clips().len()), (json!(120), 1), "{s}");
    ok("source_seek", json!({"seconds": 3.0}));
    let frame = |want: i32| { let t = Instant::now(); loop { let f = blob("frame", json!({"after": 0})).unwrap(); let at = |i: usize| i32::from_le_bytes(f[i * 4..i * 4 + 4].try_into().unwrap()); if f.len() > 40 && at(5) == want { return f[40..].to_vec(); } assert!(t.elapsed().as_secs() < 8, "frame {want}"); std::thread::sleep(Duration::from_millis(10)); } };
    let green = frame(90);
    ok("edit", json!({"commands": [{"operation": "update_media", "media_id": id("two shots.mp4"), "marks": [0.5, 1.5], "favorite": true}]}));
    ok("volume", json!({"value": 0.0}));
    ok("source_play", json!({"on": true, "range": true}));
    let t = Instant::now();
    loop { let s = ok("status", json!({})); if t.elapsed().as_millis() > 1300 && s["playing"] == false { assert_eq!(s["frame"], 44, "{s}"); break; } assert!(t.elapsed().as_secs() < 9, "{s}"); std::thread::sleep(Duration::from_millis(30)); }
    ok("source_play", json!({"on": true, "rate": -4.0}));
    std::thread::sleep(Duration::from_millis(500));
    ok("source_play", json!({"on": false}));
    let c = ok("source_capture", json!({}));
    assert!(Path::new(c["path"].as_str().unwrap()).exists());
    ok("source_close", json!({}));
    assert_eq!((ok("status", json!({}))["frame"].clone(), ok("status", json!({}))["source"].clone()), (json!(7), Value::Null));
    assert_ne!(frame(7), green);

    // Part of a file, sound only and picture only, each keeping the asset's id.
    let v = ok("media_place", json!({"items": [{"media": id("two shots.mp4"), "range": [0.5, 1.5]}], "start": 100, "what": "video"}));
    let find = |v: &Value| { let i = v["created"][0].clone(); clips().into_iter().find(|c| c["id"] == i).unwrap() };
    let c = find(&v);
    assert_eq!((c["duration"].clone(), c["source_in"].clone(), c["source"]["media_id"].clone(), c["audio"]["muted"].clone()), (json!(30), json!(15), json!(id("two shots.mp4")), json!(true)), "{c}");
    let n = clips().len();
    let v = ok("media_place", json!({"items": [{"media": id("two shots.mp4")}], "start": 0, "what": "audio"}));
    assert_eq!(clips().len(), n + 1);
    let c = find(&v)["id"].clone();
    let tracks = state()["project"]["sequences"][0]["tracks"].clone();
    assert!(tracks.as_array().unwrap().iter().any(|t| t["kind"] == "audio" && t["clips"].as_array().unwrap().iter().any(|x| x["id"] == c)));
    assert!(dispatch("media_place", json!({"items": [{"media": id("tone.wav")}], "start": 0, "what": "video"})).is_err());
    // An insert goes into the same track and moves what follows along.
    let track_of = |c: &str| { let p = state()["project"].clone(); p["sequences"][0]["tracks"].as_array().unwrap().iter().find(|t| t["clips"].as_array().unwrap().iter().any(|x| x["id"] == c)).map(|t| (t["id"].clone(), t["clips"].as_array().unwrap().iter().find(|x| x["id"] == c).unwrap()["start"].as_i64().unwrap())).unwrap() };
    let a = ok("media_place", json!({"items": [{"media": id("two shots.mp4"), "range": [0.0, 1.0]}], "start": 5000}))["created"][0].as_str().unwrap().to_string();
    let b = ok("media_place", json!({"items": [{"media": id("two shots.mp4"), "range": [0.0, 1.0]}], "start": 5000, "insert": true}))["created"][0].as_str().unwrap().to_string();
    assert_eq!((track_of(&a).0, track_of(&b).1), (track_of(&b).0, 5000));
    assert!(track_of(&a).1 > 5000);
    ok("undo", json!({})); ok("undo", json!({}));

    // Proxies: made in the background, switched off without deleting, deleted without touching the original.
    wait(ok("media_proxies", json!({"media": [id("two shots.mp4")]})));
    let px = about("two shots.mp4")["proxy"].clone();
    assert!(px["state"] == "ready" && Path::new(px["path"].as_str().unwrap()).exists(), "{px}");
    ok("edit", json!({"commands": [{"operation": "update_media", "media_id": id("two shots.mp4"), "proxy_off": true}]}));
    assert_eq!(about("two shots.mp4")["proxy"]["on"], false);
    ok("media_proxies_delete", json!({"media": [id("two shots.mp4")]}));
    assert!(!Path::new(px["path"].as_str().unwrap()).exists() && Path::new(&two).exists());

    // Duplicates: exact copies found, merged into one reference, files left alone.
    let g = wait(ok("media_duplicates", json!({})));
    let exact = g["groups"].as_array().unwrap().iter().find(|g| g["kind"] == "exact").unwrap_or_else(|| panic!("{g}")).clone();
    assert_eq!(exact["media"].as_array().unwrap().len(), 2);
    ok("edit", json!({"commands": [{"operation": "merge_media", "keep": id("two shots.mp4"), "others": [id("again.mp4")]}]}));
    assert!(d.join("Day 2/again.mp4").exists() && media().iter().all(|m| m["name"] != "again.mp4"));

    // Local analysis, saved with the file it belongs to, and cancellable.
    let t = ok("media_analyse", json!({"media": [], "kinds": ["scenes", "objects", "audio", "quality"]}));
    ok("task_cancel", json!({"id": t["task"]}));
    assert!(until(t["task"].as_str().unwrap()).is_err());
    let r = wait(ok("media_analyse", json!({"media": [], "kinds": ["scenes", "objects", "audio", "quality"]})));
    assert_eq!(r["errors"], json!([]));
    let a = ok("media_analysis", json!({"media": id("two shots.mp4")}));
    assert_eq!(a["scenes"].as_array().unwrap().len(), 2, "{a}");
    assert!((a["scenes"][1]["start"].as_f64().unwrap() - 2.0).abs() < 0.1 && a["quality"]["overall"].as_f64().unwrap() > 0.0);
    let v = ok("media_scenes_place", json!({"media": id("two shots.mp4"), "shots": [[0.0, 2.0], [2.0, 4.0]], "start": 1000}));
    assert_eq!(v["created"].as_array().unwrap().len(), 2);

    // Recognising and finding real pictures, where the Mac has some and can see.
    let photo = Path::new("/System/Library/Desktop Pictures/.thumbnails/Big Sur Coastline.heic");
    let o = root().join("mystery.jpg");
    if photo.exists() && std::process::Command::new("sips").args(["-s", "format", "jpeg"]).arg(photo).arg("--out").arg(&o).output().is_ok_and(|o| o.status.success()) {
        wait(ok("import", json!({"paths": [o], "options": opts})));
        settle();
        wait(ok("media_analyse", json!({"media": [id("mystery.jpg")]})));
        println!("{}", about("mystery.jpg"));
        for q in ["find me the sea", "coast outdoors", "nature without people"] { let r = ok("media_search", json!({"query": q})); println!("{q}: {r}"); assert_eq!(r["results"][0]["media"], json!(id("mystery.jpg")), "{q} {r}"); }
        assert!(ok("media_search", json!({"query": "a motorcycle"}))["results"].as_array().unwrap().is_empty());
    }
    let r = ok("media_search", json!({"query": "tone"}));
    assert_eq!(r["results"][0]["media"], json!(id("tone.wav")));

    // Tags, ratings and smart collections.
    ok("edit", json!({"commands": [{"operation": "tag_media", "media_ids": [id("tone.wav")], "add": ["Hum"], "remove": []}, {"operation": "add_collection", "collection": {"id": "", "name": "Long and loved", "rules": [{"field": "duration", "op": "at_least", "value": 3.5}, {"field": "favorite", "op": "is", "value": true}], "all": true}}]}));
    let i = ok("media_index", json!({}));
    assert_eq!(i["collections"].as_object().unwrap().values().next().unwrap(), &json!([id("two shots.mp4")]));
    assert_eq!(ok("media_search", json!({"query": "hum"}))["results"][0]["media"], json!(id("tone.wav")));

    // A moved folder: everything goes missing, is found again with one search, and keeps its ids, clips and analysis.
    let (was, used) = (id("two shots.mp4"), clips().len());
    std::fs::create_dir_all(root().join("Archive")).unwrap();
    std::fs::rename(d.join("Day 1/two shots.mp4"), root().join("Archive/renamed.mp4")).unwrap();
    std::fs::rename(d.join("Day 1/tone.wav"), root().join("Archive/tone.wav")).unwrap();
    let t = Instant::now();
    while named("tone.wav")["offline"] != true { assert!(t.elapsed().as_secs() < 10); std::thread::sleep(Duration::from_millis(100)); }
    let f = wait(ok("media_find", json!({"folder": root().join("Archive")})));
    assert_eq!((f["found"].as_array().unwrap().len(), f["left"].clone()), (2, json!(0)), "{f}");
    let pairs: Vec<Value> = f["found"].as_array().unwrap().iter().map(|x| json!([x["media"], x["path"]])).collect();
    ok("media_relink", json!({"pairs": pairs}));
    assert_eq!((id("two shots.mp4"), clips().len(), named("two shots.mp4")["offline"].clone()), (was, used, json!(false)));
    assert_eq!(about("two shots.mp4")["about"]["shots"], 2);

    // Consolidating copies everything beside the project and can be undone. Originals are never moved.
    let r = wait(ok("media_consolidate", json!({"media": []})));
    assert!(r["count"].as_u64().unwrap() >= 4, "{r}");
    assert!(named("two shots.mp4")["path"].as_str().unwrap().contains("Film Media") && root().join("Archive/renamed.mp4").exists());
    assert_eq!(about("two shots.mp4")["about"]["shots"], 2);
    let s = ok("media_storage", json!({}));
    assert!(s["inside"].as_u64().unwrap() > 1000 && s["drives"].as_array().unwrap().iter().any(|d| d["kind"] == "computer"), "{s}");
    ok("undo", json!({}));
    assert!(named("two shots.mp4")["path"].as_str().unwrap().contains("Archive"));

    // Copying on import leaves the original where it is.
    let r = wait(ok("import", json!({"paths": [root().join("fixed.wav")], "options": {"copy": true, "structure": false, "duplicates": true}})));
    settle();
    let m = media().into_iter().find(|m| m["id"] == r["media"][0]).unwrap();
    assert!(m["path"].as_str().unwrap().contains("Film Media") && m["origin"] == json!(root().join("fixed.wav")) && root().join("fixed.wav").exists(), "{m}");
    let w = wait(ok("media_extract_audio", json!({"media": id("two shots.mp4")})));
    assert!(media().iter().any(|m| m["id"] == w["media"] && m["kind"] == "audio"));
    assert_eq!(std::fs::metadata(root().join("Archive/renamed.mp4")).unwrap().modified().unwrap(), before);

    // Everything is still there after saving and opening again.
    let path = ok("save", json!({}))["path"].clone();
    let n = media().len();
    ok("open", json!({"path": path}));
    assert_eq!((media().len(), about("two shots.mp4")["about"]["shots"].clone()), (n, json!(2)));

    // A recovered project stays unsaved, even when a proxy finishes in the background.
    ok("version_add", json!({"name": "Here"}));
    let v = ok("versions", json!({}))["versions"][0]["id"].clone();
    ok("recover", json!({"id": v}));
    assert_eq!(state()["dirty"], true);
    wait(ok("media_proxies", json!({"media": [id("two shots.mp4")], "force": true})));
    assert_eq!(state()["dirty"], true);
}
