//! The system's permission to use the microphone and to record the screen. Only the user can give it.
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Access { Ready, /// The system asks the user the first time.
    Ask, Denied }

pub fn mic() -> Access { if crate::pretend() { Access::Ready } else { imp::mic() } }
pub fn screen() -> Access { if crate::pretend() { Access::Ready } else { imp::screen() } }
/// Have the system ask, and wait for the answer. Does nothing when it was answered before.
pub fn ask_mic() -> Access { if mic() == Access::Ask { imp::ask_mic(); } mic() }
/// Have the system ask. The answer takes effect once the app is reopened, so this does not wait.
pub fn ask_screen() -> Access { if screen() != Access::Ready { imp::ask_screen(); } screen() }

/// Windows has no question to ask: with the microphone switched off in its privacy settings, opening it fails and says so.
#[cfg(not(target_os = "macos"))]
mod imp { use super::Access; pub fn mic() -> Access { Access::Ready } pub fn screen() -> Access { Access::Ready } pub fn ask_mic() {} pub fn ask_screen() {} }
#[cfg(target_os = "macos")]
mod imp {
    use super::Access;
    use block2::RcBlock;
    use objc2::{class, msg_send, runtime::Bool};
    use objc2_foundation::{NSBundle, NSString};
    use std::time::Duration;

    #[link(name = "AVFoundation", kind = "framework")] extern "C" {}
    #[link(name = "CoreGraphics", kind = "framework")] extern "C" { fn CGPreflightScreenCaptureAccess() -> bool; fn CGRequestScreenCaptureAccess() -> bool; }

    /// macOS stops an app that asks for the microphone without explaining why, so that text must be in the app.
    fn explained() -> bool { NSBundle::mainBundle().objectForInfoDictionaryKey(&NSString::from_str("NSMicrophoneUsageDescription")).is_some() }
    pub fn mic() -> Access {
        // SAFETY: documented AVCaptureDevice class method; "soun" is AVMediaTypeAudio.
        let s: isize = unsafe { msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: &*NSString::from_str("soun")] };
        match s { 3 => Access::Ready, 0 if explained() => Access::Ask, _ => Access::Denied }
    }
    pub fn ask_mic() {
        let (tx, rx) = std::sync::mpsc::channel();
        let done = RcBlock::new(move |_: Bool| { let _ = tx.send(()); });
        // SAFETY: documented AVCaptureDevice class method; the block is copied by the system and only sends a message.
        unsafe { let _: () = msg_send![class!(AVCaptureDevice), requestAccessForMediaType: &*NSString::from_str("soun"), completionHandler: &*done]; }
        let _ = rx.recv_timeout(Duration::from_secs(120));
    }
    // SAFETY: documented CoreGraphics calls without arguments. macOS does not tell "not asked yet" and "refused" apart.
    pub fn screen() -> Access { if unsafe { CGPreflightScreenCaptureAccess() } { Access::Ready } else { Access::Ask } }
    pub fn ask_screen() { unsafe { CGRequestScreenCaptureAccess(); } }
}
