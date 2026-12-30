//! What this computer can do, so work is sized to fit it. Nothing here leaves the computer.
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::OnceLock;

/// How much work the editor takes on at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level { /// Older or smaller laptops, and computers without a usable graphics card.
    Light, Normal, Strong }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Graphics { Unknown, /// Drawn by the processor.
    Software, /// Shares memory with the processor.
    Integrated, Dedicated }

/// 0 follows the computer; otherwise the level the user chose, plus one.
static CHOSEN: AtomicU8 = AtomicU8::new(0);
static GRAPHICS: AtomicU8 = AtomicU8::new(0);

pub fn choose(name: &str) { CHOSEN.store(match name { "light" => 1, "normal" => 2, "strong" => 3, _ => 0 }, Relaxed); }
pub fn set_graphics(g: Graphics) { GRAPHICS.store(g as u8, Relaxed); }
pub fn graphics() -> Graphics { match GRAPHICS.load(Relaxed) { 1 => Graphics::Software, 2 => Graphics::Integrated, 3 => Graphics::Dedicated, _ => Graphics::Unknown } }
pub fn cores() -> usize { static N: OnceLock<usize> = OnceLock::new(); *N.get_or_init(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)) }
/// Installed memory; 8 when the system does not say.
pub fn memory_gb() -> f64 { static N: OnceLock<f64> = OnceLock::new(); *N.get_or_init(|| memory().filter(|b| *b > 0).map(|b| b as f64 / (1u64 << 30) as f64).unwrap_or(8.0)) }

#[cfg(target_os = "macos")]
fn memory() -> Option<u64> {
    let (mut v, mut n) = (0u64, std::mem::size_of::<u64>());
    // SAFETY: the name is a C string and the output is exactly the eight bytes described by `n`.
    let r = unsafe { libc::sysctlbyname(c"hw.memsize".as_ptr(), (&raw mut v).cast(), &mut n, std::ptr::null_mut(), 0) };
    (r == 0).then_some(v)
}
#[cfg(all(unix, not(target_os = "macos")))]
fn memory() -> Option<u64> {
    // SAFETY: plain queries without pointers.
    let (n, s) = unsafe { (libc::sysconf(libc::_SC_PHYS_PAGES), libc::sysconf(libc::_SC_PAGESIZE)) };
    (n > 0 && s > 0).then(|| n as u64 * s as u64)
}
#[cfg(windows)]
fn memory() -> Option<u64> { status().map(|s| s.total) }
#[cfg(windows)]
#[repr(C)]
#[allow(dead_code)]
struct Status { len: u32, /// Percent of the memory that is in use.
    load: u32, total: u64, free: u64, page: u64, page_free: u64, space: u64, space_free: u64, extended: u64 }
#[cfg(windows)]
fn status() -> Option<Status> {
    #[link(name = "kernel32")]
    unsafe extern "system" { fn GlobalMemoryStatusEx(s: *mut Status) -> i32; }
    let mut s = Status { len: std::mem::size_of::<Status>() as u32, load: 0, total: 0, free: 0, page: 0, page_free: 0, space: 0, space_free: 0, extended: 0 };
    // SAFETY: `s` has the layout Windows documents and its length is set.
    (unsafe { GlobalMemoryStatusEx(&mut s) } != 0).then_some(s)
}

/// True while the system is short of memory, because other programs need it too. Asked at most every two seconds.
/// Stored pictures are then given back early, which is far quicker than letting the system move them to the disk.
pub fn tight() -> bool {
    use std::sync::atomic::AtomicU64;
    static AT: AtomicU64 = AtomicU64::new(0);
    static NOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    let t = START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 2000;
    let was = AT.load(Relaxed);
    if t - was >= 2000 && AT.compare_exchange(was, t, Relaxed, Relaxed).is_ok() { NOW.store(squeezed(), Relaxed); }
    NOW.load(Relaxed)
}
#[cfg(target_os = "macos")]
fn squeezed() -> bool {
    let (mut v, mut n) = (0i32, std::mem::size_of::<i32>());
    // SAFETY: the name is a C string and the output is exactly the four bytes described by `n`.
    let r = unsafe { libc::sysctlbyname(c"kern.memorystatus_vm_pressure_level".as_ptr(), (&raw mut v).cast(), &mut n, std::ptr::null_mut(), 0) };
    r == 0 && v >= 2
}
#[cfg(windows)]
fn squeezed() -> bool { status().is_some_and(|s| s.load >= 90) }
#[cfg(all(unix, not(target_os = "macos")))]
fn squeezed() -> bool { false }

/// Bytes that can still be written where `at` is. `None` when the system does not say.
#[cfg(unix)]
pub fn free_space(at: &std::path::Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let p = std::ffi::CString::new(at.as_os_str().as_bytes()).ok()?;
    let mut s = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `p` is a C string and `s` is only read after the call filled it.
    unsafe { if libc::statvfs(p.as_ptr(), s.as_mut_ptr()) != 0 { return None; } let s = s.assume_init(); Some(s.f_bavail as u64 * s.f_frsize as u64) }
}
#[cfg(windows)]
pub fn free_space(at: &std::path::Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" { fn GetDiskFreeSpaceExW(at: *const u16, mine: *mut u64, all: *mut u64, free: *mut u64) -> i32; }
    let p: Vec<u16> = at.as_os_str().encode_wide().chain([0]).collect();
    let mut n = 0u64;
    // SAFETY: `p` ends with a zero, `n` is a valid place for the answer, and the other two may be null.
    (unsafe { GetDiskFreeSpaceExW(p.as_ptr(), &mut n, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(n)
}

/// The rule behind [`level`]. Apple's integrated graphics are fast, so they count as dedicated.
pub fn judge(cores: usize, gb: f64, g: Graphics, apple: bool) -> Level {
    let good = apple || g == Graphics::Dedicated;
    if g == Graphics::Software || cores <= 4 || gb < 7.0 || (gb < 12.0 && !good) { Level::Light }
    else if gb >= 15.0 && cores >= 8 && good { Level::Strong }
    else { Level::Normal }
}
pub fn level() -> Level {
    match CHOSEN.load(Relaxed) { 1 => Level::Light, 2 => Level::Normal, 3 => Level::Strong, _ => judge(cores(), memory_gb(), graphics(), cfg!(all(target_os = "macos", target_arch = "aarch64"))) }
}
pub fn name() -> &'static str { pick("light", "normal", "strong") }
pub fn pick<T>(light: T, normal: T, strong: T) -> T { match level() { Level::Light => light, Level::Normal => normal, Level::Strong => strong } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn common_computers_get_a_sensible_level() {
        use Graphics::*;
        assert_eq!(judge(4, 8.0, Integrated, false), Level::Light); // i3-8130U, Ryzen 3 2200U
        assert_eq!(judge(8, 7.8, Integrated, false), Level::Light); // i5-8250U, Ryzen 5 2500U with 8 GB
        assert_eq!(judge(8, 7.8, Dedicated, false), Level::Normal); // the same with a graphics card
        assert_eq!(judge(8, 16.0, Integrated, false), Level::Normal);
        assert_eq!(judge(12, 16.0, Dedicated, false), Level::Strong); // Ryzen 5 2600 with a graphics card
        assert_eq!(judge(12, 32.0, Software, false), Level::Light); // no working graphics driver
        assert_eq!(judge(8, 8.0, Integrated, true), Level::Normal); // MacBook Air M2
        assert!(memory_gb() > 0.5 && cores() > 0);
        tight();
    }
}
