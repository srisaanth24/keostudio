//! The screen. macOS records it with its own recorder; Windows with the FFmpeg that comes with KEO Studio.
use keo_core::{KeoError, Result};
use serde::Serialize;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Screen { /// 1 is the main screen.
    pub id: u32, pub name: String }
/// Whether mouse clicks can be marked in the picture.
pub const CLICKS: bool = cfg!(target_os = "macos");

#[cfg(target_os = "macos")]
pub fn screens() -> Vec<Screen> {
    #[link(name = "CoreGraphics", kind = "framework")] extern "C" { fn CGGetActiveDisplayList(max: u32, ids: *mut u32, count: *mut u32) -> i32; }
    let (mut ids, mut n) = ([0u32; 16], 0u32);
    // SAFETY: documented call; the array holds as many ids as it is told.
    if unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut n) } != 0 { n = 1; }
    (1..=n.max(1)).map(|i| Screen { id: i, name: if i == 1 { "Main screen".into() } else { format!("Screen {i}") } }).collect()
}
#[cfg(not(target_os = "macos"))]
pub fn screens() -> Vec<Screen> { vec![Screen { id: 1, name: "Whole desktop".into() }] }

#[derive(Debug, Clone, Copy)]
pub struct Look { pub screen: u32, pub pointer: bool, pub clicks: bool }
/// A screen recording in progress.
pub struct Shot { c: Child, file: PathBuf, live: bool, over: bool }

impl Shot {
    pub fn start(file: &Path, o: Look) -> Result<Self> {
        let live = crate::pretend() || !cfg!(target_os = "macos");
        let c = if live { desktop(file, o) } else { system(file, o) };
        let mut s = Self { c: spawn(c)?, file: file.into(), live, over: false };
        // A recorder that cannot work says so at once.
        let from = Instant::now();
        while from.elapsed() < Duration::from_millis(if live { 700 } else { 300 }) { if s.ended() { return Err(s.why()); } std::thread::sleep(Duration::from_millis(20)); }
        Ok(s)
    }
    /// The recorder stopped on its own.
    pub fn ended(&mut self) -> bool { self.over = self.over || !matches!(self.c.try_wait(), Ok(None)); self.over }
    /// End the recording and wait until the file is complete. Returns the moment it was asked to stop.
    pub fn stop(mut self) -> Result<Instant> {
        let asked = Instant::now();
        self.ask();
        if !self.wait(Duration::from_secs(25)) { self.key(); }
        if !self.over && !self.wait(Duration::from_secs(5)) { let _ = self.c.kill(); let _ = self.c.wait(); self.over = true; }
        if std::fs::metadata(&self.file).map(|m| m.len()).unwrap_or(0) < 1000 { return Err(self.why()); }
        Ok(asked)
    }
    fn ask(&mut self) {
        if self.live { return self.key(); }
        #[cfg(unix)] // SAFETY: the interrupt signal, which the recorder documents as "stop", to a child we have not waited for.
        if !self.ended() { unsafe { libc::kill(self.c.id() as i32, libc::SIGINT); } }
    }
    fn key(&mut self) { if let Some(i) = &mut self.c.stdin { let _ = i.write_all(b"q").and_then(|_| i.flush()); } }
    fn wait(&mut self, d: Duration) -> bool { let from = Instant::now(); while !self.ended() { if from.elapsed() > d { return false; } std::thread::sleep(Duration::from_millis(10)); } true }
    fn why(&mut self) -> KeoError {
        let mut t = String::new();
        if self.over { if let Some(e) = &mut self.c.stderr { let _ = e.take(4000).read_to_string(&mut t); } }
        let t = t.lines().map(str::trim).filter(|l| !l.is_empty()).next_back().unwrap_or("").to_string();
        KeoError::Invalid(if cfg!(target_os = "macos") && !self.live { format!("macOS did not record the screen. Allow KEO Studio under Privacy & Security, Screen & System Audio Recording, then reopen it.{}{t}", if t.is_empty() { "" } else { " " }) } else { format!("The screen could not be recorded. {t}") })
    }
}
/// Never leave a recorder running.
impl Drop for Shot { fn drop(&mut self) { if !self.ended() { self.ask(); if !self.wait(Duration::from_secs(5)) { let _ = self.c.kill(); let _ = self.c.wait(); } } } }

fn spawn(mut c: Command) -> Result<Child> { c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| KeoError::Invalid(format!("The screen recorder could not start: {e}"))) }
/// macOS's own recorder. It stays silent, and ends by itself after the longest time.
fn system(file: &Path, o: Look) -> Command {
    let mut c = Command::new("/usr/sbin/screencapture");
    c.args(["-v", "-x"]).arg(format!("-D{}", o.screen.max(1))).arg(format!("-V{}", crate::LONGEST));
    if o.pointer { c.arg("-C"); }
    if o.clicks { c.arg("-k"); }
    c.arg(file);
    c
}
fn desktop(file: &Path, o: Look) -> Command {
    let mut c = keo_media::ffmpeg_live();
    if crate::pretend() { c.args(["-readrate", "1", "-readrate_initial_burst", "0.001", "-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=30"]); }
    else { c.args(["-f", "gdigrab", "-framerate", "30", "-draw_mouse", if o.pointer { "1" } else { "0" }, "-i", "desktop"]); }
    // Hardware first. MPEG-4 is in every FFmpeg and has no size limit that matters here.
    let e = ["h264_videotoolbox", "h264_nvenc", "h264_amf", "h264_qsv", "h264_mf"].into_iter().find(|e| keo_media::encoder_works(e));
    c.args(["-vf", "crop=trunc(iw/2)*2:trunc(ih/2)*2,format=yuv420p", "-t"]).arg(crate::LONGEST.to_string());
    match e { Some(e) => c.args(["-c:v", e, "-b:v", "16M"]), None => c.args(["-c:v", "mpeg4", "-q:v", "3"]) };
    // Short fragments keep the file readable if the computer stops.
    c.args(["-g", "30", "-movflags", "+frag_keyframe+empty_moov", "-y"]).arg(file);
    c
}

/// Put the sound next to the picture. `late` is how long after the picture the sound began, in seconds; it may be negative.
pub fn join(picture: &Path, sound: &Path, late: f64, out: &Path) -> Result<()> {
    let (p, s) = (keo_media::input(&picture.to_string_lossy()), keo_media::input(&sound.to_string_lossy()));
    let mut c = keo_media::ffmpeg();
    c.args(["-i", &p]);
    if late >= 0.0 { c.args(["-itsoffset", &format!("{late:.4}")]); } else { c.args(["-ss", &format!("{:.4}", -late)]); }
    c.args(["-i", &s, "-map", "0:v:0", "-map", "1:a:0", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", "-y"]).arg(out);
    keo_media::run(&mut c).map(|_| ())
}
