//! Built-in templates and the creator's own, stored locally with every version kept.
use crate::*;
use keo_core::{data_dir, KeoError};
use std::path::{Path, PathBuf};

macro_rules! pack { ($($f:literal),*) => { &[$(include_str!(concat!("../../../templates/", $f, ".json"))),*] } }
const BUILTIN: &[&str] = pack!["cinematic-documentary", "travel-film", "youtube-video", "instagram-reel", "youtube-short", "product-ad", "commercial", "podcast", "gaming-montage", "anime-edit", "music-video", "wedding-film", "fashion-film", "corporate", "cinematic-trailer", "storytelling", "educational", "automotive", "fitness", "social-promo"];

#[derive(Debug, Clone, Serialize)]
pub struct Entry { #[serde(flatten)] pub template: Template, pub builtin: bool }
fn dir() -> PathBuf { data_dir().join("templates") }
fn file(id: &str, v: &str) -> PathBuf { dir().join(format!("{id}@{v}.json")) }
fn read(p: &Path) -> Result<Template> {
    if std::fs::metadata(p)?.len() > 8 << 20 { return invalid("That file is too large to be a template"); }
    serde_json::from_slice(&std::fs::read(p)?).map_err(|e| KeoError::Invalid(format!("This is not a KEO Studio template: {e}")))
}
fn own() -> Vec<Template> { std::fs::read_dir(dir()).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).filter_map(|e| read(&e.path()).ok()).collect() }
pub fn builtin() -> Vec<Template> { BUILTIN.iter().map(|s| serde_json::from_str(s).expect("built-in template")).collect() }
/// Newest version of every template. A published version hides older ones; a draft is listed beside the published one.
pub fn list() -> Vec<Entry> {
    let mut v: Vec<Entry> = builtin().into_iter().map(|template| Entry { template, builtin: true }).collect();
    let mut o = own();
    o.sort_by_key(|t| std::cmp::Reverse(version(&t.version)));
    let mut seen = std::collections::HashSet::new();
    for t in o { if seen.insert((t.id.clone(), t.status == Status::Draft)) { v.push(Entry { template: t, builtin: false }); } }
    v
}
pub fn get(id: &str, ver: Option<&str>) -> Result<Template> {
    let mut v: Vec<Template> = builtin().into_iter().chain(own()).filter(|t| t.id == id && ver.is_none_or(|x| x == t.version)).collect();
    v.sort_by_key(|t| (t.status == Status::Published, version(&t.version)));
    v.pop().ok_or_else(|| KeoError::NotFound(format!("template {id}")))
}
pub fn versions(id: &str) -> Vec<(String, Status)> { let mut v: Vec<_> = own().into_iter().filter(|t| t.id == id).map(|t| (t.version, t.status)).collect(); v.sort_by_key(|x| std::cmp::Reverse(version(&x.0))); v }
fn write(t: &Template) -> Result<()> {
    std::fs::create_dir_all(dir())?;
    let f = file(&t.id, &t.version);
    let tmp = f.with_extension(keo_core::new_id("tmp"));
    std::fs::write(&tmp, serde_json::to_vec_pretty(t)?)?;
    Ok(std::fs::rename(tmp, f)?)
}
fn is_builtin(id: &str) -> bool { builtin().iter().any(|t| t.id == id) }
fn slug(name: &str) -> String { let s: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect(); let s = s.split('-').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-"); if s.is_empty() { "template".into() } else { s } }
/// Start a new draft from an existing template.
pub fn copy(id: &str, name: &str) -> Result<Template> {
    let mut t = get(id, None)?;
    let base = slug(name);
    let taken: std::collections::HashSet<String> = list().into_iter().map(|e| e.template.id).collect();
    t.id = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|i| !taken.contains(i)).unwrap();
    t.name = name.trim().into(); t.version = "1.0.0".into(); t.status = Status::Draft; t.author = String::new(); t.previews.clear();
    t.validate()?;
    write(&t)?;
    Ok(t)
}
/// Save a draft. Published versions never change; editing one starts the next version.
pub fn save(mut t: Template) -> Result<Template> {
    if is_builtin(&t.id) { return invalid("Built-in templates cannot be changed. Make a copy first."); }
    let all = versions(&t.id);
    if all.iter().any(|v| v.0 == t.version && v.1 != Status::Draft) {
        let top = all.iter().filter_map(|v| version(&v.0)).max().unwrap();
        t.version = format!("{}.{}.0", top.0, top.1 + 1);
    }
    t.status = Status::Draft;
    t.validate()?;
    write(&t)?;
    Ok(t)
}
pub fn set_status(id: &str, ver: &str, s: Status) -> Result<Template> {
    if is_builtin(id) { return invalid("Built-in templates cannot be changed"); }
    let mut t = get(id, Some(ver))?;
    if s == Status::Published { t.validate()?; }
    t.status = s;
    write(&t)?;
    Ok(t)
}
/// Delete one version of the creator's own template.
pub fn delete(id: &str, ver: &str) -> Result<()> {
    if is_builtin(id) { return invalid("Built-in templates cannot be deleted"); }
    let t = get(id, Some(ver))?;
    Ok(std::fs::remove_file(file(&t.id, &t.version))?)
}
pub fn export(id: &str, ver: Option<&str>, to: &Path) -> Result<()> { Ok(std::fs::write(to, serde_json::to_vec_pretty(&get(id, ver)?)?)?) }
/// Install a template file. It works offline from then on.
pub fn import(from: &Path) -> Result<Template> {
    let mut t = read(from)?;
    t.previews.clear();
    t.validate()?;
    if is_builtin(&t.id) { return invalid("A built-in template already uses this id"); }
    if get(&t.id, Some(&t.version)).is_ok() { return invalid(format!("{} {} is already installed", t.name, t.version)); }
    write(&t)?;
    Ok(t)
}
pub fn add_preview(id: &str, ver: &str, image: &Path) -> Result<Template> {
    let mut t = get(id, Some(ver))?;
    if is_builtin(id) { return invalid("Built-in templates cannot be changed"); }
    let ext = image.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") { return invalid("Choose a PNG, JPEG or WebP picture"); }
    let d = dir().join("previews");
    std::fs::create_dir_all(&d)?;
    let to = d.join(format!("{}.{ext}", keo_core::new_id("preview")));
    std::fs::copy(image, &to)?;
    t.previews.insert(0, to.to_string_lossy().into());
    write(&t)?;
    Ok(t)
}
