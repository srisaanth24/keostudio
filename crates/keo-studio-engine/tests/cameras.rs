//! Several cameras of one event, and slow motion with new pictures in between.
use keo_studio_engine::{blob, dispatch};
use serde_json::{json, Value};

fn ok(c: &str, a: Value) -> Value { dispatch(c, a.clone()).unwrap_or_else(|e| panic!("{c} {a}: {e}")) }
fn done(c: &str, a: Value) -> Result<String, String> {
    let id = ok(c, a)["task"].clone();
    loop { let t = ok("status", json!({}))["tasks"].as_array().unwrap().iter().find(|t| t["id"] == id).cloned().unwrap(); match t["state"].as_str().unwrap() { "running" => std::thread::sleep(std::time::Duration::from_millis(30)), "done" => return Ok(t["result"]["message"].as_str().unwrap_or("").into()), _ => return Err(t["error"].as_str().unwrap().into()) } }
}
fn clips() -> Vec<Value> { ok("state", json!({}))["project"]["sequences"][0]["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap().iter().map(|c| { let mut c = c.clone(); c["on"] = t["kind"].clone(); c["track"] = t["id"].clone(); c }).collect::<Vec<_>>()).collect() }
fn clip(id: &str) -> Value { clips().into_iter().find(|c| c["id"] == id).unwrap() }
/// The colour in the middle of the picture.
fn colour(frame: i64) -> [u8; 3] {
    let f = std::env::temp_dir().join(format!("keo-cam-{}.jpg", std::process::id()));
    std::fs::write(&f, blob("still", json!({"frame": frame, "size": 64})).unwrap()).unwrap();
    let v = keo_media::run(keo_media::ffmpeg().arg("-i").arg(&f).args(["-vf", "crop=8:8,scale=1:1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])).unwrap();
    [v[0], v[1], v[2]]
}

#[test]
fn cameras_and_smooth_slow_motion() {
    let dir = std::env::temp_dir().join(format!("keo-cameras-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_var("KEO_DATA_DIR", dir.join("data")); std::env::set_var("KEO_PROJECTS_DIR", dir.join("projects"));
    let make = |name: &str, args: &[&str]| { let p = dir.join(name); keo_media::run(keo_media::ffmpeg().args(args).arg("-y").arg(&p)).unwrap(); p.to_string_lossy().into_owned() };
    let speech = make("speech.wav", &["-f", "lavfi", "-i", "aevalsrc='0.5*sin(2*PI*(200+90*sin(t*3.1))*t)*gt(sin(t*2.7+1.7*sin(t*1.3))\\,0.1)':s=48000:d=14"]);
    let film = |name: &str, c: &str, skip: &str| make(name, &["-f", "lavfi", "-i", &format!("color=c={c}:s=320x180:r=30:d=11"), "-ss", skip, "-i", &speech, "-map", "0:v", "-map", "1:a", "-c:v", "mpeg4", "-q:v", "2", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest"]);
    // The second camera was started two seconds after the first.
    let (a, b) = (film("a.mp4", "red", "0"), film("b.mp4", "blue", "2"));
    ok("new", json!({"name": "Cameras", "width": 1280, "height": 720, "fps": 30}));
    done("import", json!({"paths": [a]})).unwrap(); done("import", json!({"paths": [b]})).unwrap();
    let media: Vec<Value> = ok("state", json!({}))["project"]["media"].as_array().unwrap().iter().map(|m| m["id"].clone()).collect();
    let one = ok("edit", json!({"commands": [{"operation": "add_clip", "media_id": media[0], "start": 0}]}))["created"][0].as_str().unwrap().to_string();
    let track = ok("edit", json!({"commands": [{"operation": "add_track", "kind": "video"}]}))["created"][0].clone();
    let two = ok("edit", json!({"commands": [{"operation": "add_clip", "media_id": media[1], "start": 0, "track_id": track}]}))["created"][0].as_str().unwrap().to_string();

    println!("{}", done("cameras_line_up", json!({"clips": [one, two]})).unwrap());
    assert_eq!(clip(&two)["start"], 60, "two seconds later");
    assert!(clip(&one)["audio"]["muted"] == true && clip(&two)["audio"]["muted"] == true && clips().iter().filter(|c| c["on"] == "audio").count() == 1, "one sound for both");

    // Second camera, back to the first, and the choice in the middle can be changed again.
    let red = |c: [u8; 3]| c[0] > 180 && c[2] < 80; let blue = |c: [u8; 3]| c[2] > 180 && c[0] < 80;
    let at = |f: i64, m: &Value| clips().iter().find(|c| c["on"] == "video" && c["source"]["media_id"] == *m && c["start"].as_i64().unwrap() <= f && c["start"].as_i64().unwrap() + c["duration"].as_i64().unwrap() > f).unwrap()["id"].clone();
    ok("camera_switch", json!({"clip": one, "frame": 60}));
    let n = |f, m| ok("camera_switch", json!({"clip": at(f, m), "frame": f}));
    n(120, &media[1]); n(200, &media[0]);
    assert!(red(colour(90)) && blue(colour(150)) && red(colour(250)), "{:?} {:?} {:?}", colour(90), colour(150), colour(250));
    n(120, &media[0]);
    assert!(red(colour(150)) && red(colour(250)));
    ok("undo", json!({}));
    assert!(blue(colour(150)) && red(colour(250)));
    assert!(clips().iter().filter(|c| c["on"] == "audio").all(|c| c["enabled"] == true && c["start"] == 0), "the sound goes on");
    assert!(dispatch("camera_switch", json!({"clip": at(150, &media[1]), "frame": 150, "not": [track]})).is_err(), "one camera is not enough");

    // A quarter of the speed: a bar that moves four times as slowly must be somewhere new in every frame.
    let bar = make("bar.mp4", &["-f", "lavfi", "-i", "color=c=black:s=320x180:r=30:d=3", "-f", "lavfi", "-i", "color=c=white:s=40x120:r=30:d=3", "-filter_complex", "[0][1]overlay=x='20+80*t':y=30", "-c:v", "mpeg4", "-q:v", "2", "-pix_fmt", "yuv420p"]);
    done("import", json!({"paths": [bar]})).unwrap();
    let m = ok("state", json!({}))["project"]["media"].as_array().unwrap().last().unwrap()["id"].clone();
    let c = ok("edit", json!({"commands": [{"operation": "add_clip", "media_id": m, "start": 1000, "source_in": 30, "duration": 45}]}))["created"][0].as_str().unwrap().to_string();
    assert!(dispatch("smooth_slow", json!({"clip": c})).unwrap_err().to_string().contains("Slow it down first"));
    ok("edit", json!({"commands": [{"operation": "set_speed", "clip_id": c, "speed": 0.25}]}));
    let place = |f: i64| { let j = dir.join("f.jpg"); std::fs::write(&j, blob("still", json!({"frame": f, "size": 640})).unwrap()).unwrap(); let v = keo_media::run(keo_media::ffmpeg().arg("-i").arg(&j).args(["-vf", "scale=640:1", "-f", "rawvideo", "-pix_fmt", "gray", "-"])).unwrap(); let s: f64 = v.iter().map(|x| *x as f64).sum(); v.iter().enumerate().map(|(i, x)| i as f64 * *x as f64).sum::<f64>() / s };
    let start = clip(&c)["start"].as_i64().unwrap();
    let same = |l: &[f64]| l.windows(2).filter(|w| (w[1] - w[0]).abs() < 0.3).count();
    let before: Vec<f64> = (40..56).map(|i| place(start + i)).collect();
    println!("{}", done("smooth_slow", json!({"clip": c})).unwrap());
    let after: Vec<f64> = (40..56).map(|i| place(start + i)).collect();
    println!("{before:.1?}\n{after:.1?}");
    assert!(same(&before) >= 9 && same(&after) <= 1, "{} {}", same(&before), same(&after));
    assert!((before[0] - after[0]).abs() < 6.0 && (before[15] - after[15]).abs() < 6.0, "the same moment is shown");
    assert!(clip(&c)["source"]["media_id"] != m && ok("state", json!({}))["project"]["media"].as_array().unwrap().iter().any(|x| x["id"] == m), "the recording stays in the project");
}
