//! The sample photo cut out by KEO's own tool and put on a green screen: green <folder>.
use keo_studio_engine::{blob, dispatch};
use serde_json::{json, Value};
fn ok(c: &str, a: Value) -> Value { dispatch(c, a.clone()).unwrap_or_else(|e| panic!("{c} {a}: {e}")) }
fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    std::env::set_var("KEO_DATA_DIR", out.join("data"));
    ok("new", json!({"name": "Green", "width": 1280, "height": 720, "fps": 30, "path": out.join("green.keo")}));
    let id = ok("import", json!({"paths": [concat!(env!("CARGO_MANIFEST_DIR"), "/assets/sample.jpg")], "start": 0}))["task"].clone();
    while ok("status", json!({}))["tasks"].as_array().unwrap().iter().any(|t| t["id"] == id && t["state"] == "running") { std::thread::sleep(std::time::Duration::from_millis(50)); }
    let c = ok("state", json!({}))["project"]["sequences"][0]["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap().clone()).next().unwrap()["id"].clone();
    ok("edit", json!({"commands": [{"operation": "set_project", "background": "#00b140"}, {"operation": "add_effect", "clip_id": c, "effect": "remove_background"}]}));
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/sample_green.jpg"), blob("still", json!({"frame": 20, "size": 1280})).unwrap()).unwrap();
}
