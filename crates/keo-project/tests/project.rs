use keo_project::*;
use keo_timeline::{ops::apply, *};
use serde_json::json;
use std::sync::{Arc, Once};
fn dir() -> std::path::PathBuf { static O: Once = Once::new(); let d = std::env::temp_dir().join(format!("keo-project-{}", std::process::id())); O.call_once(|| { std::fs::create_dir_all(&d).unwrap(); std::env::set_var("KEO_DATA_DIR", d.join("data")); }); d }
fn media(name: &str) -> String {
    let f = dir().join(name);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    let mut w = keo_audio_header(48000); w.extend(vec![0u8; 48000 * 4]);
    std::fs::write(&f, w).unwrap();
    f.to_string_lossy().into()
}
fn keo_audio_header(n: u32) -> Vec<u8> { let d = n * 4; let mut h = b"RIFF".to_vec(); h.extend((36 + d).to_le_bytes()); h.extend(b"WAVEfmt "); h.extend(16u32.to_le_bytes()); h.extend(1u16.to_le_bytes()); h.extend(2u16.to_le_bytes()); h.extend(48000u32.to_le_bytes()); h.extend(192000u32.to_le_bytes()); h.extend(4u16.to_le_bytes()); h.extend(16u16.to_le_bytes()); h.extend(b"data"); h.extend(d.to_le_bytes()); h }
fn with(name: &str, file: &str) -> Project {
    let mut p = Project::new(name, Default::default());
    let m = asset(&media(file)).unwrap();
    let id = m.id.clone();
    p.media.push(m);
    apply(&p, &[serde_json::from_value(json!({"operation":"add_clip","media_id":id,"start":0,"duration":20})).unwrap()]).unwrap().0
}
#[test]
fn save_load_duplicate_and_reject_bad_files() {
    let p = with("One", "a/one.wav");
    let f = dir().join("one.keo");
    save(&p, &f).unwrap();
    assert_eq!(load(&f).unwrap(), p);
    std::fs::write(dir().join("bad.keo"), "{\"x\":").unwrap();
    assert!(load(&dir().join("bad.keo")).is_err());
    let mut v = serde_json::to_value(&p).unwrap(); v["format_version"] = json!(99);
    assert!(parse(v.to_string().as_bytes()).unwrap_err().to_string().contains("newer"));
}
#[test]
fn undo_redo_and_merging() {
    let (a, mut h) = (Arc::new(Project::new("a", Default::default())), History::default());
    let name = |n: &str| { let mut p = (*a).clone(); p.name = n.into(); Arc::new(p) };
    let (b, c, d) = (name("b"), name("c"), name("d"));
    h.push("Slide", "k", a.clone(), b.clone());
    h.push("Slide", "k", b, c.clone());
    h.push("Cut", "", c.clone(), d.clone());
    assert_eq!(h.labels().0, ["Slide", "Cut"]);
    assert_eq!(h.undo().unwrap().1.name, "c");
    assert_eq!(h.undo().unwrap().1.name, "a");
    assert!(h.undo().is_none());
    assert_eq!(h.redo().unwrap().1.name, "c");
    h.push("New", "", c, d);
    assert!(h.redo().is_none());
}
#[test]
fn recovery_versions_and_history_records() {
    let s = Store::open(&dir().join("t.db")).unwrap();
    let mut p = Project::new("R", Default::default());
    for i in 0..25 { p.name = format!("R{i}"); s.autosave(&p, std::path::Path::new("/x/R.keo")).unwrap(); }
    assert_eq!(s.autosaves(&p.id).unwrap().len(), 20);
    let r = s.recoverable().unwrap();
    assert_eq!((r.len(), r[0].name.as_str()), (1, "R24"));
    assert_eq!(s.snapshot(&r[0].id).unwrap().0.name, "R24");
    s.settled(&p.id).unwrap();
    assert!(s.recoverable().unwrap().is_empty());
    let v = s.add_version(&p, "Rough cut").unwrap();
    assert_eq!(s.versions(&p.id).unwrap()[0].name, "Rough cut");
    s.delete_version(&v).unwrap();
    assert!(s.snapshot(&v).is_err());
    s.set("k", &json!({"a": 1})).unwrap();
    assert_eq!(s.get("k")["a"], 1);
    s.ai_add(&store::AiRecord { id: "1".into(), project_id: p.id.clone(), prompt: "x".into(), ..Default::default() }).unwrap();
    assert_eq!((s.ai_list(Some(&p.id), 9).unwrap().len(), s.ai_list(Some("other"), 9).unwrap().len()), (1, 0));
}
#[test]
fn relink_and_archive_round_trip() {
    let p = with("Move", "b/clip.wav");
    std::fs::create_dir_all(dir().join("moved/deep")).unwrap();
    std::fs::rename(dir().join("b/clip.wav"), dir().join("moved/deep/clip.wav")).unwrap();
    let mut p = p; assert!(refresh(&mut p) && p.media[0].offline);
    assert!(archive::pack(&p, &dir().join("x.keoz"), &|_| true).is_err());
    let (q, n) = relink_folder(&p, &dir().join("moved")).unwrap();
    assert!(n == 1 && !q.media[0].offline && q.media[0].id == p.media[0].id);
    archive::pack(&q, &dir().join("x.keoz"), &|_| true).unwrap();
    let f = archive::unpack(&dir().join("x.keoz"), &dir().join("out"), &|_| true).unwrap();
    let u = load(&f).unwrap();
    assert!(!u.media[0].offline && u.media[0].path.contains("out") && u.id != q.id);
    assert_eq!(std::fs::read(&u.media[0].path).unwrap(), std::fs::read(&q.media[0].path).unwrap());
}

#[test]
fn relinking_keeps_everything_but_the_file_and_the_catalogue_follows() {
    let mut p = with("Moves", "old/day1/a.wav");
    p.media.push(asset(&media("old/day2/b.wav")).unwrap());
    p.media[0].tags = vec!["tag_x".into()]; p.media[0].rating = 4; p.media[0].notes = "Take two".into(); p.media[0].poster = Some(0.5);
    let s = Store::open(&dir().join("cat.db")).unwrap();
    let key = |m: &MediaAsset| std::path::Path::new(&m.path).exists().then(|| keo_media::probe::fingerprint(&m.path));
    s.catalogue(&p, &key).unwrap();
    let k = s.keys(&p.id).unwrap()[&p.media[0].id].clone();
    s.set_fact(&k, "audio", "1", &json!({"speech": 3})).unwrap();
    std::fs::rename(dir().join("old"), dir().join("new")).unwrap();
    refresh(&mut p);
    assert!(p.media.iter().all(|m| m.offline));
    // The last known key survives while the file is away.
    s.catalogue(&p, &key).unwrap();
    assert_eq!(s.keys(&p.id).unwrap()[&p.media[0].id], k);
    let (was, now) = (p.media[0].path.clone(), dir().join("new/day1/a.wav").to_string_lossy().into_owned());
    let q = relink(&p, &p.media[0].id, &now).unwrap();
    let m = &q.media[0];
    assert_eq!((m.id.as_str(), m.rating, m.notes.as_str(), m.tags.len(), m.poster, m.offline, m.path == now), (p.media[0].id.as_str(), 4, "Take two", 1, Some(0.5), false, true));
    let (q, n) = relink_neighbours(&q, &was, &now);
    assert!(n == 1 && !q.media[1].offline && q.media[1].path.ends_with("new/day2/b.wav"));
    s.copy_facts(&k, &key(&q.media[0]).unwrap()).unwrap();
    assert_eq!(s.fact::<serde_json::Value>(&key(&q.media[0]).unwrap(), "audio", "1").unwrap()["speech"], 3);
    assert!(s.fact::<serde_json::Value>(&k, "audio", "2").is_none());
    assert!(s.places(q.media[0].size).unwrap().len() >= 2);
}
