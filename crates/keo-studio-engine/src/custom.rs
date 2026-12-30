//! Custom colour: studies the light and colours of a picture or clip and gives them to other clips.
//! Everything happens on this computer. The result is an ordinary colour table (.cube), so it plays, exports and is undone like any other look.
use crate::{library::source, tasks::Ctx, tools::{clip, media_of}, view::still};
use base64::Engine as _;
use keo_core::{data_dir, hash64, invalid, KeoError, Result};
use keo_timeline::*;
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// Lightness, then the green-red and blue-yellow directions, spaced the way eyes see them.
type Lab = [f32; 3];
fn linear(v: f32) -> f32 { if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }
fn gamma(v: f32) -> f32 { if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 } }
fn lab(c: [f32; 3]) -> Lab {
    let [r, g, b] = c.map(linear);
    let l = (0.41222146 * r + 0.53633255 * g + 0.051445995 * b).cbrt();
    let m = (0.2119035 * r + 0.6806995 * g + 0.10739696 * b).cbrt();
    let s = (0.08830246 * r + 0.28171884 * g + 0.6299787 * b).cbrt();
    [0.21045426 * l + 0.7936178 * m - 0.004072047 * s, 1.9779985 * l - 2.4285922 * m + 0.4505937 * s, 0.025904037 * l + 0.78277177 * m - 0.80867577 * s]
}
/// May be outside 0..1 when the screen cannot show the colour.
fn flat(c: Lab) -> [f32; 3] {
    let l = (c[0] + 0.39633778 * c[1] + 0.21580376 * c[2]).powi(3);
    let m = (c[0] - 0.105561346 * c[1] - 0.06385417 * c[2]).powi(3);
    let s = (c[0] - 0.08948418 * c[1] - 1.2914855 * c[2]).powi(3);
    [4.0767417 * l - 3.3077116 * m + 0.23096994 * s, -1.268438 * l + 2.6097574 * m - 0.34131938 * s, -0.0041960863 * l - 0.7034186 * m + 1.7076147 * s]
}
/// Keeps lightness and hue, and gives up only as much colour as the screen cannot show.
fn shown(c: Lab) -> [f32; 3] {
    let fits = |k: f32| flat([c[0], c[1] * k, c[2] * k]).iter().all(|v| (-0.0005..=1.0005).contains(v));
    let k = if fits(1.0) { 1.0 } else { let (mut a, mut b) = (0.0f32, 1.0f32); for _ in 0..12 { let m = (a + b) / 2.0; if fits(m) { a = m } else { b = m } } a };
    flat([c[0], c[1] * k, c[2] * k]).map(|v| gamma(v.clamp(0.0, 1.0)))
}

const STEPS: usize = 32;
const ZONES: usize = 5;
/// What a picture looks like: how its light is spread, and the colour of its dark, middle and bright parts.
#[derive(Debug, Clone)]
pub struct Study { light: [f32; STEPS + 1], /// For every zone: two colour directions and how lively the colours are.
    zones: [[f32; 3]; ZONES], pub colors: Vec<String>, chroma: f32 }
fn at(t: &[f32], x: f32) -> f32 { let q = x.clamp(0.0, 1.0) * (t.len() - 1) as f32; let i = (q as usize).min(t.len() - 2); t[i] + (t[i + 1] - t[i]) * (q - i as f32) }
impl Study {
    /// Pictures as rows of RGBA, all of one look.
    pub fn new(pictures: &[(Vec<u8>, usize)]) -> Result<Self> {
        let mut px: Vec<Lab> = vec![];
        for (d, w) in pictures {
            let rows: Vec<&[u8]> = d.chunks_exact(w * 4).collect();
            // Black bars above and below are not part of the look.
            let bar = |r: &&[u8]| r.chunks_exact(4).all(|p| p[3] < 128 || p[..3].iter().all(|v| *v < 18));
            let (a, b) = (rows.iter().take_while(|r| bar(r)).count(), rows.iter().rev().take_while(|r| bar(r)).count());
            let rows = if a + b < rows.len() { &rows[a..rows.len() - b] } else { &rows[..] };
            let step = ((rows.len() * w) as f64 / 24_000.0).sqrt().ceil().max(1.0) as usize;
            for r in rows.iter().step_by(step) { for p in r.chunks_exact(4).step_by(step) { if p[3] >= 128 { px.push(lab([p[0], p[1], p[2]].map(|v| v as f32 / 255.0))); } } }
        }
        if px.len() < 64 { return invalid("There is no picture here to take the colours from"); }
        px.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let n = px.len();
        let light = std::array::from_fn(|i| px[(i * (n - 1)) / STEPS][0]);
        let zones = std::array::from_fn(|z| {
            let mid = (z as f32 + 0.5) / ZONES as f32;
            let (mut s, mut a, mut b) = (1e-6f64, 0.0f64, 0.0f64);
            let weight = |i: usize| { let d = (i as f32 / n as f32 - mid) * ZONES as f32 * 0.9; (-d * d).exp() as f64 };
            for (i, p) in px.iter().enumerate() { let w = weight(i); s += w; a += w * p[1] as f64; b += w * p[2] as f64; }
            let (a, b) = (a / s, b / s);
            let v: f64 = px.iter().enumerate().map(|(i, p)| weight(i) * ((p[1] as f64 - a).powi(2) + (p[2] as f64 - b).powi(2))).sum::<f64>() / s;
            [a as f32, b as f32, v.sqrt() as f32]
        });
        Ok(Self { light, zones, colors: palette(&px), chroma: px.iter().map(|p| p[1].hypot(p[2])).sum::<f32>() / n as f32 })
    }
    fn rank(&self, l: f32) -> f32 {
        let i = self.light.partition_point(|v| *v < l);
        if i == 0 { return 0.0; }
        if i > STEPS { return 1.0; }
        let (a, b) = (self.light[i - 1], self.light[i]);
        (i as f32 - 1.0 + if b > a { (l - a) / (b - a) } else { 0.0 }) / STEPS as f32
    }
    fn zone(&self, rank: f32) -> [f32; 3] { let x = ((rank * ZONES as f32 - 0.5) / (ZONES - 1) as f32).clamp(0.0, 1.0); std::array::from_fn(|k| at(&self.zones.map(|z| z[k]), x)) }
    /// In everyday words.
    pub fn words(&self) -> String {
        let (low, mid, high) = (at(&self.light, 0.03), at(&self.light, 0.5), at(&self.light, 0.97));
        let heat = (self.zones[2][2 - 1] + self.zones[3][1] + self.zones[4][1]) / 3.0;
        let mut v = vec![if mid < 0.36 { "dark" } else if mid > 0.68 { "bright" } else { "medium light" }];
        if low > 0.24 { v.push("faded blacks"); } else if high - low > 0.78 { v.push("strong contrast"); } else if high - low < 0.5 { v.push("soft contrast"); }
        v.push(if self.chroma < 0.012 { "black and white" } else if self.chroma < 0.04 { "quiet colours" } else if self.chroma > 0.1 { "vivid colours" } else { "natural colours" });
        if self.chroma >= 0.012 { if heat > 0.022 { v.push("warm"); } else if heat < -0.012 { v.push("cool"); } }
        let tint = |z: [f32; 3]| if z[0].hypot(z[1]) < 0.018 { None } else { Some(["red", "orange", "yellow", "green", "teal", "blue", "violet", "pink"][(((z[1].atan2(z[0]).to_degrees() + 360.0 - 5.0) % 360.0) / 45.0) as usize % 8]) };
        let mut s = v.join(", ");
        if self.chroma >= 0.012 { match (tint(self.zones[0]), tint(self.zones[4])) { (Some(a), Some(b)) if a != b => s += &format!(", {a} in the shadows and {b} in the light"), (Some(a), None) => s += &format!(", {a} in the shadows"), (None, Some(b)) => s += &format!(", {b} in the light"), _ => {} } }
        s[..1].to_uppercase() + &s[1..]
    }
}
/// Five colours that stand for the picture, from dark to bright.
fn palette(px: &[Lab]) -> Vec<String> {
    let p: Vec<Lab> = px.iter().step_by((px.len() / 3000).max(1)).copied().collect();
    let mut c: Vec<Lab> = vec![p[p.len() / 2]];
    let far = |a: &Lab, b: &Lab| (a[0] - b[0]).powi(2) * 0.6 + ((a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)) * 4.0;
    while c.len() < 5 { let n = *p.iter().max_by(|a, b| { let d = |x: &Lab| c.iter().map(|c| far(c, x)).fold(f32::MAX, f32::min); d(a).total_cmp(&d(b)) }).unwrap(); c.push(n); }
    for _ in 0..8 {
        let mut s = [[0f32; 4]; 5];
        for x in &p { let i = (0..5).min_by(|a, b| far(&c[*a], x).total_cmp(&far(&c[*b], x))).unwrap(); for k in 0..3 { s[i][k] += x[k]; } s[i][3] += 1.0; }
        for i in 0..5 { if s[i][3] > 0.0 { c[i] = [s[i][0] / s[i][3], s[i][1] / s[i][3], s[i][2] / s[i][3]]; } }
    }
    c.sort_by(|a, b| a[0].total_cmp(&b[0]));
    c.iter().map(|x| { let q = shown(*x).map(|v| (v * 255.0).round() as u8); format!("#{:02x}{:02x}{:02x}", q[0], q[1], q[2]) }).collect()
}

/// How much of each part is taken over, 0..1.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
pub struct Amount { pub light: f32, pub color: f32, /// How much skin keeps its own colour.
    pub skin: f32 }
impl Default for Amount { fn default() -> Self { Self { light: 0.7, color: 1.0, skin: 0.7 } } }

const N: usize = 33;
/// The colour table that makes `from` look like `to`: N * N * N colours, red changing fastest.
pub fn table(from: &Study, to: &Study, how: Amount) -> Vec<[f32; 3]> {
    let how = Amount { light: how.light.clamp(0.0, 1.0), color: how.color.clamp(0.0, 1.5), skin: how.skin.clamp(0.0, 1.0) };
    // The light curve follows the other picture, but never so steeply that skies break into bands or shadows into noise.
    const M: usize = 64;
    let mut t: Vec<f32> = (0..=M).map(|i| { let l = i as f32 / M as f32; let r = from.rank(l);
        // Past the darkest and brightest parts of this picture there is nothing to compare, so the change fades out there.
        let past = if l < from.light[0] { l - from.light[0] } else if l > from.light[STEPS] { l - from.light[STEPS] } else { 0.0 };
        l + (at(&to.light, r) + past * 0.6 - l) * how.light }).collect();
    for _ in 0..4 { let s = t.clone(); for i in 1..M { t[i] = (s[i - 1] + s[i] * 2.0 + s[i + 1]) / 4.0; } }
    let (lo, hi) = (0.3 / M as f32, 2.2 / M as f32);
    for i in M / 2..M { t[i + 1] = t[i + 1].clamp(t[i] + lo, t[i] + hi); }
    for i in (0..M / 2).rev() { t[i] = t[i].clamp(t[i + 1] - hi, t[i + 1] - lo); }
    let mut out = Vec::with_capacity(N * N * N);
    for b in 0..N { for g in 0..N { for r in 0..N {
        let c = lab([r, g, b].map(|v| v as f32 / (N - 1) as f32));
        let rank = from.rank(c[0]);
        let (a, z) = (from.zone(rank), to.zone(rank));
        let lively = ((z[2] + 0.006) / (a[2] + 0.006)).clamp(0.35, 2.0);
        // Very saturated colours are moved less than quiet ones: a red car should not turn grey because the other picture had none.
        let calm = 1.0 / (1.0 + (c[1].hypot(c[2]) / 0.22).powi(4));
        let k = 1.0 + (lively - 1.0) * (0.45 + 0.55 * calm);
        let to = [(c[1] - a[0]) * k + z[0], (c[2] - a[1]) * k + z[1]];
        // Skin of every tone sits in one narrow direction of colour.
        let chroma = c[1].hypot(c[2]);
        let turn = (c[2].atan2(c[1]).to_degrees() - 52.0) / 24.0;
        let skin = (-turn * turn).exp() * smooth(0.02, 0.05, chroma) * (1.0 - smooth(0.15, 0.2, chroma)) * smooth(0.25, 0.42, c[0]) * how.skin * 0.85;
        let w = how.color * (1.0 - skin);
        let l = at(&t, c[0]).clamp(0.0, 1.0);
        // Pure black and white stay clean.
        let ends = smooth(0.0, 0.12, l) * (1.0 - 0.75 * smooth(0.9, 1.0, l));
        out.push(shown([l, c[1] + (to[0] - c[1]) * w * ends, c[2] + (to[1] - c[2]) * w * ends]));
    } } }
    out
}
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Writes the table once; the same one is found again by its contents.
fn save(name: &str, t: &[[f32; 3]]) -> Result<String> {
    let mut s = format!("# Made with KEO Studio from the colours of another picture\nLUT_3D_SIZE {N}\n");
    for c in t { s += &format!("{:.4} {:.4} {:.4}\n", c[0], c[1], c[2]); }
    let d = data_dir().join("custom-looks");
    std::fs::create_dir_all(&d)?;
    let clean: String = name.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).take(40).collect();
    let f = d.join(format!("Custom {} {:06x}.cube", clean.trim(), hash64(&s) & 0xff_ffff));
    if !f.is_file() { let t = f.with_extension(keo_core::new_id("tmp")); std::fs::write(&t, s)?; std::fs::rename(t, &f)?; }
    Ok(f.to_string_lossy().into())
}

/// Where the look comes from: a file, something in the project, or a clip as it looks now.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reference { Path(String), Media(String), Clip(String) }
const SIDE: u32 = 256;
fn sized(p: &Project) -> (u32, u32) { (SIDE, (SIDE * p.settings.height / p.settings.width.max(1)).clamp(2, SIDE * 3) & !1) }
/// Moments of a clip, on its own and filling the frame.
fn frames(p: &Project, c: &Clip, moments: &[f64]) -> Result<Vec<(Vec<u8>, usize)>> {
    let mut c = c.clone();
    c.transition_in = None; c.transition_out = None;
    c.animation_in = None; c.animation_out = None; c.animation_combo = None;
    c.transform = Default::default(); c.fit = Fit::Cover; c.masks.clear();
    let (start, len) = (c.start, c.duration);
    let mut t = Track::new(TrackKind::Video, "V");
    t.clips = vec![c];
    let mut q = p.clone();
    q.seq_mut().tracks = vec![t];
    let (w, h) = sized(p);
    moments.iter().map(|k| Ok((still(&q, start + ((len - 1) as f64 * k) as i64, w, h)?, w as usize))).collect()
}
fn file_frames(m: &MediaAsset) -> Result<Vec<(Vec<u8>, usize)>> {
    let when: Vec<f64> = if m.is_still() { vec![0.0] } else { [0.1, 0.3, 0.5, 0.7, 0.9].iter().map(|k| m.duration * k).collect() };
    let v: Vec<_> = when.iter().filter_map(|s| { let i = image::open(keo_media::thumbs::thumb(&source(m), *s).ok()?).ok()?.to_rgba8(); let w = i.width() as usize; Some((i.into_raw(), w)) }).collect();
    if v.is_empty() { return invalid(format!("{} could not be opened as a picture or video", m.name)); }
    Ok(v)
}
struct Known { name: String, study: Study, picture: String }
fn learn(p: &Project, r: &Reference) -> Result<Arc<Known>> {
    static KEPT: Mutex<Vec<(u64, Arc<Known>)>> = Mutex::new(vec![]);
    let (key, name, media) = match r {
        Reference::Clip(id) => { let c = clip(p, id)?; (format!("{}{:?}", serde_json::to_string(c).unwrap_or_default(), p.settings.width), c.name.clone(), None) }
        Reference::Path(f) => {
            let q = Path::new(f);
            if !q.is_absolute() || !q.is_file() { return Err(KeoError::NotFound(format!("the file {f}"))); }
            let when = q.metadata().and_then(|m| m.modified()).map(|t| format!("{t:?}")).unwrap_or_default();
            (format!("{f}{when}"), String::new(), Some(keo_project::asset(f)?))
        }
        Reference::Media(id) => { let m = p.media(id).ok_or_else(|| KeoError::NotFound("That file is not in the project".into()))?; (format!("{}{}", m.path, m.id), String::new(), Some(m.clone())) }
    };
    let key = hash64(&key);
    if let Some(k) = KEPT.lock().iter().find(|k| k.0 == key) { return Ok(k.1.clone()); }
    let (name, shots) = match (&media, r) {
        (Some(m), _) => { if !m.is_visual() { return invalid("Choose a picture or a video"); } (m.name.rsplit_once('.').map(|x| x.0).unwrap_or(&m.name).to_string(), file_frames(m)?) }
        (None, Reference::Clip(id)) => (name, frames(p, clip(p, id)?, &[0.1, 0.3, 0.5, 0.7, 0.9])?),
        _ => unreachable!(),
    };
    let study = Study::new(&shots)?;
    let (d, w) = &shots[shots.len() / 2];
    let i = image::RgbaImage::from_raw(*w as u32, (d.len() / 4 / w) as u32, d.clone()).ok_or_else(|| KeoError::Invalid("picture".into()))?;
    let mut b = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(image::DynamicImage::ImageRgba8(i).thumbnail(400, 400).to_rgb8()).write_to(&mut b, image::ImageFormat::Jpeg).map_err(|e| KeoError::Invalid(e.to_string()))?;
    let k = Arc::new(Known { name, study, picture: format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(b.into_inner())) });
    let mut l = KEPT.lock();
    l.retain(|x| x.0 != key);
    l.push((key, k.clone()));
    if l.len() > 12 { l.remove(0); }
    Ok(k)
}
/// What the look of a picture or clip is made of.
pub fn study(p: &Project, r: &Reference) -> Result<Value> { let k = learn(p, r)?; Ok(json!({"name": k.name, "about": k.study.words(), "colors": k.study.colors, "picture": k.picture})) }

/// Gives clips the light and colours of the reference. Clips cut from one recording share one table, so a cut never changes colour.
pub fn apply(p: &Project, r: &Reference, ids: Option<&[String]>, how: Amount, strength: f64, c: &Ctx) -> Result<(Project, String)> {
    c.note("Studying the colours");
    let k = learn(p, r)?;
    let own = match r { Reference::Clip(id) => Some(id.as_str()), _ => None };
    let mut groups: BTreeMap<String, Vec<&Clip>> = BTreeMap::new();
    for x in p.seq().tracks.iter().filter(|t| t.kind == TrackKind::Video).flat_map(|t| &t.clips) {
        if ids.is_some_and(|l| !l.contains(&x.id)) || Some(x.id.as_str()) == own { continue; }
        if !media_of(p, x).is_ok_and(|m| m.is_visual()) { continue; }
        let g = Grade { lut: None, lut_intensity: 1.0, ..x.grade.clone() };
        groups.entry(format!("{}{}", x.media_id().unwrap_or(""), serde_json::to_string(&g).unwrap_or_default())).or_default().push(x);
    }
    if groups.is_empty() { return invalid(if ids.is_some() { "Select a video or photo clip first" } else { "There is no video or photo on the timeline yet" }); }
    let (total, mut q, mut n) = (groups.len(), p.clone(), 0);
    for (i, g) in groups.values().enumerate() {
        c.check()?;
        c.note(&format!("Colouring {}", g[0].name));
        let mut shots = vec![];
        let few: &[f64] = if g.len() > 2 { &[0.5] } else { &[0.15, 0.5, 0.85] };
        for x in g.iter().step_by(g.len().div_ceil(6)) { let mut y = (*x).clone(); y.grade.lut = None; y.effects.clear(); shots.extend(frames(p, &y, few)?); }
        let lut = save(&k.name, &table(&Study::new(&shots)?, &k.study, how))?;
        let l: Vec<EditCommand> = g.iter().map(|x| EditCommand::SetGrade { clip_id: x.id.clone(), grade: GradePatch { lut: Some(Some(lut.clone())), lut_intensity: Some(strength.clamp(0.0, 1.0)), ..Default::default() } }).collect();
        n += l.len();
        q = ops::apply(&q, &l)?.0;
        c.progress((i + 1) as f64 / total as f64);
    }
    Ok((q, format!("Gave {n} {} the colours of {}", if n == 1 { "clip" } else { "clips" }, k.name)))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A made-up picture: a grey ramp with blue, green, red and skin patches.
    fn picture(change: impl Fn([f32; 3]) -> [f32; 3]) -> (Vec<u8>, usize) {
        let mut v = vec![];
        for y in 0..96 { for x in 0..128 {
            let l = x as f32 / 127.0;
            let c = match y / 16 { 0 => [l * 0.4, l * 0.5, l], 1 => [l * 0.35, l * 0.7, l * 0.3], 2 => [l, l * 0.3, l * 0.25], 3 => [l * 0.9, l * 0.66, l * 0.54], _ => [l; 3] };
            v.extend(change(c).map(|x| (x.clamp(0.0, 1.0) * 255.0) as u8)); v.push(255);
        } }
        (v, 128)
    }
    fn look(t: &[[f32; 3]], c: [f32; 3]) -> [f32; 3] { let i = c.map(|v| (v * (N - 1) as f32).round() as usize); t[i[0] + N * (i[1] + N * i[2])] }
    #[test]
    fn colours_there_and_back() {
        for c in [[0.0; 3], [1.0; 3], [0.2, 0.5, 0.9], [1.0, 0.0, 0.0]] { let d = shown(lab(c)); assert!(c.iter().zip(d).all(|(a, b)| (a - b).abs() < 0.01), "{c:?} {d:?}"); }
    }
    #[test]
    fn the_same_picture_changes_nothing() {
        let s = Study::new(&[picture(|c| c)]).unwrap();
        let t = table(&s, &s, Amount::default());
        for c in [[0.25, 0.25, 0.25], [0.5, 0.5, 0.5], [0.75, 0.5, 0.375], [0.25, 0.375, 0.75]] { let d = look(&t, c); assert!(c.iter().zip(d).all(|(a, b)| (a - b).abs() < 0.06), "{c:?} {d:?}"); }
    }
    #[test]
    fn warm_dark_and_grey_carry_over() {
        let s = Study::new(&[picture(|c| c)]).unwrap();
        let all = Amount { light: 1.0, color: 1.0, skin: 0.0 };
        let g = [0.5; 3];
        let warm = look(&table(&s, &Study::new(&[picture(|c| [c[0] * 1.1 + 0.05, c[1], c[2] * 0.7])]).unwrap(), all), g);
        assert!(warm[0] > warm[2] + 0.1, "{warm:?}");
        let dark = look(&table(&s, &Study::new(&[picture(|c| c.map(|v| v * 0.5))]).unwrap(), all), g);
        assert!(dark[1] < 0.36, "{dark:?}");
        let grey = Study::new(&[picture(|c| [c[1]; 3])]).unwrap();
        let blue = look(&table(&s, &grey, all), [0.25, 0.375, 0.75]);
        assert!(blue[2] - blue[0] < 0.36, "{blue:?}");
        assert!(grey.words().contains("black and white"), "{}", grey.words());
    }
    #[test]
    fn skin_is_kept_when_asked() {
        let s = Study::new(&[picture(|c| c)]).unwrap();
        let teal = Study::new(&[picture(|c| [c[0] * 0.7, c[1], c[2] * 1.2])]).unwrap();
        let skin = [0.75, 0.5625, 0.46875];
        let far = |k: f32| { let d = lab(look(&table(&s, &teal, Amount { light: 0.0, color: 1.0, skin: k }), skin)); let c = lab(skin); (d[1] - c[1]).hypot(d[2] - c[2]) };
        assert!(far(1.0) < far(0.0) * 0.45, "{} {}", far(1.0), far(0.0));
    }
    #[test]
    fn no_steps_and_no_folds() {
        let s = Study::new(&[picture(|c| c)]).unwrap();
        let odd = Study::new(&[picture(|c| c.map(|v| if v > 0.5 { 0.95 } else { 0.05 }))]).unwrap();
        let t = table(&s, &odd, Amount { light: 1.0, color: 1.0, skin: 0.5 });
        let l: Vec<f32> = (0..N).map(|i| lab(look(&t, [i as f32 / (N - 1) as f32; 3]))[0]).collect();
        for w in l.windows(2) { assert!(w[1] >= w[0] - 0.002 && w[1] - w[0] < 0.2, "{l:?}"); }
    }
    #[test]
    fn bars_are_left_out() {
        let (mut d, w) = picture(|c| c.map(|v| 0.4 + v * 0.5));
        let plain = Study::new(&[(d.clone(), w)]).unwrap();
        let bar = vec![[0u8, 0, 0, 255]; w * 30].concat();
        d = [bar.clone(), d, bar].concat();
        assert!((Study::new(&[(d, w)]).unwrap().light[2] - plain.light[2]).abs() < 0.02);
    }
}
