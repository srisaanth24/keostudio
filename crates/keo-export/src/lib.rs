//! Render queue. Frames are drawn by the same compositor as the preview and piped to FFmpeg.
use keo_core::{invalid, new_id, now_ms, KeoError, Rational, Result};
use keo_media::{encoder_works, has_encoder};
use keo_render::Renderer;
use keo_timeline::Project;
use parking_lot::{Condvar, Mutex};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Codec { H264, H265, Av1, Prores, /// Moving picture without sound that loops.
    Gif, /// Only the sound.
    Sound }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Container { Mp4, Mov, Gif, M4a, Wav }
impl Container {
    pub fn ext(self) -> &'static str { match self { Self::Mp4 => "mp4", Self::Mov => "mov", Self::Gif => "gif", Self::M4a => "m4a", Self::Wav => "wav" } }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub path: String,
    pub container: Container,
    pub codec: Codec,
    /// Length of the shorter side in pixels.
    pub height: u32,
    pub fps: Option<Rational>,
    /// Video bitrate in kbit/s. Zero picks one from size and frame rate.
    pub bitrate: u32,
    pub hardware: bool,
    /// proxy, lt, standard, hq
    pub prores_profile: String,
    pub audio: bool,
    pub audio_bitrate: u32,
    /// Timeline frames, end not included.
    pub range: Option<(i64, i64)>,
}
impl Default for Options { fn default() -> Self { Self { path: String::new(), container: Container::Mp4, codec: Codec::H264, height: 1080, fps: None, bitrate: 0, hardware: true, prores_profile: "standard".into(), audio: true, audio_bitrate: 256, range: None } } }

#[derive(Debug, Clone, Serialize)]
pub struct Format { pub codec: Codec, pub name: &'static str, pub encoder: &'static str, pub hardware: bool, pub containers: Vec<Container>, pub max_side: u32 }
/// Encoders that exist on this computer, best first.
pub fn formats() -> Vec<Format> {
    let both = || vec![Container::Mp4, Container::Mov];
    let all: &[(Codec, &'static str, &'static str, bool, u32)] = &[
        (Codec::H264, "H.264", "h264_videotoolbox", true, 4096), (Codec::H264, "H.264", "h264_nvenc", true, 4096), (Codec::H264, "H.264", "h264_amf", true, 4096), (Codec::H264, "H.264", "h264_qsv", true, 4096), (Codec::H264, "H.264", "h264_mf", true, 4096), (Codec::H264, "H.264", "libopenh264", false, 4096),
        (Codec::H265, "H.265 (HEVC)", "hevc_videotoolbox", true, 8192), (Codec::H265, "H.265 (HEVC)", "hevc_nvenc", true, 8192), (Codec::H265, "H.265 (HEVC)", "hevc_amf", true, 8192), (Codec::H265, "H.265 (HEVC)", "hevc_qsv", true, 8192), (Codec::H265, "H.265 (HEVC)", "hevc_mf", true, 8192),
        (Codec::Av1, "AV1", "av1_nvenc", true, 8192), (Codec::Av1, "AV1", "av1_amf", true, 8192), (Codec::Av1, "AV1", "av1_qsv", true, 8192), (Codec::Av1, "AV1", "libsvtav1", false, 8192),
        (Codec::Prores, "Apple ProRes", "prores_videotoolbox", true, 8192), (Codec::Prores, "Apple ProRes", "prores_ks", false, 8192)];
    let more = [Format { codec: Codec::Gif, name: "GIF", encoder: "gif", hardware: false, containers: vec![Container::Gif], max_side: 1920 }, Format { codec: Codec::Sound, name: "Sound only", encoder: "aac", hardware: false, containers: vec![Container::M4a, Container::Wav], max_side: 8192 }];
    all.iter().filter(|x| encoder_works(x.2)).map(|x| Format { codec: x.0, name: x.1, encoder: x.2, hardware: x.3, containers: if x.0 == Codec::Prores { vec![Container::Mov] } else { both() }, max_side: x.4 }).chain(more).collect()
}
pub fn output_size(p: &Project, short: u32) -> (u32, u32) {
    let k = short as f64 / p.settings.width.min(p.settings.height) as f64;
    let e = |v: u32| ((v as f64 * k / 2.0).round() as u32 * 2).max(2);
    (e(p.settings.width), e(p.settings.height))
}
pub fn auto_bitrate(c: Codec, w: u32, h: u32, fps: f64) -> u32 {
    let bpp = match c { Codec::H264 => 0.16, Codec::H265 => 0.10, Codec::Av1 => 0.07, Codec::Prores => 2.3, Codec::Gif => 1.6, Codec::Sound => 0.0 };
    if c == Codec::Sound { return 0; }
    ((w as f64 * h as f64).powf(0.9) * 4.2 * fps * bpp / 1000.0).clamp(800.0, 400_000.0) as u32
}
/// Estimated file size in bytes.
pub fn estimate(p: &Project, seq: &str, o: &Options) -> u64 {
    let (w, h) = output_size(p, o.height);
    let fps = o.fps.unwrap_or(p.settings.fps);
    let (a, b) = o.range.unwrap_or((0, p.sequence(seq).map(|s| s.duration()).unwrap_or(0)));
    let v = if o.bitrate > 0 && !matches!(o.codec, Codec::Prores | Codec::Gif | Codec::Sound) { o.bitrate } else { auto_bitrate(o.codec, w, h, fps.fps()) };
    let s = if o.codec == Codec::Prores { match o.prores_profile.as_str() { "proxy" => 0.31, "lt" => 0.7, "hq" => 1.5, _ => 1.0 } } else { 1.0 };
    let audio = match (o.audio, o.codec) { (_, Codec::Gif) => 0.0, (_, Codec::Sound) => if o.container == Container::Wav { 1536.0 } else { o.audio_bitrate as f64 }, (false, _) => 0.0, (_, Codec::Prores) => 1536.0, _ => o.audio_bitrate as f64 };
    ((v as f64 * s + audio) * 125.0 * p.settings.fps.secs((b - a).max(0) as f64)) as u64
}

/// Whether the format, size and rate can be exported, before a destination is chosen.
pub fn check_settings(p: &Project, seq: &str, o: &Options) -> Result<Format> {
    let s = p.sequence(seq).ok_or_else(|| KeoError::NotFound("sequence".into()))?;
    let (a, b) = o.range.unwrap_or((0, s.duration()));
    if a < 0 || b <= a { return invalid("There is nothing to export in this range"); }
    if !(240..=4320).contains(&o.height) { return invalid("Export height must be between 240 and 4320"); }
    if o.fps.is_some_and(|f| !f.valid() || f.fps() > 120.0) { return invalid("Export frame rate must be between 1 and 120"); }
    if o.codec == Codec::Gif {
        if p.settings.fps.secs((b - a) as f64) > 60.0 { return invalid("A GIF can be up to one minute long. Set a range with I and O, or export a video."); }
        if o.height > 1080 { return invalid("Choose 1080p or smaller for a GIF"); }
        if o.fps.unwrap_or(p.settings.fps).fps() > 50.0 { return invalid("A GIF can have up to 50 frames a second"); }
    }
    if o.bitrate > 800_000 { return invalid("The bitrate is too high"); }
    let list = formats();
    let f = list.iter().filter(|f| f.codec == o.codec).find(|f| f.hardware == o.hardware).or_else(|| list.iter().find(|f| f.codec == o.codec)).cloned().ok_or_else(|| KeoError::Invalid("This computer has no encoder for that format".into()))?;
    let (w, h) = output_size(p, o.height);
    if w.max(h) > f.max_side { return invalid(format!("{} supports up to {} pixels on the longer side. Choose H.265 or AV1 for {w}x{h}.", f.name, f.max_side)); }
    if !f.containers.contains(&o.container) { return invalid(format!("{} needs a {} file", f.name, f.containers[0].ext().to_uppercase())); }
    Ok(f)
}

/// Everything [`check_settings`] covers, plus the destination file.
pub fn check(p: &Project, seq: &str, o: &Options) -> Result<Format> {
    let f = check_settings(p, seq, o)?;
    let out = Path::new(&o.path);
    if o.path.is_empty() || !out.is_absolute() { return invalid("Choose where to save the file"); }
    if !out.parent().is_some_and(|d| d.is_dir()) { return invalid("The export folder does not exist"); }
    let same = |q: &str| std::fs::canonicalize(q).ok().zip(std::fs::canonicalize(out).ok()).is_some_and(|(a, b)| a == b);
    if p.media.iter().any(|m| same(&m.path)) { return invalid("That file is used as media in this project. Choose another name so the original is kept."); }
    Ok(f)
}

/// Render to a file. `progress(done, total)` returns false to cancel.
pub fn export(p: &Arc<Project>, seq: &str, o: &Options, progress: &mut dyn FnMut(i64, i64) -> bool) -> Result<()> {
    let f = check(p, seq, o)?;
    let (w, h) = output_size(p, o.height);
    let fps = o.fps.unwrap_or(p.settings.fps);
    let (from, to) = o.range.unwrap_or((0, p.sequence(seq).unwrap().duration()));
    let secs = p.settings.fps.secs((to - from) as f64);
    let total = ((secs * fps.fps()).round() as i64).max(1);
    let ext = o.container.ext();
    let out = PathBuf::from(&o.path);
    // Work beside the target and rename at the end, so a failed export never leaves a broken file under the real name.
    let part = out.with_file_name(format!(".{}.{}.{ext}", keo_core::safe_name(&out.file_stem().unwrap_or_default().to_string_lossy()), new_id("part")));
    let wav = keo_core::cache_dir("export").join(format!("{}.wav", new_id("mix")));
    struct Tidy<'a>(&'a Path, &'a Path);
    impl Drop for Tidy<'_> { fn drop(&mut self) { let _ = std::fs::remove_file(self.0); let _ = std::fs::remove_file(self.1); } }
    let _tidy = Tidy(&part, &wav);
    if !progress(0, total) { return Err(KeoError::Cancelled); }
    let sound = o.codec == Codec::Sound || (o.audio && o.codec != Codec::Gif);
    if sound {
        let stop = AtomicBool::new(false);
        let cell = Mutex::new(&mut *progress);
        keo_audio::mixer::write_wav(p, seq, from, to, &wav, &|| { if !(cell.lock())(0, total) { stop.store(true, Relaxed); } stop.load(Relaxed) })?;
    }
    if o.codec == Codec::Sound {
        if o.container == Container::Wav { std::fs::copy(&wav, &part)?; } else {
            let r = keo_media::ffmpeg().args(["-y", "-i"]).arg(keo_media::input(&wav.to_string_lossy())).args(["-c:a", if has_encoder("aac_at") { "aac_at" } else { "aac" }, "-b:a", &format!("{}k", o.audio_bitrate.clamp(64, 320)), "-movflags", "+faststart", "-map_metadata", "-1"]).arg(keo_media::input(&part.to_string_lossy())).output()?;
            if !r.status.success() { return Err(KeoError::Media("The sound could not be written".into())); }
        }
        if !progress(total, total) { return Err(KeoError::Cancelled); }
        std::fs::rename(&part, &out)?;
        return Ok(());
    }
    let kbps = if o.bitrate > 0 { o.bitrate } else { auto_bitrate(o.codec, w, h, fps.fps()) };
    let mut c = keo_media::ffmpeg();
    c.args(["-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{w}x{h}"), "-r", &format!("{}/{}", fps.num, fps.den), "-i", "pipe:0"]);
    if sound { c.arg("-i").arg(keo_media::input(&wav.to_string_lossy())); }
    let pix = if o.codec == Codec::Prores { if f.encoder == "prores_ks" { "yuv422p10le" } else { "p210le" } } else { "yuv420p" };
    if o.codec == Codec::Gif {
        // Every frame gets its own 256 colours, so long GIFs need no more memory than short ones.
        c.args(["-filter_complex", "[0:v]split[a][b];[a]palettegen=stats_mode=single[p];[b][p]paletteuse=new=1:dither=sierra2_4a", "-c:v", "gif", "-loop", "0"]);
    } else { c.args(["-map", "0:v", "-vf", &format!("scale=out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int,format={pix}"), "-c:v", f.encoder, "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv"]); }
    if o.codec == Codec::Prores {
        let prof = o.prores_profile.as_str();
        let n = match prof { "proxy" => "0", "lt" => "1", "hq" => "3", _ => "2" };
        c.args(["-profile:v", if f.encoder == "prores_ks" { n } else { match n { "0" => "proxy", "1" => "lt", "3" => "hq", _ => "standard" } }]);
    } else if o.codec != Codec::Gif {
        c.args(["-b:v", &format!("{kbps}k"), "-g", &format!("{}", (fps.fps() * 2.0).round() as i64)]);
        if f.encoder.ends_with("videotoolbox") { c.args(["-allow_sw", "1"]); if o.codec == Codec::H264 { c.args(["-profile:v", "high"]); } }
        if f.encoder == "libsvtav1" { c.args(["-preset", "8", "-svtav1-params", "rc=1"]); }
        if o.codec == Codec::H265 { c.args(["-tag:v", "hvc1"]); }
    }
    if sound {
        c.args(["-map", "1:a"]);
        if o.codec == Codec::Prores { c.args(["-c:a", "pcm_s16le"]); } else { c.args(["-c:a", if has_encoder("aac_at") { "aac_at" } else { "aac" }, "-b:a", &format!("{}k", o.audio_bitrate.clamp(64, 320))]); }
    }
    if o.codec != Codec::Gif { c.args(["-movflags", "+faststart"]); }
    c.args(["-map_metadata", "-1"]).arg(keo_media::input(&part.to_string_lossy()));
    let mut child = c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| KeoError::Media(format!("FFmpeg did not start: {e}")))?;
    let mut err = child.stderr.take().unwrap();
    let log = std::thread::spawn(move || { let mut s = String::new(); let _ = err.read_to_string(&mut s); s });
    let mut pipe = child.stdin.take().unwrap();
    // Encoding runs beside rendering; the short queue keeps memory use low for 8K.
    let (tx, rx) = std::sync::mpsc::sync_channel::<Arc<Vec<u8>>>(if w * h > 9_000_000 { 1 } else { keo_core::machine::pick(2, 3, 4) });
    let writer = std::thread::spawn(move || { for b in rx { if pipe.write_all(&b).is_err() { return false; } } true });
    // A mistake while drawing ends this export with a message, never the queue or the app.
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut r = Renderer::new(keo_core::machine::pick(96, 256, 384).min(if w * h > 9_000_000 { 160 } else { 384 }))?;
        r.strict = true; r.best_matte = true;
        let s = p.sequence(seq).ok_or_else(|| KeoError::NotFound(format!("sequence {seq}")))?;
        let mut last: Option<(i64, Arc<Vec<u8>>)> = None;
        for n in 0..total {
            let t = from + ((n as f64 * p.settings.fps.fps() / fps.fps()) + 1e-6).floor() as i64;
            let t = t.min(to - 1);
            // The same moment twice, at a higher frame rate, or a moment where nothing moves: the last picture serves again.
            let again = last.as_ref().filter(|(at, _)| *at == t || (*at == t - 1 && s.steady(p, t))).map(|(_, d)| d.clone());
            let px = match again { Some(d) => d, None => Arc::new(r.render(p, seq, t, w, h)?) };
            last = Some((t, px.clone()));
            if tx.send(px).is_err() { break; }
            if n % 8 == 0 { r.look_ahead(p, seq, t, w, h); }
            if !progress(n + 1, total) { return Err(KeoError::Cancelled); }
        }
        Ok(())
    })).unwrap_or_else(|_| Err(KeoError::Render("A frame could not be drawn".into())));
    drop(tx);
    if r.is_err() { let _ = child.kill(); }
    let wrote = writer.join().unwrap_or(false);
    let st = child.wait()?;
    let log = log.join().unwrap_or_default();
    r?;
    if !st.success() || !wrote { return Err(KeoError::Media(format!("Encoding failed: {}", log.lines().last().unwrap_or("no details")))); }
    std::fs::rename(&part, &out)?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State { Waiting, Rendering, Done, Failed, Cancelled }
#[derive(Debug, Clone, Serialize)]
pub struct Job { pub id: String, pub name: String, pub options: Options, pub width: u32, pub height: u32, pub state: State, pub done: i64, pub total: i64, pub started: i64, pub finished: i64, pub error: String, pub bytes: u64 }
struct Item { job: Job, project: Arc<Project>, seq: String, stop: Arc<AtomicBool> }
#[derive(Default)]
pub struct Queue { items: Mutex<Vec<Item>>, wake: Condvar }
pub fn queue() -> &'static Queue {
    static Q: OnceLock<&'static Queue> = OnceLock::new();
    Q.get_or_init(|| { let q: &'static Queue = Box::leak(Box::default()); std::thread::Builder::new().name("export".into()).spawn(move || q.work()).unwrap(); q })
}
impl Queue {
    pub fn add(&self, p: Arc<Project>, seq: &str, o: Options) -> Result<String> {
        check(&p, seq, &o)?;
        let id = new_id("exp");
        let (width, height) = output_size(&p, o.height);
        let name = Path::new(&o.path).file_name().unwrap_or_default().to_string_lossy().into_owned();
        let mut q = self.items.lock();
        if q.iter().any(|i| i.job.options.path == o.path && matches!(i.job.state, State::Waiting | State::Rendering)) { return invalid("An export to that file is already in the queue"); }
        q.push(Item { job: Job { id: id.clone(), name, options: o, width, height, state: State::Waiting, done: 0, total: 0, started: 0, finished: 0, error: String::new(), bytes: 0 }, project: p, seq: seq.into(), stop: Default::default() });
        self.wake.notify_one();
        Ok(id)
    }
    pub fn list(&self) -> Vec<Job> { self.items.lock().iter().map(|i| i.job.clone()).collect() }
    pub fn busy(&self) -> bool { self.items.lock().iter().any(|i| i.job.state == State::Rendering) }
    pub fn cancel(&self, id: &str) { for i in self.items.lock().iter_mut().filter(|i| i.job.id == id) { i.stop.store(true, Relaxed); if i.job.state == State::Waiting { i.job.state = State::Cancelled; } } }
    pub fn retry(&self, id: &str) { for i in self.items.lock().iter_mut().filter(|i| i.job.id == id && matches!(i.job.state, State::Failed | State::Cancelled)) { i.stop = Default::default(); i.job.state = State::Waiting; i.job.error.clear(); i.job.done = 0; } self.wake.notify_one(); }
    /// Forget finished jobs. Exported files stay on disk.
    pub fn clear(&self) { self.items.lock().retain(|i| matches!(i.job.state, State::Waiting | State::Rendering)); }
    fn set(&self, id: &str, f: impl FnOnce(&mut Job)) { if let Some(i) = self.items.lock().iter_mut().find(|i| i.job.id == id) { f(&mut i.job); } }
    fn work(&self) {
        loop {
            let (id, p, seq, o, stop) = { let mut q = self.items.lock(); loop { if let Some(i) = q.iter_mut().find(|i| i.job.state == State::Waiting) { i.job.state = State::Rendering; i.job.started = now_ms(); break (i.job.id.clone(), i.project.clone(), i.seq.clone(), i.job.options.clone(), i.stop.clone()); } self.wake.wait(&mut q); } };
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| export(&p, &seq, &o, &mut |d, t| { self.set(&id, |j| { j.done = d; j.total = t; }); !stop.load(Relaxed) }))).unwrap_or_else(|_| Err(KeoError::Render("The renderer stopped unexpectedly".into())));
            self.set(&id, |j| { j.finished = now_ms(); match r { Ok(()) => { j.state = State::Done; j.bytes = std::fs::metadata(&o.path).map(|m| m.len()).unwrap_or(0); } Err(KeoError::Cancelled) => j.state = State::Cancelled, Err(e) => { j.state = State::Failed; j.error = e.to_string(); } } });
        }
    }
}
