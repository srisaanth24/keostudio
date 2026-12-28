//! AI editing. A model reads the timeline, then changes a draft copy through the same validated commands as the interface.
//! Nothing reaches the user's project until they accept the draft.
mod describe;
mod prompt;
pub use describe::{describe, media, timeline};

use keo_core::{KeoError, Result};
use keo_provider::{Answer, Chat, Stop, Tool, Usage};
use keo_templates::{Decisions, Template};
use keo_timeline::{ops::{self, Scope}, EditCommand, MediaAsset, PlaceMode, Project};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{atomic::AtomicBool, Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode { /// Change anything on the timeline.
    #[default] Edit, /// Change only the selected clips or range.
    Selection, /// Answer questions; no changes.
    Assist, /// Fill a template.
    Template }
#[derive(Debug, Clone, Default)]
pub struct Ask { pub mode: Mode, pub prompt: String, pub clips: Vec<String>, pub range: Option<(i64, i64)>, pub playhead: i64, /// The user agreed to send small preview frames.
    pub frames: bool, pub template: Option<Template>, pub seconds: f64, pub texts: std::collections::BTreeMap<String, String>, pub music: Option<String> }
#[derive(Debug, Clone)]
pub struct Proposal { pub project: Project, pub summary: String, pub changes: Vec<String>, pub usage: Usage, pub model: String, pub frames_sent: usize }

/// What the application does on behalf of the model.
pub trait Host {
    fn analysis(&self, p: &Project, media: &str) -> Result<Value>;
    /// Small JPEG pictures of timeline frames.
    fn frames(&self, p: &Project, frames: &[i64]) -> Result<Vec<Vec<u8>>>;
    fn media_frames(&self, p: &Project, media: &str, seconds: &[f64]) -> Result<Vec<Vec<u8>>>;
    fn beats(&self, p: &Project, media: &str) -> Result<Value>;
    /// Silent parts of a clip in timeline frames.
    fn silence(&self, p: &Project, clip: &str) -> Result<Value>;
    fn sound(&self, id: &str) -> Result<MediaAsset>;
    fn library(&self, kind: &str) -> Value;
    fn progress(&self, text: &str);
}
const TURNS: usize = 30;

fn tools(a: &Ask) -> Vec<Tool> {
    let t = |name: &str, description: &str, schema: Value| Tool { name: name.into(), description: description.into(), schema };
    let obj = |p: Value, r: Value| json!({"type": "object", "properties": p, "required": r});
    let mut v = vec![
        t("get_timeline", "Read the current draft timeline: tracks, clips with ids, times in frames, effects, colour and text. Use from/to to read part of a long timeline in full.", obj(json!({"from": {"type": "integer"}, "to": {"type": "integer"}}), json!([]))),
        t("list_library", "List what can be used in edits, with ids and parameters.", obj(json!({"kind": {"type": "string", "enum": ["effects", "filters", "transitions", "animations", "text_styles", "elements", "graphics", "sounds", "fonts", "looks"]}}), json!(["kind"]))),
        t("analyze_media", "Measure a video or photo on this computer: shots with start and end in seconds, motion, brightness, sharpness, faces and the moment of most movement.", obj(json!({"media_id": {"type": "string"}}), json!(["media_id"]))),
        t("detect_beats", "Find the tempo and beat times in seconds of an audio or video file.", obj(json!({"media_id": {"type": "string"}}), json!(["media_id"]))),
        t("find_silence", "Find silent parts of a clip as timeline frame ranges.", obj(json!({"clip_id": {"type": "string"}}), json!(["clip_id"]))),
    ];
    if a.frames {
        v.push(t("view_frames", "Look at up to 6 frames of the draft timeline.", obj(json!({"frames": {"type": "array", "items": {"type": "integer"}, "maxItems": 6}}), json!(["frames"]))));
        v.push(t("view_media", "Look at up to 6 moments of a source file.", obj(json!({"media_id": {"type": "string"}, "seconds": {"type": "array", "items": {"type": "number"}, "maxItems": 6}}), json!(["media_id", "seconds"]))));
    }
    if a.mode == Mode::Template { v.push(t("submit_plan", "Build the edit from your shot list. Titles, look, transitions, music and sound effects come from the template. Call again to replace the plan.", schema::<Decisions>())); }
    if a.mode != Mode::Assist {
        let mut s = schema::<Batch>();
        s["description"] = "Commands run in order. If one fails, the earlier ones stay and the rest are skipped.".into();
        v.push(t("apply_edits", "Change the draft timeline. Returns the ids of new clips and tracks. Times are timeline frames.", s));
        v.push(t("add_sound", "Place a built-in music bed, sound effect or ambience on an audio track.", obj(json!({"sound": {"type": "string", "description": "Id from list_library sounds"}, "start": {"type": "integer"}, "duration": {"type": "integer"}, "volume_db": {"type": "number"}}), json!(["sound", "start"]))));
    }
    v
}
#[derive(Deserialize, schemars::JsonSchema)]
#[allow(dead_code)]
struct Batch { commands: Vec<EditCommand> }
fn schema<T: schemars::JsonSchema>() -> Value { let mut v = serde_json::to_value(schemars::schema_for!(T)).unwrap_or_default(); if let Some(o) = v.as_object_mut() { o.remove("$schema"); o.remove("title"); } v }

struct Draft<'a> { p: Project, original: &'a Project, a: &'a Ask, host: &'a dyn Host, scope: Option<Scope>, changes: Vec<String>, frames: usize }
impl Draft<'_> {
    fn edit(&mut self, c: EditCommand) -> Result<Value> {
        let text = describe(&self.p, &c);
        let (p, o) = match &mut self.scope { Some(s) => ops::apply_scoped(&self.p, &c, s)?, None => ops::apply(&self.p, std::slice::from_ref(&c))? };
        self.p = p;
        self.changes.push(text);
        Ok(if o.message.is_empty() { json!({"created": o.created}) } else { json!({"created": o.created, "note": o.message}) })
    }
    fn run(&mut self, name: &str, v: Value) -> Result<(String, Vec<Vec<u8>>)> {
        let id = |k: &str| v[k].as_str().map(str::to_string).ok_or_else(|| KeoError::Invalid(format!("{k} is missing")));
        let text = |v: Value| Ok((v.to_string(), vec![]));
        match name {
            "get_timeline" => { self.host.progress("Reading the timeline"); text(timeline(&self.p, v["from"].as_i64().zip(v["to"].as_i64()))) }
            "list_library" => text(self.host.library(&id("kind")?)),
            "analyze_media" => { let m = id("media_id")?; self.host.progress(&format!("Analysing {}", self.p.media(&m).map(|m| m.name.as_str()).unwrap_or("footage"))); text(self.host.analysis(&self.p, &m)?) }
            "detect_beats" => { self.host.progress("Finding the beat"); text(self.host.beats(&self.p, &id("media_id")?)?) }
            "find_silence" => { self.host.progress("Finding silence"); text(self.host.silence(&self.p, &id("clip_id")?)?) }
            "view_frames" if self.a.frames => {
                self.host.progress("Looking at the draft");
                let f: Vec<i64> = v["frames"].as_array().into_iter().flatten().filter_map(|x| x.as_i64()).take(6).collect();
                let i = self.host.frames(&self.p, &f)?; self.frames += i.len();
                Ok((format!("Frames {f:?}"), i))
            }
            "view_media" if self.a.frames => {
                self.host.progress("Looking at footage");
                let f: Vec<f64> = v["seconds"].as_array().into_iter().flatten().filter_map(|x| x.as_f64()).take(6).collect();
                let i = self.host.media_frames(&self.p, &id("media_id")?, &f)?; self.frames += i.len();
                Ok((format!("Seconds {f:?}"), i))
            }
            "submit_plan" if self.a.mode == Mode::Template => {
                self.host.progress("Building the edit");
                let t = self.a.template.as_ref().ok_or_else(|| KeoError::Invalid("No template".into()))?;
                let mut d: Decisions = serde_json::from_value(v).map_err(|e| KeoError::Invalid(e.to_string()))?;
                // Words the user typed always win.
                for (k, x) in &self.a.texts { d.texts.insert(k.clone(), x.clone()); }
                let b = keo_templates::build(self.original, t, &d, self.a.music.as_deref(), &|s| self.host.sound(s))?;
                self.p = b.project;
                self.changes = vec![format!("Built \"{}\" with {} shots", t.name, d.shots.len())];
                self.changes.extend(b.notes.clone());
                text(json!({"clips": b.clips, "seconds": self.p.settings.fps.secs(self.p.seq().duration() as f64), "notes": b.notes}))
            }
            "apply_edits" if self.a.mode != Mode::Assist => {
                let list = v["commands"].as_array().ok_or_else(|| KeoError::Invalid("commands must be a list".into()))?;
                self.host.progress("Editing");
                let mut out = vec![];
                for (i, c) in list.iter().enumerate() {
                    let r = serde_json::from_value::<EditCommand>(c.clone()).map_err(|e| KeoError::Invalid(e.to_string())).and_then(|c| if private(&c) { Err(KeoError::Invalid("That operation is not available".into())) } else { self.edit(c) });
                    match r { Ok(v) => out.push(v), Err(e) => return Err(KeoError::Invalid(format!("Command {i} failed: {e}. Results of the {i} before it: {}", json!(out)))) }
                }
                text(json!(out))
            }
            "add_sound" if self.a.mode != Mode::Assist => {
                let s = id("sound")?;
                let m = self.host.sound(&s)?;
                let m = match self.p.media.iter().find(|x| x.path == m.path) { Some(x) => x.clone(), None => { self.p = ops::apply(&self.p, &[EditCommand::AddMedia { asset: Box::new(m.clone()) }])?.0; m } };
                let len = self.p.settings.fps.frame(m.duration);
                let r = self.edit(EditCommand::AddClip { media_id: m.id, track_id: None, start: v["start"].as_i64().unwrap_or(0), duration: Some(v["duration"].as_i64().unwrap_or(len).clamp(1, len)), source_in: Some(0), mode: PlaceMode::Overwrite })?;
                if let (Some(db), Some(c)) = (v["volume_db"].as_f64(), r["created"][0].as_str()) { self.edit(EditCommand::SetProperty { clip_id: c.into(), property: "audio.volume_db".into(), value: db, frame: None })?; }
                text(r)
            }
            _ => Err(KeoError::Invalid(format!("There is no tool called {name}"))),
        }
    }
}
/// Commands the application keeps for itself.
pub fn private(c: &EditCommand) -> bool { use EditCommand::*; matches!(c, AddMedia { .. } | UpdateMedia { .. } | RemoveMedia { .. } | DuplicateMedia { .. } | MergeMedia { .. } | TagMedia { .. } | UpdateTag { .. } | RemoveTag { .. } | AddCollection { .. } | UpdateCollection { .. } | RemoveCollection { .. } | AddSubclips { .. } | UpdateSubclip { .. } | RemoveSubclips { .. } | ReplaceMedia { .. } | AddBin { .. } | UpdateBin { .. } | RemoveBin { .. } | SetProject { .. } | OpenSequence { .. } | PasteClips { .. } | SetTracking { .. } | PutClip { .. }) }

/// The shape of `{"commands": [...]}`, for tools that take edits.
pub fn commands() -> Value { schema::<Batch>() }
pub fn system() -> &'static str { prompt::SYSTEM }
pub fn toolbox(a: &Ask) -> Vec<Tool> { tools(a) }
/// Work with the model until it is finished. The input project is never changed.
pub fn run(chat: &mut dyn Chat, host: &dyn Host, p: &Project, a: &Ask, cancel: &Arc<AtomicBool>) -> Result<Proposal> {
    let mut d = Draft { p: p.clone(), original: p, a, host, scope: (a.mode == Mode::Selection).then(|| Scope { clips: a.clips.clone(), range: a.range }), changes: vec![], frames: 0 };
    chat.ask(&prompt::first(p, a), vec![]);
    let (mut usage, mut summary, mut model, mut failures) = (Usage::default(), String::new(), String::new(), 0);
    for turn in 0..TURNS {
        host.progress(if turn == 0 { "Thinking" } else { "Reviewing" });
        let r = chat.next(cancel)?;
        usage.add(r.usage);
        model = r.model;
        if !r.text.trim().is_empty() { summary = r.text.trim().to_string(); }
        match r.stop {
            Stop::Done => return Ok(Proposal { project: d.p, summary, changes: d.changes, usage, model, frames_sent: d.frames }),
            Stop::Refused(m) => return Err(KeoError::Provider(format!("{m} Nothing was changed."))),
            Stop::Length => return Err(KeoError::Provider("The answer was cut off before it was finished. Nothing was changed; try a smaller request.".into())),
            Stop::Tools => {
                let mut out = vec![];
                for c in r.calls {
                    let x = c.input.map_err(|e| KeoError::Invalid(format!("The input was not valid JSON: {e}"))).and_then(|v| d.run(&c.name, v));
                    out.push(match x { Ok((text, images)) => { failures = 0; Answer { id: c.id, text, images, error: false } } Err(KeoError::Cancelled) => return Err(KeoError::Cancelled), Err(e) => { failures += 1; Answer { id: c.id, text: e.to_string(), images: vec![], error: true } } });
                }
                if failures > 8 { return Err(KeoError::Provider("The model kept sending edits that do not work. Nothing was changed.".into())); }
                chat.answer(out);
            }
        }
    }
    if d.changes.is_empty() { return Err(KeoError::Provider("The model did not finish in time. Nothing was changed.".into())); }
    Ok(Proposal { project: d.p, summary: format!("{summary}\n\nStopped after {TURNS} steps; the draft shows what was done so far.").trim().into(), changes: d.changes, usage, model, frames_sent: d.frames })
}
