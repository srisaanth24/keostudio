//! AI that runs on this computer's own processor, on every platform. Models ship with the app and nothing is sent anywhere.
//! Pictures use small networks through `rten`; speech uses whisper.cpp as a separate program, so a fault there cannot close the editor.
pub mod letters;
pub mod people;
pub mod speech;

use std::path::PathBuf;

/// A file that ships with the app: next to the program on Windows, in Resources on macOS.
pub(crate) fn bundled(folder: &str, file: &str) -> Option<PathBuf> {
    let mut c = vec![];
    if let Some(d) = std::env::var_os("KEO_MODELS_DIR") { c.push(PathBuf::from(d).join(file)); }
    if let Ok(exe) = std::env::current_exe() {
        for a in exe.ancestors().skip(1).take(4) { c.push(a.join("Resources").join(folder).join(file)); c.push(a.join(folder).join(file)); }
    }
    #[cfg(debug_assertions)] // the source folder, for tests and development
    c.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../vendor").join(folder).join(file));
    c.into_iter().find(|p| p.is_file())
}
/// Work threads that leave the interface and playback some room on small processors.
pub fn threads() -> usize { let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4); (n * 3 / 4).clamp(1, 8) }
