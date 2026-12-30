//! Draws the moving previews that ship with the app: previews <folder>. tools/pack_previews.py then puts them in one file.
use keo_studio_engine::library::{all as library, packed, picture};
fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    // With "check" nothing is drawn: it only says whether the file that ships still fits.
    let check = std::env::args().nth(1).is_some_and(|a| a == "check");
    if !check { std::env::set_var("KEO_MODELS_DIR", out.join("none")); std::env::set_var("KEO_DATA_DIR", &out); }
    let mut l: Vec<(&str, String, bool)> = keo_effects::all().iter().map(|e| ("effect", e.id.clone(), true)).collect();
    l.extend(keo_transitions::all().iter().map(|t| ("transition", t.id.clone(), true)));
    l.extend(keo_render::lut::BUILTIN.iter().map(|(i, _)| ("look", i.to_string(), true)));
    l.extend(keo_templates::library::builtin().iter().map(|t| ("template", t.id.clone(), true)));
    use keo_transitions::animation::{all, Slot};
    for a in all() { for (n, k) in [("in", Slot::In), ("out", Slot::Out), ("combo", Slot::Combo)] { if keo_transitions::animation::get(k, a.id).is_some() { l.push(("animation", format!("{n}:{}", a.id), false)); } } }
    let lib = library();
    // Text styles are drawn on each computer, because Windows and the Mac do not have the same fonts.
    for (list, kind, moving) in [("elements", "element", false), ("scenes", "scene", false)] { for e in lib[list].as_array().unwrap() { l.push((kind, e["id"].as_str().or(e.as_str()).unwrap().to_string(), moving)); } }
    l.sort(); l.dedup();
    if check {
        let old = l.iter().filter(|(k, i, m)| packed(k, i, *m) != Some(true)).count();
        if old > 0 { eprintln!("{old} of {} previews are missing or old. Run scripts/release.sh previews", l.len()); std::process::exit(1); }
        return println!("All {} previews are up to date", l.len());
    }
    let n = l.len();
    for (i, (k, id, moving)) in l.iter().enumerate() {
        if let Err(e) = picture(k, id, *moving) { eprintln!("{k} {id}: {e}"); std::process::exit(1); }
        if i % 100 == 0 { println!("{i} of {n}"); }
    }
    println!("{n} previews");
}
