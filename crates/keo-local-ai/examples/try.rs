//! Time the on-device models on one picture (raw RGBA) and one sound: `try pic.rgba 640 640 sound.wav`.
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (w, h) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let d = std::fs::read(&a[1]).unwrap();
    for best in [false, true] { for _ in 0..3 { let t = Instant::now(); let m = keo_local_ai::people::matte(&d, w, h, best).unwrap(); println!("matte best={best} {}x{} {:?}", m.w, m.h, t.elapsed()); std::fs::write(format!("{}.{}x{}.gray", a[1], m.w, m.h), &m.data).unwrap(); } }
    for _ in 0..3 { let t = Instant::now(); println!("{:?} {:?}", keo_local_ai::people::faces(&d, w, h).unwrap(), t.elapsed()); }
    if let Some(s) = a.get(4) { let t = Instant::now(); let r = keo_local_ai::speech::listen(s.as_ref(), None, false, &|_| true).unwrap(); println!("{} {:?} {:?}", r.language, r.words.iter().map(|w| format!("{}@{:.2}", w.text, w.start)).collect::<Vec<_>>(), t.elapsed()); }
}
