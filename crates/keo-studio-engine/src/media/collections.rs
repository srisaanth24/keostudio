//! Smart collections: rules decide what is inside, so they stay up to date by themselves.
use super::analysis::Summary;
use keo_timeline::*;
use serde_json::Value;
use std::sync::Arc;

pub fn members(p: &Project, c: &Collection, about: &dyn Fn(&str) -> Option<Arc<Summary>>) -> Vec<String> {
    if !c.smart() { return c.items.iter().filter(|i| p.media(i).is_some()).cloned().collect(); }
    let used = p.used_media();
    p.media.iter().filter(|m| {
        let s = about(&m.id);
        let mut r = c.rules.iter().map(|r| matches(p, m, s.as_deref(), used.contains(m.id.as_str()), r));
        if c.all { r.all(|x| x) } else { r.any(|x| x) }
    }).map(|m| m.id.clone()).collect()
}
fn matches(p: &Project, m: &MediaAsset, s: Option<&Summary>, used: bool, r: &Rule) -> bool {
    use RuleField::*;
    let num = |x: f64| { let v = r.value.as_f64().or_else(|| r.value.as_str().and_then(|s| s.parse().ok())).unwrap_or(0.0); match r.op { RuleOp::AtLeast => x >= v, RuleOp::AtMost => x <= v, RuleOp::IsNot => (x - v).abs() > 0.01, _ => (x - v).abs() <= 0.01 } };
    let word = |x: &str| { let v = r.value.as_str().unwrap_or("").to_lowercase(); let x = x.to_lowercase(); match r.op { RuleOp::Contains => x.contains(&v), RuleOp::IsNot => x != v, _ => x == v } };
    // A missing value means yes, so "Favourite" alone reads naturally.
    let flag = |x: bool| (x == !matches!(r.value, Value::Bool(false))) != (r.op == RuleOp::IsNot);
    match r.field {
        Kind => word(super::storage::group(m, false)) || (r.op != RuleOp::IsNot && word(match m.kind { MediaKind::Video => "video", MediaKind::Audio => "audio", MediaKind::Image => "image", MediaKind::Svg => "graphic" })),
        Name => word(&m.name),
        Resolution => m.is_visual() && num(m.width.max(m.height) as f64),
        Orientation => m.is_visual() && word(match m.width.cmp(&m.height) { std::cmp::Ordering::Greater => "landscape", std::cmp::Ordering::Less => "portrait", _ => "square" }),
        Duration => !m.is_still() && num(m.duration),
        Fps => m.kind == MediaKind::Video && num((m.fps * 100.0).round() / 100.0),
        Codec => word(&m.codec),
        Size => num(m.size as f64 / 1e6),
        Imported => m.imported > 0 && num((keo_core::now_ms() - m.imported) as f64 / 86_400_000.0),
        HasAudio => flag(m.has_audio),
        // Only video can have one, so "without a proxy" does not list photos and music.
        HasProxy => m.kind == MediaKind::Video && flag(m.proxy.is_some()),
        Favorite => flag(m.favorite),
        Missing => flag(m.offline),
        Rating => num(m.rating as f64),
        Label => word(m.label.as_deref().unwrap_or("")),
        Tag => { let v = r.value.as_str().unwrap_or(""); m.tags.iter().any(|t| t == v || p.tags.iter().any(|x| x.id == *t && x.name.eq_ignore_ascii_case(v))) != (r.op == RuleOp::IsNot) }
        // Something not analysed yet is neither with nor without people.
        Contains => s.is_some_and(|s| s.done.iter().any(|d| d == "objects") && s.contains(r.value.as_str().unwrap_or("")) != (r.op == RuleOp::IsNot)),
        Used => flag(used),
    }
}
