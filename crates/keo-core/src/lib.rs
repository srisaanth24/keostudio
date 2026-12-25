//! Shared primitives: ids, rational frame rates, errors and app directories.
pub mod machine;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::RwLock;

pub type Id = String;

/// Short unique id with a readable prefix, e.g. `clip_9f2c1a7be0`.
pub fn new_id(prefix: &str) -> Id {
    let mut b = [0u8; 6];
    getrandom::fill(&mut b).expect("os randomness");
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{prefix}_{hex}")
}

#[derive(Debug, thiserror::Error)]
pub enum KeoError {
    #[error("{0}")]
    Invalid(String),
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("Media error: {0}")]
    Media(String),
    #[error("Render error: {0}")]
    Render(String),
    #[error("AI provider error: {0}")]
    Provider(String),
    #[error("Cancelled")]
    Cancelled,
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("Data error: {0}")]
    Json(#[from] serde_json::Error),
}
pub type Result<T> = std::result::Result<T, KeoError>;

pub fn invalid<T>(m: impl Into<String>) -> Result<T> {
    Err(KeoError::Invalid(m.into()))
}

/// Exact frame rate such as 24000/1001.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Rational {
    pub num: u32,
    pub den: u32,
}
impl Rational {
    pub const fn new(num: u32, den: u32) -> Self {
        Self { num, den }
    }
    pub fn fps(self) -> f64 {
        self.num as f64 / self.den.max(1) as f64
    }
    pub fn secs(self, frames: f64) -> f64 {
        frames * self.den as f64 / self.num.max(1) as f64
    }
    /// Nearest frame for a time in seconds.
    pub fn frame(self, secs: f64) -> i64 {
        (secs * self.fps()).round() as i64
    }
    pub fn valid(self) -> bool {
        self.num > 0 && self.den > 0 && self.fps() >= 1.0 && self.fps() <= 240.0
    }
    /// Snap a measured rate to the exact broadcast rational where one is close.
    pub fn from_f64(fps: f64) -> Self {
        for (n, d) in [(24000, 1001), (30000, 1001), (60000, 1001), (120000, 1001)] {
            if (fps - n as f64 / d as f64).abs() < 0.004 {
                return Self::new(n, d);
            }
        }
        if (fps - fps.round()).abs() < 0.01 && fps >= 1.0 {
            return Self::new(fps.round() as u32, 1);
        }
        Self::new((fps * 1000.0).round().max(1000.0) as u32, 1000)
    }
}
impl Default for Rational {
    fn default() -> Self {
        Self::new(30, 1)
    }
}

pub fn timecode(frame: i64, fps: Rational) -> String {
    let base = fps.fps().round().max(1.0) as i64;
    let f = frame.max(0);
    format!("{:02}:{:02}:{:02}:{:02}", f / base / 3600, f / base / 60 % 60, f / base % 60, f % base)
}

fn home() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

/// Application data (database, installed templates, plugins).
/// `KEO_DATA_DIR` overrides it so tests never touch a real library.
pub fn data_dir() -> PathBuf {
    let p = if let Some(p) = std::env::var_os("KEO_DATA_DIR") {
        PathBuf::from(p)
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support/KEO Studio")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(home).join("KEO Studio")
    } else {
        home().join(".local/share/keo-studio")
    };
    let _ = std::fs::create_dir_all(&p);
    p
}
/// Folders the user chose instead of the usual ones.
static CACHE: RwLock<Option<PathBuf>> = RwLock::new(None);
static PROJECTS: RwLock<Option<PathBuf>> = RwLock::new(None);
/// A chosen folder is only used while it exists, so an unplugged drive never stops the app.
fn chosen(l: &RwLock<Option<PathBuf>>) -> Option<PathBuf> { l.read().ok()?.clone().filter(|p| p.is_dir()) }
pub fn set_cache_folder(p: Option<PathBuf>) { if let Ok(mut l) = CACHE.write() { *l = p; } }
pub fn set_projects_folder(p: Option<PathBuf>) { if let Ok(mut l) = PROJECTS.write() { *l = p; } }
/// Name of the removable or network drive holding a path, when that drive is not connected.
pub fn missing_drive(path: &str) -> Option<String> {
    if cfg!(windows) {
        let root = path.get(..3).filter(|r| r.as_bytes()[1] == b':')?;
        return (!std::path::Path::new(root).exists()).then(|| root[..2].to_string());
    }
    let name = path.strip_prefix("/Volumes/").or_else(|| path.strip_prefix("/media/")).or_else(|| path.strip_prefix("/mnt/"))?.split('/').next()?;
    (!std::path::Path::new(&path[..path.find(name)? + name.len()]).exists()).then(|| name.to_string())
}
/// Regenerable files: thumbnails, waveforms, proxies, decoded audio.
pub fn cache_dir(sub: &str) -> PathBuf {
    // A folder of its own, so clearing the cache can never touch anything else in the chosen place.
    let base = if let Some(p) = chosen(&CACHE) { p.join("KEO Studio Cache") } else if let Some(p) = std::env::var_os("KEO_DATA_DIR") {
        PathBuf::from(p).join("cache")
    } else if cfg!(target_os = "macos") {
        home().join("Library/Caches/KEO Studio")
    } else {
        data_dir().join("cache")
    };
    let p = base.join(sub);
    let _ = std::fs::create_dir_all(&p);
    p
}
/// Default place for the user's projects.
pub fn projects_dir() -> PathBuf {
    let p = if let Some(p) = chosen(&PROJECTS) { p } else if let Some(p) = std::env::var_os("KEO_DATA_DIR") {
        PathBuf::from(p).join("projects")
    } else {
        let m = home().join(if cfg!(windows) { "Videos" } else { "Movies" });
        m.join("KEO Studio")
    };
    let _ = std::fs::create_dir_all(&p);
    p
}

/// Stable 64-bit FNV-1a hash used for cache file names.
pub fn hash64(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}
pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
/// Turn a title into something safe to use as a file name.
pub fn safe_name(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_alphanumeric() || " -_.()".contains(c) { c } else { '-' }).collect();
    let t = t.trim().trim_matches('.').to_string();
    if t.is_empty() { "Untitled".into() } else { t.chars().take(100).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rates() {
        assert_eq!(Rational::from_f64(23.976), Rational::new(24000, 1001));
        assert_eq!(Rational::from_f64(25.0), Rational::new(25, 1));
        let r = Rational::new(30000, 1001);
        for f in [0i64, 1, 999, 107892, 5_000_000] {
            assert_eq!(r.frame(r.secs(f as f64)), f);
        }
        assert_eq!(timecode(24 * 72 + 8, Rational::new(24, 1)), "00:01:12:08");
    }
}
