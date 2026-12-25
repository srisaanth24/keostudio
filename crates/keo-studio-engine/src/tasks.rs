//! Work that runs in the background and can be stopped.
use keo_core::{new_id, now_ms, KeoError, Result};
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};

#[derive(Debug, Clone, Serialize)]
pub struct Task { pub id: String, pub kind: String, pub title: String, pub progress: f64, pub note: String, /// running, done, failed or cancelled
    pub state: String, pub error: String, pub result: Value, pub started: i64, pub paused: bool, #[serde(skip)] stop: Arc<AtomicBool>, #[serde(skip)] pause: Arc<AtomicBool> }
type Hook = Arc<dyn Fn(f64) -> bool + Send + Sync>;
#[derive(Clone)]
pub struct Ctx { pub id: String, pub stop: Arc<AtomicBool>, pause: Arc<AtomicBool>, /// Work that belongs to another list, such as the import queue, reports there.
    hook: Option<Hook>, /// Uses its own lane, so pausing it never holds up a tool the user starts.
    background: bool }
fn all() -> &'static Mutex<Vec<Task>> { static T: OnceLock<Mutex<Vec<Task>>> = OnceLock::new(); T.get_or_init(Default::default) }
/// Heavy decoding jobs take turns so the computer stays responsive.
static HEAVY: Mutex<()> = Mutex::new(());
/// Proxies are made on their own, so work the user asked for never waits for them.
static QUIET: Mutex<()> = Mutex::new(());
/// Media analysis, which can be paused for a long time.
static STUDY: Mutex<()> = Mutex::new(());

impl Ctx {
    fn with(&self, f: impl FnOnce(&mut Task)) { if let Some(t) = all().lock().iter_mut().find(|t| t.id == self.id) { f(t); } }
    /// Report progress from 0 to 1. Returns false once stopped.
    pub fn progress(&self, v: f64) -> bool { if let Some(h) = &self.hook { return h(v); } self.with(|t| t.progress = v.clamp(0.0, 1.0)); self.hold(); !self.stopped() }
    /// Wait while paused.
    fn hold(&self) { while self.pause.load(Relaxed) && !self.stopped() { std::thread::sleep(std::time::Duration::from_millis(80)); } }
    pub fn hooked(stop: Arc<AtomicBool>, hook: Hook) -> Self { Self { id: String::new(), stop, pause: Default::default(), hook: Some(hook), background: true } }
    pub fn in_background(&self) -> Self { Self { background: true, ..self.clone() } }
    pub fn note(&self, s: &str) { self.with(|t| t.note = s.into()); }
    pub fn stopped(&self) -> bool { self.stop.load(Relaxed) }
    pub fn check(&self) -> Result<()> { self.hold(); if self.stopped() { Err(KeoError::Cancelled) } else { Ok(()) } }
    pub fn heavy<R>(&self, f: impl FnOnce() -> Result<R>) -> Result<R> { self.turn(if self.background { &STUDY } else { &HEAVY }, f) }
    pub fn quiet<R>(&self, f: impl FnOnce() -> Result<R>) -> Result<R> { self.turn(&QUIET, f) }
    fn turn<R>(&self, lane: &'static Mutex<()>, f: impl FnOnce() -> Result<R>) -> Result<R> {
        let g = loop { if let Some(g) = lane.try_lock_for(std::time::Duration::from_millis(100)) { break g; } self.check()?; };
        let r = f(); drop(g); r
    }
}
pub fn spawn(kind: &str, title: &str, f: impl FnOnce(&Ctx) -> Result<Value> + Send + 'static) -> Value {
    let c = Ctx { id: new_id("task"), stop: Default::default(), pause: Default::default(), hook: None, background: false };
    {
        let mut a = all().lock();
        let finished = a.iter().filter(|t| t.state != "running").count();
        if finished > 40 { let i = a.iter().position(|t| t.state != "running").unwrap(); a.remove(i); }
        a.push(Task { id: c.id.clone(), kind: kind.into(), title: title.into(), progress: 0.0, note: String::new(), state: "running".into(), error: String::new(), result: Value::Null, started: now_ms(), paused: false, stop: c.stop.clone(), pause: c.pause.clone() });
    }
    let id = c.id.clone();
    std::thread::Builder::new().name(format!("keo-{kind}")).spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&c))).unwrap_or_else(|_| Err(KeoError::Invalid("This task stopped unexpectedly. Your project was not changed by it.".into())));
        c.with(|t| match r {
            Ok(v) => { t.state = "done".into(); t.progress = 1.0; t.result = v; }
            Err(KeoError::Cancelled) => t.state = "cancelled".into(),
            Err(e) => { t.state = "failed".into(); t.error = e.to_string(); }
        });
    }).expect("task thread");
    json!({ "task": id })
}
pub fn list() -> Vec<Task> { all().lock().clone() }
pub fn cancel(id: &str) { if let Some(t) = all().lock().iter().find(|t| t.id == id) { t.stop.store(true, Relaxed); } }
pub fn pause(id: &str, on: bool) { if let Some(t) = all().lock().iter_mut().find(|t| t.id == id && t.state == "running") { t.pause.store(on, Relaxed); t.paused = on; } }
pub fn dismiss(id: &str) { all().lock().retain(|t| t.id != id || t.state == "running"); }
