export type Easing = "linear" | "hold" | "ease_in" | "ease_out" | "ease_in_out" | "bounce" | "elastic" | { bezier: [number, number, number, number] };
export type Key = { frame: number; value: number; easing?: Easing };
export type Param = { value: number; keyframes?: Key[] };
export type Fps = { num: number; den: number };
export type Media = { id: string; name: string; path: string; kind: "video" | "audio" | "image" | "svg"; duration: number; fps: number; width: number; height: number; has_audio: boolean; codec: string; size: number; bin: string | null; proxy: string | null; offline: boolean; favorite: boolean; sequence: { pattern: string; start: number; count: number } | null; origin: string | null; imported: number; tags: string[]; label: string | null; rating: number; notes: string; poster: number | null; marks: [number, number] | null; proxy_off: boolean };
export type Tag = { id: string; name: string; color: string };
export type Rule = { field: string; op: string; value: any };
export type Collection = { id: string; name: string; description: string; color: string; items: string[]; rules: Rule[]; all: boolean };
export type Subclip = { id: string; media_id: string; name: string; start: number; end: number };
export type Bin = { id: string; name: string; parent: string | null };
/** A file shown by itself in the player, away from the timeline. */
export type Viewed = { media: string; fps: Fps; frames: number; rate: number; proxy: boolean; full: boolean; width: number; height: number };
export type Effect = { id: string; kind: string; enabled: boolean; params: Record<string, Param> };
export type Transition = { kind: string; duration: number; easing: Easing; direction: "left" | "right" | "up" | "down"; intensity: number; motion_blur?: boolean };
export type Slot = "in" | "out" | "combo";
export type ClipAnimation = { kind: string; duration: number; intensity: number; offset?: number };
export type AnimationDef = { new?: boolean; id: string; name: string; category: string; combo: boolean; seconds: number; adjustable: boolean };
export type Mask = { id: string; shape: "rectangle" | "ellipse" | "polygon"; mode: string; inverted: boolean; x: Param; y: Param; width: Param; height: Param; rotation: Param; feather: Param; opacity: Param; corner_radius: number; points: [number, number][] };
export type TextProps = { content: string; font: string; size: number; weight: number; italic: boolean; underline: boolean; uppercase: boolean; align: "left" | "center" | "right"; color: string; color2: string | null; tracking: number; line_height: number; stroke_width: number; stroke_color: string; shadow: number; shadow_color: string; shadow_distance: number; shadow_blur: number; glow: number; background: string | null; background_opacity: number; background_padding: number; background_radius: number; wrap_width: number; animation_in: string; animation_out: string; animation_frames: number; highlight_color: string;
  // Left out by the engine while they are at their usual value.
  accent?: string[]; strike?: boolean; hollow?: boolean; gradient_angle?: number; stroke2_width?: number; stroke2_color?: string; shadow_angle?: number; glow_color?: string | null; marker?: string | null; marker_height?: number; background_lines?: boolean; background_stroke?: number; background_stroke_color?: string; curve?: number };
export type Shape = { kind: string; width: number; height: number; fill: string | null; stroke: string | null; stroke_width: number; corner_radius: number; draw_on: number; draw_to?: number; glow: number; fill2?: string | null; gradient_angle?: number; dash?: "solid" | "dashed" | "dotted"; shadow?: number; shadow_color?: string; shadow_distance?: number; shadow_blur?: number };
export type Source = { type: "media"; media_id: string } | { type: "text"; text: TextProps } | { type: "shape"; shape: Shape } | { type: "solid"; color: string } | { type: "adjustment" } | { type: "sequence"; sequence_id: string };
export type Grade = { intensity: Param; exposure: number; contrast: number; saturation: number; vibrance: number; temperature: number; tint: number; highlights: number; shadows: number; whites: number; blacks: number; lift: number[]; gamma: number[]; gain: number[]; curve_master: [number, number][]; curve_r: [number, number][]; curve_g: [number, number][]; curve_b: [number, number][]; hsl: number[][]; lut: string | null; lut_intensity: number };
export type Clip = { id: string; name: string; start: number; duration: number; source_in: number; source: Source; enabled: boolean; transform: Record<"x" | "y" | "z" | "rotation_x" | "rotation_y" | "scale" | "scale_x" | "scale_y" | "rotation" | "opacity" | "anchor_x" | "anchor_y", Param> & { flip_h: boolean; flip_v: boolean }; three_d?: boolean; mirror_edges?: boolean; camera?: Record<"lens" | "focus" | "blur", Param>; fit: "cover" | "contain" | "stretch"; crop?: [number, number, number, number]; group?: string; link?: string; blend: string; speed: Param; reverse: boolean; preserve_pitch: boolean; frame_blend: boolean; motion_blur: number; effects: Effect[]; grade: Grade; masks: Mask[]; transition_in: Transition | null; transition_out: Transition | null; animation_in: ClipAnimation | null; animation_out: ClipAnimation | null; animation_combo: ClipAnimation | null; audio: { volume_db: Param; pan: Param; muted: boolean; fade_in: number; fade_out: number; noise_reduction: number; voice_isolation: boolean; background_only: boolean; eq_low: number; eq_mid: number; eq_high: number; is_voice: boolean; pitch?: number; echo?: number; reverb?: number; through?: string; channels?: string }; tracking: { id: string; name: string; mode: string; first_frame: number; count: number }[] };
export type Track = { id: string; name: string; kind: "video" | "audio"; locked: boolean; hidden: boolean; muted: boolean; solo: boolean; volume_db: number; pan?: number; ducking_db: number; clips: Clip[] };
export type Sequence = { id: string; name: string; tracks: Track[]; markers: { id: string; frame: number; name: string; color: string }[] };
export type Project = { id: string; name: string; settings: { width: number; height: number; fps: Fps; background: string }; media: Media[]; bins: Bin[]; tags: Tag[]; collections: Collection[]; subclips: Subclip[]; sequences: Sequence[]; active_sequence: string; template: { id: string; name: string } | null; export: any };
export type Draft = { summary: string; changes: string[]; after: boolean; cost: number | null; model: string; sent: string; input_tokens: number; output_tokens: number };
export type State = { open: boolean; stamp?: number; base?: number | null; project: Project; path: string; revision: number; dirty: boolean; undo: string | null; redo: string | null; history: string[]; ai_busy: boolean; draft: Draft | null; created?: string[]; next?: number; message?: string };
export type ParamDef = { id: string; name: string; min: number; max: number; default: number; unit?: string; kind?: "slider" | "toggle" | "color" };
export type EffectDef = { id: string; name: string; category: string; description: string; params: ParamDef[]; needs_matte: boolean; wants_matte: boolean; plugin: string | null; group: string; new?: boolean };
export type Library = { languages: [string, string, string][]; effects: EffectDef[]; transitions: { id: string; name: string; category: string; directional: boolean; plugin: string | null; new?: boolean }[]; animations: AnimationDef[]; graphics: { id: string; name: string; category: string; about: string; seconds: number; lines: [string, string][]; more: boolean }[]; elements: { id: string; name: string; category: string; width: number; height: number; fill: string | null; stroke: string | null; stroke_width: number }[]; sounds: { id: string; name: string; category: string; seconds: number; bpm: number }[]; fonts: string[]; looks: { id: string; name: string }[]; texts: { id: string; name: string; category: string; y: number; text: TextProps }[]; scenes: string[]; backdrops: string[]; template_categories: string[]; person_tools: boolean; local_captions: boolean; better_captions: boolean; translator: boolean };
export type Task = { id: string; kind: string; title: string; progress: number; note: string; state: "running" | "done" | "failed" | "cancelled"; error: string; result: any; started: number; paused: boolean };
export type Job = { id: string; name: string; options: any; width: number; height: number; state: "waiting" | "rendering" | "done" | "failed" | "cancelled"; done: number; total: number; started: number; finished: number; error: string; bytes: number };
export type Status = { revision: number; dirty: boolean; playing: boolean; frame: number; quality: number; loop: [number, number] | null; volume: number; tasks: Task[]; exports: Job[]; problems: string[]; error: string; recording: Recording | null; demo: string | null; audition: boolean; level: "light" | "normal" | "strong"; /** What an AI app asked the window to show, and how many times one changed settings. */ show: Show | null; changes: number; source: Viewed | null; media_rev: number; imports: { total: number; open: number; failed: number; paused: boolean; now: { name: string; state: string } | null } };
export type Show = { n: number; panel?: string; clip_ids?: string[]; media_ids?: string[]; dialog?: string; settings_page?: string; fit_timeline?: boolean; home?: boolean };
export type Recording = { task: string; kind: "voice" | "screen"; phase: "opening" | "counting" | "recording" | "saving"; seconds: number; level: number; sound: boolean };
export type Provider = { id: string; name: string; key_url: string; usage_url: string; access: string; data: string; speech: boolean; images: boolean; transcription: boolean; connected: boolean | null; consent: boolean | null; frames: boolean | null; models: { id: string; name: string; input: number | null; output: number | null }[] | null; model: string | null; checked: number | null };
export type Cmd = { operation: string; [k: string]: any };

function bez(a: number, b: number, t: number) { const u = 1 - t; return 3 * u * u * t * a + 3 * u * t * t * b + t * t * t; }
export function ease(e: Easing | undefined, t: number): number {
  if (!e || e === "linear") return t;
  if (e === "hold") return 0;
  if (e === "elastic") return t <= 0 || t >= 1 ? t : 2 ** (-10 * t) * Math.sin(((t * 10 - 0.75) * Math.PI * 2) / 3) + 1;
  if (e === "bounce") { const [o, add] = t < 1 / 2.75 ? [0, 0] : t < 2 / 2.75 ? [1.5, 0.75] : t < 2.5 / 2.75 ? [2.25, 0.9375] : [2.625, 0.984375], u = t - o / 2.75; return 7.5625 * u * u + add; }
  const [x1, y1, x2, y2] = typeof e === "object" ? e.bezier : e === "ease_in" ? [0.42, 0, 1, 1] : e === "ease_out" ? [0, 0, 0.58, 1] : [0.42, 0, 0.58, 1];
  let lo = 0, hi = 1;
  for (let i = 0; i < 24; i++) { const m = (lo + hi) / 2; if (bez(x1, x2, m) < t) lo = m; else hi = m; }
  return bez(y1, y2, (lo + hi) / 2);
}
export function at(p: Param | undefined, f: number): number {
  if (!p) return 0;
  const k = p.keyframes;
  if (!k?.length) return p.value;
  if (f <= k[0].frame) return k[0].value;
  for (let i = 0; i < k.length - 1; i++) if (f < k[i + 1].frame) return k[i].value + (k[i + 1].value - k[i].value) * ease(k[i].easing, (f - k[i].frame) / (k[i + 1].frame - k[i].frame));
  return k[k.length - 1].value;
}
export const fps = (f: Fps) => f.num / f.den;
export function timecode(frame: number, f: Fps) { const r = Math.round(fps(f)), n = Math.max(0, Math.round(frame)); const s = Math.floor(n / r), p = (v: number) => String(v).padStart(2, "0"); return `${p(Math.floor(s / 3600))}:${p(Math.floor(s / 60) % 60)}:${p(s % 60)}:${p(n % r)}`; }
export const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
export const bytes = (n: number) => (n > 1e9 ? (n / 1e9).toFixed(2) + " GB" : n > 1e6 ? (n / 1e6).toFixed(1) + " MB" : (n ? Math.max(1, Math.round(n / 1e3)) : 0) + " KB");
export const nice = (s: string) => { const t = s.replace(/_/g, " "); return t.charAt(0).toUpperCase() + t.slice(1); };
export const money = (v: number | null | undefined) => (v == null ? "see provider" : v < 0.01 ? "under $0.01" : "$" + v.toFixed(2));
/** Seconds of source shown at a clip frame. */
export function sourceAt(c: Clip, r: number) {
  const v = Math.max(0.01, c.speed.value);
  if (!c.speed.keyframes?.length) return (f: number) => (c.source_in + (c.reverse ? c.duration - f : f) * v) / r;
  const n = 120, s = [0];
  for (let i = 0; i < n; i++) s.push(s[i] + (at(c.speed, ((i + 0.5) / n) * c.duration) * c.duration) / n);
  const g = (f: number) => { const x = Math.min(1, Math.max(0, f / c.duration)) * n, i = Math.min(n - 1, Math.floor(x)); return s[i] + (s[i + 1] - s[i]) * (x - i); };
  return (f: number) => (c.source_in + (c.reverse ? s[n] - g(f) : g(f))) / r;
}
export const RATES: [string, string][] = [["24000/1001", "23.976"], ["24/1", "24"], ["25/1", "25"], ["30000/1001", "29.97"], ["30/1", "30"], ["50/1", "50"], ["60000/1001", "59.94"], ["60/1", "60"], ["120/1", "120"]];
