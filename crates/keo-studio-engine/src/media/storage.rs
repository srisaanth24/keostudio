//! Where media lives: drives, project storage, the cache, and finding files that moved.
use super::{catalogue, changed, key, keys};
use crate::{settings, tasks, Engine};
use keo_core::{cache_dir, invalid, KeoError, Result};
use keo_project::store;
use keo_timeline::*;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// videos, images, audio, graphics or sequences.
pub fn group(m: &MediaAsset, alpha: bool) -> &'static str {
    match m.kind { MediaKind::Video if m.sequence.is_some() => "sequences", MediaKind::Video => "videos", MediaKind::Audio => "audio", MediaKind::Svg => "graphics", MediaKind::Image if alpha => "graphics", MediaKind::Image => "images" }
}
#[derive(Debug, Clone, Serialize)]
pub struct Drive { pub name: String, pub path: String, pub total: u64, pub free: u64, /// computer, drive or network
    pub kind: &'static str, pub connected: bool }

#[cfg(unix)]
fn space(p: &Path) -> Option<(u64, u64, bool, String, bool)> { // total, free, local, mount point, downloaded image
    let c = std::ffi::CString::new(p.to_string_lossy().as_bytes()).ok()?;
    // SAFETY: statfs fills the zeroed struct it is given; the path is a valid C string.
    unsafe {
        let mut s: libc::statfs = std::mem::zeroed();
        if libc::statfs(c.as_ptr(), &mut s) != 0 { return None; }
        #[cfg(target_os = "macos")]
        let (local, fixed, at) = (s.f_flags & libc::MNT_LOCAL as u32 != 0, s.f_flags & libc::MNT_RDONLY as u32 != 0 && s.f_flags & libc::MNT_QUARANTINE as u32 != 0, std::ffi::CStr::from_ptr(s.f_mntonname.as_ptr()).to_string_lossy().into_owned());
        #[cfg(not(target_os = "macos"))]
        let (local, fixed, at) = (true, false, p.to_string_lossy().into_owned());
        Some((s.f_blocks as u64 * s.f_bsize as u64, s.f_bavail as u64 * s.f_bsize as u64, local, at, fixed))
    }
}
#[cfg(unix)]
pub fn drives() -> Vec<Drive> {
    let mut v = vec![];
    if let Some((total, free, ..)) = space(Path::new("/")) { v.push(Drive { name: if cfg!(target_os = "macos") { "This Mac" } else { "This computer" }.into(), path: "/".into(), total, free, kind: "computer", connected: true }); }
    for d in ["/Volumes", "/media", "/mnt"] {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            // The start-up disk appears here as a link to itself.
            if std::fs::symlink_metadata(&p).map(|m| m.file_type().is_symlink()).unwrap_or(true) { continue; }
            if let Some((total, free, local, at, fixed)) = space(&p) { /* A downloaded disk image, such as an app installer, is read-only and not a place for media. */ if at == p.to_string_lossy() && !fixed { v.push(Drive { name: e.file_name().to_string_lossy().into(), path: at, total, free, kind: if local { "drive" } else { "network" }, connected: true }); } }
        }
    }
    v
}
#[cfg(windows)]
pub fn drives() -> Vec<Drive> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(root: *const u16) -> u32;
        fn GetDiskFreeSpaceExW(dir: *const u16, free: *mut u64, total: *mut u64, all: *mut u64) -> i32;
        fn GetVolumeInformationW(root: *const u16, name: *mut u16, size: u32, serial: *mut u32, max: *mut u32, flags: *mut u32, fs: *mut u16, fs_size: u32) -> i32;
    }
    let mut v = vec![];
    // SAFETY: every pointer is to a local buffer of the stated size; roots are zero-terminated.
    unsafe {
        let mask = GetLogicalDrives();
        for i in 0..26u8 {
            if mask & (1 << i) == 0 { continue; }
            let root = format!("{}:\\", (b'A' + i) as char);
            let w: Vec<u16> = root.encode_utf16().chain([0]).collect();
            let kind = match GetDriveTypeW(w.as_ptr()) { 2 => "drive", 3 => "computer", 4 => "network", _ => continue };
            let (mut free, mut total, mut all) = (0u64, 0u64, 0u64);
            if GetDiskFreeSpaceExW(w.as_ptr(), &mut free, &mut total, &mut all) == 0 { continue; }
            let mut n = [0u16; 261];
            GetVolumeInformationW(w.as_ptr(), n.as_mut_ptr(), 261, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 0);
            let label = String::from_utf16_lossy(&n[..n.iter().position(|c| *c == 0).unwrap_or(0)]);
            v.push(Drive { name: if label.is_empty() { root[..2].into() } else { format!("{label} ({})", &root[..2]) }, path: root, total, free, kind, connected: true });
        }
    }
    v
}
fn drive_of<'a>(d: &'a [Drive], path: &str) -> Option<&'a Drive> { d.iter().filter(|d| path.starts_with(&d.path)).max_by_key(|d| d.path.len()) }

/// A project's own media folder, beside its project file.
pub fn home(project: &Path) -> PathBuf { project.with_file_name(format!("{} Media", project.file_stem().unwrap_or_default().to_string_lossy())) }

/// Copy a file, checking that all of it arrived. Never replaces anything.
fn copy_file(from: &Path, dir: &Path, go: &dyn Fn(f64) -> bool) -> Result<PathBuf> {
    use std::io::{Read, Write};
    std::fs::create_dir_all(dir)?;
    let (stem, ext) = (from.file_stem().unwrap_or_default().to_string_lossy().into_owned(), from.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
    let size = std::fs::metadata(from)?.len();
    if let Some(free) = room(dir) { if size + (200 << 20) > free { return invalid(format!("There is not enough space to copy {stem}{ext}")); } }
    let to = (1..).map(|n| dir.join(if n == 1 { format!("{stem}{ext}") } else { format!("{stem} {n}{ext}") })).find(|p| !p.exists()).unwrap();
    let part = dir.join(format!(".{}.part", keo_core::new_id("copy")));
    let r = (|| -> Result<()> {
        // On the same Mac drive this shares the data until one of them changes, so it is instant and takes no space.
        if same_drive(from, dir) && cfg!(target_os = "macos") { std::fs::copy(from, &part)?; }
        else {
            let (mut a, mut b, mut buf, mut done) = (std::fs::File::open(from)?, std::fs::File::create(&part)?, vec![0u8; 4 << 20], 0u64);
            loop { let n = a.read(&mut buf)?; if n == 0 { break; } b.write_all(&buf[..n])?; done += n as u64; if !go(done as f64 / size.max(1) as f64) { return Err(KeoError::Cancelled); } }
            b.sync_all()?;
        }
        if std::fs::metadata(&part)?.len() != size { return Err(KeoError::Media(format!("{stem}{ext} was not copied completely"))); }
        if to.exists() { return invalid("A file with that name appeared while copying"); }
        std::fs::rename(&part, &to)?;
        Ok(())
    })();
    if r.is_err() { let _ = std::fs::remove_file(&part); }
    r.map(|_| to)
}
#[cfg(unix)]
fn room(d: &Path) -> Option<u64> { space(d).map(|s| s.1) }
#[cfg(windows)]
fn room(d: &Path) -> Option<u64> { let l = drives(); drive_of(&l, &d.to_string_lossy()).map(|d| d.free) }
#[cfg(unix)]
fn same_drive(a: &Path, b: &Path) -> bool { use std::os::unix::fs::MetadataExt; matches!((std::fs::metadata(a), std::fs::metadata(b)), (Ok(x), Ok(y)) if x.dev() == y.dev()) }
#[cfg(not(unix))]
fn same_drive(_: &Path, _: &Path) -> bool { false }

/// Copy an asset's file or pictures into a folder. The original stays where it is.
pub fn copy(m: &MediaAsset, dir: &Path, go: &dyn Fn(f64) -> bool) -> Result<MediaAsset> {
    let mut n = m.clone();
    if Path::new(&m.path).parent() == Some(dir) { return Ok(n); }
    if let Some(q) = &m.sequence {
        let d = dir.join(keo_core::safe_name(&format!("{} pictures", Path::new(&m.path).file_stem().unwrap_or_default().to_string_lossy())));
        let d = (1..).map(|i| if i == 1 { d.clone() } else { d.with_file_name(format!("{} {i}", d.file_name().unwrap_or_default().to_string_lossy())) }).find(|d| !d.exists()).unwrap();
        for i in 0..q.count { let f = keo_media::probe::numbered(&q.pattern, q.start + i); copy_file(Path::new(&f), &d, &|_| go(i as f64 / q.count as f64))?; }
        let name = Path::new(&q.pattern).file_name().unwrap_or_default().to_string_lossy().into_owned();
        let pattern = format!("{}{}{name}", d.to_string_lossy().replace('%', "%%"), std::path::MAIN_SEPARATOR);
        n.path = keo_media::probe::numbered(&pattern, q.start);
        n.sequence = Some(ImageSequence { pattern, ..q.clone() });
    } else { n.path = copy_file(Path::new(&m.path), dir, go)?.to_string_lossy().into_owned(); }
    n.origin = Some(m.origin.clone().unwrap_or(m.path.clone()));
    n.offline = false;
    Ok(n)
}
/// Bring everything the project uses into its own folder. One step to undo; originals stay where they are.
pub fn consolidate(e: &'static Engine, ids: Vec<String>) -> Result<Value> {
    let (p, path) = e.with(|o| Ok((o.project.clone(), o.path.clone())))?;
    let to = home(&path);
    let list: Vec<MediaAsset> = p.media.iter().filter(|m| !m.offline && !Path::new(&m.path).starts_with(&to) && (ids.is_empty() || ids.contains(&m.id))).cloned().collect();
    if list.is_empty() { return invalid("All media is already in the project folder"); }
    let need: u64 = list.iter().filter(|m| !same_drive(Path::new(&m.path), to.parent().unwrap_or(&to))).map(|m| m.size).sum();
    if let Some(free) = room(to.parent().unwrap_or(&to)) { if need + (500 << 20) > free { return invalid(format!("This needs {:.1} GB, but only {:.1} GB is free", need as f64 / 1e9, free as f64 / 1e9)); } }
    Ok(tasks::spawn("consolidate", "Copying media into the project folder", move |c| {
        let total: u64 = list.iter().map(|m| m.size.max(1)).sum();
        let (mut done, mut made, mut seen) = (0u64, vec![], HashMap::<String, MediaAsset>::new());
        for m in &list {
            c.note(&m.name);
            // Two entries for one file share one copy.
            let n = match seen.get(&m.path) { Some(x) => x.clone(), None => { let old = key(m); let x = copy(m, &to, &|v| c.progress((done as f64 + v * m.size as f64) / total as f64))?; if let (Some(a), Some(b)) = (old, key(&x)) { let _ = store().copy_facts(&a, &b); } seen.insert(m.path.clone(), x.clone()); x } };
            done += m.size.max(1);
            made.push((m.id.clone(), m.path.clone(), n));
            if !c.progress(done as f64 / total as f64) { return Err(KeoError::Cancelled); }
        }
        let n = made.len();
        e.commit("Consolidate media", "", |p| { let mut q = p.clone(); for (id, was, n) in &made { if let Some(m) = q.media.iter_mut().find(|m| m.id == *id && m.path == *was) { m.path = n.path.clone(); m.sequence = n.sequence.clone(); m.origin = n.origin.clone(); } } Ok((q, ())) })?;
        if let Ok(p) = e.project() { catalogue(&p); }
        changed();
        Ok(json!({"count": n, "folder": to}))
    }))
}

fn size(p: &Path, depth: u32) -> u64 { if depth > 8 { return 0; } std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| match e.metadata() { Ok(m) if m.is_dir() => size(&e.path(), depth + 1), Ok(m) => m.len(), _ => 0 }).sum() }
/// Cache folders this app makes. Only these are ever cleared.
const PARTS: [(&str, &[&str]); 5] = [("pictures", &["thumbs", "strips", "covers", "library", "scenes"]), ("sound", &["audio", "speech"]), ("proxies", &["proxies"]), ("analysis", &["analysis"]), ("temporary", &["export"])];

pub fn report(p: &Project, path: &Path) -> Value {
    let (store_dir, d) = (home(path), drives());
    let mut places: BTreeMap<(String, bool), (u64, u64, Vec<String>)> = BTreeMap::new();
    let mut per: HashMap<String, (u64, u64)> = HashMap::new();
    let mut gone: BTreeMap<String, u64> = BTreeMap::new();
    let mut seen = HashSet::new();
    for m in &p.media {
        let f = Path::new(&m.path).parent().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        let e = places.entry((f, m.offline)).or_default();
        let first = seen.insert(m.path.clone());
        e.0 += 1; if first { e.1 += m.size; } e.2.push(m.id.clone());
        match m.offline.then(|| keo_core::missing_drive(&m.path)).flatten() {
            Some(n) => *gone.entry(n).or_default() += 1,
            None => if let Some(d) = drive_of(&d, &m.path) { let x = per.entry(d.path.clone()).or_default(); x.0 += 1; if first { x.1 += m.size; } }
        }
    }
    let mut list: Vec<Value> = d.iter().map(|d| { let x = per.get(&d.path).copied().unwrap_or_default(); let mut v = json!(d); v["count"] = json!(x.0); v["bytes"] = json!(x.1); v }).collect();
    for (n, c) in gone { list.push(json!({"name": n, "path": "", "total": 0, "free": 0, "kind": "drive", "connected": false, "count": c, "bytes": 0})); }
    let inside: u64 = p.media.iter().filter(|m| Path::new(&m.path).starts_with(&store_dir)).map(|m| m.size).sum();
    let proxies: u64 = p.media.iter().filter_map(|m| m.proxy.as_ref()).filter_map(|q| std::fs::metadata(q).ok()).map(|m| m.len()).sum();
    json!({
        "drives": list, "project_folder": store_dir, "project_folder_exists": store_dir.is_dir(), "inside": inside, "proxies": proxies,
        "outside": p.media.iter().filter(|m| !m.offline && !Path::new(&m.path).starts_with(&store_dir)).count(),
        "locations": places.into_iter().map(|((f, off), v)| json!({"drive": if off { keo_core::missing_drive(&format!("{f}/x")) } else { drive_of(&d, &f).map(|d| d.name.clone()) }, "folder": f, "count": v.0, "bytes": v.1, "missing": off, "media": v.2})).collect::<Vec<_>>(),
        "cache": usage(), "cache_folder": cache_dir("."), "proxy_folder": super::proxy::options().folder.unwrap_or_else(|| cache_dir("proxies")),
    })
}
pub fn usage() -> Value { let mut v = serde_json::Map::new(); for (n, dirs) in PARTS { v.insert(n.into(), json!(dirs.iter().map(|d| size(&cache_dir(".").join(d), 0)).sum::<u64>())); } Value::Object(v) }
pub fn clear(part: &str) -> Result<()> {
    if tasks::list().iter().any(|t| t.state == "running") || keo_export::queue().busy() { return invalid("Wait for running tasks to finish first"); }
    if part != "all" && !PARTS.iter().any(|p| p.0 == part) { return Err(KeoError::NotFound("cache".into())); }
    for d in PARTS.iter().filter(|p| part == "all" || p.0 == part).flat_map(|p| p.1) { let _ = std::fs::remove_dir_all(cache_dir(".").join(d)); }
    Ok(())
}
/// Keep the cache under the limit from Settings by removing what has gone unused longest.
pub fn trim(e: &Engine) {
    let limit = settings::get("cache_limit").as_f64().unwrap_or(0.0) * 1e9;
    if limit <= 0.0 { return; }
    let mut keep: HashSet<PathBuf> = HashSet::new();
    if let Ok(p) = e.project() { for m in &p.media { keep.extend(m.proxy.as_ref().map(PathBuf::from)); if let Some(k) = key(m) { keep.insert(cache_dir("audio").join(format!("{k}.pcm"))); } } }
    let mut v: Vec<(std::time::SystemTime, u64, PathBuf)> = vec![];
    for (_, dirs) in PARTS { for d in dirs { for f in std::fs::read_dir(cache_dir(".").join(d)).into_iter().flatten().flatten() { if let Ok(m) = f.metadata() { if m.is_file() { v.push((m.accessed().or(m.modified()).unwrap_or(std::time::UNIX_EPOCH), m.len(), f.path())); } } } } }
    let mut total: f64 = v.iter().map(|x| x.1 as f64).sum();
    v.sort_by_key(|x| x.0);
    let fresh = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
    // Nothing the open project is using, and nothing from the last ten minutes, is removed.
    for (t, n, f) in v { if total <= limit { break; } if t > fresh || keep.contains(&f) { continue; } if std::fs::remove_file(&f).is_ok() { total -= n as f64; } }
}

/// Look for missing originals: where this app has seen them before, beside the project's other media, and in a chosen folder.
pub fn find(e: &'static Engine, folder: Option<PathBuf>) -> Value {
    tasks::spawn("find", "Looking for missing media", move |c| {
        let (p, path) = e.with(|o| Ok((o.project.clone(), o.path.clone())))?;
        let want: Vec<&MediaAsset> = p.media.iter().filter(|m| !Path::new(&m.path).exists()).collect();
        if want.is_empty() { return Ok(json!({"found": [], "left": 0})); }
        let mut found: HashMap<&str, (String, &str)> = HashMap::new();
        let name = |s: &str| s.rsplit(['/', '\\']).next().unwrap_or(s).to_lowercase();
        let len = |f: &str| std::fs::metadata(f).map(|m| m.len()).ok();
        for m in &want {
            let l = store().places(m.size).unwrap_or_default();
            if let Some(f) = l.iter().chain(&m.origin).find(|f| **f != m.path && m.sequence.is_none() && len(f) == Some(m.size)) { found.insert(&m.id, (f.clone(), "Used in another project or place")); }
        }
        let mut roots: Vec<PathBuf> = match folder { Some(f) => vec![f], None => {
            let mut v: Vec<PathBuf> = p.media.iter().filter(|m| Path::new(&m.path).exists()).filter_map(|m| Path::new(&m.path).parent().map(|d| d.into())).collect();
            v.extend([home(&path), path.parent().unwrap_or(&path).into()]); v
        } };
        roots.sort(); roots.dedup();
        let names: HashMap<String, Vec<&MediaAsset>> = want.iter().fold(HashMap::new(), |mut h, m| { h.entry(name(&m.path)).or_insert_with(Vec::new).push(m); h });
        let sizes: HashMap<u64, Vec<&MediaAsset>> = want.iter().filter(|m| m.size > 4096 && m.sequence.is_none()).fold(HashMap::new(), |mut h, m| { h.entry(m.size).or_insert_with(Vec::new).push(m); h });
        let (mut todo, mut seen, mut been) = (roots.into_iter().map(|r| (r, 0)).collect::<Vec<_>>(), 0u32, HashSet::new());
        while let Some((d, depth)) = todo.pop() {
            if !been.insert(d.clone()) { continue; }
            c.note(&d.to_string_lossy()); c.check()?;
            for f in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                seen += 1;
                if seen > 300_000 { todo.clear(); break; }
                let Ok(t) = f.file_type() else { continue };
                let n = f.file_name().to_string_lossy().to_lowercase();
                if t.is_dir() { if depth < 12 && !n.starts_with('.') && !n.ends_with(".app") && !n.ends_with(".photoslibrary") { todo.push((f.path(), depth + 1)); } continue; }
                let full = f.path().to_string_lossy().into_owned();
                for m in names.get(&n).into_iter().flatten() {
                    let exact = f.metadata().map(|x| x.len()).ok() == Some(m.size);
                    if exact || !found.contains_key(m.id.as_str()) { found.insert(&m.id, (full.clone(), if exact { "Same name and size" } else { "Same name, different size" })); }
                }
                // Renamed files keep their size and type.
                if !keo_media::probe::supported(&n) { continue; }
                if let Some(l) = f.metadata().ok().and_then(|x| sizes.get(&x.len())) { for m in l { if !found.contains_key(m.id.as_str()) && keo_media::probe::ext(&m.path) == keo_media::probe::ext(&n) { found.insert(&m.id, (full.clone(), "Same size, renamed")); } } }
            }
        }
        let left = want.len() - found.len();
        Ok(json!({"found": want.iter().filter_map(|m| found.get(m.id.as_str()).map(|f| json!({"media": m.id, "name": m.name, "was": m.path, "path": f.0, "how": f.1}))).collect::<Vec<_>>(), "left": left}))
    })
}
/// Point media at new files in one step. `near` also fixes neighbours that moved along.
pub fn relink(e: &'static Engine, pairs: &[(String, String)], near: bool) -> Result<usize> {
    let p = e.project()?;
    let old = keys(&p);
    let n = e.commit("Relink media", "", |p| {
        let (mut q, mut n, mut last) = (p.clone(), 0, None);
        for (id, path) in pairs {
            let was = p.media(id).map(|m| m.path.clone()).unwrap_or_default();
            match keo_project::relink(&q, id, path) { Ok(x) => { q = x; n += 1; } Err(x) => { last = Some(x); continue; } }
            if near { let (x, k) = keo_project::relink_neighbours(&q, &was, path); q = x; n += k; }
        }
        match last { Some(x) if n == 0 => Err(x), _ => Ok((q, n)) }
    })?;
    let q = e.project()?;
    // Analysis belongs to the contents. If the size is unchanged it is the same recording, so nothing has to be measured again.
    for m in &q.media {
        if let (Some(a), Some(b), Some(o)) = (old.get(&m.id), key(m), p.media(&m.id)) { if o.path != m.path && o.size == m.size { let _ = store().copy_facts(a, &b); } }
    }
    catalogue(&q);
    changed();
    e.start_proxies(&q);
    Ok(n)
}
