//! Plays the sample project silently and prints how steadily the position moves.
use serde_json::json;
fn main() {
    let d = |c: &str, a| keo_studio_engine::dispatch(c, a).unwrap();
    let t = d("sample", json!({}))["task"].clone();
    while d("status", json!({}))["tasks"].as_array().unwrap().iter().any(|x| x["id"] == t && x["state"] == "running") { std::thread::sleep(std::time::Duration::from_millis(50)); }
    d("volume", json!({"value": 0.0}));
    d("play", json!({"on": true}));
    let t = std::time::Instant::now();
    let (mut serial, mut n) = (0u32, 0);
    let mut next = 0.5;
    while t.elapsed().as_secs_f64() < 8.0 {
        let b = keo_studio_engine::blob("frame", json!({"after": serial, "wait": 50})).unwrap();
        let g = |i: usize| u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
        if g(0) != serial { serial = g(0); n += 1; }
        if t.elapsed().as_secs_f64() > next { println!("{:.1}s position {} shown {} size {}x{} draw {:.1} ms audio busy {}", t.elapsed().as_secs_f64(), g(4), n, g(2), g(3), f32::from_le_bytes(b[32..36].try_into().unwrap()), d("status", json!({}))["sound_busy"]); next += 0.5; }
    }
}
