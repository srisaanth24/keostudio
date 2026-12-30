//! Effect library. Each effect is a list of WGSL passes plus typed parameters.
//! The GPU plumbing lives in `keo-render`; this crate only describes effects.
use keo_core::{invalid, new_id, Id, Result};
use keo_keyframes::Param;
use parking_lot::RwLock;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

mod bold;
mod library;
mod extra;
mod fresh;
mod lively;
mod more;
mod rich;
mod vivid;
mod wild;
mod wild_fx;
pub mod styles;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamKind { Slider, Toggle, Color }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParamDef {
    pub id: String,
    pub name: String,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    #[serde(default)]
    pub unit: String,
    #[serde(default = "slider")]
    pub kind: ParamKind,
    /// What it was before the control existed: used for clips saved without it, so an old project never changes its look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<f64>,
}
fn slider() -> ParamKind { ParamKind::Slider }

#[derive(Debug, Clone, Serialize)]
pub struct EffectDef {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub params: Vec<ParamDef>,
    /// WGSL bodies; each defines `fn fx(uv: vec2f) -> vec4f`.
    #[serde(skip)]
    pub passes: Vec<String>,
    /// Needs the person matte from the segmentation model.
    pub needs_matte: bool,
    /// Gets the person matte when there is one, and `u.mb` says whether somebody is in the picture.
    pub wants_matte: bool,
    /// `None` for built-in effects, the plugin id otherwise.
    pub plugin: Option<String>,
    /// "effect", or "filter" for a one-click colour filter. A clip has at most one filter.
    pub group: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EffectInstance {
    #[serde(default)]
    pub id: Id,
    /// Effect id from the effect library.
    pub kind: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub params: BTreeMap<String, Param>,
}
fn yes() -> bool { true }

fn registry() -> &'static RwLock<Vec<Arc<EffectDef>>> {
    static R: OnceLock<RwLock<Vec<Arc<EffectDef>>>> = OnceLock::new();
    // Families in the order people look for them; within one the order stays as written.
    const ORDER: &[&str] = &["Body", "Folk Art", "Materials", "Illustration", "Darkroom", "VFX", "Shake", "Motion Shake", "Zoom", "Motion", "Light", "Glitch", "Blur", "Distortion", "Split", "Weather", "Retro", "Film", "Overlay", "Stylize", "Color", "Keying"];
    R.get_or_init(|| {
        let mut l: Vec<EffectDef> = library::all().into_iter().chain(more::effects()).chain(extra::effects()).chain(fresh::effects()).chain(bold::effects()).chain(lively::effects()).chain(vivid::effects()).chain(rich::effects()).chain(wild_fx::effects()).chain(styles::effects()).chain(more::filters()).chain(extra::filters()).chain(fresh::filters()).chain(bold::filters()).chain(lively::filters()).chain(vivid::filters()).chain(rich::filters()).chain(wild::filters()).collect();
        l.sort_by_key(|e| if e.group == "filter" { ORDER.len() + 1 } else { ORDER.iter().position(|c| *c == e.category).unwrap_or(ORDER.len()) });
        // Filters keep their own families together too.
        let first: Vec<String> = l.iter().filter(|e| e.group == "filter").map(|e| e.category.clone()).collect();
        l.sort_by_key(|e| if e.group == "filter" { 100 + first.iter().position(|c| *c == e.category).unwrap_or(0) } else { 0 });
        RwLock::new(l.into_iter().map(Arc::new).collect())
    })
}
/// The ones the newest version brought, shown together under "New".
pub fn is_new(id: &str) -> bool {
    static N: OnceLock<std::collections::HashSet<String>> = OnceLock::new();
    N.get_or_init(|| wild_fx::effects().into_iter().chain(wild::filters()).map(|e| e.id).collect()).contains(id)
}
pub fn all() -> Vec<Arc<EffectDef>> { registry().read().clone() }
pub fn get(id: &str) -> Option<Arc<EffectDef>> { registry().read().iter().find(|e| e.id == id).cloned() }
/// Add or replace a plugin effect. Built-in ids cannot be overridden.
pub fn register(def: EffectDef) -> Result<()> {
    let mut r = registry().write();
    if r.iter().any(|e| e.id == def.id && e.plugin.is_none()) {
        return invalid(format!("\"{}\" is a built-in effect id", def.id));
    }
    r.retain(|e| e.id != def.id);
    r.push(Arc::new(def));
    Ok(())
}
pub fn unregister_plugin(plugin: &str) { registry().write().retain(|e| e.plugin.as_deref() != Some(plugin)); }

impl EffectDef {
    pub fn param(&self, id: &str) -> Option<&ParamDef> { self.params.iter().find(|p| p.id == id) }
}
impl EffectInstance {
    /// Instance with every parameter present, defaults filled in and values clamped.
    pub fn new(kind: &str, values: &BTreeMap<String, f64>) -> Result<Self> {
        let Some(def) = get(kind) else {
            return invalid(format!("Unknown effect \"{kind}\". Available: {}", all().iter().map(|e| e.id.clone()).collect::<Vec<_>>().join(", ")));
        };
        for k in values.keys() {
            if def.param(k).is_none() {
                return invalid(format!("Effect \"{kind}\" has no parameter \"{k}\". It has: {}", def.params.iter().map(|p| p.id.as_str()).collect::<Vec<_>>().join(", ")));
            }
        }
        let params = def.params.iter().map(|p| (p.id.clone(), Param::from(values.get(&p.id).copied().unwrap_or(p.default).clamp(p.min, p.max)))).collect();
        Ok(Self { id: new_id("fx"), kind: kind.into(), enabled: true, params })
    }
    /// Values in definition order, ready for the shader.
    pub fn values(&self, def: &EffectDef, frame: f64) -> Vec<f32> {
        def.params.iter().map(|p| self.params.get(&p.id).map(|v| v.at(frame)).unwrap_or(p.before.unwrap_or(p.default)).clamp(p.min, p.max) as f32).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn library_is_consistent() {
        let a = all();
        assert!(a.len() >= 30);
        let mut ids: Vec<_> = a.iter().map(|e| &e.id).collect();
        ids.sort(); ids.dedup();
        assert_eq!(ids.len(), a.len());
        for e in &a {
            assert!(!e.passes.is_empty(), "{}", e.id);
            for p in &e.params { assert!(p.min <= p.default && p.default <= p.max, "{}.{}", e.id, p.id); }
        }
        assert!(EffectInstance::new("nope", &Default::default()).is_err());
        assert!(EffectInstance::new("glow", &[("zzz".to_string(), 1.0)].into()).is_err());
    }
}
