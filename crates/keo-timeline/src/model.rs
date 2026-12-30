use keo_core::{new_id, Id, KeoError, Rational, Result};
use keo_effects::EffectInstance;
use keo_keyframes::Param;
use keo_transitions::{animation::Animation, Transition};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// 2 added nested folders, tags, collections, subclips and image sequences. Version 1 files still open.
pub const PROJECT_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub format_version: u32,
    pub id: Id,
    pub name: String,
    pub settings: ProjectSettings,
    pub media: Vec<MediaAsset>,
    #[serde(default)]
    pub bins: Vec<Bin>,
    #[serde(default)]
    pub tags: Vec<MediaTag>,
    #[serde(default)]
    pub collections: Vec<Collection>,
    #[serde(default)]
    pub subclips: Vec<Subclip>,
    pub sequences: Vec<Sequence>,
    pub active_sequence: Id,
    #[serde(default)]
    pub template: Option<TemplateRef>,
    #[serde(default)]
    pub export: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectSettings {
    pub width: u32,
    pub height: u32,
    pub fps: Rational,
    #[serde(default = "rate")]
    pub sample_rate: u32,
    #[serde(default = "black")]
    pub background: String,
}
fn rate() -> u32 { 48000 }
fn black() -> String { "#000000".into() }
impl Default for ProjectSettings {
    fn default() -> Self { Self { width: 1920, height: 1080, fps: Rational::new(30, 1), sample_rate: 48000, background: black() } }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateRef { pub id: String, pub name: String, pub version: String }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bin { pub id: Id, pub name: String, /// The folder this one is inside.
    #[serde(default)] pub parent: Option<Id> }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaTag { pub id: Id, pub name: String, #[serde(default)] pub color: String }

/// A named set of references to media. It never copies files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    pub id: Id,
    pub name: String,
    #[serde(default)] pub description: String,
    #[serde(default)] pub color: String,
    /// Chosen by hand, in order. Unused by smart collections.
    #[serde(default)] pub items: Vec<Id>,
    /// A smart collection fills itself from these.
    #[serde(default)] pub rules: Vec<Rule>,
    /// Every rule must match, rather than any one.
    #[serde(default = "yes")] pub all: bool,
}
impl Collection { pub fn smart(&self) -> bool { !self.rules.is_empty() } }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule { pub field: RuleField, pub op: RuleOp, #[serde(default)] pub value: serde_json::Value }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleField { Kind, Name, /// Longest side in pixels.
    Resolution, /// landscape, portrait or square
    Orientation, /// Seconds.
    Duration, Fps, Codec, /// Megabytes.
    Size, /// Days since the import.
    Imported, HasAudio, HasProxy, Favorite, Missing, Rating, Label, Tag, /// Something seen by local analysis, such as people or car.
    Contains, Used }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleOp { Is, IsNot, AtLeast, AtMost, Contains }

/// A named part of a media file. Clips made from it keep the file's own media id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Subclip { pub id: Id, pub media_id: Id, pub name: String, /// Seconds in the source.
    pub start: f64, pub end: f64 }
/// Numbered pictures played as one video. `path` on the asset is the first picture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageSequence { /// Full path with a counter, such as `/shots/a_%04d.png`.
    pub pattern: String, pub start: u32, pub count: u32 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind { Video, Audio, Image, Svg }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaAsset {
    pub id: Id,
    pub name: String,
    pub path: String,
    pub kind: MediaKind,
    /// Seconds; zero for stills.
    pub duration: f64,
    #[serde(default)] pub fps: f64,
    #[serde(default)] pub width: u32,
    #[serde(default)] pub height: u32,
    #[serde(default)] pub has_audio: bool,
    #[serde(default)] pub codec: String,
    #[serde(default)] pub transfer: String,
    #[serde(default)] pub size: u64,
    #[serde(default)] pub bin: Option<Id>,
    #[serde(default)] pub proxy: Option<String>,
    #[serde(default)] pub offline: bool,
    #[serde(default)] pub favorite: bool,
    #[serde(default)] pub sequence: Option<ImageSequence>,
    /// Where the file came from, when it was copied into project storage.
    #[serde(default)] pub origin: Option<String>,
    /// Milliseconds since 1970; zero for media imported by older versions.
    #[serde(default)] pub imported: i64,
    #[serde(default)] pub tags: Vec<Id>,
    /// Colour label as #rrggbb.
    #[serde(default)] pub label: Option<String>,
    /// 0..5 stars.
    #[serde(default)] pub rating: u8,
    #[serde(default)] pub notes: String,
    /// Moment shown as the thumbnail, in seconds.
    #[serde(default)] pub poster: Option<f64>,
    /// In and Out points in seconds.
    #[serde(default)] pub marks: Option<(f64, f64)>,
    /// Play the original even while a proxy exists.
    #[serde(default)] pub proxy_off: bool,
}
impl MediaAsset {
    /// The proxy to play, if it exists and is switched on for this file.
    pub fn playable_proxy(&self) -> Option<&String> { self.proxy.as_ref().filter(|_| !self.proxy_off) }
    pub fn is_still(&self) -> bool { matches!(self.kind, MediaKind::Image | MediaKind::Svg) }
    pub fn is_visual(&self) -> bool { self.kind != MediaKind::Audio }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sequence {
    pub id: Id,
    pub name: String,
    /// Video tracks are drawn in order, so later tracks appear on top.
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub markers: Vec<Marker>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Marker { pub id: Id, pub frame: i64, pub name: String, #[serde(default)] pub color: String }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind { Video, Audio }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: Id,
    pub name: String,
    pub kind: TrackKind,
    #[serde(default)] pub locked: bool,
    #[serde(default)] pub hidden: bool,
    #[serde(default)] pub muted: bool,
    #[serde(default)] pub solo: bool,
    #[serde(default)] pub volume_db: f64,
    /// -1 all left, 1 all right. Added to where each clip already is.
    #[serde(default, skip_serializing_if = "still")] pub pan: f64,
    /// Lower this track by this many dB while speech plays on other tracks. Zero is off.
    #[serde(default)] pub ducking_db: f64,
    /// Clips sorted by start; they never overlap.
    pub clips: Vec<Clip>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClipSource {
    Media { media_id: Id },
    Text { text: Box<TextProps> },
    Shape { shape: ShapeProps },
    Solid { color: String },
    /// Effects and grading on this clip apply to everything beneath it.
    Adjustment,
    Sequence { sequence_id: Id },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: Id,
    pub name: String,
    /// Timeline position in sequence frames.
    pub start: i64,
    pub duration: i64,
    /// First source frame used, counted at the sequence frame rate.
    #[serde(default)] pub source_in: i64,
    pub source: ClipSource,
    #[serde(default = "yes")] pub enabled: bool,
    #[serde(default)] pub transform: Transform,
    /// The 3D camera above moves this clip.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub three_d: bool,
    /// Continue the picture past its edges, mirrored, so a moving 3D camera never shows an empty border.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub mirror_edges: bool,
    /// Makes this layer the 3D camera of the layers beneath it.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub camera: Option<Camera>,
    #[serde(default)] pub fit: Fit,
    /// Hidden parts of the picture as fractions from the left, top, right and bottom. What is left fills the frame.
    #[serde(default, skip_serializing_if = "no_crop")] pub crop: [f64; 4],
    #[serde(default)] pub blend: BlendMode,
    /// Playback rate; 1 is normal. Keyframes make speed ramps.
    #[serde(default = "p1")] pub speed: Param,
    #[serde(default)] pub reverse: bool,
    #[serde(default = "yes")] pub preserve_pitch: bool,
    /// Mix neighbouring source frames for smoother slow motion.
    #[serde(default)] pub frame_blend: bool,
    /// Shutter amount for blur caused by animated position, scale and rotation (0..1).
    #[serde(default)] pub motion_blur: f64,
    #[serde(default)] pub effects: Vec<EffectInstance>,
    #[serde(default)] pub grade: Grade,
    #[serde(default)] pub masks: Vec<Mask>,
    #[serde(default)] pub transition_in: Option<Transition>,
    #[serde(default)] pub transition_out: Option<Transition>,
    /// How the clip arrives, leaves and moves in between.
    #[serde(default)] pub animation_in: Option<Animation>,
    #[serde(default)] pub animation_out: Option<Animation>,
    #[serde(default)] pub animation_combo: Option<Animation>,
    #[serde(default)] pub audio: AudioProps,
    /// Motion tracking result measured on this clip.
    #[serde(default)] pub tracking: Vec<TrackingData>,
    /// Clips with the same group are selected, moved and deleted together.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub group: Option<Id>,
    /// Clips with the same link, usually picture and sound, are also trimmed together.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub link: Option<Id>,
}
fn no_crop(c: &[f64; 4]) -> bool { *c == [0.0; 4] }
fn yes() -> bool { true }
fn p1() -> Param { Param::from(1.0) }

impl Clip {
    pub fn new(name: impl Into<String>, source: ClipSource, start: i64, duration: i64) -> Self {
        Self { id: new_id("clip"), name: name.into(), start, duration, source_in: 0, source, enabled: true, transform: Default::default(), three_d: false, mirror_edges: false, camera: None, fit: Default::default(), crop: [0.0; 4], blend: Default::default(),
            speed: p1(), reverse: false, preserve_pitch: true, frame_blend: false, motion_blur: 0.0, effects: vec![], grade: Default::default(), masks: vec![], transition_in: None, transition_out: None, animation_in: None, animation_out: None, animation_combo: None, audio: Default::default(), tracking: vec![], group: None, link: None }
    }
    pub fn end(&self) -> i64 { self.start + self.duration }
    pub fn contains(&self, f: i64) -> bool { f >= self.start && f < self.end() }
    pub fn media_id(&self) -> Option<&str> { if let ClipSource::Media { media_id } = &self.source { Some(media_id) } else { None } }

    /// Resolve a property path such as `transform.scale` or `effects.<id>.radius`.
    pub fn param_mut(&mut self, path: &str) -> Result<&mut Param> {
        let bad = || KeoError::Invalid(format!("Unknown animatable property \"{path}\". Use transform.(x|y|z|scale|scale_x|scale_y|rotation|rotation_x|rotation_y|opacity|anchor_x|anchor_y), camera.(lens|focus|blur) on a 3D camera, audio.(volume_db|pan), speed, grade.intensity, effects.<effect_id>.<param> or masks.<mask_id>.(x|y|width|height|rotation|feather|opacity)"));
        let parts: Vec<&str> = path.split('.').collect();
        Ok(match parts.as_slice() {
            ["speed"] => &mut self.speed,
            ["transform", p] => { let t = &mut self.transform; match *p {
                "x" => &mut t.x, "y" => &mut t.y, "scale" => &mut t.scale, "scale_x" => &mut t.scale_x, "scale_y" => &mut t.scale_y,
                "rotation" => &mut t.rotation, "z" => &mut t.z, "rotation_x" => &mut t.rotation_x, "rotation_y" => &mut t.rotation_y, "opacity" => &mut t.opacity, "anchor_x" => &mut t.anchor_x, "anchor_y" => &mut t.anchor_y, _ => return Err(bad()) } }
            ["camera", p] => { let c = self.camera.as_mut().ok_or_else(|| KeoError::Invalid("This clip is not a 3D camera".into()))?; match *p { "lens" => &mut c.lens, "focus" => &mut c.focus, "blur" => &mut c.blur, _ => return Err(bad()) } }
            ["audio", "volume_db"] => &mut self.audio.volume_db,
            ["audio", "pan"] => &mut self.audio.pan,
            ["grade", "intensity"] => &mut self.grade.intensity,
            ["effects", id, p] => {
                let e = self.effects.iter_mut().find(|e| e.id == *id).ok_or_else(|| KeoError::NotFound(format!("effect {id} on this clip")))?;
                if !e.params.contains_key(*p) {
                    match keo_effects::get(&e.kind).and_then(|d| d.param(p).map(|q| q.default)) {
                        Some(v) => { e.params.insert(p.to_string(), Param::from(v)); }
                        None => return Err(KeoError::Invalid(format!("Effect {} has no parameter \"{p}\"", e.kind))),
                    }
                }
                e.params.get_mut(*p).unwrap()
            }
            ["masks", id, p] => { let m = self.masks.iter_mut().find(|m| m.id == *id).ok_or_else(|| KeoError::NotFound(format!("mask {id} on this clip")))?; match *p {
                "x" => &mut m.x, "y" => &mut m.y, "width" => &mut m.width, "height" => &mut m.height, "rotation" => &mut m.rotation, "feather" => &mut m.feather, "opacity" => &mut m.opacity, _ => return Err(bad()) } }
            _ => return Err(bad()),
        })
    }
    pub fn all_params_mut(&mut self) -> Vec<&mut Param> {
        let t = &mut self.transform;
        let mut v = vec![&mut t.x, &mut t.y, &mut t.scale, &mut t.scale_x, &mut t.scale_y, &mut t.rotation, &mut t.z, &mut t.rotation_x, &mut t.rotation_y, &mut t.opacity, &mut t.anchor_x, &mut t.anchor_y, &mut self.speed, &mut self.audio.volume_db, &mut self.audio.pan, &mut self.grade.intensity];
        if let Some(c) = &mut self.camera { v.extend([&mut c.lens, &mut c.focus, &mut c.blur]); }
        for e in &mut self.effects { v.extend(e.params.values_mut()); }
        for m in &mut self.masks { v.extend([&mut m.x, &mut m.y, &mut m.width, &mut m.height, &mut m.rotation, &mut m.feather, &mut m.opacity]); }
        v
    }
}

/// Position is in project pixels from the centre; scale 1 is 100 %.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transform { pub x: Param, pub y: Param, /// Distance in project pixels: positive is further away. On a camera, positive moves in.
    pub z: Param, pub scale: Param, pub scale_x: Param, pub scale_y: Param, pub rotation: Param, /// Tilt and turn in depth, in degrees.
    pub rotation_x: Param, pub rotation_y: Param, pub opacity: Param, pub anchor_x: Param, pub anchor_y: Param, pub flip_h: bool, pub flip_v: bool }
impl Default for Transform {
    fn default() -> Self {
        let (z, o) = (|| Param::from(0.0), || Param::from(1.0));
        Self { x: z(), y: z(), z: z(), scale: o(), scale_x: o(), scale_y: o(), rotation: z(), rotation_x: z(), rotation_y: z(), opacity: o(), anchor_x: z(), anchor_y: z(), flip_h: false, flip_v: false }
    }
}
/// What a 3D camera adds to its position and angle. It turns around the point it looks at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Camera { /// Focal length in mm. 50 shows a flat layer at its normal size.
    pub lens: Param, /// Distance of the sharp plane from the middle, in project pixels.
    pub focus: Param, /// How soft everything else is, 0..100.
    pub blur: Param }
impl Default for Camera { fn default() -> Self { Self { lens: Param::from(50.0), focus: Param::from(0.0), blur: Param::from(0.0) } } }
/// How far the camera stands from the middle, so that a 50 mm lens shows a flat layer at its normal size.
pub fn camera_distance(w: f64, h: f64) -> f64 { w.max(h) * 50.0 / 36.0 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Fit { /// Fill the frame, cropping the excess.
    #[default] Cover, /// Show the whole picture with bars.
    Contain, Stretch }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode { #[default] Normal, Add, Screen, Multiply, Overlay, SoftLight, Darken, Lighten, Difference }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioProps {
    pub volume_db: Param,
    pub pan: Param,
    pub muted: bool,
    /// Fade lengths in frames.
    pub fade_in: i64,
    pub fade_out: i64,
    /// 0 off .. 1 strongest.
    pub noise_reduction: f64,
    pub voice_isolation: bool,
    /// Everything except the voice: music, noise and room.
    pub background_only: bool,
    /// Gains in dB at 120 Hz, 1 kHz and 8 kHz.
    pub eq_low: f64,
    pub eq_mid: f64,
    pub eq_high: f64,
    /// Marks speech so other tracks can duck under it.
    pub is_voice: bool,
    /// Higher or lower in semitones, -12..12, without changing the speed.
    #[serde(skip_serializing_if = "still")] pub pitch: f64,
    /// Repeats that fade away, 0..1.
    #[serde(skip_serializing_if = "still")] pub echo: f64,
    /// Size of the room around the sound, 0..1.
    #[serde(skip_serializing_if = "still")] pub reverb: f64,
    /// What the sound seems to come through.
    #[serde(skip_serializing_if = "Through::is_clean")] pub through: Through,
    /// Which side of a stereo recording is used.
    #[serde(skip_serializing_if = "Channels::is_stereo")] pub channels: Channels,
}
/// What is taken from a stereo recording. Two microphones are often recorded as left and right.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Channels { #[default] Stereo, Left, Right, Both, Swap }
impl Channels { fn is_stereo(&self) -> bool { *self == Self::Stereo } }
fn still(v: &f64) -> bool { *v == 0.0 }
/// Something a voice is heard through.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Through { #[default] Clean, Telephone, Radio, Megaphone, Robot, Underwater }
impl Through { fn is_clean(&self) -> bool { *self == Self::Clean } }
impl Default for AudioProps {
    fn default() -> Self { Self { volume_db: Param::from(0.0), pan: Param::from(0.0), muted: false, fade_in: 0, fade_out: 0, noise_reduction: 0.0, voice_isolation: false, background_only: false, eq_low: 0.0, eq_mid: 0.0, eq_high: 0.0, is_voice: false, pitch: 0.0, echo: 0.0, reverb: 0.0, through: Through::Clean, channels: Channels::Stereo } }
}

/// Colour grading. Sliders run -100..100 unless noted; exposure is in stops.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Grade {
    #[schemars(skip)]
    pub intensity: Param,
    /// Stops, -5..5.
    pub exposure: f64,
    pub contrast: f64,
    pub saturation: f64,
    pub vibrance: f64,
    pub temperature: f64,
    pub tint: f64,
    pub highlights: f64,
    pub shadows: f64,
    pub whites: f64,
    pub blacks: f64,
    /// Lift (shadow wheel) as [r, g, b, master], each -1..1.
    pub lift: [f64; 4],
    /// Gamma (midtone wheel) as [r, g, b, master], each -1..1.
    pub gamma: [f64; 4],
    /// Gain (highlight wheel) as [r, g, b, master], each -1..1.
    pub gain: [f64; 4],
    /// Curve points [x, y] in 0..1 for master, red, green and blue. Empty means unchanged.
    pub curve_master: Vec<[f64; 2]>,
    pub curve_r: Vec<[f64; 2]>,
    pub curve_g: Vec<[f64; 2]>,
    pub curve_b: Vec<[f64; 2]>,
    /// [hue, saturation, luminance] shifts (-100..100) for red, orange, yellow, green, aqua, blue, purple, magenta.
    pub hsl: [[f64; 3]; 8],
    /// Path of a .cube file, or `builtin:<name>`.
    pub lut: Option<String>,
    /// 0..1.
    pub lut_intensity: f64,
}
impl Default for Grade {
    fn default() -> Self {
        Self { intensity: Param::from(1.0), exposure: 0.0, contrast: 0.0, saturation: 0.0, vibrance: 0.0, temperature: 0.0, tint: 0.0, highlights: 0.0, shadows: 0.0, whites: 0.0, blacks: 0.0, lift: [0.0; 4], gamma: [0.0; 4], gain: [0.0; 4], curve_master: vec![], curve_r: vec![], curve_g: vec![], curve_b: vec![], hsl: [[0.0; 3]; 8], lut: None, lut_intensity: 1.0 }
    }
}
impl Grade { pub fn is_neutral(&self) -> bool { let d = Grade { intensity: self.intensity.clone(), lut_intensity: self.lut_intensity, ..Default::default() }; *self == d } }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MaskShape { #[default] Rectangle, Ellipse, Polygon }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MaskMode { #[default] Add, Subtract, Intersect }
/// Mask in project pixels, centred like the transform.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mask {
    pub id: Id,
    pub shape: MaskShape,
    #[serde(default)] pub mode: MaskMode,
    #[serde(default)] pub inverted: bool,
    pub x: Param, pub y: Param, pub width: Param, pub height: Param, pub rotation: Param, pub feather: Param, pub opacity: Param,
    #[serde(default)] pub corner_radius: f64,
    /// Polygon points from the mask centre (3 to 32): shares of its width and height when all are within -1 to 1, otherwise pixels.
    #[serde(default)] pub points: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign { Left, #[default] Center, Right }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TextAnimation { #[default] None, Fade, SlideUp, SlideDown, SlideLeft, SlideRight, Pop, Typewriter, WordByWord, LetterFade, BlurIn, Tracking, Karaoke, Wave,
    // The whole text at once.
    Bounce, ZoomOut, Elastic, SpinIn, FlipIn, Stretch, LineRise,
    // Word after word.
    WordPop, WordBounce, WordRise, WordDrop, WordSpin, WordSlam, WordSlide, WordSwing, WordSides, WordFlip, WordCascade, WordRumble,
    // Letter after letter; whole words in scripts whose letters join.
    LetterPop, LetterDrop, LetterSpin, LetterScatter, Scramble, LetterZoom, LetterRise, LetterRandom, LetterTwirl, LetterElastic, LetterFlip, LetterStretch, LetterZip, LetterMagnet, LetterSlide,
    // For captions: the word being spoken stands out.
    WordBox, WordBig, Marker, Underline,
    // Keeps going for as long as the text shows.
    Shake, Pulse, Float, Swing, Flicker, Glitch, Breathe, Heartbeat, Hop, Spread, Jelly, Tremble, TurnLoop, SlowZoom, Drift, Blink,
    // Numbers in the text: up from zero as it enters, or down to zero over the whole clip.
    CountUp, CountDown,
    // Runs along from the right, or rolls up from below, once over the whole clip.
    Ticker, Credits }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct TextProps {
    /// Text; use \n for line breaks.
    pub content: String,
    pub font: String,
    /// Pixels at project resolution height 1080.
    pub size: f64,
    /// 100..900.
    pub weight: u16,
    pub italic: bool,
    pub underline: bool,
    pub uppercase: bool,
    pub align: TextAlign,
    /// Hex colour such as #ffffff.
    pub color: String,
    /// Optional second colour for a vertical gradient.
    pub color2: Option<String>,
    /// Extra letter spacing in pixels.
    pub tracking: f64,
    pub line_height: f64,
    pub stroke_width: f64,
    pub stroke_color: String,
    /// 0..1.
    pub shadow: f64,
    pub shadow_color: String,
    pub shadow_distance: f64,
    pub shadow_blur: f64,
    /// 0..2, soft glow in the text colour.
    pub glow: f64,
    pub background: Option<String>,
    pub background_opacity: f64,
    pub background_padding: f64,
    pub background_radius: f64,
    /// Wrap width in pixels at 1080p; zero keeps manual line breaks only.
    pub wrap_width: f64,
    pub animation_in: TextAnimation,
    pub animation_out: TextAnimation,
    /// Frames for each animation.
    pub animation_frames: i64,
    /// Colour of highlighted words: those in `accent`, and the spoken word of karaoke captions.
    pub highlight_color: String,
    /// Words shown in the highlight colour, wherever they stand in the text.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub accent: Vec<String>,
    /// A line through the middle of the letters.
    #[serde(skip_serializing_if = "off")] pub strike: bool,
    /// Only the outline of the letters, with nothing inside.
    #[serde(skip_serializing_if = "off")] pub hollow: bool,
    /// Direction of the gradient in degrees: 0 from top to bottom, 90 from left to right.
    #[serde(skip_serializing_if = "none")] pub gradient_angle: f64,
    /// A second outline around the first, in pixels.
    #[serde(skip_serializing_if = "none")] pub stroke2_width: f64,
    #[serde(skip_serializing_if = "is_white")] pub stroke2_color: String,
    /// Direction the shadow falls in degrees: 0 right, 45 right and down, 90 straight down.
    #[serde(skip_serializing_if = "slant")] pub shadow_angle: f64,
    /// Colour of the glow; empty uses the text colour.
    #[serde(skip_serializing_if = "Option::is_none")] pub glow_color: Option<String>,
    /// A marker behind each line, as wide as its words. Empty for none.
    #[serde(skip_serializing_if = "Option::is_none")] pub marker: Option<String>,
    /// How much of the line the marker covers from below, 0.1..1. 0.4 looks like a highlighter pen.
    #[serde(skip_serializing_if = "whole")] pub marker_height: f64,
    /// The background follows each line instead of being one box.
    #[serde(skip_serializing_if = "off")] pub background_lines: bool,
    /// Line around the background.
    #[serde(skip_serializing_if = "none")] pub background_stroke: f64,
    #[serde(skip_serializing_if = "is_white")] pub background_stroke_color: String,
    /// Bends the text around a circle, -100..100. Positive bends the ends down, like a rainbow.
    #[serde(skip_serializing_if = "none")] pub curve: f64,
}
fn off(v: &bool) -> bool { !*v }
fn none(v: &f64) -> bool { *v == 0.0 }
fn slant(v: &f64) -> bool { *v == 45.0 }
fn is_white(v: &str) -> bool { v == "#ffffff" }
impl Default for TextProps {
    fn default() -> Self {
        Self { content: "Your text".into(), font: "Helvetica Neue".into(), size: 90.0, weight: 700, italic: false, underline: false, uppercase: false, align: TextAlign::Center, color: "#ffffff".into(), color2: None, tracking: 0.0, line_height: 1.15, stroke_width: 0.0, stroke_color: "#000000".into(), shadow: 0.0, shadow_color: "#000000".into(), shadow_distance: 6.0, shadow_blur: 10.0, glow: 0.0, background: None, background_opacity: 0.8, background_padding: 24.0, background_radius: 12.0, wrap_width: 0.0, animation_in: TextAnimation::None, animation_out: TextAnimation::None, animation_frames: 15, highlight_color: "#ffd60a".into(), accent: vec![], strike: false, hollow: false, gradient_angle: 0.0, stroke2_width: 0.0, stroke2_color: "#ffffff".into(), shadow_angle: 45.0, glow_color: None, marker: None, marker_height: 1.0, background_lines: false, background_stroke: 0.0, background_stroke_color: "#ffffff".into(), curve: 0.0 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct ShapeProps {
    /// Element id from the element library, e.g. rectangle, circle, arrow, frame_corners.
    pub kind: String,
    /// Pixels at 1080p.
    pub width: f64,
    pub height: f64,
    pub fill: Option<String>,
    pub stroke: Option<String>,
    pub stroke_width: f64,
    pub corner_radius: f64,
    /// Frames spent drawing the outline on; zero shows it immediately.
    pub draw_on: i64,
    /// How much of the outline is drawn in the end, 0..1. Half a ring is 0.5.
    #[serde(skip_serializing_if = "whole")] pub draw_to: f64,
    pub glow: f64,
    /// Second colour of the fill, for a gradient.
    #[serde(skip_serializing_if = "Option::is_none")] pub fill2: Option<String>,
    /// Direction of the gradient in degrees: 0 from top to bottom, 90 from left to right.
    #[serde(skip_serializing_if = "none")] pub gradient_angle: f64,
    /// Kind of outline.
    #[serde(skip_serializing_if = "Dash::is_solid")] pub dash: Dash,
    /// 0..1.
    #[serde(skip_serializing_if = "none")] pub shadow: f64,
    #[serde(skip_serializing_if = "is_black")] pub shadow_color: String,
    #[serde(skip_serializing_if = "usual_distance")] pub shadow_distance: f64,
    #[serde(skip_serializing_if = "usual_blur")] pub shadow_blur: f64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Dash { #[default] Solid, Dashed, Dotted }
impl Dash { fn is_solid(&self) -> bool { *self == Self::Solid } }
fn is_black(v: &str) -> bool { v == "#000000" }
fn usual_distance(v: &f64) -> bool { *v == 10.0 }
fn usual_blur(v: &f64) -> bool { *v == 14.0 }
fn whole(v: &f64) -> bool { *v == 1.0 }
impl Default for ShapeProps {
    fn default() -> Self { Self { kind: "rectangle".into(), width: 400.0, height: 400.0, fill: None, stroke: Some("#ffffff".into()), stroke_width: 6.0, corner_radius: 0.0, draw_on: 0, draw_to: 1.0, glow: 0.0, fill2: None, gradient_angle: 0.0, dash: Dash::Solid, shadow: 0.0, shadow_color: "#000000".into(), shadow_distance: 10.0, shadow_blur: 14.0 } }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackingData {
    pub id: Id,
    pub name: String,
    pub mode: String,
    /// One sample per frame from `first_frame` (clip-relative), in project pixels from the centre.
    pub first_frame: i64,
    pub samples: Vec<TrackSample>,
}
/// Tracking of this mode holds what takes the camera shake away: shares of the picture, degrees, and a fixed enlargement.
pub const STEADY: &str = "steady";
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TrackSample { pub x: f64, pub y: f64, pub scale: f64, pub rotation: f64, pub confidence: f64 }

impl Track {
    pub fn new(kind: TrackKind, name: impl Into<String>) -> Self {
        Self { id: new_id("track"), name: name.into(), kind, locked: false, hidden: false, muted: false, solo: false, volume_db: 0.0, pan: 0.0, ducking_db: 0.0, clips: vec![] }
    }
    pub fn end(&self) -> i64 { self.clips.last().map(|c| c.end()).unwrap_or(0) }
    pub fn clip_at(&self, f: i64) -> Option<usize> {
        let i = self.clips.partition_point(|c| c.end() <= f);
        self.clips.get(i).filter(|c| c.contains(f)).map(|_| i)
    }
}
impl Sequence {
    /// Whether this moment looks exactly like the one before it, so its picture can be used again. Says no whenever that is not certain.
    pub fn steady(&self, p: &Project, frame: i64) -> bool {
        let calm = |c: &Clip| {
            let still = match &c.source {
                ClipSource::Media { media_id } => p.media(media_id).is_some_and(|m| m.is_still() && !m.offline),
                ClipSource::Text { text } => [(text.animation_in, frame - c.start), (text.animation_out, c.end() - frame)].iter().all(|(a, k)| match a { TextAnimation::None => true, TextAnimation::Fade => *k > text.animation_frames + 1, _ => false }),
                ClipSource::Solid { .. } | ClipSource::Shape { .. } => true,
                _ => false,
            };
            let lasts = |a: &Option<Animation>| a.as_ref().map_or(0, |a| a.duration + 1);
            still && c.camera.is_none() && c.effects.is_empty() && c.tracking.is_empty() && c.animation_combo.is_none()
                && (c.animation_in.is_none() || frame - c.start > lasts(&c.animation_in)) && (c.animation_out.is_none() || c.end() - frame > lasts(&c.animation_out))
                && serde_json::to_string(&(&c.transform, &c.grade, &c.masks, &c.source)).is_ok_and(|j| !j.contains("\"keyframes\""))
        };
        self.tracks.iter().filter(|t| t.kind == TrackKind::Video && !t.hidden).flat_map(|t| &t.clips).filter(|c| c.enabled).all(|c| {
            // A transition can reach past the end of its clip.
            let [a, b] = [&c.transition_in, &c.transition_out].map(|t| t.as_ref().map_or(0, |t| t.duration + 1));
            if (a > 0 && (frame - c.start).abs() <= a) || (b > 0 && (frame - c.end()).abs() <= b) { return false; }
            let (now, before) = (c.contains(frame), c.contains(frame - 1));
            now == before && (!now || calm(c))
        })
    }
    pub fn new(name: &str) -> Self {
        Self { id: new_id("seq"), name: name.into(), tracks: vec![Track::new(TrackKind::Video, "V1"), Track::new(TrackKind::Video, "V2"), Track::new(TrackKind::Audio, "A1"), Track::new(TrackKind::Audio, "A2")], markers: vec![] }
    }
    pub fn duration(&self) -> i64 { self.tracks.iter().map(|t| t.end()).max().unwrap_or(0) }
    pub fn find(&self, clip: &str) -> Option<(usize, usize)> {
        self.tracks.iter().enumerate().find_map(|(ti, t)| t.clips.iter().position(|c| c.id == clip).map(|ci| (ti, ci)))
    }
    pub fn clip(&self, id: &str) -> Option<&Clip> { self.find(id).map(|(t, c)| &self.tracks[t].clips[c]) }
    pub fn track(&self, id: &str) -> Option<&Track> { self.tracks.iter().find(|t| t.id == id) }
}
impl Project {
    pub fn new(name: &str, settings: ProjectSettings) -> Self {
        let s = Sequence::new("Main");
        Self { format_version: PROJECT_VERSION, id: new_id("proj"), name: name.into(), settings, media: vec![], bins: vec![], tags: vec![], collections: vec![], subclips: vec![], active_sequence: s.id.clone(), sequences: vec![s], template: None, export: serde_json::Value::Null }
    }
    pub fn seq(&self) -> &Sequence { self.sequence(&self.active_sequence).unwrap_or(&self.sequences[0]) }
    pub fn seq_mut(&mut self) -> &mut Sequence {
        let i = self.sequences.iter().position(|s| s.id == self.active_sequence).unwrap_or(0);
        &mut self.sequences[i]
    }
    /// Media ids used by clips in any sequence.
    pub fn used_media(&self) -> std::collections::HashSet<&str> { self.sequences.iter().flat_map(|s| &s.tracks).flat_map(|t| &t.clips).filter_map(|c| c.media_id()).collect() }
    pub fn sequence(&self, id: &str) -> Option<&Sequence> { self.sequences.iter().find(|s| s.id == id) }
    pub fn media(&self, id: &str) -> Option<&MediaAsset> { self.media.iter().find(|m| m.id == id) }
    /// Total length of a clip's source in sequence frames; `None` when unlimited.
    pub fn source_len(&self, c: &Clip) -> Option<i64> {
        match &c.source {
            ClipSource::Media { media_id } => self.media(media_id).filter(|m| !m.is_still() && m.duration > 0.0).map(|m| (m.duration * self.settings.fps.fps() + 1e-6).floor().max(1.0) as i64),
            ClipSource::Sequence { sequence_id } => self.sequence(sequence_id).map(|s| s.duration()),
            _ => None,
        }
    }
    /// Structural check run on loaded files and after every command.
    pub fn check(&self) -> Result<()> {
        let e = |m: String| Err(KeoError::Invalid(m));
        if self.format_version > PROJECT_VERSION { return e(format!("This project was saved by a newer version of KEO Studio (format {})", self.format_version)); }
        if self.sequences.is_empty() { return e("Project has no sequence".into()); }
        if !self.settings.fps.valid() { return e("Unsupported frame rate".into()); }
        let (w, h) = (self.settings.width, self.settings.height);
        if !(16..=8192).contains(&w) || !(16..=8192).contains(&h) { return e(format!("Unsupported frame size {w}x{h}")); }
        for s in &self.sequences {
            for t in &s.tracks {
                let mut prev = i64::MIN;
                for c in &t.clips {
                    if c.duration < 1 || c.start < 0 { return e(format!("Clip \"{}\" has an invalid position", c.name)); }
                    if c.start < prev { return e(format!("Clips overlap on track {}", t.name)); }
                    prev = c.end();
                }
            }
        }
        for s in &self.sequences { if self.contains_seq(&s.id, &s.id, 0) { return e("A sequence cannot contain itself".into()); } }
        Ok(())
    }
    fn contains_seq(&self, inside: &str, target: &str, depth: u32) -> bool {
        depth > 16 || self.sequence(inside).is_some_and(|s| s.tracks.iter().flat_map(|t| &t.clips).any(|c| matches!(&c.source, ClipSource::Sequence { sequence_id } if sequence_id == target || self.contains_seq(sequence_id, target, depth + 1))))
    }
}
