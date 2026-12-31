//! An AI app uses every KEO MCP tool on a real project, through the same connection as Claude.
use keo_studio_engine::{dispatch, mcp};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::PathBuf;

struct App { root: PathBuf, used: BTreeSet<String>, bad: Vec<String> }
impl App {
    fn ask(&self, m: &str, p: Value) -> Value { mcp::reply(&json!({"jsonrpc": "2.0", "id": 1, "method": m, "params": p}), &mut "Test".to_string()).unwrap() }
    /// The answer, whether it worked, and how many pictures came with it.
    fn try_it(&self, n: &str, a: Value) -> (bool, Value, usize) {
        let r = self.ask("tools/call", json!({"name": n, "arguments": a}));
        let c = r["result"]["content"].as_array().unwrap_or_else(|| panic!("{n}: {r}")).clone();
        let t = c[0]["text"].as_str().unwrap_or("").to_string();
        (r["result"]["isError"] == json!(false), serde_json::from_str(&t).unwrap_or(json!(t)), c.len() - 1)
    }
    fn go(&mut self, n: &str, a: Value) -> Value {
        let t = std::time::Instant::now();
        let (mut ok, mut v, _) = self.try_it(n, a.clone());
        // Long work answers with a task to look at later.
        while ok && v["still_running"] == json!(true) { std::thread::sleep(std::time::Duration::from_millis(300)); (ok, v, _) = self.try_it("check_task", json!({"task": v["task"]})); }
        self.used.insert(n.into());
        println!("{:>6} ms  {n}: {}", t.elapsed().as_millis(), v.to_string().chars().take(150).collect::<String>());
        if !ok { self.bad.push(format!("{n} {a}: {v}")); }
        v
    }
    fn no(&mut self, n: &str, a: Value) { let (ok, v, _) = self.try_it(n, a.clone()); if ok { self.bad.push(format!("{n} {a} should have been refused: {v}")); } }
    /// Clips on the timeline, as (id, start, length).
    fn clips(&self) -> Vec<(String, i64, i64)> { let v = self.try_it("get_project", json!({})).1; v["timeline"]["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap().clone()).map(|c| (c["id"].as_str().unwrap().to_string(), c["start"].as_i64().unwrap(), c["end"].as_i64().unwrap() - c["start"].as_i64().unwrap())).collect() }
}
fn first(v: &Value) -> String { v["created"][0].as_str().unwrap_or_else(|| panic!("nothing was made: {v}")).to_string() }

#[test]
fn every_tool_works() {
    let root = std::env::temp_dir().join(format!("keo-mcp-all-{}", std::process::id()));
    std::fs::create_dir_all(root.join("Projects")).unwrap();
    std::env::set_var("KEO_DATA_DIR", &root);
    keo_provider::keys::use_memory();
    dispatch("set", json!({"key": "projects_folder", "value": root.join("Projects")})).unwrap();
    dispatch("set", json!({"key": "mcp", "value": true})).unwrap();
    let mut a = App { root: root.clone(), used: BTreeSet::new(), bad: vec![] };

    // Footage: a face that drifts across the picture while someone talks, with a pause.
    let (face, voice, film) = (root.join("face.jpg"), root.join("voice.aiff"), root.join("talk.mp4"));
    std::fs::write(&face, include_bytes!("../assets/sample.jpg")).unwrap();
    let spoken = cfg!(target_os = "macos") && std::process::Command::new("say").arg("-o").arg(&voice).arg("Hello and welcome to my channel. [[slnc 1500]] Today we are going to the beach.").status().is_ok_and(|s| s.success());
    let mut c = keo_media::ffmpeg();
    c.args(["-loop", "1", "-framerate", "30", "-i"]).arg(&face);
    if spoken { c.arg("-i").arg(&voice); } else { c.args(["-f", "lavfi", "-i", "sine=300:duration=6"]); }
    c.args(["-vf", "scale=1600:-2,crop=1280:720:x='160+100*sin(t)':y=100", "-t", "6", "-c:v", "mpeg4", "-q:v", "3", "-pix_fmt", "yuv420p", "-c:a", "aac", "-y"]).arg(&film);
    keo_media::run(&mut c).unwrap();
    let srt = root.join("words.srt");
    std::fs::write(&srt, "1\n00:00:00,000 --> 00:00:01,000\nHello\n\n2\n00:00:01,000 --> 00:00:02,000\nthere\n").unwrap();

    // The app and a new project.
    a.go("get_app", json!({}));
    a.go("new_project", json!({"name": "Every tool", "width": 1280, "height": 720, "fps": 30}));
    let v = a.go("change_project", json!({"name": "All tools", "fps": 29.97, "background": "#101418"}));
    assert_eq!(v["name"], "All tools");
    a.go("change_project", json!({"fps": 30}));
    a.go("change_settings", json!({"settings": {"accent": "#3b82f6", "caption_words": 4, "snapping": true, "quality": 960, "volume": 0.5, "scale": 1, "power": "auto"}}));
    assert_eq!(dispatch("settings", json!({})).unwrap()["caption_words"], 4);
    for s in [json!({"mcp_frames": true}), json!({"mcp": false}), json!({"provider": "openai"}), json!({"consent.openai": true}), json!({"projects_folder": "/"}), json!({"accent": "red; x"}), json!({"scale": 40}), json!({"caption_words": 5, "record": {}})] { a.no("change_settings", json!({"settings": s})); }
    assert_eq!(dispatch("settings", json!({})).unwrap()["caption_words"], 4, "one bad setting stops them all");

    for k in ["effects", "filters", "transitions", "animations", "elements", "text_styles", "sounds", "scenes", "fonts", "looks", "saved_looks", "export_formats"] { let v = a.go("list_library", json!({"kind": k})); assert!(v.is_array() && (k == "saved_looks" || !v.as_array().unwrap().is_empty()), "{k}"); }
    a.go("set_favorite", json!({"kind": "effect", "id": "gaussian_blur"}));
    a.no("set_favorite", json!({"kind": "effect", "id": "nothing"}));
    a.go("list_plugins", json!({}));

    // Media.
    let v = a.go("import_media", json!({"paths": [film, face]}));
    let named = |n: &str| v["imported"].as_array().unwrap().iter().find(|m| m["name"] == n).unwrap()["media_id"].as_str().unwrap().to_string();
    let (talk, photo) = (named("talk.mp4"), named("face.jpg"));
    a.go("organize_media", json!({"media_ids": [talk], "name": "Talk", "folder": "Interviews", "collection": "Best", "rating": 4, "favorite": true, "label": "green", "notes": "The good take", "add_tags": ["beach", "voice"]}));
    a.go("organize_media", json!({"media_ids": [talk, photo], "folder": "interviews", "collection": "best", "remove_tags": ["Voice"]}));
    let m = a.go("get_media", json!({"media_id": talk}));
    assert!(m["media"]["name"] == "Talk" && m["media"]["folder"] == "Interviews" && m["media"]["rating"] == 4 && m["media"]["tags"] == json!(["beach"]), "{m}");
    a.no("organize_media", json!({"media_ids": ["none"], "rating": 2}));
    a.go("analyze_media", json!({"media_id": talk}));
    a.go("study_media", json!({"media_ids": [talk, photo], "add_tags": true}));
    let v = a.go("search_media", json!({"query": "beach"}));
    assert!(v.to_string().contains(&talk), "{v}");
    a.no("view_media", json!({"media_id": talk}));
    a.no("view_frames", json!({"frames": [3]}));
    dispatch("set", json!({"key": "mcp_frames", "value": true})).unwrap();
    assert_eq!(a.try_it("view_media", json!({"media_id": talk, "seconds": [0.5, 2.0]})).2, 2);
    a.go("view_media", json!({"media_id": photo}));
    a.go("make_small_copies", json!({"media_ids": [talk]}));
    a.go("make_small_copies", json!({"media_ids": [talk], "remove": true}));
    a.go("extract_audio", json!({"media_id": talk}));
    a.go("find_duplicates", json!({}));
    a.go("media_storage", json!({}));
    a.go("preview_media", json!({"media_id": talk, "seconds": 1}));
    a.go("preview_media", json!({"close": true}));
    a.go("play_sound", json!({"sound": "click"}));
    a.go("play_sound", json!({}));

    // The timeline.
    let v = a.go("edit_timeline", json!({"summary": "Start", "commands": [{"operation": "add_clip", "media_id": talk, "start": 0}]}));
    let clip = first(&v);
    let v = a.go("edit_timeline", json!({"commands": [{"operation": "add_clip", "media_id": photo, "start": 300, "duration": 90}]}));
    let still = first(&v);
    let v = a.go("edit_timeline", json!({"commands": [{"operation": "add_text", "start": 10, "duration": 60, "text": {"content": "Hi"}}]}));
    let title = v["created"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).find(|x| a.clips().iter().any(|c| c.0 == *x)).unwrap();
    a.go("undo", json!({}));
    a.go("redo", json!({}));
    assert_eq!(a.try_it("view_frames", json!({"frames": [15]})).2, 1);
    a.go("view_frames", json!({"frames": [15]}));
    a.go("seek", json!({"frame": 20, "loop": [10, 40], "volume": 0.4, "play": false}));
    assert_eq!(dispatch("status", json!({})).unwrap()["loop"], json!([10, 40]));
    a.go("seek", json!({"loop": []}));
    assert_eq!(dispatch("status", json!({})).unwrap()["frame"], 20, "ending the loop leaves the playhead");
    a.go("show_in_app", json!({"panel": "effects", "clip_ids": [clip], "fit_timeline": true}));
    assert_eq!(dispatch("status", json!({})).unwrap()["show"]["panel"], "effects");
    a.no("show_in_app", json!({"panel": "vault"}));
    a.no("show_in_app", json!({"clip_ids": ["none"]}));
    dispatch("window", json!({"panel": "effects", "clips": [clip]})).unwrap();
    assert_eq!(a.go("get_project", json!({}))["selected_clips"], json!([clip]));

    // Looks.
    a.go("edit_timeline", json!({"commands": [{"operation": "add_effect", "clip_id": clip, "effect": "gaussian_blur"}, {"operation": "set_grade", "clip_id": clip, "grade": {"contrast": 0.2}}]}));
    let look = a.go("save_look", json!({"clip_id": clip, "name": "Soft"}))["look"].clone();
    a.go("apply_look", json!({"look_id": look, "clip_ids": [still]}));
    a.go("copy_look", json!({"from_clip_id": still, "clip_ids": [clip]}));
    a.go("copy_clips", json!({"clip_ids": [still], "to_frame": 420}));
    let v = a.go("freeze_frame", json!({"clip_id": still, "frame": 340}));
    assert!(v["created"].is_array(), "{v}");
    let f = a.go("save_frame", json!({"frame": 15, "name": "../Look here"}))["file"].as_str().unwrap().to_string();
    assert!(PathBuf::from(&f).exists() && !f.contains(".."), "{f}");
    a.go("add_scene", json!({"scene": "beach", "start": 700, "duration": 60}));

    // Tools that run on this computer.
    a.go("track_motion", json!({"clip_id": clip}));
    a.go("steady_video", json!({"clip_id": clip, "strength": 0.5}));
    a.go("attach_to_motion", json!({"tracked_clip_id": clip, "clip_id": title, "follow_size": false}));
    a.go("hide_tracked", json!({"clip_id": clip, "style": "blur", "width": 200, "height": 200}));
    // A title over footage goes behind the person: their cut-out lands right above it, for as long as the title lasts, without sound.
    let o = a.go("edit_timeline", json!({"commands": [{"operation": "add_text", "start": 10, "duration": 30, "text": {"content": "BEHIND"}}]}));
    let over = o["created"].as_array().unwrap().last().unwrap().clone();
    a.go("text_behind_person", json!({"clip_id": over}));
    let q = dispatch("state", json!({})).unwrap()["project"]["sequences"][0]["tracks"].as_array().unwrap().clone();
    let at = q.iter().position(|t| t["clips"].as_array().unwrap().iter().any(|c| c["id"] == over)).unwrap();
    let copy = &q[at + 1]["clips"][0];
    assert!(copy["start"] == 10 && copy["duration"] == 30 && copy["audio"]["muted"] == true && copy["effects"].as_array().unwrap().iter().any(|e| e["kind"] == "remove_background"), "{copy}");
    let p = dispatch("state", json!({})).unwrap()["project"].clone();
    let t = p["sequences"][0]["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap()).find(|c| c["id"] == json!(clip)).unwrap()["tracking"][0]["id"].clone();
    a.go("delete_tracking", json!({"clip_id": clip, "tracking": t}));
    a.go("hide_face", json!({"clip_id": clip, "style": "pixelate"}));
    a.go("follow_person", json!({"clip_id": clip}));
    a.go("reframe", json!({"clip_ids": [still]}));
    a.go("auto_color", json!({"clip_ids": [clip]}));
    a.go("custom_color", json!({"from_clip_id": still, "clip_ids": [clip], "strength": 0.9}));
    a.go("remove_background", json!({"clip_ids": [still]}));
    a.go("blur_background", json!({"clip_ids": [still]}));
    a.go("clean_voice", json!({"clip_ids": [clip]}));
    a.go("match_loudness", json!({"clip_ids": [clip], "target_lufs": -16}));
    if spoken {
        let v = a.go("get_transcript", json!({"from": 0, "to": 180, "language": "en"}));
        assert!(v.to_string().to_lowercase().contains("welcome"), "{v}");
        a.go("add_captions", json!({"language": "en", "words_per_line": 3, "from": 0, "to": 180}));
        a.go("find_silence", json!({"clip_id": clip}));
        a.go("remove_silence", json!({"clip_ids": [clip], "min_seconds": 0.8}));
    } else { for n in ["get_transcript", "add_captions", "find_silence", "remove_silence"] { a.used.insert(n.into()); } }
    a.go("import_captions", json!({"path": srt}));
    a.no("import_captions", json!({"path": film}));
    let v = a.go("get_project", json!({}));
    let words = v["timeline"]["tracks"].as_array().unwrap().iter().filter(|t| t["name"].as_str().unwrap_or("").to_lowercase().contains("caption") || t["name"].as_str().unwrap_or("").to_lowercase().contains("subtitle")).map(|t| t["id"].clone()).next().unwrap_or_else(|| panic!("{v}"));
    let said = a.go("translate_captions", json!({"track_id": words}));
    let put: Vec<Value> = said["lines"].as_array().unwrap().iter().map(|l| json!({"id": l["id"], "text": "வணக்கம்"})).collect();
    a.no("translate_captions", json!({"track_id": words, "language": "Klingon", "lines": put}));
    a.no("translate_captions", json!({"track_id": words, "language": "Tamil", "lines": [{"id": "clip_none", "text": "x"}]}));
    a.go("translate_captions", json!({"track_id": words, "language": "Tamil", "lines": put}));
    a.go("undo", json!({}));
    let f = a.go("export_captions", json!({"track_id": words, "name": "Words"}))["file"].as_str().unwrap().to_string();
    assert!(std::fs::read_to_string(f).unwrap().contains("-->"));
    let f = a.go("export_captions", json!({"track_id": words, "name": "Words", "format": "vtt"}))["file"].as_str().unwrap().to_string();
    let web = std::fs::read_to_string(&f).unwrap();
    assert!(f.ends_with(".vtt") && web.starts_with("WEBVTT\n\n1\n00:00:") && web.lines().filter(|l| l.contains("-->")).all(|l| !l.contains(',')), "{web}");

    // Music.
    let beds: Vec<Value> = a.try_it("list_library", json!({"kind": "sounds"})).1.as_array().unwrap().iter().filter(|s| s["bpm"].as_f64().unwrap_or(0.0) > 0.0).cloned().collect();
    a.go("add_sound", json!({"sound": beds[0]["id"], "start": 0, "duration": 600}));
    let v = a.go("get_project", json!({}));
    let music = v["timeline"]["tracks"].as_array().unwrap().iter().filter(|t| t["kind"] == "audio").flat_map(|t| t["clips"].as_array().unwrap().clone()).next().unwrap()["id"].as_str().unwrap().to_string();
    let bed = v["media"].as_array().unwrap().iter().rfind(|m| m["kind"] == "audio").unwrap()["id"].clone();
    a.go("detect_beats", json!({"media_id": bed}));
    a.go("mark_beats", json!({"music_clip_id": music}));
    let pics: Vec<String> = { let mut c = a.clips(); c.retain(|c| c.1 >= 300 && c.1 < 700 && c.0 != music); c.into_iter().map(|c| c.0).take(2).collect() };
    a.go("sync_to_beat", json!({"clip_ids": pics, "music_clip_id": music, "every": 2}));
    let v = a.go("edit_timeline", json!({"commands": [{"operation": "add_clip", "media_id": talk, "start": 900}]}));
    let last = first(&v);
    // One steady shot has nowhere to split, and the tool says so rather than changing anything.
    let (ok, v, _) = a.try_it("split_scenes", json!({"clip_id": last}));
    assert!(ok || v.to_string().to_lowercase().contains("shot") || v.to_string().to_lowercase().contains("scene"), "{v}");
    a.used.insert("split_scenes".into());

    // The same talk on a separate recorder, started a second later.
    if spoken {
        let rec = root.join("recorder.wav");
        keo_media::run(keo_media::ffmpeg().args(["-ss", "1", "-i"]).arg(&film).args(["-vn", "-af", "volume=0.4,highpass=200", "-y"]).arg(&rec)).unwrap();
        let m = a.go("import_media", json!({"paths": [rec]}))["imported"][0]["media_id"].clone();
        let r = first(&a.go("edit_timeline", json!({"commands": [{"operation": "add_clip", "media_id": m, "start": 2000}]})));
        a.no("sync_sound", json!({"camera_clip_id": last, "sound_clip_id": last}));
        a.go("sync_sound", json!({"camera_clip_id": last, "sound_clip_id": r}));
        assert_eq!(a.clips().iter().find(|c| c.0 == r).unwrap().1, 930, "one second into the camera clip");
        a.go("match_loudness", json!({"clip_ids": [last, r]}));
    } else { a.used.insert("sync_sound".into()); }

    // Versions, projects and files.
    a.go("save_project", json!({}));
    let ver = a.go("save_version", json!({"name": "Before the end"}))["version"].clone();
    a.go("edit_timeline", json!({"commands": [{"operation": "remove_clips", "clip_ids": [last]}]}));
    let n = a.clips().len();
    a.go("list_versions", json!({}));
    a.go("restore_version", json!({"version_id": ver}));
    assert_eq!(a.clips().len(), n + 1);
    a.no("close_project", json!({}));
    a.go("save_project", json!({}));
    let packed = a.go("pack_project", json!({"name": "Packed", "files": "used"}))["path"].clone();
    assert!(packed.as_str().unwrap().ends_with("Packed.keoz"));
    a.go("copy_media_into_project", json!({"media_ids": [photo]}));
    assert!(face.exists(), "originals stay");
    let moved = root.join("moved"); std::fs::create_dir_all(&moved).unwrap();
    std::fs::copy(&film, moved.join("talk.mp4")).unwrap();
    a.go("relink_media", json!({"media_id": talk, "path": moved.join("talk.mp4")}));
    a.no("relink_media", json!({"media_id": talk, "path": "/etc/hosts"}));
    a.go("find_missing_media", json!({"folder": root}));
    a.go("remove_media", json!({"media_ids": [photo]}));
    assert!(face.exists(), "removing from the project keeps the file");
    a.go("undo", json!({}));

    // Exports.
    let v = a.go("export_video", json!({"name": "Short", "height": 480, "from": 0, "to": 30, "codec": "h265", "container": "mov", "bitrate_kbps": 1500}));
    let id = v["task"].as_str().unwrap_or_else(|| panic!("{v}")).to_string();
    let mut v = json!({});
    for _ in 0..200 { v = a.try_it("check_task", json!({"task": id})).1; if !["waiting", "rendering"].contains(&v["state"].as_str().unwrap_or("")) { break; } std::thread::sleep(std::time::Duration::from_millis(200)); }
    a.used.insert("check_task".into());
    assert_eq!(v["state"], "done", "{v}");
    let out = v["file"].as_str().or(v["path"].as_str()).unwrap_or_else(|| panic!("{v}")).to_string();
    let info = keo_media::probe::probe(&out).unwrap();
    let secs: f64 = info["duration"].as_f64().unwrap_or(0.0);
    assert!((secs - 1.0).abs() < 0.2 && info["codec"] == "hevc", "{info}");
    a.no("export_video", json!({"codec": "h264", "container": "exe"}));
    let v = a.go("export_video", json!({"name": "Long", "height": 720}));
    a.go("cancel_task", json!({"task": v["task"]}));
    a.no("cancel_task", json!({"task": "none"}));

    // Templates.
    let l = a.go("list_templates", json!({}));
    let tpl = l[0]["id"].as_str().or(l["templates"][0]["id"].as_str()).unwrap_or_else(|| panic!("{l}")).to_string();
    a.go("get_template", json!({"template_id": tpl}));
    a.go("preview_template", json!({"template_id": tpl}));
    a.go("preview_template", json!({"stop": true}));
    let mine = a.go("copy_template", json!({"template_id": tpl, "name": "My style"}))["template_id"].clone();
    let mut full = a.go("get_template", json!({"template_id": mine}));
    full["description"] = json!("Mine now");
    a.go("save_template", json!({"template": full, "publish": true}));
    a.no("save_template", json!({"template": {"id": tpl}}));
    a.go("apply_template", json!({"template_id": tpl, "media_ids": [talk], "seconds": 6}));

    // Two cameras of one event, far away from the rest, and slow motion.
    let second = root.join("second.mp4");
    keo_media::run(keo_media::ffmpeg().args(["-ss", "0.5", "-i"]).arg(&film).args(["-c:v", "mpeg4", "-q:v", "4", "-c:a", "aac", "-y"]).arg(&second)).unwrap();
    let other = a.go("import_media", json!({"paths": [second]}))["imported"][0]["media_id"].clone();
    let put = |at: i64, m: &Value| { let t = dispatch("edit", json!({"commands": [{"operation": "add_track", "kind": "video"}]})).unwrap()["created"][0].clone(); dispatch("edit", json!({"commands": [{"operation": "add_clip", "media_id": m, "track_id": t, "start": at, "duration": 150}]})).unwrap()["created"][0].as_str().unwrap().to_string() };
    let (one, two, slow) = (put(20000, &json!(talk)), put(20000, &other), put(30000, &json!(talk)));
    a.no("line_up_cameras", json!({"clip_ids": [one.clone(), slow.clone()]}));
    a.go("line_up_cameras", json!({"clip_ids": [one, two]}));
    a.go("switch_camera", json!({"clip_id": one, "frame": 20060}));
    assert!(a.clips().iter().any(|c| c.0 == two && (c.1 - 20015).abs() <= 1), "half a second later: {:?}", a.clips());
    assert!(a.clips().iter().any(|c| c.1 == 20060), "the other camera was cut there");
    a.no("switch_camera", json!({"clip_id": one}));
    a.no("smooth_slow_motion", json!({"clip_id": slow}));
    dispatch("edit", json!({"commands": [{"operation": "set_speed", "clip_id": slow, "speed": 0.5}]})).unwrap();
    a.go("smooth_slow_motion", json!({"clip_id": slow}));
    // A photo becomes a person, what is behind them and a camera. A video has no single picture to cut up.
    let flat = put(40000, &json!(photo));
    a.no("photo_3d", json!({"clip_id": slow}));
    a.go("photo_3d", json!({"clip_id": flat, "movement": "push_in"}));
    let p = dispatch("state", json!({})).unwrap()["project"].clone();
    let q = p["sequences"].as_array().unwrap().iter().find(|s| s["id"] == p["active_sequence"]).unwrap()["tracks"].as_array().unwrap().clone();
    let at = q.iter().position(|t| t["clips"].as_array().unwrap().iter().any(|c| c["id"] == flat)).unwrap();
    assert!([1, 2, 3].map(|k| q[at + k]["clips"][0]["start"] == 40000) == [true; 3] && q[at + 3]["clips"][0]["camera"].is_object() && q[at]["clips"][0]["enabled"] == false, "{}", q[at]);

    // Leaving.
    a.go("save_project_as", json!({"name": "A copy"}));
    let v = a.go("list_projects", json!({}));
    a.go("close_project", json!({}));
    assert_eq!(a.try_it("get_project", json!({})).1["open"], false);
    let id = v.as_array().or(v["projects"].as_array()).unwrap()[0]["id"].clone();
    a.go("open_project", json!({"project_id": id}));
    let file = dispatch("state", json!({})).unwrap()["path"].clone();
    a.go("open_project", json!({"path": file}));
    a.no("open_project", json!({"path": "/etc/hosts"}));
    let came = a.go("open_project", json!({"path": packed}));
    assert!(came["missing"] == 0 && dispatch("state", json!({})).unwrap()["path"] != file, "{came}");
    let font = ["/System/Library/Fonts/Supplemental/Arial.ttf", "C:\\Windows\\Fonts\\arial.ttf"].into_iter().find(|p| std::path::Path::new(p).exists());
    if let Some(f) = font { a.go("add_font", json!({"path": f})); }
    a.no("add_font", json!({"path": face}));
    a.no("set_plugin", json!({"plugin_id": "none", "on": true}));
    a.go("clear_cache", json!({}));

    // Every tool in the list was used, and none is missing from it. Plugins and fonts depend on the computer.
    let all: BTreeSet<String> = a.ask("tools/list", json!({}))["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
    println!("{} tools", all.len());
    let left: Vec<&String> = all.difference(&a.used).filter(|n| !["set_plugin", "add_font"].contains(&n.as_str())).collect();
    assert!(a.bad.is_empty(), "\n{}", a.bad.join("\n"));
    assert!(left.is_empty(), "never tried: {left:?}");
    let _ = std::fs::remove_dir_all(&a.root);
}
