//! Project files, undo history, recovery, versions, archives and the local database.
pub mod archive;
pub mod history;
pub mod store;
pub use history::History;
pub use store::{store, Store};

use keo_core::{invalid, new_id, KeoError, Result};
use keo_timeline::{MediaAsset, Project, PROJECT_VERSION};
use std::path::{Path, PathBuf};

pub const EXT: &str = "keo";

/// Write a whole file or nothing.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(d) = path.parent() { std::fs::create_dir_all(d)?; }
    let tmp = path.with_file_name(format!(".{}.{}", path.file_name().unwrap_or_default().to_string_lossy(), new_id("tmp")));
    let r = (|| { use std::io::Write; let mut f = std::fs::File::create(&tmp)?; f.write_all(data)?; f.sync_all()?; std::fs::rename(&tmp, path) })();
    if r.is_err() { let _ = std::fs::remove_file(&tmp); }
    Ok(r?)
}
pub fn save(p: &Project, path: &Path) -> Result<()> { write_atomic(path, &serde_json::to_vec(p)?) }
pub fn parse(data: &[u8]) -> Result<Project> {
    let v: serde_json::Value = serde_json::from_slice(data).map_err(|_| KeoError::Invalid("This is not a KEO Studio project, or the file is damaged".into()))?;
    let ver = v["format_version"].as_u64().unwrap_or(0);
    if ver > PROJECT_VERSION as u64 { return invalid("This project was made with a newer version of KEO Studio"); }
    let mut p: Project = serde_json::from_value(v).map_err(|e| KeoError::Invalid(format!("The project could not be read: {e}")))?;
    p.check()?;
    p.format_version = PROJECT_VERSION;
    refresh(&mut p);
    Ok(p)
}
pub fn load(path: &Path) -> Result<Project> { parse(&std::fs::read(path)?) }
/// Note which media files are missing. Returns true when something changed.
pub fn refresh(p: &mut Project) -> bool {
    let mut c = false;
    for m in &mut p.media {
        let off = !Path::new(&m.path).exists();
        if m.offline != off { m.offline = off; c = true; }
        if m.proxy.as_ref().is_some_and(|q| !Path::new(q).exists()) { m.proxy = None; c = true; }
    }
    c
}
/// A free file name in the projects folder.
pub fn free_path(name: &str) -> PathBuf {
    let base = keo_core::safe_name(name);
    let d = keo_core::projects_dir();
    (1..).map(|n| d.join(if n == 1 { format!("{base}.{EXT}") } else { format!("{base} {n}.{EXT}") })).find(|p| !p.exists()).unwrap()
}
pub fn duplicate(p: &Project) -> Result<(Project, PathBuf)> {
    let mut q = p.clone();
    q.id = new_id("prj"); q.name = format!("{} copy", p.name);
    let path = free_path(&q.name);
    save(&q, &path)?;
    Ok((q, path))
}
pub fn asset(path: &str) -> Result<MediaAsset> {
    let mut v = keo_media::probe::probe(path)?;
    v["id"] = new_id("med").into();
    v["imported"] = keo_core::now_ms().into();
    if v["name"].is_null() { v["name"] = Path::new(path).file_name().unwrap_or_default().to_string_lossy().into_owned().into(); }
    if v["path"].is_null() { v["path"] = path.into(); }
    Ok(serde_json::from_value(v)?)
}
/// Numbered pictures as one video asset.
pub fn sequence(q: &keo_media::probe::Numbered, fps: f64) -> Result<MediaAsset> {
    if !(1.0..=120.0).contains(&fps) { return invalid("Picture sequences play at 1 to 120 frames per second"); }
    let mut m = asset(&q.path)?;
    m.kind = keo_timeline::MediaKind::Video;
    m.fps = fps; m.duration = q.count as f64 / fps; m.has_audio = false;
    m.size = (0..q.count).filter_map(|i| std::fs::metadata(q.file(i)).ok()).map(|x| x.len()).sum();
    m.sequence = Some(keo_timeline::ImageSequence { pattern: q.pattern.clone(), start: q.first, count: q.count });
    Ok(m)
}
/// Read a replacement for `old`, which may be a picture sequence.
fn like(old: &MediaAsset, path: &str) -> Result<MediaAsset> {
    let Some(s) = &old.sequence else { return asset(path) };
    let d = Path::new(path).parent().ok_or_else(|| KeoError::NotFound("folder".into()))?;
    let files: Vec<String> = std::fs::read_dir(d)?.flatten().map(|e| e.path().to_string_lossy().into_owned()).collect();
    let q = keo_media::probe::sequences(&files).0.into_iter().find(|q| (0..q.count).any(|i| q.file(i) == path)).filter(|q| q.count >= s.count).ok_or_else(|| KeoError::Invalid("That folder does not hold all the pictures of this sequence".into()))?;
    sequence(&keo_media::probe::Numbered { count: s.count, ..q }, old.fps)
}
/// Point a media item at another file of the same kind.
pub fn relink(p: &Project, id: &str, path: &str) -> Result<Project> {
    let n = like(p.media(id).ok_or_else(|| KeoError::NotFound("media".into()))?, path)?;
    let mut q = p.clone();
    let m = q.media.iter_mut().find(|m| m.id == id).ok_or_else(|| KeoError::NotFound("media".into()))?;
    if m.kind != n.kind { return invalid(format!("{} is a different kind of file", n.name)); }
    // Only what describes the file changes. The id, name, folder, tags and notes stay.
    let shorter = !n.is_still() && n.duration < m.duration;
    let marks = m.marks.filter(|k| !shorter || k.1 <= n.duration);
    *m = MediaAsset { path: n.path, kind: n.kind, duration: n.duration, fps: n.fps, width: n.width, height: n.height, has_audio: n.has_audio, codec: n.codec, transfer: n.transfer, size: n.size, sequence: n.sequence, offline: false, proxy: None, marks, poster: m.poster.filter(|t| !shorter || *t <= n.duration), ..m.clone() };
    if q.subclips.iter().any(|s| s.media_id == id && s.end > n.duration + 0.05) { return invalid("That file is shorter than the subclips made from it"); }
    // The new file must be long enough for the clips that use it.
    q.check().map_err(|_| KeoError::Invalid("That file is shorter than the clips made from it".into()))?;
    Ok(q)
}
/// After one file was found, find others that moved along with it. `was` is its old path.
pub fn relink_neighbours(p: &Project, was: &str, now: &str) -> (Project, usize) {
    // Drop the shared end of both paths; what is left is the folder that moved.
    let (a, b): (Vec<&str>, Vec<&str>) = (was.split(['/', '\\']).collect(), now.split(['/', '\\']).collect());
    let k = a.iter().rev().zip(b.iter().rev()).take_while(|(x, y)| x.eq_ignore_ascii_case(y)).count();
    if k == 0 { return (p.clone(), 0); }
    let (from, to) = (a[..a.len() - k].join("/"), b[..b.len() - k].join("/"));
    let (mut q, mut n) = (p.clone(), 0);
    for m in p.media.iter().filter(|m| !Path::new(&m.path).exists()) {
        let old = m.path.replace('\\', "/");
        let Some(rest) = old.strip_prefix(&format!("{from}/")) else { continue };
        let f = format!("{to}/{rest}");
        if Path::new(&f).is_file() { if let Ok(x) = relink(&q, &m.id, &f) { q = x; n += 1; } }
    }
    (q, n)
}
/// Look through a folder for every missing file, matched by file name and preferring the same size.
pub fn relink_folder(p: &Project, dir: &Path) -> Result<(Project, usize)> {
    let want: Vec<_> = p.media.iter().filter(|m| !Path::new(&m.path).exists()).collect();
    let mut found: std::collections::HashMap<String, Vec<PathBuf>> = Default::default();
    let names: std::collections::HashSet<String> = want.iter().filter_map(|m| file_name(&m.path)).collect();
    let (mut todo, mut seen) = (vec![(dir.to_path_buf(), 0)], 0);
    while let Some((d, depth)) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            seen += 1;
            if seen > 200_000 { break; }
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() { if depth < 12 { todo.push((e.path(), depth + 1)); } } else if let Some(n) = file_name(&e.path().to_string_lossy()).filter(|n| names.contains(n)) { found.entry(n).or_default().push(e.path()); }
        }
    }
    let (mut q, mut n) = (p.clone(), 0);
    for m in want {
        let Some(c) = file_name(&m.path).and_then(|k| found.get(&k)) else { continue };
        let best = c.iter().find(|f| std::fs::metadata(f).map(|x| x.len() == m.size).unwrap_or(false)).unwrap_or(&c[0]);
        if let Ok(x) = relink(&q, &m.id, &best.to_string_lossy()) { q = x; n += 1; }
    }
    Ok((q, n))
}
fn file_name(p: &str) -> Option<String> { p.rsplit(['/', '\\']).next().map(|s| s.to_lowercase()).filter(|s| !s.is_empty()) }
