//! Finding the same or nearly the same media. It only reports; removing is always the user's decision.
use super::key;
use crate::{library, tasks, tasks::Ctx, Engine};
use keo_core::Result;
use keo_media::identity::{alike, checksum, looks, Look};
use keo_project::store;
use keo_timeline::*;
use serde_json::{json, Value};
use std::collections::HashMap;

pub fn sum(m: &MediaAsset, k: &str, c: &Ctx) -> Result<String> {
    if let Some(s) = store().fact(k, "checksum", "sha256") { return Ok(s); }
    // A picture sequence is compared by its first and last picture.
    let s = match &m.sequence { Some(q) => { let f = |n| keo_media::probe::numbered(&q.pattern, n); format!("{}{}{}", checksum(&f(q.start), &|_| !c.stopped())?, checksum(&f(q.start + q.count - 1), &|_| !c.stopped())?, q.count) } None => checksum(&m.path, &|_| !c.stopped())? };
    store().set_fact(k, "checksum", "sha256", &s)?;
    Ok(s)
}
fn look(m: &MediaAsset, k: &str) -> Result<Vec<Look>> {
    if let Some(v) = store().fact(k, "looks", "keo-look-1") { return Ok(v); }
    let v = looks(&library::source(m))?;
    store().set_fact(k, "looks", "keo-look-1", &v)?;
    Ok(v)
}
/// Frames with almost no detail, such as black or a plain wall, match everything and prove nothing.
fn telling(l: &Look) -> bool { l.bits.count_ones() >= 6 }

/// The copy worth keeping: most pixels, then most data, then the older file, then the one used longest.
fn best(v: &[&MediaAsset]) -> String {
    let age = |m: &MediaAsset| std::fs::metadata(&m.path).and_then(|f| f.created().or_else(|_| f.modified())).unwrap_or_else(|_| std::time::SystemTime::now());
    v.iter().max_by_key(|m| (m.width as u64 * m.height as u64, m.size, std::cmp::Reverse(age(m)), std::cmp::Reverse(m.imported))).map(|m| m.id.clone()).unwrap_or_default()
}
fn group(kind: &str, score: f64, v: Vec<&MediaAsset>, used: &std::collections::HashSet<&str>) -> Value {
    json!({"kind": kind, "score": score, "keep": best(&v), "media": v.iter().map(|m| json!({"id": m.id, "used": used.contains(m.id.as_str())})).collect::<Vec<_>>()})
}

pub fn spawn(e: &'static Engine) -> Value {
    tasks::spawn("duplicates", "Looking for duplicates", move |c| {
        let c = &c.in_background();
        let p = e.project()?;
        let used = p.used_media();
        let list: Vec<&MediaAsset> = p.media.iter().filter(|m| !m.offline).collect();
        let keys: HashMap<&str, String> = list.iter().filter_map(|m| Some((m.id.as_str(), key(m)?))).collect();
        let mut out = vec![];
        // Only files of equal size can be equal, so few need reading in full.
        let mut sizes: HashMap<u64, Vec<&MediaAsset>> = HashMap::new();
        for m in &list { sizes.entry(m.size).or_default().push(m); }
        let same: Vec<&MediaAsset> = sizes.values().filter(|v| v.len() > 1).flatten().copied().collect();
        let mut sums: HashMap<String, Vec<&MediaAsset>> = HashMap::new();
        for (i, m) in same.iter().enumerate() {
            if !c.progress(i as f64 / same.len() as f64 * 0.3) { return Err(keo_core::KeoError::Cancelled); }
            c.note(&m.name);
            sums.entry(sum(m, &keys[m.id.as_str()], c)?).or_default().push(m);
        }
        let mut twin: std::collections::HashSet<&str> = Default::default();
        for v in sums.into_values().filter(|v| v.len() > 1) { twin.extend(v.iter().skip(1).map(|m| m.id.as_str())); out.push(group("exact", 1.0, v, &used)); }
        // One of each exact group is enough for comparing pictures.
        let see: Vec<&MediaAsset> = list.iter().copied().filter(|m| matches!(m.kind, MediaKind::Video | MediaKind::Image) && !twin.contains(m.id.as_str())).collect();
        let mut l: Vec<(&MediaAsset, Vec<Look>)> = vec![];
        for (i, m) in see.iter().enumerate() {
            if !c.progress(0.3 + i as f64 / see.len() as f64 * 0.7) { return Err(keo_core::KeoError::Cancelled); }
            c.note(&m.name);
            if let Ok(v) = look(m, &keys[m.id.as_str()]) { l.push((m, v)); }
        }
        let mut taken = vec![false; l.len()];
        for i in 0..l.len() {
            if taken[i] || !l[i].1.iter().any(telling) { continue; }
            let (mut near, mut low) = (vec![l[i].0], 1.0f64);
            for j in i + 1..l.len() {
                let (a, b) = (&l[i], &l[j]);
                if taken[j] || a.0.kind != b.0.kind || (a.0.duration - b.0.duration).abs() > (a.0.duration * 0.05).max(0.3) { continue; }
                let s = alike(&a.1, &b.1);
                if s > 0.86 { near.push(b.0); low = low.min(s); taken[j] = true; }
            }
            if near.len() > 1 { taken[i] = true; out.push(group(if l[i].0.kind == MediaKind::Image { "image" } else { "similar" }, low, near, &used)); }
        }
        // Different videos that share shots, such as two versions of an edit or a trimmed copy.
        for i in 0..l.len() { for j in i + 1..l.len() {
            let (a, b) = (&l[i], &l[j]);
            if a.0.kind != MediaKind::Video || b.0.kind != MediaKind::Video || (taken[i] && taken[j]) { continue; }
            let hits = a.1.iter().filter(|x| telling(x) && b.1.iter().any(|y| x.distance(y) < 0.1)).count();
            if hits >= 2 { out.push(group("frames", hits as f64 / 8.0, vec![a.0, b.0], &used)); }
        } }
        Ok(json!({"groups": out, "checked": list.len()}))
    })
}
/// The name of a file already in the project with the same contents.
pub fn twin(p: &Project, m: &MediaAsset, k: &str, c: &Ctx) -> Option<String> {
    let near: Vec<&MediaAsset> = p.media.iter().filter(|x| x.size == m.size && x.kind == m.kind && x.path != m.path && !x.offline).collect();
    if near.is_empty() { return None; }
    let s = sum(m, k, c).ok()?;
    near.into_iter().find(|x| key(x).and_then(|k| sum(x, &k, c).ok()).is_some_and(|y| y == s)).map(|x| x.name.clone())
}
