//! Draws effects on a picture, for looking at them side by side. Reads shader files again, so nothing needs rebuilding.
//! sheet <picture> <out.png> <frame> <columns> <effect id or styles file>...
use keo_core::Rational;
use keo_timeline::{ops::apply, *};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (frame, cols): (i64, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let tall = std::env::var_os("KEO_TALL").is_some();
    let (w, h) = if tall { (240u32, 426u32) } else { (480, 270) };
    let (w, h) = std::env::var("KEO_SIZE").ok().and_then(|s| { let (a, b) = s.split_once('x')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((w, h));
    let mut ids = vec![];
    for x in &a[4..] {
        if !x.ends_with(".wgsl") { ids.push(x.clone()); continue; }
        match keo_effects::styles::parse(&std::fs::read_to_string(x).unwrap()) { Err(e) => println!("{x}: {e}"), Ok(l) => for mut e in l { e.id = format!("try:{}", e.id); e.plugin = Some("try".into()); ids.push(e.id.clone()); keo_effects::register(e).unwrap(); } }
    }
    let media = keo_project::asset(&a[0]).unwrap();
    let mut p = Project::new("s", ProjectSettings { width: if tall { 1080 } else { 1920 }, height: if tall { 1920 } else { 1080 }, fps: Rational::new(30, 1), ..Default::default() });
    let m = media.id.clone();
    p = apply(&p, &[EditCommand::AddMedia { asset: Box::new(media) }]).unwrap().0;
    let (p, o) = apply(&p, &[EditCommand::AddClip { media_id: m, track_id: None, start: 0, duration: Some(90), source_in: None, mode: Default::default() }]).unwrap();
    let c = o.created[0].clone();
    let mut r = keo_render::Renderer::new(64).unwrap();
    let rows = ids.len().div_ceil(cols);
    let mut out = vec![20u8; (w * h) as usize * cols * rows * 4];
    for (i, id) in ids.iter().enumerate() {
        let q = apply(&p, &[EditCommand::AddEffect { clip_id: c.clone(), effect: id.clone(), params: Default::default() }]).unwrap().0;
        let t = std::time::Instant::now();
        let f = match r.render(&q, &q.active_sequence, frame, w, h) { Ok(f) => f, Err(e) => { println!("{id}: {}", e.to_string().chars().take(900).collect::<String>()); continue } };
        if !r.problems.is_empty() { println!("{id}: {:?}", r.problems); }
        println!("{i} {id} {} ms", t.elapsed().as_millis());
        if std::env::var_os("KEO_BENCH").is_some() { let t = std::time::Instant::now(); for k in 1..=15 { let _ = r.render(&q, &q.active_sequence, frame + k, w, h); } println!("{id} each {:.1} ms", t.elapsed().as_secs_f64() * 1000.0 / 15.0); }
        for y in 0..h as usize { let to = ((i / cols * h as usize + y) * cols + i % cols) * w as usize * 4; out[to..to + w as usize * 4].copy_from_slice(&f[y * w as usize * 4..(y + 1) * w as usize * 4]); }
    }
    std::fs::write(&a[1], keo_render::png(&out, w * cols as u32, h * rows as u32).unwrap()).unwrap();
}
