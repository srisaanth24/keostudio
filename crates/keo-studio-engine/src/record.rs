//! Recording a voice or the screen into the project. One recording runs at a time.
//! A finished recording is always kept as a file, even when it cannot be added to the timeline.
use crate::{made, media, tasks, tasks::Ctx, view::view, Engine};
use keo_capture::{access, access::Access, mic, screen, Mic, Shot};
use keo_core::{invalid, KeoError, Result};
use keo_timeline::*;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

const FOLDER: &str = "Recordings";
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
struct Plan { /// "voice" or "screen".
    kind: String, /// Microphone name; empty for the usual one.
    mic: String, /// Record the microphone with the screen.
    sound: bool, screen: u32, pointer: bool, clicks: bool, /// Seconds to count down.
    count: f64, /// Play the timeline while speaking, and whether it can be heard.
    play: bool, mute: bool, /// Put the result on the timeline.
    place: bool, start: i64 }
impl Default for Plan { fn default() -> Self { Self { kind: "voice".into(), mic: String::new(), sound: true, screen: 1, pointer: true, clicks: false, count: 3.0, play: true, mute: true, place: true, start: 0 } } }
#[derive(Clone, Serialize)]
pub struct Now { pub task: String, pub kind: String, /// opening, counting, recording or saving.
    pub phase: &'static str, /// Seconds left to count, or seconds recorded.
    pub seconds: f64, pub level: f32, pub sound: bool, #[serde(skip)] stop: Arc<AtomicBool> }
static NOW: Mutex<Option<Now>> = Mutex::new(None);
/// The microphone while its level is shown before recording, and when that was last asked for.
static EAR: Mutex<Option<(String, Mic, Instant)>> = Mutex::new(None);

pub fn status() -> Option<Now> { NOW.lock().clone() }
pub fn going() -> bool { NOW.lock().is_some() }
fn set(phase: &'static str, seconds: f64, level: f32) { if let Some(n) = NOW.lock().as_mut() { n.phase = phase; n.seconds = seconds; n.level = level; } }

pub fn run(e: &'static Engine, cmd: &str, a: &Value) -> Result<Value> {
    Ok(match cmd {
        "record_info" => info(),
        "record_allow" => { if a["what"] == "screen" { access::ask_screen(); } else { access::ask_mic(); } info() }
        "record_level" => level(a["mic"].as_str())?,
        "record_status" => json!(status()),
        "record_start" => start(e, serde_json::from_value(a.clone()).map_err(|e| KeoError::Invalid(e.to_string()))?)?,
        "record_stop" => { if let Some(n) = NOW.lock().as_ref() { n.stop.store(true, Relaxed); } Value::Null }
        "record_cancel" => { if let Some(n) = status() { tasks::cancel(&n.task); } Value::Null }
        _ => return Err(KeoError::NotFound(format!("command {cmd}"))),
    })
}
fn info() -> Value { json!({"mics": mic::inputs(), "screens": screen::screens(), "mic": access::mic(), "screen": access::screen(), "clicks": screen::CLICKS}) }

/// Level of a microphone before recording. It is closed when nobody has asked for two seconds.
fn level(name: Option<&str>) -> Result<Value> {
    let Some(name) = name else { *EAR.lock() = None; return Ok(Value::Null) };
    if going() || access::mic() != Access::Ready { return Ok(json!({"level": 0.0})); }
    let mut ear = EAR.lock();
    if ear.as_ref().is_none_or(|(n, m, _)| n != name || m.problem().is_some()) {
        *ear = None;
        *ear = Some((name.into(), Mic::open(Some(name), None)?, Instant::now()));
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_millis(400));
            let mut e = EAR.lock();
            match e.as_ref() { Some((_, _, t)) if t.elapsed() < Duration::from_secs(2) => {} _ => { *e = None; return; } }
        });
    }
    let (_, m, t) = ear.as_mut().unwrap();
    *t = Instant::now();
    Ok(json!({"level": m.level()}))
}

fn start(e: &'static Engine, o: Plan) -> Result<Value> {
    let voice = o.kind != "screen";
    if voice || o.sound { if access::mic() != Access::Ready { return invalid("KEO Studio is not allowed to use the microphone yet"); } }
    if !voice && access::screen() != Access::Ready { return invalid("KEO Studio is not allowed to record the screen yet"); }
    e.with(|p| if p.draft.is_some() { invalid("Accept or reject the AI draft before recording") } else if p.ai { invalid("The AI is working on this timeline. Stop it first.") } else { Ok(()) })?;
    let stop = Arc::new(AtomicBool::new(false));
    {
        let mut n = NOW.lock();
        if n.is_some() { return invalid("A recording is already running"); }
        *n = Some(Now { task: String::new(), kind: o.kind.clone(), phase: "opening", seconds: 0.0, level: 0.0, sound: voice || o.sound, stop: stop.clone() });
    }
    *EAR.lock() = None;
    let v = tasks::spawn("record", if voice { "Recording your voice" } else { "Recording the screen" }, move |c| {
        /// Whatever happens, the app is ready to record again.
        struct Free;
        impl Drop for Free { fn drop(&mut self) { *NOW.lock() = None; } }
        let _free = Free;
        if let Some(n) = NOW.lock().as_mut() { n.task = c.id.clone(); }
        if voice { record_voice(e, &o, c, &stop) } else { record_screen(e, &o, c, &stop) }
    });
    Ok(v)
}

/// Count down. Stopping here means nothing is recorded.
fn count(o: &Plan, c: &Ctx, stop: &AtomicBool, level: &dyn Fn() -> f32) -> Result<()> {
    let end = Instant::now() + Duration::from_secs_f64(o.count.clamp(0.0, 10.0));
    while Instant::now() < end {
        c.check()?;
        if stop.load(Relaxed) { return Err(KeoError::Cancelled); }
        set("counting", (end - Instant::now()).as_secs_f64(), level());
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}
/// Wait until the user stops, or something ends the recording. Returns the reason in that case.
fn hold(c: &Ctx, stop: &AtomicBool, m: Option<&Mic>, mut ended: impl FnMut() -> bool) -> Result<Option<String>> {
    let from = Instant::now();
    loop {
        c.check()?;
        if stop.load(Relaxed) { return Ok(None); }
        if let Some(p) = m.and_then(|m| m.problem()) { return Ok(Some(p)); }
        if ended() { return Ok(Some("The screen recorder stopped by itself".into())); }
        if from.elapsed().as_secs() >= keo_capture::LONGEST { return Ok(Some("Recordings can be up to three hours long".into())); }
        set("recording", from.elapsed().as_secs_f64(), m.map(|m| m.level()).unwrap_or(0.0));
        std::thread::sleep(Duration::from_millis(25));
    }
}
/// Files of a recording that is thrown away or could not be made.
struct Scraps(Vec<PathBuf>);
impl Drop for Scraps { fn drop(&mut self) { for f in &self.0 { let _ = std::fs::remove_file(f); } } }

fn record_voice(e: &'static Engine, o: &Plan, c: &Ctx, stop: &AtomicBool) -> Result<Value> {
    let file = made(FOLDER, "Voice recording", "wav")?;
    let mut scraps = Scraps(vec![file.clone()]);
    let mut m = Mic::open(Some(&o.mic), Some(&file))?;
    media::source::close(false);
    let _ = e.with(|p| { p.show(); Ok(()) });
    count(o, c, stop, &|| m.level())?;
    let lead = Lead::start(o);
    let at = lead.at;
    m.keep();
    let why = hold(c, stop, Some(&m), || false)?;
    drop(lead);
    set("saving", 0.0, 0.0);
    let take = m.stop();
    if take.as_ref().is_ok_and(|t| t.seconds < 0.15) { return invalid("That recording was too short to keep"); }
    scraps.0.clear();
    let quiet = take.as_ref().is_ok_and(|t| t.loudest < 0.0005);
    keep(e, "Record voice", &file, None, o.place.then_some(at), true, if quiet { Some("The microphone sent silence. Check that it is on and allowed, then record again.".into()) } else { why })
}
/// The timeline playing along while someone speaks. Ending it puts the playhead back.
struct Lead { at: i64, from: i64, range: Option<(i64, i64)>, on: bool }
impl Lead {
    fn start(o: &Plan) -> Self {
        let from = o.start.max(0);
        view().play(false);
        view().seek(from);
        let (range, ends) = view().with(|w| { w.stop_at = None; (w.loop_range.take(), w.ends) });
        let mut at = from;
        let on = o.play && from < ends - 1;
        if on {
            view().play(true);
            let pos = || view().want.lock().play.as_ref().map(|p| p.position());
            if o.mute { view().with(|w| if let Some(p) = &w.play { p.set_volume(0.0); }); }
            // The sound card takes a moment to start. Keep the voice from the frame that is really showing.
            let t = Instant::now();
            while t.elapsed() < Duration::from_millis(4000) { match pos() { Some(p) if p <= from as f64 + 0.01 => std::thread::sleep(Duration::from_millis(2)), Some(p) => { at = p.round() as i64; break; } None => break } }
        }
        Self { at, from, range, on }
    }
}
impl Drop for Lead { fn drop(&mut self) { view().play(false); let r = self.range; view().with(|w| w.loop_range = r); if self.on { view().seek(self.from); } } }

fn record_screen(e: &'static Engine, o: &Plan, c: &Ctx, stop: &AtomicBool) -> Result<Value> {
    let ext = if cfg!(target_os = "macos") && !keo_capture::pretend() { "mov" } else { "mp4" };
    let out = made(FOLDER, "Screen recording", ext)?;
    // With sound, the two halves are recorded side by side and joined at the end.
    let picture = if o.sound { made(FOLDER, "Unfinished picture", ext)? } else { out.clone() };
    let sound = made(FOLDER, "Unfinished sound", "wav")?;
    let mut scraps = Scraps(vec![picture.clone(), sound.clone()]);
    let mut m = if o.sound { Some(Mic::open(Some(&o.mic), Some(&sound))?) } else { None };
    view().play(false);
    count(o, c, stop, &|| m.as_ref().map(|m| m.level()).unwrap_or(0.0))?;
    let heard = Instant::now();
    if let Some(m) = &m { m.keep(); }
    let mut shot = Shot::start(&picture, screen::Look { screen: o.screen, pointer: o.pointer, clicks: o.clicks })?;
    let why = hold(c, stop, m.as_ref(), || shot.ended())?;
    set("saving", 0.0, 0.0);
    let early = shot.ended();
    let asked = shot.stop()?;
    let take = m.as_mut().map(|m| m.stop());
    // From here the picture is worth keeping, whatever goes wrong.
    scraps.0.retain(|f| *f != picture);
    let lost = |x: KeoError| KeoError::Invalid(format!("The recording is in {}, but it could not be read: {x}", picture.display()));
    let mut a = keo_project::asset(&picture.to_string_lossy()).map_err(lost)?;
    let mut why = why;
    if let Some(t) = take {
        // The picture ends the moment it was asked to, so its length tells when it began.
        let began = (asked - heard).as_secs_f64() - a.duration;
        let late = if early { 0.0 } else { -began };
        match t.and_then(|t| screen::join(&picture, &sound, late, &out).map(|_| t)) {
            Ok(t) => { let _ = std::fs::remove_file(&picture); if t.loudest < 0.0005 { why = Some("The microphone sent silence. Check that it is on and allowed.".into()); } }
            Err(x) => { std::fs::rename(&picture, &out)?; why = Some(format!("The sound could not be added: {x}")); }
        }
        a = keo_project::asset(&out.to_string_lossy())?;
    }
    keep(e, "Record screen", &out, Some(steady(a)), o.place.then_some(o.start), false, why)
}
/// A still screen gives few pictures, so the average rate says little. Use the rate it can reach, so movement stays smooth.
fn steady(mut a: MediaAsset) -> MediaAsset { if a.fps < 59.0 { a.fps = if a.fps > 31.0 || cfg!(target_os = "macos") && !keo_capture::pretend() { 60.0 } else { 30.0 }; } a }

/// Add a finished recording to the project. The file stays on disk when that is not possible.
fn keep(e: &Engine, label: &str, file: &Path, asset: Option<MediaAsset>, start: Option<i64>, voice: bool, why: Option<String>) -> Result<Value> {
    let r = (|| { let a = match asset { Some(a) => a, None => keo_project::asset(&file.to_string_lossy())? }; let id = a.id.clone(); let clip = e.commit(label, "", |p| place(p, &a, start, voice))?; Ok::<_, KeoError>((id, clip)) })();
    match r {
        Ok((id, clip)) => Ok(json!({"media": id, "clip": clip, "path": file, "warn": why})),
        Err(x) => Err(KeoError::Invalid(format!("The recording is safe in {}, but it could not be added to the project: {x}", file.display()))),
    }
}
/// Add media, and a clip on a track that is free there, so nothing already on the timeline is covered up or cut.
pub(crate) fn place(p: &Project, a: &MediaAsset, start: Option<i64>, voice: bool) -> Result<(Project, Option<String>)> {
    let (q, _) = ops::apply(p, &[EditCommand::AddMedia { asset: Box::new(a.clone()) }])?;
    let Some(start) = start else { return Ok((q, None)) };
    let kind = if a.kind == MediaKind::Audio { TrackKind::Audio } else { TrackKind::Video };
    let end = start + q.settings.fps.frame(a.duration).max(1);
    let free = q.seq().tracks.iter().find(|t| t.kind == kind && !t.locked && !t.hidden && !t.muted && !t.clips.iter().any(|c| c.start < end && c.end() > start)).map(|t| t.id.clone());
    let (q, track) = match free { Some(t) => (q, t), None => { let (q, o) = ops::apply(&q, &[EditCommand::AddTrack { kind, name: None, index: None }])?; let t = o.created[0].clone(); (q, t) } };
    let (mut q, o) = ops::apply(&q, &[EditCommand::AddClip { media_id: a.id.clone(), track_id: Some(track), start, duration: None, source_in: None, mode: PlaceMode::Overwrite }])?;
    let id = o.created.first().cloned();
    if voice { if let Some(c) = q.seq_mut().tracks.iter_mut().flat_map(|t| &mut t.clips).find(|c| Some(&c.id) == id.as_ref()) { c.audio.is_voice = true; } }
    Ok((q, id))
}
