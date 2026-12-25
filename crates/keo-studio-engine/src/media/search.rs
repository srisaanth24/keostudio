//! Finding footage by describing it. Words are matched with what local analysis saw and heard, on this computer.
use super::{analysis::{self, pretty}, keys};
use keo_core::{invalid, Result};
use keo_motion_tracking::language;
use keo_timeline::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// Everyday words for what the recogniser calls something else.
const SAME: &[(&str, &[&str])] = &[
    ("sea", &["ocean", "shore"]), ("ocean", &["ocean"]), ("water", &["water", "water_body", "ocean", "lake", "river", "pool", "waterfall"]), ("coast", &["shore", "beach", "ocean", "cliff"]), ("seaside", &["shore", "beach", "ocean"]),
    ("sunset", &["sunset_sunrise"]), ("sunrise", &["sunset_sunrise"]), ("dusk", &["sunset_sunrise"]), ("dawn", &["sunset_sunrise"]), ("night", &["night_sky"]), ("stars", &["night_sky"]), ("sky", &["sky", "blue_sky", "cloudy", "night_sky"]), ("cloud", &["cloudy"]),
    ("person", &["people"]), ("man", &["people"]), ("woman", &["people"]), ("human", &["people"]), ("someone", &["people"]), ("group", &["crowd"]), ("audience", &["crowd"]), ("kid", &["child"]), ("boy", &["child"]), ("girl", &["child"]), ("toddler", &["child", "baby"]),
    ("face", &["faces"]), ("portrait", &["faces"]), ("car", &["car", "automobile", "sportscar", "suv", "convertible"]), ("bike", &["bicycle", "motorcycle"]), ("motorbike", &["motorcycle"]), ("plane", &["airplane", "aircraft"]), ("ship", &["cruise_ship", "warship", "watercraft"]), ("boat", &["boat", "watercraft", "sailboat", "speedboat", "yacht"]),
    ("city", &["cityscape", "skyscraper", "street", "building"]), ("town", &["cityscape", "street"]), ("house", &["house_single", "domicile"]), ("home", &["house_single", "living_room", "interior_room"]), ("office", &["cubicle", "desk", "computer"]), ("shop", &["interior_shop", "storefront"]), ("store", &["interior_shop", "storefront"]), ("road", &["road", "road_other", "street"]),
    ("puppy", &["dog"]), ("pet", &["dog", "cat"]), ("nature", &["forest", "mountain", "lake", "river", "ocean", "shore", "grass", "waterfall", "tree", "cliff", "desert"]), ("wood", &["forest"]), ("woods", &["forest"]), ("tree", &["tree", "forest", "palm_tree", "oak_tree", "maple_tree"]), ("hill", &["hill", "mountain"]), ("mountain", &["mountain", "hill"]), ("field", &["grass", "farm", "rice_field"]),
    ("meal", &["food"]), ("cooking", &["cookware", "kitchen", "food"]), ("dinner", &["food", "dining_room"]), ("mobile", &["phone"]), ("smartphone", &["phone"]), ("tv", &["television"]), ("glasses", &["eyeglasses", "sunglasses"]), ("trainers", &["sneaker", "shoes"]), ("football", &["football", "soccer"]), ("gym", &["health_club", "workout"]), ("party", &["celebration", "nightclub"]), ("marriage", &["wedding"]),
];
const CLASSES: &[(&str, &str)] = &[("indoor", "indoor"), ("indoors", "indoor"), ("inside", "indoor"), ("interior", "indoor"), ("outdoor", "outdoor"), ("outdoors", "outdoor"), ("outside", "outdoor"), ("exterior", "outdoor"), ("closeup", "close_up"), ("close-up", "close_up"), ("wide", "wide"), ("establishing", "establishing"), ("interview", "interview"), ("broll", "b_roll"), ("b-roll", "b_roll"), ("landscape", "landscape"), ("scenery", "landscape"), ("scenic", "landscape"), ("product", "product"), ("action", "action"), ("sport", "action"), ("sports", "action"), ("fast", "action"), ("moving", "camera_movement"), ("panning", "camera_movement"), ("static", "static"), ("still", "static"), ("steady", "static")];
const SKIP: &str = " a an the of in on at with and or for to from by is are be it its this that some any my me show find search get give want clip clips shot shots video videos footage scene scenes photo photos picture pictures image images where there has have having which near next into over under very ";

#[derive(Debug, PartialEq)]
enum Term { /// Labels, categories or both, any of which will do.
    Seen(Vec<String>), Class(&'static str), Talking, Music, Quiet, Dark, Bright, Blurry, Shaky, Sharp, Fast, Slow, /// Matched against names, tags, notes and speech only.
    Text }
struct Word { text: String, term: Term, not: bool, /// Less than 1 when only a related meaning was found.
    trust: f32 }

fn single(w: &str) -> String { if w.len() > 4 && w.ends_with("ies") { format!("{}y", &w[..w.len() - 3]) } else if w.len() > 4 && (w.ends_with("ches") || w.ends_with("shes") || w.ends_with("xes")) { w[..w.len() - 2].into() } else if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") { w[..w.len() - 1].into() } else { w.into() } }
fn parse(q: &str, vocab: &HashSet<String>) -> Vec<Word> {
    let clean: String = q.to_lowercase().replace("close up", "close-up").replace("b roll", "b-roll").chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '\'' { c } else { ' ' }).collect();
    let (mut out, mut not): (Vec<Word>, bool) = (vec![], false);
    let words: Vec<&str> = clean.split_whitespace().collect();
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        // Two words can be one thing, such as "traffic light".
        let pair = words.get(i + 1).map(|n| format!("{}_{}", w, single(n))).filter(|p| vocab.contains(p));
        i += 1;
        if matches!(w, "no" | "without" | "not" | "except") { not = true; continue; }
        if has(SKIP, w) { continue; }
        let one = single(w);
        let mut trust = 1.0;
        let term = if let Some(p) = pair { i += 1; Term::Seen(vec![p]) }
            else if let Some(c) = CLASSES.iter().find(|c| c.0 == w || c.0 == one) { Term::Class(c.1) }
            else { match one.as_str() {
                "talking" | "talk" | "speaking" | "speech" | "voice" | "dialogue" | "saying" => Term::Talking,
                "music" | "song" => Term::Music, "silent" | "silence" | "quiet" => Term::Quiet, "dark" | "dim" => Term::Dark, "bright" | "sunny" => Term::Bright,
                "blurry" | "blurred" | "soft" => Term::Blurry, "shaky" | "handheld" => Term::Shaky, "sharp" | "crisp" => Term::Sharp, "energetic" | "busy" => Term::Fast, "calm" | "slow" => Term::Slow,
                "vehicle" | "animal" | "building" | "face" | "faces" => { let mut v = vec![format!("{}s", one.trim_end_matches('s'))]; v.push(one.clone()); Term::Seen(v) }
                "people" => Term::Seen(vec!["people".into()]),
                _ => {
                    let mut v: Vec<String> = SAME.iter().filter(|s| s.0 == w || s.0 == one).flat_map(|s| s.1.iter().map(|x| x.to_string())).collect();
                    if vocab.contains(&one) { v.push(one.clone()); } else if vocab.contains(w) { v.push(w.into()); }
                    // Compound names: "guitar" also means "electric_guitar".
                    if one.len() > 3 { v.extend(vocab.iter().filter(|l| l.split('_').any(|p| p == one)).cloned()); }
                    if v.is_empty() {
                        // Nothing is called that, so use the closest meanings among things that were actually seen.
                        let mut near: Vec<(f64, &String)> = vocab.iter().filter(|l| !l.contains('_')).filter_map(|l| Some((language::distance(&one, l)?, l))).filter(|x| x.0 < 0.93).collect();
                        near.sort_by(|a, b| a.0.total_cmp(&b.0));
                        v = near.iter().take(3).map(|x| x.1.clone()).collect();
                        trust = near.first().map(|x| (1.25 - x.0).clamp(0.25, 0.6) as f32).unwrap_or(1.0);
                    }
                    if v.is_empty() { Term::Text } else { v.sort(); v.dedup(); Term::Seen(v) }
                }
            } };
        out.push(Word { text: one, term, not, trust });
        not = false;
    }
    out
}
fn has(list: &str, w: &str) -> bool { list.contains(&format!(" {w} ")) }

/// Best moments first. Each result says why it matched and how sure that is.
pub fn run(p: &Project, q: &str, limit: usize) -> Result<Value> {
    if q.trim().is_empty() { return invalid("Describe what you are looking for"); }
    let k = keys(p);
    let list: Vec<(&MediaAsset, &String)> = p.media.iter().filter_map(|m| Some((m, k.get(&m.id)?))).collect();
    let sums: HashMap<&str, _> = list.iter().filter_map(|(m, k)| Some((m.id.as_str(), analysis::summary(k)?))).collect();
    let vocab: HashSet<String> = sums.values().flat_map(|s| s.labels.iter().map(|l| l.0.clone())).collect();
    let words = parse(q, &vocab);
    if words.is_empty() { return invalid("Add a word that says what is in the footage"); }
    let mut out: Vec<(f32, Value)> = vec![];
    let mut studied = 0;
    for (m, k) in list {
        let Some(s) = sums.get(m.id.as_str()) else { continue };
        if s.done.iter().any(|d| d != "scenes") { studied += 1; }
        let names = format!("{} {} {}", m.name, m.notes, m.tags.iter().filter_map(|t| p.tags.iter().find(|x| x.id == *t)).map(|t| t.name.as_str()).collect::<Vec<_>>().join(" ")).to_lowercase();
        let (sh, mo, he, tx) = (analysis::shots(k), analysis::moments(k), analysis::heard(k), analysis::lines(&analysis::words(k)));
        let whole = [(0.0, m.duration)];
        let spans: Vec<(f64, f64)> = if sh.is_empty() { whole.to_vec() } else { sh.iter().map(|s| (s.start, s.end)).collect() };
        for (si, (a, b)) in spans.iter().enumerate() {
            let v: Vec<_> = mo.iter().filter(|x| m.is_still() || (x.t >= a - 0.01 && x.t <= b + 0.01)).collect();
            let near = |r: &[(f64, f64)]| (r.iter().map(|r| (r.1.min(*b) - r.0.max(*a)).max(0.0)).sum::<f64>() / (b - a).max(0.01)) as f32;
            let positive = words.iter().filter(|w| !w.not).count();
            let mut hits = 0;
            let (mut score, mut why, mut lacks, mut at, mut fail) = (0.0f32, vec![], vec![], None::<f64>, false);
            for w in &words {
                let said = tx.iter().find(|l| l.0 < *b && l.1 > *a && l.2.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|x| single(x) == w.text));
                let named = names.split(|c: char| !c.is_alphanumeric()).any(|x| single(x) == w.text) || (w.text.len() > 3 && names.contains(&w.text));
                let shot = sh.get(si);
                let light = |i: usize| v.iter().map(|x| x.light[i]).sum::<f32>() / v.len().max(1) as f32;
                let (mut got, mut because) = match &w.term {
                    Term::Seen(l) => {
                        let mut best = (0.0f32, String::new(), 0.0);
                        for x in &v {
                            for (n, c) in &x.labels { if *c > best.0 && l.contains(n) { best = (*c, pretty(n), x.t); } }
                            for (n, c) in [("people", x.people), ("faces", x.faces)] { if c > 0 && best.0 < 0.95 && l.iter().any(|y| y == n) { best = (0.95, n.into(), x.t); } }
                            for n in &x.animals { if best.0 < 0.95 && l.iter().any(|y| y == n || y == "animals") { best = (0.95, n.clone(), x.t); } }
                        }
                        // Whole groups, such as "vehicles", are known for the file.
                        if best.0 == 0.0 && v.len() == mo.len() { if let Some(c) = l.iter().find_map(|y| s.seen.get(y)) { best = (*c, l[0].clone(), v.first().map(|x| x.t).unwrap_or(0.0)); } }
                        if best.0 > 0.0 && !w.not { at = at.or(Some(best.2)); }
                        (best.0 * w.trust, if w.trust < 1.0 { format!("{} (related)", best.1) } else { best.1 })
                    }
                    Term::Class(c) => { let l = scene_class(m, k, si); (l.iter().find(|x| x.0 == *c).map(|x| x.1).unwrap_or(0.0), pretty(c)) }
                    Term::Talking => (he.as_ref().map(|h| near(&h.speech)).unwrap_or(0.0).min(1.0), "speech".into()),
                    Term::Music => (he.as_ref().map(|h| near(&h.music)).unwrap_or(0.0).min(1.0), "music".into()),
                    Term::Quiet => (he.as_ref().map(|h| near(&h.silence)).unwrap_or(0.0).min(1.0), "silence".into()),
                    Term::Dark if !v.is_empty() => (((0.3 - light(0)) / 0.2).clamp(0.0, 1.0), "dark".into()),
                    Term::Bright if !v.is_empty() => (((light(0) - 0.45) / 0.25).clamp(0.0, 1.0), "bright".into()),
                    Term::Blurry | Term::Sharp => { let f = keo_project::store().fact::<analysis::Quality>(k, "quality", "keo-quality-1").and_then(|q| q.scores.get("focus").copied()); (f.map(|f| if w.term == Term::Sharp { f } else { ((0.35 - f) / 0.3).clamp(0.0, 1.0) }).unwrap_or(0.0), if w.term == Term::Sharp { "sharp".into() } else { "soft focus".into() }) }
                    Term::Shaky => (shot.map(|s| ((s.shake - 0.25) * 2.0).clamp(0.0, 1.0) as f32).unwrap_or(0.0), "shaky".into()),
                    Term::Fast => (shot.map(|s| s.motion as f32).unwrap_or(0.0), "movement".into()),
                    Term::Slow => (shot.map(|s| (1.0 - s.motion * 2.0).clamp(0.0, 1.0) as f32).unwrap_or(0.0), "calm".into()),
                    _ => (0.0, String::new()),
                };
                if let Some(l) = said.filter(|_| got < 0.9) { (got, because) = (0.9, format!("said \u{201c}{}\u{201d}", l.2)); if !w.not { at = at.or(Some(l.0.max(*a))); } }
                if named && got < 0.8 { (got, because) = (0.8, format!("name, tag or note \u{201c}{}\u{201d}", w.text)); }
                if w.not {
                    // Only footage that was looked at can be said to be without something.
                    if got > 0.3 || (matches!(w.term, Term::Seen(_)) && v.is_empty()) { fail = true; } else { score += 0.6; why.push(format!("no {}", w.text)); }
                } else if got > 0.12 { score += got; why.push(because); hits += 1; }
                else { lacks.push(w.text.clone()); }
            }
            let score = score / words.len() as f32;
            // Partial matches are shown, further down, and say what was not found.
            if fail || score < 0.2 || why.is_empty() || lacks.len() > hits || (positive > 0 && hits == 0) { continue; }
            out.push((score, json!({"media": m.id, "start": a, "end": b, "at": at.unwrap_or(*a), "score": (score as f64 * 100.0).round() / 100.0, "why": why, "lacks": lacks})));
        }
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    // The best few moments of each file, so one long video does not fill the list.
    let mut per: HashMap<String, u32> = HashMap::new();
    let total = p.media.iter().filter(|m| m.kind != MediaKind::Svg).count();
    let r: Vec<Value> = out.into_iter().map(|x| x.1).filter(|v| { let n = per.entry(v["media"].as_str().unwrap_or("").into()).or_default(); *n += 1; *n <= 8 }).take(limit).collect();
    Ok(json!({"results": r, "studied": studied, "total": total, "looked_for": words.iter().map(|w| json!({"word": w.text, "not": w.not, "as": match &w.term { Term::Seen(v) => v.iter().map(|x| pretty(x)).collect(), Term::Class(c) => vec![pretty(c)], Term::Text => vec!["names, tags, notes and speech".to_string()], t => vec![format!("{t:?}").to_lowercase()] }, "related": w.trust < 1.0})).collect::<Vec<_>>()}))
}
fn scene_class(m: &MediaAsset, k: &str, i: usize) -> Vec<(String, f32)> { analysis::scenes_of(m, k).get(i).map(|s| s.classes.clone()).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn understands_plain_requests() {
        let vocab: HashSet<String> = ["ocean", "dog", "traffic_light", "people", "hill"].iter().map(|s| s.to_string()).collect();
        let t = |q: &str| parse(q, &vocab).into_iter().map(|w| (w.text, w.term, w.not)).collect::<Vec<_>>();
        assert_eq!(t("find me shots of the sea without people"), [("sea".into(), Term::Seen(vec!["ocean".into(), "shore".into()]), false), ("people".into(), Term::Seen(vec!["people".into()]), true)]);
        assert_eq!(t("dogs outdoors"), [("dog".into(), Term::Seen(vec!["dog".into()]), false), ("outdoor".into(), Term::Class("outdoor"), false)]);
        assert_eq!(t("traffic lights")[0].1, Term::Seen(vec!["traffic_light".into()]));
        assert_eq!(t("zxqv")[0].1, Term::Text);
    }
}
