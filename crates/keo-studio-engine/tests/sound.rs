//! Sound and captions: equal loudness, separate recordings, saved text styles and web subtitles.
use keo_studio_engine::dispatch;
use serde_json::{json, Value};
use std::path::PathBuf;

fn ok(c: &str, a: Value) -> Value { dispatch(c, a.clone()).unwrap_or_else(|e| panic!("{c} {a}: {e}")) }
fn done(c: &str, a: Value) -> std::result::Result<String, String> {
    let id = ok(c, a)["task"].as_str().unwrap().to_string();
    loop {
        let s = ok("status", json!({}));
        let t = s["tasks"].as_array().unwrap().iter().find(|t| t["id"] == id).cloned().unwrap();
        match t["state"].as_str().unwrap() { "running" => std::thread::sleep(std::time::Duration::from_millis(20)), "done" => return Ok(t["result"]["message"].as_str().unwrap_or("").into()), _ => return Err(t.to_string()) }
    }
}
fn clip(id: &str) -> Option<(Value, String)> { ok("state", json!({}))["project"]["sequences"][0]["tracks"].as_array().unwrap().iter().find_map(|t| t["clips"].as_array().unwrap().iter().find(|c| c["id"] == id).map(|c| (c.clone(), t["id"].as_str().unwrap().to_string()))) }
fn db(id: &str) -> f64 { let v = clip(id).unwrap().0["audio"]["volume_db"].clone(); v.as_f64().or_else(|| v["value"].as_f64()).unwrap() }
fn add(c: Value) -> String { ok("edit", json!({"commands": [c]}))["created"][0].as_str().unwrap().into() }

#[test]
fn sound_and_styles() {
    let root: PathBuf = std::env::temp_dir().join(format!("keo-sound-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::env::set_var("KEO_DATA_DIR", &root);
    keo_provider::keys::use_memory();
    // Someone talking, as uneven bursts of noise. The camera hears it from far away.
    let bursts = "aevalsrc='(random(0)-0.5)*gt(sin(t*3.1+3*sin(t*0.77))+0.6*sin(t*7.3)\\,0.35)*(0.4+0.3*sin(t*1.3))':s=48000:d=24";
    let make = |n: &str, a: &[&str]| { let f = root.join(n); keo_media::run(keo_media::ffmpeg().args(a).arg("-y").arg(&f)).unwrap(); f.to_string_lossy().into_owned() };
    let near = make("near.wav", &["-f", "lavfi", "-i", bursts]);
    let camera = make("camera.mp4", &["-f", "lavfi", "-i", "color=c=gray:s=320x180:r=30:d=24", "-i", &near, "-af", "volume=0.15,lowpass=2500,aecho=0.8:0.5:40:0.3", "-c:v", "mpeg4", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest"]);
    let late = make("late.wav", &["-ss", "5", "-i", &near]);
    let early = make("early.wav", &["-i", &near, "-af", "adelay=3000:all=1"]);
    let other = make("other.wav", &["-f", "lavfi", "-i", "aevalsrc='(random(1)-0.5)*gt(sin(t*2.2+2*sin(t*1.9))\\,0.2)':s=48000:d=20"]);
    let click = make("click.wav", &["-f", "lavfi", "-i", "aevalsrc='0.02*sin(2*PI*300*t)+0.9*lt(abs(t-2)\\,0.0005)':s=48000:d=4"]);
    ok("new", json!({"name": "Sound", "width": 1080, "height": 1920, "fps": 30}));
    let ids: Vec<Value> = [&camera, &late, &early, &other, &click].iter().map(|f| done("import", json!({"paths": [f]})).map(|_| ok("state", json!({}))["project"]["media"].as_array().unwrap().last().unwrap()["id"].clone()).unwrap()).collect();
    let cam = add(json!({"operation": "add_clip", "media_id": ids[0], "start": 60}));

    // Started five seconds after the camera: it belongs five seconds in.
    let rec = add(json!({"operation": "add_clip", "media_id": ids[1], "start": 1500}));
    println!("{}", done("sound_sync", json!({"clips": [rec, cam], "mute": true})).unwrap());
    assert_eq!(clip(&rec).unwrap().0["start"], 210);
    let muted = |id: &str| clip(id).unwrap().0["audio"]["muted"] == true;
    assert!(!muted(&rec) && ok("state", json!({}))["project"]["sequences"][0]["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap()).filter(|c| c["source"]["media_id"] == ids[0]).all(|c| c["audio"]["muted"] == true), "only the camera is muted");
    ok("undo", json!({}));
    assert_eq!(clip(&rec).unwrap().0["start"], 1500, "one undo step");

    // Started three seconds before it, with the camera near the start: the extra second is cut off, on a free track.
    let first = add(json!({"operation": "add_clip", "media_id": ids[2], "start": 3000}));
    let blocker = add(json!({"operation": "add_clip", "media_id": ids[3], "start": 100, "track_id": clip(&first).unwrap().1}));
    done("sound_sync", json!({"clips": [cam, first], "mute": false})).unwrap();
    let (c, t) = clip(&first).unwrap();
    assert_eq!((c["start"].as_i64(), !muted(&cam)), (Some(0), true));
    assert!(c["duration"].as_i64().unwrap() >= 27 * 30 - 32 && t != clip(&blocker).unwrap().1 && clip(&blocker).unwrap().0["start"] == 100, "nothing was overwritten: {c}");
    let e = done("sound_sync", json!({"clips": [cam, blocker]})).unwrap_err();
    assert!(e.contains("same sound"), "{e}");
    assert!(done("sound_sync", json!({"clips": [cam]})).is_err());

    // Loudness: both end at the same level, and the first clip can lead.
    println!("{}", done("loudness", json!({"clips": [rec, first], "target": -20})).unwrap());
    let (a, b) = (db(&rec), db(&first));
    assert!((a - b).abs() < 1.5, "the same voice needs nearly the same volume: {a} {b}");
    ok("edit", json!({"commands": [{"operation": "set_property", "clip_id": first, "property": "audio.volume_db", "value": -12}]}));
    done("loudness", json!({"clips": [rec, first]})).unwrap();
    assert!((db(&first) + 12.0).abs() < 0.11 && (db(&rec) + 12.0).abs() < 1.5, "{} {}", db(&first), db(&rec));

    // A quiet hum with one loud click cannot be made loud without distorting the click, and the answer says so.
    let tick = add(json!({"operation": "add_clip", "media_id": ids[4], "start": 6000}));
    let m = done("loudness", json!({"clips": [tick], "target": -14})).unwrap();
    assert!(m.contains("would distort") && db(&tick) < 8.0, "{m} {}", db(&tick));
    let m = done("loudness", json!({"clips": [tick, rec], "target": -14})).unwrap();
    assert!(m.starts_with("1 clip is now at -14 LUFS. 1 stayed quieter"), "{m}");

    // A caption's look, kept and used again with other words.
    let one = add(json!({"operation": "add_text", "start": 0, "duration": 60, "text": {"content": "First", "font": "Anton", "size": 91, "color": "#ffcc00"}, "x": 0, "y": 540}));
    let two = add(json!({"operation": "add_text", "start": 100, "duration": 60, "text": {"content": "வணக்கம்"}}));
    let l = ok("look_save", json!({"clip": one, "name": "Mine"}));
    assert_eq!((l[0]["kind"].as_str(), l[0]["y"].as_f64()), (Some("text"), Some(540.0)));
    ok("look_apply", json!({"id": l[0]["id"], "clips": [two]}));
    let t = clip(&two).unwrap().0["source"]["text"].clone();
    assert_eq!((t["content"].as_str(), t["font"].as_str(), t["size"].as_f64(), t["color"].as_str()), (Some("வணக்கம்"), Some("Anton"), Some(91.0), Some("#ffcc00")));

    // Subtitles for a website.
    let f = root.join("w.VTT");
    ok("srt_export", json!({"track": clip(&two).unwrap().1, "path": f}));
    let web = std::fs::read_to_string(&f).unwrap();
    assert!(web.starts_with("WEBVTT\n\n1\n00:00:00.000 --> 00:00:02.000\nFirst\n") && web.contains("வணக்கம்"), "{web}");
    let _ = std::fs::remove_dir_all(root);
}
