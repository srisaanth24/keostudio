//! Cached thumbnails, timeline filmstrips and proxy files.
use crate::{decode::Source, ffmpeg, run};
use keo_core::{cache_dir, KeoError, Result};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

fn finish(tmp: PathBuf, out: PathBuf) -> Result<PathBuf> { std::fs::rename(&tmp, &out)?; Ok(out) }

/// Longest side of thumbnails in pixels.
static SIDE: AtomicU32 = AtomicU32::new(320);
pub fn set_quality(side: u32) { SIDE.store(side.clamp(160, 960), Relaxed); }
/// JPEG poster frame.
pub fn thumb(s: &Source, secs: f64) -> Result<PathBuf> { thumb_at(s, secs, SIDE.load(Relaxed)) }
pub fn thumb_at(s: &Source, secs: f64, side: u32) -> Result<PathBuf> {
    let size = if side == 320 { String::new() } else { format!("_{side}") };
    let out = cache_dir("thumbs").join(format!("{}_{}{size}.jpg", s.key(), (secs * 100.0) as i64));
    if out.exists() { return Ok(out); }
    let tmp = out.with_extension(format!("{:?}.tmp.jpg", std::thread::current().id()).replace(['(', ')'], ""));
    let mut c = ffmpeg();
    if s.fps > 0.0 && secs > 0.0 && s.seq.is_none() { c.args(["-ss", &format!("{secs:.3}")]); }
    s.open(&mut c, ((secs * s.fps) as i64).clamp(0, s.last_frame()) as u32);
    run(c.args(["-map", "0:v:0", "-frames:v", "1", "-vf", &format!("scale={side}:{side}:force_original_aspect_ratio=decrease:force_divisible_by=2,format=yuvj420p"), "-q:v", "4", "-y"]).arg(&tmp))?;
    if !tmp.exists() { return Err(KeoError::Media("There is no picture at that time".into())); }
    finish(tmp, out)
}

pub struct Strip { pub path: PathBuf, pub count: u32, pub interval: f64, pub tile_w: u32, pub tile_h: u32 }
/// One wide JPEG holding evenly spaced frames, drawn inside timeline clips.
pub fn strip(s: &Source) -> Result<Strip> {
    let tile_h = 54u32;
    let tile_w = (((s.width.max(1) as f64 / s.height.max(1) as f64) * tile_h as f64 / 2.0).round() as u32 * 2).clamp(24, 160);
    let count = if s.fps <= 0.0 { 1 } else { (s.duration.ceil() as u32).clamp(1, 120) };
    let interval = if s.fps <= 0.0 { 1.0 } else { (s.duration / count as f64).max(0.04) };
    let out = cache_dir("strips").join(format!("{}.jpg", s.key()));
    if !out.exists() {
        let tmp = out.with_extension("tmp.jpg");
        let mut c = ffmpeg();
        // Long files only need key frames for an overview.
        if s.duration > 90.0 { c.args(["-skip_frame", "nokey"]); }
        s.open(&mut c, 0);
        c.args(["-map", "0:v:0", "-frames:v", "1"]);
        let f = if s.fps <= 0.0 { format!("scale={tile_w}:{tile_h},format=yuvj420p") } else { format!("fps=1/{interval:.5}:round=up,scale={tile_w}:{tile_h},tile={count}x1,format=yuvj420p") };
        run(c.args(["-vf", &f, "-q:v", "5", "-y"]).arg(&tmp))?;
        std::fs::rename(&tmp, &out)?;
    }
    Ok(Strip { path: out, count, interval, tile_w, tile_h })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProxyOptions { /// Longest side in pixels.
    pub side: u32, /// mjpeg, prores or h264
    pub codec: String, pub folder: Option<PathBuf> }
impl Default for ProxyOptions { fn default() -> Self { Self { side: 960, codec: "mjpeg".into(), folder: None } } }
impl ProxyOptions {
    pub fn file(&self, s: &Source) -> PathBuf {
        let d = self.folder.clone().filter(|d| d.is_dir()).unwrap_or_else(|| cache_dir("proxies"));
        d.join(if self.side == 960 && self.codec == "mjpeg" { format!("{}.mov", s.key()) } else { format!("{}_{}_{}.mov", s.key(), self.side, self.codec) })
    }
}
/// Whether a file name is one made by [`proxy`], so nothing else can ever be deleted as a proxy.
pub fn is_proxy_name(p: &Path) -> bool { p.extension().is_some_and(|e| e == "mov") && p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.len() >= 16 && s.as_bytes()[..16].iter().all(|b| b.is_ascii_hexdigit()) && (s.len() == 16 || matches!(s.as_bytes()[16], b'_' | b's'))) }

/// Edit-friendly small copy where every frame is a key frame. The original is still used for export.
pub fn proxy(s: &Source, o: &ProxyOptions, progress: &dyn Fn(f64) -> bool) -> Result<PathBuf> {
    let out = o.file(s);
    if out.exists() { return Ok(out); }
    let tmp = out.with_extension("tmp.mov");
    // Scaling on the GPU is about twice as fast; software handles whatever it cannot.
    let done = cfg!(target_os = "macos") && s.seq.is_none() && make_proxy(s, o, &tmp, true, progress)? || make_proxy(s, o, &tmp, false, progress)?;
    if !done { return Err(KeoError::Media("Proxy could not be created".into())); }
    finish(tmp, out)
}
fn make_proxy(s: &Source, o: &ProxyOptions, tmp: &Path, gpu: bool, progress: &dyn Fn(f64) -> bool) -> Result<bool> {
    let mut c = crate::ffmpeg_calm();
    if !gpu { let n = keo_core::machine::pick("2", "4", "0"); c.args(["-threads", n]); }
    if gpu { c.args(["-hwaccel", "videotoolbox", "-hwaccel_output_format", "videotoolbox_vld"]); } else if cfg!(target_os = "macos") { c.args(["-hwaccel", "videotoolbox"]); }
    let mut f = if s.fps > 61.0 { "fps=60,".to_string() } else { String::new() };
    let n = o.side;
    let (pix, enc): (&str, Vec<String>) = match o.codec.as_str() {
        "prores" => ("yuv422p10le", ["-c:v", "prores_ks", "-profile:v", "0", "-vendor", "apl0"].map(String::from).to_vec()),
        "h264" => {
            let e = ["h264_videotoolbox", "h264_nvenc", "h264_amf", "h264_qsv", "h264_mf", "libopenh264"].into_iter().find(|e| crate::encoder_works(e)).ok_or_else(|| KeoError::Media("This computer has no H.264 encoder. Choose Motion JPEG for proxies.".into()))?;
            let mut v = vec!["-c:v".into(), e.to_string(), "-g".into(), "1".into(), "-b:v".into(), format!("{}k", 14_000 * n / 960)];
            if e.ends_with("videotoolbox") { v.extend(["-allow_sw".into(), "1".into()]); }
            ("yuv420p", v)
        }
        _ => ("yuvj420p", ["-c:v", "mjpeg", "-q:v", "4", "-threads", "3"].map(String::from).to_vec()),
    };
    f += &if gpu { format!("scale_vt=w='trunc(iw*min(1,{n}/max(iw,ih))/2)*2':h='trunc(ih*min(1,{n}/max(iw,ih))/2)*2',hwdownload,format=nv12|p010le,format={pix}") } else { format!("scale=w='min(iw,{n})':h='min(ih,{n})':force_original_aspect_ratio=decrease:force_divisible_by=2,format={pix}") };
    s.open(&mut c, 0);
    let mut child = c.args(["-map", "0:v:0", "-an", "-vf", &f]).args(enc).args(["-progress", "pipe:1", "-stats_period", "0.25", "-y"]).arg(tmp)
        .stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    for l in BufReader::new(child.stdout.take().unwrap()).lines().map_while(|l| l.ok()) {
        if let Some(us) = l.strip_prefix("out_time_us=").and_then(|v| v.parse::<f64>().ok()) {
            // `progress` waits while the queue is paused, so the encoder is held as well.
            let hold = crate::Hold::new(&child);
            let go = progress((us / 1e6 / s.duration.max(0.01)).clamp(0.0, 1.0));
            drop(hold);
            if !go { let _ = child.kill(); let _ = child.wait(); let _ = std::fs::remove_file(tmp); return Err(KeoError::Cancelled); }
        }
    }
    let ok = child.wait()?.success();
    if !ok { let _ = std::fs::remove_file(tmp); }
    Ok(ok)
}
