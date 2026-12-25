//! Media access through a bundled FFmpeg: probing, frame decoding, thumbnails, proxies and footage analysis.
//! Source files are only ever opened for reading.
pub mod analysis;
pub mod decode;
pub mod identity;
pub mod probe;
pub mod thumbs;

use keo_core::{KeoError, Result};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

fn tool(name: &str) -> PathBuf {
    let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let mut c = vec![];
    if let Some(d) = std::env::var_os("KEO_FFMPEG_DIR") { c.push(PathBuf::from(d).join(&file)); }
    if let Ok(exe) = std::env::current_exe() {
        for a in exe.ancestors().skip(1).take(4) {
            c.push(a.join("Resources/ffmpeg").join(&file)); // macOS bundle
            c.push(a.join("ffmpeg").join(&file)); // Windows install folder
        }
    }
    #[cfg(debug_assertions)] // the source folder, for tests and development
    c.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../vendor/ffmpeg").join(&file));
    c.into_iter().find(|p| p.is_file()).unwrap_or_else(|| PathBuf::from(file))
}
pub fn ffmpeg_path() -> &'static PathBuf { static P: OnceLock<PathBuf> = OnceLock::new(); P.get_or_init(|| tool("ffmpeg")) }
pub fn ffprobe_path() -> &'static PathBuf { static P: OnceLock<PathBuf> = OnceLock::new(); P.get_or_init(|| tool("ffprobe")) }

/// Start a bundled program without a console window or input.
pub fn quiet(p: &PathBuf) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(p);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c.stdin(Stdio::null());
    c
}
/// FFmpeg with quiet logging. Only local files may be opened.
pub fn ffmpeg() -> Command { let mut c = quiet(ffmpeg_path()); c.args(["-hide_banner", "-loglevel", "error", "-nostdin"]); c }
/// FFmpeg for work nobody is waiting for. The system gives it less time than the editor itself.
pub fn ffmpeg_calm() -> Command {
    let mut c = ffmpeg();
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000 | 0x4000); }
    // SAFETY: `nice` is a single system call and touches no memory.
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; unsafe { c.pre_exec(|| { libc::nice(8); Ok(()) }); } }
    c
}
/// FFmpeg that listens on its input, so a recording can be ended with `q` and still be saved properly.
pub fn ffmpeg_live() -> Command { let mut c = quiet(ffmpeg_path()); c.args(["-hide_banner", "-loglevel", "error"]).stdin(Stdio::piped()); c }
pub fn ffprobe() -> Command { let mut c = quiet(ffprobe_path()); c.args(["-hide_banner", "-loglevel", "error"]); c }

/// Run to completion and return stdout, turning FFmpeg's message into the error.
pub fn run(c: &mut Command) -> Result<Vec<u8>> {
    let o = c.stdout(Stdio::piped()).stderr(Stdio::piped()).output().map_err(|e| KeoError::Media(format!("Could not start FFmpeg: {e}")))?;
    if !o.status.success() {
        let m = String::from_utf8_lossy(&o.stderr);
        return Err(KeoError::Media(m.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("FFmpeg failed").trim().chars().take(300).collect()));
    }
    Ok(o.stdout)
}
/// `file:` prefix stops names containing ':' from being read as a protocol.
pub fn input(path: &str) -> String { format!("file:{path}") }

pub fn encoders() -> &'static str {
    static E: OnceLock<String> = OnceLock::new();
    E.get_or_init(|| run(ffmpeg().arg("-encoders")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default())
}
pub fn has_encoder(n: &str) -> bool { encoders().split_whitespace().any(|w| w == n) }
/// Whether an encoder really runs here. FFmpeg for Windows lists NVIDIA, AMD and Intel encoders on every PC,
/// so those are tried once with a few small frames before they are offered.
pub fn encoder_works(n: &str) -> bool {
    const VENDOR: [&str; 4] = ["_nvenc", "_amf", "_qsv", "_mf"];
    let vendor = |n: &str| VENDOR.iter().any(|v| n.ends_with(v));
    if !vendor(n) { return has_encoder(n); }
    static OK: OnceLock<Vec<String>> = OnceLock::new();
    OK.get_or_init(|| {
        let mut l: Vec<String> = encoders().split_whitespace().filter(|w| vendor(w) && ["h264_", "hevc_", "av1_"].iter().any(|p| w.starts_with(p))).map(String::from).collect();
        l.sort(); l.dedup();
        std::thread::scope(|s| l.iter().map(|n| s.spawn(move || test_encode(n).then(|| n.clone()))).collect::<Vec<_>>().into_iter().filter_map(|t| t.join().ok().flatten()).collect())
    }).iter().any(|w| w == n)
}
fn test_encode(n: &str) -> bool {
    let c = ffmpeg().args(["-f", "lavfi", "-i", "color=gray:s=640x360:r=30", "-frames:v", "5", "-vf", "format=yuv420p", "-c:v", n, "-b:v", "1M", "-f", "null", "-"]).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let Ok(mut c) = c else { return false };
    // A broken driver must not hang the export window.
    for _ in 0..200 {
        match c.try_wait() { Ok(Some(s)) => return s.success(), Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)), Err(_) => break }
    }
    let _ = c.kill(); let _ = c.wait();
    false
}

/// Suspends an FFmpeg process for as long as this value lives. On Windows it keeps running until its pipe fills.
pub struct Hold(#[allow(dead_code)] u32);
impl Hold {
    pub fn new(c: &std::process::Child) -> Self {
        #[cfg(unix)] // SAFETY: a signal to a child this process started and has not yet waited for.
        unsafe { libc::kill(c.id() as i32, libc::SIGSTOP); }
        Self(c.id())
    }
}
impl Drop for Hold {
    fn drop(&mut self) {
        #[cfg(unix)] // SAFETY: as above.
        unsafe { libc::kill(self.0 as i32, libc::SIGCONT); }
    }
}
