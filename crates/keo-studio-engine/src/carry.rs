//! Taking a half-finished edit to another device in one file, and going on with it there.
use crate::{engine, media, tasks, Engine};
use keo_core::{invalid, new_id, projects_dir, Id, Result};
use keo_project::{archive::{self, Fact, Keep, Plan}, store, store::Recent};
use keo_render::vector;
use keo_timeline::*;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// Measured again quickly, or only half done.
const LOCAL: &[&str] = &["details", "objects.part"];

/// Every font family the titles and captions name.
fn families(p: &Project) -> BTreeSet<String> {
    fn walk(v: &Value, out: &mut BTreeSet<String>) {
        match v {
            Value::Object(o) => for (k, v) in o { if k == "font" { if let Some(s) = v.as_str().filter(|s| !s.is_empty()) { out.insert(s.into()); } } walk(v, out); },
            Value::Array(a) => for v in a { walk(v, out); },
            _ => {}
        }
    }
    let mut out = BTreeSet::new(); walk(&json!(p.sequences), &mut out); out
}
/// The fonts the user added that this project uses, with their files, and the families that belong to the system.
fn fonts(p: &Project) -> (Vec<(String, PathBuf)>, Vec<String>) {
    let (need, own) = (families(p), vector::own_fonts());
    let mine: Vec<_> = own.into_iter().filter(|(n, f)| need.contains(n) && f.is_file()).collect();
    let rest = need.into_iter().filter(|n| !mine.iter().any(|m| &m.0 == n)).collect();
    (mine, rest)
}
/// Plugins whose effects or transitions are in the project. They are named, never packed: a plugin is a program of its own.
fn plugins(e: &Engine, p: &Project) -> Vec<String> { let s = json!(p.sequences).to_string(); e.plugins.lock().iter().filter(|x| s.contains(&format!("\"{}:", x.manifest.id))).map(|x| x.manifest.name.clone()).collect() }

/// What the export window lists: every file, how large it is and whether a clip uses it.
pub fn contents(p: &Project) -> Value {
    let used = p.used_media();
    let (mine, rest) = fonts(p);
    let mut own: Vec<Value> = vec![]; let mut seen = HashSet::new();
    for (n, f) in &mine { if seen.insert(f.clone()) { own.push(json!({"name": n, "size": std::fs::metadata(f).map_or(0, |m| m.len())})); } }
    json!({
        "media": p.media.iter().map(|m| { let gone = archive::missing(m); json!({"id": m.id, "name": m.name, "kind": m.kind, "size": if gone { m.size } else { archive::bytes(m) }, "used": used.contains(m.id.as_str()), "missing": gone, "pictures": m.sequence.as_ref().map(|s| s.count)}) }).collect::<Vec<_>>(),
        "fonts": own, "system_fonts": rest, "plugins": plugins(engine(), p), "versions": store().versions(&p.id).map_or(0, |v| v.len()),
    })
}
pub fn export(e: &'static Engine, a: &Value) -> Result<Value> {
    let (p, out) = (e.project()?, PathBuf::from(crate::text(a, "path")?));
    if out.extension().is_none_or(|x| x != archive::PACKED) { return invalid("A project file ends in .keoz"); }
    let keep: Keep = serde_json::from_value(a["media"].clone()).unwrap_or_default();
    let skip: HashSet<Id> = crate::ids(a, "skip").into_iter().collect();
    // Without a choice from the user a missing file is a mistake; in the window it is shown and left out on purpose.
    if a["missing_ok"] != json!(true) && keep != Keep::None {
        let used = p.used_media();
        if let Some(m) = p.media.iter().find(|m| !skip.contains(&m.id) && (keep == Keep::All || used.contains(m.id.as_str())) && archive::missing(m)) { return invalid(format!("{} is missing. Relink it, or leave it out.", m.name)); }
    }
    let (versions, notes, view) = (a["versions"] != json!(false), a["notes"] != json!(false), a["view"].clone());
    let own_fonts = a["fonts"] != json!(false);
    Ok(tasks::spawn("archive", "Exporting project", move |c| {
        let (mine, mut rest) = fonts(&p);
        let mine = if own_fonts { mine } else { rest.extend(mine.into_iter().map(|m| m.0)); rest.sort(); rest.dedup(); vec![] };
        let mut plan = Plan { keep, skip, fonts: mine, other_fonts: rest, plugins: plugins(engine(), &p), view, app: env!("CARGO_PKG_VERSION").into(), ..Default::default() };
        if versions { for s in store().versions(&p.id)?.into_iter().take(200) { if let Ok((v, _)) = store().snapshot(&s.id) { plan.versions.push((s, v)); } } }
        if notes { for m in &p.media { if let Some(k) = media::key(m) { plan.facts.extend(store().facts_of(&k)?.into_iter().filter(|f| !LOCAL.contains(&f.0.as_str())).map(|(kind, model, data)| Fact { media: m.id.clone(), kind, model, data })); } } }
        let m = archive::pack_with(&p, &plan, &out, &|v| c.progress(v))?;
        let away: Vec<&str> = m.media.iter().filter(|i| !i.inside).map(|i| i.name.as_str()).collect();
        Ok(json!({"path": out, "size": std::fs::metadata(&out)?.len(), "files": m.media.len() - away.len(), "left_out": away}))
    }))
}

/// This project on this computer, when it has been here before.
fn here(id: &str) -> Option<Recent> { store().recents().ok()?.into_iter().find(|r| r.id == id && r.exists && r.path.ends_with(".keo")) }
/// What is in a project file, for the user to see before it is opened.
pub fn peek(path: &Path) -> Result<Value> {
    let (m, p) = archive::peek(path)?;
    let known: HashSet<String> = vector::font_families().into_iter().collect();
    let have: Vec<String> = engine().plugins.lock().iter().map(|x| x.manifest.name.clone()).collect();
    let mut v = json!(m);
    v["file"] = json!(path); v["bytes"] = json!(std::fs::metadata(path)?.len());
    v["sequences"] = json!(p.sequences.len());
    v["away"] = json!(m.media.iter().filter(|i| !i.inside && i.used).map(|i| &i.name).collect::<Vec<_>>());
    v["fonts_missing"] = json!(m.other_fonts.iter().filter(|f| !known.contains(*f)).collect::<Vec<_>>());
    v["plugins_missing"] = json!(m.plugins.iter().filter(|f| !have.contains(f)).collect::<Vec<_>>());
    v["here"] = here(&m.project).map_or(Value::Null, |r| json!({"name": r.name, "path": r.path, "changed": std::fs::metadata(&r.path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64)}));
    Ok(v)
}
/// Unpack a project file and open it. `mode` "update" goes on with the project that is already on this computer; "copy" and "auto" never touch one that is there.
pub fn import(path: PathBuf, mode: &str) -> Result<Value> {
    if !["auto", "copy", "update"].contains(&mode) { return invalid("Choose auto, copy or update"); }
    let update = mode == "update";
    Ok(tasks::spawn("open", "Importing project", move |c| {
        let e = engine();
        let (m, _) = archive::peek(&path)?;
        let old = here(&m.project);
        if update && old.is_none() { return invalid("This project is not on this computer yet"); }
        let kept = if update { Some(keo_project::load(Path::new(&old.as_ref().unwrap().path))?) } else { None };
        // Large files that did not change are not copied a second time.
        let have = |m: &MediaAsset| kept.as_ref()?.media(&m.id).filter(|l| l.size == m.size && l.kind == m.kind && l.duration == m.duration && !archive::missing(l)).cloned();
        let (dir, target) = match &old {
            Some(r) if update => { let t = PathBuf::from(&r.path); (archive::folder(&media::storage::home(&t), "From another device").0, t) }
            _ => { let (d, _) = archive::folder(&projects_dir(), &m.name); let n = d.file_name().unwrap_or_default().to_string_lossy().into_owned(); let t = d.join(format!("{n}.{}", keo_project::EXT)); (d, t) }
        };
        c.note("Copying the files");
        let mut u = archive::unpack_with(&path, &dir, &have, &|v| c.progress(v))?;
        c.note("Opening");
        // The same project keeps its number, so that it can travel back. A second copy becomes a project of its own.
        let again = old.is_some() && !update;
        if again { u.project.id = new_id("prj"); }
        if !update { if let Some(n) = target.file_stem() { u.project.name = n.to_string_lossy().into(); } }
        if let Some(k) = &kept { store().add_version(k, "Before the import from another device")?; }
        if let Some(d) = target.parent() { std::fs::create_dir_all(d)?; }
        keo_project::save(&u.project, &target)?;
        for (id, name, at, mut v) in u.versions { v.id = u.project.id.clone(); store().keep_version(&if again { new_id("ver") } else { id }, &v, &name, at)?; }
        for f in &u.facts { if let Some(k) = u.project.media(&f.media).filter(|m| !m.offline).and_then(media::key) { if !LOCAL.contains(&f.kind.as_str()) { store().set_fact(&k, &f.kind, &f.model, &f.data)?; } } }
        let known: HashSet<String> = vector::font_families().into_iter().collect();
        let mut added = false;
        if u.manifest.fonts.iter().any(|f| !known.contains(f)) {
            let home = vector::font_folder(); std::fs::create_dir_all(&home)?;
            // A font that cannot be used is not worth losing the project for.
            for (n, b) in &u.fonts { let to = home.join(n); if !to.exists() && std::fs::write(&to, b).is_ok() { if vector::add_font(&to).is_ok() { added = true; } else { let _ = std::fs::remove_file(&to); } } }
        }
        let known: HashSet<String> = vector::font_families().into_iter().collect();
        let p = u.project;
        let used = p.used_media();
        let r = json!({"project": p.id, "name": p.name, "path": target, "view": u.manifest.view, "imported": true, "updated": update, "new_fonts": added,
            "missing": p.media.iter().filter(|m| m.offline && used.contains(m.id.as_str())).count(), "fonts_missing": u.manifest.other_fonts.iter().chain(&u.manifest.fonts).filter(|f| !known.contains(*f)).collect::<Vec<_>>()});
        c.check()?;
        e.begin(p, target, true)?;
        Ok(r)
    }))
}
