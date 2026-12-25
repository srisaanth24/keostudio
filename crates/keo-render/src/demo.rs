//! Original illustrated scenes used for library thumbnails, template previews and the sample project.
use crate::{png, vector};
use keo_core::{cache_dir, Result};
use std::fmt::Write;
use std::path::PathBuf;

pub const SCENES: &[&str] = &["sunset", "moon", "sea", "city", "forest", "dunes"];

struct R(u32);
impl R { fn f(&mut self) -> f64 { self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223); (self.0 >> 8) as f64 / 16777216.0 } fn r(&mut self, a: f64, b: f64) -> f64 { a + self.f() * (b - a) } }

fn ridge(r: &mut R, y: f64, amp: f64, n: usize, fill: &str) -> String {
    let mut d = format!("M0 1080V{y:.0}");
    for i in 0..=n { let x = 1920.0 * i as f64 / n as f64; let h = y - amp * r.f() * if i % 2 == 0 { 0.35 } else { 1.0 }; write!(d, "L{x:.0} {h:.0}").unwrap(); }
    format!(r#"<path d="{d}V1080Z" fill="{fill}"/>"#)
}
fn mist(r: &mut R, y: f64, c: &str, o: f64) -> String { (0..9).map(|i| format!(r#"<ellipse cx="{:.0}" cy="{:.0}" rx="{:.0}" ry="{:.0}" fill="{c}" opacity="{o}"/>"#, i as f64 * 240.0 + r.r(-80.0, 80.0), y + r.r(-26.0, 26.0), r.r(200.0, 420.0), r.r(16.0, 46.0))).collect() }
fn pagoda(x: f64, y: f64, s: f64, c: &str) -> String {
    let mut o = format!(r#"<g transform="translate({x} {y}) scale({s})" fill="{c}"><path d="M-3 -330h6v60h-6z"/>"#);
    for i in 0..4 { let w = 58.0 + i as f64 * 26.0; let t = -275.0 + i as f64 * 66.0; write!(o, r#"<path d="M{0} {2}Q{3} {4} 0 {1}Q{5} {4} {6} {2}L{7} {8}H{9}Z"/><rect x="{9}" y="{8}" width="{10}" height="44"/>"#, -w - 26.0, t - 26.0, t + 12.0, -w * 0.5, t + 2.0, w * 0.5, w + 26.0, w * 0.72, t + 14.0, -w * 0.72, w * 1.44).unwrap(); }
    o + "</g>"
}
fn pine(x: f64, y: f64, s: f64, c: &str) -> String { format!(r#"<path transform="translate({x:.0} {y:.0}) scale({s:.2})" d="M0 -200L38 -120H20L58 -56H32L74 10H8V40H-8V10H-74L-32 -56H-58L-20 -120H-38Z" fill="{c}"/>"#) }
fn walker(x: f64, y: f64, s: f64, c: &str, flip: f64) -> String { format!(r#"<g transform="translate({x} {y}) scale({} {s})" fill="{c}"><circle cx="0" cy="-196" r="25"/><circle cx="-13" cy="-224" r="12"/><path d="M-22 -172Q-60 -150 -66 -60L-120 40Q-70 52 -52 30L-46 100H-14L-4 30L12 100H42L38 20Q62 28 84 14L52 -80Q48 -156 22 -172Z"/><path d="M40 -110L150 -190L156 -183L46 -98Z"/></g>"#, s * flip) }
fn sky(a: &str, b: &str, c: &str) -> String { format!(r#"<defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{a}"/><stop offset="0.55" stop-color="{b}"/><stop offset="1" stop-color="{c}"/></linearGradient><radialGradient id="g"><stop offset="0" stop-color="{c}" stop-opacity="0.95"/><stop offset="1" stop-color="{c}" stop-opacity="0"/></radialGradient></defs><rect width="1920" height="1080" fill="url(#s)"/>"#) }

pub fn svg(scene: &str) -> String {
    let mut r = R(keo_core::hash64(scene) as u32);
    let body = match scene {
        "moon" => { let stars: String = (0..150).map(|_| format!(r##"<circle cx="{:.0}" cy="{:.0}" r="{:.1}" fill="#fff" opacity="{:.2}"/>"##, r.r(0.0, 1920.0), r.r(0.0, 620.0), r.r(0.7, 2.4), r.r(0.25, 0.95))).collect();
            sky("#0a1230", "#23386b", "#7d8fc0") + &stars + r##"<circle cx="1330" cy="300" r="260" fill="#cfd9ff" opacity="0.12"/><circle cx="1330" cy="300" r="140" fill="#f0f3ff"/><circle cx="1290" cy="270" r="24" fill="#d5dcf2"/><circle cx="1372" cy="340" r="34" fill="#d5dcf2"/>"## + &ridge(&mut r, 700.0, 300.0, 9, "#3d5188") + &mist(&mut r, 730.0, "#a9b8e6", 0.18) + &ridge(&mut r, 820.0, 230.0, 13, "#24345f") + &mist(&mut r, 850.0, "#8ea1d6", 0.16) + &ridge(&mut r, 960.0, 130.0, 21, "#101a38") + &walker(470.0, 930.0, 0.85, "#070c1c", 1.0) }
        "sea" => { let waves: String = (0..60).map(|_| { let y = r.r(640.0, 1070.0); let w = (y - 600.0) * r.r(0.25, 0.9); format!(r##"<rect x="{:.0}" y="{y:.0}" width="{w:.0}" height="{:.1}" rx="3" fill="#fff4dd" opacity="{:.2}"/>"##, 960.0 + r.r(-1.0, 1.0) * (y - 480.0) * 1.4 - w / 2.0, 1.5 + (y - 640.0) / 90.0, r.r(0.12, 0.5)) }).collect();
            sky("#2f6fa8", "#8fc3d8", "#ffe7bd") + r##"<circle cx="960" cy="560" r="420" fill="url(#g)"/><circle cx="960" cy="560" r="86" fill="#fffaf0"/><rect y="620" width="1920" height="460" fill="#2b7a99"/><rect y="620" width="1920" height="150" fill="#5aa7ba" opacity="0.6"/>"## + &waves + r##"<path d="M0 1080V760Q260 720 420 830T900 1080Z" fill="#17323f"/><path d="M1240 700L1300 700L1290 716H1236Z" fill="#1b2d3a"/><path d="M1266 600V694L1320 690Z" fill="#fff"/><path d="M1260 612V694L1226 692Z" fill="#e9eef2"/>"## }
        "city" => { let row = |r: &mut R, y: f64, c: &str, lit: f64| { let mut x = -20.0; let mut o = String::new(); while x < 1920.0 { let w = r.r(70.0, 170.0); let h = r.r(180.0, 560.0); write!(o, r#"<rect x="{x:.0}" y="{:.0}" width="{w:.0}" height="1080" fill="{c}"/>"#, y - h).unwrap(); let (mut wy, n) = (y - h + 22.0, (w / 24.0) as i32); while wy < y + 180.0 { for k in 0..n { if r.f() < lit { let col = ["#ffd38a", "#ff6fb5", "#7de3ff", "#ffeccc"][(r.f() * 3.99) as usize]; write!(o, r#"<rect x="{:.0}" y="{wy:.0}" width="11" height="15" fill="{col}" opacity="{:.2}"/>"#, x + 8.0 + k as f64 * 24.0, r.r(0.45, 1.0)).unwrap(); } } wy += 30.0; } x += w + r.r(0.0, 24.0); } o };
            let a = row(&mut r, 760.0, "#33275e", 0.16); let b = row(&mut r, 940.0, "#1a1438", 0.3); sky("#130b33", "#5a2a7c", "#ff7a8a") + r##"<circle cx="1380" cy="560" r="480" fill="url(#g)"/>"## + &a + &mist(&mut r, 800.0, "#ff8fb0", 0.12) + &b + r##"<rect y="930" width="1920" height="150" fill="#0b0820"/><path d="M700 1080L930 930H990L1220 1080Z" fill="#241c48"/>"## }
        "forest" => { let mut o = sky("#dfeee2", "#a8cdb6", "#f3f0cf") + r##"<circle cx="1180" cy="260" r="520" fill="url(#g)"/>"##; for (y, c, s, n) in [(690.0, "#8fb8a0", 1.2, 30), (800.0, "#5d9079", 1.7, 24), (930.0, "#2f6350", 2.4, 17), (1090.0, "#143a2f", 3.4, 11)] { for i in 0..=n { o += &pine(1920.0 * i as f64 / n as f64 + r.r(-30.0, 30.0), y + r.r(-20.0, 34.0), s * r.r(0.75, 1.15), c); } o += &format!(r#"<rect y="{y}" width="1920" height="400" fill="{c}"/>"#); o += &mist(&mut r, y - 20.0, "#f0f7ea", 0.2); } o }
        "dunes" => sky("#f2b36b", "#f7cf95", "#fff0cf") + r##"<circle cx="520" cy="330" r="380" fill="url(#g)"/><circle cx="520" cy="330" r="84" fill="#fffbee"/><path d="M0 640Q500 500 980 660T1920 600V1080H0Z" fill="#e2975a"/><path d="M0 640Q500 500 980 660Q700 700 420 860T0 960Z" fill="#c9773f"/><path d="M0 860Q620 680 1240 850T1920 790V1080H0Z" fill="#a9552d"/><path d="M1240 850Q1500 870 1920 790V1080H900Q1180 960 1240 850Z" fill="#7d3a22"/>"## + &walker(1310.0, 800.0, 0.5, "#3c1a12", -1.0),
        _ => { let leaves: String = (0..110).map(|_| { let a = r.r(0.0, 6.28); let q = r.f().sqrt(); format!(r#"<ellipse cx="{:.0}" cy="{:.0}" rx="{:.0}" ry="{:.0}" fill="{}" transform="rotate({:.0} {0:.0} {1:.0})"/>"#, 90.0 + a.cos() * q * 560.0, 60.0 + a.sin() * q * 290.0, r.r(14.0, 34.0), r.r(9.0, 18.0), ["#8f1d1b", "#c2331f", "#e2512c", "#6d1516"][(r.f() * 3.99) as usize], r.r(-60.0, 60.0)) }).collect();
            sky("#3a2b4d", "#c2583f", "#ffb765") + r##"<circle cx="1130" cy="470" r="520" fill="url(#g)"/><circle cx="1130" cy="470" r="104" fill="#fff0c4"/>"## + &ridge(&mut r, 640.0, 230.0, 9, "#8b4a4f") + &mist(&mut r, 670.0, "#ffd9a6", 0.3) + &ridge(&mut r, 770.0, 200.0, 11, "#5c3342") + &pagoda(1560.0, 720.0, 1.0, "#2b1826") + &mist(&mut r, 790.0, "#ffc48e", 0.24) + &ridge(&mut r, 930.0, 130.0, 15, "#2c1a28") + r##"<path d="M-20 -20Q120 260 40 620L-20 700Z" fill="#241018"/><path d="M60 180Q300 150 520 60" stroke="#241018" stroke-width="20" fill="none"/>"## + &leaves + &walker(640.0, 930.0, 1.75, "#120a12", 1.0) }
    };
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1080" viewBox="0 0 1920 1080">{body}</svg>"#)
}
/// PNG file of a scene, drawn once.
pub fn file(scene: &str) -> Result<PathBuf> {
    let out = cache_dir("scenes").join(format!("{scene}_2.png"));
    if !out.exists() { let q = vector::raster(&svg(scene), 1920, 1080)?; let tmp = out.with_extension(format!("{:?}.tmp", std::thread::current().id()).replace(['(', ')'], "")); std::fs::write(&tmp, png(&q.data, q.w, q.h)?)?; std::fs::rename(tmp, &out)?; }
    Ok(out)
}
