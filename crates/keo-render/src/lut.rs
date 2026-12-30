//! 3D LUTs: .cube files and KEO's built-in looks.
use keo_core::{KeoError, Result};

pub const BUILTIN: &[(&str, &str)] = &[("film", "Film Look"), ("teal_orange", "Teal & Orange"), ("moody", "Moody"), ("vintage", "Vintage"), ("noir", "Noir"), ("golden_hour", "Golden Hour"), ("cool_night", "Cool Night"), ("bleach", "Bleach Bypass"), ("cyberpunk", "Cyberpunk"), ("pastel", "Pastel"), ("vibrant", "Vibrant"), ("documentary", "Documentary"), ("silver_screen", "Silver Screen"), ("sepia_print", "Sepia Print"), ("blue_print", "Blue Print"), ("infra_pink", "Pink Forest"), ("matrix_green", "Green Code"), ("desert_heat", "Desert Heat"), ("arctic", "Arctic"), ("cross_process", "Cross Process"), ("tokyo_neon", "Rainy Neon"), ("sun_faded", "Faded by the Sun"), ("emerald", "Emerald"), ("plum", "Plum"), ("copper", "Copper"), ("day_night", "Day into Night"), ("high_key", "High Key"), ("low_key", "Low Key"), ("candy", "Candy"), ("green_nineties", "Green Nineties")];

fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn curve(x: f32, k: f32) -> f32 { let s = x * x * (3.0 - 2.0 * x); mix(x, s, k) }
fn look(name: &str, c: [f32; 3]) -> [f32; 3] {
    let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let sat = |c: [f32; 3], s: f32| { let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]; c.map(|x| l + (x - l) * s) };
    let con = |c: [f32; 3], k: f32| c.map(|x| curve(x.clamp(0.0, 1.0), k));
    let split = |c: [f32; 3], sh: [f32; 3], hi: [f32; 3], a: f32| { let t = l * l * (3.0 - 2.0 * l); [0, 1, 2].map(|i| c[i] + (sh[i] * (1.0 - t) + hi[i] * t) * a) };
    let fade = |c: [f32; 3], lo: f32, hi: f32| c.map(|x| lo + x * (hi - lo));
    match name {
        "film" => fade(split(sat(con(c, 0.45), 0.92), [-0.01, 0.01, 0.03], [0.05, 0.02, -0.04], 1.0), 0.025, 0.975),
        "teal_orange" => split(sat(con(c, 0.4), 1.1), [-0.09, 0.02, 0.08], [0.09, 0.02, -0.08], 1.0),
        "moody" => split(sat(con(c.map(|x| x.powf(1.18)), 0.4), 0.72), [-0.02, 0.01, 0.04], [0.02, 0.0, -0.02], 1.0),
        "vintage" => fade(split(sat(c, 0.75), [0.05, 0.0, 0.03], [0.06, 0.04, -0.09], 1.0), 0.07, 0.94),
        "noir" => con([l; 3], 0.9),
        "golden_hour" => split(sat(con(c, 0.2), 1.12), [0.04, 0.0, -0.03], [0.11, 0.05, -0.1], 1.0),
        "cool_night" => split(sat(con(c.map(|x| x.powf(1.2)), 0.35), 0.78), [-0.05, 0.0, 0.1], [-0.05, 0.0, 0.05], 1.0),
        "bleach" => { let b = con([l; 3], 0.8); con([0, 1, 2].map(|i| mix(c[i], b[i], 0.55)), 0.5) }
        "cyberpunk" => split(sat(con(c, 0.5), 1.25), [0.05, -0.05, 0.16], [0.08, -0.05, 0.08], 1.0),
        "pastel" => fade(sat(c.map(|x| x.powf(0.85)), 0.72), 0.12, 0.98),
        "vibrant" => sat(con(c, 0.3), 1.35),
        "documentary" => fade(split(sat(con(c, 0.3), 0.85), [0.0, 0.01, 0.02], [0.02, 0.01, -0.02], 1.0), 0.02, 0.98),
        "silver_screen" => con([l * 1.04 + 0.01; 3], 0.55),
        "sepia_print" => { let q = curve(l, 0.35); [q * 1.02 + 0.07, q * 0.88 + 0.03, q * 0.66] },
        "blue_print" => { let q = curve(l, 0.4); [q * 0.72, q * 0.9 + 0.05, q * 0.72 + 0.27] },
        "infra_pink" => sat(con([c[1].max(c[0]) * 0.95 + 0.06, mix(c[2], c[0], 0.4) * 0.72, mix(c[2], c[1], 0.45) * 0.95 + 0.05], 0.35), 1.2),
        "matrix_green" => split(sat(con(c.map(|x| x.powf(1.12)), 0.5), 0.45), [-0.05, 0.05, -0.03], [-0.07, 0.12, -0.09], 1.0),
        "desert_heat" => split(sat(con(c, 0.45), 0.85), [0.07, 0.01, -0.07], [0.15, 0.06, -0.2], 1.0),
        "arctic" => split(sat(con(c.map(|x| x.powf(0.88)), 0.3), 0.6), [-0.06, 0.02, 0.1], [-0.04, 0.03, 0.08], 1.0),
        "cross_process" => { let k = con(c, 0.65); [curve(k[0], 0.5), k[1] * 1.02, 0.2 + k[2] * 0.58] },
        "tokyo_neon" => split(sat(con(c.map(|x| x.powf(1.15)), 0.55), 1.35), [0.02, -0.03, 0.14], [0.1, -0.06, 0.1], 1.0),
        "sun_faded" => fade(split(sat(c.map(|x| x.powf(0.9)), 0.55), [0.09, 0.03, 0.05], [0.07, 0.04, -0.07], 1.0), 0.16, 0.95),
        "emerald" => split(sat(con(c, 0.4), 0.9), [-0.06, 0.05, 0.03], [0.05, 0.06, -0.08], 1.0),
        "plum" => split(sat(con(c, 0.4), 0.85), [0.07, -0.05, 0.12], [0.07, -0.01, 0.02], 1.0),
        "copper" => { let q = con([l; 3], 0.5); split(sat([0, 1, 2].map(|i| mix(c[i], q[i], 0.6)), 1.0), [0.08, 0.0, -0.05], [0.16, 0.03, -0.14], 1.0) },
        "day_night" => split(sat(con(c.map(|x| x.powf(1.5) * 0.72), 0.25), 0.5), [-0.03, 0.0, 0.09], [-0.09, 0.0, 0.14], 1.0),
        "high_key" => sat(con(c.map(|x| x.powf(0.62)), 0.2), 0.92),
        "low_key" => sat(con(c.map(|x| x.powf(1.55)), 0.55), 0.95),
        "candy" => fade(split(sat(c.map(|x| x.powf(0.85)), 1.3), [0.08, -0.01, 0.1], [0.05, -0.02, 0.05], 1.0), 0.06, 1.0),
        "green_nineties" => fade(split(sat(con(c, 0.25), 0.7), [-0.02, 0.05, 0.01], [0.03, 0.06, -0.06], 1.0), 0.06, 0.93),
        _ => c,
    }
}
/// Returns (size, RGBA8 data with red changing fastest).
pub fn load(id: &str) -> Result<(u32, Vec<u8>)> {
    let enc = |c: [f32; 3]| { let q = c.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8); [q[0], q[1], q[2], 255] };
    if let Some(name) = id.strip_prefix("builtin:") {
        if !BUILTIN.iter().any(|b| b.0 == name) { return Err(KeoError::NotFound(format!("LUT {name}. Built-in LUTs: {}", BUILTIN.iter().map(|b| b.0).collect::<Vec<_>>().join(", ")))); }
        let n = 33;
        let mut v = Vec::with_capacity(n * n * n * 4);
        for b in 0..n { for g in 0..n { for r in 0..n { v.extend(enc(look(name, [r, g, b].map(|x| x as f32 / (n - 1) as f32)))); } } }
        return Ok((n as u32, v));
    }
    let bad = |m: &str| KeoError::Invalid(format!("LUT file: {m}"));
    if std::fs::metadata(id).map_err(|_| KeoError::NotFound(format!("LUT file {id}")))?.len() > 64 << 20 { return Err(bad("too large")); }
    let text = std::fs::read_to_string(id).map_err(|_| bad("not a text .cube file"))?;
    let (mut n, mut lo, mut hi, mut v) = (0usize, [0f32; 3], [1f32; 3], vec![]);
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let w: Vec<&str> = l.split_whitespace().collect();
        let nums = |s: &[&str]| -> Option<[f32; 3]> { if s.len() < 3 { None } else { Some([s[0].parse().ok()?, s[1].parse().ok()?, s[2].parse().ok()?]) } };
        match w[0] { "LUT_3D_SIZE" => n = w.get(1).and_then(|x| x.parse().ok()).unwrap_or(0), "LUT_1D_SIZE" => return Err(bad("1D LUTs are not supported")), "DOMAIN_MIN" => lo = nums(&w[1..]).ok_or_else(|| bad("bad DOMAIN_MIN"))?, "DOMAIN_MAX" => hi = nums(&w[1..]).ok_or_else(|| bad("bad DOMAIN_MAX"))?, _ => if let Some(c) = nums(&w) { v.extend(enc(c)); } }
    }
    if lo != [0.0; 3] || hi != [1.0; 3] { return Err(bad("only the 0..1 domain is supported")); }
    if !(2..=128).contains(&n) || v.len() != n * n * n * 4 { return Err(bad("size and data do not match")); }
    Ok((n as u32, v))
}

/// Smooth monotone curve through the points, sampled at 256 steps.
pub fn curve_table(points: &[[f64; 2]]) -> [u8; 256] {
    let mut p: Vec<[f64; 2]> = points.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]));
    p.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-4);
    if p.is_empty() { p = vec![[0.0, 0.0], [1.0, 1.0]]; }
    if p[0][0] > 0.0 { let y = if p.len() == 1 { 0.0 } else { p[0][1] }; p.insert(0, [0.0, y.min(p[0][1])]); }
    if p[p.len() - 1][0] < 1.0 { let y = p[p.len() - 1][1]; p.push([1.0, if p.len() <= 2 { 1.0 } else { y }]); }
    let n = p.len();
    let d: Vec<f64> = (0..n - 1).map(|i| (p[i + 1][1] - p[i][1]) / (p[i + 1][0] - p[i][0])).collect();
    let mut m: Vec<f64> = (0..n).map(|i| if i == 0 { d[0] } else if i == n - 1 { d[n - 2] } else if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (d[i - 1] + d[i]) / 2.0 }).collect();
    for i in 0..n - 1 { if d[i] == 0.0 { m[i] = 0.0; m[i + 1] = 0.0; continue; } let (a, b) = (m[i] / d[i], m[i + 1] / d[i]); let s = a * a + b * b; if s > 9.0 { let t = 3.0 / s.sqrt(); m[i] = t * a * d[i]; m[i + 1] = t * b * d[i]; } }
    std::array::from_fn(|k| {
        let x = k as f64 / 255.0;
        let i = p.windows(2).position(|w| x <= w[1][0]).unwrap_or(n - 2);
        let h = p[i + 1][0] - p[i][0];
        let t = (x - p[i][0]) / h;
        let (t2, t3) = (t * t, t * t * t);
        let y = (2.0 * t3 - 3.0 * t2 + 1.0) * p[i][1] + (t3 - 2.0 * t2 + t) * h * m[i] + (-2.0 * t3 + 3.0 * t2) * p[i + 1][1] + (t3 - t2) * h * m[i + 1];
        (y.clamp(0.0, 1.0) * 255.0).round() as u8
    })
}
