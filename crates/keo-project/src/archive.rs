//! One portable file with the project and what it uses, to go on editing on another computer.
//! `manifest.json` says what is inside, `project.json` is the edit, and media, looks, fonts and saved versions lie in folders of their own.
use crate::store::Saved;
use keo_core::{invalid, Id, KeoError, Result};
use keo_timeline::{MediaAsset, Project};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

pub const PACKED: &str = "keoz";
/// The largest font and the largest description that are read.
const FONT: u64 = 80 << 20;
const TEXT: u64 = 256 << 20;

fn z(e: zip::result::ZipError) -> KeoError {
    match e {
        zip::result::ZipError::Io(e) => e.into(),
        zip::result::ZipError::InvalidArchive(_) => KeoError::Invalid("This project file is damaged or was not copied completely. Copy it again from the other device.".into()),
        e => KeoError::Invalid(format!("Project file: {e}")),
    }
}
fn luts(p: &mut Project) -> Vec<&mut String> { p.sequences.iter_mut().flat_map(|s| &mut s.tracks).flat_map(|t| &mut t.clips).filter_map(|c| c.grade.lut.as_mut()).filter(|l| !l.starts_with("builtin:")).collect() }
/// Every file of one media item: one, or all pictures of a sequence.
pub fn files(m: &MediaAsset) -> Vec<String> { match &m.sequence { Some(s) => (0..s.count).map(|i| keo_media::probe::numbered(&s.pattern, s.start + i)).collect(), None => vec![m.path.clone()] } }
pub fn bytes(m: &MediaAsset) -> u64 { files(m).iter().filter_map(|f| std::fs::metadata(f).ok()).map(|m| m.len()).sum() }
pub fn missing(m: &MediaAsset) -> bool { files(m).iter().any(|f| !Path::new(f).is_file()) }

/// Which media goes along.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keep { #[default] All, /// Only what a clip uses.
    Used, /// The edit alone.
    None }
/// What to put in the file besides the project itself.
#[derive(Default)]
pub struct Plan {
    pub keep: Keep, /// Media the user left out by hand.
    pub skip: HashSet<Id>,
    /// Family and file of the fonts to take along.
    pub fonts: Vec<(String, PathBuf)>, /// Families the titles use that are not in the file.
    pub other_fonts: Vec<String>,
    pub plugins: Vec<String>,
    pub versions: Vec<(Saved, Project)>, /// What was measured or written down about the media, such as transcripts.
    pub facts: Vec<Fact>, /// Where the user was: playhead and zoom.
    pub view: Value,
    pub app: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Item { pub id: Id, pub name: String, pub kind: String, pub size: u64, pub inside: bool, pub used: bool }
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub format: u32, pub app: String, /// Mac or Windows.
    pub system: String, /// The project this is, on every device.
    pub project: Id, pub name: String, pub at: i64,
    pub width: u32, pub height: u32, pub fps: f64, pub seconds: f64, pub clips: usize,
    pub media: Vec<Item>, pub fonts: Vec<String>, pub other_fonts: Vec<String>, pub plugins: Vec<String>, pub versions: usize, pub view: Value,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fact { pub media: Id, pub kind: String, pub model: String, pub data: Value }
#[derive(Serialize, Deserialize)]
struct Version { id: Id, name: String, at: i64, project: Value }

fn describe(p: &Project) -> Manifest {
    let used = p.used_media();
    Manifest {
        format: 1, system: if cfg!(windows) { "Windows" } else { "Mac" }.into(), project: p.id.clone(), name: p.name.clone(), at: keo_core::now_ms(),
        width: p.settings.width, height: p.settings.height, fps: p.settings.fps.fps(), seconds: p.settings.fps.secs(p.seq().duration() as f64), clips: p.sequences.iter().flat_map(|s| &s.tracks).map(|t| t.clips.len()).sum(),
        media: p.media.iter().map(|m| Item { id: m.id.clone(), name: m.name.clone(), kind: serde_json::to_value(m.kind).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default(), size: m.size, inside: false, used: used.contains(m.id.as_str()) }).collect(),
        ..Default::default()
    }
}
/// Names inside the file. The folders of this computer never appear in it.
#[derive(Default)]
struct Names { of: HashMap<String, String>, used: HashSet<String> }
impl Names {
    fn free(&mut self, dir: &str, stem: &str, ext: &str) -> String {
        let used = &mut self.used;
        (1..).map(|n| if n == 1 { format!("{dir}/{stem}{ext}") } else { format!("{dir}/{stem} {n}{ext}") }).find(|n| used.insert(n.to_lowercase())).unwrap()
    }
    fn place(&mut self, src: &str, dir: &str) -> String {
        if let Some(n) = self.of.get(src) { return n.clone(); }
        // A project from another system may still name a file the way that system does.
        let last = src.rsplit(['/', '\\']).next().unwrap_or(src);
        let f = Path::new(last);
        let ext = f.extension().map(|e| format!(".{}", keo_core::safe_name(&e.to_string_lossy()))).unwrap_or_default();
        let n = self.free(dir, &keo_core::safe_name(&f.file_stem().unwrap_or_default().to_string_lossy()), &ext);
        self.of.insert(src.into(), n.clone()); n
    }
    /// Give a project the names inside the file and forget everything that belongs to this computer only.
    fn travel(&mut self, p: &mut Project) {
        for m in &mut p.media {
            if let Some(s) = &mut m.sequence {
                let key = format!("{}#", s.pattern);
                let pattern = match self.of.get(&key) { Some(n) => n.clone(), None => {
                    let first = keo_media::probe::numbered(&s.pattern, s.start);
                    let ext = Path::new(first.rsplit(['/', '\\']).next().unwrap_or_default()).extension().map(|e| format!(".{}", keo_core::safe_name(&e.to_string_lossy()))).unwrap_or_default();
                    let n = format!("{}/picture_%06d{ext}", self.free("media", &keo_core::safe_name(&m.name), ""));
                    self.of.insert(key, n.clone()); n
                } };
                for i in 0..s.count { let k = s.start + i; self.of.insert(keo_media::probe::numbered(&s.pattern, k), keo_media::probe::numbered(&pattern, k)); }
                m.path = keo_media::probe::numbered(&pattern, s.start); s.pattern = pattern;
            } else { m.path = self.place(&m.path, "media"); }
            m.proxy = None; m.origin = None;
        }
        for l in luts(p) { *l = self.place(l, "luts"); }
        if let Some(o) = p.export.as_object_mut() { o.remove("path"); }
    }
}

/// The whole project with every file. Refused when something is missing.
pub fn pack(p: &Project, out: &Path, progress: &dyn Fn(f64) -> bool) -> Result<()> {
    if let Some(m) = p.media.iter().find(|m| missing(m)) { return invalid(format!("{} is missing. Relink it before making an archive.", m.name)); }
    pack_with(p, &Plan::default(), out, progress).map(|_| ())
}
pub fn pack_with(p: &Project, plan: &Plan, out: &Path, progress: &dyn Fn(f64) -> bool) -> Result<Manifest> {
    if p.media.iter().any(|m| files(m).iter().any(|f| Path::new(f) == out)) { return invalid("Choose another file name"); }
    let used = p.used_media();
    let mut m = Manifest { app: plan.app.clone(), fonts: plan.fonts.iter().map(|f| f.0.clone()).collect(), other_fonts: plan.other_fonts.clone(), plugins: plan.plugins.clone(), versions: plan.versions.len(), view: plan.view.clone(), ..describe(p) };
    m.fonts.sort(); m.fonts.dedup();
    for (i, a) in m.media.iter_mut().zip(&p.media) {
        i.inside = !missing(a) && !plan.skip.contains(&a.id) && match plan.keep { Keep::All => true, Keep::Used => used.contains(a.id.as_str()), Keep::None => false };
        i.size = if missing(a) { a.size } else { bytes(a) };
    }
    let mut names = Names::default();
    let mut q = p.clone();
    // The looks belong to the edit and are tiny, so they always go along.
    let mut looks: Vec<String> = luts(&mut q).into_iter().map(|l| l.clone()).filter(|l| Path::new(l).is_file()).collect();
    names.travel(&mut q);
    let mut versions = vec![];
    for (s, v) in &plan.versions {
        let mut v = v.clone(); looks.extend(luts(&mut v).into_iter().map(|l| l.clone()).filter(|l| Path::new(l).is_file()));
        names.travel(&mut v); versions.push(Version { id: s.id.clone(), name: s.name.clone(), at: s.at, project: serde_json::to_value(&v)? });
    }
    let mut todo: Vec<(PathBuf, String)> = vec![]; let mut listed = HashSet::new();
    let own: Vec<String> = m.media.iter().zip(&p.media).filter(|(i, _)| i.inside).flat_map(|(_, a)| files(a)).chain(looks).collect();
    for f in own { if listed.insert(f.clone()) { let n = names.of[&f].clone(); todo.push((f.into(), n)); } }
    for (_, f) in &plan.fonts { let k = f.to_string_lossy().into_owned(); if listed.insert(k.clone()) { let n = names.place(&k, "fonts"); todo.push((f.clone(), n)); } }
    let total: u64 = todo.iter().filter_map(|f| std::fs::metadata(&f.0).ok()).map(|m| m.len()).sum();
    let folder = out.parent().unwrap_or(Path::new("."));
    if keo_core::machine::free_space(folder).is_some_and(|f| f < total + (64 << 20)) { return invalid(format!("There is not enough room there. The project file needs {}.", size(total))); }
    let tmp = out.with_file_name(format!(".{}", keo_core::new_id("pack")));
    let r = (|| {
        let mut w = ZipWriter::new(File::create(&tmp)?);
        let small = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (n, d) in [("manifest.json", serde_json::to_vec(&m)?), ("project.json", serde_json::to_vec(&q)?)] { w.start_file(n, small).map_err(z)?; w.write_all(&d)?; }
        if !plan.facts.is_empty() { w.start_file("facts.json", small).map_err(z)?; w.write_all(&serde_json::to_vec(&plan.facts)?)?; }
        for (i, v) in versions.iter().enumerate() { w.start_file(format!("versions/{}.json", i + 1), small).map_err(z)?; w.write_all(&serde_json::to_vec(v)?)?; }
        let (mut done, mut buf) = (0u64, vec![0u8; 1 << 20]);
        for (src, name) in &todo {
            w.start_file(name.as_str(), SimpleFileOptions::default().compression_method(CompressionMethod::Stored).large_file(true)).map_err(z)?;
            let mut f = File::open(src)?;
            loop { let n = f.read(&mut buf)?; if n == 0 { break; } w.write_all(&buf[..n])?; done += n as u64; if !progress((done as f64 / total.max(1) as f64).min(0.999)) { return Err(KeoError::Cancelled); } }
        }
        w.finish().map_err(z)?.sync_all()?;
        Ok(std::fs::rename(&tmp, out)?)
    })();
    if r.is_err() { let _ = std::fs::remove_file(&tmp); }
    r.map(|_| m)
}
pub fn size(b: u64) -> String { if b >= 1 << 30 { format!("{:.1} GB", b as f64 / (1u64 << 30) as f64) } else { format!("{} MB", (b >> 20).max(1)) } }

type Zip = ZipArchive<File>;
fn open(file: &Path) -> Result<Zip> { ZipArchive::new(File::open(file)?).map_err(z) }
fn entry(a: &mut Zip, name: &str, most: u64) -> Result<Vec<u8>> {
    let mut s = vec![]; let e = a.by_name(name).map_err(|e| if matches!(e, zip::result::ZipError::FileNotFound) { KeoError::NotFound(format!("{name} in this project file")) } else { z(e) })?;
    if e.size() > most { return invalid("This project file is not valid"); }
    e.take(most).read_to_end(&mut s)?; Ok(s)
}
fn inside(a: &Zip, name: &str) -> bool { a.index_for_name(name).is_some() }
/// What a project file holds, without unpacking it. Files made before there was a manifest are described from the project.
pub fn peek(file: &Path) -> Result<(Manifest, Project)> { let mut a = open(file)?; look(&mut a, file) }
fn look(a: &mut Zip, file: &Path) -> Result<(Manifest, Project)> {
    let s = entry(a, "project.json", TEXT).map_err(|e| if matches!(e, KeoError::NotFound(_)) { KeoError::Invalid("This is not a KEO Studio project file".into()) } else { e })?;
    let p = crate::parse(&s)?;
    let mut m = describe(&p);
    match entry(a, "manifest.json", TEXT).ok().and_then(|b| serde_json::from_slice::<Manifest>(&b).ok()) {
        // The project decides which project this is and what it needs; the manifest adds the rest.
        Some(o) => { let sizes: HashMap<Id, u64> = o.media.iter().map(|i| (i.id.clone(), i.size)).collect(); for i in &mut m.media { if let Some(s) = sizes.get(&i.id) { i.size = *s; } } m = Manifest { media: m.media, project: m.project, name: m.name, clips: m.clips, seconds: m.seconds, width: m.width, height: m.height, fps: m.fps, ..o }; }
        None => { m.system.clear(); m.at = std::fs::metadata(file).and_then(|x| x.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64); }
    }
    for (i, x) in m.media.iter_mut().zip(&p.media) { i.inside = files(x).iter().all(|f| inside(a, f)); }
    Ok((m, p))
}
pub struct Unpacked { pub project: Project, pub manifest: Manifest, /// Name, time and project of every saved version.
    pub versions: Vec<(Id, String, i64, Project)>, pub facts: Vec<Fact>, /// File name and contents.
    pub fonts: Vec<(String, Vec<u8>)> }
/// A name inside the file that is safe to use below a folder.
fn safe(n: &str, dirs: &[&str]) -> bool { let p = Path::new(n); !n.contains(['\\', ':']) && p.components().all(|c| matches!(c, Component::Normal(_))) && dirs.iter().any(|d| p.starts_with(d)) }

/// Unpack below `dir`, a new folder that is removed again when this fails. `have` names media this computer already has, which is used where it lies.
pub fn unpack_with(file: &Path, dir: &Path, have: &dyn Fn(&MediaAsset) -> Option<MediaAsset>, progress: &dyn Fn(f64) -> bool) -> Result<Unpacked> {
    if dir.exists() { return invalid("That folder already exists"); }
    let mut a = open(file)?;
    let (manifest, mut p) = look(&mut a, file)?;
    let mut todo: Vec<String> = vec![]; let mut listed = HashSet::new();
    let abs = |s: &str| -> String { if safe(s, &["media", "luts"]) { s.split('/').fold(dir.to_path_buf(), |d, c| d.join(c)).to_string_lossy().into_owned() } else { String::new() } };
    let place = |m: &mut MediaAsset| { m.path = abs(&m.path); if let Some(s) = &mut m.sequence { let rel = std::mem::take(&mut s.pattern); if safe(&rel, &["media"]) { s.pattern = rel.split('/').fold(PathBuf::from(dir.to_string_lossy().replace('%', "%%")), |d, c| d.join(c)).to_string_lossy().into_owned(); } } m.proxy = None; };
    let mut at: HashMap<Id, MediaAsset> = HashMap::new();
    for m in &mut p.media {
        if let Some(l) = have(m) { m.path = l.path; m.sequence = l.sequence; m.proxy = l.proxy; }
        else { for f in files(m) { if safe(&f, &["media"]) && inside(&a, &f) && listed.insert(f.clone()) { todo.push(f); } } place(m); }
        at.insert(m.id.clone(), m.clone());
    }
    let facts = entry(&mut a, "facts.json", TEXT).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut versions = vec![];
    for i in 1..=manifest.versions.min(200) {
        // A version that cannot be read does not stop the edit from arriving.
        let Some(v) = entry(&mut a, &format!("versions/{i}.json"), TEXT).ok().and_then(|b| serde_json::from_slice::<Version>(&b).ok()) else { continue };
        let Ok(mut q) = serde_json::to_vec(&v.project).map_err(KeoError::from).and_then(|b| crate::parse(&b)) else { continue };
        for m in &mut q.media { match at.get(&m.id) { Some(n) => { m.path = n.path.clone(); m.sequence = n.sequence.clone(); m.proxy = None; } None => place(m) } }
        for l in luts(&mut q) { if safe(l, &["luts"]) && inside(&a, l) && listed.insert(l.clone()) { todo.push(l.clone()); } *l = abs(l); }
        versions.push((v.id, v.name, v.at, q));
    }
    for l in luts(&mut p) { if safe(l, &["luts"]) && inside(&a, l) && listed.insert(l.clone()) { todo.push(l.clone()); } *l = abs(l); }
    let mut total = 0u64; for n in &todo { total += a.by_name(n).map_err(z)?.size(); }
    let near = dir.ancestors().find(|d| d.exists()).unwrap_or(Path::new("."));
    if keo_core::machine::free_space(near).is_some_and(|f| f < total + (200 << 20)) { return invalid(format!("There is not enough room on this computer. The files in this project need {}.", size(total))); }
    let r = (|| {
        let (mut done, mut buf) = (0u64, vec![0u8; 1 << 20]);
        for n in &todo {
            let to = PathBuf::from(abs(n)); std::fs::create_dir_all(to.parent().unwrap_or(dir))?;
            let mut e = a.by_name(n).map_err(z)?; let (want, mut got) = (e.size(), 0u64);
            let mut f = File::create(&to)?;
            loop {
                // The zip reader compares checksums at the end, so a file that was damaged on the way is noticed here.
                let k = e.read(&mut buf).map_err(|_| KeoError::Invalid(format!("{} is damaged in this project file. Copy the project file again from the other device.", n.rsplit('/').next().unwrap_or(n))))?;
                if k == 0 { break; } got += k as u64; if got > want { return invalid("This project file is not valid"); }
                f.write_all(&buf[..k])?; done += k as u64; if !progress((done as f64 / total.max(1) as f64).min(0.99)) { return Err(KeoError::Cancelled); }
            }
        }
        let mut fonts = vec![];
        let list: Vec<String> = a.file_names().filter(|n| safe(n, &["fonts"]) && !n.ends_with('/')).map(String::from).take(60).collect();
        for n in list { if matches!(keo_media::probe::ext(&n).as_str(), "ttf" | "otf" | "ttc") { fonts.push((n["fonts/".len()..].replace('/', "-"), entry(&mut a, &n, FONT)?)); } }
        Ok(fonts)
    })();
    match r { Ok(fonts) => { crate::refresh(&mut p); Ok(Unpacked { project: p, manifest, versions, facts, fonts }) } Err(e) => { if dir.exists() { let _ = std::fs::remove_dir_all(dir); } Err(e) } }
}
/// A new folder for a project called `name` inside `into`.
pub fn folder(into: &Path, name: &str) -> (PathBuf, String) { let base = keo_core::safe_name(name); ((1..).map(|n| into.join(if n == 1 { base.clone() } else { format!("{base} {n}") })).find(|d| !d.exists()).unwrap(), base) }
/// Unpack into a new folder inside `into` as a project of its own and return the project file.
pub fn unpack(file: &Path, into: &Path, progress: &dyn Fn(f64) -> bool) -> Result<PathBuf> {
    let (dir, base) = folder(into, &peek(file)?.0.name);
    let mut u = unpack_with(file, &dir, &|_| None, progress)?;
    u.project.id = keo_core::new_id("prj");
    let out = dir.join(format!("{base}.{}", crate::EXT));
    crate::save(&u.project, &out)?;
    Ok(out)
}
