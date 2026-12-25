//! On its own, because breaking the graphics device would disturb other tests.
use keo_core::Rational;
use keo_render::*;
use keo_timeline::{ops::apply, *};
use serde_json::json;

#[test]
fn a_restarted_driver_and_many_sizes_are_survived() {
    std::env::set_var("KEO_DATA_DIR", std::env::temp_dir().join(format!("keo-restart-{}", std::process::id())));
    let mut p = Project::new("r", ProjectSettings { fps: Rational::new(30, 1), ..Default::default() });
    p.media.push(serde_json::from_value(json!({"id": "sunset", "name": "sunset", "path": demo::file("sunset").unwrap(), "kind": "image", "duration": 0.0, "width": 1920, "height": 1080, "codec": "png"})).unwrap());
    let one = |p: &Project, v| apply(p, &[serde_json::from_value(v).unwrap()]).unwrap();
    let (p, o) = one(&p, json!({"operation":"add_clip","media_id":"sunset","start":0,"duration":60}));
    let (p, _) = one(&p, json!({"operation":"add_effect","clip_id":o.created[0],"effect":"gaussian_blur"}));
    let mut r = Renderer::new(32).unwrap();
    let mut shot = |f: i64, w: u32, h: u32| r.render(&p, &p.active_sequence, f, w, h).unwrap();
    let diff = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(x, y)| x.abs_diff(*y) as f64).sum::<f64>() / a.len() as f64;
    let before = shot(5, 480, 270);
    for n in 0..6 {
        gpu::gpu().unwrap().lose(n % 2 == 0);
        assert!(diff(&before, &shot(5, 480, 270)) < 0.6, "different picture after restart {n}");
    }
    // Every size makes new textures; none may pile up or fail.
    for i in 0..60 { let (w, h) = (320 + i * 26, 180 + i * 14); assert_eq!(shot(i as i64, w, h).len(), (w * h * 4) as usize); }
    assert!(diff(&before, &shot(5, 480, 270)) < 0.6);
}
