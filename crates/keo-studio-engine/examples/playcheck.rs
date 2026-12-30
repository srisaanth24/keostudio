//! Plays a project silently and reports how smoothly pictures arrive: `playcheck <project.keo> <from second> <seconds> [quality]`.
use serde_json::json;
use std::time::{Duration, Instant};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = |c: &str, a| keo_studio_engine::dispatch(c, a).unwrap_or_else(|e| panic!("{c}: {e}"));
    let wait = || while d("status", json!({}))["tasks"].as_array().unwrap().iter().any(|x| x["state"] == "running") { std::thread::sleep(Duration::from_millis(50)); };
    match a.get(1) { Some(p) => { let t = Instant::now(); d("open", json!({"path": p})); wait(); println!("opened in {:.0} ms", t.elapsed().as_secs_f64() * 1e3); } None => { d("sample", json!({})); wait(); } }
    let num = |i: usize, z: f64| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(z);
    let (from, secs) = (num(2, 0.0), num(3, 10.0));
    let st = d("state", json!({}));
    let fps = { let f = &st["project"]["settings"]["fps"]; f["num"].as_f64().unwrap() / f["den"].as_f64().unwrap() };
    let t = Instant::now(); let n = d("state", json!({})).to_string().len(); println!("whole state {:.1} MB in {:.0} ms, status {:.1} ms", n as f64 / 1e6, t.elapsed().as_secs_f64() * 1e3, { let t = Instant::now(); d("status", json!({})); t.elapsed().as_secs_f64() * 1e3 });
    if let Some(c) = st["project"]["sequences"][0]["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap()).next() {
        let mut have = 1u64;
        for k in 0..4 {
            let t = Instant::now();
            let v = d("edit", json!({"commands": [{"operation": "set_property", "clip_id": c["id"], "property": "transform.x", "value": k as f64}], "_have": have}));
            have = v["stamp"].as_u64().unwrap_or(0);
            println!("edit answered in {:.1} ms with {:.0} KB", t.elapsed().as_secs_f64() * 1e3, v.to_string().len() as f64 / 1e3);
        }
        for _ in 0..4 { d("undo", json!({})); }
    }
    d("volume", json!({"value": 0.0})); d("quality", json!({"value": num(4, 0.0) as u32}));
    // Jumps to places far apart, as when the timeline is clicked.
    let mut l: Vec<f64> = vec![];
    for k in [0.71, 0.13, 0.52, 0.31, 0.88, 0.04, 0.63] {
        let mut serial = 0; let newest = |s: &mut u32, w: u64| { let b = keo_studio_engine::blob("frame", json!({"after": *s, "wait": w})).unwrap(); let n = u32::from_le_bytes(b[0..4].try_into().unwrap()); let new = n != *s; *s = n; new };
        newest(&mut serial, 0); while newest(&mut serial, 80) {}
        let t = Instant::now(); d("seek", json!({"frame": ((from + secs * k) * fps) as i64})); while !newest(&mut serial, 100) { if t.elapsed().as_secs() > 5 { break; } } l.push(t.elapsed().as_secs_f64() * 1e3);
    }
    println!("jumps {:?} ms", l.iter().map(|x| x.round()).collect::<Vec<_>>());
    for round in 1..=2 {
        d("play", json!({"on": false})); d("seek", json!({"frame": (from * fps) as i64}));
        std::thread::sleep(Duration::from_millis(1500));
        let t = Instant::now(); d("play", json!({"on": true}));
        let (mut serial, mut last, mut shown, mut gaps, mut draws, mut late, mut sizes, mut first) = (0u32, None::<Instant>, 0, vec![], vec![], vec![], vec![], None);
        while t.elapsed().as_secs_f64() < secs {
            let b = keo_studio_engine::blob("frame", json!({"after": serial, "wait": 60})).unwrap();
            let g = |i: usize| u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
            if g(0) == serial || g(2) == 0 { continue; }
            serial = g(0); if g(1) == 0 { continue; }
            shown += 1; first.get_or_insert(t.elapsed().as_secs_f64() * 1e3);
            if let Some(l) = last { gaps.push((l.elapsed().as_secs_f64() * 1e3, g(5) as f64 / fps)); } last = Some(Instant::now());
            draws.push(f32::from_le_bytes(b[32..36].try_into().unwrap()) as f64); late.push(g(4) as f64 - g(5) as f64);
            if sizes.last() != Some(&(g(2), g(3))) { sizes.push((g(2), g(3))); }
        }
        let mut s = draws.clone(); s.sort_by(f64::total_cmp); let q = |v: &[f64], p: f64| v[((v.len() - 1) as f64 * p) as usize];
        gaps.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("round {round}: {:.1} of {fps} pictures a second, first after {:.0} ms, draw median {:.1} p95 {:.1} max {:.0} ms, behind by {:.1} frames on average", shown as f64 / secs, first.unwrap_or(0.0), q(&s, 0.5), q(&s, 0.95), q(&s, 1.0), late.iter().sum::<f64>() / late.len().max(1) as f64);
        println!("   gaps over 100 ms: {}; longest {:?}; sizes {sizes:?}", gaps.iter().filter(|g| g.0 > 100.0).count(), gaps.iter().take(6).map(|g| format!("{:.0} ms at {:.1}s", g.0, g.1)).collect::<Vec<_>>());
    }
    println!("problems {}", d("status", json!({}))["problems"]);
}
