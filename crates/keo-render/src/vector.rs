//! Titles, captions and elements. Everything is generated as SVG and rasterised at the exact output size, so it is always sharp.
use keo_core::{KeoError, Result};
use keo_timeline::{ShapeProps, TextAlign, TextAnimation, TextProps};
use resvg::{tiny_skia::{Pixmap, Transform as Tf}, usvg::{self, fontdb}};
use parking_lot::Mutex;
use std::{collections::HashMap, sync::{Arc, OnceLock}};

pub fn fonts() -> &'static Arc<fontdb::Database> {
    static F: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
    F.get_or_init(|| { let mut d = fontdb::Database::new(); d.load_system_fonts(); let u = keo_core::data_dir().join("fonts"); let _ = std::fs::create_dir_all(&u); d.load_fonts_dir(u); Arc::new(d) })
}
pub fn font_families() -> Vec<String> {
    let mut v: Vec<String> = fonts().faces().filter_map(|f| f.families.first().map(|x| x.0.clone())).filter(|n| !n.starts_with('.')).collect();
    v.sort_by_key(|s| s.to_lowercase()); v.dedup(); v
}
fn options() -> usvg::Options<'static> {
    usvg::Options { fontdb: fonts().clone(), font_family: if cfg!(windows) { "Arial".into() } else { "Helvetica Neue".into() },
        // Imported graphics may not pull in other files from disk.
        image_href_resolver: usvg::ImageHrefResolver { resolve_data: usvg::ImageHrefResolver::default_data_resolver(), resolve_string: Box::new(|_, _| None) }, ..Default::default() }
}
pub struct Raster { pub w: u32, pub h: u32, pub data: Vec<u8> }
fn tree(svg: &str) -> Result<usvg::Tree> { usvg::Tree::from_str(svg, &options()).map_err(|e| KeoError::Render(format!("Graphic: {e}"))) }
/// Premultiplied RGBA.
pub fn raster(svg: &str, w: u32, h: u32) -> Result<Raster> {
    let t = tree(svg)?;
    let mut p = Pixmap::new(w, h).ok_or_else(|| KeoError::Render("Graphic is too large".into()))?;
    let k = (w as f32 / t.size().width()).min(h as f32 / t.size().height());
    let (dx, dy) = ((w as f32 - t.size().width() * k) / 2.0, (h as f32 - t.size().height() * k) / 2.0);
    resvg::render(&t, Tf::from_row(k, 0.0, 0.0, k, dx, dy), &mut p.as_mut());
    Ok(Raster { w, h, data: p.take() })
}
pub fn svg_file(path: &str, w: u32, h: u32) -> Result<Raster> { raster(&std::fs::read_to_string(path)?, w, h) }

fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }
/// Only real hex colours reach the SVG; anything else becomes white.
pub fn color(s: &str) -> String { let h = s.trim_start_matches('#'); if matches!(h.len(), 3 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit()) { format!("#{h}") } else { "#ffffff".into() } }
pub fn color_u32(s: &str) -> u32 { let c = color(s); let h = &c[1..]; let h: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.chars().take(6).collect() }; u32::from_str_radix(&h, 16).unwrap_or(0xffffff) }

/// Movement of a whole text layer at one moment.
#[derive(Debug, Clone, Copy)]
pub struct TextMotion { pub opacity: f64, pub dx: f64, pub dy: f64, pub scale: f64, pub blur: f64, /// Degrees.
    pub turn: f64, /// Extra width, 1 for none.
    pub wide: f64 }
impl TextMotion { pub const REST: Self = Self { opacity: 1.0, dx: 0.0, dy: 0.0, scale: 1.0, blur: 0.0, turn: 0.0, wide: 1.0 }; }

/// Similar faces for computers that lack the chosen one.
fn fallback(font: &str) -> &'static str {
    match font { "Didot" | "Georgia" => "Bodoni MT, Georgia, Times New Roman", "Futura" => "Century Gothic, Trebuchet MS, Arial", "Avenir Next" | "Helvetica Neue" => "Segoe UI, Arial", "Snell Roundhand" => "Segoe Script, Brush Script MT, Georgia", "Impact" => "Haettenschweiler, Arial Black, Arial", "Menlo" => "Consolas, Courier New", _ => "Helvetica Neue, Segoe UI, Arial" }
}
fn attrs(t: &TextProps, extra_tracking: f64) -> String {
    format!(r#"font-family="{}, {}" font-size="{}" font-weight="{}" font-style="{}" text-decoration="{}" letter-spacing="{:.2}" text-anchor="{}" xml:space="preserve""#, esc(&t.font), fallback(&t.font), t.size, t.weight, if t.italic { "italic" } else { "normal" }, if t.underline { "underline" } else { "none" }, t.tracking + extra_tracking,
        match t.align { TextAlign::Left => "start", TextAlign::Center => "middle", TextAlign::Right => "end" })
}
/// Scripts whose letters join or move around each other when they are shaped.
fn joins(c: char) -> bool { matches!(c as u32, 0x0900..=0x0EFF | 0x0F00..=0x109F | 0x1780..=0x17FF | 0xA8E0..=0xA8FF) }
/// The text library shapes a line by the first script it finds, so Tamil after an English word would come out as loose letters.
/// Invisible isolate marks give each such part its own turn.
fn shaped(s: &str) -> String {
    let mixed = s.chars().any(joins) && s.chars().any(|c| c.is_alphabetic() && !joins(c)) && !s.contains('\u{2066}');
    // Two of these scripts in one line need the same care.
    let block = |c: char| (c as u32) >> 7;
    let several = s.chars().filter(|c| joins(*c)).map(block).collect::<std::collections::HashSet<_>>().len() > 1 && !s.contains('\u{2066}');
    if !mixed && !several { return s.into(); }
    let v: Vec<char> = s.chars().collect();
    let (mut out, mut i) = (String::with_capacity(s.len() + 12), 0);
    while i < v.len() {
        if !joins(v[i]) { out.push(v[i]); i += 1; continue; }
        // The part runs to the last letter of the same script; spaces, digits and joiners inside belong to it.
        let (b, mut end, mut j) = (block(v[i]), i + 1, i + 1);
        while j < v.len() && (if joins(v[j]) { block(v[j]) == b || !v[j].is_alphabetic() } else { !v[j].is_alphabetic() }) { if joins(v[j]) || matches!(v[j], '\u{200c}' | '\u{200d}') { end = j + 1; } j += 1; }
        out.push('\u{2066}'); out.extend(&v[i..end]); out.push('\u{2069}');
        i = end;
    }
    out
}
fn extent(t: &TextProps, s: &str) -> f64 { bounds(t, s, TextAlign::Center).1 }
/// Where a line starts, measured from the point it is anchored at, and how wide it is. Measuring needs the whole text library, so answers are kept.
fn bounds(t: &TextProps, s: &str, align: TextAlign) -> (f64, f64) {
    static KNOWN: Mutex<Option<HashMap<u64, (f64, f64)>>> = Mutex::new(None);
    if s.trim().is_empty() { return (0.0, 0.0); }
    let a = attrs(&TextProps { align, ..t.clone() }, 0.0);
    let k = keo_core::hash64(&format!("{a}|{s}"));
    if let Some(v) = KNOWN.lock().as_ref().and_then(|m| m.get(&k)) { return *v; }
    let v = tree(&format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="8000" height="2000"><text x="4000" y="1000" {a}>{}</text></svg>"#, esc(&shaped(s)))).ok().map(|t| { let b = t.root().abs_bounding_box(); (b.x() as f64 - 4000.0, b.width() as f64) }).unwrap_or((0.0, 0.0));
    let mut g = KNOWN.lock();
    let m = g.get_or_insert_with(HashMap::new);
    if m.len() > 20_000 { m.clear(); }
    m.insert(k, v);
    v
}
fn lines(t: &TextProps) -> Vec<String> {
    let s = if t.uppercase { t.content.to_uppercase() } else { t.content.clone() };
    let raw = s.split('\n').map(str::to_string);
    if t.wrap_width <= 0.0 { return raw.collect(); }
    let mut out = vec![];
    for l in raw {
        let mut cur = String::new();
        for w in l.split(' ') { let next = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") }; if !cur.is_empty() && extent(t, &next) > t.wrap_width { out.push(std::mem::replace(&mut cur, w.to_string())); } else { cur = next; } }
        out.push(cur);
    }
    out
}
/// How many lines a text takes once it is wrapped.
pub fn rows(t: &TextProps) -> usize { lines(t).len() }
/// Lands, then bounces a little.
fn bounced(x: f64) -> f64 { let (n, d) = (7.5625, 2.75); if x < 1.0 / d { n * x * x } else if x < 2.0 / d { let q = x - 1.5 / d; n * q * q + 0.75 } else if x < 2.5 / d { let q = x - 2.25 / d; n * q * q + 0.9375 } else { let q = x - 2.625 / d; n * q * q + 0.984375 } }
/// Goes a little too far, then settles.
fn beyond(x: f64) -> f64 { let (k, y) = (1.9, x - 1.0); 1.0 + (k + 1.0) * y.powi(3) + k * y * y }
/// The same unsteady value for the same numbers, -1 to 1.
fn chance(a: f64, b: f64) -> f64 { (((a * 12.9898 + b * 78.233).sin() * 43758.5453).rem_euclid(1.0)) * 2.0 - 1.0 }
fn bright(c: &str) -> bool { let c = color_u32(c); ((c >> 16 & 255) * 3 + (c >> 8 & 255) * 6 + (c & 255)) / 10 > 140 }
/// One word or letter that moves by itself.
#[derive(Clone, Copy)]
struct Bit { o: f64, dx: f64, dy: f64, s: f64, r: f64, /// 1 in the highlight colour, 2 on a box of that colour.
    hi: u8, /// Shows another letter for now.
    odd: bool }
const PUT: Bit = Bit { o: 1.0, dx: 0.0, dy: 0.0, s: 1.0, r: 0.0, hi: 0, odd: false };
/// How piece `i` of `n` stands when the animation is at `x` (0 hidden, 1 in place).
fn bit(a: TextAnimation, x: f64, i: usize, n: usize, size: f64) -> Bit {
    use TextAnimation::*;
    // Pieces follow each other and overlap a little.
    let lead = (n as f64 * 0.5).clamp(1.0, 7.0);
    let k = ((x * (n as f64 - 1.0 + lead) - i as f64) / lead).clamp(0.0, 1.0);
    let e = smooth(k);
    if k >= 1.0 { return PUT; }
    let o = (k * 3.0).min(1.0);
    match a {
        WordPop | LetterPop => Bit { o, s: beyond(k).max(0.01), ..PUT },
        WordBounce | LetterDrop => Bit { o: (k * 5.0).min(1.0), dy: (bounced(k) - 1.0) * size * 1.3, ..PUT },
        WordRise => Bit { o: e, dy: (1.0 - e) * size * 0.8, r: (1.0 - e) * 5.0, ..PUT },
        WordDrop => Bit { o: e, dy: (e - 1.0) * size * 0.9, r: (e - 1.0) * 14.0, ..PUT },
        WordSpin => Bit { o, s: e.max(0.01), r: (e - 1.0) * 160.0, ..PUT },
        LetterSpin => Bit { o, s: e.max(0.01), r: (e - 1.0) * 270.0, ..PUT },
        WordSlam => Bit { o, s: 1.0 + (1.0 - e) * 2.4, ..PUT },
        LetterScatter => Bit { o, dx: chance(i as f64, 1.0) * (1.0 - e) * size * 2.4, dy: chance(i as f64, 2.0) * (1.0 - e) * size * 1.8, r: chance(i as f64, 3.0) * (1.0 - e) * 160.0, s: 1.0 + chance(i as f64, 4.0) * (1.0 - e) * 0.6, ..PUT },
        Scramble => Bit { o: if k > 0.0 { 1.0 } else { 0.0 }, odd: true, ..PUT },
        _ => PUT,
    }
}
fn smooth(x: f64) -> f64 { let x = x.clamp(0.0, 1.0); 1.0 - (1.0 - x).powi(3) }

/// Text whose words or letters move on their own at this moment.
struct Pieces { letters: bool, how: Box<dyn Fn(usize, usize) -> Bit>, seed: f64 }
fn pieces(t: &TextProps, f: f64, xi: f64, xo: f64, words: usize, duration: i64) -> Option<Pieces> {
    use TextAnimation::*;
    let size = t.size;
    let own = |a: TextAnimation| matches!(a, WordPop | WordBounce | WordRise | WordDrop | WordSpin | WordSlam | LetterPop | LetterDrop | LetterSpin | LetterScatter | Scramble | LineRise);
    let letters = |a: TextAnimation| matches!(a, LetterPop | LetterDrop | LetterSpin | LetterScatter | Scramble) && !t.content.chars().any(|c| joins(c) || matches!(c as u32, 0x0600..=0x08FF));
    let (a, x) = if xo < 1.0 && own(t.animation_out) { (t.animation_out, xo) } else if xi < 1.0 && own(t.animation_in) { (t.animation_in, xi) } else if matches!(t.animation_in, WordBox | WordBig) { (t.animation_in, 1.0) } else { return Option::None };
    if a == LineRise { return Some(Pieces { letters: false, seed: 0.0, how: Box::new(move |_, line| { let e = smooth((x * 2.2 - line as f64 * 0.4).clamp(0.0, 1.0)); Bit { o: e, dy: (1.0 - e) * size * 0.9, ..PUT } }) }); }
    if matches!(a, WordBox | WordBig) {
        // Longer words take longer to say.
        let len: Vec<f64> = t.content.split_whitespace().map(|w| w.chars().count() as f64 + 1.5).collect();
        let sum: f64 = len.iter().sum::<f64>().max(1.0);
        let at = (f + 0.5) / duration.max(1) as f64 * sum;
        let (mut now, mut from) = (words.saturating_sub(1), 0.0);
        for (i, l) in len.iter().enumerate() { if at < from + l { now = i; break; } from += l; }
        let since = ((at - from) / sum * duration as f64 / 5.0).clamp(0.0, 1.0);
        return Some(Pieces { letters: false, seed: 0.0, how: Box::new(move |i, _| if i != now { PUT } else if a == WordBox { Bit { hi: 2, s: 1.0 + 0.06 * beyond(since), ..PUT } } else { Bit { hi: 1, s: 1.0 + 0.2 * beyond(since), ..PUT } }) });
    }
    let by = letters(a);
    let total = if by { t.content.chars().filter(|c| !c.is_whitespace()).count() } else { words };
    Some(Pieces { letters: by, seed: (f / 2.0).floor(), how: Box::new(move |i, _| bit(a, x, i, total, size)) })
}
impl Pieces {
    fn draw(&self, t: &TextProps, ls: &[String], x: f64, top: f64, lh: f64, (a, b): (f64, f64), grads: &mut String) -> String {
        let (mut out, mut n) = (String::new(), 0usize);
        let mut boxes = String::new();
        for (li, l) in ls.iter().enumerate() {
            // Marks that only help shaping are added again for each piece.
            let l: String = l.chars().filter(|c| !matches!(c, '\u{2066}' | '\u{2069}')).collect();
            let y = top + li as f64 * lh;
            let mid = y - t.size * 0.35;
            let left = x + bounds(t, &l, t.align).0;
            let fill = t.color2.as_ref().map(|c| { *grads += &format!(r#"<defs><linearGradient id="g{li}" gradientUnits="userSpaceOnUse" x1="0" y1="{:.1}" x2="0" y2="{:.1}"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs>"#, a - mid, b - mid, color(&t.color), color(c)); format!(r#" fill="url(#g{li})""#) }).unwrap_or_default();
            let v: Vec<(usize, char)> = l.char_indices().collect();
            let mut i = 0;
            while i < v.len() {
                if v[i].1.is_whitespace() { i += 1; continue; }
                let mut j = i + 1;
                if !self.letters { while j < v.len() && !v[j].1.is_whitespace() { j += 1; } }
                let (from, to) = (v[i].0, v.get(j).map(|c| c.0).unwrap_or(l.len()));
                let word = &l[from..to];
                let k = (self.how)(n, li);
                n += 1; i = j;
                if k.o <= 0.004 { continue; }
                // The piece keeps exactly the place it has in the finished line.
                let (own, wd) = bounds(t, word, TextAlign::Center);
                let at = left + bounds(t, &l[..to], TextAlign::Center).1 - wd - own;
                let shown = if k.odd { word.chars().enumerate().map(|(q, c)| if c.is_ascii_alphanumeric() { b"ABCDEFGHKLMNPRSTUVXZ0123456789#%&"[((chance(n as f64 + q as f64 * 3.0, self.seed) + 1.0) * 16.4) as usize % 33] as char } else { c }).collect() } else { word.to_string() };
                let paint = match k.hi { 1 => format!(r#" fill="{}""#, color(&t.highlight_color)), 2 => format!(r#" fill="{}""#, if bright(&t.highlight_color) { "#101010" } else { "#ffffff" }), _ => fill.clone() };
                let place = format!(r#"translate({:.2} {:.2}) rotate({:.2}) scale({:.4})"#, at + k.dx, mid + k.dy, k.r, k.s);
                if k.hi == 2 { let p = t.size * 0.16; boxes += &format!(r#"<g transform="{place}"><rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" fill="{}" stroke="none"/></g>"#, own - p, -t.size * 0.56, wd + p * 2.0, t.size * 1.16, t.size * 0.16, color(&t.highlight_color)); }
                out += &format!(r#"<g transform="{place}" fill-opacity="{0:.3}" stroke-opacity="{0:.3}"><text x="0" y="{1:.1}" text-anchor="middle"{paint}{2}>{3}</text></g>"#, k.o, t.size * 0.35, if k.hi == 2 { r#" stroke="none""# } else { "" }, esc(&shaped(&shown)));
            }
        }
        boxes + &out
    }
}

/// SVG for a text layer at clip frame `f`, plus how the layer as a whole moves.
/// Every number in a text at a part of its value, written the way it was: the same decimals, and commas in the same places.
fn counted(s: &str, k: impl Fn(f64) -> f64) -> String {
    let (c, mut out, mut i): (Vec<char>, String, usize) = (s.chars().collect(), String::new(), 0);
    while i < c.len() {
        if !c[i].is_ascii_digit() { out.push(c[i]); i += 1; continue; }
        let a = i;
        while i < c.len() && (c[i].is_ascii_digit() || (matches!(c[i], ',' | '.') && c.get(i + 1).is_some_and(|d| d.is_ascii_digit()))) { i += 1; }
        let raw: String = c[a..i].iter().collect();
        let dot = raw.rfind('.').filter(|_| raw.matches('.').count() == 1);
        let (whole, part) = dot.map(|d| (&raw[..d], raw.len() - d - 1)).unwrap_or((&raw, 0));
        let Ok(v) = raw.replace(',', "").parse::<f64>() else { out += &raw; continue };
        let t = format!("{:.*}", part, k(v));
        let (n, tail) = t.split_once('.').map(|(a, b)| (a.to_string(), format!(".{b}"))).unwrap_or((t.clone(), String::new()));
        // Leading zeros stay, as in 007.
        let digits = whole.chars().filter(|d| d.is_ascii_digit()).count();
        let n = if whole.starts_with('0') && digits > 1 { format!("{n:0>digits$}") } else { n };
        // Places of the commas, counted from the end: 1,00,000 and 100,000 both keep their own.
        let marks: Vec<usize> = whole.chars().rev().scan(0, |q, d| { if d == ',' { Some(Some(*q)) } else { *q += 1; Some(None) } }).flatten().collect();
        let mut r = String::new();
        for (q, d) in n.chars().rev().enumerate() { if q > 0 && marks.contains(&q) { r.push(','); } r.push(d); }
        out.extend(r.chars().rev()); out += &tail;
    }
    out
}
pub fn text_svg(t: &TextProps, w: u32, h: u32, f: f64, duration: i64) -> (String, TextMotion) {
    use TextAnimation::*;
    let part = ((f + 1.0) / t.animation_frames.max(1) as f64).clamp(0.0, 1.0);
    // Counting is a matter of what is written, so the rest works on the text of this moment.
    let now;
    let t = if t.animation_in == CountUp && part < 1.0 { let e = 1.0 - (1.0 - part).powi(3); now = TextProps { content: counted(&t.content, |v| v * e), ..t.clone() }; &now }
        else if t.animation_in == CountDown { let left = 1.0 - (f / duration.max(1) as f64).clamp(0.0, 1.0); now = TextProps { content: counted(&t.content, |v| (v * left - 1e-6).ceil().max(0.0)), ..t.clone() }; &now }
        else { t };
    let unit = w.min(h) as f64 / 1080.0;
    let (vw, vh) = (w as f64 / unit, h as f64 / unit);
    let n = t.animation_frames.max(1) as f64;
    let mut m = TextMotion::REST;
    let mut track = 0.0;
    let ls: Vec<String> = lines(t).iter().map(|l| shaped(l)).collect();
    let total: usize = ls.iter().map(|l| l.chars().count()).sum();
    let words: usize = ls.iter().map(|l| l.split(' ').filter(|w| !w.is_empty()).count()).sum();
    // Per-letter opacity and vertical offset.
    let mut letter: Box<dyn Fn(usize, usize) -> (f64, f64, bool)> = Box::new(|_, _| (1.0, 0.0, false));
    let mut phase = |a: TextAnimation, x: f64| {
        let e = smooth(x);
        match a {
            None => {}
            Fade => m.opacity *= x,
            SlideUp => { m.opacity *= e; m.dy += (1.0 - e) * 90.0; } SlideDown => { m.opacity *= e; m.dy -= (1.0 - e) * 90.0; }
            SlideLeft => { m.opacity *= e; m.dx += (1.0 - e) * 260.0; } SlideRight => { m.opacity *= e; m.dx -= (1.0 - e) * 260.0; }
            Pop => { let k = 1.70158; let y = x - 1.0; m.scale *= (1.0 + (k + 1.0) * y.powi(3) + k * y * y).max(0.01); m.opacity *= (x * 3.0).min(1.0); }
            BlurIn => { m.opacity *= e; m.blur = m.blur.max((1.0 - e) * 40.0); }
            Tracking => { m.opacity *= e; track += (1.0 - e) * t.size * 0.35; }
            Typewriter => { let c = (x * total as f64).ceil() as usize; letter = Box::new(move |i, _| (if i < c { 1.0 } else { 0.0 }, 0.0, false)); }
            WordByWord => letter = Box::new(move |_, w| { let k = smooth(x * (words as f64 + 1.5) - w as f64); (k, (1.0 - k) * 24.0, false) }),
            LetterFade => letter = Box::new(move |i, _| { let k = smooth((x * (total as f64 + 8.0) - i as f64) / 8.0); (k, (1.0 - k) * 14.0, false) }),
            Bounce => { m.opacity *= (x * 5.0).min(1.0); m.dy += (bounced(x) - 1.0) * 420.0; }
            ZoomOut => { m.opacity *= (x * 2.5).min(1.0); m.scale *= 1.0 + (1.0 - e) * 1.8; m.blur = m.blur.max((1.0 - e) * 14.0); }
            Elastic => { m.opacity *= (x * 5.0).min(1.0); m.scale *= (1.0 - (-7.0 * x).exp() * (x * 21.0).cos()).max(0.01); }
            SpinIn => { m.opacity *= (x * 3.0).min(1.0); m.scale *= e.max(0.01); m.turn -= (1.0 - e) * 200.0; }
            FlipIn => { m.opacity *= (x * 4.0).min(1.0); m.wide *= ((1.0 - e) * 4.71).cos().abs().max(0.02); }
            Stretch => { m.opacity *= (x * 2.5).min(1.0); m.wide *= 1.0 + (1.0 - e) * 1.6; m.blur = m.blur.max((1.0 - e) * 10.0); }
            _ => {}
        }
    };
    let xi = ((f + 1.0) / n).clamp(0.0, 1.0);
    let xo = ((duration as f64 - f) / n).clamp(0.0, 1.0);
    if xi < 1.0 { phase(t.animation_in, xi); }
    if xo < 1.0 { phase(t.animation_out, xo); }
    let sec = f / 30.0;
    match t.animation_in {
        Shake => { let q = (f / 2.0).floor(); m.dx += chance(q, 1.0) * t.size * 0.05; m.dy += chance(q, 2.0) * t.size * 0.05; m.turn += chance(q, 3.0) * 1.6; }
        Pulse => m.scale *= 1.0 + 0.09 * (-6.0 * (sec * 1.6).fract()).exp(),
        Float => { m.dy += (sec * 2.1).sin() * 16.0; m.turn += (sec * 1.3).sin() * 1.2; }
        Swing => m.turn += (sec * 3.2).sin() * 5.0,
        Flicker => { let q = (f / 2.0).floor(); m.opacity *= if xi < 1.0 { if chance(q, 5.0) > 0.0 { 1.0 } else { 0.15 } } else if chance((f / 3.0).floor(), 6.0) > 0.82 { 0.45 } else { 1.0 }; }
        _ => {}
    }
    if t.animation_in == Wave { let a = t.size * 0.12; letter = Box::new(move |i, _| (1.0, (f * 0.22 - i as f64 * 0.55).sin() * a, false)); }
    if t.animation_in == Karaoke { let at = (f / duration.max(1) as f64 * words as f64) as usize; letter = Box::new(move |_, w| (1.0, 0.0, w == at)); }

    let lh = t.size * t.line_height;
    let x = match t.align { TextAlign::Center => 0.0, TextAlign::Left => -t.wrap_width / 2.0, TextAlign::Right => t.wrap_width / 2.0 };
    let top = -(ls.len() as f64 - 1.0) / 2.0 * lh + t.size * 0.35;
    let (mut body, mut ci, mut wi) = (String::new(), 0usize, 0usize);
    let (a, b) = (top - t.size * 0.8, top + (ls.len() as f64 - 1.0) * lh + t.size * 0.15);
    let mut grads = String::new();
    let alone = pieces(t, f, xi, xo, words, duration);
    if let Some(p) = &alone { body = p.draw(t, &ls, x, top, lh, (a, b), &mut grads); }
    for (li, l) in ls.iter().enumerate().take(if alone.is_some() { 0 } else { usize::MAX }) {
        let mut spans = String::new();
        let mut run = String::new();
        let mut cur: Option<(i64, i64, bool)> = Option::None;
        let mut last_dy = 0.0;
        let mut flush = |run: &mut String, k: Option<(i64, i64, bool)>| {
            if let Some((o, dy, hi)) = k { if !run.is_empty() {
                let dy = dy as f64 / 10.0;
                spans += &format!(r#"<tspan fill-opacity="{0:.2}" stroke-opacity="{0:.2}" dy="{1:.1}"{2}>{3}</tspan>"#, o as f64 / 50.0, dy - last_dy, if hi { format!(r#" fill="{}""#, color(&t.highlight_color)) } else { String::new() }, esc(run));
                last_dy = dy; run.clear();
            } }
        };
        let mut in_word = false;
        for ch in l.chars() {
            if ch == ' ' { if in_word { wi += 1; in_word = false; } } else { in_word = true; }
            let (o, dy, hi) = letter(ci, wi);
            let k = ((o * 50.0).round() as i64, (dy * 10.0).round() as i64, hi && ch != ' ');
            if cur != Some(k) && (ch != ' ' || cur.is_none()) { flush(&mut run, cur); cur = Some(k); }
            run.push(ch);
            ci += 1;
        }
        if in_word { wi += 1; }
        flush(&mut run, cur);
        body += &format!(r#"<text x="{x:.1}" y="{:.1}">{spans}</text>"#, top + li as f64 * lh);
    }
    let fill = if t.color2.is_some() { "url(#g)".to_string() } else { color(&t.color) };
    let stroke = if t.stroke_width > 0.0 { format!(r#" stroke="{}" stroke-width="{}" stroke-linejoin="round" paint-order="stroke""#, color(&t.stroke_color), t.stroke_width * 2.0) } else { String::new() };
    let grad = t.color2.as_ref().map(|c| format!(r#"<defs><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="0" y1="{a}" x2="0" y2="{b}"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs>"#, color(&t.color), color(c))).unwrap_or_default();
    let bg = t.background.as_ref().map(|c| {
        let wd = ls.iter().map(|l| extent(t, l)).fold(0.0, f64::max);
        let p = t.background_padding;
        let left = match t.align { TextAlign::Center => -wd / 2.0, TextAlign::Left => x, TextAlign::Right => x - wd };
        format!(r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{}" fill="{}" fill-opacity="{}"/>"#, left - p, a - p * 0.5, wd + p * 2.0, b - a + p, t.background_radius, color(c), t.background_opacity.clamp(0.0, 1.0))
    }).unwrap_or_default();
    let (mut behind, mut after) = (String::new(), String::new());
    if matches!(t.animation_in, Marker | Underline) && !ls.is_empty() {
        // Lines are drawn one after another, like with a pen.
        let e = smooth(xi) * ls.len() as f64;
        for (li, l) in lines(t).iter().enumerate() {
            let k = (e - li as f64).clamp(0.0, 1.0);
            let (left, wd) = bounds(t, l, t.align);
            if k <= 0.0 || wd <= 0.0 { continue; }
            let (y, c) = (top + li as f64 * lh, color(&t.highlight_color));
            if t.animation_in == Marker { behind += &format!(r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" fill="{c}" stroke="none"/>"#, x + left - t.size * 0.14, y - t.size * 0.82, (wd + t.size * 0.28) * k, t.size * 1.06, t.size * 0.08); }
            else { after += &format!(r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" fill="{c}" stroke="none"/>"#, x + left, y + t.size * 0.16, wd * k, t.size * 0.09, t.size * 0.045); }
        }
    }
    if t.animation_in == Marker && !behind.is_empty() {
        // Letters under the marker switch to a colour that can be read on it.
        after += &format!(r##"<clipPath id="mk">{behind}</clipPath><g clip-path="url(#mk)"><g {} fill="{}" stroke="none">{body}</g></g>"##, attrs(t, track), if bright(&t.highlight_color) { "#101010" } else { "#ffffff" });
    }
    if t.animation_in == Glitch {
        // Short bursts in which the colours come apart and slices jump.
        let q = (f / 2.0).floor();
        if xi < 1.0 || chance((f / 12.0).floor(), 9.0) > 0.45 {
            let d = t.size * 0.06 * (0.5 + chance(q, 1.0).abs());
            let copy = |c: &str, dx: f64, dy: f64| format!(r#"<g {} fill="{c}" fill-opacity="0.8" stroke="none" transform="translate({dx:.1} {dy:.1})">{body}</g>"#, attrs(t, track));
            behind += &copy("#00f0ff", -d, chance(q, 2.0) * d * 0.5);
            behind += &copy("#ff0055", d, chance(q, 3.0) * d * 0.5);
            m.dx += chance(q, 4.0) * t.size * 0.03;
        }
    }
    // Text that travels through the picture is moved inside it, because it can be larger than the picture.
    let gone = (f / (duration - 1).max(1) as f64).clamp(0.0, 1.0);
    let (tx, ty) = match t.animation_in {
        Ticker => { let wd = ls.iter().map(|l| extent(t, l)).fold(0.0, f64::max); let left = match t.align { TextAlign::Center => -wd / 2.0, TextAlign::Left => x, TextAlign::Right => x - wd }; (vw / 2.0 - left - (vw + wd) * gone, 0.0) }
        Credits => { let tall = ls.len() as f64 * lh; (0.0, (vh + tall) * (0.5 - gone)) }
        _ => (0.0, 0.0),
    };
    (format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{vw}" height="{vh}">{grad}{grads}<g transform="translate({} {})">{bg}{behind}<g {} fill="{fill}"{stroke}>{body}</g>{after}</g></svg>"#, vw / 2.0 + tx, vh / 2.0 + ty, attrs(t, track)), m)
}

#[derive(serde::Serialize)]
pub struct Element { pub id: &'static str, pub name: &'static str, pub category: &'static str, pub width: f64, pub height: f64, pub fill: Option<&'static str>, pub stroke: Option<&'static str>, pub stroke_width: f64, #[serde(skip)] body: &'static str }
const W: Option<&str> = Some("#ffffff");
const fn el(id: &'static str, name: &'static str, category: &'static str, width: f64, height: f64, fill: Option<&'static str>, stroke: Option<&'static str>, stroke_width: f64, body: &'static str) -> Element { Element { id, name, category, width, height, fill, stroke, stroke_width, body } }
/// `{F}` filled+stroked, `{L}` line only, `{S}` solid in the main colour, `{W}`/`{H}`/`{R}` size and radius. Bodies starting with '#' are drawn in a 100x100 box scaled to fit.
pub const ELEMENTS: &[Element] = &[
    el("rectangle", "Rectangle", "shapes", 600.0, 340.0, None, W, 8.0, r#"<rect width="{W}" height="{H}" rx="{R}" {F}/>"#),
    el("circle", "Circle", "shapes", 420.0, 420.0, None, W, 8.0, r#"<ellipse cx="{CX}" cy="{CY}" rx="{CX}" ry="{CY}" {F}/>"#),
    el("ring", "Ring", "shapes", 420.0, 420.0, None, W, 20.0, "#<path d=\"M50 4A46 46 0 1 1 49.99 4\" {L}/>"),
    el("line", "Line", "shapes", 600.0, 10.0, None, W, 8.0, r#"<path d="M0 {CY}H{W}" {L}/>"#),
    el("triangle", "Triangle", "shapes", 420.0, 380.0, None, W, 8.0, r#"<path d="M{CX} 0L{W} {H}H0Z" {F}/>"#),
    el("diamond", "Diamond", "shapes", 400.0, 400.0, None, W, 8.0, r#"<path d="M{CX} 0L{W} {CY}L{CX} {H}L0 {CY}Z" {F}/>"#),
    el("hexagon", "Hexagon", "shapes", 440.0, 400.0, None, W, 8.0, "#<path d=\"M27 6H73L96 50L73 94H27L4 50Z\" {F}/>"),
    el("star", "Star", "shapes", 420.0, 420.0, Some("#ffd60a"), None, 0.0, "#<path d=\"M50 3L62 37L98 38L69 60L79 95L50 74L21 95L31 60L2 38L38 37Z\" {F}/>"),
    el("sparkle", "Sparkle", "shapes", 360.0, 420.0, Some("#ffd60a"), Some("#000000"), 14.0, "#<path d=\"M50 3C54 34 66 46 97 50C66 54 54 66 50 97C46 66 34 54 3 50C34 46 46 34 50 3Z\" {F}/>"),
    el("heart", "Heart", "shapes", 400.0, 380.0, Some("#ff2136"), None, 0.0, "#<path d=\"M50 92C10 62 2 44 4 28C7 6 36 0 50 24C64 0 93 6 96 28C98 44 90 62 50 92Z\" {F}/>"),
    el("arrow", "Arrow", "arrows", 620.0, 160.0, None, W, 14.0, r#"<path d="M0 {CY}H{W}" {L}/><path d="M{AX} 0L{W} {CY}L{AX} {H}" {L}/>"#),
    el("arrow_double", "Double Arrow", "arrows", 620.0, 140.0, None, W, 14.0, r#"<path d="M0 {CY}H{W}" {L}/><path d="M{AX} 0L{W} {CY}L{AX} {H}" {L}/><path d="M{BX} 0L0 {CY}L{BX} {H}" {L}/>"#),
    el("arrow_curved", "Curved Arrow", "arrows", 440.0, 400.0, None, W, 14.0, "#<path d=\"M8 88C10 40 40 18 88 20\" {L}/><path d=\"M66 4L90 20L70 42\" {L}/>"),
    el("arrow_block", "Block Arrow", "arrows", 520.0, 260.0, W, None, 0.0, r#"<path d="M0 {Q1}H{AX}V0L{W} {CY}L{AX} {H}V{Q3}H0Z" {F}/>"#),
    el("chevrons", "Chevrons", "arrows", 400.0, 260.0, None, W, 20.0, "#<path d=\"M12 15L38 50L12 85\" {L}/><path d=\"M37 15L63 50L37 85\" {L}/><path d=\"M62 15L88 50L62 85\" {L}/>"),
    el("cross_lines", "Cross", "arrows", 380.0, 380.0, None, W, 12.0, "#<path d=\"M5 5L95 95\" {L}/><path d=\"M95 5L5 95\" {L}/>"),
    el("frame_thin", "Thin Frame", "frames", 1700.0, 900.0, None, W, 4.0, r#"<rect width="{W}" height="{H}" rx="{R}" {L}/>"#),
    el("frame_corners", "Corner Marks", "frames", 1640.0, 880.0, None, W, 8.0, r#"<path d="M0 90V0H90" {L}/><path d="M{W90} 0H{W}V90" {L}/><path d="M{W} {H90}V{H}H{W90}" {L}/><path d="M90 {H}H0V{H90}" {L}/>"#),
    el("frame_dotted", "Dotted Frame", "frames", 1000.0, 600.0, None, W, 8.0, r#"<rect width="{W}" height="{H}" rx="{R}" {L} stroke-dasharray="2 22" stroke-linecap="round"/>"#),
    el("frame_viewfinder", "Viewfinder", "frames", 1700.0, 900.0, None, W, 5.0, r##"<path d="M0 110V0H110" {L}/><path d="M{W110} 0H{W}V110" {L}/><path d="M{W} {H110}V{H}H{W110}" {L}/><path d="M110 {H}H0V{H110}" {L}/><path d="M{CXm} {CY}H{CXp}M{CX} {CYm}V{CYp}" {L}/><circle cx="60" cy="60" r="14" fill="#ff2136"/>"##),
    el("frame_polaroid", "Photo Card", "frames", 760.0, 900.0, W, None, 0.0, r##"<path fill-rule="evenodd" d="M0 0H{W}V{H}H0ZM40 40V{H170}H{W40}V40Z" {F}/>"##),
    el("grid", "Grid", "overlays", 1920.0, 1080.0, None, W, 1.5, r#"<path d="M{G1} 0V{H}M{G2} 0V{H}M0 {V1}H{W}M0 {V2}H{W}" {L}/>"#),
    el("crosshair", "Crosshair", "overlays", 420.0, 420.0, None, W, 5.0, "#<circle cx=\"50\" cy=\"50\" r=\"34\" {L}/><path d=\"M50 2V34M50 66V98M2 50H34M66 50H98\" {L}/><circle cx=\"50\" cy=\"50\" r=\"1.6\" {S}/>"),
    el("ring_glow", "Glow Ring", "overlays", 460.0, 460.0, None, Some("#8ab4ff"), 10.0, "#<circle cx=\"50\" cy=\"50\" r=\"44\" {L}/>"),
    el("ring_broken", "Orbit Ring", "overlays", 480.0, 480.0, None, W, 6.0, "#<path d=\"M50 6A44 44 0 0 1 94 50\" {L}/><path d=\"M50 94A44 44 0 0 1 6 50\" {L}/><circle cx=\"50\" cy=\"50\" r=\"32\" {L} stroke-dasharray=\"1 4\"/>"),
    el("brush", "Brush Stroke", "overlays", 900.0, 200.0, W, None, 0.0, r#"<path d="M{x1} {y6}C{x2} {y2} {x4} {y4} {x5} {y3}S{x8} {y1} {x9} {y3}L{x8} {y5}C{x7} {y6} {x6} {y5} {x5} {y7}S{x2} {y7} {x1} {y8}Z" {F}/>"#),
    el("bar", "Lower Bar", "overlays", 1920.0, 220.0, Some("#000000"), None, 0.0, r##"<defs><linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{C}" stop-opacity="0"/><stop offset="1" stop-color="{C}" stop-opacity="0.85"/></linearGradient></defs><rect width="{W}" height="{H}" fill="url(#b)"/>"##),
    el("light_spot", "Light Spot", "overlays", 900.0, 900.0, Some("#ffb866"), None, 0.0, r##"<defs><radialGradient id="r"><stop offset="0" stop-color="{C}" stop-opacity="0.9"/><stop offset="0.35" stop-color="{C}" stop-opacity="0.3"/><stop offset="1" stop-color="{C}" stop-opacity="0"/></radialGradient></defs><ellipse cx="{CX}" cy="{CY}" rx="{CX}" ry="{CY}" fill="url(#r)"/>"##),
    el("icon_location", "Location", "icons", 260.0, 320.0, Some("#ff2136"), W, 10.0, "#<path d=\"M50 96C24 62 16 50 16 36A34 34 0 0 1 84 36C84 50 76 62 50 96Z\" {F}/><circle cx=\"50\" cy=\"36\" r=\"12\" fill=\"#fff\"/>"),
    el("icon_play", "Play", "icons", 300.0, 300.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M50 4A46 46 0 1 1 49.9 4ZM40 30L72 50L40 70Z\" {F}/>"),
    el("icon_camera", "Camera", "icons", 320.0, 280.0, None, W, 12.0, "#<path d=\"M6 28H28L36 14H64L72 28H94V86H6Z\" {L}/><circle cx=\"50\" cy=\"56\" r=\"18\" {L}/>"),
    el("icon_check", "Check", "icons", 280.0, 280.0, Some("#23c16b"), None, 0.0, "#<circle cx=\"50\" cy=\"50\" r=\"46\" {F}/><path d=\"M29 52L44 67L72 36\" fill=\"none\" stroke=\"#fff\" stroke-width=\"9\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"),
    el("icon_cross", "No", "icons", 280.0, 280.0, Some("#ff2136"), None, 0.0, "#<circle cx=\"50\" cy=\"50\" r=\"46\" {F}/><path d=\"M33 33L67 67M67 33L33 67\" fill=\"none\" stroke=\"#fff\" stroke-width=\"9\" stroke-linecap=\"round\"/>"),
    el("icon_bell", "Bell", "icons", 280.0, 300.0, Some("#ffd60a"), None, 0.0, "#<path d=\"M50 6C68 6 78 20 78 40C78 62 84 68 92 76H8C16 68 22 62 22 40C22 20 32 6 50 6ZM38 82H62A12 12 0 0 1 38 82Z\" {F}/>"),
    el("icon_search", "Search", "icons", 280.0, 280.0, None, W, 16.0, "#<circle cx=\"42\" cy=\"42\" r=\"30\" {L}/><path d=\"M64 64L92 92\" {L}/>"),
    el("speech", "Speech Bubble", "stickers", 560.0, 400.0, W, None, 0.0, "#<path d=\"M12 8H88A8 8 0 0 1 96 16V62A8 8 0 0 1 88 70H46L24 92V70H12A8 8 0 0 1 4 62V16A8 8 0 0 1 12 8Z\" {F}/>"),
    el("burst", "Burst", "stickers", 460.0, 460.0, Some("#ff2136"), None, 0.0, "#<path d=\"M50 2L59 17L74 7L76 24L93 23L86 39L99 50L86 61L93 77L76 76L74 93L59 83L50 98L41 83L26 93L24 76L7 77L14 61L1 50L14 39L7 23L24 24L26 7L41 17Z\" {F}/>"),
    el("sticker_new", "NEW Tag", "stickers", 420.0, 200.0, Some("#0a6cff"), Some("#000000"), 10.0, r##"<rect x="0" y="0" width="{W}" height="{H}" rx="{CY}" {F}/><text x="{CX}" y="{T}" text-anchor="middle" font-family="Helvetica Neue" font-weight="800" font-size="{FS}" fill="#fff">NEW</text>"##),
    el("sticker_subscribe", "Subscribe", "stickers", 620.0, 170.0, Some("#ff2136"), None, 0.0, r##"<rect width="{W}" height="{H}" rx="24" {F}/><text x="{CX}" y="{T}" text-anchor="middle" font-family="Helvetica Neue" font-weight="800" font-size="{FT}" fill="#fff">SUBSCRIBE</text>"##),
    el("sticker_rec", "REC", "stickers", 320.0, 110.0, Some("#ff2136"), None, 0.0, r##"<circle cx="{CY}" cy="{CY}" r="{Q1}" {F}/><text x="{H}" y="{T}" font-family="Menlo" font-weight="700" font-size="{FS}" fill="#fff">REC</text>"##),
    el("ticks", "Pop Lines", "stickers", 300.0, 220.0, Some("#ffd60a"), None, 0.0, "#<path d=\"M8 30L20 18L48 50L42 56Z\" {F}/><path d=\"M46 6H60L56 40H49Z\" {F}/><path d=\"M88 18L98 30L64 56L59 50Z\" {F}/>"),
];
fn path_len(svg: &str) -> f64 {
    fn walk(g: &usvg::Group, m: &mut f64) { for n in g.children() { match n { usvg::Node::Group(g) => walk(g, m), usvg::Node::Path(p) => { let mut l = 0.0; let mut at = (0.0f32, 0.0f32); let mut st = at; use resvg::tiny_skia::PathSegment::*;
        let d = |a: (f32, f32), b: (f32, f32)| (((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)) as f64).sqrt();
        for s in p.data().segments() { match s { MoveTo(q) => { at = (q.x, q.y); st = at; } LineTo(q) => { l += d(at, (q.x, q.y)); at = (q.x, q.y); } QuadTo(a, b) => { l += (d(at, (a.x, a.y)) + d((a.x, a.y), (b.x, b.y)) + d(at, (b.x, b.y))) / 2.0; at = (b.x, b.y); } CubicTo(a, b, c) => { l += (d(at, (a.x, a.y)) + d((a.x, a.y), (b.x, b.y)) + d((b.x, b.y), (c.x, c.y)) + d(at, (c.x, c.y))) / 2.0; at = (c.x, c.y); } Close => { l += d(at, st); at = st; } } }
        *m = m.max(l); } _ => {} } } }
    let mut m = 0.0; if let Ok(t) = tree(svg) { walk(t.root(), &mut m); } m
}
pub fn shape_svg(s: &ShapeProps, w: u32, h: u32, f: f64) -> Result<String> {
    let e = ELEMENTS.iter().find(|e| e.id == s.kind).ok_or_else(|| KeoError::NotFound(format!("element {}. Available: {}", s.kind, ELEMENTS.iter().map(|e| e.id).collect::<Vec<_>>().join(", "))))?;
    let unit = w.min(h) as f64 / 1080.0;
    let (vw, vh, sw, sh) = (w as f64 / unit, h as f64 / unit, s.width.max(1.0), s.height.max(1.0));
    let boxed = e.body.starts_with('#');
    let k = if boxed { sw.min(sh) / 100.0 } else { 1.0 };
    let main = s.fill.as_deref().or(s.stroke.as_deref()).map(color).unwrap_or("#ffffff".into());
    let build = |dash: Option<(f64, f64)>| {
        let st = s.stroke.as_ref().filter(|_| s.stroke_width > 0.0).map(|c| format!(r#"stroke="{}" stroke-width="{:.2}" stroke-linejoin="round" stroke-linecap="round"{}"#, color(c), s.stroke_width / k, dash.map(|(a, b)| format!(r#" stroke-dasharray="{a:.1} {b:.1}""#)).unwrap_or_default())).unwrap_or_else(|| r#"stroke="none""#.into());
        let fade = dash.map(|(a, b)| a / b).unwrap_or(1.0);
        let mut b = e.body.trim_start_matches('#').replace("{F}", &format!(r#"fill="{}" fill-opacity="{fade:.2}" {st}"#, s.fill.as_deref().map(color).unwrap_or("none".into()))).replace("{L}", &format!(r#"fill="none" {st}"#)).replace("{S}", &format!(r#"fill="{main}""#)).replace("{C}", &main);
        // A dashed element that is being drawn on would otherwise declare the attribute twice.
        if dash.is_some() { for d in [r#" stroke-dasharray="2 22" stroke-linecap="round""#, r#" stroke-dasharray="1 4""#] { b = b.replace(d, ""); } }
        else { b = b.replace(r#"stroke-linecap="round" stroke-dasharray="2 22" stroke-linecap="round""#, r#"stroke-linecap="round" stroke-dasharray="2 22""#); }
        for (n, v) in [("{W}", sw), ("{H}", sh), ("{R}", s.corner_radius), ("{CX}", sw / 2.0), ("{CY}", sh / 2.0), ("{AX}", sw - sh * 0.6), ("{BX}", sh * 0.6), ("{Q1}", sh * 0.28), ("{Q3}", sh * 0.72), ("{W90}", sw - 90.0), ("{H90}", sh - 90.0), ("{W110}", sw - 110.0), ("{H110}", sh - 110.0), ("{CXm}", sw / 2.0 - 36.0), ("{CXp}", sw / 2.0 + 36.0), ("{CYm}", sh / 2.0 - 36.0), ("{CYp}", sh / 2.0 + 36.0), ("{H170}", sh - 170.0), ("{W40}", sw - 40.0), ("{G1}", sw / 3.0), ("{G2}", sw * 2.0 / 3.0), ("{V1}", sh / 3.0), ("{V2}", sh * 2.0 / 3.0), ("{T}", sh * 0.69), ("{FS}", sh * 0.55), ("{FT}", sh * 0.5)] { b = b.replace(n, &format!("{v:.2}")); }
        for i in 1..10 { b = b.replace(&format!("{{x{i}}}"), &format!("{:.1}", sw * i as f64 / 10.0)).replace(&format!("{{y{i}}}"), &format!("{:.1}", sh * i as f64 / 9.0)); }
        let (tw, th) = if boxed { (100.0 * k, 100.0 * k) } else { (sw, sh) };
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{vw}" height="{vh}"><g transform="translate({:.2} {:.2}) scale({k:.4})">{b}</g></svg>"#, (vw - tw) / 2.0, (vh - th) / 2.0)
    };
    let to = s.draw_to.clamp(0.0, 1.0);
    if to <= 0.0 { return Ok(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{vw}" height="{vh}"/>"#)); }
    if (s.draw_on > 0 && f < s.draw_on as f64) || to < 1.0 {
        // The whole outline needs a little extra, so that its ends meet; a part of it has to be exact.
        let l = path_len(&build(None)).max(1.0) * if to < 1.0 { 1.0 } else { 1.02 };
        let k = if s.draw_on > 0 { smooth(((f + 1.0) / s.draw_on as f64).min(1.0)) } else { 1.0 };
        return Ok(build(Some((k * l * to, l * 1.02))));
    }
    Ok(build(None))
}
#[cfg(test)]
mod shaping {
    use super::*;
    #[test]
    fn numbers_count_in_their_own_style() {
        assert_eq!(counted("₹1,00,000+", |v| v), "₹1,00,000+");
        assert_eq!(counted("₹1,00,000+", |v| v * 0.5), "₹50,000+");
        assert_eq!(counted("4.8 of 5", |v| v * 0.5), "2.4 of 2");
        assert_eq!(counted("007", |v| v * 0.5), "004");
        assert_eq!(counted("1,250 users, 75%", |v| v * 0.1), "125 users, 8%");
        assert_eq!(counted("வணக்கம் 10", |_| 0.0), "வணக்கம் 0");
    }
    #[test]
    fn joined_scripts_get_their_own_turn() {
        assert_eq!(shaped("Hello"), "Hello");
        assert_eq!(shaped("வணக்கம் நண்பா"), "வணக்கம் நண்பா");
        assert_eq!(shaped("KEO से नमस्ते!"), "KEO \u{2066}से नमस्ते\u{2069}!");
        assert_eq!(shaped("நான் YouTube பார்க்கிறேன்"), "\u{2066}நான்\u{2069} YouTube \u{2066}பார்க்கிறேன்\u{2069}");
        assert_eq!(shaped(&shaped("KEO से")), shaped("KEO से"));
    }
    #[test]
    #[cfg(target_os = "macos")]
    fn vowel_signs_do_not_lie_on_the_next_letter() {
        for (font, both, a, b) in [("Tamil Sangam MN", "நாநா", "நா", "நா"), ("Kohinoor Devanagari", "काका", "का", "का"), ("Malayalam Sangam MN", "പോപോ", "പോ", "പോ"), ("Kohinoor Bangla", "কোকো", "কো", "কো"), ("Noto Sans Kannada", "ಚಾಚಾ", "ಚಾ", "ಚಾ")] {
            let t = TextProps { font: font.into(), ..Default::default() };
            assert!(extent(&t, both) > (extent(&t, a) + extent(&t, b)) * 0.97, "{font}: {} {}", extent(&t, both), extent(&t, a));
        }
    }
    #[test]
    #[cfg(target_os = "macos")]
    fn a_word_is_as_wide_beside_english_as_alone() {
        for (font, w) in [("Tamil Sangam MN", "விலிருந்து"), ("Kohinoor Devanagari", "नमस्ते")] {
            let t = TextProps { font: font.into(), ..Default::default() };
            let (alone, both, english) = (extent(&t, w), extent(&t, &format!("A{w}A")), extent(&t, "A"));
            assert!((both - alone - english * 2.0).abs() < t.size * 0.35, "{font}: {alone} {both} {english}");
        }
    }
}
