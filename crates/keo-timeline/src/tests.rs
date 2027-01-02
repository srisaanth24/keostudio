use super::*;
use keo_core::Rational;
use serde_json::json;

fn project() -> Project {
    let mut p = Project::new("t", ProjectSettings { fps: Rational::new(24, 1), ..Default::default() });
    for (id, kind, d) in [("m1", MediaKind::Video, 20.0), ("m2", MediaKind::Video, 10.0), ("a1", MediaKind::Audio, 60.0), ("i1", MediaKind::Image, 0.0)] {
        p.media.push(serde_json::from_value(json!({"id": id, "name": id, "path": "/x", "kind": kind, "duration": d, "fps": 24.0, "has_audio": kind == MediaKind::Video})).unwrap());
    }
    p
}
fn cmd(v: serde_json::Value) -> EditCommand { serde_json::from_value(v).unwrap() }
fn go(p: &Project, v: serde_json::Value) -> (Project, Outcome) { apply(p, &[cmd(v)]).unwrap() }
fn with_clips() -> (Project, String, String) {
    let p = project();
    let (p, a) = go(&p, json!({"operation":"add_clip","media_id":"m1","start":0,"duration":100}));
    let v1 = p.seq().tracks[0].id.clone();
    let (p, b) = go(&p, json!({"operation":"add_clip","media_id":"m2","start":100,"duration":50,"track_id":v1}));
    (p, a.created[0].clone(), b.created[0].clone())
}

#[test]
fn add_overwrite_and_insert() {
    let (p, a, b) = with_clips();
    let v1 = p.seq().tracks[0].id.clone();
    let (q, n) = go(&p, json!({"operation":"add_clip","media_id":"i1","start":40,"duration":20,"track_id":v1}));
    let t = &q.seq().tracks[0];
    assert_eq!(t.clips.iter().map(|c| (c.start, c.duration)).collect::<Vec<_>>(), [(0, 40), (40, 20), (60, 40), (100, 50)]);
    assert_eq!(t.clips[2].source_in, 60);
    assert_eq!(t.clips[1].id, n.created[0]);
    let (q, _) = go(&p, json!({"operation":"add_clip","media_id":"i1","start":100,"duration":20,"track_id":v1,"mode":"insert"}));
    assert_eq!(q.seq().clip(&b).unwrap().start, 120);
    assert_eq!(q.seq().clip(&a).unwrap().duration, 100);
}
#[test]
fn split_then_values_match() {
    let (p, a, _) = with_clips();
    let (p, _) = go(&p, json!({"operation":"set_keyframes","clip_id":a,"property":"transform.scale","keyframes":[{"frame":0,"value":1.0},{"frame":99,"value":2.0}]}));
    let before = p.seq().clip(&a).unwrap().clone();
    let (q, o) = go(&p, json!({"operation":"split_clip","clip_id":a,"frame":37}));
    let (l, r) = (q.seq().clip(&a).unwrap(), q.seq().clip(&o.created[0]).unwrap());
    assert_eq!((l.end(), r.start, r.source_in), (37, 37, 37));
    for f in 0..100 {
        let v = if f < 37 { l.transform.scale.at(f as f64) } else { r.transform.scale.at((f - 37) as f64) };
        assert!((v - before.transform.scale.at(f as f64)).abs() < 1e-6);
        let s = if f < 37 { time::source_pos(l, f as f64) } else { time::source_pos(r, (f - 37) as f64) };
        assert!((s - time::source_pos(&before, f as f64)).abs() < 1e-6);
    }
}
#[test]
fn trims_respect_source_limits() {
    let (p, a, b) = with_clips();
    let (q, _) = go(&p, json!({"operation":"trim_clip","clip_id":b,"end":9999}));
    assert_eq!(q.seq().clip(&b).unwrap().duration, 240);
    let (q, _) = go(&p, json!({"operation":"trim_clip","clip_id":a,"start":10}));
    let (q, _) = go(&q, json!({"operation":"trim_clip","clip_id":a,"start":0}));
    assert_eq!((q.seq().clip(&a).unwrap().start, q.seq().clip(&a).unwrap().source_in), (0, 0));
    let (q, _) = go(&p, json!({"operation":"trim_clip","clip_id":a,"end":60,"ripple":true}));
    assert_eq!(q.seq().clip(&b).unwrap().start, 60);
    let (q, _) = go(&p, json!({"operation":"trim_clip","clip_id":a,"start":30,"ripple":true}));
    assert_eq!((q.seq().clip(&a).unwrap().start, q.seq().clip(&a).unwrap().source_in, q.seq().clip(&b).unwrap().start), (0, 30, 70));
}
#[test]
fn speed_keeps_footage() {
    let (p, a, b) = with_clips();
    let (q, _) = go(&p, json!({"operation":"set_speed","clip_id":a,"speed":0.5}));
    let c = q.seq().clip(&a).unwrap();
    assert_eq!((c.duration, time::source_span(c), q.seq().clip(&b).unwrap().start), (200, 100, 200));
    let (q, _) = go(&p, json!({"operation":"apply_speed_ramp","clip_id":a,"ripple":true,"points":[{"position":0,"speed":2},{"position":0.5,"speed":0.4},{"position":1,"speed":2}]}));
    let c = q.seq().clip(&a).unwrap();
    assert!((time::source_span(c) - 100).abs() <= 1, "{}", time::source_span(c));
    assert_eq!(q.seq().clip(&b).unwrap().start, c.end());
}
#[test]
fn reverse_split_is_continuous() {
    let (p, a, _) = with_clips();
    let (p, _) = go(&p, json!({"operation":"set_clip","clip_id":a,"options":{"reverse":true}}));
    let before = p.seq().clip(&a).unwrap().clone();
    let (q, o) = go(&p, json!({"operation":"split_clip","clip_id":a,"frame":30}));
    let (l, r) = (q.seq().clip(&a).unwrap(), q.seq().clip(&o.created[0]).unwrap());
    assert_eq!(time::source_pos(l, 0.0), time::source_pos(&before, 0.0));
    assert_eq!(time::source_pos(r, 0.0), time::source_pos(&before, 30.0));
    assert_eq!(time::source_pos(r, 69.0), time::source_pos(&before, 99.0));
}
#[test]
fn batches_are_atomic_and_locked_tracks_hold() {
    let (p, a, _) = with_clips();
    assert!(apply(&p, &[cmd(json!({"operation":"remove_clips","clip_ids":[a]})), cmd(json!({"operation":"remove_clips","clip_ids":["nope"]}))]).is_err());
    let v1 = p.seq().tracks[0].id.clone();
    let (q, _) = go(&p, json!({"operation":"set_track","track_id":v1,"options":{"locked":true}}));
    assert!(apply(&q, &[cmd(json!({"operation":"split_clip","clip_id":a,"frame":10}))]).is_err());
}
#[test]
fn scope_protects_everything_else() {
    let (p, a, b) = with_clips();
    let mut s = Scope { clips: vec![a.clone()], range: Some((0, 100)) };
    assert!(apply_scoped(&p, &cmd(json!({"operation":"add_effect","clip_id":b,"effect":"glow"})), &mut s).is_err());
    assert!(apply_scoped(&p, &cmd(json!({"operation":"remove_clips","clip_ids":[a],"ripple":true})), &mut s).is_err());
    assert!(apply_scoped(&p, &cmd(json!({"operation":"add_text","start":120,"duration":10,"text":{"content":"x"}})), &mut s).is_err());
    let (q, o) = apply_scoped(&p, &cmd(json!({"operation":"split_clip","clip_id":a,"frame":50})), &mut s).unwrap();
    assert!(apply_scoped(&q, &cmd(json!({"operation":"add_effect","clip_id":o.created[0],"effect":"glow"})), &mut s).is_ok());
}
#[test]
fn nest_detach_fps_paste() {
    let (p, a, b) = with_clips();
    let (q, o) = go(&p, json!({"operation":"nest_clips","clip_ids":[a, b],"name":"Scene"}));
    let c = q.seq().clip(&o.created[0]).unwrap();
    assert_eq!((c.start, c.duration, q.sequences.len()), (0, 150, 2));
    let (q, o) = go(&p, json!({"operation":"detach_audio","clip_id":a}));
    assert!(q.seq().clip(&a).unwrap().audio.muted && q.seq().clip(&o.created[0]).is_some());
    let (q, _) = go(&p, json!({"operation":"set_project","fps":{"num":48,"den":1}}));
    assert_eq!((q.seq().clip(&b).unwrap().start, q.seq().duration()), (200, 300));
    let clip = p.seq().clip(&a).unwrap();
    let (q, o) = go(&p, json!({"operation":"paste_clips","start":300,"clips":[{"track_id":p.seq().tracks[0].id,"clip":clip}]}));
    assert_eq!(q.seq().clip(&o.created[0]).unwrap().start, 300);
}
#[test]
fn text_goes_above_and_transitions_validate() {
    let (p, a, _) = with_clips();
    let (q, o) = go(&p, json!({"operation":"add_text","start":10,"duration":30,"text":{"content":"Hi"}}));
    assert!(q.seq().find(&o.created[0]).unwrap().0 > 0);
    assert!(apply(&p, &[cmd(json!({"operation":"set_transition","clip_id":a,"edge":"in","transition":{"kind":"bogus","duration":10}}))]).is_err());
    let (q, _) = go(&p, json!({"operation":"set_transition","clip_id":a,"edge":"in","transition":{"kind":"whip_pan","duration":999}}));
    assert_eq!(q.seq().clip(&a).unwrap().transition_in.as_ref().unwrap().duration, 100);
    let round: Project = serde_json::from_str(&serde_json::to_string(&q).unwrap()).unwrap();
    assert_eq!(round, q);
}
/// Random edit storms must never break the structural rules.
#[test]
fn fuzz_keeps_invariants() {
    let (mut p, ..) = with_clips();
    let mut s = 12345u64;
    let mut r = move |n: u64| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (s >> 33) % n };
    let mut ok = 0;
    for _ in 0..1500 {
        let ids: Vec<(String, i64, i64)> = p.seq().tracks.iter().flat_map(|t| t.clips.iter().map(|c| (c.id.clone(), c.start, c.end()))).collect();
        let pick = if ids.is_empty() { ("none".into(), 0, 1) } else { ids[r(ids.len() as u64) as usize].clone() };
        let v = match r(10) {
            0 | 1 => json!({"operation":"add_clip","media_id":(["m1","m2","a1","i1"][r(4) as usize]),"start":r(600),"duration":(1 + r(90)),"source_in":r(100),"mode":(if r(2) == 0 {"insert"} else {"overwrite"})}),
            2 => json!({"operation":"split_clip","clip_id":pick.0,"frame":pick.1 + r((pick.2 - pick.1) as u64) as i64}),
            3 => json!({"operation":"trim_clip","clip_id":pick.0,"start":(pick.1 + r(40) as i64 - 20).max(0),"ripple":r(2) == 0}),
            4 => json!({"operation":"trim_clip","clip_id":pick.0,"end":pick.2 + r(60) as i64 - 30,"ripple":r(2) == 0}),
            5 => json!({"operation":"move_clip","clip_id":pick.0,"start":r(700),"mode":(if r(2) == 0 {"insert"} else {"overwrite"})}),
            6 => json!({"operation":"set_speed","clip_id":pick.0,"speed":0.25 + r(12) as f64 * 0.25,"ripple":r(2) == 0}),
            7 => json!({"operation":"remove_clips","clip_ids":[pick.0],"ripple":r(2) == 0}),
            8 => json!({"operation":"set_clip","clip_id":pick.0,"options":{"reverse":r(2) == 0}}),
            _ => json!({"operation":"duplicate_clips","clip_ids":[pick.0]}),
        };
        if let Ok((q, _)) = apply(&p, &[cmd(v)]) { p = q; ok += 1; }
        for t in &p.seq().tracks { for c in &t.clips {
            assert!(c.source_in >= 0);
            if let Some(m) = p.source_len(c) { assert!(c.source_in < m + 2, "{} {}", c.source_in, m); }
        } }
    }
    assert!(ok > 800);
}

#[test]
fn animations_survive_edits_sensibly() {
    let mut p = Project::new("t", ProjectSettings::default());
    let mut run = |v: serde_json::Value| -> Result<Vec<Id>> { let (q, o) = apply(&p, &[cmd(v)])?; p = q; Ok(o.created) };
    let a = run(json!({"operation":"add_solid","start":0,"duration":100,"color":"#ff0000"})).unwrap()[0].clone();
    assert!(run(json!({"operation":"set_animation","clip_id":a,"slot":"in","animation":{"kind":"nope","duration":10}})).is_err());
    assert!(run(json!({"operation":"set_animation","clip_id":a,"slot":"in","animation":{"kind":"pulse","duration":10}})).is_err());
    let adj = run(json!({"operation":"add_adjustment","start":0,"duration":50})).unwrap()[0].clone();
    assert!(run(json!({"operation":"set_animation","clip_id":adj,"slot":"in","animation":{"kind":"pop","duration":10}})).is_err());
    for (s, k, d) in [("in", "pop", 70), ("out", "fade", 70), ("combo", "pulse", 30)] { run(json!({"operation":"set_animation","clip_id":a,"slot":s,"animation":{"kind":k,"duration":d}})).unwrap(); }
    let b = run(json!({"operation":"split_clip","clip_id":a,"frame":40})).unwrap()[0].clone();
    let (x, y) = (p.seq().clip(&a).unwrap().clone(), p.seq().clip(&b).unwrap().clone());
    // In and Out never overlap; a cut leaves In on the first half and Out on the second.
    assert_eq!((x.animation_in.unwrap().duration, x.animation_out), (40, None));
    assert_eq!((y.animation_in, y.animation_out.unwrap().duration, y.animation_combo.unwrap().offset), (None, 30, 10));
    let (q, _) = apply(&p, &[cmd(json!({"operation":"trim_clip","clip_id":b,"start":50}))]).unwrap();
    let z = q.seq().clip(&b).unwrap();
    assert_eq!((z.animation_out.as_ref().unwrap().duration, z.animation_combo.as_ref().unwrap().offset), (30, 20));
    // Projects saved by older versions open unchanged, and new ones survive saving.
    let s = serde_json::to_value(&p).unwrap();
    assert_eq!(serde_json::from_value::<Project>(s.clone()).unwrap(), p);
    let mut old = s;
    for t in old["sequences"][0]["tracks"].as_array_mut().unwrap() { for c in t["clips"].as_array_mut().unwrap() { for k in ["animation_in", "animation_out", "animation_combo"] { c.as_object_mut().unwrap().remove(k); } } }
    assert!(serde_json::from_value::<Project>(old).unwrap().seq().clip(&a).unwrap().animation_in.is_none());
}

#[test]
fn groups_and_links_stay_together() {
    let (p, a, b) = with_clips();
    let find = |p: &Project, id: &str| p.seq().tracks.iter().flat_map(|t| &t.clips).find(|c| c.id == id).unwrap().clone();
    let (g, _) = go(&p, json!({"operation":"group_clips","clip_ids":[a, b]}));
    assert!(find(&g, &a).group.is_some() && find(&g, &a).group == find(&g, &b).group);
    // Copies form a group of their own.
    let (d, n) = go(&g, json!({"operation":"duplicate_clips","clip_ids":[a, b]}));
    let copy = find(&d, &n.created[0]).group;
    assert!(copy.is_some() && copy != find(&d, &a).group);
    // A group with one clip left is no group.
    let (r, _) = go(&g, json!({"operation":"remove_clips","clip_ids":[b]}));
    assert!(find(&r, &a).group.is_none());
    let (u, _) = go(&g, json!({"operation":"ungroup_clips","clip_ids":[a]}));
    assert!(find(&u, &a).group.is_none() && find(&u, &b).group.is_none());
    assert!(apply(&p, &[cmd(json!({"operation":"group_clips","clip_ids":[a]}))]).is_err());
    // Detached sound is linked to its picture, and cutting both gives two pairs.
    let (s, n) = go(&p, json!({"operation":"detach_audio","clip_id":a}));
    let sound = n.created[0].clone();
    assert!(find(&s, &a).link.is_some() && find(&s, &a).link == find(&s, &sound).link);
    let (c, _) = apply(&s, &[cmd(json!({"operation":"split_clip","clip_id":a,"frame":40})), cmd(json!({"operation":"split_clip","clip_id":sound,"frame":40}))]).unwrap();
    let mut sets = std::collections::HashMap::<String, usize>::new();
    for k in c.seq().tracks.iter().flat_map(|t| &t.clips) { if let Some(l) = &k.link { *sets.entry(l.clone()).or_default() += 1; } }
    assert_eq!(sets.values().copied().collect::<Vec<_>>(), [2, 2]);
}
#[test]
fn crops_leave_a_picture() {
    let (p, a, _) = with_clips();
    let set = |c: serde_json::Value| apply(&p, &[cmd(json!({"operation":"set_clip","clip_id":a,"options":{"crop":c}}))]);
    assert_eq!(set(json!([0.1, 0.2, 0.3, 0.0])).unwrap().0.seq().tracks[0].clips[0].crop, [0.1, 0.2, 0.3, 0.0]);
    assert!(set(json!([0.6, 0.0, 0.4, 0.0])).is_err() && set(json!([-0.1, 0.0, 0.0, 0.0])).is_err());
}

#[test]
fn copies_can_go_above_as_an_overlay() {
    let (p, a, b) = with_clips();
    let (q, n) = go(&p, json!({"operation":"duplicate_clips","clip_ids":[a, b],"above":true}));
    let track = |id: &str| q.seq().tracks.iter().position(|t| t.clips.iter().any(|c| c.id == id)).unwrap();
    let clip = |id: &str| q.seq().clip(id).unwrap();
    assert_eq!(n.created.len(), 2);
    assert_eq!(track(&n.created[0]), track(&n.created[1]), "copies of one track share a track");
    assert!(track(&n.created[0]) > track(&a));
    assert_eq!((clip(&n.created[0]).start, clip(&n.created[1]).start), (clip(&a).start, clip(&b).start));
    assert!(clip(&n.created[0]).audio.muted && !clip(&a).audio.muted);
    // The originals have not moved, and doing it again goes higher still.
    assert_eq!(clip(&b), p.seq().clip(&b).unwrap());
    let (r, m) = go(&q, json!({"operation":"duplicate_clips","clip_ids":[a],"above":true}));
    assert!(r.seq().tracks.iter().position(|t| t.clips.iter().any(|c| c.id == m.created[0])).unwrap() > track(&n.created[0]));
}
#[test]
fn keyframes_move_together() {
    let (p, a, _) = with_clips();
    let k = |v: serde_json::Value| cmd(json!({"operation":"set_keyframes","clip_id":a,"property":v[0],"keyframes":v[1]}));
    let p = apply(&p, &[k(json!(["transform.x", [{"frame":0,"value":0},{"frame":10,"value":5},{"frame":20,"value":9}]])), k(json!(["transform.opacity", [{"frame":10,"value":0.5},{"frame":30,"value":1}]]))]).unwrap().0;
    let at = |p: &Project| { let t = &p.seq().clip(&a).unwrap().transform; (t.x.keyframes.iter().map(|k| k.frame).collect::<Vec<_>>(), t.opacity.keyframes.iter().map(|k| k.frame).collect::<Vec<_>>()) };
    assert_eq!(at(&go(&p, json!({"operation":"move_keyframes","clip_id":a,"frames":[10],"delta":4})).0), (vec![0, 14, 20], vec![14, 30]));
    // Onto another keyframe, it takes that place. One setting can move alone, and nothing leaves the clip.
    let q = go(&p, json!({"operation":"move_keyframes","clip_id":a,"frames":[10],"delta":10})).0;
    assert_eq!(at(&q), (vec![0, 20], vec![20, 30])); assert_eq!(q.seq().clip(&a).unwrap().transform.x.keyframes[1].value, 5.0);
    assert_eq!(at(&go(&p, json!({"operation":"move_keyframes","clip_id":a,"frames":[10],"delta":3,"property":"transform.x"})).0), (vec![0, 13, 20], vec![10, 30]));
    assert_eq!(at(&go(&p, json!({"operation":"move_keyframes","clip_id":a,"frames":[0, 10],"delta":-50})).0).0, vec![0, 10, 20]);
    assert_eq!(at(&go(&p, json!({"operation":"remove_keyframes","clip_id":a,"frames":[10]})).0), (vec![0, 20], vec![30]));
    assert!(apply(&p, &[cmd(json!({"operation":"move_keyframes","clip_id":a,"frames":[7],"delta":1}))]).is_err());
}
#[test]
fn markers_can_be_renamed_moved_and_coloured() {
    let (p, _, _) = with_clips();
    let p = apply(&p, &[cmd(json!({"operation":"add_marker","frame":5,"name":"One"})), cmd(json!({"operation":"add_marker","frame":9,"name":"Two"}))]).unwrap().0;
    let id = p.seq().markers[0].id.clone();
    let q = go(&p, json!({"operation":"update_marker","marker_id":id,"frame":30,"name":"Drop","color":"#ff0044"})).0;
    let m = q.seq().markers.last().unwrap(); assert_eq!((m.id.as_str(), m.frame, m.name.as_str(), m.color.as_str()), (id.as_str(), 30, "Drop", "#ff0044"));
    assert!(apply(&p, &[cmd(json!({"operation":"update_marker","marker_id":id,"color":"red"}))]).is_err());
}

#[test]
fn tracks_can_change_places() {
    let (p, _, _) = with_clips();
    let p = go(&go(&p, json!({"operation":"add_track","kind":"video"})).0, json!({"operation":"add_track","kind":"video"})).0;
    let order = |p: &Project| p.seq().tracks.iter().map(|t| (t.kind, t.id.clone())).collect::<Vec<_>>();
    let (old, n) = (order(&p), p.seq().tracks.iter().filter(|t| t.kind == TrackKind::Video).count());
    let q = go(&p, json!({"operation":"move_track","track_id":old[0].1,"position":99})).0;
    assert_eq!(order(&q)[n - 1], old[0]); assert_eq!(order(&q)[n..], old[n..], "sound tracks stay below the pictures");
    let r = go(&q, json!({"operation":"move_track","track_id":old[0].1,"position":0})).0;
    assert_eq!(order(&r), old);
}

/// Moving, pasting and dropping onto other clips: with `Above` nothing that is there is ever cut or lost.
#[test]
fn nothing_is_covered_when_a_clip_goes_above() {
    let (mut p, m) = (project(), "m1".to_string());
    let add = |p: &Project, start: i64, d: i64| { let (q, o) = apply(p, &[EditCommand::AddClip { media_id: m.clone(), track_id: Some(p.seq().tracks.iter().find(|t| t.kind == TrackKind::Video).unwrap().id.clone()), start, duration: Some(d), source_in: None, mode: PlaceMode::Overwrite }]).unwrap(); (q, o.created[0].clone()) };
    let (q, a) = add(&p, 0, 60); let (q, b) = add(&q, 60, 60); p = q;
    let v1 = p.seq().tracks.iter().find(|t| t.clips.len() == 2).unwrap().id.clone();
    let len = |p: &Project, id: &str| p.seq().clip(id).map(|c| (c.start, c.duration));
    // Moved onto the other clip: both stay whole, and the moved one lies above.
    let (q, _) = apply(&p, &[EditCommand::MoveClip { clip_id: b.clone(), start: 20, track_id: None, mode: PlaceMode::Above }]).unwrap();
    assert_eq!((len(&q, &a), len(&q, &b)), (Some((0, 60)), Some((20, 60))));
    let at = |p: &Project, id: &str| p.seq().tracks.iter().position(|t| t.clips.iter().any(|c| c.id == id)).unwrap();
    assert!(at(&q, &b) > at(&q, &a));
    // Covering still works when it is asked for.
    let (q, _) = apply(&p, &[EditCommand::MoveClip { clip_id: b.clone(), start: 20, track_id: None, mode: PlaceMode::Overwrite }]).unwrap();
    assert_eq!(len(&q, &a), Some((0, 20)));
    // A copy laid over its own original.
    let copy: Vec<PastedClip> = vec![PastedClip { track_id: v1.clone(), clip: p.seq().clip(&a).unwrap().clone() }, PastedClip { track_id: v1.clone(), clip: p.seq().clip(&b).unwrap().clone() }];
    let (q, o) = apply(&p, &[EditCommand::PasteClips { clips: copy.clone(), start: 10, track_id: None, mode: PlaceMode::Above }]).unwrap();
    assert_eq!((len(&q, &a), len(&q, &b)), (Some((0, 60)), Some((60, 60))));
    assert_eq!((len(&q, &o.created[0]), len(&q, &o.created[1])), (Some((10, 60)), Some((70, 60)))); assert_eq!(at(&q, &o.created[0]), at(&q, &o.created[1]));
    // Again and again: every copy finds room.
    let mut r = q; for _ in 0..4 { r = apply(&r, &[EditCommand::PasteClips { clips: copy.clone(), start: 10, track_id: None, mode: PlaceMode::Above }]).unwrap().0; }
    assert_eq!(r.seq().tracks.iter().flat_map(|t| &t.clips).filter(|c| c.duration == 60).count(), 12);
    // Free room on the same track is used as it is.
    let (q, _) = apply(&p, &[EditCommand::MoveClips { clip_ids: vec![a.clone(), b.clone()], delta: 30, track_delta: 0, mode: PlaceMode::Above }]).unwrap();
    assert_eq!((at(&q, &a), len(&q, &b)), (at(&p, &a), Some((90, 60))));
    // A title dropped onto footage lies over it.
    let (q, o) = apply(&p, &[EditCommand::AddSolid { start: 10, duration: 30, track_id: Some(v1.clone()), color: "#ff0000".into() }]).unwrap();
    assert_eq!(len(&q, &a), Some((0, 60))); assert!(at(&q, &o.created[0]) > at(&q, &a));
}
/// Trying one movement after another gives the same as choosing the last one straight away.
#[test]
fn trying_3d_moves_does_not_drift() {
    let all = ["push_in","pull_out","truck_left","truck_right","lift_up","lower_down","glide_left","glide_right","orbit_left","orbit_right","arc_reveal","spiral_in","spiral_out","pendulum","swing","roll","crane_up","crane_down","crane_reveal","ground_rise","overhead","drone","fly_in","fly_out","fly_through","vertigo","vertigo_out","focus_pull","focus_away","suspense","dutch_push","handheld","walk","float","whip_turn","quake"];
    let run = |q: &mut Project, v: serde_json::Value| { let c: EditCommand = serde_json::from_value(v).unwrap(); let (n, o) = apply(q, &[c]).unwrap(); *q = n; o.created };
    for camera in [true, false] {
        let mut start = project();
        let id = if camera { run(&mut start, serde_json::json!({"operation":"add_camera","start":0,"duration":60})) } else { run(&mut start, serde_json::json!({"operation":"add_solid","start":0,"duration":60,"color":"#ff0000"})) }.last().unwrap().clone();
        for (k, v) in [("x", 40.0), ("z", 120.0), ("rotation", 7.0)] { run(&mut start, serde_json::json!({"operation":"set_property","clip_id":id,"property":format!("transform.{k}"),"value":v})); }
        let go = |q: &mut Project, m: &str| run(q, serde_json::json!({"operation":"animate_3d","clip_id":id,"movement":m,"amount":0.4}));
        let look = |q: &Project| { let c = q.sequences[0].tracks.iter().flat_map(|t| &t.clips).find(|c| c.id == id).unwrap().clone(); (serde_json::to_value(&c.transform).unwrap(), serde_json::to_value(&c.camera).unwrap()) };
        let list: Vec<&str> = all.iter().copied().filter(|m| camera || !(m.starts_with("vertigo") || m.starts_with("focus"))).collect();
        let mut tried = start.clone();
        for m in list.iter().chain(list.iter().rev()).chain(["fly_in", "fly_in", "fly_in"].iter()) {
            let mut once = start.clone(); go(&mut once, m); go(&mut tried, m);
            assert_eq!(look(&once), look(&tried), "{m}, camera {camera}");
        }
    }
    // A camera that 0.17.0 moved comes back too.
    let mut q = project(); let far = camera_distance(q.settings.width as f64, q.settings.height as f64);
    let id = run(&mut q, serde_json::json!({"operation":"add_camera","start":0,"duration":60})).last().unwrap().clone();
    run(&mut q, serde_json::json!({"operation":"set_keyframes","clip_id":id,"property":"transform.z","keyframes":[{"frame":0,"value":-far},{"frame":59,"value":0.0}]}));
    run(&mut q, serde_json::json!({"operation":"animate_3d","clip_id":id,"movement":"fly_in","amount":0.4}));
    let c = q.sequences[0].tracks.iter().flat_map(|t| &t.clips).find(|c| c.id == id).unwrap(); assert_eq!(c.transform.z.at(59.0), 0.0);
}
#[test]
fn camera_shots_join_without_a_jump() {
    let p = project();
    let mut q = p.clone();
    let run = |q: &mut Project, v: serde_json::Value| { let c: EditCommand = serde_json::from_value(v).unwrap(); let (n, o) = apply(q, &[c]).unwrap(); *q = n; o.created };
    let id = run(&mut q, serde_json::json!({"operation":"add_camera","start":0,"duration":240})).last().unwrap().clone();
    for (m, f) in [("arc_reveal", 0), ("push_in", 70), ("crane_up", 130), ("handheld", 190)] { run(&mut q, serde_json::json!({"operation":"animate_3d","clip_id":id,"movement":m,"amount":0.5,"from":f,"length":70})); }
    let c = q.sequences[0].tracks.iter().flat_map(|t| &t.clips).find(|c| c.id == id).unwrap();
    let t = &c.transform;
    let (w, far) = (q.settings.width as f64, camera_distance(q.settings.width as f64, q.settings.height as f64));
    for (name, k, most) in [("x", &t.x, w * 0.05), ("y", &t.y, w * 0.05), ("z", &t.z, far * 0.03), ("turn", &t.rotation_y, 3.0), ("height", &t.rotation_x, 3.0)] {
        for f in 1..240 { let d = (k.at(f as f64) - k.at(f as f64 - 1.0)).abs(); assert!(d < most, "{name} jumps by {d} at {f}"); }
    }
    // The second shot carries on from where the first one ended.
    assert!((t.rotation_y.at(69.0) - 30.0).abs() < 8.0 && t.z.at(140.0) > far * 0.25, "{} {}", t.rotation_y.at(69.0), t.z.at(140.0));
    // Without a place it replaces everything.
    run(&mut q, serde_json::json!({"operation":"animate_3d","clip_id":id,"movement":"push_in","amount":0.5}));
    let c = q.sequences[0].tracks.iter().flat_map(|t| &t.clips).find(|c| c.id == id).unwrap();
    assert!(!c.transform.rotation_y.animated() && c.transform.z.keyframes.len() == 2);
}
