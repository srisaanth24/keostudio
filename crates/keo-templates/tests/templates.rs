use keo_media::analysis::{Analysis, Shot as S};
use keo_templates::{library, *};
use keo_timeline::*;
use serde_json::json;
use std::sync::Once;
fn init() { static O: Once = Once::new(); O.call_once(|| std::env::set_var("KEO_DATA_DIR", std::env::temp_dir().join(format!("keo-tpl-{}", std::process::id())))); }
fn asset(id: &str, kind: &str, secs: f64, audio: bool) -> MediaAsset { serde_json::from_value(json!({"id": id, "name": id, "path": format!("/{id}"), "kind": kind, "duration": secs, "fps": 30.0, "width": 1920, "height": 1080, "has_audio": audio})).unwrap() }
fn footage(n: usize, secs: f64) -> Vec<Footage> {
    (0..n).map(|i| {
        let still = i % 5 == 4;
        let a = asset(&format!("m{i}"), if still { "image" } else { "video" }, if still { 0.0 } else { secs }, !still);
        let shots = (0..(secs / 6.0).ceil() as usize).map(|k| { let s = k as f64 * 6.0; S { start: s, end: (s + 6.0).min(secs), motion: ((i + k) % 4) as f64 / 4.0, brightness: (i % 3) as f64 / 3.0, saturation: 0.5, sharpness: 0.6, faces: (k % 2) as u32, shake: 0.1, travel: 0.0, crushed: 0.0, blown: 0.0, peak: s + 2.0 } }).filter(|s| s.end - s.start > 0.3).collect();
        Footage { asset: a, analysis: (!still).then_some(Analysis { shots }), speech: vec![(0.5, secs * 0.4), (secs * 0.5, secs * 0.9)] }
    }).collect()
}
fn project(f: &[Footage]) -> Project { let mut p = Project::new("t", Default::default()); p.media = f.iter().map(|x| x.asset.clone()).collect(); p }
fn sound(id: &str) -> keo_core::Result<MediaAsset> { Ok(asset(&format!("snd_{id}"), "audio", if id.starts_with("music") { 60.0 } else { 1.5 }, true)) }

#[test]
fn all_twenty_adapt_to_any_footage() {
    init();
    let list = library::builtin();
    assert_eq!(list.len(), 20);
    let cats: std::collections::HashSet<_> = list.iter().map(|t| t.category.clone()).collect();
    assert_eq!(cats.len(), 20);
    for t in &list {
        t.validate().unwrap();
        for (n, secs) in [(1, 3.0), (1, 40.0), (5, 12.0), (14, 25.0)] {
            let f = footage(n, secs);
            let beats: Vec<f64> = (0..2000).map(|i| i as f64 * 0.5).collect();
            let d = decide(t, &f, &Request { beats: beats.clone(), ..Default::default() }).unwrap();
            let b = build(&project(&f), t, &d, None, &sound).unwrap_or_else(|e| panic!("{} n={n} secs={secs}: {e}", t.name));
            let p = b.project;
            p.check().unwrap();
            let main = &p.seq().tracks[p.seq().tracks.iter().position(|t| t.kind == TrackKind::Video).unwrap()];
            assert_eq!(main.clips.len(), d.shots.len());
            assert!(main.clips.windows(2).all(|w| w[0].end() == w[1].start), "{}: gap", t.name);
            for c in &main.clips { if let Some(l) = p.source_len(c) { assert!(c.source_in + time::source_span(c) <= l + 1, "{}: {} past the end", t.name, c.name); } }
            let end = main.end();
            assert!(p.seq().tracks.iter().all(|t| t.end() <= end), "{}: something runs past the footage", t.name);
            if n == 14 {
                let want = if t.placement.mode == Mode::Full { return_full(&f, t) } else { t.seconds };
                let got = p.settings.fps.secs(end as f64);
                assert!((got - want).abs() < want * 0.12 + 1.0, "{}: {got:.1}s instead of {want:.1}s", t.name);
                assert!(p.seq().tracks.iter().flat_map(|t| &t.clips).any(|c| matches!(c.source, ClipSource::Text { .. })), "{}", t.name);
                if t.placement.sync_to_beat { let fps = p.settings.fps; let on = main.clips.iter().filter(|c| { let s = fps.secs(c.start as f64) * 2.0; (s - s.round()).abs() < 0.12 }).count(); assert!(on * 10 >= main.clips.len() * 7, "{}: {on}/{} cuts on the beat", t.name, main.clips.len()); }
                let used: std::collections::HashSet<_> = d.shots.iter().map(|s| &s.media_id).collect();
                assert!(used.len() >= 6, "{} only used {} files", t.name, used.len());
            }
        }
    }
}
fn return_full(f: &[Footage], t: &Template) -> f64 { f.iter().map(|x| if x.asset.is_still() { 5.0 } else if t.placement.remove_silence { x.speech.iter().map(|s| s.1 - s.0).sum() } else { x.asset.duration }).sum() }
#[test]
fn existing_edits_and_bad_plans_are_safe() {
    init();
    let f = footage(3, 10.0);
    let t = library::get("instagram-reel", None).unwrap();
    let d = decide(&t, &f, &Request { seconds: 6.0, ..Default::default() }).unwrap();
    let a = build(&project(&f), &t, &d, None, &sound).unwrap().project;
    assert_eq!((a.settings.width, a.settings.height), (1080, 1920));
    let b = build(&a, &library::get("travel-film", None).unwrap(), &decide(&library::get("travel-film", None).unwrap(), &f, &Request::default()).unwrap(), None, &sound).unwrap();
    assert_eq!(b.project.sequences.len(), 2);
    assert_eq!(b.project.sequence(&a.active_sequence).unwrap(), a.seq());
    assert!(!b.notes.is_empty());
    let mut bad = d.clone(); bad.shots[0].media_id = "nope".into();
    assert!(build(&a, &t, &bad, None, &sound).is_err());
    let mut bad = d.clone(); bad.shots[0].section = "nope".into();
    assert!(build(&a, &t, &bad, None, &sound).unwrap_err().to_string().contains("Sections:"));
    let mut bad = d; bad.shots[0].start = 99.0;
    assert!(build(&a, &t, &bad, None, &sound).is_err());
}
#[test]
fn creator_workflow() {
    init();
    let t = library::copy("travel-film", "My Trip").unwrap();
    assert_eq!((t.id.as_str(), t.status), ("my-trip", Status::Draft));
    let mut e = t.clone(); e.ai_instructions = "Slower".into();
    assert_eq!(library::save(e.clone()).unwrap().version, "1.0.0");
    library::set_status("my-trip", "1.0.0", Status::Published).unwrap();
    // A published version stays as it was; edits go to the next one.
    e.description = "Changed".into();
    assert_eq!(library::save(e).unwrap().version, "1.1.0");
    assert_ne!(library::get("my-trip", Some("1.0.0")).unwrap().description, "Changed");
    assert_eq!(library::get("my-trip", None).unwrap().version, "1.0.0");
    assert_eq!(library::versions("my-trip").len(), 2);
    let f = std::env::temp_dir().join(format!("keo-tpl-{}/x.json", std::process::id()));
    library::export("my-trip", Some("1.1.0"), &f).unwrap();
    assert!(library::import(&f).is_err());
    library::delete("my-trip", "1.1.0").unwrap();
    assert_eq!(library::import(&f).unwrap().description, "Changed");
    assert!(library::delete("travel-film", "1.0.0").is_err());
    let mut b = t; b.sections[0].transitions[0].kind = "nope".into();
    assert!(library::save(b).is_err());
}
