//! Every edit KEO Studio can make. AI models see exactly these operations as tools.
use crate::model::*;
use keo_core::{Id, Rational};
use keo_keyframes::{Easing, Keyframe};
use keo_transitions::{animation::{Animation, Slot}, Transition};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlaceMode { /// Replace whatever is already there.
    #[default] Overwrite, /// Push later clips on the track to the right.
    Insert, /// Leave everything as it is: when something is in the way, use the next free track above it, or a new one.
    Above }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Edge { In, Out }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CameraMove { ZoomIn, ZoomOut, PanLeft, PanRight, TiltUp, TiltDown, PushRotate, KenBurns, Drift }
/// Vertigo works on a camera only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Move3d { OrbitLeft, OrbitRight, PushIn, PullOut, TruckLeft, TruckRight, CraneUp, CraneDown, Roll, FlyIn, FlyOut, Vertigo, Handheld, Swing, Turn, Tumble, Float,
    // Shots with a name of their own; most of them join several movements.
    ArcReveal, LiftUp, LowerDown, GlideLeft, GlideRight, CraneReveal, SpiralIn, SpiralOut, Overhead, GroundRise, FocusPull, FocusAway, Suspense, VertigoOut, WhipTurn, Pendulum, Drone, Walk, Quake, FlyThrough, DutchPush }
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SpeedPoint { /// Position in the clip, 0..1.
    pub position: f64, /// Playback rate, 0.05..20.
    pub speed: f64 }

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum EditCommand {
    /// Place a media asset on the timeline. Omit track_id to use the first suitable unlocked track.
    AddClip { media_id: Id, #[serde(default)] track_id: Option<Id>, start: i64, #[serde(default)] duration: Option<i64>, /// First source frame to use, at the sequence frame rate.
        #[serde(default)] source_in: Option<i64>, #[serde(default)] mode: PlaceMode },
    /// Add a title, caption or other text on a video track above the footage.
    AddText { start: i64, duration: i64, #[serde(default)] track_id: Option<Id>, text: TextProps, /// Offset from the centre in project pixels.
        #[serde(default)] x: f64, #[serde(default)] y: f64 },
    /// Add a vector element such as a rectangle, circle, arrow or frame.
    AddShape { start: i64, duration: i64, #[serde(default)] track_id: Option<Id>, shape: ShapeProps, #[serde(default)] x: f64, #[serde(default)] y: f64 },
    /// Add a ready-made motion graphic such as a name tag, number counter, bar chart, percent ring, checklist, callout, news ticker or end credits. See list_library "graphics" for the ids and what each line of text is for. It is built from ordinary titles and elements that can be changed afterwards.
    AddGraphic { graphic: String, start: i64, /// Frames; left out, the graphic's own length.
        #[serde(default)] duration: Option<i64>, /// Its texts in order. Left out, examples are used; an empty one leaves that part out.
        #[serde(default)] lines: Vec<String>, /// Accent colour such as #ffd60a.
        #[serde(default)] color: Option<String>, /// Offset in project pixels.
        #[serde(default)] x: f64, #[serde(default)] y: f64 },
    /// Let clips start one after another, in the order given. Each is moved to begin `frames` after the one before.
    StaggerClips { clip_ids: Vec<Id>, frames: i64 },
    /// Add a solid colour clip.
    AddSolid { start: i64, duration: i64, #[serde(default)] track_id: Option<Id>, color: String },
    /// Add an adjustment layer; its effects and grade affect all tracks beneath.
    AddAdjustment { start: i64, duration: i64, #[serde(default)] track_id: Option<Id> },
    /// Add a 3D camera above the footage. Every picture, title and element beneath it in that time is moved by it, except captions; use set_clip with three_d to change that. Animate it with animate_3d, or with transform.(x|y|z|rotation|rotation_x|rotation_y) and camera.(lens|focus|blur).
    AddCamera { start: i64, duration: i64 },
    /// Put layers at different distances from the 3D camera, the ones behind furthest away, so they slide past each other when it moves. They look the same size as before while the camera is still. 0 puts them back on one plane.
    SpreadLayers { clip_ids: Vec<Id>, /// Distance between two layers in project pixels, 0..2000. 250 is a good default.
        distance: f64 },
    /// Animate a clip, or the 3D camera, in three dimensions across its whole length. With `from`, the movement is added at that frame instead and carries on from wherever the one before it has got to, so several shots join without a jump.
    #[serde(rename = "animate_3d")]
    Animate3d { clip_id: Id, movement: Move3d, /// 0.1 subtle .. 1 strong; 0.4 is a good default.
        amount: f64, #[serde(default)] easing: Easing,
        /// Frame in the clip where this movement begins. Empty replaces the whole animation.
        #[serde(default, skip_serializing_if = "Option::is_none")] from: Option<i64>,
        /// How many frames it takes; empty lasts to the end of the clip.
        #[serde(default, skip_serializing_if = "Option::is_none")] length: Option<i64> },
    /// Remove clips. With ripple, later clips close the gap.
    RemoveClips { clip_ids: Vec<Id>, #[serde(default)] ripple: bool },
    /// Move a clip to a new start and optionally another track of the same kind.
    MoveClip { clip_id: Id, start: i64, #[serde(default)] track_id: Option<Id>, #[serde(default)] mode: PlaceMode },
    /// Move several clips together by a number of frames and tracks.
    MoveClips { clip_ids: Vec<Id>, delta: i64, #[serde(default)] track_delta: i32, #[serde(default)] mode: PlaceMode },
    /// Change where a clip starts and/or ends on the timeline, revealing or hiding source media.
    TrimClip { clip_id: Id, /// New timeline start frame.
        #[serde(default)] start: Option<i64>, /// New timeline end frame (exclusive).
        #[serde(default)] end: Option<i64>, #[serde(default)] ripple: bool },
    /// Shift which part of the source is shown without moving the clip.
    SlipClip { clip_id: Id, source_in: i64 },
    /// Cut a clip in two at a timeline frame. The right half gets a new id, returned in the result.
    SplitClip { clip_id: Id, frame: i64 },
    /// Copy clips, placing the copies after the originals or at a given frame. With `above` the copies stay at the same time on tracks over the originals, as an overlay, and their sound is off so it is not heard twice.
    DuplicateClips { clip_ids: Vec<Id>, #[serde(default)] start: Option<i64>, #[serde(default)] above: bool },
    /// Set or clear a transition. "in" blends from the previous adjacent clip, or from nothing if there is none; "out" fades to nothing at the end.
    SetTransition { clip_id: Id, edge: Edge, #[serde(default)] transition: Option<Transition> },
    /// Set or clear a clip animation. "in" plays as the clip arrives, "out" as it leaves, "combo" repeats for the whole clip. All three can be used together. Use list_library with kind "animations" for ids.
    SetAnimation { clip_id: Id, slot: Slot, #[serde(default)] animation: Option<Animation> },
    /// Add an effect with optional parameter values.
    AddEffect { clip_id: Id, effect: String, #[serde(default)] params: BTreeMap<String, f64> },
    /// Change an effect already on a clip.
    UpdateEffect { clip_id: Id, effect_id: Id, #[serde(default)] enabled: Option<bool>, #[serde(default)] params: BTreeMap<String, f64>, /// New position in the effect stack.
        #[serde(default)] index: Option<usize> },
    /// Remove an effect from a clip.
    RemoveEffect { clip_id: Id, effect_id: Id },
    /// Set a constant value for a property, or the value at one frame if it is already animated and frame is given. Properties: transform.(x|y|z|scale|scale_x|scale_y|rotation|rotation_x|rotation_y|opacity|anchor_x|anchor_y), camera.(lens|focus|blur), audio.(volume_db|pan), grade.intensity, effects.<effect_id>.<param>, masks.<mask_id>.(x|y|width|height|rotation|feather|opacity).
    SetProperty { clip_id: Id, property: String, value: f64, /// Frame relative to clip start.
        #[serde(default)] frame: Option<i64> },
    /// Replace all keyframes of a property (same property names as set_property). Frames are relative to the clip start. An empty list removes the animation.
    SetKeyframes { clip_id: Id, property: String, keyframes: Vec<Keyframe> },
    /// Add or replace one keyframe.
    AddKeyframe { clip_id: Id, property: String, keyframe: Keyframe },
    /// Delete one keyframe.
    RemoveKeyframe { clip_id: Id, property: String, frame: i64 },
    /// Move every keyframe of a clip that sits on one of `frames` by `delta` frames. With `property` only that setting's keyframes move. A keyframe already at the new place is replaced.
    MoveKeyframes { clip_id: Id, frames: Vec<i64>, delta: i64, #[serde(default)] property: Option<String> },
    /// Remove every keyframe of a clip that sits on one of `frames`, whichever setting it belongs to.
    RemoveKeyframes { clip_id: Id, frames: Vec<i64> },
    /// Animate a camera move across the whole clip using position, scale and rotation keyframes.
    ApplyCameraMove { clip_id: Id, movement: CameraMove, /// 0.02 subtle .. 0.5 strong; 0.15 is a good default.
        amount: f64, #[serde(default)] easing: Easing, /// 0..1.
        #[serde(default)] motion_blur: f64 },
    /// Merge changes into the colour grade. Only the listed fields change.
    SetGrade { clip_id: Id, grade: GradePatch },
    /// Remove all colour grading.
    ResetGrade { clip_id: Id },
    /// Change text content or styling. Only the listed fields change.
    SetText { clip_id: Id, text: TextPatch },
    /// Change a vector element. Only the listed fields change.
    SetShape { clip_id: Id, shape: ShapePatch },
    /// Constant playback rate; the clip length changes so the same footage is used.
    SetSpeed { clip_id: Id, /// 0.05..20; below 1 is slow motion.
        speed: f64, #[serde(default)] ripple: bool, #[serde(default)] smooth: Option<bool> },
    /// Variable playback rate through points along the clip; the same footage is used.
    ApplySpeedRamp { clip_id: Id, points: Vec<SpeedPoint>, #[serde(default)] ripple: bool },
    /// Change audio settings of a clip. Only the listed fields change.
    SetAudio { clip_id: Id, audio: AudioPatch },
    /// Move a video clip's sound onto its own audio track clip.
    DetachAudio { clip_id: Id },
    /// Split the sound of a clip into its voice and its background, each on its own audio track.
    SeparateAudio { clip_id: Id },
    /// Add a mask in project pixels relative to the centre. Polygon points are shares of its width and height (-0.5 to 0.5).
    AddMask { clip_id: Id, shape: MaskShape, #[serde(default)] x: f64, #[serde(default)] y: f64, width: f64, height: f64, #[serde(default)] feather: f64, #[serde(default)] inverted: bool, #[serde(default)] mode: MaskMode, #[serde(default)] points: Vec<[f64; 2]> },
    /// Change mask options; use set_property for its numbers.
    UpdateMask { clip_id: Id, mask_id: Id, #[serde(default)] inverted: Option<bool>, #[serde(default)] mode: Option<MaskMode>, #[serde(default)] corner_radius: Option<f64>, #[serde(default)] points: Option<Vec<[f64; 2]>> },
    RemoveMask { clip_id: Id, mask_id: Id },
    /// Keep clips together: they are then selected, moved and deleted as one.
    GroupClips { clip_ids: Vec<Id> },
    UngroupClips { clip_ids: Vec<Id> },
    /// Link clips, usually picture and sound, so they are also trimmed together.
    LinkClips { clip_ids: Vec<Id> },
    UnlinkClips { clip_ids: Vec<Id> },
    /// Change general clip options. Only the listed fields change.
    SetClip { clip_id: Id, options: ClipPatch },
    /// Add an empty track.
    AddTrack { kind: TrackKind, #[serde(default)] name: Option<String>, /// Insert at this index within all tracks.
        #[serde(default)] index: Option<usize> },
    /// Change track options. Only the listed fields change.
    SetTrack { track_id: Id, options: TrackPatch },
    /// Remove a track and its clips.
    /// Put a track in another place among the tracks of its kind. 0 is the back for video tracks and the first for audio tracks.
    MoveTrack { track_id: Id, position: usize },
    RemoveTrack { track_id: Id },
    /// Close empty space between clips on a track.
    CloseGaps { track_id: Id },
    /// Combine clips into a nested sequence.
    NestClips { clip_ids: Vec<Id>, name: String },
    AddMarker { frame: i64, #[serde(default)] name: String, #[serde(default)] color: String },
    /// Rename, move or recolour a marker. Colours are "#rrggbb".
    UpdateMarker { marker_id: Id, #[serde(default)] frame: Option<i64>, #[serde(default)] name: Option<String>, #[serde(default)] color: Option<String> },
    RemoveMarker { marker_id: Id },

    // Operations below are for the application itself and are not offered to AI.
    #[schemars(skip)] AddMedia { asset: Box<MediaAsset> },
    #[schemars(skip)] UpdateMedia { media_id: Id, #[serde(default)] name: Option<String>, #[serde(default, deserialize_with = "nullable")] bin: Option<Option<Id>>, #[serde(default)] favorite: Option<bool>, #[serde(default, deserialize_with = "nullable")] label: Option<Option<String>>, #[serde(default)] rating: Option<u8>, #[serde(default)] notes: Option<String>, #[serde(default, deserialize_with = "nullable")] poster: Option<Option<f64>>, #[serde(default, deserialize_with = "nullable")] marks: Option<Option<(f64, f64)>>, #[serde(default)] proxy_off: Option<bool> },
    /// Another entry for the same file, with its own name, tags and notes.
    #[schemars(skip)] DuplicateMedia { media_id: Id },
    /// Point every clip, subclip and collection at `keep`, then drop the others from the project. Files stay on disk.
    #[schemars(skip)] MergeMedia { keep: Id, others: Vec<Id> },
    /// Add tags by name (made when new) and remove them by id.
    #[schemars(skip)] TagMedia { media_ids: Vec<Id>, #[serde(default)] add: Vec<String>, #[serde(default)] remove: Vec<Id> },
    #[schemars(skip)] UpdateTag { tag_id: Id, #[serde(default)] name: Option<String>, #[serde(default)] color: Option<String> },
    #[schemars(skip)] RemoveTag { tag_id: Id },
    #[schemars(skip)] AddCollection { collection: Collection },
    #[schemars(skip)] UpdateCollection { collection_id: Id, #[serde(default)] name: Option<String>, #[serde(default)] description: Option<String>, #[serde(default)] color: Option<String>, #[serde(default)] items: Option<Vec<Id>>, #[serde(default)] rules: Option<Vec<Rule>>, #[serde(default)] all: Option<bool> },
    #[schemars(skip)] RemoveCollection { collection_id: Id },
    #[schemars(skip)] AddSubclips { subclips: Vec<Subclip> },
    #[schemars(skip)] UpdateSubclip { subclip_id: Id, name: String },
    #[schemars(skip)] RemoveSubclips { subclip_ids: Vec<Id> },
    #[schemars(skip)] RemoveMedia { media_ids: Vec<Id> },
    #[schemars(skip)] ReplaceMedia { clip_id: Id, media_id: Id },
    #[schemars(skip)] AddBin { name: String, #[serde(default)] parent: Option<Id> },
    #[schemars(skip)] UpdateBin { bin_id: Id, #[serde(default)] name: Option<String>, #[serde(default, deserialize_with = "nullable")] parent: Option<Option<Id>> },
    /// Delete a folder. What it held moves to the folder above.
    #[schemars(skip)] RemoveBin { bin_id: Id },
    #[schemars(skip)] SetProject { #[serde(default)] name: Option<String>, #[serde(default)] width: Option<u32>, #[serde(default)] height: Option<u32>, #[serde(default)] fps: Option<Rational>, #[serde(default)] background: Option<String>, #[serde(default)] template: Option<TemplateRef>, #[serde(default)] export: Option<serde_json::Value> },
    #[schemars(skip)] OpenSequence { sequence_id: Id },
    #[schemars(skip)] PasteClips { clips: Vec<PastedClip>, start: i64, #[serde(default)] track_id: Option<Id>, #[serde(default)] mode: PlaceMode },
    #[schemars(skip)] SetTracking { clip_id: Id, tracking: Vec<TrackingData> },
    #[schemars(skip)] PutClip { clip: Box<Clip>, #[serde(default)] track_id: Option<Id>, #[serde(default)] mode: PlaceMode },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PastedClip { pub track_id: Id, pub clip: Clip }

macro_rules! patch {
    ($(#[$m:meta])* $name:ident for $target:ty { $($(#[$fm:meta])* $f:ident : $t:ty),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
        #[serde(default, deny_unknown_fields)]
        pub struct $name { $($(#[$fm])* #[serde(skip_serializing_if = "Option::is_none")] pub $f: Option<$t>),* }
        impl $name { pub fn apply(self, t: &mut $target) { $(if let Some(v) = self.$f { t.$f = v; })* } }
    };
}
/// Distinguishes "leave alone" (missing) from "clear" (null).
fn nullable<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> { Option::<T>::deserialize(d).map(Some) }

patch!(TextPatch for TextProps { content: String, font: String, size: f64, weight: u16, italic: bool, underline: bool, uppercase: bool, align: TextAlign, color: String,
    #[serde(deserialize_with = "nullable")] color2: Option<String>, tracking: f64, line_height: f64, stroke_width: f64, stroke_color: String, shadow: f64, shadow_color: String, shadow_distance: f64, shadow_blur: f64, glow: f64,
    #[serde(deserialize_with = "nullable")] background: Option<String>, background_opacity: f64, background_padding: f64, background_radius: f64, wrap_width: f64, animation_in: TextAnimation, animation_out: TextAnimation, animation_frames: i64, highlight_color: String,
    accent: Vec<String>, strike: bool, hollow: bool, gradient_angle: f64, stroke2_width: f64, stroke2_color: String, shadow_angle: f64, #[serde(deserialize_with = "nullable")] glow_color: Option<String>, #[serde(deserialize_with = "nullable")] marker: Option<String>, marker_height: f64, background_lines: bool, background_stroke: f64, background_stroke_color: String, curve: f64 });
patch!(ShapePatch for ShapeProps { kind: String, width: f64, height: f64, #[serde(deserialize_with = "nullable")] fill: Option<String>, #[serde(deserialize_with = "nullable")] stroke: Option<String>, stroke_width: f64, corner_radius: f64, draw_on: i64, draw_to: f64, glow: f64,
    #[serde(deserialize_with = "nullable")] fill2: Option<String>, gradient_angle: f64, dash: Dash, shadow: f64, shadow_color: String, shadow_distance: f64, shadow_blur: f64 });
patch!(/// Sliders run -100..100; exposure is in stops; wheels are [r, g, b, master] in -1..1.
    GradePatch for Grade { exposure: f64, contrast: f64, saturation: f64, vibrance: f64, temperature: f64, tint: f64, highlights: f64, shadows: f64, whites: f64, blacks: f64, lift: [f64; 4], gamma: [f64; 4], gain: [f64; 4],
    curve_master: Vec<[f64; 2]>, curve_r: Vec<[f64; 2]>, curve_g: Vec<[f64; 2]>, curve_b: Vec<[f64; 2]>, hsl: [[f64; 3]; 8], /// `builtin:<name>` or the path of a .cube file.
    #[serde(deserialize_with = "nullable")] lut: Option<String>, lut_intensity: f64 });
patch!(AudioPatch for AudioProps { muted: bool, /// Frames.
    fade_in: i64, /// Frames.
    fade_out: i64, /// 0..1.
    noise_reduction: f64, /// Keep only the voice.
    voice_isolation: bool, /// Keep everything except the voice.
    background_only: bool, eq_low: f64, eq_mid: f64, eq_high: f64, is_voice: bool, /// Semitones, -12..12.
    pitch: f64, /// 0..1.
    echo: f64, /// 0..1.
    reverb: f64, through: Through, /// left or right for one microphone on both sides, both for a mono mix, swap to change sides.
    channels: Channels });

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ClipPatch {
    pub name: Option<String>, pub enabled: Option<bool>, pub blend: Option<BlendMode>, pub fit: Option<Fit>, pub reverse: Option<bool>, pub preserve_pitch: Option<bool>, pub frame_blend: Option<bool>,
    /// 0..1.
    pub motion_blur: Option<f64>, pub flip_h: Option<bool>, pub flip_v: Option<bool>, pub color: Option<String>,
    /// Hide the edges of a photo or video: fractions 0..0.95 from the left, top, right and bottom.
    pub crop: Option<[f64; 4]>,
    /// The 3D camera above moves this clip.
    pub three_d: Option<bool>,
    /// Continue the picture past its edges, so a moving 3D camera never shows an empty border.
    pub mirror_edges: Option<bool>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct TrackPatch { pub name: Option<String>, pub locked: Option<bool>, pub hidden: Option<bool>, pub muted: Option<bool>, pub solo: Option<bool>, pub volume_db: Option<f64>, /// -1 left .. 1 right.
    pub pan: Option<f64>, /// Reduction in dB while speech plays; 0 turns ducking off.
    pub ducking_db: Option<f64> }

/// What an edit changed, used for selection, AI scoping and messages.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Outcome { pub created: Vec<Id>, pub message: String }
