//! Picture styles and effects around people, written as plain shader text in `styles/*.wgsl`.
//!
//! An entry starts with `### id | Name | Category | person | About`, where person is `-`, `wants` (better with the cut-out of
//! the person, works without) or `needs`. Parameters follow as `= id | Name | min | max | default | unit`,
//! `= id | Name | #colour` or `= id | Name | on/off`. The rest is shader code, with `@pass` between passes.
//! A pass can be the name of a shared one: `@smooth`, `@plate` or `@head`. A pass that defines `look` instead of `fx` is
//! mixed over the picture by the first parameter.
use super::library::{c, e, s, t};
use super::more::MOVE;
use super::{EffectDef, ParamDef};

const HELP: &str = include_str!("styles/help.wgsl");
const LOOK: &str = "\nfn fx(uv: vec2f) -> vec4f { let o = orig(uv); return ink_on(o, look(uv, st(o), st(tex(uv)), uv * S(), who(uv)), P(0)); }";

fn shared(name: &str) -> Option<&'static str> {
    match name { "smooth" => Some(include_str!("styles/smooth.wgsl")), "plate" => Some(include_str!("styles/plate.wgsl")), "head" => Some(include_str!("styles/head.wgsl")), _ => None }
}
fn param(l: &str) -> Option<ParamDef> {
    let f: Vec<&str> = l.split('|').map(str::trim).collect();
    let n = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok());
    Some(match f.get(2)? {
        x if x.starts_with('#') => c(f[0], f[1], u32::from_str_radix(&x[1..], 16).ok()?),
        x if *x == "on" || *x == "off" => t(f[0], f[1], *x == "on"),
        _ => s(f[0], f[1], n(2)?, n(3)?, n(4)?, f.get(5).copied().unwrap_or("")),
    })
}
/// Reads entries from text. A mistake names the entry it is in.
pub fn parse(text: &str) -> Result<Vec<EffectDef>, String> {
    let mut v = vec![];
    for b in text.split("\n### ").skip(1) {
        let (head, rest) = b.split_once('\n').ok_or("An entry has no body")?;
        let h: Vec<&str> = head.split('|').map(str::trim).collect();
        if h.len() != 5 { return Err(format!("{head}: five parts expected")); }
        let mut params = vec![];
        let mut code: Vec<String> = vec![];
        let mut open = false;
        for l in rest.lines() {
            if let Some(p) = l.strip_prefix("= ") { params.push(param(p).ok_or_else(|| format!("{}: {l}", h[0]))?); continue; }
            if let Some(n) = l.strip_prefix('@') { open = false; if let Some(q) = shared(n.trim()) { code.push(q.into()); } continue; }
            if l.trim().is_empty() || l.starts_with("//") { continue; }
            if !open { code.push(String::new()); open = true; }
            let last = code.last_mut().unwrap();
            last.push_str(l); last.push('\n');
        }
        let code: Vec<String> = code.into_iter().map(|b| format!("{MOVE}{HELP}{b}{}", if b.contains("fn look(") { LOOK } else { "" })).collect();
        let mut d = e(h[0], h[1], h[2], h[4], params, &code.iter().map(String::as_str).collect::<Vec<_>>());
        match h[3] { "-" => {} "wants" => d.wants_matte = true, "needs" => { d.needs_matte = true; d.wants_matte = true; } x => return Err(format!("{}: {x}", h[0])) }
        v.push(d);
    }
    Ok(v)
}
pub fn effects() -> Vec<EffectDef> {
    [include_str!("styles/folk.wgsl"), include_str!("styles/material.wgsl"), include_str!("styles/drawn.wgsl"), include_str!("styles/darkroom.wgsl"), include_str!("styles/person.wgsl")].iter().flat_map(|t| parse(t).expect("built-in styles")).collect()
}
