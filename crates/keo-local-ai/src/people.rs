//! Finding people: a soft cut-out of everyone in a picture, and where the faces are.
use crate::bundled;
use keo_core::{KeoError, Result};
use rten::{Model, ValueView};
use rten_tensor::{prelude::*, NdTensor, Tensor};
use std::sync::OnceLock;

pub struct Matte { pub w: u32, pub h: u32, pub data: Vec<u8> }
/// Centre and size, normalised 0..1 with the origin at the top left.
#[derive(Debug, Clone, Copy)]
pub struct Face { pub x: f64, pub y: f64, pub w: f64, pub h: f64, pub score: f32 }

fn err(m: impl std::fmt::Display) -> KeoError { KeoError::Render(format!("On-device AI: {m}")) }
type Slot = OnceLock<std::result::Result<Model, String>>;
fn model(slot: &'static Slot, file: &str) -> Result<&'static Model> {
    slot.get_or_init(|| { let p = bundled("models", file).ok_or_else(|| format!("{file} is missing. Reinstall KEO Studio."))?; Model::load_file(p).map_err(|e| e.to_string()) }).as_ref().map_err(err)
}
static FAST: Slot = OnceLock::new();
static BEST: Slot = OnceLock::new();
static FACES: Slot = OnceLock::new();
pub fn available() -> bool { static A: OnceLock<bool> = OnceLock::new(); *A.get_or_init(|| ["person-fast.onnx", "person-best.onnx", "faces.onnx"].iter().all(|f| bundled("models", f).is_some())) }

/// Resize by averaging the covered area, so small text and edges do not shimmer, into planes of `f(channel, value)`.
fn planes(rgba: &[u8], w: usize, h: usize, tw: usize, th: usize, order: [usize; 3], f: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut out = vec![0f32; tw * th * 3];
    for y in 0..th {
        let (y0, y1) = (y * h / th, ((y + 1) * h).div_ceil(th).clamp(y * h / th + 1, h));
        let sy = ((y1 - y0) / 4).max(1);
        for x in 0..tw {
            let (x0, x1) = (x * w / tw, ((x + 1) * w).div_ceil(tw).clamp(x * w / tw + 1, w));
            let sx = ((x1 - x0) / 4).max(1);
            let (mut s, mut n) = ([0u32; 3], 0u32);
            for j in (y0..y1).step_by(sy) { for i in (x0..x1).step_by(sx) { let p = &rgba[(j * w + i) * 4..]; for k in 0..3 { s[k] += p[k] as u32; } n += 1; } }
            for (k, o) in order.iter().enumerate() { out[k * tw * th + y * tw + x] = f(s[*o] as f32 / n as f32); }
        }
    }
    out
}
fn check(rgba: &[u8], w: u32, h: u32) -> Result<()> { if w < 2 || h < 2 || rgba.len() < (w as usize) * (h as usize) * 4 { return Err(err("the picture is too small")); } Ok(()) }

/// Soft mask of the people in a picture. `best` takes longer and keeps finer edges such as hair.
pub fn matte(rgba: &[u8], w: u32, h: u32, best: bool) -> Result<Matte> {
    check(rgba, w, h)?;
    let (m, tw, th) = if best {
        // The detailed network accepts any size in steps of 32; the short side is kept near 512.
        let k = 512.0 / w.min(h) as f64;
        let side = |v: u32| (((v as f64 * k / 32.0).round() as usize).clamp(8, 40)) * 32;
        (model(&BEST, "person-best.onnx")?, side(w), side(h))
    } else { (model(&FAST, "person-fast.onnx")?, 256, 256) };
    let d = planes(rgba, w as usize, h as usize, tw, th, [0, 1, 2], |v| if best { v / 127.5 - 1.0 } else { v / 255.0 });
    let x = NdTensor::from_data([1, 3, th, tw], d);
    let y: Tensor<f32> = m.run_one(ValueView::from(x.view()).into(), None).map_err(err)?.try_into().map_err(|_| err("unexpected answer"))?;
    if y.len() != tw * th { return Err(err(format!("unexpected answer {:?}", y.shape()))); }
    Ok(Matte { w: tw as u32, h: th as u32, data: y.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8).collect() })
}

const SIDE: usize = 640;
/// Faces, surest first.
pub fn faces(rgba: &[u8], w: u32, h: u32) -> Result<Vec<Face>> {
    check(rgba, w, h)?;
    let m = model(&FACES, "faces.onnx")?;
    // Keep the shape of the picture and leave the rest of the square empty.
    let k = SIDE as f64 / w.max(h) as f64;
    let (tw, th) = (((w as f64 * k) as usize).clamp(1, SIDE), ((h as f64 * k) as usize).clamp(1, SIDE));
    let p = planes(rgba, w as usize, h as usize, tw, th, [2, 1, 0], |v| v);
    let mut d = vec![0f32; SIDE * SIDE * 3];
    for c in 0..3 { for y in 0..th { d[(c * SIDE + y) * SIDE..][..tw].copy_from_slice(&p[(c * th + y) * tw..][..tw]); } }
    let x = NdTensor::from_data([1, 3, SIDE, SIDE], d);
    let id = |n: String| m.node_id(&n).map_err(err);
    let input = *m.input_ids().first().ok_or_else(|| err("no input"))?;
    let mut want = vec![];
    for s in [8, 16, 32] { for n in ["cls", "obj", "bbox"] { want.push(id(format!("{n}_{s}"))?); } }
    let r = m.run(vec![(input, ValueView::from(x.view()).into())], &want, None).map_err(err)?;
    let r: Vec<Tensor<f32>> = r.into_iter().map(|v| v.try_into().map_err(|_| err("unexpected answer"))).collect::<Result<_>>()?;
    let mut found = vec![];
    for (i, s) in [8usize, 16, 32].into_iter().enumerate() {
        let (cls, obj, bb) = (r[i * 3].to_vec(), r[i * 3 + 1].to_vec(), r[i * 3 + 2].to_vec());
        let n = SIDE / s;
        if cls.len() < n * n || obj.len() < n * n || bb.len() < n * n * 4 { return Err(err("unexpected answer")); }
        for q in 0..n * n {
            let score = (cls[q].clamp(0.0, 1.0) * obj[q].clamp(0.0, 1.0)).sqrt();
            if score < 0.7 { continue; }
            let (b, s) = (&bb[q * 4..q * 4 + 4], s as f32);
            let (cx, cy) = (((q % n) as f32 + b[0]) * s, ((q / n) as f32 + b[1]) * s);
            let (bw, bh) = (b[2].exp() * s, b[3].exp() * s);
            found.push(Face { x: cx as f64 / tw as f64, y: cy as f64 / th as f64, w: bw as f64 / tw as f64, h: bh as f64 / th as f64, score });
        }
    }
    found.sort_by(|a, b| b.score.total_cmp(&a.score));
    // The same face is reported several times; keep the surest.
    let mut out: Vec<Face> = vec![];
    for f in found { if !out.iter().any(|o| overlap(o, &f) > 0.3) { out.push(f); } }
    Ok(out)
}
fn overlap(a: &Face, b: &Face) -> f64 {
    let side = |ax: f64, aw: f64, bx: f64, bw: f64| ((ax + aw / 2.0).min(bx + bw / 2.0) - (ax - aw / 2.0).max(bx - bw / 2.0)).max(0.0);
    let i = side(a.x, a.w, b.x, b.w) * side(a.y, a.h, b.y, b.h);
    i / (a.w * a.h + b.w * b.h - i).max(1e-9)
}
