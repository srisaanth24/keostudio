//! Ready-made motion graphics. Each one is built from ordinary titles, elements and keyframes, so every part can be changed afterwards.
use crate::model::*;
use keo_core::{invalid, KeoError, Rational, Result};
use keo_keyframes::{Easing, Keyframe};
use keo_transitions::animation::Animation;
use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Graphic {
    pub id: &'static str, pub name: &'static str, pub category: &'static str, pub about: &'static str,
    /// How long it shows unless asked otherwise.
    pub seconds: f64,
    /// What each line of text is for, and an example.
    pub lines: &'static [(&'static str, &'static str)],
    /// Whether more lines may follow, up to eight in total.
    pub more: bool,
}
const fn g(id: &'static str, name: &'static str, category: &'static str, seconds: f64, lines: &'static [(&'static str, &'static str)], more: bool, about: &'static str) -> Graphic { Graphic { id, name, category, about, seconds, lines, more } }
pub const GRAPHICS: &[Graphic] = &[
    g("name_tag", "Name tag", "Names", 5.0, &[("Name", "Anitha Raman"), ("What they do", "Film editor")], false, "A bar grows, then the name and the role slide out beside it"),
    g("name_box", "Name box", "Names", 5.0, &[("Name", "Anitha Raman"), ("What they do", "Film editor")], false, "The name on a coloured box with the role beneath"),
    g("location", "Place", "Names", 4.5, &[("Place", "Chennai"), ("Detail", "Tamil Nadu, India")], false, "A pin drops, then the place appears"),
    g("handle", "Social handle", "Names", 5.0, &[("Handle", "@yourname"), ("Call to action", "Follow for more")], false, "Your handle in a pill with a call to action"),
    g("title_lines", "Title between lines", "Titles", 5.0, &[("Title", "THE BEGINNING"), ("Subtitle", "Part one")], false, "Two lines draw themselves around the title"),
    g("chapter", "Chapter", "Titles", 4.0, &[("Number", "01"), ("Title", "How it works")], false, "A large number with the chapter title"),
    g("quote", "Quote", "Titles", 6.0, &[("Quote", "Small steps every day\nmake the difference"), ("Who said it", "Anitha Raman")], false, "The words appear one after another under a quotation mark"),
    g("versus", "Versus", "Titles", 4.0, &[("Left", "BEFORE"), ("Right", "AFTER")], false, "Two sides fly in and meet"),
    g("counter", "Number counter", "Numbers", 4.0, &[("Number", "1,250+"), ("Label", "happy customers")], false, "The number counts up from zero. Signs and units around it stay"),
    g("ring", "Percent ring", "Numbers", 4.0, &[("Percent", "75%"), ("Label", "completed")], false, "A ring fills up to the percentage while it counts"),
    g("bars", "Bar chart", "Numbers", 6.0, &[("First bar", "Tamil 80"), ("Second bar", "Hindi 65"), ("Third bar", "English 40")], true, "One bar for each line. End every line with its number"),
    g("progress", "Progress bar", "Numbers", 8.0, &[("Label", "Loading")], false, "A bar that fills over the length of the clip"),
    g("countdown", "Countdown", "Numbers", 5.0, &[("From", "5")], false, "Counts down to zero over the length of the clip"),
    g("callout", "Callout", "Pointers", 5.0, &[("Label", "Look here")], false, "A circle marks a spot and a line leads to a label"),
    g("pointer", "Arrow and label", "Pointers", 4.0, &[("Label", "This one")], false, "An arrow draws itself towards a spot"),
    g("checklist", "Checklist", "Lists", 6.0, &[("First", "Plan the shots"), ("Second", "Record"), ("Third", "Edit in KEO")], true, "Points arrive one after another, each with a tick"),
    g("steps", "Steps", "Lists", 6.0, &[("First", "Import"), ("Second", "Cut"), ("Third", "Export")], true, "Numbered circles joined by a line"),
    g("ticker", "News ticker", "Moving text", 12.0, &[("Tag", "LIVE"), ("Message", "Your message runs along the bottom of the picture")], false, "A line of text runs along the bottom"),
    g("credits", "End credits", "Moving text", 12.0, &[("Credits", "Directed by\nYour name\n\nEdited by\nYour name\n\nMusic\nYour name\n\nThank you for watching")], false, "Text rolls up from below, as at the end of a film"),
];

struct Set { fps: Rational, u: f64, w: f64, h: f64, len: i64, start: i64, x: f64, y: f64, out: Vec<Clip> }
impl Set {
    fn f(&self, s: f64) -> i64 { self.fps.frame(s).max(1) }
    /// Adds a layer at a place in 1080p units, appearing after `wait` seconds and leaving with the others.
    fn put(&mut self, name: &str, source: ClipSource, x: f64, y: f64, wait: f64, enter: &str) -> &mut Clip {
        let d = self.fps.frame(wait).clamp(0, (self.len - 2).max(0));
        let n = self.len - d;
        let mut c = Clip::new(name, source, self.start + d, n);
        c.transform.x = ((x + self.x) * self.u).into(); c.transform.y = ((y + self.y) * self.u).into();
        let t = self.f(0.5).min((n / 2).max(1));
        if !enter.is_empty() { c.animation_in = Some(Animation::new(enter, t)); }
        c.animation_out = Some(Animation::new("fade", self.f(0.3).min((n / 3).max(1))));
        self.out.push(c);
        self.out.last_mut().unwrap()
    }
    fn text(&mut self, t: TextProps, x: f64, y: f64, wait: f64, enter: &str) -> &mut Clip { let n: String = t.content.replace('\n', " ").chars().take(40).collect(); self.put(&n, ClipSource::Text { text: Box::new(t) }, x, y, wait, enter) }
    fn shape(&mut self, s: ShapeProps, x: f64, y: f64, wait: f64, enter: &str) -> &mut Clip { let n = s.kind.replace('_', " "); self.put(&n, ClipSource::Shape { shape: s }, x, y, wait, enter) }
}
fn words(s: &str, size: f64, weight: u16) -> TextProps { TextProps { content: s.into(), size, weight, shadow: 0.35, ..Default::default() } }
fn left(s: &str, size: f64, weight: u16, room: f64) -> TextProps { TextProps { align: TextAlign::Left, wrap_width: room, ..words(s, size, weight) } }
fn plain(kind: &str, w: f64, h: f64, c: &str) -> ShapeProps { ShapeProps { kind: kind.into(), width: w, height: h, fill: Some(c.into()), stroke: None, stroke_width: 0.0, ..Default::default() } }
fn line(kind: &str, w: f64, h: f64, c: &str, thick: f64, draw_on: i64) -> ShapeProps { ShapeProps { kind: kind.into(), width: w, height: h, fill: None, stroke: Some(c.into()), stroke_width: thick, draw_on, ..Default::default() } }
/// Dark letters on bright colours, light ones on the rest.
fn on(c: &str) -> String {
    let v = |i: usize| c.trim_start_matches('#').get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).unwrap_or(0) as f64;
    if v(0) * 0.3 + v(2) * 0.59 + v(4) * 0.11 > 140.0 { "#101010" } else { "#ffffff" }.into()
}
/// A guess at the width of a line, in units of its size.
fn wide(s: &str) -> f64 { s.lines().map(|l| l.chars().map(|c| if c.is_ascii_uppercase() || !c.is_ascii() { 0.72 } else if "il.,'| ".contains(c) { 0.28 } else { 0.58 }).sum::<f64>()).fold(0.0, f64::max) }
/// The largest size up to `most` at which the text stays within `room`.
fn fit(s: &str, most: f64, room: f64) -> f64 { (room / wide(s).max(0.5)).min(most).max(18.0) }
/// The last number in a line, and the line without it.
fn number(s: &str) -> (String, Option<f64>) {
    let e = s.trim_end().trim_end_matches(|c: char| !c.is_ascii_digit());
    let a = e.rfind(|c: char| !(c.is_ascii_digit() || ".,".contains(c))).map(|i| i + e[i..].chars().next().unwrap().len_utf8()).unwrap_or(0);
    (e[..a].trim().trim_end_matches([':', '=', '-', '|']).trim().to_string(), e[a..].replace(',', "").parse().ok())
}
fn grow(c: &mut Clip, prop: &str, keys: &[(i64, f64, Easing)]) {
    if let Ok(p) = c.param_mut(prop) { p.keyframes = keys.iter().map(|k| Keyframe { frame: k.0, value: k.1, easing: k.2 }).collect(); }
}

/// The layers of a graphic, back to front. `x` and `y` move it, in project pixels.
#[allow(clippy::too_many_arguments)]
pub fn build(set: &ProjectSettings, id: &str, start: i64, duration: Option<i64>, lines: &[String], color: Option<&str>, x: f64, y: f64) -> Result<Vec<Clip>> {
    let k = GRAPHICS.iter().find(|k| k.id == id).ok_or_else(|| KeoError::NotFound(format!("graphic {id}. Available: {}", GRAPHICS.iter().map(|k| k.id).collect::<Vec<_>>().join(", "))))?;
    let len = duration.unwrap_or_else(|| set.fps.frame(k.seconds));
    if start < 0 || len < 2 { return invalid("start must be 0 or later and duration at least 2 frames"); }
    if lines.len() > if k.more { 8 } else { k.lines.len() } { return invalid(format!("{} takes {} lines of text", k.name, if k.more { 8 } else { k.lines.len() })); }
    if lines.iter().any(|l| l.chars().count() > 2000) { return invalid("That text is too long"); }
    // Nothing given means the examples. An empty line leaves that part out.
    let t: Vec<String> = if lines.is_empty() { k.lines.iter().map(|l| l.1.to_string()).collect() } else { lines.to_vec() };
    let l = |i: usize| t.get(i).map(|s| s.trim()).unwrap_or("").to_string();
    if t.iter().all(|s| s.trim().is_empty()) { return invalid("Write some text first"); }
    let c = color.unwrap_or("#ffd60a");
    let u = set.width.min(set.height) as f64 / 1080.0;
    let (w, h) = (set.width as f64 / u, set.height as f64 / u);
    let mut s = Set { fps: set.fps, u, w, h, len, start, x: x / u, y: y / u, out: vec![] };
    let edge = -s.w / 2.0 + (s.w * 0.07).max(70.0);
    let low = s.h / 2.0 - (s.h * 0.16).max(170.0);
    let room = (s.w * 0.8).min(1300.0);
    match id {
        "name_tag" => {
            let z = fit(&l(0), 74.0, room - 60.0);
            let n = s.f(0.45);
            let b = s.shape(plain("rectangle", 10.0, 150.0, c), edge + 5.0, low, 0.0, "");
            grow(b, "transform.scale_y", &[(0, 0.0, Easing::EaseOut), (n, 1.0, Easing::Linear)]);
            if !l(0).is_empty() { s.text(left(&l(0), z, 700, room), edge + 40.0 + room / 2.0, low - if l(1).is_empty() { 0.0 } else { 32.0 }, 0.25, "wipe_right"); }
            if !l(1).is_empty() { s.text(TextProps { color: c.into(), ..left(&l(1), 40.0, 500, room) }, edge + 40.0 + room / 2.0, low + 44.0, 0.45, "wipe_right"); }
        }
        "name_box" => {
            let z = fit(&l(0), 66.0, room - 60.0);
            if !l(1).is_empty() { s.text(TextProps { background: Some("#101216".into()), background_opacity: 0.92, background_padding: 22.0, background_radius: 0.0, shadow: 0.0, ..left(&l(1), 36.0, 500, room) }, edge + 28.0 + room / 2.0, low + 62.0, 0.35, "slide_down"); }
            if !l(0).is_empty() { s.text(TextProps { color: on(c), background: Some(c.into()), background_opacity: 1.0, background_padding: 28.0, background_radius: 0.0, shadow: 0.0, ..left(&l(0), z, 800, room) }, edge + 28.0 + room / 2.0, low - 24.0, 0.0, "wipe_right"); }
        }
        "location" => {
            s.shape(plain("icon_location", 96.0, 118.0, c), edge + 48.0, low, 0.0, "bounce_down");
            if !l(0).is_empty() { s.text(left(&l(0), fit(&l(0), 70.0, room - 150.0), 700, room), edge + 126.0 + room / 2.0, low - if l(1).is_empty() { 0.0 } else { 26.0 }, 0.3, "wipe_right"); }
            if !l(1).is_empty() { s.text(left(&l(1), 36.0, 400, room), edge + 126.0 + room / 2.0, low + 44.0, 0.5, "fade"); }
        }
        "handle" => {
            if !l(1).is_empty() { s.text(words(&l(1), 40.0, 500), 0.0, low - 90.0, 0.35, "rise"); }
            if !l(0).is_empty() { s.text(TextProps { color: on(c), background: Some(c.into()), background_opacity: 1.0, background_padding: 36.0, background_radius: 60.0, shadow: 0.0, ..words(&l(0), fit(&l(0), 64.0, room - 100.0), 700) }, 0.0, low, 0.0, "pop").animation_combo = None; }
        }
        "title_lines" => {
            let z = fit(&l(0), 140.0, room);
            let (n, wd) = (s.f(0.8), (wide(&l(0)) * z * 1.1).clamp(320.0, s.w * 0.86));
            for (q, sy) in [(-1.0, -z * 0.85), (1.0, z * 0.85)] { let b = s.shape(plain("rectangle", wd, 6.0, c), q * 0.0, sy, 0.0, ""); grow(b, "transform.scale_x", &[(0, 0.0, Easing::EaseInOut), (n, 1.0, Easing::Linear)]); }
            if !l(0).is_empty() { s.text(TextProps { tracking: 4.0, ..words(&l(0), z, 800) }, 0.0, 0.0, 0.3, "focus_in"); }
            if !l(1).is_empty() { s.text(words(&l(1), 44.0, 400), 0.0, z * 0.85 + 60.0, 0.7, "rise"); }
        }
        "chapter" => {
            let z = fit(&l(1), 84.0, room);
            if !l(0).is_empty() { s.text(TextProps { color: c.into(), ..words(&l(0), 260.0, 900) }, 0.0, -90.0, 0.0, "slam"); }
            let n = s.f(0.6);
            let b = s.shape(plain("rectangle", 220.0, 8.0, c), 0.0, 60.0, 0.25, "");
            grow(b, "transform.scale_x", &[(0, 0.0, Easing::EaseInOut), (n, 1.0, Easing::Linear)]);
            if !l(1).is_empty() { s.text(words(&l(1), z, 700), 0.0, 140.0, 0.4, "rise"); }
        }
        "quote" => {
            let z = fit(&l(0), 78.0, room);
            let rows = l(0).lines().count().max(1) as f64;
            let half = rows * z * 1.25 / 2.0;
            s.text(TextProps { color: c.into(), font: "Georgia".into(), ..words("\u{201c}", 260.0, 700) }, 0.0, -half - 40.0, 0.0, "pop");
            let n = s.f(1.6);
            if !l(0).is_empty() { s.text(TextProps { animation_in: TextAnimation::WordByWord, animation_frames: n, line_height: 1.25, ..words(&l(0), z, 600) }, 0.0, 20.0, 0.2, ""); }
            if !l(1).is_empty() { s.text(TextProps { color: c.into(), ..words(&format!("\u{2014} {}", l(1)), 40.0, 500) }, 0.0, half + 70.0, 1.2, "fade"); }
        }
        "versus" => {
            let tall = s.h > s.w;
            let (dx, dy) = if tall { (0.0, s.h * 0.17) } else { (s.w * 0.27, 0.0) };
            let r = if tall { s.w * 0.8 } else { s.w * 0.38 };
            s.text(words(&l(0), fit(&l(0), 120.0, r), 800), -dx, -dy, 0.0, "whip_right");
            s.text(words(&l(1), fit(&l(1), 120.0, r), 800), dx, dy, 0.0, "whip_left");
            s.shape(plain("circle", 170.0, 170.0, c), 0.0, 0.0, 0.35, "pop");
            s.text(TextProps { color: on(c), shadow: 0.0, ..words("VS", 76.0, 900) }, 0.0, 0.0, 0.45, "slam");
        }
        "counter" => {
            let z = fit(&l(0), 230.0, room);
            let n = s.f(1.8).min(len * 3 / 4);
            s.text(TextProps { animation_in: TextAnimation::CountUp, animation_frames: n, ..words(&l(0), z, 900) }, 0.0, if l(1).is_empty() { 0.0 } else { -30.0 }, 0.0, "fade");
            if !l(1).is_empty() { s.text(TextProps { color: c.into(), ..words(&l(1), fit(&l(1), 56.0, room), 600) }, 0.0, z * 0.5 + 40.0, 0.3, "rise"); }
        }
        "ring" => {
            let (_, v) = number(&l(0));
            let n = s.f(1.6).min(len * 3 / 4);
            s.shape(ShapeProps { ..line("ring", 440.0, 440.0, "#3a3f47", 34.0, 0) }, 0.0, 0.0, 0.0, "fade");
            s.shape(ShapeProps { draw_to: (v.unwrap_or(100.0) / 100.0).clamp(0.0, 1.0), ..line("ring", 440.0, 440.0, c, 34.0, n) }, 0.0, 0.0, 0.0, "");
            s.text(TextProps { animation_in: TextAnimation::CountUp, animation_frames: n, ..words(&l(0), fit(&l(0), 120.0, 300.0), 800) }, 0.0, if l(1).is_empty() { 0.0 } else { -14.0 }, 0.0, "fade");
            if !l(1).is_empty() { s.text(words(&l(1), fit(&l(1), 38.0, 260.0), 500), 0.0, 70.0, 0.3, "fade"); }
        }
        "bars" => {
            let rows: Vec<(String, f64)> = t.iter().filter(|x| !x.trim().is_empty()).map(|x| { let (n, v) = number(x); (n, v.unwrap_or(0.0).max(0.0)) }).collect();
            if rows.iter().all(|r| r.1 == 0.0) { return invalid("End each line with its number, for example \"Tamil 80\""); }
            let top = rows.iter().map(|r| r.1).fold(0.0, f64::max);
            let (tall, floor) = ((s.h * 0.45).min(620.0), 260.0);
            let step = (s.w * 0.84 / rows.len() as f64).min(300.0);
            let bw = step * 0.62;
            for (i, (n, v)) in rows.iter().enumerate() {
                let (px, bh, wait) = ((i as f64 - (rows.len() as f64 - 1.0) / 2.0) * step, (v / top * tall).max(6.0), i as f64 * 0.15);
                let (f, a) = (s.f(0.8), bh / 2.0 * s.u);
                let b = s.shape(plain("rectangle", bw, bh, c), px, floor, wait, "");
                // Grows upwards from the floor.
                b.transform.anchor_y = a.into();
                grow(b, "transform.scale_y", &[(0, 0.0, Easing::EaseOut), (f, 1.0, Easing::Linear)]);
                let shown = if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v}") };
                s.text(TextProps { animation_in: TextAnimation::CountUp, animation_frames: f, ..words(&shown, fit(&shown, 54.0, bw), 800) }, px, floor - bh - 44.0, wait, "fade");
                if !n.is_empty() { s.text(words(n, fit(n, 38.0, step * 0.92), 500), px, floor + 44.0, wait, "fade"); }
            }
        }
        "progress" => {
            let wd = (s.w * 0.7).min(1100.0);
            if !l(0).is_empty() { s.text(left(&l(0), 40.0, 600, wd), 0.0, low - 52.0, 0.0, "fade"); }
            s.shape(ShapeProps { ..plain("rectangle", wd, 20.0, "#3a3f47") }, 0.0, low, 0.0, "fade");
            let (n, u) = (s.len - 1, s.u);
            let b = s.shape(plain("rectangle", wd, 20.0, c), -wd / 2.0, low, 0.0, "");
            b.transform.anchor_x = (-wd / 2.0 * u).into();
            grow(b, "transform.scale_x", &[(0, 0.0, Easing::Linear), (n, 1.0, Easing::Linear)]);
        }
        "countdown" => {
            s.shape(plain("circle", 400.0, 400.0, "#101216"), 0.0, 0.0, 0.0, "pop").transform.opacity = 0.75.into();
            s.shape(line("ring", 440.0, 440.0, c, 18.0, len), 0.0, 0.0, 0.0, "");
            s.text(TextProps { animation_in: TextAnimation::CountDown, ..words(&l(0), fit(&l(0), 240.0, 330.0), 900) }, 0.0, 0.0, 0.0, "pop");
        }
        "callout" => {
            // Points at the middle of the picture; the whole thing is moved to the spot.
            let n = s.f(0.5);
            let z = fit(&l(0), 52.0, (s.w / 2.0 - 295.0 * 0.77 - 60.0).max(120.0));
            s.shape(line("ring", 130.0, 130.0, c, 8.0, n), 0.0, 0.0, 0.0, "");
            let b = s.shape(line("line", 230.0, 10.0, c, 6.0, s.fps.frame(0.35).max(1)), 0.0, 0.0, 0.35, "");
            b.transform.rotation = (-40.0).into();
            let a = (-40f64).to_radians();
            let (ex, ey) = (a.cos(), a.sin());
            let k = s.u; let (ox, oy) = (s.x, s.y);
            if let Some(b) = s.out.last_mut() { b.transform.x = ((ex * 180.0 + ox) * k).into(); b.transform.y = ((ey * 180.0 + oy) * k).into(); }
            let half = wide(&l(0)) * z / 2.0 + 24.0;
            s.text(TextProps { color: on(c), background: Some(c.into()), background_opacity: 1.0, background_padding: 20.0, background_radius: 10.0, shadow: 0.0, ..words(&l(0), z, 700) }, ex * 295.0 + half, ey * 295.0, 0.65, "wipe_right");
        }
        "pointer" => {
            let n = s.f(0.7);
            s.text(TextProps { font: "Marker Felt".into(), ..words(&l(0), fit(&l(0), 76.0, s.w * 0.5), 700) }, -190.0, 210.0, 0.4, "pop");
            s.shape(line("arrow_curved", 250.0, 230.0, c, 14.0, n), -130.0, 70.0, 0.0, "");
        }
        "checklist" | "steps" => {
            let rows: Vec<String> = t.iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
            let gap = 128f64.min(s.h * 0.7 / rows.len() as f64);
            let r = (s.w * 0.72).min(900.0);
            let z = rows.iter().map(|x| fit(x, gap * 0.48, r - 130.0)).fold(f64::MAX, f64::min);
            let px = -(rows.iter().map(|x| wide(x) * z).fold(0.0, f64::max) + 120.0).min(r) / 2.0;
            let top = -(rows.len() as f64 - 1.0) / 2.0 * gap;
            if id == "steps" && rows.len() > 1 {
                let (all, n, u) = ((rows.len() - 1) as f64 * gap, s.fps.frame(rows.len() as f64 * 0.45).max(1), s.u);
                let b = s.shape(plain("rectangle", 6.0, all, "#6b7280"), px + 40.0, top, 0.1, "");
                b.transform.anchor_y = (-all / 2.0 * u).into();
                grow(b, "transform.scale_y", &[(0, 0.0, Easing::Linear), (n, 1.0, Easing::Linear)]);
            }
            for (i, x) in rows.iter().enumerate() {
                let (py, wait) = (top + i as f64 * gap, i as f64 * 0.45);
                if id == "steps" {
                    s.shape(plain("circle", gap * 0.62, gap * 0.62, c), px + 40.0, py, wait, "pop");
                    s.text(TextProps { color: on(c), shadow: 0.0, ..words(&(i + 1).to_string(), gap * 0.34, 800) }, px + 40.0, py, wait + 0.05, "pop");
                } else { s.shape(plain("icon_check", gap * 0.6, gap * 0.6, c), px + 40.0, py, wait, "pop"); }
                s.text(left(x, z, 600, r), px + 105.0 + r / 2.0, py, wait + 0.15, "wipe_right");
            }
        }
        "ticker" => {
            let y = s.h / 2.0 - 70.0;
            let w = s.w;
            s.shape(plain("rectangle", w, 90.0, "#101216"), 0.0, y, 0.0, "slide_up").transform.opacity = 0.92.into();
            let msg = l(1).split_whitespace().collect::<Vec<_>>().join(" ");
            if !msg.is_empty() { s.text(TextProps { animation_in: TextAnimation::Ticker, shadow: 0.0, ..words(&msg, 46.0, 500) }, 0.0, y, 0.0, ""); }
            if !l(0).is_empty() { let half = wide(&l(0)) * 44.0 / 2.0 + 36.0; s.text(TextProps { color: on(c), background: Some(c.into()), background_opacity: 1.0, background_padding: 36.0, background_radius: 0.0, shadow: 0.0, ..words(&l(0), 44.0, 800) }, -w / 2.0 + half, y, 0.0, "slide_up"); }
        }
        _ => { let z = fit(&l(0), 60.0, s.w * 0.8); s.text(TextProps { animation_in: TextAnimation::Credits, line_height: 1.4, ..words(&l(0), z, 500) }, 0.0, 0.0, 0.0, ""); }
    }
    // Later layers must not outlive a short clip.
    s.out.retain(|c| c.duration > 0);
    Ok(s.out)
}
