//! 3D photo: a still picture becomes two layers, the person and what is behind them, and a camera moves gently past both.
//! The photo itself is never changed. Both layers are new files and the clip they came from stays on the timeline, switched off.
use crate::{tasks::Ctx, tools::{clip, media_of}, view::still};
use keo_core::{invalid, KeoError, Result};
use keo_motion_tracking::vision;
use keo_render::space;
use keo_timeline::{command::Move3d, *};

/// What stands in front, 0..1, for every pixel of a `w` x `h` picture.
fn person(rgba: &[u8], w: usize, h: usize) -> Result<Vec<f32>> {
    let m = vision::person_matte(rgba, w as u32, h as u32, true)?;
    let (mw, mh) = (m.w as usize, m.h as usize);
    if mw < 2 || mh < 2 || m.data.iter().map(|v| *v as f64).sum::<f64>() / (m.data.len() as f64 * 255.0) < 0.004 { return invalid("No person was found in this picture. A 3D photo needs a person who stands out from the background."); }
    let mut o = Vec::with_capacity(w * h);
    for y in 0..h {
        let v = ((y as f32 + 0.5) * mh as f32 / h as f32 - 0.5).clamp(0.0, mh as f32 - 1.001); let (j, b) = (v as usize, v.fract());
        for x in 0..w {
            let u = ((x as f32 + 0.5) * mw as f32 / w as f32 - 0.5).clamp(0.0, mw as f32 - 1.001); let (i, a) = (u as usize, u.fract());
            let p = |i: usize, j: usize| m.data[j * mw + i] as f32 / 255.0;
            o.push((p(i, j) * (1.0 - a) + p(i + 1, j) * a) * (1.0 - b) + (p(i, j + 1) * (1.0 - a) + p(i + 1, j + 1) * a) * b);
        }
    }
    Ok(o)
}
/// The largest value within `r` pixels, first along the rows and then along the columns.
fn grow(m: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let line = |src: &dyn Fn(usize) -> f32, n: usize, out: &mut dyn FnMut(usize, f32)| {
        let mut q: std::collections::VecDeque<usize> = Default::default();
        for i in 0..n + r {
            if i < n { while q.back().is_some_and(|k| src(*k) <= src(i)) { q.pop_back(); } q.push_back(i); }
            if i >= r { let at = i - r; while q.front().is_some_and(|k| k + r < at) { q.pop_front(); } out(at, q.front().map_or(0.0, |k| src(*k))); }
        }
    };
    let mut a = vec![0.0; w * h];
    for y in 0..h { line(&|x| m[y * w + x], w, &mut |x, v| a[y * w + x] = v); }
    let mut b = vec![0.0; w * h];
    for x in 0..w { line(&|y| a[y * w + x], h, &mut |y, v| b[y * w + x] = v); }
    b
}
/// Paints over everything the mask covers with the colours around it: the picture is made smaller until the hole is gone, then the hole is filled again from coarse to fine.
fn fill(rgba: &[u8], hole: &[f32], w: usize, h: usize) -> Vec<u8> {
    struct Level { w: usize, h: usize, px: Vec<[f32; 4]> }
    let first = Level { w, h, px: rgba.chunks_exact(4).zip(hole).map(|(c, m)| { let k = (1.0 - m).clamp(0.0, 1.0) * c[3] as f32 / 255.0; [c[0] as f32 * k, c[1] as f32 * k, c[2] as f32 * k, k] }).collect() };
    let mut up = vec![first];
    while let Some(l) = up.last().filter(|l| l.w > 1 || l.h > 1) {
        let (nw, nh) = (l.w.div_ceil(2), l.h.div_ceil(2));
        let mut px = vec![[0.0f32; 4]; nw * nh];
        for y in 0..nh { for x in 0..nw {
            let mut s = [0.0f32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] { let c = l.px[(y * 2 + dy).min(l.h - 1) * l.w + (x * 2 + dx).min(l.w - 1)]; for k in 0..4 { s[k] += c[k]; } }
            // Whatever is known counts in full, so colours near the hole stay clear.
            if s[3] > 0.0 { let k = (s[3] * 2.0).min(1.0) / s[3]; px[y * nw + x] = s.map(|v| v * k); }
        } }
        up.push(Level { w: nw, h: nh, px });
    }
    let mut low = up.pop().map(|l| (l.w, l.h, l.px)).unwrap_or((1, 1, vec![[0.0; 4]]));
    for c in &mut low.2 { if c[3] > 0.0 { let k = 1.0 / c[3]; *c = c.map(|v| v * k); } }
    while let Some(l) = up.pop() {
        let mut px = l.px;
        for y in 0..l.h { for x in 0..l.w {
            let c = &mut px[y * l.w + x];
            if c[3] >= 0.999 { continue; }
            let (u, v) = (((x as f32 + 0.5) / 2.0 - 0.5).clamp(0.0, low.0 as f32 - 1.0), ((y as f32 + 0.5) / 2.0 - 0.5).clamp(0.0, low.1 as f32 - 1.0));
            let (i, j, a, b) = (u as usize, v as usize, u.fract(), v.fract());
            let p = |i: usize, j: usize| low.2[j.min(low.1 - 1) * low.0 + i.min(low.0 - 1)];
            let (q, r, s, t) = (p(i, j), p(i + 1, j), p(i, j + 1), p(i + 1, j + 1));
            for k in 0..4 { let under = (q[k] * (1.0 - a) + r[k] * a) * (1.0 - b) + (s[k] * (1.0 - a) + t[k] * a) * b; c[k] += under * (1.0 - c[3].min(1.0)) * if k == 3 { 0.0 } else { 1.0 }; }
            c[3] = 1.0;
        } }
        low = (l.w, l.h, px);
    }
    low.2.iter().flat_map(|c| [c[0], c[1], c[2], 255.0].map(|v| v.round().clamp(0.0, 255.0) as u8)).collect()
}
/// Only a strip beside the person ever comes into view, so that strip gets real texture: each row continues past the edge as its own mirror image, and fades into the smooth fill further in.
fn texture(rgba: &[u8], filled: &mut [u8], hole: &[f32], w: usize, h: usize) {
    let reach = (w / 5).max(4);
    let known = |x: usize, y: usize| hole[y * w + x] <= 0.0;
    for right in [false, true] {
        // The side's outline. It is kept outside the hole and made even, so neighbouring rows mirror at nearly the same place.
        let at = |x: usize| if right { w - 1 - x } else { x };
        let edge: Vec<f32> = (0..h).map(|y| (0..w).find(|x| !known(at(*x), y)).unwrap_or(w) as f32).collect();
        let k = (h / 60).max(1);
        let near = |y: usize, r: usize| y.saturating_sub(r)..(y + r + 1).min(h);
        let low: Vec<f32> = (0..h).map(|y| near(y, k).map(|i| edge[i]).fold(f32::MAX, f32::min)).collect();
        let even: Vec<f32> = (0..h).map(|y| { let n = near(y, k); let c = n.len() as f32; n.map(|i| low[i]).sum::<f32>() / c }).collect();
        for y in 0..h {
            if edge[y] >= w as f32 { continue; }
            let e = even[y].min(edge[y]);
            for x in edge[y] as usize..(edge[y] as usize + reach).min(w) {
                if known(at(x), y) { continue; }
                let from = (2.0 * e - x as f32).round();
                if from < 0.0 || !known(at(from as usize), y) { break; }
                let d = (x as f32 - edge[y]) / reach as f32;
                let t = (1.0 - d) * (1.0 - d) * (1.0 + 2.0 * d);
                let (o, i) = ((y * w + at(x)) * 4, (y * w + at(from as usize)) * 4);
                for c in 0..3 { filled[o + c] = (filled[o + c] as f32 * (1.0 - t) + rgba[i + c] as f32 * t).round() as u8; }
            }
        }
    }
}
fn layers(rgba: &[u8], w: usize, h: usize) -> Result<(Vec<u8>, Vec<u8>)> {
    let m = person(rgba, w, h)?;
    let mut front = rgba.to_vec();
    // The outline is taken in a little, so no rim of the old background travels with the person.
    for (c, k) in front.chunks_exact_mut(4).zip(&m) { let t = ((k - 0.35) / 0.5).clamp(0.0, 1.0); c[3] = (c[3] as f32 * t * t * (3.0 - 2.0 * t)) as u8; }
    let hole: Vec<f32> = grow(&m, w, h, (w.max(h) / 90).max(2)).iter().map(|v| ((v - 0.04) / 0.12).clamp(0.0, 1.0)).collect();
    let mut back = fill(rgba, &hole, w, h);
    texture(rgba, &mut back, &hole, w, h);
    Ok((front, back))
}
pub fn need(p: &Project, id: &str) -> Result<()> {
    let c = clip(p, id)?;
    if !matches!(c.source, ClipSource::Media { .. }) || !media_of(p, c)?.is_still() { return invalid("Select a photo on the timeline. For a video, hold one picture of it with Freeze frame first."); }
    if p.seq().tracks.iter().flat_map(|t| &t.clips).any(|x| x.camera.is_some() && x.start < c.end() && x.end() > c.start) { return invalid("There is already a 3D camera over this photo"); }
    Ok(())
}
/// How much larger both layers must be so that the camera never sees past their edges. Beyond this the edge is mirrored.
const MOST: f64 = 1.6;
/// These begin or end away from the picture on purpose.
fn stays(m: Move3d) -> bool { !matches!(m, Move3d::FlyIn | Move3d::FlyOut | Move3d::Turn | Move3d::Tumble) }
fn room(cam: &Clip, w: f64, h: f64, layers: &[(f64, f64)]) -> f64 {
    (0..cam.duration).flat_map(|f| layers.iter().map(move |(z, size)| space::reach(cam, f as f64, w, h, *z).map_or(MOST, |v| v / size))).fold(1.0, f64::max).min(MOST)
}
pub fn make(p: &Project, id: &str, movement: Move3d, amount: f64, x: &Ctx) -> Result<(Project, String)> {
    need(p, id)?;
    let c = clip(p, id)?.clone();
    let name = media_of(p, &c)?.name.rsplit_once('.').map(|v| v.0.to_string()).unwrap_or_else(|| c.name.clone());
    // The picture as it looks now, on its own.
    let mut only = c.clone();
    only.transition_in = None; only.transition_out = None; only.animation_in = None; only.animation_out = None; only.animation_combo = None; only.three_d = false;
    let mut t = Track::new(TrackKind::Video, "V"); t.clips = vec![only];
    let mut q = p.clone(); q.seq_mut().tracks = vec![t];
    let (pw, ph) = (p.settings.width, p.settings.height);
    let k = (3000.0 / pw.max(ph) as f64).clamp(1.0, 1.5);
    let (w, h) = ((pw as f64 * k) as u32 & !1, (ph as f64 * k) as u32 & !1);
    let shot = still(&q, c.start + c.duration / 2, w, h)?;
    x.progress(0.3);
    let (front, back) = x.heavy(|| layers(&shot, w as usize, h as usize))?;
    x.progress(0.7);
    let save = |kind: &str, d: &[u8]| -> Result<MediaAsset> { let f = crate::generated(&format!("{name} {kind}"), "png")?; std::fs::write(&f, keo_render::png(d, w, h)?)?; keo_project::asset(&f.to_string_lossy()) };
    let (person, scene) = (save("person", &front)?, save("background", &back)?);
    let mut q = p.clone();
    let at = p.seq().tracks.iter().position(|t| t.clips.iter().any(|v| v.id == id)).ok_or_else(|| KeoError::NotFound("That clip is no longer on the timeline".into()))?;
    let far = camera_distance(pw as f64, ph as f64);
    let mut over = 1;
    let mut sides = vec![];
    for (label, m, z) in [("Photo background", &scene, far * 0.16), ("Photo person", &person, 0.0)] {
        ops::apply(&q, &[EditCommand::AddMedia { asset: Box::new(m.clone()) }]).map(|v| q = v.0)?;
        let mut l = Clip::new(m.name.clone(), ClipSource::Media { media_id: m.id.clone() }, c.start, c.duration);
        l.fit = Fit::Cover; l.three_d = true; l.mirror_edges = z > 0.0;
        l.transform.z = z.into(); l.transform.scale = ((far + z) / far).into();
        l.animation_in = c.animation_in.clone(); l.animation_out = c.animation_out.clone(); l.animation_combo = c.animation_combo.clone();
        sides.push((l.id.clone(), z, (far + z) / far));
        let mut t = Track::new(TrackKind::Video, label); t.clips = vec![l];
        q.seq_mut().tracks.insert(at + over, t); over += 1;
    }
    let mut cam = Clip::new("3D camera", ClipSource::Adjustment, c.start, c.duration);
    cam.camera = Some(Camera::default());
    let cam_id = cam.id.clone();
    let mut t = Track::new(TrackKind::Video, "3D camera"); t.clips = vec![cam];
    q.seq_mut().tracks.insert(at + over, t);
    for v in q.seq_mut().tracks[at].clips.iter_mut().filter(|v| v.id == id) { v.enabled = false; }
    let mut q = ops::apply(&q, &[EditCommand::Animate3d { clip_id: cam_id.clone(), movement, amount: amount.clamp(0.02, 1.0), easing: keo_keyframes::Easing::EaseInOut, from: None, length: None }])?.0;
    // Both grow together, so the person stays where they stand in the picture.
    let more = room(clip(&q, &cam_id)?, pw as f64, ph as f64, &sides.iter().map(|s| (s.1, s.2)).collect::<Vec<_>>());
    if more > 1.0 && stays(movement) { for l in q.seq_mut().tracks.iter_mut().flat_map(|t| &mut t.clips) { if let Some(s) = sides.iter().find(|s| s.0 == l.id) { l.transform.scale = (s.2 * more * 1.002).into(); } } }
    Ok((q, "Made a 3D photo. The original clip is still there, switched off.".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_camera_never_sees_past_the_photo() {
        use Move3d::*;
        for (w, h) in [(1920u32, 1080u32), (1080, 1920)] { for m in [OrbitLeft, OrbitRight, PushIn, PullOut, TruckLeft, TruckRight, CraneUp, CraneDown, Roll, FlyIn, FlyOut, Vertigo, Handheld, Swing, Turn, Tumble, Float, ArcReveal, LiftUp, LowerDown, GlideLeft, GlideRight, CraneReveal, SpiralIn, SpiralOut, Overhead, GroundRise, FocusPull, FocusAway, Suspense, VertigoOut, WhipTurn, Pendulum, Drone, Walk, Quake, FlyThrough, DutchPush] {
            let mut p = Project::new("x", ProjectSettings::default()); p.settings.width = w; p.settings.height = h;
            let mut cam = Clip::new("3D camera", ClipSource::Adjustment, 0, 120); cam.camera = Some(Camera::default()); let id = cam.id.clone();
            let mut t = Track::new(TrackKind::Video, "V"); t.clips = vec![cam]; p.seq_mut().tracks.push(t);
            let q = ops::apply(&p, &[EditCommand::Animate3d { clip_id: id.clone(), movement: m, amount: 0.15, easing: keo_keyframes::Easing::EaseInOut, from: None, length: None }]).unwrap().0;
            let far = camera_distance(w as f64, h as f64); let b = far * 0.16;
            let r = room(clip(&q, &id).unwrap(), w as f64, h as f64, &[(b, (far + b) / far), (0.0, 1.0)]);
            println!("{w}x{h} {m:?} {r:.3}");
            assert!(r < MOST || !stays(m) || (m == Overhead && w > h), "{m:?} needs more room");
        } }
    }
    #[test]
    fn holes_take_the_colours_around_them() {
        let (w, h) = (160, 90);
        // Green left, blue right, and a red person in the middle.
        let rgba: Vec<u8> = (0..w * h).flat_map(|i| { let x = i % w; if (60..100).contains(&x) { [255, 0, 0, 255] } else if x < 80 { [0, 200, 0, 255] } else { [0, 0, 200, 255] } }).collect();
        let hole: Vec<f32> = grow(&(0..w * h).map(|i| if (60..100).contains(&(i % w)) { 1.0 } else { 0.0 }).collect::<Vec<_>>(), w, h, 3);
        let o = fill(&rgba, &hole, w, h);
        let at = |x: usize| { let i = (45 * w + x) * 4; [o[i], o[i + 1], o[i + 2], o[i + 3]] };
        assert_eq!((at(10), at(150)), ([0, 200, 0, 255], [0, 0, 200, 255]));
        for x in 57..103 { let c = at(x); assert!(c[0] < 6 && c[3] == 255 && c[1] as u32 + c[2] as u32 > 150, "{x} {c:?}"); }
        assert!(at(62)[1] > at(62)[2] && at(98)[2] > at(98)[1]);
    }
    #[test]
    fn growing_reaches_just_as_far_as_asked() {
        let mut m = vec![0.0; 21 * 21]; m[10 * 21 + 10] = 1.0;
        let g = grow(&m, 21, 21, 4);
        for y in 0..21i32 { for x in 0..21i32 { assert_eq!(g[(y * 21 + x) as usize] > 0.5, (x - 10).abs() <= 4 && (y - 10).abs() <= 4, "{x} {y}"); } }
    }
}
