//! Animated parameters: keyframes with easing and Bézier interpolation.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Interpolation from one keyframe to the next.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    #[default]
    Linear,
    /// Keep the value until the next keyframe.
    Hold,
    EaseIn,
    EaseOut,
    EaseInOut,
    /// Lands and bounces a few times.
    Bounce,
    /// Springs past the value and settles.
    Elastic,
    /// CSS-style cubic Bézier control points [x1, y1, x2, y2]; x values must be 0..1.
    Bezier([f64; 4]),
}
impl Easing {
    pub fn apply(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            Easing::Hold => if t >= 1.0 { 1.0 } else { 0.0 },
            Easing::EaseIn => bezier([0.42, 0.0, 1.0, 1.0], t),
            Easing::EaseOut => bezier([0.0, 0.0, 0.58, 1.0], t),
            Easing::EaseInOut => bezier([0.42, 0.0, 0.58, 1.0], t),
            Easing::Bounce => bounce(t),
            Easing::Elastic => if t <= 0.0 || t >= 1.0 { t } else { 2f64.powf(-10.0 * t) * ((t * 10.0 - 0.75) * std::f64::consts::TAU / 3.0).sin() + 1.0 },
            Easing::Bezier(b) => bezier(b, t),
        }
    }
}
fn bounce(t: f64) -> f64 {
    const N: f64 = 7.5625;
    const D: f64 = 2.75;
    let (o, add) = if t < 1.0 / D { (0.0, 0.0) } else if t < 2.0 / D { (1.5, 0.75) } else if t < 2.5 / D { (2.25, 0.9375) } else { (2.625, 0.984375) };
    let u = t - o / D;
    N * u * u + add
}
fn bezier([x1, y1, x2, y2]: [f64; 4], x: f64) -> f64 {
    if x <= 0.0 { return 0.0; }
    if x >= 1.0 { return 1.0; }
    let (x1, x2) = (x1.clamp(0.0, 1.0), x2.clamp(0.0, 1.0));
    let c = |a: f64, b: f64, s: f64| { let u = 1.0 - s; 3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..40 {
        let m = (lo + hi) / 2.0;
        if c(x1, x2, m) < x { lo = m } else { hi = m }
    }
    c(y1, y2, (lo + hi) / 2.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Keyframe {
    /// Frame relative to the start of the clip.
    pub frame: i64,
    pub value: f64,
    #[serde(default)]
    pub easing: Easing,
}

/// A number that is either constant or animated.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Param {
    pub value: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keyframes: Vec<Keyframe>,
}
impl From<f64> for Param {
    fn from(value: f64) -> Self { Self { value, keyframes: vec![] } }
}
impl Param {
    pub fn animated(&self) -> bool { !self.keyframes.is_empty() }
    pub fn at(&self, frame: f64) -> f64 {
        let k = &self.keyframes;
        let (Some(first), Some(last)) = (k.first(), k.last()) else { return self.value };
        if frame <= first.frame as f64 { return first.value; }
        if frame >= last.frame as f64 { return last.value; }
        let i = k.partition_point(|x| x.frame as f64 <= frame) - 1;
        let (a, b) = (&k[i], &k[i + 1]);
        let t = (frame - a.frame as f64) / (b.frame - a.frame) as f64;
        a.value + (b.value - a.value) * a.easing.apply(t)
    }
    /// Add a keyframe, replacing one already on that frame.
    pub fn set_key(&mut self, key: Keyframe) {
        match self.keyframes.binary_search_by_key(&key.frame, |k| k.frame) {
            Ok(i) => self.keyframes[i] = key,
            Err(i) => self.keyframes.insert(i, key),
        }
    }
    pub fn remove_key(&mut self, frame: i64) -> bool {
        let n = self.keyframes.len();
        if n == 1 && self.keyframes[0].frame == frame { self.value = self.keyframes[0].value; }
        self.keyframes.retain(|k| k.frame != frame);
        n != self.keyframes.len()
    }
    pub fn set_keys(&mut self, mut keys: Vec<Keyframe>) {
        keys.sort_by_key(|k| k.frame);
        keys.dedup_by_key(|k| k.frame);
        if let Some(k) = keys.first() { self.value = k.value; }
        self.keyframes = keys;
    }
    /// Move all keyframes, used when the head of a clip is trimmed.
    pub fn shift(&mut self, by: i64) { for k in &mut self.keyframes { k.frame += by; } }
    /// Cut the animation in two at `at`; both sides evaluate exactly as before at the cut.
    pub fn split(&self, at: i64) -> (Param, Param) {
        if !self.animated() { return (self.clone(), self.clone()); }
        let v = self.at(at as f64);
        let mut l = Param { value: self.value, keyframes: self.keyframes.iter().filter(|k| k.frame < at).copied().collect() };
        let mut r = Param { value: v, keyframes: self.keyframes.iter().filter(|k| k.frame >= at).map(|k| Keyframe { frame: k.frame - at, ..*k }).collect() };
        let easing = l.keyframes.last().map(|k| k.easing).unwrap_or_default();
        if l.keyframes.is_empty() { l.value = v; }
        // An eased segment that is cut keeps its end values; the curve is approximated by sampling.
        if !r.keyframes.is_empty() && !l.keyframes.is_empty() && r.keyframes[0].frame != 0 {
            let a = l.keyframes.last().unwrap().frame;
            let b = at + r.keyframes[0].frame;
            if matches!(easing, Easing::Linear | Easing::Hold) {
                l.set_key(Keyframe { frame: at, value: if easing == Easing::Hold { l.keyframes.last().unwrap().value } else { v }, easing });
                r.set_key(Keyframe { frame: 0, value: v, easing });
            } else {
                let lk = l.keyframes.last_mut().unwrap();
                lk.easing = Easing::Linear;
                for i in 1..8 {
                    let f = a + (b - a) * i / 8;
                    let k = Keyframe { frame: f, value: self.at(f as f64), easing: Easing::Linear };
                    if f < at { l.set_key(k) } else if f > at { r.set_key(Keyframe { frame: f - at, ..k }) }
                }
                l.set_key(Keyframe { frame: at, value: v, easing: Easing::Linear });
                r.set_key(Keyframe { frame: 0, value: v, easing: Easing::Linear });
            }
        }
        (l, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p() -> Param {
        let mut p = Param::from(0.0);
        p.set_keys(vec![Keyframe { frame: 0, value: 1.0, easing: Easing::EaseInOut }, Keyframe { frame: 40, value: 3.0, easing: Easing::Linear }]);
        p
    }
    #[test]
    fn eases() {
        assert_eq!(p().at(-5.0), 1.0);
        assert_eq!(p().at(99.0), 3.0);
        assert!((p().at(20.0) - 2.0).abs() < 1e-6);
        assert!(p().at(5.0) < 1.25);
        assert!((Easing::Bezier([0.0, 0.0, 1.0, 1.0]).apply(0.3) - 0.3).abs() < 1e-6);
    }
    #[test]
    fn split_keeps_values() {
        let (l, r) = p().split(13);
        for f in 0..13 { assert!((l.at(f as f64) - p().at(f as f64)).abs() < 0.03); }
        for f in 13..41 { assert!((r.at((f - 13) as f64) - p().at(f as f64)).abs() < 0.03, "{f}"); }
    }
    #[test]
    fn keys_replace_and_remove() {
        let mut q = p();
        q.set_key(Keyframe { frame: 40, value: 9.0, easing: Easing::Linear });
        assert_eq!(q.keyframes.len(), 2);
        assert!(q.remove_key(40) && !q.remove_key(40));
    }
}
#[cfg(test)]
mod lively {
    use super::*;
    #[test]
    fn bounce_and_elastic_start_and_arrive() {
        for e in [Easing::Bounce, Easing::Elastic] {
            assert!(e.apply(0.0).abs() < 1e-3 && (e.apply(1.0) - 1.0).abs() < 1e-3, "{e:?}");
            assert!((0..=100).all(|i| (-0.5..=1.6).contains(&e.apply(i as f64 / 100.0))));
        }
    }
}
