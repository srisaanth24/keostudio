//! Renders real frames on the GPU. Set KEO_SHEETS to a folder to save contact sheets for viewing.
use keo_core::Rational;
use keo_render::*;
use keo_timeline::{ops::apply, *};
use serde_json::{json, Value};
use std::sync::Once;

const W: u32 = 480;
const H: u32 = 270;
fn init() { static O: Once = Once::new(); O.call_once(|| { std::env::set_var("KEO_DATA_DIR", std::env::temp_dir().join(format!("keo-render-{}", std::process::id()))); for s in demo::SCENES { demo::file(s).unwrap(); } }); }
fn project() -> Project {
    init();
    let mut p = Project::new("r", ProjectSettings { fps: Rational::new(30, 1), ..Default::default() });
    for s in demo::SCENES { p.media.push(serde_json::from_value(json!({"id": s, "name": s, "path": demo::file(s).unwrap(), "kind": "image", "duration": 0.0, "width": 1920, "height": 1080, "codec": "png"})).unwrap()); }
    p
}
fn go(p: &Project, v: Value) -> (Project, String) { let (q, o) = apply(p, &[serde_json::from_value(v).unwrap()]).unwrap(); (q, o.created.first().cloned().unwrap_or(o.message)) }
fn shot(r: &mut Renderer, p: &Project, f: i64) -> Vec<u8> { let o = r.render(p, &p.active_sequence, f, W, H).unwrap(); assert!(r.problems.is_empty(), "{:?}", r.problems); o }
fn diff(a: &[u8], b: &[u8]) -> f64 { a.iter().zip(b).map(|(x, y)| x.abs_diff(*y) as f64).sum::<f64>() / a.len() as f64 }
fn at(b: &[u8], x: u32, y: u32) -> [u8; 3] { let i = ((y * W + x) * 4) as usize; [b[i], b[i + 1], b[i + 2]] }
fn near(a: [u8; 3], b: [i32; 3], t: i32) -> bool { a.iter().zip(b).all(|(x, y)| (*x as i32 - y).abs() <= t) }
fn sheet(name: &str, cells: &[Vec<u8>], cols: usize) {
    let Some(d) = std::env::var_os("KEO_SHEETS") else { return };
    let rows = cells.len().div_ceil(cols);
    let (w, h) = (W as usize / 2, H as usize / 2);
    let mut o = vec![20u8; w * cols * h * rows * 4];
    for (n, c) in cells.iter().enumerate() { for y in 0..h - 2 { for x in 0..w - 2 { let s = (y * 2 * W as usize + x * 2) * 4; let t = ((n / cols * h + y) * w * cols + n % cols * w + x) * 4; o[t..t + 4].copy_from_slice(&c[s..s + 4]); } } }
    std::fs::write(std::path::Path::new(&d).join(format!("{name}.jpg")), jpeg(&o, (w * cols) as u32, (h * rows) as u32, 88).unwrap()).unwrap();
}

#[test]
fn every_effect_draws_something_different() {
    let (p, id) = go(&project(), json!({"operation":"add_clip","media_id":"sunset","start":0,"duration":90}));
    let mut r = Renderer::new(64).unwrap();
    let base = shot(&mut r, &p, 20);
    let mut cells = vec![base.clone()];
    for e in keo_effects::all() {
        let (mut q, _) = go(&p, json!({"operation":"add_effect","clip_id":id,"effect":e.id}));
        if e.id == "strobe" { q = p.clone(); let (x, _) = go(&q, json!({"operation":"add_effect","clip_id":id,"effect":"strobe","params":{"rate":1.0,"intensity":0.6}})); q = x; }
        if e.id == "chroma_key" {
            // Needs something green to remove: red below, green above.
            let (x, _) = go(&project(), json!({"operation":"add_solid","start":0,"duration":30,"color":"#ff0000"}));
            let (x, top) = go(&x, json!({"operation":"add_solid","start":0,"duration":30,"color":"#00ff00"}));
            let (x, _) = go(&x, json!({"operation":"add_effect","clip_id":top,"effect":"chroma_key"}));
            let c = at(&shot(&mut r, &x, 5), 200, 100);
            assert!(c[0] > 230 && c[1] < 40, "green was not keyed: {c:?}");
            continue;
        }
        let o = shot(&mut r, &q, 20);
        // Effects that follow a beat rest between beats, so other moments count too.
        let o = if diff(&base, &o) > 0.15 { o } else { [2, 5, 11, 31].iter().map(|f| (shot(&mut r, &q, *f), shot(&mut r, &p, *f))).find(|(a, b)| diff(a, b) > 0.15).unwrap_or_else(|| panic!("{} changes nothing", e.id)).0 };
        assert!(o.chunks(4).any(|c| c[0] as u32 + c[1] as u32 + c[2] as u32 > 60) || e.id == "remove_background", "{} is black", e.id);
        cells.push(o);
    }
    sheet("effects", &cells, 7);
}
#[test]
fn every_transition_goes_from_a_to_b() {
    let (p, _) = go(&project(), json!({"operation":"add_clip","media_id":"sunset","start":0,"duration":60}));
    let v1 = p.seq().tracks[0].id.clone();
    let (p, b) = go(&p, json!({"operation":"add_clip","media_id":"moon","start":60,"duration":60,"track_id":v1}));
    let mut r = Renderer::new(64).unwrap();
    let (a, z) = (shot(&mut r, &p, 20), shot(&mut r, &p, 100));
    let mut cells = vec![];
    for t in keo_transitions::all() {
        let (q, _) = go(&p, json!({"operation":"set_transition","clip_id":b,"edge":"in","transition":{"kind":t.id,"duration":30}}));
        let f: Vec<Vec<u8>> = [60, 69, 75, 81, 89].iter().map(|f| shot(&mut r, &q, *f)).collect();
        assert!(diff(&f[0], &a) < diff(&f[0], &z), "{} does not start at A", t.id);
        assert!(diff(&f[4], &z) < diff(&f[4], &a), "{} does not end at B", t.id);
        assert!(diff(&f[2], &a) > 1.0 && diff(&f[2], &z) > 1.0, "{} has no middle", t.id);
        assert!(diff(&shot(&mut r, &q, 90), &z) < 0.5);
        cells.extend([f[1].clone(), f[2].clone(), f[3].clone()]);
    }
    sheet("transitions", &cells, 9);
}
#[test]
fn placement_blending_masks_and_grade_are_exact() {
    let p = project();
    let mut r = Renderer::new(64).unwrap();
    let (p, a) = go(&p, json!({"operation":"add_solid","start":0,"duration":30,"color":"#ff0000"}));
    let (p, b) = go(&p, json!({"operation":"add_solid","start":0,"duration":30,"color":"#0000ff"}));
    let o = shot(&mut r, &p, 0);
    assert!(near(at(&o, 240, 135), [0, 0, 255], 1));
    let (q, _) = go(&p, json!({"operation":"set_property","clip_id":b,"property":"transform.scale","value":0.5}));
    let (q, _) = go(&q, json!({"operation":"set_property","clip_id":b,"property":"transform.x","value":480}));
    let o = shot(&mut r, &q, 0);
    assert!(near(at(&o, 236, 135), [255, 0, 0], 1) && near(at(&o, 244, 135), [0, 0, 255], 1) && near(at(&o, 400, 64), [255, 0, 0], 1) && near(at(&o, 400, 71), [0, 0, 255], 1));
    let (q, _) = go(&p, json!({"operation":"set_property","clip_id":b,"property":"transform.opacity","value":0.5}));
    assert!(near(at(&shot(&mut r, &q, 0), 100, 100), [128, 0, 128], 2));
    let (q, _) = go(&p, json!({"operation":"set_clip","clip_id":b,"options":{"blend":"add"}}));
    assert!(near(at(&shot(&mut r, &q, 0), 100, 100), [255, 0, 255], 1));
    let (q, _) = go(&p, json!({"operation":"add_mask","clip_id":b,"shape":"ellipse","width":600,"height":600}));
    let o = shot(&mut r, &q, 0);
    assert!(near(at(&o, 240, 135), [0, 0, 255], 1) && near(at(&o, 240, 135 + 78), [255, 0, 0], 1) && near(at(&o, 240 + 72, 135), [0, 0, 255], 1));
    let (q, _) = go(&p, json!({"operation":"add_mask","clip_id":b,"shape":"polygon","width":1,"height":1,"points":[[-400,300],[400,300],[0,-300]]}));
    let o = shot(&mut r, &q, 0);
    assert!(near(at(&o, 240, 150), [0, 0, 255], 1) && near(at(&o, 160, 80), [255, 0, 0], 1));
    // The same triangle given as shares of the mask's size, which then follows its width.
    let (q, _) = go(&p, json!({"operation":"add_mask","clip_id":b,"shape":"polygon","width":800,"height":600,"points":[[-0.5,0.5],[0.5,0.5],[0,-0.5]]}));
    assert!(shot(&mut r, &q, 0) == o);
    let (q, _) = go(&p, json!({"operation":"remove_clips","clip_ids":[a]}));
    let (q, _) = go(&q, json!({"operation":"set_grade","clip_id":b,"grade":{"saturation":-100}}));
    let c = at(&shot(&mut r, &q, 0), 50, 50);
    assert!(c[0] == c[1] && c[1] == c[2], "{c:?}");
    // Keyframes move the picture smoothly.
    let (q, _) = go(&p, json!({"operation":"set_keyframes","clip_id":b,"property":"transform.x","keyframes":[{"frame":0,"value":0},{"frame":20,"value":1920}]}));
    assert!(near(at(&shot(&mut r, &q, 10), 236, 10), [255, 0, 0], 1) && near(at(&shot(&mut r, &q, 10), 244, 10), [0, 0, 255], 1));
}
#[test]
fn looks_text_elements_and_nesting() {
    let (p, id) = go(&project(), json!({"operation":"add_clip","media_id":"sea","start":0,"duration":60}));
    let mut r = Renderer::new(64).unwrap();
    let base = shot(&mut r, &p, 5);
    let mut cells = vec![base.clone()];
    for (l, _) in lut::BUILTIN { let (q, _) = go(&p, json!({"operation":"set_grade","clip_id":id,"grade":{"lut":format!("builtin:{l}")}})); let o = shot(&mut r, &q, 5); assert!(diff(&o, &base) > 1.0, "{l}"); cells.push(o); }
    for g in [json!({"exposure":1.0}), json!({"temperature":60}), json!({"tint":60}), json!({"contrast":50}), json!({"shadows":70}), json!({"highlights":-70}), json!({"lift":[0,0,0.6,0]}), json!({"gain":[0.4,0,0,0]}), json!({"gamma":[0,0,0,0.6]}), json!({"curve_master":[[0,0],[0.3,0.12],[0.7,0.88],[1,1]]}), json!({"hsl":[[0,0,0],[0,0,0],[0,0,0],[0,0,0],[60,40,0],[60,40,0],[0,0,0],[0,0,0]]}), json!({"vibrance":80}), json!({"whites":60}), json!({"blacks":60})] { let (q, _) = go(&p, json!({"operation":"set_grade","clip_id":id,"grade":g})); let o = shot(&mut r, &q, 5); assert!(diff(&o, &base) > 0.4, "{g}"); cells.push(o); }
    sheet("grades", &cells, 7);
    let mut cells = vec![];
    for a in ["none","fade","slide_up","slide_down","slide_left","slide_right","pop","typewriter","word_by_word","letter_fade","blur_in","tracking","karaoke","wave"] {
        let (q, _) = go(&p, json!({"operation":"add_text","start":0,"duration":60,"text":{"content":"THE ORIGINS\nepisode one","size":150,"shadow":0.8,"animation_in":a,"animation_frames":20}}));
        for f in [6, 30] { let o = shot(&mut r, &q, f); assert!(f == 6 || diff(&o, &base) > 1.0, "{a}"); cells.push(o); }
    }
    for t in [json!({"content":"Glow","glow":1.4,"color":"#ff9a3c","size":240}), json!({"content":"Outline","color":"#000000","stroke_color":"#ffffff","stroke_width":5,"size":220}), json!({"content":"A caption with a box that wraps when it is long","background":"#000000","wrap_width":900,"size":70}), json!({"content":"Gradient & <b>","color":"#ffffff","color2":"#3a6cff","size":200,"font":"Futura"})] { let (q, _) = go(&p, json!({"operation":"add_text","start":0,"duration":60,"text":t})); cells.push(shot(&mut r, &q, 30)); }
    sheet("text", &cells, 8);
    let mut cells = vec![];
    for e in vector::ELEMENTS { let s = json!({"kind":e.id,"width":e.width,"height":e.height,"fill":e.fill,"stroke":e.stroke,"stroke_width":e.stroke_width,"draw_on":20}); let (q, _) = go(&p, json!({"operation":"add_shape","start":0,"duration":60,"shape":s})); let o = shot(&mut r, &q, 40); assert!(diff(&o, &base) > 0.05, "{}", e.id); shot(&mut r, &q, 6); cells.push(o); }
    sheet("elements", &cells, 8);
    let (q, _) = go(&p, json!({"operation":"nest_clips","clip_ids":[id],"name":"N"}));
    assert!(diff(&shot(&mut r, &q, 5), &base) < 0.6);
    let (q, _) = go(&p, json!({"operation":"add_adjustment","start":0,"duration":60}));
    let adj = q.seq().tracks[1].clips[0].id.clone();
    let (q, _) = go(&q, json!({"operation":"add_effect","clip_id":adj,"effect":"invert"}));
    assert!(diff(&shot(&mut r, &q, 5), &base) > 20.0);
}
#[test]
fn broken_media_is_reported_not_fatal() {
    let mut p = project();
    p.media[0].path = "/no/such.png".into();
    let (p, _) = go(&p, json!({"operation":"add_clip","media_id":"sunset","start":0,"duration":30}));
    let mut r = Renderer::new(32).unwrap();
    r.render(&p, &p.active_sequence, 0, W, H).unwrap();
    assert_eq!(r.problems.len(), 1);
    r.strict = true;
    assert!(r.render(&p, &p.active_sequence, 0, W, H).is_err());
    assert!(check_shader("fn fx(uv: vec2f) -> vec4f { return nonsense; }", false).is_err());
    assert!(check_shader("fn fx(uv: vec2f) -> vec4f { return tex(uv); }", false).is_ok());
}

#[test]
fn every_animation_arrives_leaves_and_repeats() {
    use keo_transitions::animation::{all, Slot};
    let (p, id) = go(&project(), json!({"operation":"add_clip","media_id":"sunset","start":0,"duration":90}));
    let mut r = Renderer::new(64).unwrap();
    let rest = shot(&mut r, &p, 45);
    let none = shot(&mut r, &p, 200);
    let mut cells = vec![];
    let set = |k: &str, slot: &str, d: i64, i: f64| go(&p, json!({"operation":"set_animation","clip_id":id,"slot":slot,"animation":{"kind":k,"duration":d,"intensity":i}})).0;
    for a in all().iter().filter(|a| a.fits(Slot::In)) {
        let (q, z) = (set(a.id, "in", 30, 1.0), set(a.id, "out", 30, 1.0));
        let f: Vec<Vec<u8>> = [0, 6, 12, 20].iter().map(|f| shot(&mut r, &q, *f)).collect();
        assert!(diff(&f[0], &none) < diff(&f[0], &rest), "{} does not start hidden", a.id);
        assert!(f.iter().any(|x| diff(x, &rest) > 1.0 && diff(x, &none) > 1.0), "{} has no middle", a.id);
        assert!(diff(&shot(&mut r, &q, 30), &rest) < 0.5, "{} does not settle", a.id);
        assert!(diff(&shot(&mut r, &q, 29), &rest) < 8.0, "{} jumps at the end: {}", a.id, diff(&shot(&mut r, &q, 29), &rest));
        let o = [shot(&mut r, &z, 59), shot(&mut r, &z, 74), shot(&mut r, &z, 89)];
        assert!(diff(&o[0], &rest) < 0.5, "{} starts leaving too early", a.id);
        assert!(diff(&o[2], &none) < diff(&o[2], &rest), "{} does not leave", a.id);
        if a.adjustable { let (l, h) = (set(a.id, "in", 30, 0.4), set(a.id, "in", 30, 1.6)); assert!([1, 4, 8, 14].iter().any(|f| diff(&shot(&mut r, &l, *f), &shot(&mut r, &h, *f)) > 0.5), "intensity does nothing for {}", a.id); }
        cells.extend([f[1].clone(), f[2].clone(), o[1].clone()]);
    }
    sheet("animations", &cells, 9);
    let mut cells = vec![];
    for a in all().iter().filter(|a| a.combo) {
        let q = set(a.id, "combo", 24, 1.0);
        let f: Vec<Vec<u8>> = (0..8).map(|i| shot(&mut r, &q, i * 3)).collect();
        assert!(f.iter().any(|x| diff(x, &rest) > 0.8), "{} does not move", a.id);
        assert!(diff(&f[2], &shot(&mut r, &q, 30)) < 0.6, "{} does not repeat", a.id);
        let (l, h) = (set(a.id, "combo", 24, 0.3), set(a.id, "combo", 24, 1.7));
        assert!((0..8).any(|i| diff(&shot(&mut r, &l, i * 3), &shot(&mut r, &h, i * 3)) > 0.5), "intensity does nothing for {}", a.id);
        cells.extend([0, 2, 4, 6].map(|i| f[i].clone()));
    }
    sheet("combos", &cells, 8);
}
#[test]
fn animations_follow_small_clips_and_mix() {
    let mut r = Renderer::new(64).unwrap();
    // A small box in the corner: it must be fully gone when hidden and wipe across itself, not the whole screen.
    let (p, a) = go(&project(), json!({"operation":"add_solid","start":0,"duration":60,"color":"#00ff00"}));
    let (p, _) = go(&p, json!({"operation":"set_property","clip_id":a,"property":"transform.scale","value":0.25}));
    let (p, _) = go(&p, json!({"operation":"set_property","clip_id":a,"property":"transform.x","value":600}));
    let lit = |b: &[u8]| b.chunks(4).filter(|c| c[1] > 128).count();
    let full = lit(&shot(&mut r, &p, 50));
    assert!((full as f64 / (W * H) as f64 - 0.0625).abs() < 0.003, "{full}");
    for k in ["slide_left", "slide_right", "slide_up", "slide_down"] {
        let (q, _) = go(&p, json!({"operation":"set_animation","clip_id":a,"slot":"in","animation":{"kind":k,"duration":400}}));
        assert!(q.seq().clip(&a).unwrap().animation_in.as_ref().unwrap().duration == 60);
        let mut q = q; q.seq_mut().tracks.iter_mut().for_each(|t| t.clips.iter_mut().for_each(|c| c.animation_in.as_mut().unwrap().duration = 100000));
        assert_eq!(lit(&shot(&mut r, &q, 0)), 0, "{k} is not off the screen");
    }
    let (q, _) = go(&p, json!({"operation":"set_animation","clip_id":a,"slot":"in","animation":{"kind":"wipe_right","duration":20}}));
    let half = (0..20).map(|f| lit(&shot(&mut r, &q, f)) as f64 / full as f64).collect::<Vec<_>>();
    assert!(half.windows(2).all(|w| w[1] >= w[0]) && half.iter().filter(|v| **v > 0.1 && **v < 0.9).count() >= 6, "{half:?}");
    // In, Out and Combo together, with a mask and keyframes on the same clip.
    let mut q = p.clone();
    for (s, k) in [("in", "pop"), ("out", "flip_across"), ("combo", "wave")] { q = go(&q, json!({"operation":"set_animation","clip_id":a,"slot":s,"animation":{"kind":k,"duration":20}})).0; }
    let (q, _) = go(&q, json!({"operation":"add_mask","clip_id":a,"shape":"ellipse","width":900,"height":900}));
    let (q, _) = go(&q, json!({"operation":"set_keyframes","clip_id":a,"property":"transform.x","keyframes":[{"frame":0,"value":-600},{"frame":59,"value":600}]}));
    let n = [0, 30, 59].map(|f| lit(&shot(&mut r, &q, f)));
    assert!(n[0] < n[1] / 2 && n[2] < n[1] / 2 && n[1] > 0, "{n:?}");
    // Shaders made ready ahead of time end, and are not made twice.
    let (q2, _) = go(&q, json!({"operation":"add_effect","clip_id":a,"effect":"earthquake"}));
    let mut n = 0; while r.warm(&q2, &q2.active_sequence) { n += 1; assert!(n < 60); }
    assert!(!r.warm(&q2, &q2.active_sequence));
    let t = std::time::Instant::now(); shot(&mut r, &q2, 30); eprintln!("{n} shaders ready, then the frame took {:?}", t.elapsed());
    // A straight cut through a combo cannot be seen.
    let (p, c) = go(&project(), json!({"operation":"add_solid","start":0,"duration":60,"color":"#00ff00"}));
    let (p, _) = go(&p, json!({"operation":"set_property","clip_id":c,"property":"transform.scale","value":0.4}));
    let (p, _) = go(&p, json!({"operation":"set_animation","clip_id":c,"slot":"combo","animation":{"kind":"sway_loop","duration":37}}));
    let (q, _) = go(&p, json!({"operation":"split_clip","clip_id":c,"frame":23}));
    for f in [22, 23, 40, 59] { assert!(diff(&shot(&mut r, &p, f), &shot(&mut r, &q, f)) < 0.2, "the cut shows at {f}"); }
}
