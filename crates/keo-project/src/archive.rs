//! One portable file with the project and everything it uses.
use keo_core::{invalid, KeoError, Result};
use keo_timeline::Project;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

fn z(e: zip::result::ZipError) -> KeoError { KeoError::Invalid(format!("Archive: {e}")) }
fn luts(p: &mut Project) -> Vec<&mut String> { p.sequences.iter_mut().flat_map(|s| &mut s.tracks).flat_map(|t| &mut t.clips).filter_map(|c| c.grade.lut.as_mut()).filter(|l| !l.starts_with("builtin:")).collect() }

pub fn pack(p: &Project, out: &Path, progress: &dyn Fn(f64) -> bool) -> Result<()> {
    if let Some(m) = p.media.iter().find(|m| !Path::new(&m.path).exists()) { return invalid(format!("{} is missing. Relink it before making an archive.", m.name)); }
    if p.media.iter().any(|m| Path::new(&m.path) == out) { return invalid("Choose another file name"); }
    let mut q = p.clone();
    let mut files: HashMap<String, String> = HashMap::new();
    let mut used = std::collections::HashSet::new();
    let mut place = |src: &str, dir: &str| -> String {
        files.entry(src.to_string()).or_insert_with(|| {
            let f = Path::new(src);
            let (stem, ext) = (keo_core::safe_name(&f.file_stem().unwrap_or_default().to_string_lossy()), f.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
            (1..).map(|n| if n == 1 { format!("{dir}/{stem}{ext}") } else { format!("{dir}/{stem} {n}{ext}") }).find(|n| used.insert(n.to_lowercase())).unwrap()
        }).clone()
    };
    for m in &mut q.media { m.path = place(&m.path, "media"); m.proxy = None; }
    for l in luts(&mut q) { if Path::new(l.as_str()).exists() { *l = place(l, "luts"); } }
    let total: u64 = files.keys().filter_map(|f| std::fs::metadata(f).ok()).map(|m| m.len()).sum::<u64>().max(1);
    let tmp = out.with_file_name(format!(".{}", keo_core::new_id("pack")));
    let r = (|| {
        let mut w = ZipWriter::new(File::create(&tmp)?);
        w.start_file("project.json", SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)).map_err(z)?;
        w.write_all(&serde_json::to_vec(&q)?)?;
        let (mut done, mut buf) = (0u64, vec![0u8; 1 << 20]);
        for (src, name) in &files {
            w.start_file(name.as_str(), SimpleFileOptions::default().compression_method(CompressionMethod::Stored).large_file(true)).map_err(z)?;
            let mut f = File::open(src)?;
            loop { let n = f.read(&mut buf)?; if n == 0 { break; } w.write_all(&buf[..n])?; done += n as u64; if !progress(done as f64 / total as f64) { return Err(KeoError::Cancelled); } }
        }
        w.finish().map_err(z)?.sync_all()?;
        Ok(std::fs::rename(&tmp, out)?)
    })();
    if r.is_err() { let _ = std::fs::remove_file(&tmp); }
    r
}
/// Unpack into a new folder inside `into` and return the project file.
pub fn unpack(file: &Path, into: &Path, progress: &dyn Fn(f64) -> bool) -> Result<PathBuf> {
    let mut a = ZipArchive::new(File::open(file)?).map_err(z)?;
    let mut s = vec![];
    a.by_name("project.json").map_err(|_| KeoError::Invalid("This is not a KEO Studio archive".into()))?.take(256 << 20).read_to_end(&mut s)?;
    let mut p: Project = serde_json::from_slice(&s)?;
    let base = keo_core::safe_name(&p.name);
    let dir = (1..).map(|n| into.join(if n == 1 { base.clone() } else { format!("{base} {n}") })).find(|d| !d.exists()).unwrap();
    std::fs::create_dir_all(&dir)?;
    let n = a.len();
    for i in 0..n {
        let mut e = a.by_index(i).map_err(z)?;
        // Names that would land outside the folder are refused.
        let name = e.enclosed_name().ok_or_else(|| KeoError::Invalid("The archive contains an unsafe file name".into()))?;
        if e.is_dir() || e.name() == "project.json" { continue; }
        if !(name.starts_with("media") || name.starts_with("luts")) { continue; }
        let to = dir.join(name);
        std::fs::create_dir_all(to.parent().unwrap())?;
        std::io::copy(&mut e, &mut File::create(to)?)?;
        if !progress((i + 1) as f64 / n as f64) { return Err(KeoError::Cancelled); }
    }
    let abs = |s: &str| -> String { let q = Path::new(s); if q.is_absolute() || q.components().any(|c| matches!(c, std::path::Component::ParentDir)) { String::new() } else { dir.join(q).to_string_lossy().into_owned() } };
    for m in &mut p.media { m.path = abs(&m.path); m.proxy = None; }
    for l in luts(&mut p) { *l = abs(l); }
    p.id = keo_core::new_id("prj");
    let out = dir.join(format!("{base}.{}", crate::EXT));
    crate::save(&p, &out)?;
    Ok(out)
}
