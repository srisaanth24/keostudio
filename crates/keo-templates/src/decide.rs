//! Local planner: matches analysed footage to a template without any AI service.
use crate::*;
use keo_media::analysis::Analysis;
use keo_timeline::MediaAsset;

pub struct Footage { pub asset: MediaAsset, pub analysis: Option<Analysis>, /// Spoken parts in seconds.
    pub speech: Vec<(f64, f64)> }
#[derive(Default)]
pub struct Request { /// Wanted length; zero uses the template's.
    pub seconds: f64, pub texts: BTreeMap<String, String>, /// Beat times in seconds.
    pub beats: Vec<f64> }
struct Cand { media: usize, start: f64, end: f64, motion: f64, bright: f64, faces: bool, sharp: f64, peak: f64, still: bool }

pub(crate) fn mean_rate(s: &Section) -> f64 {
    if s.speed_ramp.len() < 2 { return s.speed_ramp.first().map(|p| p.speed).unwrap_or(s.speed); }
    let r = &s.speed_ramp;
    let (a, b) = (r[0], r[r.len() - 1]);
    // Points sit along the clip and ease symmetrically, so each stretch averages its two ends.
    a.position * a.speed + (1.0 - b.position) * b.speed + r.windows(2).map(|w| (w[1].position - w[0].position) * (w[0].speed + w[1].speed) / 2.0).sum::<f64>()
}

pub fn decide(t: &Template, footage: &[Footage], r: &Request) -> Result<Decisions> {
    let vis: Vec<&Footage> = footage.iter().filter(|f| f.asset.is_visual() && !f.asset.offline).collect();
    if vis.is_empty() { return invalid("Import at least one video or photo first"); }
    let texts = t.slots.iter().map(|s| (s.id.clone(), r.texts.get(&s.id).cloned().unwrap_or(s.default.clone()))).collect();
    let shots = if t.placement.mode == Mode::Full && vis.iter().any(|f| !f.asset.is_still()) { full(t, &vis, r) } else { highlights(t, &vis, r) };
    if shots.is_empty() { return invalid("The footage is too short for this template"); }
    let media: std::collections::HashSet<_> = shots.iter().map(|s| &s.media_id).collect();
    let notes = format!("{} shots from {} of {} files.", shots.len(), media.len(), vis.len());
    Ok(Decisions { texts, shots, notes })
}
fn full(t: &Template, vis: &[&Footage], r: &Request) -> Vec<Shot> {
    let mut parts: Vec<(&str, f64, f64)> = vec![];
    for f in vis {
        if f.asset.is_still() { parts.push((&f.asset.id, 0.0, 5.0)); continue; }
        if t.placement.remove_silence && !f.speech.is_empty() { parts.extend(f.speech.iter().filter(|x| x.1 - x.0 > 0.25).map(|x| (f.asset.id.as_str(), x.0, x.1 - x.0))); }
        else { parts.push((&f.asset.id, 0.0, f.asset.duration)); }
    }
    if r.seconds > 0.0 { let mut left = r.seconds; parts.retain_mut(|p| { p.2 = p.2.min(left); left -= p.2; p.2 > 0.2 }); }
    let total: f64 = parts.iter().map(|p| p.2).sum();
    let shares: f64 = t.sections.iter().map(|s| s.share).sum();
    let mut at = 0.0;
    parts.iter().map(|p| {
        let mut x = at / total.max(1e-6) * shares;
        at += p.2;
        let s = t.sections.iter().find(|s| { x -= s.share; x < 0.0 }).unwrap_or(t.sections.last().unwrap());
        Shot { section: s.id.clone(), media_id: p.0.into(), start: p.1, seconds: p.2, transition: None, camera: None }
    }).collect()
}
fn highlights(t: &Template, vis: &[&Footage], r: &Request) -> Vec<Shot> {
    let mut c: Vec<Cand> = vec![];
    for (i, f) in vis.iter().enumerate() {
        if f.asset.is_still() { c.push(Cand { media: i, start: 0.0, end: 1e9, motion: 0.1, bright: 0.5, faces: false, sharp: 0.5, peak: 0.0, still: true }); continue; }
        match f.analysis.as_ref().filter(|a| !a.shots.is_empty()) {
            Some(a) => c.extend(a.shots.iter().map(|s| Cand { media: i, start: s.start, end: s.end, motion: s.motion, bright: s.brightness, faces: s.faces > 0, sharp: s.sharpness, peak: s.peak, still: false })),
            None => c.push(Cand { media: i, start: 0.0, end: f.asset.duration, motion: 0.4, bright: 0.5, faces: false, sharp: 0.5, peak: f.asset.duration / 2.0, still: false }),
        }
    }
    let stills = c.iter().filter(|c| c.still).count() as f64;
    let have: f64 = c.iter().filter(|c| !c.still).map(|c| c.end - c.start).sum::<f64>() + stills * 6.0;
    let want = if r.seconds > 0.0 { r.seconds } else { t.seconds };
    // Fast styles need more source than they show; slow ones less.
    let total = want.min((have * 1.15).max(want.min(4.0)));
    let shares: f64 = t.sections.iter().map(|s| s.share).sum();
    // Short edits keep every section, with quicker shots.
    let least: f64 = t.sections.iter().map(|s| s.shot[0]).sum();
    let quick = (total / least).min(1.0);
    let sizes: Vec<f64> = t.sections.iter().map(|s| (s.share / shares * total).max(s.shot[0] * quick)).collect();
    let fit = total / sizes.iter().sum::<f64>();
    let mut used: Vec<Vec<(f64, f64)>> = vec![vec![]; vis.len()];
    let mut rng = keo_core::hash64(&format!("{}{}", t.id, vis.len())) | 1;
    let mut rnd = || { rng ^= rng << 13; rng ^= rng >> 7; rng ^= rng << 17; (rng % 10007) as f64 / 10007.0 };
    let (mut out, mut at, mut last) = (vec![], 0.0f64, usize::MAX);
    let mut edge = 0.0;
    for (s, size) in t.sections.iter().zip(sizes) {
        edge += size * fit;
        let (shortest, longest) = (s.shot[0] * quick, s.shot[1] * quick);
        let mut first = true;
        let rate = mean_rate(s);
        while at < edge - shortest * 0.4 || (first && at < edge - 0.3) {
            first = false;
            let mut end = at + shortest + rnd() * (longest - shortest);
            if edge - end < shortest * 0.6 { end = edge; }
            if t.placement.sync_to_beat { if let Some(b) = r.beats.iter().copied().filter(|b| *b > at + shortest.min(0.6) * 0.6).min_by(|a, b| (a - end).abs().total_cmp(&(b - end).abs())).filter(|b| (b - end).abs() < 1.2) { end = b; } }
            let len = (end - at).max(0.2);
            let need = len * rate;
            let story = at / total;
            let best = c.iter().filter_map(|k| {
                let span = k.end - k.start;
                if !k.still && span < need * 0.55 { return None; }
                let take = if k.still { len } else { need.min(span) };
                let mut spots = vec![(k.peak - take * 0.5).clamp(k.start, (k.end - take).max(k.start)), k.start, (k.end - take).max(k.start)];
                if !k.still { let n = (span / take).floor().min(40.0) as usize; spots.extend((0..n).map(|i| k.start + i as f64 * take).filter(|x| x + take <= k.end + 1e-6)); }
                let fit = match s.pick { Pick::Any => 0.3, Pick::Calm => 1.0 - k.motion, Pick::Active => k.motion, Pick::Bright => k.bright, Pick::Dark => 1.0 - k.bright, Pick::Faces => k.faces as i32 as f64 };
                spots.into_iter().map(|p| {
                    let over: f64 = if k.still { used[k.media].len() as f64 * 0.7 } else { used[k.media].iter().map(|u| (u.1.min(p + take) - u.0.max(p)).max(0.0)).sum::<f64>() / take };
                    let place = if vis.len() < 2 { p / vis[0].asset.duration.max(1e-6) } else { k.media as f64 / (vis.len() - 1) as f64 };
                    let order = if t.placement.order == Order::Story { (place - story).abs() * 1.1 } else { 0.0 };
                    let near = if k.still { 0.0 } else { (k.peak - (p + take / 2.0)).abs().min(5.0) * 0.02 };
                    let v = fit * 0.9 + k.sharp * 0.25 - over * 2.6 - order - near - if k.media == last { 0.45 } else { 0.0 } - if take < need * 0.98 { 0.4 } else { 0.0 };
                    (v, k, p, take)
                }).max_by(|a, b| a.0.total_cmp(&b.0))
            }).max_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, k, p, take)) = best else { return out };
            let len = if k.still { len } else { take / rate };
            used[k.media].push(if k.still { (0.0, 0.0) } else { (p, (p + take).min(k.end)) });
            last = k.media;
            out.push(Shot { section: s.id.clone(), media_id: vis[k.media].asset.id.clone(), start: if k.still { 0.0 } else { p }, seconds: len, transition: None, camera: None });
            at += len;
            if out.len() > 4000 { return out; }
        }
    }
    out
}
