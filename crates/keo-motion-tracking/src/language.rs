//! Word meaning and speech to text, always on this computer.
//! Macs use Apple's own models once the user has allowed them. Otherwise the speech model that ships with KEO Studio is used.
use keo_core::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Word { pub text: String, /// Seconds.
    pub start: f64, pub end: f64, pub confidence: f32 }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Speech { /// Works now.
    Ready, /// macOS will ask the user the first time.
    Ask, Denied, Unavailable }

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;
    use keo_core::KeoError;
    pub fn words_available() -> bool { false }
    pub fn distance(_: &str, _: &str) -> Option<f64> { None }
    pub fn system_speech(_: &str) -> Speech { Speech::Unavailable }
    pub fn allow_speech() -> bool { false }
    pub fn system_transcribe(_: &std::path::Path, _: &str, _: &dyn Fn() -> bool) -> Result<Vec<Word>> { Err(KeoError::Invalid("This computer has no speech recognition of its own".into())) }
}
#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use block2::RcBlock;
    use keo_core::KeoError;
    use objc2::{class, msg_send, rc::{autoreleasepool, Retained}, runtime::{AnyObject, Bool}};
    use objc2_foundation::{NSArray, NSBundle, NSError, NSString, NSURL};
    use std::sync::mpsc::{channel, RecvTimeoutError};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    #[link(name = "NaturalLanguage", kind = "framework")] extern "C" {}
    #[link(name = "Speech", kind = "framework")] extern "C" {}

    struct Words(Retained<AnyObject>);
    // SAFETY: only used while the mutex below is held.
    unsafe impl Send for Words {}
    fn words<R>(f: impl FnOnce(&AnyObject) -> R) -> Option<R> {
        static W: Mutex<Option<Option<Words>>> = Mutex::new(None);
        let mut g = W.lock().ok()?;
        // SAFETY: documented NLEmbedding class method; returns nil when the language is not installed.
        let w = g.get_or_insert_with(|| unsafe { let r: Option<Retained<AnyObject>> = msg_send![class!(NLEmbedding), wordEmbeddingForLanguage: &*NSString::from_str("en")]; r.map(Words) });
        w.as_ref().map(|w| f(&w.0))
    }
    pub fn words_available() -> bool { words(|_| ()).is_some() }
    /// Cosine distance between two English words, about 0.6 related .. 1.2 unrelated. None when a word is unknown.
    pub fn distance(a: &str, b: &str) -> Option<f64> {
        autoreleasepool(|_| words(|w| {
            let (a, b) = (NSString::from_str(a), NSString::from_str(b));
            // SAFETY: documented NLEmbedding methods with their documented types; 0 is the cosine distance.
            unsafe {
                let known = |s: &NSString| -> bool { let r: Bool = msg_send![w, containsString: s]; r.as_bool() };
                if !known(&a) || !known(&b) { return None; }
                let d: f64 = msg_send![w, distanceBetweenString: &*a, andString: &*b, distanceType: 0isize];
                Some(d)
            }
        })?)
    }

    /// macOS stops an app that asks for speech recognition without explaining why, so that text must be in the app.
    fn explained() -> bool { NSBundle::mainBundle().objectForInfoDictionaryKey(&NSString::from_str("NSSpeechRecognitionUsageDescription")).is_some() }
    fn recogniser(lang: &str) -> Option<Retained<AnyObject>> {
        // SAFETY: documented initialisers; both may return nil.
        unsafe {
            let l: Retained<AnyObject> = msg_send![class!(NSLocale), localeWithLocaleIdentifier: &*NSString::from_str(lang)];
            let a: *mut AnyObject = msg_send![class!(SFSpeechRecognizer), alloc];
            let r: *mut AnyObject = msg_send![a, initWithLocale: &*l];
            Retained::from_raw(r)
        }
    }
    pub fn system_speech(lang: &str) -> Speech {
        if !explained() { return Speech::Unavailable; }
        autoreleasepool(|_| {
            let Some(r) = recogniser(lang) else { return Speech::Unavailable };
            // SAFETY: documented property and class method.
            let (local, auth): (Bool, isize) = unsafe { (msg_send![&*r, supportsOnDeviceRecognition], msg_send![class!(SFSpeechRecognizer), authorizationStatus]) };
            match auth { _ if !local.as_bool() => Speech::Unavailable, 3 => Speech::Ready, 0 => Speech::Ask, _ => Speech::Denied }
        })
    }
    /// Let macOS ask the user. Waits for the answer.
    pub fn allow_speech() -> bool {
        if !explained() { return false; }
        let (tx, rx) = channel::<isize>();
        let b = RcBlock::new(move |s: isize| { let _ = tx.send(s); });
        // SAFETY: the handler takes one SFSpeechRecognizerAuthorizationStatus, an NSInteger.
        unsafe { let _: () = msg_send![class!(SFSpeechRecognizer), requestAuthorization: &*b]; }
        rx.recv_timeout(Duration::from_secs(120)).is_ok_and(|s| s == 3)
    }
    /// Words in a short sound file. Refuses to run unless the whole job stays on this Mac.
    pub fn system_transcribe(file: &std::path::Path, lang: &str, go: &dyn Fn() -> bool) -> Result<Vec<Word>> {
        if system_speech(lang) != Speech::Ready { return Err(KeoError::Invalid("macOS has not allowed speech recognition for KEO Studio".into())); }
        let err = |m: String| KeoError::Media(format!("Speech recognition: {m}"));
        autoreleasepool(|_| {
            let r = recogniser(lang).ok_or_else(|| err("this language is not installed".into()))?;
            let (tx, rx) = channel::<std::result::Result<Vec<Word>, String>>();
            let b = RcBlock::new(move |res: *mut AnyObject, e: *mut NSError| {
                // SAFETY: Speech passes a valid result or error, or nil, for the length of this call.
                unsafe {
                    if let Some(res) = res.as_ref() {
                        let last: Bool = msg_send![res, isFinal];
                        if !last.as_bool() { return; }
                        let best: Retained<AnyObject> = msg_send![res, bestTranscription];
                        let seg: Retained<NSArray<AnyObject>> = msg_send![&*best, segments];
                        let _ = tx.send(Ok(seg.iter().map(|s| { let t: Retained<NSString> = msg_send![&*s, substring]; let a: f64 = msg_send![&*s, timestamp]; let d: f64 = msg_send![&*s, duration]; let c: f32 = msg_send![&*s, confidence]; Word { text: t.to_string(), start: a, end: a + d, confidence: c } }).collect()));
                    } else if let Some(e) = e.as_ref() { let _ = tx.send(Err(e.localizedDescription().to_string())); }
                }
            });
            // SAFETY: documented initialisers and setters; every object is held until the task has ended.
            unsafe {
                let q: Retained<AnyObject> = msg_send![class!(NSOperationQueue), new];
                let _: () = msg_send![&*r, setQueue: &*q];
                let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
                let a: *mut AnyObject = msg_send![class!(SFSpeechURLRecognitionRequest), alloc];
                let a: *mut AnyObject = msg_send![a, initWithURL: &*url];
                let req = Retained::from_raw(a).ok_or_else(|| err("the sound could not be opened".into()))?;
                let _: () = msg_send![&*req, setRequiresOnDeviceRecognition: Bool::YES];
                let _: () = msg_send![&*req, setShouldReportPartialResults: Bool::NO];
                let task: Retained<AnyObject> = msg_send![&*r, recognitionTaskWithRequest: &*req, resultHandler: &*b];
                let t = Instant::now();
                loop {
                    match rx.recv_timeout(Duration::from_millis(100)) {
                        // Silence is reported as an error; it simply has no words.
                        Ok(Err(m)) if m.contains("No speech") => return Ok(vec![]),
                        Ok(x) => return x.map_err(err),
                        Err(RecvTimeoutError::Disconnected) => return Ok(vec![]),
                        Err(_) => if !go() || t.elapsed().as_secs() > 180 { let _: () = msg_send![&*task, cancel]; return Err(if t.elapsed().as_secs() > 180 { err("it took too long".into()) } else { KeoError::Cancelled }); }
                    }
                }
            }
        })
    }
}
pub use imp::*;

pub fn speech(lang: &str) -> Speech { let s = system_speech(lang); if s != Speech::Ready && keo_local_ai::speech::available() { Speech::Ready } else { s } }
/// Words in a short sound file.
pub fn transcribe(file: &std::path::Path, lang: &str, go: &dyn Fn() -> bool) -> Result<Vec<Word>> {
    let code = lang.split(['-', '_']).next().unwrap_or("en").to_ascii_lowercase();
    // The larger model the user added knows Indian languages better than the system does.
    let ours = keo_local_ai::speech::Better::ready() && keo_local_ai::speech::INDIAN.contains(&code.as_str());
    if !ours && system_speech(lang) == Speech::Ready { return system_transcribe(file, lang, go); }
    Ok(keo_local_ai::speech::listen(file, Some(&code), false, &|_| go())?.words.into_iter().map(|w| Word { text: w.text, start: w.start, end: w.end, confidence: w.confidence }).collect())
}
