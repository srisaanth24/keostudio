//! The 3D camera: where a point of a layer lands on the canvas, and the way back for the shader.
use keo_timeline::{camera_distance, Clip};

pub type M3 = [[f64; 3]; 3];
fn mul(a: &M3, b: &M3) -> M3 { let mut o = [[0.0; 3]; 3]; for (i, r) in o.iter_mut().enumerate() { for (j, v) in r.iter_mut().enumerate() { *v = (0..3).map(|k| a[i][k] * b[k][j]).sum(); } } o }
fn turned(a: &M3) -> M3 { let mut o = *a; for (i, r) in o.iter_mut().enumerate() { for (j, v) in r.iter_mut().enumerate() { *v = a[j][i]; } } o }
/// Roll, then tilt, then turn, in degrees.
fn rotation(x: f64, y: f64, z: f64) -> M3 {
    let ((sx, cx), (sy, cy), (sz, cz)) = (x.to_radians().sin_cos(), y.to_radians().sin_cos(), z.to_radians().sin_cos());
    mul(&mul(&[[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]], &[[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]]), &[[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]])
}
fn inverse(m: &M3) -> Option<M3> {
    let c = |a: usize, b: usize, x: usize, y: usize| m[a][x] * m[b][y] - m[a][y] * m[b][x];
    let d = m[0][0] * c(1, 2, 1, 2) - m[0][1] * c(1, 2, 0, 2) + m[0][2] * c(1, 2, 0, 1);
    if d.abs() < 1e-9 { return None; }
    Some([[c(1, 2, 1, 2) / d, -c(0, 2, 1, 2) / d, c(0, 1, 1, 2) / d], [-c(1, 2, 0, 2) / d, c(0, 2, 0, 2) / d, -c(0, 1, 0, 2) / d], [c(1, 2, 0, 1) / d, -c(0, 2, 0, 1) / d, c(0, 1, 0, 1) / d]])
}
/// The camera at one moment, in canvas pixels.
#[derive(Clone, Copy)]
pub struct View { eye: [f64; 3], turn: M3, lens: f64, /// Distance of the sharp plane from the camera.
    sharp: f64, blur: f64 }
impl View {
    /// `k` is canvas pixels for one project pixel. Without a camera the layer is seen from the usual place.
    pub fn new(cam: Option<(&Clip, f64)>, w: f64, h: f64, k: f64) -> Self {
        let far = camera_distance(w, h);
        let Some((c, f)) = cam else { return Self { eye: [0.0, 0.0, -far], turn: rotation(0.0, 0.0, 0.0), lens: far, sharp: far, blur: 0.0 } };
        let (t, q) = (&c.transform, c.camera.clone().unwrap_or_default());
        let turn = rotation(-t.rotation_x.at(f), t.rotation_y.at(f), t.rotation.at(f));
        let back = (far - t.z.at(f) * k).max(1.0);
        let at = [t.x.at(f) * k, t.y.at(f) * k, 0.0];
        Self { eye: std::array::from_fn(|i| at[i] - turn[i][2] * back), turn, lens: far * q.lens.at(f).clamp(8.0, 400.0) / 50.0, sharp: back + q.focus.at(f) * k, blur: q.blur.at(f).clamp(0.0, 100.0) }
    }
    /// From canvas pixels to picture pixels for a layer, or nothing when it is seen from its edge.
    /// `p`: x, y, sx, sy, roll in radians, opacity, anchor x and y; then z, tilt and turn in degrees.
    pub fn back(&self, p: &[f32; 8], z: f64, tilt: f64, turn: f64) -> Option<M3> {
        let r = rotation(tilt, turn, (p[4] as f64).to_degrees());
        let (sx, sy) = (p[2].abs().max(1e-4) as f64, p[3].abs().max(1e-4) as f64);
        let at = [p[0] as f64 - self.eye[0], p[1] as f64 - self.eye[1], z - self.eye[2]];
        let plane = [[r[0][0] * sx, r[0][1] * sy, at[0]], [r[1][0] * sx, r[1][1] * sy, at[1]], [r[2][0] * sx, r[2][1] * sy, at[2]]];
        let mut m = mul(&turned(&self.turn), &plane);
        for v in m[0].iter_mut() { *v *= self.lens; } for v in m[1].iter_mut() { *v *= self.lens; }
        let i = inverse(&m)?;
        // The anchor is moved back in, because the shader measures from the middle of the picture.
        let (ax, ay) = (p[6] as f64, p[7] as f64);
        Some([std::array::from_fn(|j| i[0][j] + ax * i[2][j]), std::array::from_fn(|j| i[1][j] + ay * i[2][j]), i[2]])
    }
    /// How soft a layer at this place is, in canvas pixels.
    pub fn softness(&self, x: f64, y: f64, z: f64, unit: f64) -> f64 {
        if self.blur <= 0.0 { return 0.0; }
        let d: f64 = (0..3).map(|i| self.turn[i][2] * ([x, y, z][i] - self.eye[i])).sum();
        if d <= 1.0 { return 0.0; }
        ((d - self.sharp).abs() / d * self.blur * 1.2 * unit).min(70.0 * unit)
    }
}
/// How large a flat layer at depth `z` has to be to fill a `w` x `h` picture for this camera at frame `f` of its clip. 1 is as large as the picture.
/// Nothing when the camera looks past the layer altogether.
pub fn reach(cam: &Clip, f: f64, w: f64, h: f64, z: f64) -> Option<f64> {
    let v = View::new(Some((cam, f)), w, h, 1.0);
    let mut most = 0.0f64;
    for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
        let q = [x * w / v.lens, y * h / v.lens, 1.0];
        let d: [f64; 3] = std::array::from_fn(|i| (0..3).map(|j| v.turn[i][j] * q[j]).sum());
        let t = (z - v.eye[2]) / d[2];
        if !t.is_finite() || t <= 0.0 { return None; }
        most = most.max((v.eye[0] + t * d[0]).abs() / (w * 0.5)).max((v.eye[1] + t * d[1]).abs() / (h * 0.5));
    }
    Some(most)
}
/// A layer that needs the 3D pass.
pub fn deep(c: &Clip) -> bool { let t = &c.transform; [&t.z, &t.rotation_x, &t.rotation_y].iter().any(|p| p.animated() || p.value != 0.0) }
