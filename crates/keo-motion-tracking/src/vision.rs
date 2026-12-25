//! Finding people, faces and things in a picture, always on this computer.
//! Macs use Apple's Vision framework. Other computers use the small networks in `keo-local-ai`, which cannot name objects.
use keo_core::Result;

/// Centre and size, normalised 0..1 with the origin at the top left.
#[derive(Debug, Clone, Copy)]
pub struct Face { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }
/// What Apple's built-in models recognise in one picture.
#[derive(Debug, Clone, Default)]
pub struct Seen { /// Name and confidence, most certain first.
    pub labels: Vec<(String, f32)>, pub faces: Vec<Face>, pub people: Vec<Face>, pub animals: Vec<(String, Face)> }
pub struct Matte { pub w: u32, pub h: u32, pub data: Vec<u8> }

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;
    use keo_core::KeoError;
    use keo_local_ai::people;
    pub fn available() -> bool { people::available() }
    pub fn names_objects() -> bool { false }
    pub fn faces(rgba: &[u8], w: u32, h: u32) -> Result<Vec<Face>> { Ok(people::faces(rgba, w, h)?.into_iter().map(|f| Face { x: f.x, y: f.y, w: f.w, h: f.h }).collect()) }
    pub fn recognise(_: &[u8], _: u32, _: u32) -> Result<Seen> { Err(KeoError::Invalid("Recognising objects needs macOS".into())) }
    pub fn person_matte(rgba: &[u8], w: u32, h: u32, best: bool) -> Result<Matte> { let m = people::matte(rgba, w, h, best && fine())?; Ok(Matte { w: m.w, h: m.h, data: m.data }) }
    /// The detailed cut-out takes several times longer, so computers with few cores keep the quick one.
    fn fine() -> bool { std::thread::available_parallelism().is_ok_and(|n| n.get() >= 6) }
}
#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use keo_core::KeoError;
    use objc2::{rc::{autoreleasepool, Retained}, runtime::AnyObject, AnyThread};
    use objc2_core_foundation::CFRetained;
    use objc2_core_video::*;
    use objc2_foundation::{NSArray, NSDictionary};
    use objc2_vision::*;
    use std::ptr::NonNull;

    pub fn available() -> bool { true }
    pub fn names_objects() -> bool { true }
    fn err(m: impl std::fmt::Display) -> KeoError { KeoError::Render(format!("Vision: {m}")) }

    fn buffer(rgba: &[u8], w: u32, h: u32) -> Result<CFRetained<CVPixelBuffer>> {
        if rgba.len() < (w * h * 4) as usize { return Err(err("short image")); }
        // SAFETY: the buffer is created here, locked while its rows are written within bounds, then unlocked.
        unsafe {
            let mut p: *mut CVPixelBuffer = std::ptr::null_mut();
            let r = CVPixelBufferCreate(None, w as usize, h as usize, kCVPixelFormatType_32BGRA, None, NonNull::from(&mut p));
            let b = NonNull::new(p).filter(|_| r == 0).map(|p| CFRetained::from_raw(p)).ok_or_else(|| err(format!("buffer {r}")))?;
            CVPixelBufferLockBaseAddress(&b, CVPixelBufferLockFlags(0));
            let base = CVPixelBufferGetBaseAddress(&b) as *mut u8;
            let stride = CVPixelBufferGetBytesPerRow(&b);
            for y in 0..h as usize {
                let row = std::slice::from_raw_parts_mut(base.add(y * stride), w as usize * 4);
                for (o, i) in row.chunks_exact_mut(4).zip(rgba[y * w as usize * 4..].chunks_exact(4)) { o.copy_from_slice(&[i[2], i[1], i[0], 255]); }
            }
            CVPixelBufferUnlockBaseAddress(&b, CVPixelBufferLockFlags(0));
            Ok(b)
        }
    }
    fn perform(b: &CVPixelBuffer, r: Retained<VNRequest>) -> Result<()> { perform_all(b, &[r]) }
    fn perform_all(b: &CVPixelBuffer, r: &[Retained<VNRequest>]) -> Result<()> {
        // SAFETY: plain Vision calls with objects owned by this function.
        unsafe {
            let opts = NSDictionary::<VNImageOption, AnyObject>::new();
            let h = VNImageRequestHandler::initWithCVPixelBuffer_options(VNImageRequestHandler::alloc(), b, &opts);
            h.performRequests_error(&NSArray::from_retained_slice(r)).map_err(|e| err(e.localizedDescription()))
        }
    }
    pub fn faces(rgba: &[u8], w: u32, h: u32) -> Result<Vec<Face>> {
        autoreleasepool(|_| {
            let b = buffer(rgba, w, h)?;
            // SAFETY: see `perform`.
            let req = unsafe { VNDetectFaceRectanglesRequest::init(VNDetectFaceRectanglesRequest::alloc()) };
            perform(&b, Retained::into_super(Retained::into_super(req.clone())))?;
            Ok(unsafe { req.results() }.map(|r| r.iter().map(|o| { let q = unsafe { o.boundingBox() }; Face { x: q.origin.x + q.size.width / 2.0, y: 1.0 - q.origin.y - q.size.height / 2.0, w: q.size.width, h: q.size.height } }).collect()).unwrap_or_default())
        })
    }
    fn face(q: objc2_core_foundation::CGRect) -> Face { Face { x: q.origin.x + q.size.width / 2.0, y: 1.0 - q.origin.y - q.size.height / 2.0, w: q.size.width, h: q.size.height } }
    /// Objects and scenery, faces, people and pets in one pass.
    pub fn recognise(rgba: &[u8], w: u32, h: u32) -> Result<Seen> {
        autoreleasepool(|_| {
            let b = buffer(rgba, w, h)?;
            // SAFETY: see `perform`.
            unsafe {
                let kinds = VNClassifyImageRequest::init(VNClassifyImageRequest::alloc());
                let faces = VNDetectFaceRectanglesRequest::init(VNDetectFaceRectanglesRequest::alloc());
                let people = VNDetectHumanRectanglesRequest::init(VNDetectHumanRectanglesRequest::alloc());
                people.setUpperBodyOnly(false);
                let pets = VNRecognizeAnimalsRequest::init(VNRecognizeAnimalsRequest::alloc());
                let up = |r: Retained<VNImageBasedRequest>| -> Retained<VNRequest> { Retained::into_super(r) };
                perform_all(&b, &[up(Retained::into_super(kinds.clone())), up(Retained::into_super(faces.clone())), up(Retained::into_super(people.clone())), up(Retained::into_super(pets.clone()))])?;
                let mut out = Seen::default();
                for o in kinds.results().iter().flat_map(|r| r.iter()) {
                    // Apple's own cut-off for "right nine times out of ten".
                    if o.confidence() > 0.1 && o.hasMinimumRecall_forPrecision(0.01, 0.9) { out.labels.push((o.identifier().to_string(), o.confidence())); }
                }
                out.labels.sort_by(|a, b| b.1.total_cmp(&a.1));
                out.faces = faces.results().iter().flat_map(|r| r.iter()).map(|o| face(o.boundingBox())).collect();
                out.people = people.results().iter().flat_map(|r| r.iter()).filter(|o| o.confidence() > 0.5).map(|o| face(o.boundingBox())).collect();
                out.animals = pets.results().iter().flat_map(|r| r.iter()).filter(|o| o.confidence() > 0.5).filter_map(|o| o.labels().firstObject().map(|l| (l.identifier().to_string().to_lowercase(), face(o.boundingBox())))).collect();
                Ok(out)
            }
        })
    }
    pub fn person_matte(rgba: &[u8], w: u32, h: u32, best: bool) -> Result<Matte> {
        autoreleasepool(|_| {
            let b = buffer(rgba, w, h)?;
            // SAFETY: see `perform`; the result buffer is locked while it is copied out.
            unsafe {
                let req = VNGeneratePersonSegmentationRequest::init(VNGeneratePersonSegmentationRequest::alloc());
                req.setQualityLevel(if best { VNGeneratePersonSegmentationRequestQualityLevel::Accurate } else { VNGeneratePersonSegmentationRequestQualityLevel::Balanced });
                req.setOutputPixelFormat(kCVPixelFormatType_OneComponent8);
                perform(&b, Retained::into_super(Retained::into_super(Retained::into_super(req.clone()))))?;
                let Some(o) = req.results().and_then(|r| r.firstObject()) else { return Ok(Matte { w: 1, h: 1, data: vec![0] }) };
                let m = o.pixelBuffer();
                CVPixelBufferLockBaseAddress(&m, CVPixelBufferLockFlags::ReadOnly);
                let (mw, mh, st) = (CVPixelBufferGetWidth(&m), CVPixelBufferGetHeight(&m), CVPixelBufferGetBytesPerRow(&m));
                let p = CVPixelBufferGetBaseAddress(&m) as *const u8;
                let mut data = Vec::with_capacity(mw * mh);
                for y in 0..mh { data.extend_from_slice(std::slice::from_raw_parts(p.add(y * st), mw)); }
                CVPixelBufferUnlockBaseAddress(&m, CVPixelBufferLockFlags::ReadOnly);
                Ok(Matte { w: mw as u32, h: mh as u32, data })
            }
        })
    }
}
pub use imp::*;

/// Boxes around each separate person in a soft mask, largest first.
pub fn blobs(m: &Matte) -> Vec<Face> {
    const N: usize = 72;
    let (w, h) = (m.w as usize, m.h as usize);
    if w == 0 || h == 0 || m.data.len() < w * h { return vec![]; }
    let mut on = [[false; N]; N];
    for (y, row) in on.iter_mut().enumerate() { for (x, v) in row.iter_mut().enumerate() { *v = m.data[(y * h / N + h / N / 2).min(h - 1) * w + (x * w / N + w / N / 2).min(w - 1)] > 128; } }
    let mut out = vec![];
    for y in 0..N { for x in 0..N {
        if !on[y][x] { continue; }
        on[y][x] = false;
        let (mut todo, mut n, mut b) = (vec![(x, y)], 0usize, (x, y, x, y));
        while let Some((i, j)) = todo.pop() {
            n += 1;
            b = (b.0.min(i), b.1.min(j), b.2.max(i), b.3.max(j));
            for (p, q) in [(i.wrapping_sub(1), j), (i + 1, j), (i, j.wrapping_sub(1)), (i, j + 1)] { if p < N && q < N && on[q][p] { on[q][p] = false; todo.push((p, q)); } }
        }
        // Specks are noise.
        if n >= N * N / 250 { let k = N as f64; out.push((n, Face { x: (b.0 + b.2 + 1) as f64 / 2.0 / k, y: (b.1 + b.3 + 1) as f64 / 2.0 / k, w: (b.2 + 1 - b.0) as f64 / k, h: (b.3 + 1 - b.1) as f64 / k })); }
    } }
    out.sort_by_key(|x| std::cmp::Reverse(x.0));
    out.into_iter().map(|x| x.1).collect()
}
/// People in a picture, largest first.
pub fn people(rgba: &[u8], w: u32, h: u32) -> Result<Vec<Face>> { Ok(blobs(&person_matte(rgba, w, h, false)?)) }
