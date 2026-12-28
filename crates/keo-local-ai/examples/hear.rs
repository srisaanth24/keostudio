//! Listens to a file and prints the words: `hear FILE LANGUAGE`.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = std::time::Instant::now();
    let h = keo_local_ai::speech::listen(std::path::Path::new(&a[1]), a.get(2).map(|s| s.as_str()).filter(|s| *s != "auto"), false, &|_| true).unwrap();
    println!("{} {} {:.1}s", keo_local_ai::speech::model_name(), h.language, t.elapsed().as_secs_f64());
    let mut l = -1.0;
    for w in h.words { if w.start - l > 0.6 { print!("\n{:6.1} ", w.start); } print!("{} ", w.text); l = w.end; }
    println!();
}
