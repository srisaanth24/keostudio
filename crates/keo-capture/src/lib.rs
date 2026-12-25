//! Recording: the microphone, the screen, and the system's permission for each.
//! Nothing here runs unless the user starts it, and nothing leaves the computer.
pub mod access;
pub mod mic;
pub mod screen;
pub mod wav;
pub use mic::Mic;
pub use screen::Shot;

/// The longest recording, in seconds. It also ends a screen recording that outlives the app.
pub const LONGEST: u64 = 3 * 3600;

/// Development only: a tone and a test picture stand in for the microphone and the screen, so nobody is recorded by a test.
pub fn pretend() -> bool { cfg!(debug_assertions) && std::env::var_os("KEO_TEST_CAPTURE").is_some() }
