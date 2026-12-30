//! Real results of KEO's tools on the made-up people and places in the sample photos, for the examples in the right bar: pictures <folder>. tools/help_pictures.py joins them.
use keo_studio_engine::{blob as data, dispatch};
use serde_json::{json, Value};
use std::path::PathBuf;

fn ok(c: &str, a: Value) -> Value { dispatch(c, a.clone()).unwrap_or_else(|e| panic!("{c} {a}: {e}")) }
fn wait(v: Value) { let id = v["task"].clone(); loop { let k = ok("status", json!({}))["tasks"].as_array().unwrap().iter().find(|t| t["id"] == id).cloned().unwrap(); match k["state"].as_str().unwrap() { "done" => return, "running" => std::thread::sleep(std::time::Duration::from_millis(40)), _ => panic!("{k}") } } }
fn main() {
    let out = PathBuf::from(std::env::args().nth(1).unwrap());
    std::env::set_var("KEO_DATA_DIR", out.join("data"));
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    // A photo that needs help: too dark and too blue.
    keo_media::run(keo_media::ffmpeg().arg("-i").arg(assets.join("boat.jpg")).args(["-vf", "colorlevels=romax=0.52:gomax=0.6:bomax=0.72", "-y"]).arg(out.join("poor.png"))).unwrap();
    let fresh = |photo: &str| -> String {
        ok("new", json!({"name": "Pictures", "width": 1280, "height": 720, "fps": 30, "path": out.join(format!("{}.keo", keo_core::new_id("p")))}));
        wait(ok("import", json!({"paths": [assets.join(photo)], "start": 0})));
        ok("state", json!({}))["project"]["sequences"][0]["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap().clone()).next().unwrap()["id"].as_str().unwrap().to_string()
    };
    let shot = |name: &str| std::fs::write(out.join(format!("{name}.jpg")), data("still", json!({"frame": 20, "size": 1280})).unwrap()).unwrap();
    let edit = |c: Value| ok("edit", json!({"commands": c}));
    let title = |text: Value, x: f64, y: f64| -> String {
        let v = edit(json!([{"operation": "add_text", "start": 0, "duration": 60, "text": text, "x": x, "y": y}]));
        v["project"]["sequences"][0]["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap()).filter(|c| c["source"]["type"] == "text").last().unwrap()["id"].as_str().unwrap().to_string()
    };
    let c = fresh("sample.jpg"); shot("plain");
    edit(json!([{"operation": "add_effect", "clip_id": c, "effect": "remove_background"}])); shot("removed"); ok("undo", json!({}));
    edit(json!([{"operation": "add_effect", "clip_id": c, "effect": "background_blur", "params": {"radius": 40}}])); shot("blurred");
    let c = fresh("camera.jpg");
    edit(json!([{"operation": "set_property", "clip_id": c, "property": "transform.scale", "value": 0.62}, {"operation": "set_property", "clip_id": c, "property": "transform.rotation", "value": -7}, {"operation": "set_property", "clip_id": c, "property": "transform.x", "value": 90}])); shot("moved");
    let c = fresh("road_peak.jpg");
    edit(json!([{"operation": "set_property", "clip_id": c, "property": "transform.scale", "value": 0.78}, {"operation": "set_property", "clip_id": c, "property": "transform.rotation_y", "value": 38}])); shot("space");
    fresh("scarf.jpg");
    let big = json!({"content": "COAST", "size": 250, "weight": 900, "font": "Arial Black", "animation_in": "none", "animation_out": "none", "shadow": 0});
    let t = title(big, 20.0, -90.0); shot("title"); ok("text_behind", json!({"clip": t})); shot("behind");
    fresh("portrait.jpg");
    let cap = |s: &str| json!({"content": s, "size": 62, "weight": 700, "font": "Helvetica Neue", "background": "#000000", "background_opacity": 0.72, "background_padding": 22, "background_radius": 14, "animation_in": "none", "animation_out": "none"});
    title(cap("Welcome back to my channel"), 0.0, 236.0); shot("caption");
    fresh("road_peak.jpg");
    let mut ta = cap("என் சேனலுக்கு மீண்டும் வரவேற்கிறேன்"); ta["font"] = json!("Tamil Sangam MN"); ta["color"] = json!("#ffd447"); ta["size"] = json!(54);
    title(ta, 0.0, 180.0); title(cap("Welcome back to my channel"), 0.0, 280.0); shot("caption2");
    let c = fresh(out.join("poor.png").to_str().unwrap()); shot("dim"); wait(ok("auto_color", json!({"clips": [c]}))); shot("bright");
    let c = fresh("sample_green.jpg"); shot("green"); edit(json!([{"operation": "add_effect", "clip_id": c, "effect": "chroma_key"}])); shot("keyed");
    println!("made");
}
