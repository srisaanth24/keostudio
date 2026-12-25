//! Runs the complete AI loop against a stand-in for both services on this computer.
use keo_ai::*;
use keo_core::{KeoError, Result};
use keo_provider::keys;
use keo_timeline::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex, OnceLock};

type Handler = Box<dyn Fn(&str, &Value, usize) -> (u16, Value) + Send>;
struct Server { seen: Mutex<Vec<(String, String, Value)>>, handler: Mutex<Handler> }
static LOCK: Mutex<()> = Mutex::new(());
fn server() -> &'static Server {
    static S: OnceLock<&'static Server> = OnceLock::new();
    S.get_or_init(|| {
        let s: &'static Server = Box::leak(Box::new(Server { seen: Default::default(), handler: Mutex::new(Box::new(|_, _, _| (500, json!({})))) }));
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        keo_provider::use_local_server(&format!("http://127.0.0.1:{}", l.local_addr().unwrap().port())).unwrap();
        keys::use_memory();
        keys::set("anthropic", "sk-ant-secret-key-1").unwrap();
        keys::set("openai", "sk-secret-key-2").unwrap();
        std::thread::spawn(move || for c in l.incoming() {
            let mut c = c.unwrap();
            std::thread::spawn(move || {
                let mut r = BufReader::new(c.try_clone().unwrap());
                loop {
                    let (mut line, mut head, mut len) = (String::new(), String::new(), 0);
                    if r.read_line(&mut line).unwrap_or(0) == 0 { return; }
                    loop { let mut h = String::new(); r.read_line(&mut h).unwrap(); if h.trim().is_empty() { break; } let l = h.to_lowercase(); if let Some(n) = l.strip_prefix("content-length:") { len = n.trim().parse().unwrap(); } head += &l; }
                    let mut b = vec![0; len];
                    r.read_exact(&mut b).unwrap();
                    let v: Value = serde_json::from_slice(&b).unwrap_or_default();
                    let path = line.split(' ').nth(1).unwrap().to_string();
                    let n = { let mut q = s.seen.lock().unwrap(); q.push((path.clone(), head, v.clone())); q.len() - 1 };
                    let (st, out) = (s.handler.lock().unwrap())(&path, &v, n);
                    let o = out.to_string();
                    let _ = write!(c, "HTTP/1.1 {st} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{o}", o.len());
                }
            });
        });
        s
    })
}
fn with(h: impl Fn(&str, &Value, usize) -> (u16, Value) + Send + 'static) -> &'static Server { let s = server(); s.seen.lock().unwrap().clear(); *s.handler.lock().unwrap() = Box::new(h); s }
fn claude(content: Value, stop: &str) -> (u16, Value) { (200, json!({"id": "msg_1", "type": "message", "role": "assistant", "model": "claude-opus-5-6", "content": content, "stop_reason": stop, "stop_sequence": null, "usage": {"input_tokens": 1000, "output_tokens": 100, "cache_read_input_tokens": 500, "cache_creation_input_tokens": 0}})) }
fn gpt(msg: Value, stop: &str) -> (u16, Value) { (200, json!({"id": "c", "model": "gpt-x", "choices": [{"index": 0, "message": msg, "finish_reason": stop}], "usage": {"prompt_tokens": 1000, "completion_tokens": 50}})) }

struct Fake;
impl Host for Fake {
    fn analysis(&self, _: &Project, _: &str) -> Result<Value> { Ok(json!({"shots": [{"start": 0.0, "end": 8.0}]})) }
    fn frames(&self, _: &Project, f: &[i64]) -> Result<Vec<Vec<u8>>> { Ok(f.iter().map(|_| vec![0xff, 0xd8, 0xff]).collect()) }
    fn media_frames(&self, _: &Project, _: &str, f: &[f64]) -> Result<Vec<Vec<u8>>> { Ok(f.iter().map(|_| vec![0xff, 0xd8, 0xff]).collect()) }
    fn beats(&self, _: &Project, _: &str) -> Result<Value> { Ok(json!({})) }
    fn silence(&self, _: &Project, _: &str) -> Result<Value> { Ok(json!([])) }
    fn sound(&self, id: &str) -> Result<MediaAsset> { Ok(serde_json::from_value(json!({"id": format!("snd_{id}"), "name": id, "path": format!("/{id}.wav"), "kind": "audio", "duration": 2.0, "has_audio": true})).unwrap()) }
    fn library(&self, k: &str) -> Value { json!([k]) }
    fn progress(&self, _: &str) {}
}
fn project() -> (Project, String, String) {
    let mut p = Project::new("t", Default::default());
    p.media.push(serde_json::from_value(json!({"id": "m1", "name": "Beach.mp4", "path": "/beach.mp4", "kind": "video", "duration": 20.0, "fps": 30.0, "width": 1920, "height": 1080, "has_audio": true})).unwrap());
    let mut id = vec![];
    for s in [0, 90] { let (q, o) = ops::apply(&p, &[serde_json::from_value(json!({"operation": "add_clip", "media_id": "m1", "start": s, "duration": 90})).unwrap()]).unwrap(); p = q; id.push(o.created[0].clone()); }
    (p, id[0].clone(), id[1].clone())
}
fn go(provider: &str, model: &str, p: &Project, a: &Ask) -> Result<Proposal> { let mut c = keo_provider::chat(provider, model, "medium", system(), toolbox(a))?; run(c.as_mut(), &Fake, p, a, &Default::default()) }

#[test]
fn claude_edits_a_draft_and_sees_errors() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (p, a, b) = project();
    let (a1, b1) = (a.clone(), b.clone());
    let s = with(move |path, v, n| {
        assert!(path.starts_with("/v1/messages"));
        assert_eq!(v["model"], "claude-opus-5-6");
        match n {
            0 => claude(json!([{"type": "thinking", "thinking": "", "signature": "sig"}, {"type": "tool_use", "id": "t1", "name": "apply_edits", "input": {"commands": [{"operation": "set_transition", "clip_id": b1, "edge": "in", "transition": {"kind": "whip_pan", "duration": 12}}, {"operation": "set_grade", "clip_id": "nope", "grade": {"contrast": 10}}]}}]), "tool_use"),
            1 => { let r = &v["messages"][2]["content"][0]; assert_eq!(r["is_error"], true); assert!(r["content"].to_string().contains("Command 1 failed")); assert_eq!(v["messages"][1]["content"][0]["signature"], "sig"); claude(json!([{"type": "tool_use", "id": "t2", "name": "apply_edits", "input": {"commands": [{"operation": "set_grade", "clip_id": a1, "grade": {"contrast": 10}}]}}, {"type": "tool_use", "id": "t3", "name": "add_sound", "input": {"sound": "whoosh", "start": 84}}]), "tool_use") }
            _ => claude(json!([{"type": "text", "text": "Added a whip pan."}]), "end_turn"),
        }
    });
    let before = p.clone();
    let r = go("anthropic", "claude-opus-5-6", &p, &Ask { prompt: "Add a whip pan".into(), ..Default::default() }).unwrap();
    assert_eq!(p, before);
    assert_eq!(r.summary, "Added a whip pan.");
    assert_eq!(r.project.seq().clip(&b).unwrap().transition_in.as_ref().unwrap().kind, "whip_pan");
    assert_eq!(r.project.seq().clip(&a).unwrap().grade.contrast, 10.0);
    assert_eq!(r.changes.len(), 3, "{:?}", r.changes);
    assert!((r.usage.cost("claude-opus-5-6").unwrap() - 3.0 * (1000.0 * 4.0 + 500.0 * 0.2 + 100.0 * 20.0) / 1e6).abs() < 1e-9);
    let q = s.seen.lock().unwrap();
    assert!(q[0].1.contains("authorization: bearer sk-ant-secret-key-1") && q[0].1.contains("server-side-fallback-2026-07-01"), "{}", q[0].1);
    // History only grows, and nothing visual is offered or sent without consent.
    let (m0, m2) = (q[0].2["messages"].as_array().unwrap(), q[2].2["messages"].as_array().unwrap());
    let plain = |v: &Value| { let mut v = v.clone(); if let Some(c) = v["content"].as_array_mut() { for x in c { x.as_object_mut().unwrap().remove("cache_control"); } } v };
    assert_eq!(plain(&m0[0]), plain(&m2[0]));
    assert!(!q[0].2["tools"].to_string().contains("view_frames") && !q.iter().any(|x| x.2.to_string().contains("\"image\"")));
    assert!(!q[0].2.to_string().contains("/beach.mp4"), "file paths stay on this computer");
}
#[test]
fn openai_edits_with_frames_when_allowed() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (p, a, _) = project();
    let a1 = a.clone();
    let s = with(move |path, _, n| {
        assert_eq!(path, "/v1/chat/completions");
        let call = |id: &str, name: &str, v: Value| gpt(json!({"role": "assistant", "content": null, "tool_calls": [{"id": id, "type": "function", "function": {"name": name, "arguments": v.to_string()}}]}), "tool_calls");
        match n { 0 => call("c1", "view_frames", json!({"frames": [0, 90]})), 1 => call("c2", "apply_edits", json!({"commands": [{"operation": "add_effect", "clip_id": a1, "effect": "glow"}]})), _ => gpt(json!({"role": "assistant", "content": "Done."}), "stop") }
    });
    let r = go("openai", "gpt-x", &p, &Ask { prompt: "Glow".into(), frames: true, ..Default::default() }).unwrap();
    assert_eq!((r.frames_sent, r.project.seq().clip(&a).unwrap().effects.len()), (2, 1));
    assert_eq!(r.usage.cost("gpt-x"), None);
    let q = s.seen.lock().unwrap();
    assert!(q[0].1.contains("authorization: bearer sk-secret-key-2"));
    assert!(q[1].2["messages"].to_string().contains("data:image/jpeg;base64"));
}
#[test]
fn selection_scope_private_commands_and_refusals() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (p, a, b) = project();
    let (a1, b1) = (a.clone(), b.clone());
    let s = with(move |_, _, n| match n {
        0 => claude(json!([{"type": "tool_use", "id": "t1", "name": "apply_edits", "input": {"commands": [{"operation": "set_grade", "clip_id": b1, "grade": {"exposure": 1}}]}}, {"type": "tool_use", "id": "t2", "name": "apply_edits", "input": {"commands": [{"operation": "remove_media", "media_ids": ["m1"]}]}}, {"type": "tool_use", "id": "t3", "name": "apply_edits", "input": {"commands": [{"operation": "set_grade", "clip_id": a1, "grade": {"exposure": 1}}]}}]), "tool_use"),
        _ => claude(json!([{"type": "text", "text": "ok"}]), "end_turn"),
    });
    let r = go("anthropic", "claude-opus-5-6", &p, &Ask { mode: Mode::Selection, clips: vec![a.clone()], ..Default::default() }).unwrap();
    assert_eq!(r.project.seq().clip(&b), p.seq().clip(&b));
    assert_eq!(r.project.seq().clip(&a).unwrap().grade.exposure, 1.0);
    assert_eq!(r.changes.len(), 1);
    let e: Vec<bool> = s.seen.lock().unwrap()[1].2["messages"][2]["content"].as_array().unwrap().iter().map(|r| r["is_error"] == true).collect();
    assert_eq!(e, [true, true, false]);
    with(|_, _, _| claude(json!([]), "refusal"));
    assert!(go("anthropic", "claude-opus-5-6", &p, &Ask::default()).unwrap_err().to_string().contains("declined"));
    assert!(!toolbox(&Ask { mode: Mode::Assist, ..Default::default() }).iter().any(|t| t.name == "apply_edits"));
}
#[test]
fn template_plans_fallbacks_errors_and_cancel() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (p, ..) = project();
    with(|_, _, n| match n {
        // A fallback happened: the declined model's tool call must be ignored.
        0 => claude(json!([{"type": "tool_use", "id": "old", "name": "apply_edits", "input": {"commands": []}}, {"type": "fallback", "from": {"model": "claude-opus-5-6"}, "to": {"model": "claude-opus-5-5"}, "trigger": {"type": "refusal", "category": null}}, {"type": "tool_use", "id": "t1", "name": "submit_plan", "input": {"texts": {"title": "AI title"}, "shots": [{"section": "opening", "media_id": "m1", "start": 1, "seconds": 4}, {"section": "story", "media_id": "m1", "start": 8, "seconds": 4}, {"section": "closing", "media_id": "m1", "start": 13, "seconds": 4}]}}]), "tool_use"),
        _ => claude(json!([{"type": "text", "text": "Built."}]), "end_turn"),
    });
    let t = keo_templates::library::get("cinematic-documentary", None).unwrap();
    let r = go("anthropic", "claude-opus-5-6", &p, &Ask { mode: Mode::Template, template: Some(t), texts: [("title".to_string(), "My words".to_string())].into(), ..Default::default() }).unwrap();
    assert_eq!(r.project.sequences.len(), 2);
    let all = serde_json::to_string(r.project.seq()).unwrap();
    assert!(all.contains("My words") && !all.contains("AI title") && all.contains("fade_black"));
    assert_eq!(server().seen.lock().unwrap()[1].2["messages"][2]["content"].as_array().unwrap().len(), 1);
    for (st, want) in [(401, "did not accept"), (403, "not allowed"), (404, "does not know")] {
        with(move |_, _, _| (st, json!({"type": "error", "error": {"type": "x", "message": "bad key sk-ant-secret-key-1"}})));
        let e = go("anthropic", "claude-opus-5-6", &p, &Ask::default()).unwrap_err().to_string();
        assert!(e.contains(want) && !e.contains("secret"), "{e}");
        with(move |_, _, _| (st, json!({"error": {"message": "bad key sk-secret-key-2"}})));
        let e = go("openai", "gpt-x", &p, &Ask::default()).unwrap_err().to_string();
        assert!(e.contains(want) && !e.contains("secret"), "{e}");
    }
    with(|_, _, _| { std::thread::sleep(std::time::Duration::from_secs(3)); claude(json!([]), "end_turn") });
    let stop = Arc::new(AtomicBool::new(false));
    let s2 = stop.clone();
    std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(200)); s2.store(true, Ordering::Relaxed); });
    let a = Ask::default();
    let mut c = keo_provider::chat("anthropic", "claude-opus-5-6", "medium", system(), toolbox(&a)).unwrap();
    let t = std::time::Instant::now();
    assert!(matches!(run(c.as_mut(), &Fake, &p, &a, &stop), Err(KeoError::Cancelled)) && t.elapsed().as_secs_f64() < 1.0);
}
#[test]
fn model_lists_and_speech_services() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    with(|p, _, _| if p.starts_with("/v1/models?") { (200, json!({"data": [{"type": "model", "id": "claude-opus-5-6", "display_name": "Claude Opus 5.6", "created_at": "2026-12-01T00:00:00Z", "lifecycle": "active"}], "has_more": false, "first_id": "a", "last_id": "b"})) } else if p == "/v1/models" { (200, json!({"data": [{"id": "gpt-9", "created": 5, "object": "model"}, {"id": "gpt-9-audio", "created": 6}], "has_more": false, "first_id": "a", "last_id": "b"})) } else { (200, json!({"words": [{"word": " Hello", "start": 0.1, "end": 0.4}], "data": [{"b64_json": "iVBORw=="}]})) });
    let o = keo_provider::models("openai").unwrap();
    assert_eq!(o.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["gpt-9"]);
    let c = keo_provider::models("anthropic").unwrap();
    assert_eq!((c[0].name.as_str(), c[0].input), ("Claude Opus 5.6", Some(4.0)));
    let w = keo_provider::transcribe(vec![1, 2, 3], "a.m4a", None, &Default::default()).unwrap();
    assert_eq!((w[0].text.as_str(), w[0].start), ("Hello", 0.1));
    assert_eq!(keo_provider::picture("cat", "1024x1024", &Default::default()).unwrap()[1], b'P');
}
#[test]
fn every_edit_command_is_offered_with_a_schema() {
    let t = toolbox(&Ask::default());
    let s = t.iter().find(|t| t.name == "apply_edits").unwrap().schema.to_string();
    for k in ["add_clip", "apply_speed_ramp", "set_keyframes", "add_mask", "nest_clips", "set_audio"] { assert!(s.contains(k), "{k}"); }
    for k in ["remove_media", "paste_clips", "put_clip"] { assert!(!s.contains(k), "{k} must stay private"); }
}
