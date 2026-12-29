//! Plugins add effects and transitions as WGSL shaders. They hold no native code, so they can only change pixels.
use keo_core::{data_dir, invalid, KeoError, Result};
use keo_effects::{EffectDef, ParamDef};
use keo_transitions::TransitionDef;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest { pub id: String, pub name: String, pub version: String, #[serde(default)] pub author: String, #[serde(default)] pub description: String, #[serde(default)] pub min_app_version: String, #[serde(default)] pub effects: Vec<Effect>, #[serde(default)] pub transitions: Vec<Trans> }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Effect { pub id: String, pub name: String, #[serde(default = "misc")] pub category: String, #[serde(default)] pub description: String, #[serde(default)] pub params: Vec<ParamDef>, pub shaders: Vec<String> }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trans { pub id: String, pub name: String, #[serde(default = "misc")] pub category: String, #[serde(default)] pub directional: bool, pub shader: String }
fn misc() -> String { "Plugins".into() }
#[derive(Debug, Clone, Serialize)]
pub struct Plugin { #[serde(flatten)] pub manifest: Manifest, pub enabled: bool, pub error: String }
/// Compiles a shader; the flag is true for transitions.
pub type Check<'a> = &'a dyn Fn(&str, bool) -> Result<()>;

const EXAMPLE: [(&str, &str); 3] = [("plugin.json", include_str!("../../../plugins/crt-monitor/plugin.json")), ("screen.wgsl", include_str!("../../../plugins/crt-monitor/screen.wgsl")), ("power_off.wgsl", include_str!("../../../plugins/crt-monitor/power_off.wgsl"))];
fn dir() -> PathBuf { data_dir().join("plugins") }
fn off(id: &str) -> PathBuf { dir().join(id).join(".disabled") }
fn good_id(s: &str) -> bool { !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_')) }

fn read(d: &Path) -> Result<(Manifest, Vec<EffectDef>, Vec<TransitionDef>)> {
    let m: Manifest = serde_json::from_slice(&std::fs::read(d.join("plugin.json")).map_err(|_| KeoError::Invalid("The folder has no plugin.json".into()))?).map_err(|e| KeoError::Invalid(format!("plugin.json: {e}")))?;
    if !good_id(&m.id) { return invalid("The plugin id may only use a-z, 0-9, - and _"); }
    let num = |v: &str| v.split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    if num(&m.min_app_version) > num(env!("CARGO_PKG_VERSION")) { return invalid(format!("{} needs KEO Studio {}", m.name, m.min_app_version)); }
    if m.effects.is_empty() && m.transitions.is_empty() { return invalid("The plugin adds nothing"); }
    let shader = |f: &str| -> Result<String> {
        if f.contains(['/', '\\']) || !f.ends_with(".wgsl") { return invalid(format!("Shader file name {f} is not allowed")); }
        let s = std::fs::read_to_string(d.join(f)).map_err(|_| KeoError::Invalid(format!("{f} is missing")))?;
        if s.len() > 256 << 10 { return invalid(format!("{f} is too large")); }
        Ok(s)
    };
    let mut fx = vec![];
    for e in &m.effects {
        if !good_id(&e.id) || e.shaders.is_empty() || e.shaders.len() > 8 || e.params.len() > 32 { return invalid(format!("Effect {} is not valid", e.name)); }
        if e.params.iter().any(|p| !(p.min < p.max) || p.default < p.min || p.default > p.max) { return invalid(format!("Effect {} has a parameter with an unusable range", e.name)); }
        fx.push(EffectDef { id: format!("{}:{}", m.id, e.id), name: e.name.clone(), category: e.category.clone(), description: e.description.clone(), params: e.params.clone(), passes: e.shaders.iter().map(|f| shader(f)).collect::<Result<_>>()?, needs_matte: false, wants_matte: false, plugin: Some(m.id.clone()), group: "effect".into() });
    }
    let mut tr = vec![];
    for t in &m.transitions { if !good_id(&t.id) { return invalid(format!("Transition {} is not valid", t.name)); } tr.push(TransitionDef { id: format!("{}:{}", m.id, t.id), name: t.name.clone(), category: t.category.clone(), code: shader(&t.shader)?, directional: t.directional, plugin: Some(m.id.clone()) }); }
    Ok((m, fx, tr))
}
fn activate(d: &Path, check: Check) -> Result<Manifest> {
    let (m, fx, tr) = read(d)?;
    for e in &fx { for s in &e.passes { check(s, false).map_err(|x| KeoError::Invalid(format!("{}: {x}", e.name)))?; } }
    for t in &tr { check(&t.code, true).map_err(|x| KeoError::Invalid(format!("{}: {x}", t.name)))?; }
    keo_effects::unregister_plugin(&m.id);
    keo_transitions::unregister_plugin(&m.id);
    for e in fx { keo_effects::register(e)?; }
    for t in tr { keo_transitions::register(t)?; }
    Ok(m)
}
/// Read every installed plugin and register the enabled ones. A broken plugin is reported and skipped.
pub fn load(check: Check) -> Vec<Plugin> {
    let mut v = vec![];
    for e in std::fs::read_dir(dir()).into_iter().flatten().flatten().filter(|e| e.path().is_dir()) {
        let id = e.file_name().to_string_lossy().into_owned();
        if id.starts_with('.') { continue; }
        let enabled = !off(&id).exists();
        let r = if enabled { activate(&e.path(), check) } else { read(&e.path()).map(|r| r.0) };
        v.push(match r { Ok(m) => Plugin { manifest: m, enabled, error: String::new() }, Err(x) => Plugin { manifest: Manifest { name: id.clone(), id, version: String::new(), author: String::new(), description: String::new(), min_app_version: String::new(), effects: vec![], transitions: vec![] }, enabled, error: x.to_string() } });
    }
    v.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));
    v
}
/// Copy a plugin folder into KEO Studio after compiling its shaders. An installed version is replaced.
pub fn install(from: &Path, check: Check) -> Result<Manifest> {
    let (m, ..) = read(from)?;
    let to = dir().join(&m.id);
    if from == to { return invalid("This plugin is already installed"); }
    let tmp = dir().join(format!(".{}", keo_core::new_id("new")));
    std::fs::create_dir_all(&tmp)?;
    let r = (|| {
        let files = std::iter::once("plugin.json".to_string()).chain(m.effects.iter().flat_map(|e| e.shaders.clone())).chain(m.transitions.iter().map(|t| t.shader.clone()));
        for f in files { std::fs::copy(from.join(&f), tmp.join(&f))?; }
        activate(&tmp, check)?;
        if to.exists() { std::fs::remove_dir_all(&to)?; }
        Ok(std::fs::rename(&tmp, &to)?)
    })();
    if r.is_err() { let _ = std::fs::remove_dir_all(&tmp); }
    r.map(|_| m)
}
pub fn install_example(check: Check) -> Result<Manifest> {
    let d = keo_core::cache_dir("plugin-example");
    for (n, s) in EXAMPLE { std::fs::write(d.join(n), s)?; }
    install(&d, check)
}
pub fn set_enabled(id: &str, on: bool, check: Check) -> Result<()> {
    if !good_id(id) || !dir().join(id).is_dir() { return Err(KeoError::NotFound(format!("plugin {id}"))); }
    if on { let _ = std::fs::remove_file(off(id)); activate(&dir().join(id), check)?; } else { std::fs::write(off(id), "")?; keo_effects::unregister_plugin(id); keo_transitions::unregister_plugin(id); }
    Ok(())
}
pub fn uninstall(id: &str) -> Result<()> {
    if !good_id(id) || !dir().join(id).is_dir() { return Err(KeoError::NotFound(format!("plugin {id}"))); }
    keo_effects::unregister_plugin(id);
    keo_transitions::unregister_plugin(id);
    Ok(std::fs::remove_dir_all(dir().join(id))?)
}
pub fn folder() -> PathBuf { let d = dir(); let _ = std::fs::create_dir_all(&d); d }
