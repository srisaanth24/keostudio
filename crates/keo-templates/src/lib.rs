//! Edit templates: structured descriptions of a style that adapt to any footage and build a normal, editable timeline.
//! See docs/template-format.md for the file format.
mod build;
mod decide;
pub mod library;
pub use build::{build, Built};
pub use decide::{decide, Footage, Request};

use keo_core::{invalid, Rational, Result};
use keo_timeline::{command::{CameraMove, GradePatch, SpeedPoint}, Fit, ShapeProps, TextProps};
use keo_transitions::Direction;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FORMAT: u32 = 1;
pub const CATEGORIES: [&str; 20] = ["Cinematic Documentary", "Travel Films", "YouTube Videos", "Instagram Reels", "YouTube Shorts", "Product Advertisements", "Commercial Videos", "Podcast Editing", "Gaming Videos", "Anime Edits", "Music Videos", "Wedding Films", "Fashion Videos", "Corporate Videos", "Cinematic Trailers", "Storytelling Videos", "Educational Videos", "Automotive Videos", "Fitness Videos", "Social Media Promotions"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status { #[default] Draft, Published, Deprecated }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Template {
    pub format: u32,
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub version: String,
    pub min_app_version: String,
    #[serde(default)] pub status: Status,
    #[serde(default)] pub author: String,
    pub width: u32,
    pub height: u32,
    pub fps: Rational,
    /// Default length in seconds.
    pub seconds: f64,
    #[serde(default)] pub tracks: Vec<TrackDef>,
    #[serde(default)] pub placement: Placement,
    pub sections: Vec<Section>,
    #[serde(default)] pub look: Look,
    #[serde(default)] pub titles: Vec<Title>,
    #[serde(default)] pub elements: Vec<Graphic>,
    #[serde(default)] pub captions: Captions,
    #[serde(default)] pub audio: Audio,
    #[serde(default)] pub slots: Vec<Slot>,
    #[serde(default)] pub ai_instructions: String,
    /// Preview pictures added by the creator.
    #[serde(default)] pub previews: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role { Footage, Look, Graphics, Titles, Music, Sfx, Ambience }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackDef { pub role: Role, pub name: String, #[serde(default)] pub volume_db: f64, #[serde(default)] pub ducking_db: f64 }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode { /// Pick the best moments.
    #[default] Highlights, /// Keep talking footage whole and in order.
    Full }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Order { #[default] Story, Energy }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Placement { pub mode: Mode, pub order: Order, pub fit: Fit, pub sync_to_beat: bool, pub keep_audio: bool, pub remove_silence: bool, /// Alternate a closer framing at cuts in talking footage; 0 is off.
    pub punch_in: f64 }
impl Default for Placement { fn default() -> Self { Self { mode: Mode::Highlights, order: Order::Story, fit: Fit::Cover, sync_to_beat: true, keep_audio: false, remove_silence: false, punch_in: 0.0 } } }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pick { #[default] Any, Calm, Active, Bright, Dark, Faces }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Section {
    pub id: String,
    pub name: String,
    /// Part of the total length, relative to the other sections.
    pub share: f64,
    /// Shortest and longest shot in seconds.
    pub shot: [f64; 2],
    pub pick: Pick,
    /// Used in turn at the cuts of this section.
    pub transitions: Vec<Cut>,
    /// Put a transition on every n-th cut; the others are plain cuts.
    pub transition_every: u32,
    pub cameras: Vec<CameraMove>,
    pub camera_amount: f64,
    pub motion_blur: f64,
    /// Constant playback rate.
    pub speed: f64,
    /// Variable playback rate; overrides `speed`.
    pub speed_ramp: Vec<SpeedPoint>,
    pub effects: Vec<Fx>,
    pub grade: GradePatch,
}
impl Default for Section { fn default() -> Self { Self { id: "main".into(), name: "Main".into(), share: 1.0, shot: [2.0, 4.0], pick: Pick::Any, transitions: vec![], transition_every: 1, cameras: vec![], camera_amount: 0.12, motion_blur: 0.0, speed: 1.0, speed_ramp: vec![], effects: vec![], grade: Default::default() } } }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Cut { /// Transition id.
    pub kind: String, pub seconds: f64, #[serde(default)] pub direction: Direction, #[serde(default = "one")] pub intensity: f64 }
fn one() -> f64 { 1.0 }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Fx { pub effect: String, #[serde(default)] pub params: BTreeMap<String, f64>, /// Use on every n-th shot; 0 and 1 mean all.
    #[serde(default)] pub every: u32 }
/// Colour and finishing for the whole edit, placed on an adjustment layer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look { pub grade: GradePatch, pub effects: Vec<Fx>, pub fade_in: f64, pub fade_out: f64 }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Moment { /// Section id.
    pub section: String, /// Seconds after the section starts, or before it ends when negative.
    #[serde(default)] pub offset: f64, /// Length; 0 lasts until the section ends.
    #[serde(default)] pub seconds: f64, /// Offset from the centre, in 1080ths of the shorter side.
    #[serde(default)] pub x: f64, #[serde(default)] pub y: f64 }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Title { pub slot: String, #[serde(flatten)] pub at: Moment, pub text: TextProps }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Graphic { #[serde(flatten)] pub at: Moment, pub shape: ShapeProps }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Captions { pub text: TextProps, pub y: f64, pub words: u32 }
impl Default for Captions { fn default() -> Self { Self { text: TextProps { size: 58.0, background: Some("#000000".into()), background_opacity: 0.6, wrap_width: 1300.0, ..Default::default() }, y: 390.0, words: 8 } } }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Audio { /// Built-in sound id.
    pub music: Option<String>, pub music_db: f64, pub fade_in: f64, pub fade_out: f64, pub ambience: Option<String>, pub ambience_db: f64, pub clip_db: f64, /// Treat footage sound as speech: clean it and lower music beneath it.
    pub voice: bool, pub noise_reduction: f64, pub sfx: Vec<Sfx> }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sfx { pub sound: String, /// "transition", "title" or a section id.
    pub at: String, #[serde(default)] pub every: u32, #[serde(default)] pub offset: f64, #[serde(default)] pub db: f64 }
/// Words the user can fill in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Slot { pub id: String, pub label: String, pub default: String }

/// Which moments go where. Written by the local planner or by an AI model; the builder does the editing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Decisions {
    /// Words for the template's text slots, by slot id. An empty string leaves that title out.
    #[serde(default)] pub texts: BTreeMap<String, String>,
    /// Shots in timeline order.
    pub shots: Vec<Shot>,
    /// Short explanation of the choices for the user.
    #[serde(default)] pub notes: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Shot {
    /// Template section id; its style is used for this shot.
    pub section: String,
    pub media_id: String,
    /// Where to start in the source, in seconds. Use 0 for photos.
    #[serde(default)] pub start: f64,
    /// Length on the timeline in seconds.
    pub seconds: f64,
    /// Replaces the section's transition into this shot. Use kind "cut" for a plain cut.
    #[serde(default)] pub transition: Option<Cut>,
    #[serde(default)] pub camera: Option<CameraMove>,
}

impl Template {
    pub fn section(&self, id: &str) -> Option<&Section> { self.sections.iter().find(|s| s.id == id) }
    /// Check everything that can be checked without footage.
    pub fn validate(&self) -> Result<()> {
        let bad = |m: String| invalid(format!("Template \"{}\": {m}", self.name));
        if self.format != FORMAT { return bad(format!("format {} is not supported", self.format)); }
        if self.id.is_empty() || !self.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') { return bad("the id may only use a-z, 0-9 and -".into()); }
        if self.name.trim().is_empty() { return bad("it needs a name".into()); }
        if version(&self.version).is_none() || version(&self.min_app_version).is_none() { return bad("versions look like 1.0.0".into()); }
        if version(&self.min_app_version) > version(env!("CARGO_PKG_VERSION")) { return bad(format!("it needs KEO Studio {} or newer", self.min_app_version)); }
        if !CATEGORIES.contains(&self.category.as_str()) { return bad(format!("unknown category {}", self.category)); }
        if !self.fps.valid() || !(64..=8192).contains(&self.width) || !(64..=8192).contains(&self.height) { return bad("the size or frame rate is not usable".into()); }
        if !(1.0..=36000.0).contains(&self.seconds) { return bad("the length must be at least one second".into()); }
        if self.sections.is_empty() { return bad("it needs at least one section".into()); }
        let mut ids = std::collections::HashSet::new();
        for s in &self.sections {
            if !ids.insert(&s.id) { return bad(format!("two sections are called {}", s.id)); }
            if s.share <= 0.0 || s.shot[0] < 0.1 || s.shot[1] < s.shot[0] { return bad(format!("section {} has an unusable share or shot length", s.name)); }
            if !(0.05..=20.0).contains(&s.speed) || s.speed_ramp.iter().any(|p| !(0.05..=20.0).contains(&p.speed)) { return bad(format!("section {} has an unusable speed", s.name)); }
            for c in &s.transitions { if c.kind != "cut" && keo_transitions::get(&c.kind).is_none() { return bad(format!("unknown transition {}", c.kind)); } }
            check_fx(&s.effects).or_else(|e| bad(e.to_string()))?;
        }
        check_fx(&self.look.effects).or_else(|e| bad(e.to_string()))?;
        for m in self.titles.iter().map(|t| &t.at).chain(self.elements.iter().map(|e| &e.at)) { if self.section(&m.section).is_none() { return bad(format!("a title or element refers to missing section {}", m.section)); } }
        for t in &self.titles { if !self.slots.iter().any(|s| s.id == t.slot) { return bad(format!("title refers to missing text slot {}", t.slot)); } }
        Ok(())
    }
}
fn check_fx(f: &[Fx]) -> Result<()> { for e in f { keo_effects::EffectInstance::new(&e.effect, &e.params)?; } Ok(()) }
pub fn version(v: &str) -> Option<(u32, u32, u32)> { let mut i = v.split('.').map(|x| x.parse().ok()); let r = (i.next()??, i.next()??, i.next()??); if i.next().is_some() { None } else { Some(r) } }
