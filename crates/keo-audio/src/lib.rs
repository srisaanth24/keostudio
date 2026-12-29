//! Audio engine: decoded sample cache, mixer, playback, analysis and the built-in sound library.
pub mod analyze;
pub mod listen;
pub mod mixer;
pub mod pcm;
pub mod voice;
pub mod player;
pub mod synth;
pub const RATE: u32 = 48000;
