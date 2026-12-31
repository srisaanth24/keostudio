//! Titles, captions and elements. Everything is generated as SVG and rasterised at the exact output size, so it is always sharp.
use keo_core::{KeoError, Result};
use keo_timeline::{Dash, ShapeProps, TextAlign, TextAnimation, TextProps};
use resvg::{tiny_skia::{Pixmap, Transform as Tf}, usvg::{self, fontdb}};
use parking_lot::Mutex;
use std::{collections::HashMap, sync::{Arc, OnceLock}};

static FONTS: parking_lot::RwLock<Option<Arc<fontdb::Database>>> = parking_lot::RwLock::new(None);
/// Whether the computer's fonts have been read. The first time takes a while, most of all on Windows.
pub fn fonts_ready() -> bool { FONTS.read().is_some() }
pub fn fonts() -> Arc<fontdb::Database> {
    if let Some(f) = FONTS.read().as_ref() { return f.clone(); }
    let mut w = FONTS.write();
    w.get_or_insert_with(|| { let mut d = fontdb::Database::new(); d.load_system_fonts(); let u = font_folder(); let _ = std::fs::create_dir_all(&u); d.load_fonts_dir(u); Arc::new(d) }).clone()
}
/// Where fonts the user added are kept.
pub fn font_folder() -> std::path::PathBuf { keo_core::data_dir().join("fonts") }
/// Add a font file without a restart. The fonts that are there keep their numbers, so nothing drawn before changes.
pub fn add_font(file: &std::path::Path) -> Result<()> {
    let mut d = (*fonts()).clone(); let n = d.len();
    d.load_font_file(file)?;
    if d.len() == n { return Err(KeoError::Invalid("That font could not be read".into())); }
    *FONTS.write() = Some(Arc::new(d)); Ok(())
}
/// The families the user added, each with its files. Fonts of the system are not theirs to pass on.
pub fn own_fonts() -> Vec<(String, std::path::PathBuf)> {
    let home = font_folder(); let mut v = vec![];
    for f in fonts().faces() {
        let p = match &f.source { fontdb::Source::File(p) => p.clone(), fontdb::Source::SharedFile(p, _) => p.clone(), _ => continue };
        if p.starts_with(&home) { for n in &f.families { v.push((n.0.clone(), p.clone())); } }
    }
    v.sort(); v.dedup(); v
}
pub fn font_families() -> Vec<String> {
    let mut v: Vec<String> = fonts().faces().filter_map(|f| f.families.first().map(|x| x.0.clone())).filter(|n| !n.starts_with('.')).collect();
    v.sort_by_key(|s| s.to_lowercase()); v.dedup(); v
}
/// Colour emoji live between these, apart from a few older signs that also exist as plain ones.
fn is_emoji(c: char) -> bool { matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0x2300..=0x23FF | 0xFE0F | 0x200D | 0x20E3) }
/// The font for a letter the chosen one lacks. Emoji come from the emoji font, and never from the font of empty boxes that stands for unknown letters.
fn stand_in(c: char, used: &[fontdb::ID], db: &mut Arc<fontdb::Database>) -> Option<fontdb::ID> {
    static S: OnceLock<(Option<fontdb::ID>, Vec<fontdb::ID>)> = OnceLock::new();
    let (emoji, boxes) = S.get_or_init(|| {
        let named = |f: &fontdb::FaceInfo, k: &str| f.families.iter().any(|n| n.0.to_lowercase().contains(k));
        (["apple color emoji", "segoe ui emoji", "emoji"].iter().find_map(|k| fonts().faces().find(|f| named(f, k)).map(|f| f.id)), fonts().faces().filter(|f| named(f, "lastresort")).map(|f| f.id).collect())
    });
    if let Some(e) = emoji { if is_emoji(c) && !used.contains(e) { return Some(*e); } }
    let mut skip = used.to_vec(); skip.extend(boxes);
    // Plain, even faces suit titles best. Without one of them, any font that has the letter will do.
    const PLAIN: [&str; 8] = ["sangam mn", "nirmala", "kohinoor", "noto sans", "geeza pro", "pingfang", "hiragino sans", "segoe ui"];
    let has = |id: fontdb::ID| fonts().with_face_data(id, |d, i| rustybuzz::ttf_parser::Face::parse(d, i).ok().and_then(|f| f.glyph_index(c)).is_some()) == Some(true);
    let id = PLAIN.iter().find_map(|k| fonts().faces().find(|f| !skip.contains(&f.id) && f.families.iter().any(|n| n.0.to_lowercase().contains(k)) && has(f.id)).map(|f| f.id)).or_else(|| usvg::FontResolver::default_fallback_selector()(c, &skip, db))?;
    // The same family in the weight of the title.
    let all = fonts(); let (base, found) = (all.face(*used.first()?)?, all.face(id)?);
    let name = &found.families.first()?.0;
    all.faces().filter(|f| !skip.contains(&f.id) && f.families.first().is_some_and(|n| &n.0 == name)).min_by_key(|f| ((f.style != fontdb::Style::Normal) as i32 * 1000) + (f.weight.0 as i32 - base.weight.0 as i32).abs()).map(|f| f.id).filter(|i| has(*i)).or(Some(id))
}
fn options() -> usvg::Options<'static> {
    usvg::Options { fontdb: fonts().clone(), font_family: if cfg!(windows) { "Arial".into() } else { "Helvetica Neue".into() },
        font_resolver: usvg::FontResolver { select_font: usvg::FontResolver::default_font_selector(), select_fallback: Box::new(stand_in) },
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
    format!(r#"font-family="{}, {}" font-size="{}" font-weight="{}" font-style="{}" text-decoration="{}" letter-spacing="{:.2}" text-anchor="{}" xml:space="preserve""#, esc(&t.font), fallback(&t.font), t.size, t.weight, if t.italic { "italic" } else { "normal" }, match (t.underline && t.curve == 0.0, t.strike && t.curve == 0.0) { (true, true) => "underline line-through", (true, false) => "underline", (false, true) => "line-through", _ => "none" }, t.tracking + extra_tracking,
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
/// Whether a word is one of those that stand out. Signs around it and capitals do not matter.
fn stands_out(t: &TextProps, word: &str) -> bool {
    if t.accent.is_empty() { return false; }
    let bare = |s: &str| s.chars().filter(|c| !matches!(c, '\u{2066}' | '\u{2069}')).collect::<String>().trim_matches(|c: char| !c.is_alphanumeric() && !joins(c)).to_lowercase();
    let w = bare(word);
    !w.is_empty() && t.accent.iter().any(|a| bare(a) == w)
}
/// Letters without a filling carry their colour in the outline.
fn ink(t: &TextProps, paint: &str) -> String { if t.hollow { format!(r#" stroke="{paint}""#) } else { format!(r#" fill="{paint}""#) } }
/// A gradient through a box, turned by the chosen angle.
fn gradient(t: &TextProps, id: &str, to: &str, (x, y, w, h): (f64, f64, f64, f64)) -> String {
    let (s, c) = t.gradient_angle.to_radians().sin_cos();
    let (cx, cy, l) = (x + w / 2.0, y + h / 2.0, (s.abs() * w + c.abs() * h) / 2.0);
    format!(r#"<defs><linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs>"#, cx - s * l, cy - c * l, cx + s * l, cy + c * l, color(&t.color), color(to))
}
/// The circle that bent text runs along.
#[derive(Clone, Copy)]
struct Bow { r: f64, cy: f64, mid: f64, half: f64, up: bool }
impl Bow {
    fn new(t: &TextProps, wide: f64) -> Option<Self> {
        if t.curve.abs() < 0.5 || wide <= 0.0 { return None; }
        let a = t.curve.abs().min(100.0) / 100.0 * std::f64::consts::TAU * 0.96;
        let (r, up) = ((wide / a).max(t.size * 0.4), t.curve > 0.0);
        // Half the height of the bow, so the text stays in the middle of its place.
        let half = r * (1.0 - (a / 2.0).cos()) / 2.0;
        let mid = t.size * 0.35;
        Some(Self { r, up, mid, half, cy: mid + if up { r - half } else { half - r } })
    }
    /// Distance from the middle of the circle to a height that belongs to straight text.
    fn at(&self, y: f64) -> f64 { (self.r + if self.up { self.mid - y } else { y - self.mid }).max(4.0) }
    /// The box the bent text fills, for `tall` pixels of lines.
    fn room(&self, wide: f64, tall: f64) -> (f64, f64, f64, f64) { let a = (wide / self.r / 2.0).min(std::f64::consts::PI); let w = if a >= std::f64::consts::FRAC_PI_2 { self.r } else { self.r * a.sin() } + tall / 2.0; (-w, -self.half - tall / 2.0, w * 2.0, self.half * 2.0 + tall) }
    /// Place and turn of something that would stand at `x`, `y` on a straight line.
    fn put(&self, x: f64, y: f64) -> (f64, f64, f64) { let r = self.at(y); self.turn(x / r, r) }
    fn turn(&self, f: f64, r: f64) -> (f64, f64, f64) { (r * f.sin(), if self.up { self.cy - r * f.cos() } else { self.cy + r * f.cos() }, f.to_degrees() * if self.up { 1.0 } else { -1.0 }) }
    /// The whole circle for a baseline, starting opposite the text so its middle is half way.
    fn path(&self, y: f64) -> String { let r = self.at(y); let from = if self.up { self.cy + r } else { self.cy - r }; format!("M0 {from:.2}A{r:.2} {r:.2} 0 1 {} 0.02 {from:.2}", self.up as u8) }
    /// A band behind the text from `x0` to `x1`.
    fn band(&self, x0: f64, x1: f64, y: f64, base: f64) -> String { let (k, r) = (self.at(base), self.at(y)); let ((a, b, _), (c, d, _)) = (self.turn(x0 / k, r), self.turn(x1 / k, r)); format!("M{a:.1} {b:.1}A{r:.1} {r:.1} 0 {} {} {c:.1} {d:.1}", ((x1 - x0) / k > std::f64::consts::PI) as u8, self.up as u8) }
}
/// One word or letter that moves by itself.
#[derive(Clone, Copy)]
struct Bit { o: f64, dx: f64, dy: f64, s: f64, r: f64, /// Width on its own, for turning and stretching.
    w: f64, /// 1 in the highlight colour, 2 on a box of that colour.
    hi: u8, /// Shows another letter for now.
    odd: bool }
const PUT: Bit = Bit { o: 1.0, dx: 0.0, dy: 0.0, s: 1.0, r: 0.0, w: 1.0, hi: 0, odd: false };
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
        WordSlide => Bit { o: e, dx: (1.0 - e) * size * 3.2, ..PUT },
        WordSwing => { let v = (1.0 - k) * (-3.0 * k).exp(); Bit { o, dy: -v * size * 0.35, r: v * 48.0 * (k * 13.0).cos(), ..PUT } }
        WordSides => { let w = if i % 2 == 0 { -1.0 } else { 1.0 }; Bit { o: e, dx: w * (1.0 - e) * size * 4.5, r: w * (1.0 - e) * 12.0, ..PUT } }
        LetterZoom => Bit { o: e, s: 1.0 + (1.0 - e) * 3.4, ..PUT },
        LetterRise => Bit { o: (k * 1.6).min(1.0), dy: (1.0 - e) * size * 0.75, s: 0.7 + 0.3 * e, ..PUT },
        LetterRandom => { let at = (chance(i as f64, 7.0) + 1.0) / 2.0 * 0.75; let v = smooth((x - at) / 0.25); Bit { o: v, s: 0.85 + 0.15 * v, ..PUT } }
        LetterTwirl => { let g = (1.0 - e) * 4.2 + i as f64 * 0.4 * (1.0 - e); Bit { o, dx: (1.0 - e) * size * 1.7 * g.cos(), dy: (1.0 - e) * size * 1.7 * g.sin(), r: (1.0 - e) * 220.0, s: e.max(0.01), ..PUT } }
        LetterElastic => Bit { o: (k * 6.0).min(1.0), s: (1.0 - (-5.0 * k).exp() * (k * 19.0).cos() * (1.0 - k)).max(0.01), ..PUT },
        WordFlip | LetterFlip => Bit { o: (k * 6.0).min(1.0), w: { let v = ((1.0 - e) * 4.712).cos(); if v.abs() < 0.02 { 0.02 } else { v.abs() } }, s: 1.0 + 0.18 * (1.0 - e), ..PUT },
        WordCascade => Bit { o, dx: (e - 1.0) * size * 1.5, dy: (e - 1.0) * size * 1.7, r: (1.0 - e) * 24.0, ..PUT },
        WordRumble => { let v = (1.0 - k) * (1.0 - k); let q = k * 30.0 + i as f64; Bit { o: (k * 6.0).min(1.0), dx: (q * 2.3).sin() * v * size * 0.35, dy: (q * 3.1).cos() * v * size * 0.35, s: 1.0 + 0.9 * v, ..PUT } }
        LetterStretch => Bit { o, w: 1.0 + (1.0 - e) * 4.0, ..PUT },
        LetterZip => Bit { o, dy: if i % 2 == 0 { -1.0 } else { 1.0 } * (1.0 - e) * size * 1.3, ..PUT },
        LetterMagnet => { let v = i as f64 - (n as f64 - 1.0) / 2.0; let g = smooth(x); Bit { o: (x * 4.0).min(1.0), dx: -v * size * 0.5 * (1.0 - g) + v.signum() * size * 0.3 * (g * std::f64::consts::PI).sin(), s: 0.7 + 0.3 * g, ..PUT } }
        LetterSlide => Bit { o: e, dx: (1.0 - e) * size * 2.2, r: (1.0 - e) * 14.0, ..PUT },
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
    let own = |a: TextAnimation| matches!(a, WordPop | WordBounce | WordRise | WordDrop | WordSpin | WordSlam | WordSlide | WordSwing | WordSides | WordFlip | WordCascade | WordRumble | LetterFlip | LetterStretch | LetterZip | LetterMagnet | LetterSlide | LetterPop | LetterDrop | LetterSpin | LetterScatter | Scramble | LetterZoom | LetterRise | LetterRandom | LetterTwirl | LetterElastic | LineRise);
    let letters = |a: TextAnimation| matches!(a, LetterPop | LetterDrop | LetterSpin | LetterScatter | Scramble | LetterZoom | LetterRise | LetterRandom | LetterTwirl | LetterElastic | LetterFlip | LetterStretch | LetterZip | LetterMagnet | LetterSlide | Jelly | Tremble | TurnLoop) && !t.content.chars().any(|c| joins(c) || matches!(c as u32, 0x0600..=0x08FF));
    let (a, x) = if xo < 1.0 && own(t.animation_out) { (t.animation_out, xo) } else if xi < 1.0 && own(t.animation_in) { (t.animation_in, xi) } else if matches!(t.animation_in, WordBox | WordBig | Jelly | Tremble | TurnLoop) { (t.animation_in, 1.0) } else { return Option::None };
    if a == LineRise { return Some(Pieces { letters: false, seed: 0.0, how: Box::new(move |_, line| { let e = smooth((x * 2.2 - line as f64 * 0.4).clamp(0.0, 1.0)); Bit { o: e, dy: (1.0 - e) * size * 0.9, ..PUT } }) }); }
    // These never come to rest, and every letter has its own moment.
    if matches!(a, Jelly | Tremble | TurnLoop) {
        return Some(Pieces { letters: letters(a), seed: 0.0, how: Box::new(move |i, _| { let i = i as f64; match a {
            Jelly => { let q = f * 0.21 - i * 0.7; Bit { w: 1.0 + 0.16 * q.sin(), s: 1.0 - 0.07 * q.sin(), dy: -0.05 * size * q.cos(), ..PUT } }
            Tremble => { let q = (f / 2.0).floor(); Bit { dx: chance(i, q) * size * 0.035, dy: chance(i + 40.0, q) * size * 0.045, r: chance(i + 80.0, q) * 5.0, ..PUT } }
            _ => { let q = (f * 0.014 - i * 0.06).rem_euclid(1.0); let v = if q < 0.3 { (smooth(q / 0.3) * std::f64::consts::TAU).cos().abs().max(0.03) } else { 1.0 }; Bit { w: v, ..PUT } }
        } }) });
    }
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
    fn draw(&self, t: &TextProps, ls: &[String], x: f64, top: f64, lh: f64, frame: (f64, f64, f64, f64), arc: Option<Bow>, grads: &mut String) -> String {
        let (mut out, mut n) = (String::new(), 0usize);
        let mut boxes = String::new();
        for (li, l) in ls.iter().enumerate() {
            // Marks that only help shaping are added again for each piece.
            let l: String = l.chars().filter(|c| !matches!(c, '\u{2066}' | '\u{2069}')).collect();
            let y = top + li as f64 * lh;
            let mid = y - t.size * 0.35;
            let left = if arc.is_some() { bounds(t, &l, TextAlign::Center).0 } else { x + bounds(t, &l, t.align).0 };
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
                let whole = { let a = l[..from].rfind(char::is_whitespace).map(|q| q + l[q..].chars().next().map_or(1, char::len_utf8)).unwrap_or(0); let b = l[from..].find(char::is_whitespace).map(|q| q + from).unwrap_or(l.len()); &l[a..b] };
                let paint = match k.hi { 0 if stands_out(t, whole) => ink(t, &color(&t.highlight_color)), 0 => t.color2.as_ref().map(|c| { let id = format!("g{li}_{n}"); *grads += &gradient(t, &id, c, (frame.0 - at, frame.1 - mid, frame.2, frame.3)); ink(t, &format!("url(#{id})")) }).unwrap_or_default(), 1 => ink(t, &color(&t.highlight_color)), 2 => format!(r#" fill="{}""#, if bright(&t.highlight_color) { "#101010" } else { "#ffffff" }), _ => String::new() };
                let (px, py, turn) = arc.map(|c| c.put(at, mid)).unwrap_or((at, mid, 0.0));
                let place = format!(r#"translate({:.2} {:.2}) rotate({:.2}) scale({:.4} {:.4})"#, px + k.dx, py + k.dy, k.r + turn, k.s * k.w, k.s);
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
        Breathe => m.scale *= 1.0 + 0.06 * (sec * 2.2).sin(),
        Heartbeat => { let q = (sec * 1.15).fract(); let b = |t: f64| if t < 0.0 { 0.0 } else { (t * 24.0).min(1.0) * (-t * 11.0).exp() }; m.scale *= 1.0 + 0.24 * b(q) + 0.17 * b(q - 0.22); }
        SlowZoom => m.scale *= 1.0 + 0.28 * (f / duration.max(1) as f64).clamp(0.0, 1.0),
        Drift => m.dx += t.size * 1.1 * ((f / duration.max(1) as f64).clamp(0.0, 1.0) - 0.5),
        Blink => m.opacity *= if (sec * 1.5).fract() < 0.6 { 1.0 } else { 0.0 },
        Spread => track += t.size * 0.22 * (f / duration.max(1) as f64).clamp(0.0, 1.0),
        Flicker => { let q = (f / 2.0).floor(); m.opacity *= if xi < 1.0 { if chance(q, 5.0) > 0.0 { 1.0 } else { 0.15 } } else if chance((f / 3.0).floor(), 6.0) > 0.82 { 0.45 } else { 1.0 }; }
        _ => {}
    }
    if t.animation_in == Wave { let a = t.size * 0.12; letter = Box::new(move |i, _| (1.0, (f * 0.22 - i as f64 * 0.55).sin() * a, false)); }
    if t.animation_in == Hop { let a = t.size * 0.32; letter = Box::new(move |i, _| { let q = (f * 0.05 - i as f64 * 0.07).rem_euclid(1.0); (1.0, if q < 0.28 { -(q / 0.28 * std::f64::consts::PI).sin() * a } else { 0.0 }, false) }); }
    if t.animation_in == Karaoke { let at = (f / duration.max(1) as f64 * words as f64) as usize; letter = Box::new(move |_, w| (1.0, 0.0, w == at)); }

    let lh = t.size * t.line_height;
    let x = match t.align { TextAlign::Center => 0.0, TextAlign::Left => -t.wrap_width / 2.0, TextAlign::Right => t.wrap_width / 2.0 };
    let top = -(ls.len() as f64 - 1.0) / 2.0 * lh + t.size * 0.35;
    let (mut body, mut ci, mut wi) = (String::new(), 0usize, 0usize);
    let (a, b) = (top - t.size * 0.8, top + (ls.len() as f64 - 1.0) * lh + t.size * 0.15);
    let mut grads = String::new();
    let wide = if t.curve != 0.0 || t.background.is_some() || (t.color2.is_some() && t.gradient_angle != 0.0) { ls.iter().map(|l| extent(t, l)).fold(0.0, f64::max) } else { 0.0 };
    let arc = Bow::new(t, wide);
    let edge = if arc.is_some() { -wide / 2.0 } else { match t.align { TextAlign::Center => -wide / 2.0, TextAlign::Left => x, TextAlign::Right => x - wide } };
    let frame = match arc { Some(c) => c.room(wide, b - a), Option::None => (edge, a, wide, b - a) };
    let alone = pieces(t, f, xi, xo, words, duration);
    if let Some(p) = &alone { body = p.draw(t, &ls, x, top, lh, frame, arc, &mut grads); }
    let marked: Vec<bool> = ls.iter().flat_map(|l| l.split(' ').filter(|w| !w.is_empty())).map(|w| stands_out(t, w)).collect();
    for (li, l) in ls.iter().enumerate().take(if alone.is_some() { 0 } else { usize::MAX }) {
        let mut spans = String::new();
        let mut run = String::new();
        let mut cur: Option<(i64, i64, bool)> = Option::None;
        let mut last_dy = 0.0;
        let mut flush = |run: &mut String, k: Option<(i64, i64, bool)>| {
            if let Some((o, dy, hi)) = k { if !run.is_empty() {
                let dy = dy as f64 / 10.0;
                spans += &format!(r#"<tspan fill-opacity="{0:.2}" stroke-opacity="{0:.2}" dy="{1:.1}"{2}>{3}</tspan>"#, o as f64 / 50.0, dy - last_dy, if hi { ink(t, &color(&t.highlight_color)) } else { String::new() }, esc(run));
                last_dy = dy; run.clear();
            } }
        };
        let mut in_word = false;
        for ch in l.chars() {
            if ch == ' ' { if in_word { wi += 1; in_word = false; } } else { in_word = true; }
            let (o, dy, hi) = letter(ci, wi);
            let k = ((o * 50.0).round() as i64, (dy * 10.0).round() as i64, (hi || marked.get(wi).copied().unwrap_or(false)) && ch != ' ');
            if cur != Some(k) && (ch != ' ' || cur.is_none()) { flush(&mut run, cur); cur = Some(k); }
            run.push(ch);
            ci += 1;
        }
        if in_word { wi += 1; }
        flush(&mut run, cur);
        let y = top + li as f64 * lh;
        body += &match arc { Some(c) => { grads += &format!(r#"<defs><path id="c{li}" d="{}"/></defs>"#, c.path(y)); format!(r##"<text text-anchor="middle"><textPath href="#c{li}" startOffset="50%">{spans}</textPath></text>"##) } Option::None => format!(r#"<text x="{x:.1}" y="{y:.1}">{spans}</text>"#) };
    }
    let main = if t.color2.is_some() { "url(#g)".to_string() } else { color(&t.color) };
    let fill = if t.hollow { "none".to_string() } else { main.clone() };
    let stroke = if t.hollow { format!(r#" stroke="{}" stroke-width="{:.1}" stroke-linejoin="round""#, if t.stroke_width > 0.0 { color(&t.stroke_color) } else { main.clone() }, if t.stroke_width > 0.0 { t.stroke_width } else { (t.size * 0.025).max(1.5) }) } else if t.stroke_width > 0.0 { format!(r#" stroke="{}" stroke-width="{}" stroke-linejoin="round" paint-order="stroke""#, color(&t.stroke_color), t.stroke_width * 2.0) } else { String::new() };
    let grad = t.color2.as_ref().map(|c| gradient(t, "g", c, frame)).unwrap_or_default();
    // Something behind every line, straight or bent with it: from the left edge, how wide, its middle and its height.
    let behind_lines = |paint: &str, more: &str, pad: f64, up: f64, tall: f64, round: f64| -> String {
        lines(t).iter().enumerate().map(|(li, l)| {
            let (left, wd) = bounds(t, l, if arc.is_some() { TextAlign::Center } else { t.align });
            if wd <= 0.0 { return String::new(); }
            let (x0, y) = (if arc.is_some() { left } else { x + left } - pad, top + li as f64 * lh - up);
            match arc { Some(c) => format!(r#"<path d="{}" fill="none" stroke="{paint}" stroke-width="{tall:.1}" stroke-linecap="{}"{more}/>"#, c.band(x0, x0 + wd + pad * 2.0, y + tall / 2.0, top + li as f64 * lh), if round > tall * 0.3 { "round" } else { "butt" }),
                Option::None => format!(r#"<rect x="{x0:.1}" y="{y:.1}" width="{:.1}" height="{tall:.1}" rx="{round:.1}" fill="{paint}"{more}/>"#, wd + pad * 2.0) }
        }).collect()
    };
    let bg = t.background.as_ref().map(|c| {
        let p = t.background_padding;
        let line = if t.background_stroke > 0.0 { format!(r#" stroke="{}" stroke-width="{:.1}""#, color(&t.background_stroke_color), t.background_stroke) } else { String::new() };
        let o = t.background_opacity.clamp(0.0, 1.0);
        if t.background_lines || arc.is_some() { let more = if arc.is_some() { format!(r#" stroke-opacity="{o}""#) } else { format!(r#" fill-opacity="{o}"{line}"#) }; return behind_lines(&color(c), &more, p, t.size * 0.8 + p * 0.5, t.size * 0.95 + p, t.background_radius); }
        format!(r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{}" fill="{}" fill-opacity="{o}"{line}/>"#, edge - p, a - p * 0.5, wide + p * 2.0, b - a + p, t.background_radius, color(c))
    }).unwrap_or_default();
    let (mut behind, mut after) = (String::new(), String::new());
    let pen = t.marker.as_ref().map(|c| { let (k, tall) = (t.marker_height.clamp(0.05, 1.0), t.size * 1.06); behind_lines(&color(c), "", t.size * 0.12, t.size * 0.82 - tall * (1.0 - k), tall * k, if k > 0.9 { t.size * 0.06 } else { 0.0 }) }).unwrap_or_default();
    let outer = if t.stroke2_width > 0.0 && !t.hollow { let c = color(&t.stroke2_color); format!(r#"<g {} fill="{c}" stroke="{c}" stroke-width="{:.1}" stroke-linejoin="round">{body}</g>"#, attrs(t, track), (t.stroke_width + t.stroke2_width) * 2.0) } else { String::new() };
    // Lines under and through bent text bend with it.
    if arc.is_some() { for (on, up) in [(t.underline, -t.size * 0.1), (t.strike, t.size * 0.33)] { if on { after += &behind_lines(&main, "", 0.0, up, t.size * 0.065, 0.0); } } }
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
    (format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{vw}" height="{vh}">{grad}{grads}<g transform="translate({} {})">{bg}{pen}{behind}{outer}<g {} fill="{fill}"{stroke}>{body}</g>{after}</g></svg>"#, vw / 2.0 + tx, vh / 2.0 + ty, attrs(t, track)), m)
}

#[derive(serde::Serialize)]
pub struct Element { pub id: &'static str, pub name: &'static str, pub category: &'static str, pub width: f64, pub height: f64, pub fill: Option<&'static str>, pub stroke: Option<&'static str>, pub stroke_width: f64, #[serde(skip)] body: &'static str }
const W: Option<&str> = Some("#ffffff");
const fn el(id: &'static str, name: &'static str, category: &'static str, width: f64, height: f64, fill: Option<&'static str>, stroke: Option<&'static str>, stroke_width: f64, body: &'static str) -> Element { Element { id, name, category, width, height, fill, stroke, stroke_width, body } }
/// `{F}` filled+stroked, `{L}` line only, `{S}` solid in the main colour, `{W}`/`{H}`/`{R}` size and radius. Bodies starting with '#' are drawn in a 100x100 box scaled to fit.
pub const ELEMENTS: &[Element] = &[
    el("square", "Square", "basic", 400.0, 400.0, W, None, 0.0, "<rect width=\"{W}\" height=\"{H}\" rx=\"{R}\" {F}/>"),
    el("box", "Filled box", "basic", 640.0, 300.0, W, None, 0.0, "<rect width=\"{W}\" height=\"{H}\" rx=\"{R}\" {F}/>"),
    el("rounded", "Rounded box", "basic", 640.0, 300.0, W, None, 0.0, "<rect width=\"{W}\" height=\"{H}\" rx=\"{Q1}\" {F}/>"),
    el("pill", "Pill", "basic", 620.0, 180.0, W, None, 0.0, "<rect width=\"{W}\" height=\"{H}\" rx=\"{CY}\" {F}/>"),
    el("disc", "Filled circle", "basic", 400.0, 400.0, W, None, 0.0, "<ellipse cx=\"{CX}\" cy=\"{CY}\" rx=\"{CX}\" ry=\"{CY}\" {F}/>"),
    el("oval", "Oval", "basic", 620.0, 340.0, W, None, 0.0, "<ellipse cx=\"{CX}\" cy=\"{CY}\" rx=\"{CX}\" ry=\"{CY}\" {F}/>"),
    el("half_circle", "Half circle", "basic", 440.0, 220.0, W, None, 0.0, "<path d=\"M0 {H}A{CX} {H} 0 0 1 {W} {H}Z\" {F}/>"),
    el("triangle_filled", "Filled triangle", "basic", 420.0, 380.0, W, None, 0.0, "<path d=\"M{CX} 0L{W} {H}H0Z\" {F}/>"),
    el("triangle_right", "Right triangle", "basic", 420.0, 380.0, W, None, 0.0, "<path d=\"M0 0V{H}H{W}Z\" {F}/>"),
    el("parallelogram", "Slanted box", "basic", 620.0, 260.0, W, None, 0.0, "<path d=\"M{x2} 0H{W}L{x8} {H}H0Z\" {F}/>"),
    el("trapezoid", "Trapezoid", "basic", 560.0, 300.0, W, None, 0.0, "<path d=\"M{x2} 0H{x8}L{W} {H}H0Z\" {F}/>"),
    el("pentagon", "Pentagon", "basic", 420.0, 420.0, W, None, 0.0, "#<path d=\"M50.0 3.0L94.7 35.5L77.6 88.0L22.4 88.0L5.3 35.5Z\" {F}/>"),
    el("octagon", "Octagon", "basic", 420.0, 420.0, W, None, 0.0, "#<path d=\"M93.4 68.0L68.0 93.4L32.0 93.4L6.6 68.0L6.6 32.0L32.0 6.6L68.0 6.6L93.4 32.0Z\" {F}/>"),
    el("plus", "Plus", "basic", 380.0, 380.0, W, None, 0.0, "#<path d=\"M36 4H64V36H96V64H64V96H36V64H4V36H36Z\" {F}/>"),
    el("star_four", "Four-point star", "basic", 400.0, 400.0, W, None, 0.0, "#<path d=\"M50.0 3.0L62.0 38.0L97.0 50.0L62.0 62.0L50.0 97.0L38.0 62.0L3.0 50.0L38.0 38.0Z\" {F}/>"),
    el("star_six", "Six-point star", "basic", 400.0, 400.0, W, None, 0.0, "#<path d=\"M50.0 3.0L62.9 27.6L90.7 26.5L75.8 50.0L90.7 73.5L62.9 72.4L50.0 97.0L37.1 72.4L9.3 73.5L24.1 50.0L9.3 26.5L37.1 27.6Z\" {F}/>"),
    el("seal", "Seal", "basic", 420.0, 420.0, Some("#ff9500"), None, 0.0, "#<path d=\"M50.0 3.0L57.7 11.3L68.0 6.6L71.9 17.2L83.2 16.8L82.8 28.1L93.4 32.0L88.7 42.3L97.0 50.0L88.7 57.7L93.4 68.0L82.8 71.9L83.2 83.2L71.9 82.8L68.0 93.4L57.7 88.7L50.0 97.0L42.3 88.7L32.0 93.4L28.1 82.8L16.8 83.2L17.2 71.9L6.6 68.0L11.3 57.7L3.0 50.0L11.3 42.3L6.6 32.0L17.2 28.1L16.8 16.8L28.1 17.2L32.0 6.6L42.3 11.3Z\" {F}/>"),
    el("line_thick", "Thick line", "basic", 700.0, 16.0, None, W, 16.0, "<path d=\"M0 {CY}H{W}\" {L}/>"),
    el("line_up", "Slanted line", "basic", 500.0, 340.0, None, W, 10.0, "<path d=\"M0 {H}L{W} 0\" {L}/>"),
    el("line_wave", "Wavy line", "basic", 700.0, 90.0, None, W, 12.0, "<path d=\"M0 {CY}Q{x1} 0 {x2} {CY}T{x4} {CY}T{x6} {CY}T{x8} {CY}T{W} {CY}\" {L}/>"),
    el("line_zigzag", "Zigzag line", "basic", 700.0, 90.0, None, W, 12.0, "<path d=\"M0 {H}L{x1} 0L{x2} {H}L{x3} 0L{x4} {H}L{x5} 0L{x6} {H}L{x7} 0L{x8} {H}L{x9} 0L{W} {H}\" {L}/>"),
    el("drop", "Drop", "basic", 320.0, 420.0, Some("#38bdf8"), None, 0.0, "#<path d=\"M50 4C62 28 82 44 82 64A32 32 0 0 1 18 64C18 44 38 28 50 4Z\" {F}/>"),
    el("moon", "Moon", "basic", 380.0, 400.0, Some("#ffe08a"), None, 0.0, "#<path d=\"M64 6A46 46 0 1 0 94 66A38 38 0 0 1 64 6Z\" {F}/>"),
    el("cloud", "Cloud", "basic", 520.0, 320.0, W, None, 0.0, "#<path d=\"M26 78A20 20 0 0 1 24 38A26 26 0 0 1 72 34A22 22 0 0 1 78 78Z\" {F}/>"),
    el("bolt", "Lightning", "basic", 300.0, 420.0, Some("#ffd60a"), None, 0.0, "#<path d=\"M58 3L18 56H46L38 97L82 40H54Z\" {F}/>"),
    el("flower", "Flower", "basic", 400.0, 400.0, Some("#ff7eb6"), None, 0.0, "#<path d=\"M50 50C86.5 25.4 112.0 50.0 86.5 74.6ZM50 50C89.5 69.3 81.0 103.7 46.9 93.9ZM50 50C53.1 93.9 19.0 103.7 10.5 69.3ZM50 50C13.5 74.6 -12.0 50.0 13.5 25.4ZM50 50C10.5 30.7 19.0 -3.7 53.1 6.1ZM50 50C46.9 6.1 81.0 -3.7 89.5 30.7Z\" {F}/><circle cx=\"50\" cy=\"50\" r=\"10\" fill=\"#ffd60a\"/>"),
    el("sun", "Sun", "basic", 420.0, 420.0, Some("#ffd60a"), None, 0.0, "#<circle cx=\"50\" cy=\"50\" r=\"22\" {F}/><path d=\"M79.8 46.3L97.0 50.0L79.8 53.7ZM73.6 68.5L83.2 83.2L68.5 73.6ZM53.7 79.8L50.0 97.0L46.3 79.8ZM31.5 73.6L16.8 83.2L26.4 68.5ZM20.2 53.7L3.0 50.0L20.2 46.3ZM26.4 31.5L16.8 16.8L31.5 26.4ZM46.3 20.2L50.0 3.0L53.7 20.2ZM68.5 26.4L83.2 16.8L73.6 31.5Z\" {F}/>"),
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
    el("arrow_filled", "Filled arrow", "arrows", 520.0, 300.0, Some("#ff2136"), None, 0.0, "<path d=\"M0 {Q1}H{x6}V0L{W} {CY}L{x6} {H}V{Q3}H0Z\" {F}/>"),
    el("arrow_down", "Down arrow", "arrows", 260.0, 420.0, Some("#ffd60a"), None, 0.0, "#<path d=\"M36 4H64V58H88L50 96L12 58H36Z\" {F}/>"),
    el("arrow_up", "Up arrow", "arrows", 260.0, 420.0, Some("#23c16b"), None, 0.0, "#<path d=\"M36 96H64V42H88L50 4L12 42H36Z\" {F}/>"),
    el("arrow_turn", "Turning arrow", "arrows", 420.0, 420.0, None, W, 14.0, "#<path d=\"M20 74A36 36 0 1 1 78 74\" {L}/><path d=\"M84 52L79 76L56 70\" {L}/>"),
    el("bracket_left", "Left bracket", "arrows", 120.0, 420.0, None, W, 12.0, "<path d=\"M{W} 0H0V{H}H{W}\" {L}/>"),
    el("bracket_right", "Right bracket", "arrows", 120.0, 420.0, None, W, 12.0, "<path d=\"M0 0H{W}V{H}H0\" {L}/>"),
    el("circle_drawn", "Drawn circle", "arrows", 520.0, 300.0, None, Some("#ff2136"), 10.0, "<path d=\"M{x6} {y1}C{x2} 0 0 {y4} {x1} {y6}C{x3} {H} {x9} {H} {W} {y5}C{W} {y1} {x6} 0 {x3} {y1}\" {L}/>"),
    el("underline_drawn", "Drawn underline", "arrows", 560.0, 60.0, None, Some("#ffd60a"), 12.0, "<path d=\"M0 {CY}C{x3} 0 {x6} 0 {W} {y3}C{x7} {y4} {x5} {y6} {x3} {H}\" {L}/>"),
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
    el("icon_heart", "Like", "icons", 280.0, 280.0, Some("#ff2136"), None, 0.0, "#<circle cx=\"50\" cy=\"50\" r=\"46\" {F}/><path d=\"M50 74C28 58 24 48 25 40C27 28 42 25 50 38C58 25 73 28 75 40C76 48 72 58 50 74Z\" fill=\"#fff\"/>"),
    el("icon_star", "Rating", "icons", 280.0, 280.0, Some("#ffb300"), None, 0.0, "#<circle cx=\"50\" cy=\"50\" r=\"46\" {F}/><path d=\"M50 22L58 41L79 43L63 57L68 77L50 66L32 77L37 57L21 43L42 41Z\" fill=\"#fff\"/>"),
    el("icon_info", "Information", "icons", 280.0, 280.0, Some("#0a84ff"), None, 0.0, "#<circle cx=\"50\" cy=\"50\" r=\"46\" {F}/><circle cx=\"50\" cy=\"29\" r=\"6\" fill=\"#fff\"/><path d=\"M50 44V74\" stroke=\"#fff\" stroke-width=\"10\" stroke-linecap=\"round\"/>"),
    el("icon_warning", "Warning", "icons", 300.0, 280.0, Some("#ffb300"), None, 0.0, "#<path d=\"M50 6L96 90H4Z\" {F}/><path d=\"M50 36V62\" stroke=\"#1a1a1a\" stroke-width=\"9\" stroke-linecap=\"round\"/><circle cx=\"50\" cy=\"77\" r=\"5\" fill=\"#1a1a1a\"/>"),
    el("icon_question", "Question", "icons", 280.0, 280.0, Some("#7c5cff"), None, 0.0, "#<circle cx=\"50\" cy=\"50\" r=\"46\" {F}/><path d=\"M36 38A14 14 0 1 1 52 54Q50 55 50 62\" fill=\"none\" stroke=\"#fff\" stroke-width=\"8\" stroke-linecap=\"round\"/><circle cx=\"50\" cy=\"76\" r=\"5\" fill=\"#fff\"/>"),
    el("icon_home", "Home", "icons", 280.0, 280.0, W, None, 0.0, "#<path d=\"M50 6L96 46H84V92H60V64H40V92H16V46H4Z\" {F}/>"),
    el("icon_mail", "Mail", "icons", 320.0, 240.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M10 20H90A6 6 0 0 1 96 26V74A6 6 0 0 1 90 80H10A6 6 0 0 1 4 74V26A6 6 0 0 1 10 20ZM12 26L50 54L88 26L91 30L50 61L9 30Z\" {F}/>"),
    el("icon_phone", "Phone", "icons", 240.0, 300.0, Some("#23c16b"), None, 0.0, "#<path d=\"M24 6C30 2 36 6 40 16L46 30C48 36 44 40 38 44C42 56 50 66 60 72C64 66 68 62 74 64L88 72C96 76 98 82 92 88C84 97 74 98 62 92C40 80 20 58 12 34C8 22 14 12 24 6Z\" {F}/>"),
    el("icon_music", "Music", "icons", 260.0, 300.0, W, None, 0.0, "#<path d=\"M36 18L86 6V70A15 13 0 1 1 74 58V30L48 36V80A15 13 0 1 1 36 68Z\" {F}/>"),
    el("icon_mic", "Microphone", "icons", 220.0, 320.0, W, None, 0.0, "#<rect x=\"34\" y=\"4\" width=\"32\" height=\"54\" rx=\"16\" {F}/><path d=\"M22 44A28 28 0 0 0 78 44M50 72V92M34 93H66\" fill=\"none\" stroke=\"{C}\" stroke-width=\"7\" stroke-linecap=\"round\"/>"),
    el("icon_clock", "Clock", "icons", 280.0, 280.0, W, None, 0.0, "#<circle cx=\"50\" cy=\"50\" r=\"46\" {F}/><path d=\"M50 24V52L68 62\" fill=\"none\" stroke=\"#1a1a1a\" stroke-width=\"8\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"),
    el("icon_lock", "Lock", "icons", 240.0, 300.0, Some("#ffd60a"), None, 0.0, "#<path d=\"M30 44V30A20 20 0 0 1 70 30V44\" fill=\"none\" stroke=\"{C}\" stroke-width=\"9\"/><rect x=\"16\" y=\"42\" width=\"68\" height=\"52\" rx=\"9\" {F}/><circle cx=\"50\" cy=\"66\" r=\"7\" fill=\"#1a1a1a\"/>"),
    el("icon_crown", "Crown", "icons", 320.0, 260.0, Some("#ffd60a"), None, 0.0, "#<path d=\"M6 26L28 48L50 12L72 48L94 26L86 84H14Z\" {F}/>"),
    el("icon_trophy", "Trophy", "icons", 280.0, 300.0, Some("#ffd60a"), None, 0.0, "#<path d=\"M26 8H74V38A24 24 0 0 1 26 38ZM44 60H56V78H70V90H30V78H44Z\" {F}/><path d=\"M26 16H10C10 34 16 42 28 44M74 16H90C90 34 84 42 72 44\" fill=\"none\" stroke=\"{C}\" stroke-width=\"6\"/>"),
    el("icon_flag", "Flag", "icons", 260.0, 300.0, Some("#ff2136"), None, 0.0, "#<path d=\"M18 6V96\" stroke=\"#fff\" stroke-width=\"7\" stroke-linecap=\"round\"/><path d=\"M22 10C40 2 56 20 84 10V52C58 62 40 44 22 52Z\" {F}/>"),
    el("icon_eye", "Eye", "icons", 340.0, 220.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M4 50C24 14 76 14 96 50C76 86 24 86 4 50ZM50 31A19 19 0 1 0 50.1 31Z\" {F}/><circle cx=\"50\" cy=\"50\" r=\"9\" {F}/>"),
    el("icon_cart", "Shopping cart", "icons", 300.0, 280.0, W, None, 0.0, "#<path d=\"M4 12H18L32 62H80L92 26H24\" fill=\"none\" stroke=\"{C}\" stroke-width=\"7\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/><circle cx=\"40\" cy=\"82\" r=\"8\" {F}/><circle cx=\"72\" cy=\"82\" r=\"8\" {F}/>"),
    el("icon_people", "People", "icons", 320.0, 260.0, W, None, 0.0, "#<circle cx=\"36\" cy=\"30\" r=\"16\" {F}/><circle cx=\"70\" cy=\"34\" r=\"13\" {F}/><path d=\"M6 86C6 60 20 52 36 52C52 52 64 60 64 86ZM70 86C70 70 66 60 60 54C78 48 94 58 94 86Z\" {F}/>"),
    el("icon_pause", "Pause", "icons", 260.0, 260.0, W, None, 0.0, "#<path d=\"M20 8H42V92H20ZM58 8H80V92H58Z\" {F}/>"),
    el("icon_flame", "Fire", "icons", 260.0, 320.0, Some("#ff6a00"), None, 0.0, "#<path d=\"M52 3C58 26 84 36 84 64A34 34 0 0 1 16 64C16 48 26 42 30 28C38 34 40 40 41 46C52 36 54 20 52 3Z\" {F}/><path d=\"M50 54C54 64 64 66 64 78A14 14 0 0 1 36 78C36 68 46 66 50 54Z\" fill=\"#ffd60a\"/>"),
    el("speech", "Speech Bubble", "stickers", 560.0, 400.0, W, None, 0.0, "#<path d=\"M12 8H88A8 8 0 0 1 96 16V62A8 8 0 0 1 88 70H46L24 92V70H12A8 8 0 0 1 4 62V16A8 8 0 0 1 12 8Z\" {F}/>"),
    el("speech_round", "Round bubble", "stickers", 520.0, 400.0, W, None, 0.0, "#<path d=\"M50 6C78 6 96 22 96 42C96 62 78 78 50 78C44 78 39 77 34 76L14 92L18 68C9 62 4 53 4 42C4 22 22 6 50 6Z\" {F}/>"),
    el("thought", "Thought bubble", "stickers", 520.0, 420.0, W, None, 0.0, "#<path d=\"M28 66A18 18 0 0 1 14 36A20 20 0 0 1 42 16A22 22 0 0 1 80 24A20 20 0 0 1 82 62A18 18 0 0 1 54 68A18 18 0 0 1 28 66Z\" {F}/><circle cx=\"26\" cy=\"80\" r=\"7\" {F}/><circle cx=\"14\" cy=\"92\" r=\"4\" {F}/>"),
    el("ribbon", "Ribbon", "stickers", 720.0, 170.0, Some("#ff2136"), None, 0.0, "<path d=\"M0 0H{W}L{x9} {CY}L{W} {H}H0L{x1} {CY}Z\" {F}/>"),
    el("ticket", "Ticket", "stickers", 560.0, 240.0, Some("#ffd60a"), None, 0.0, "<path d=\"M0 0H{W}V{y3}A{Q1} {Q1} 0 0 0 {W} {y6}V{H}H0V{y6}A{Q1} {Q1} 0 0 0 0 {y3}Z\" {F}/>"),
    el("note", "Sticky note", "stickers", 400.0, 400.0, Some("#ffe066"), None, 0.0, "#<path d=\"M4 4H96V70L70 96H4Z\" {F}/><path d=\"M96 70H70V96Z\" fill=\"#000\" fill-opacity=\".18\"/>"),
    el("tape", "Tape", "stickers", 420.0, 110.0, Some("#f3e7c4"), None, 0.0, "<path d=\"M0 0L{x1} {y1}L0 {y3}L{x1} {y5}L0 {y7}L0 {H}H{W}L{x9} {y7}L{W} {y5}L{x9} {y3}L{W} {y1}V0Z\" {F}/>"),
    el("burst", "Burst", "stickers", 460.0, 460.0, Some("#ff2136"), None, 0.0, "#<path d=\"M50 2L59 17L74 7L76 24L93 23L86 39L99 50L86 61L93 77L76 76L74 93L59 83L50 98L41 83L26 93L24 76L7 77L14 61L1 50L14 39L7 23L24 24L26 7L41 17Z\" {F}/>"),
    el("sticker_new", "NEW Tag", "stickers", 420.0, 200.0, Some("#0a6cff"), Some("#000000"), 10.0, r##"<rect x="0" y="0" width="{W}" height="{H}" rx="{CY}" {F}/><text x="{CX}" y="{T}" text-anchor="middle" font-family="Helvetica Neue" font-weight="800" font-size="{FS}" fill="#fff">NEW</text>"##),
    el("sticker_subscribe", "Subscribe", "stickers", 620.0, 170.0, Some("#ff2136"), None, 0.0, r##"<rect width="{W}" height="{H}" rx="24" {F}/><text x="{CX}" y="{T}" text-anchor="middle" font-family="Helvetica Neue" font-weight="800" font-size="{FT}" fill="#fff">SUBSCRIBE</text>"##),
    el("sticker_rec", "REC", "stickers", 320.0, 110.0, Some("#ff2136"), None, 0.0, r##"<circle cx="{CY}" cy="{CY}" r="{Q1}" {F}/><text x="{H}" y="{T}" font-family="Menlo" font-weight="700" font-size="{FS}" fill="#fff">REC</text>"##),
    el("ticks", "Pop Lines", "stickers", 300.0, 220.0, Some("#ffd60a"), None, 0.0, "#<path d=\"M8 30L20 18L48 50L42 56Z\" {F}/><path d=\"M46 6H60L56 40H49Z\" {F}/><path d=\"M88 18L98 30L64 56L59 50Z\" {F}/>"),
    el("icon_calendar", "Calendar", "icons", 300.0, 300.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M14 18H28V8H38V18H62V8H72V18H86V92H14ZM22 40V84H78V40Z\" {F}/>"),
    el("icon_gift", "Gift", "icons", 300.0, 300.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M8 28H34C22 26 20 8 34 8C44 8 48 18 50 24C52 18 56 8 66 8C80 8 78 26 66 28H92V48H54V28H46V48H8ZM14 54H46V92H14ZM54 54H86V92H54Z\" {F}/>"),
    el("icon_download", "Download", "icons", 300.0, 300.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M42 8H58V46H76L50 74L24 46H42ZM12 80H88V92H12Z\" {F}/>"),
    el("icon_share", "Share", "icons", 300.0, 300.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M74 6A15 15 0 1 1 62 30L38 44A15 15 0 0 1 38 56L62 70A15 15 0 1 1 58 78L34 64A15 15 0 1 1 34 36L58 22A15 15 0 0 1 74 6Z\" {F}/>"),
    el("icon_chat", "Chat", "icons", 300.0, 300.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M10 10H90V68H46L26 90V68H10ZM28 34V44H38V34ZM45 34V44H55V34ZM62 34V44H72V34Z\" {F}/>"),
    el("icon_cursor", "Pointer", "icons", 300.0, 300.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M20 6L82 56L54 60L70 90L56 96L42 66L20 84Z\" {F}/>"),
    el("icon_bulb", "Idea", "icons", 300.0, 300.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M50 4A30 30 0 0 1 66 60V70H34V60A30 30 0 0 1 50 4ZM36 76H64V84H36ZM42 88H58V96H42Z\" {F}/>"),
    el("icon_book", "Book", "icons", 300.0, 300.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M46 20C36 10 18 10 6 14V82C18 78 36 78 46 88ZM54 20C64 10 82 10 94 14V82C82 78 64 78 54 88Z\" {F}/>"),
    el("icon_chart", "Chart", "icons", 300.0, 300.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M10 56H28V92H10ZM36 36H54V92H36ZM62 10H80V92H62Z\" {F}/>"),
    el("icon_rocket", "Rocket", "icons", 300.0, 300.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M50 2C66 16 70 34 68 54L82 70V88L64 76H36L18 88V70L32 54C30 34 34 16 50 2ZM50 28A8 8 0 1 0 50.1 28ZM42 80H58L50 98Z\" {F}/>"),
    el("icon_pin", "Pin", "icons", 300.0, 300.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M34 4H66V12L60 16V42L74 56V62H54V96H46V62H26V56L40 42V16L34 12Z\" {F}/>"),
    el("icon_download_cloud", "Cloud upload", "icons", 300.0, 300.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M26 70A20 20 0 0 1 24 30A26 26 0 0 1 74 28A21 21 0 0 1 78 70H60V56H70L50 36L30 56H40V70ZM44 60H56V92H44Z\" {F}/>"),
    el("sticker_like", "Thumb up", "stickers", 380.0, 380.0, Some("#2f7bff"), None, 0.0, "#<path d=\"M8 44H26V90H8ZM32 44L50 6C60 6 62 14 60 22L56 36H86C94 36 96 44 94 50L86 82C84 88 80 90 74 90H40L32 84Z\" {F}/>"),
    el("sticker_splash", "Paint splash", "stickers", 380.0, 380.0, Some("#ff2f7f"), None, 0.0, "#<path d=\"M50 18C58 2 68 10 64 24C78 16 90 24 78 36C96 38 98 52 80 54C92 66 82 78 68 70C70 88 56 94 50 76C44 94 30 88 32 70C18 78 8 66 20 54C2 52 4 38 22 36C10 24 22 16 36 24C32 10 42 2 50 18Z\" {F}/>"),
    el("sticker_banner", "Hanging banner", "stickers", 380.0, 380.0, Some("#ff2136"), None, 0.0, "#<path d=\"M18 4H82V96L50 74L18 96Z\" {F}/>"),
    el("sticker_blob", "Soft blob", "basic", 380.0, 380.0, W, None, 0.0, "#<path d=\"M52 6C74 4 94 22 94 46C94 60 86 66 84 78C80 92 62 98 46 94C28 90 8 78 6 56C4 38 16 32 24 22C32 12 40 7 52 6Z\" {F}/>"),
    el("sticker_puzzle", "Puzzle piece", "stickers", 380.0, 380.0, Some("#ffd60a"), None, 0.0, "#<path d=\"M10 26H34C28 10 54 10 48 26H74V48C90 42 90 68 74 62V88H48C54 72 28 72 34 88H10Z\" {F}/>"),
    el("sticker_paw", "Paw", "stickers", 380.0, 380.0, W, None, 0.0, "#<path d=\"M50 46C64 46 80 66 76 80C72 92 58 84 50 84C42 84 28 92 24 80C20 66 36 46 50 46ZM20 34A9 12 0 1 1 20 58A9 12 0 1 1 20 34ZM38 10A9 13 0 1 1 38 36A9 13 0 1 1 38 10ZM62 10A9 13 0 1 1 62 36A9 13 0 1 1 62 10ZM80 34A9 12 0 1 1 80 58A9 12 0 1 1 80 34Z\" {F}/>"),
    el("arrow_loop", "Looping arrow", "arrows", 420.0, 420.0, None, W, 14.0, "#<path d=\"M6 70C30 84 58 74 60 50C62 30 38 26 36 46C34 66 62 72 90 40M72 38L91 38L88 57\" {L}/>"),
    el("scribble", "Scribble", "arrows", 460.0, 300.0, None, W, 12.0, "#<path d=\"M4 60C18 20 30 24 24 60C20 86 32 82 42 46C48 24 58 26 52 58C48 84 60 82 70 50C76 32 84 34 80 58C78 72 86 74 96 60\" {L}/>"),
    el("frame_double", "Double line", "frames", 1700.0, 900.0, None, W, 5.0, "<rect width=\"{W}\" height=\"{H}\" {L}/><path d=\"M22 22H{Wi}V{Hi}H22Z\" {L}/>"),
    el("icon_mountain", "Mountains", "icons", 340.0, 260.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M2 88L38 20L54 50L64 34L98 88ZM38 34L28 53L36 49L41 56L48 52Z\" {F}/>"),
    el("icon_sun", "Sun", "icons", 300.0, 300.0, Some("#ffd60a"), None, 0.0, "#<circle cx=\"50\" cy=\"50\" r=\"22\" {F}/><path d=\"M50 6V18M50 82V94M6 50H18M82 50H94M19 19L27 27M73 73L81 81M81 19L73 27M27 73L19 81\" fill=\"none\" stroke=\"{C}\" stroke-width=\"7\" stroke-linecap=\"round\"/>"),
    el("icon_moon", "Moon", "icons", 280.0, 280.0, Some("#ffe9a8"), None, 0.0, "#<path d=\"M62 6A46 46 0 1 0 94 66A38 38 0 0 1 62 6Z\" {F}/>"),
    el("icon_plane", "Plane", "icons", 300.0, 300.0, W, None, 0.0, "#<path d=\"M94 8L60 94L46 56L6 42Z\" {F}/><path d=\"M94 8L46 56\" stroke=\"#1a1a1a\" stroke-width=\"3\"/>"),
    el("icon_car", "Car", "icons", 340.0, 220.0, Some("#c8402c"), None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M4 66V50L20 46L32 26H66L82 46L96 52V66H86A10 10 0 0 0 66 66H34A10 10 0 0 0 14 66ZM36 32L28 46H48V32ZM53 32V46H74L63 32Z\" {F}/><circle cx=\"24\" cy=\"68\" r=\"8\" fill=\"#1a1a1a\"/><circle cx=\"76\" cy=\"68\" r=\"8\" fill=\"#1a1a1a\"/>"),
    el("icon_film", "Film roll", "icons", 300.0, 260.0, W, None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M6 14H94V86H6ZM13 20V28H21V20ZM13 36V44H21V36ZM13 56V64H21V56ZM13 72V80H21V72ZM79 20V28H87V20ZM79 36V44H87V36ZM79 56V64H87V56ZM79 72V80H87V72ZM28 20V46H72V20ZM28 54V80H72V54Z\" {F}/>"),
    el("icon_headphones", "Headphones", "icons", 300.0, 300.0, W, None, 0.0, "#<path d=\"M14 62V50A36 36 0 0 1 86 50V62\" fill=\"none\" stroke=\"{C}\" stroke-width=\"8\"/><rect x=\"6\" y=\"56\" width=\"22\" height=\"36\" rx=\"9\" {F}/><rect x=\"72\" y=\"56\" width=\"22\" height=\"36\" rx=\"9\" {F}/>"),
    el("sticker_flower", "Flower", "stickers", 360.0, 360.0, Some("#f4f1e6"), None, 0.0, "#<path d=\"M50 50C30 44 32 8 50 8C68 8 70 44 50 50C64 34 98 42 92 60C86 77 52 68 50 50C61 68 42 98 27 88C12 77 34 50 50 50C30 56 2 34 13 20C24 5 49 31 50 50Z\" {F}/><circle cx=\"50\" cy=\"50\" r=\"12\" fill=\"#ffb52e\"/>"),
    el("sticker_cassette", "Cassette", "stickers", 460.0, 300.0, Some("#e2673b"), None, 0.0, "#<path fill-rule=\"evenodd\" d=\"M10 6H90A6 6 0 0 1 96 12V88A6 6 0 0 1 90 94H10A6 6 0 0 1 4 88V12A6 6 0 0 1 10 6ZM14 16V62H86V16Z\" {F}/><path d=\"M30 74L24 94H76L70 74Z\" fill=\"#a8452a\"/><rect x=\"14\" y=\"16\" width=\"72\" height=\"46\" fill=\"#f4f1e6\"/><rect x=\"26\" y=\"32\" width=\"48\" height=\"20\" rx=\"9\" fill=\"#26352f\"/><circle cx=\"35\" cy=\"42\" r=\"6\" fill=\"#f4f1e6\"/><circle cx=\"65\" cy=\"42\" r=\"6\" fill=\"#f4f1e6\"/>"),
    el("sticker_photo", "Instant photo", "stickers", 360.0, 420.0, Some("#fbf8ee"), None, 0.0, "#<rect x=\"6\" y=\"4\" width=\"88\" height=\"92\" rx=\"2\" {F}/><rect x=\"13\" y=\"11\" width=\"74\" height=\"64\" fill=\"#7f9f95\"/><path d=\"M13 75V62L34 36L47 53L58 42L87 70V75Z\" fill=\"#33524a\"/><circle cx=\"70\" cy=\"26\" r=\"7\" fill=\"#ffe9a8\"/>"),
    el("arrow_zigzag", "Zigzag arrow", "arrows", 420.0, 320.0, None, W, 14.0, "#<path d=\"M6 20L34 60L46 30L88 74M88 74L68 74M88 74L84 54\" {L}/>"),
    el("frame_quarters", "Four corners", "frames", 1700.0, 900.0, None, W, 8.0, "#<path d=\"M2 20V3H12M88 3H98V20M98 80V97H88M12 97H2V80\" {L}/>"),
    el("hexagon_flat", "Flat hexagon", "basic", 420.0, 420.0, W, None, 0.0, r##"#<path d="M26 8H74L98 50L74 92H26L2 50Z" {F}/>"##),
    el("quarter", "Quarter circle", "basic", 400.0, 400.0, W, None, 0.0, r##"#<path d="M4 96V4A92 92 0 0 1 96 96Z" {F}/>"##),
    el("arch", "Arch", "basic", 360.0, 460.0, W, None, 0.0, r##"#<path d="M14 98V40A36 36 0 0 1 86 40V98Z" {F}/>"##),
    el("wave_block", "Wavy block", "basic", 400.0, 400.0, W, None, 0.0, r##"#<path d="M2 22C18 6 34 6 50 22C66 38 82 38 98 22V78C82 94 66 94 50 78C34 62 18 62 2 78Z" {F}/>"##),
    el("ring_half", "Half ring", "basic", 440.0, 440.0, W, None, 0.0, r##"#<path d="M4 70A46 46 0 0 1 96 70H72A22 22 0 0 0 28 70Z" {F}/>"##),
    el("peaks", "Three peaks", "basic", 480.0, 320.0, W, None, 0.0, r##"#<path d="M0 84L24 34L40 62L58 18L76 58L84 46L100 84Z" {F}/>"##),
    el("steps", "Steps", "basic", 400.0, 400.0, W, None, 0.0, r##"#<path d="M4 96V76H27V54H50V32H73V8H96V96Z" {F}/>"##),
    el("arrow_swoosh", "Swoosh arrow", "arrows", 460.0, 360.0, W, None, 0.0, r##"#<path d="M4 84C20 44 48 26 72 26L66 8L98 32L74 58L72 42C50 42 24 54 4 84Z" {F}/>"##),
    el("arrow_around", "Turn around", "arrows", 400.0, 400.0, None, W, 12.0, r##"#<path d="M80 30A36 36 0 1 0 86 58M84 8V32H60" {L}/>"##),
    el("arrow_both_ways", "Back and forth", "arrows", 460.0, 320.0, None, W, 12.0, r##"#<path d="M10 34H88L70 18M90 66H12L30 82" {L}/>"##),
    el("arrow_drawn_down", "Drawn, pointing down", "arrows", 360.0, 460.0, None, W, 10.0, r##"#<path d="M58 4C30 18 70 34 44 50C36 56 46 74 50 94M34 76L50 95L66 74" {L}/>"##),
    el("arrow_triple", "Three arrows", "arrows", 480.0, 260.0, W, None, 0.0, r##"#<path d="M4 26H20L38 50L20 74H4L22 50ZM34 26H50L68 50L50 74H34L52 50ZM64 26H80L98 50L80 74H64L82 50Z" {F}/>"##),
    el("box_drawn", "Drawn box", "arrows", 620.0, 360.0, None, W, 9.0, r##"<path d="M10 18C{CX} -4 {CX} 14 {W} 8C{Wi} {CY} {W} {CY} {Wi} {H}C{CX} {Hi} {CX} {H} 6 {Hi}C-4 {CY} 14 {CY} 4 6" {L}/>"##),
    el("stars_drawn", "Drawn stars", "arrows", 460.0, 260.0, None, W, 7.0, r##"#<path d="M18 22L24 40L42 40L28 51L33 69L18 58L4 69L9 51L-5 40L12 40ZM76 10L84 34L108 34L89 48L96 72L76 57L56 72L63 48L44 34L68 34Z" transform="translate(4 8) scale(0.88)" {L}/>"##),
    el("frame_film", "Film frame", "frames", 1760.0, 960.0, None, W, 5.0, r##"<rect x="0" y="70" width="{W}" height="820" {L}/><path d="M20 30H{W}M20 930H{W}" fill="none" stroke="{C}" stroke-width="34" stroke-dasharray="44 40"/>"##),
    el("frame_scallop", "Lace frame", "frames", 900.0, 900.0, None, W, 3.0, r##"#<path d="M8 8a3.5 3.5 0 0 1 7 0a3.5 3.5 0 0 1 7 0a3.5 3.5 0 0 1 7 0a3.5 3.5 0 0 1 7 0a3.5 3.5 0 0 1 7 0a3.5 3.5 0 0 1 7 0a3.5 3.5 0 0 1 7 0a3.5 3.5 0 0 1 7 0a3.5 3.5 0 0 1 7 0a3.5 3.5 0 0 1 7 0a3.5 3.5 0 0 1 7 0a3.5 3.5 0 0 1 7 0a3.5 3.5 0 0 1 0 7a3.5 3.5 0 0 1 0 7a3.5 3.5 0 0 1 0 7a3.5 3.5 0 0 1 0 7a3.5 3.5 0 0 1 0 7a3.5 3.5 0 0 1 0 7a3.5 3.5 0 0 1 0 7a3.5 3.5 0 0 1 0 7a3.5 3.5 0 0 1 0 7a3.5 3.5 0 0 1 0 7a3.5 3.5 0 0 1 0 7a3.5 3.5 0 0 1 0 7a3.5 3.5 0 0 1 -7 0a3.5 3.5 0 0 1 -7 0a3.5 3.5 0 0 1 -7 0a3.5 3.5 0 0 1 -7 0a3.5 3.5 0 0 1 -7 0a3.5 3.5 0 0 1 -7 0a3.5 3.5 0 0 1 -7 0a3.5 3.5 0 0 1 -7 0a3.5 3.5 0 0 1 -7 0a3.5 3.5 0 0 1 -7 0a3.5 3.5 0 0 1 -7 0a3.5 3.5 0 0 1 -7 0a3.5 3.5 0 0 1 0 -7a3.5 3.5 0 0 1 0 -7a3.5 3.5 0 0 1 0 -7a3.5 3.5 0 0 1 0 -7a3.5 3.5 0 0 1 0 -7a3.5 3.5 0 0 1 0 -7a3.5 3.5 0 0 1 0 -7a3.5 3.5 0 0 1 0 -7a3.5 3.5 0 0 1 0 -7a3.5 3.5 0 0 1 0 -7a3.5 3.5 0 0 1 0 -7a3.5 3.5 0 0 1 0 -7Z" {L}/>"##),
    el("frame_arch", "Arched window", "frames", 620.0, 880.0, None, W, 5.0, r##"#<path d="M22 97V37A28 28 0 0 1 78 37V97ZM26 93V37A24 24 0 0 1 74 37V93Z" {L}/>"##),
    el("frame_brackets", "Heavy brackets", "frames", 900.0, 900.0, None, W, 18.0, r##"#<path d="M26 4H4V96H26M74 4H96V96H74" {L}/>"##),
    el("frame_ticket_big", "Ticket frame", "frames", 900.0, 900.0, None, W, 5.0, r##"#<path d="M4 22H96V42A8 8 0 0 0 96 58V78H4V58A8 8 0 0 0 4 42ZM74 26V32M74 38V44M74 50V56M74 62V68" {L}/>"##),
    el("frame_phone", "Phone", "frames", 520.0, 960.0, None, W, 10.0, r##"<rect width="{W}" height="{H}" rx="64" {L}/><path d="M190 34H330" fill="none" stroke="{C}" stroke-width="18" stroke-linecap="round"/>"##),
    el("overlay_thirds", "Rule of thirds", "overlays", 1800.0, 1000.0, None, W, 3.0, r##"<path d="M600 0V{H}M1200 0V{H}M0 333H{W}M0 667H{W}" {L}/>"##),
    el("overlay_radar", "Radar rings", "overlays", 800.0, 800.0, None, W, 3.0, r##"#<circle cx="50" cy="50" r="46" {L}/><circle cx="50" cy="50" r="31" {L}/><circle cx="50" cy="50" r="16" {L}/><path d="M50 4V96M4 50H96M50 50L82 17" {L}/>"##),
    el("overlay_speed", "Speed lines", "overlays", 900.0, 900.0, W, None, 0.0, r##"#<path d="M99.0 48.5L99.0 51.5L77.0 50.0ZM98.2 58.7L97.6 61.6L81.5 56.7ZM95.3 68.6L94.1 71.3L84.2 65.2ZM90.5 77.6L88.8 80.0L73.9 67.4ZM83.9 85.4L81.7 87.4L73.3 75.9ZM75.8 91.7L73.2 93.2L63.5 73.4ZM66.5 96.1L63.7 97.0L60.0 80.6ZM56.6 98.6L53.7 98.9L53.9 87.2ZM46.3 98.9L43.4 98.6L46.9 79.4ZM36.3 97.0L33.5 96.1L39.2 83.1ZM26.8 93.2L24.2 91.7L36.5 73.4ZM18.3 87.4L16.1 85.4L28.5 73.9ZM11.2 80.0L9.5 77.6L19.7 72.0ZM5.9 71.3L4.7 68.6L23.0 62.0ZM2.4 61.6L1.8 58.7L16.0 57.2ZM1.0 51.5L1.0 48.5L23.0 50.0ZM1.8 41.3L2.4 38.4L18.5 43.3ZM4.7 31.4L5.9 28.7L15.8 34.8ZM9.5 22.4L11.2 20.0L26.1 32.6ZM16.1 14.6L18.3 12.6L26.7 24.1ZM24.2 8.3L26.8 6.8L36.5 26.6ZM33.5 3.9L36.3 3.0L40.0 19.4ZM43.4 1.4L46.3 1.1L46.1 12.8ZM53.7 1.1L56.6 1.4L53.1 20.6ZM63.7 3.0L66.5 3.9L60.8 16.9ZM73.2 6.8L75.8 8.3L63.5 26.6ZM81.7 12.6L83.9 14.6L71.5 26.1ZM88.8 20.0L90.5 22.4L80.3 28.0ZM94.1 28.7L95.3 31.4L77.0 38.0ZM97.6 38.4L98.2 41.3L84.0 42.8Z" {F}/>"##),
    el("overlay_bars_sound", "Sound bars", "overlays", 700.0, 300.0, W, None, 0.0, r##"#<path d="M4.0 42h4.4v16h-4.4ZM11.2 32h4.4v36h-4.4ZM18.4 20h4.4v60h-4.4ZM25.6 36h4.4v28h-4.4ZM32.8 12h4.4v76h-4.4ZM40.0 26h4.4v48h-4.4ZM47.2 6h4.4v88h-4.4ZM54.4 30h4.4v40h-4.4ZM61.6 16h4.4v68h-4.4ZM68.8 38h4.4v24h-4.4ZM76.0 22h4.4v56h-4.4ZM83.2 34h4.4v32h-4.4ZM90.4 42h4.4v16h-4.4Z" {F}/>"##),
    el("overlay_scale", "Measuring scale", "overlays", 900.0, 900.0, None, W, 4.0, r##"#<path d="M2 60H98M2.0 60V40M6.8 60V50M11.6 60V50M16.4 60V50M21.2 60V50M26.0 60V40M30.8 60V50M35.6 60V50M40.4 60V50M45.2 60V50M50.0 60V40M54.8 60V50M59.6 60V50M64.4 60V50M69.2 60V50M74.0 60V40M78.8 60V50M83.6 60V50M88.4 60V50M93.2 60V50M98.0 60V40" {L}/>"##),
    el("icon_wifi", "Signal", "icons", 300.0, 300.0, W, None, 0.0, r##"#<circle cx="50" cy="80" r="8" {F}/><path d="M32 62A26 26 0 0 1 68 62M18 46A46 46 0 0 1 82 46M5 30A66 66 0 0 1 95 30" fill="none" stroke="{C}" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"/>"##),
    el("icon_battery", "Battery", "icons", 360.0, 200.0, W, None, 0.0, r##"#<path fill-rule="evenodd" d="M4 26H86V38H94V62H86V74H4ZM12 34V66H78V34ZM17 39H52V61H17Z" {F}/>"##),
    el("icon_globe", "Globe", "icons", 300.0, 300.0, None, W, 14.0, r##"#<circle cx="50" cy="50" r="43" {L}/><path d="M7 50H93M50 7C24 30 24 70 50 93C76 70 76 30 50 7" {L}/>"##),
    el("icon_compass", "Compass", "icons", 300.0, 300.0, W, None, 0.0, r##"#<path fill-rule="evenodd" d="M50 4A46 46 0 1 1 50 96A46 46 0 1 1 50 4ZM50 13A37 37 0 1 0 50 87A37 37 0 1 0 50 13ZM72 28L58 58L28 72L42 42Z" {F}/>"##),
    el("icon_tent", "Tent", "icons", 340.0, 280.0, Some("#e2673b"), None, 0.0, r##"#<path d="M50 10L98 88H2Z" {F}/><path d="M50 36L70 88H30Z" fill="#26231d"/><path d="M44 4L50 12L56 4" fill="none" stroke="{C}" stroke-width="4"/>"##),
    el("icon_tree", "Pine tree", "icons", 260.0, 360.0, Some("#2f7a55"), None, 0.0, r##"#<path d="M50 2L72 30H62L82 56H68L90 82H10L32 56H18L38 30H28Z" {F}/><path d="M43 82H57V98H43Z" fill="#6b4a2c"/>"##),
    el("icon_wave", "Waves", "icons", 360.0, 240.0, None, W, 20.0, r##"#<path d="M2 30C14 14 22 14 34 30C46 46 54 46 66 30C78 14 86 14 98 30M2 62C14 46 22 46 34 62C46 78 54 78 66 62C78 46 86 46 98 62" {L}/>"##),
    el("icon_snowflake", "Snowflake", "icons", 320.0, 320.0, None, W, 16.0, r##"#<path d="M50 4V96M10 27L90 73M90 27L10 73M38 12L50 24L62 12M38 88L50 76L62 88M12 42L26 36L22 20M88 58L74 64L78 80M88 42L74 36L78 20M12 58L26 64L22 80" {L}/>"##),
    el("icon_umbrella", "Umbrella", "icons", 300.0, 320.0, Some("#c8402c"), None, 0.0, r##"#<path d="M4 52A46 46 0 0 1 96 52C84 42 74 42 66 52C58 42 42 42 34 52C26 42 16 42 4 52Z" {F}/><path d="M50 6V84A9 9 0 0 1 32 84" fill="none" stroke="{C}" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/>"##),
    el("icon_bike", "Bicycle", "icons", 400.0, 260.0, None, W, 14.0, r##"#<circle cx="22" cy="66" r="18" {L}/><circle cx="78" cy="66" r="18" {L}/><path d="M22 66L38 36H68L50 66H22M38 36L50 66M62 24H72L78 66M32 30H44" {L}/>"##),
    el("icon_game", "Game pad", "icons", 360.0, 260.0, W, None, 0.0, r##"#<path fill-rule="evenodd" d="M28 24H72C94 24 100 58 96 74C93 86 80 82 72 68H28C20 82 7 86 4 74C0 58 6 24 28 24ZM26 34V42H18V50H26V58H34V50H42V42H34V34ZM70 34A6 6 0 1 0 70 46A6 6 0 1 0 70 34ZM80 46A6 6 0 1 0 80 58A6 6 0 1 0 80 46Z" {F}/>"##),
    el("icon_scissors", "Scissors", "icons", 300.0, 300.0, None, W, 18.0, r##"#<circle cx="22" cy="76" r="14" {L}/><circle cx="78" cy="76" r="14" {L}/><path d="M30 64L72 8M70 64L28 8" {L}/>"##),
    el("icon_layers", "Layers", "icons", 320.0, 320.0, W, None, 0.0, r##"#<path d="M50 6L96 32L50 58L4 32Z" {F}/><path d="M8 50L50 74L92 50M8 68L50 92L92 68" fill="none" stroke="{C}" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/>"##),
    el("icon_wand", "Magic wand", "icons", 300.0, 300.0, W, None, 0.0, r##"#<path d="M8 82L58 32L68 42L18 92Z" {F}/><path d="M76 4L81 17L94 22L81 27L76 40L71 27L58 22L71 17ZM36 8L39 16L47 19L39 22L36 30L33 22L25 19L33 16ZM84 54L87 62L95 65L87 68L84 76L81 68L73 65L81 62Z" {F}/>"##),
    el("icon_target", "Target", "icons", 300.0, 300.0, Some("#ff2136"), None, 0.0, r##"#<path fill-rule="evenodd" d="M50 4A46 46 0 1 1 50 96A46 46 0 1 1 50 4ZM50 18A32 32 0 1 0 50 82A32 32 0 1 0 50 18ZM50 32A18 18 0 1 1 50 68A18 18 0 1 1 50 32Z" {F}/>"##),
    el("icon_hourglass", "Hourglass", "icons", 240.0, 320.0, W, None, 0.0, r##"#<path fill-rule="evenodd" d="M18 4H82V14H76C76 34 66 42 58 50C66 58 76 66 76 86H82V96H18V86H24C24 66 34 58 42 50C34 42 24 34 24 14H18ZM34 26C38 36 46 40 50 46C54 40 62 36 66 26Z" {F}/>"##),
    el("icon_shield", "Shield", "icons", 280.0, 320.0, Some("#2f7bff"), None, 0.0, r##"#<path d="M50 3L90 16V48C90 72 72 88 50 97C28 88 10 72 10 48V16Z" {F}/><path d="M30 50L45 65L72 34" fill="none" stroke="#ffffff" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"/>"##),
    el("sticker_vinyl", "Record", "stickers", 380.0, 380.0, Some("#15171a"), None, 0.0, r##"#<circle cx="50" cy="50" r="47" {F}/><circle cx="50" cy="50" r="39" fill="none" stroke="#3a3e44" stroke-width="1.2"/><circle cx="50" cy="50" r="32" fill="none" stroke="#3a3e44" stroke-width="1.2"/><circle cx="50" cy="50" r="25" fill="none" stroke="#3a3e44" stroke-width="1.2"/><circle cx="50" cy="50" r="17" fill="#e2673b"/><circle cx="50" cy="50" r="3" fill="#f4f1e6"/>"##),
    el("sticker_boombox", "Boombox", "stickers", 460.0, 320.0, Some("#c8402c"), None, 0.0, r##"#<path d="M24 26V12H76V26" fill="none" stroke="#26231d" stroke-width="5"/><rect x="3" y="24" width="94" height="62" rx="6" {F}/><circle cx="24" cy="60" r="17" fill="#26231d"/><circle cx="76" cy="60" r="17" fill="#26231d"/><circle cx="24" cy="60" r="8" fill="#f4f1e6"/><circle cx="76" cy="60" r="8" fill="#f4f1e6"/><rect x="43" y="46" width="14" height="28" rx="2" fill="#f4f1e6"/><path d="M12 34H60" stroke="#f4f1e6" stroke-width="4"/>"##),
    el("sticker_tv", "Old television", "stickers", 420.0, 400.0, Some("#d99a3a"), None, 0.0, r##"#<path d="M34 4L50 22L68 2" fill="none" stroke="#26231d" stroke-width="4" stroke-linecap="round"/><rect x="4" y="20" width="92" height="68" rx="9" {F}/><rect x="11" y="28" width="60" height="52" rx="10" fill="#9fd4c4"/><circle cx="83" cy="40" r="5.5" fill="#26231d"/><circle cx="83" cy="56" r="5.5" fill="#26231d"/><path d="M22 88L18 98M78 88L82 98" stroke="#26231d" stroke-width="5" stroke-linecap="round"/>"##),
    el("sticker_van", "Camper van", "stickers", 460.0, 300.0, Some("#3a8f86"), None, 0.0, r##"#<path d="M4 76V36C4 26 10 20 20 20H80C90 20 96 34 97 50V76Z" {F}/><path d="M4 52H97V58H4Z" fill="#f4f1e6"/><path d="M12 28H32V46H12ZM37 28H58V46H37ZM63 28H80C85 28 88 36 90 46H63Z" fill="#cfeee6"/><circle cx="25" cy="77" r="10" fill="#26231d"/><circle cx="75" cy="77" r="10" fill="#26231d"/><circle cx="25" cy="77" r="4" fill="#f4f1e6"/><circle cx="75" cy="77" r="4" fill="#f4f1e6"/>"##),
    el("sticker_smile", "Smile", "stickers", 360.0, 360.0, Some("#ffd23f"), None, 0.0, r##"#<circle cx="50" cy="50" r="46" {F}/><ellipse cx="35" cy="40" rx="5" ry="9" fill="#26231d"/><ellipse cx="65" cy="40" rx="5" ry="9" fill="#26231d"/><path d="M24 58A28 28 0 0 0 76 58" fill="none" stroke="#26231d" stroke-width="5" stroke-linecap="round"/>"##),
    el("sticker_rainbow", "Rainbow", "stickers", 460.0, 280.0, Some("#ff4f5e"), None, 0.0, r##"#<path d="M2 82A48 48 0 0 1 98 82H88A38 38 0 0 0 12 82Z" {F}/><path d="M12 82A38 38 0 0 1 88 82H78A28 28 0 0 0 22 82Z" fill="#ffd23f"/><path d="M22 82A28 28 0 0 1 78 82H68A18 18 0 0 0 32 82Z" fill="#35c2a0"/><path d="M32 82A18 18 0 0 1 68 82H59A9 9 0 0 0 41 82Z" fill="#4b7bff"/>"##),
    el("sticker_postcard", "Postcard", "stickers", 460.0, 320.0, Some("#fbf8ee"), None, 0.0, r##"#<rect x="2" y="16" width="96" height="68" rx="2" {F}/><path d="M50 24V76M58 48H90M58 58H90M58 68H80" stroke="#8b8576" stroke-width="1.6"/><rect x="78" y="22" width="14" height="17" fill="#c8402c"/><path d="M9 70V56L20 36L28 48L34 40L44 58V70Z" fill="#33524a"/><circle cx="38" cy="30" r="4" fill="#e9a43a"/>"##),
    el("sticker_washi", "Striped tape", "stickers", 460.0, 120.0, Some("#7fc4b8"), None, 0.0, r##"<path d="M0 14L12 0L24 14L36 0H424L436 14L448 0L{W} 14V106L448 {H}L436 106L424 {H}H36L24 106L12 {H}L0 106Z" {F}/><path d="M70 0L10 {H}M130 0L70 {H}M190 0L130 {H}M250 0L190 {H}M310 0L250 {H}M370 0L310 {H}M430 0L370 {H}" stroke="#f4f1e6" stroke-width="16"/>"##),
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
    let turned = s.fill2.as_ref().zip(s.fill.as_ref()).map(|(b, a)| { let (q, c) = s.gradient_angle.to_radians().sin_cos(); format!(r#"<defs><linearGradient id="fill" x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs>"#, 0.5 - q / 2.0, 0.5 - c / 2.0, 0.5 + q / 2.0, 0.5 + c / 2.0, color(a), color(b)) }).unwrap_or_default();
    let lw = s.stroke_width / k;
    let broken = match s.dash { Dash::Solid => None, Dash::Dashed => Some((lw * 3.0, lw * 2.6)), Dash::Dotted => Some((0.1, lw * 2.2)) };
    let build = |dash: Option<(f64, f64)>, seen: f64| {
        let st = s.stroke.as_ref().filter(|_| s.stroke_width > 0.0).map(|c| format!(r#"stroke="{}" stroke-width="{:.2}" stroke-linejoin="round" stroke-linecap="round"{}"#, color(c), lw, dash.or(broken).map(|(a, b)| format!(r#" stroke-dasharray="{a:.1} {b:.1}""#)).unwrap_or_default())).unwrap_or_else(|| r#"stroke="none""#.into());
        let fade = dash.map(|(a, b)| a / b).unwrap_or(1.0);
        let mut b = e.body.trim_start_matches('#').replace("{F}", &format!(r#"fill="{}" fill-opacity="{fade:.2}" {st}"#, if turned.is_empty() { s.fill.as_deref().map(color).unwrap_or("none".into()) } else { "url(#fill)".into() })).replace("{L}", &format!(r#"fill="none" {st}"#)).replace("{S}", &format!(r#"fill="{main}""#)).replace("{C}", &main);
        // A dashed element that is being drawn on would otherwise declare the attribute twice.
        if dash.is_some() || broken.is_some() { for d in [r#" stroke-dasharray="2 22" stroke-linecap="round""#, r#" stroke-dasharray="1 4""#] { b = b.replace(d, ""); } }
        else { b = b.replace(r#"stroke-linecap="round" stroke-dasharray="2 22" stroke-linecap="round""#, r#"stroke-linecap="round" stroke-dasharray="2 22""#); }
        for (n, v) in [("{W}", sw), ("{H}", sh), ("{R}", s.corner_radius), ("{CX}", sw / 2.0), ("{CY}", sh / 2.0), ("{AX}", sw - sh * 0.6), ("{BX}", sh * 0.6), ("{Q1}", sh * 0.28), ("{Q3}", sh * 0.72), ("{Wi}", sw - 22.0), ("{Hi}", sh - 22.0), ("{W90}", sw - 90.0), ("{H90}", sh - 90.0), ("{W110}", sw - 110.0), ("{H110}", sh - 110.0), ("{CXm}", sw / 2.0 - 36.0), ("{CXp}", sw / 2.0 + 36.0), ("{CYm}", sh / 2.0 - 36.0), ("{CYp}", sh / 2.0 + 36.0), ("{H170}", sh - 170.0), ("{W40}", sw - 40.0), ("{G1}", sw / 3.0), ("{G2}", sw * 2.0 / 3.0), ("{V1}", sh / 3.0), ("{V2}", sh * 2.0 / 3.0), ("{T}", sh * 0.69), ("{FS}", sh * 0.55), ("{FT}", sh * 0.5)] { b = b.replace(n, &format!("{v:.2}")); }
        for i in 1..10 { b = b.replace(&format!("{{x{i}}}"), &format!("{:.1}", sw * i as f64 / 10.0)).replace(&format!("{{y{i}}}"), &format!("{:.1}", sh * i as f64 / 9.0)); }
        let (tw, th) = if boxed { (100.0 * k, 100.0 * k) } else { (sw, sh) };
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{vw}" height="{vh}">{turned}<g transform="translate({:.2} {:.2}) scale({k:.4})"{}>{b}</g></svg>"#, (vw - tw) / 2.0, (vh - th) / 2.0, if seen < 1.0 { format!(r#" opacity="{seen:.3}""#) } else { String::new() })
    };
    let to = s.draw_to.clamp(0.0, 1.0);
    if to <= 0.0 { return Ok(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{vw}" height="{vh}"/>"#)); }
    // A broken line cannot be drawn like a pen, so it appears softly.
    if broken.is_some() { let k = if s.draw_on > 0 { smooth(((f + 1.0) / s.draw_on as f64).min(1.0)) } else { 1.0 }; return Ok(build(None, k)); }
    if (s.draw_on > 0 && f < s.draw_on as f64) || to < 1.0 {
        // The whole outline needs a little extra, so that its ends meet; a part of it has to be exact.
        let l = path_len(&build(None, 1.0)).max(1.0) * if to < 1.0 { 1.0 } else { 1.02 };
        let k = if s.draw_on > 0 { smooth(((f + 1.0) / s.draw_on as f64).min(1.0)) } else { 1.0 };
        return Ok(build(Some((k * l * to, l * 1.02)), 1.0));
    }
    Ok(build(None, 1.0))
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
