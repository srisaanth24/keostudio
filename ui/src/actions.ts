import { act, allClips, app, edit, findClip, mediaOf, now, project, put, rate, seek, seqOf, setting, toast, useApp, type MenuItem } from "./hooks";
import { hint } from "./shortcuts";
import { CURVES, MOVES } from "./curves";
import { props, useGraph } from "./panels/Graph";
import { base, touch } from "./Preview";
import { at, nice, type Clip, type Cmd, type Easing, type Key, type Project } from "./types";
import { plan, PLANS, useLayout, type Saved } from "./workspace";

/** The clip that was clicked first, then every clip grouped or linked with the given ones. */
export function mates(ids: string[], p: Project | null = project()): string[] {
  const all = allClips(p), s = new Set(ids);
  if (!all.some((c) => c.group || c.link)) return ids;
  for (let n = 0; n !== s.size; ) { n = s.size; const near = all.filter((c) => s.has(c.id)), g = new Set(near.map((c) => c.group).filter(Boolean)), l = new Set(near.map((c) => c.link).filter(Boolean)); for (const c of all) if ((c.group && g.has(c.group)) || (c.link && l.has(c.link))) s.add(c.id); }
  return [...s];
}
/** Every clip can be selected by itself. Moving and cutting still carry its group and its sound along, unless that is switched off. */
export const joined = () => app().settings.move_linked !== false;
export const together = (ids: string[], p: Project | null = project()) => (joined() ? mates(ids, p) : ids);
/** Picture and sound that belong together, without the rest of a group. */
export const linked = (c: Clip, p = project()) => (c.link && joined() ? allClips(p).filter((x) => x.link === c.link && !findClip(p, x.id)?.track.locked) : [c]);
export const chosen = () => { const p = project(); return app().sel.map((i) => findClip(p, i)).filter((x) => !!x).map((x) => x!); };
const need = (n = 1) => { const c = chosen(); if (c.length < n) toast(n > 1 ? "Select two or more clips first" : "Select a clip first"); return c.length >= n ? c : null; };

/** Cut away everything before or after the playhead. */
export function trimTo(edge: "start" | "end") {
  const f = now(), p = project(), l = (app().sel.length ? chosen() : allClips(p).map((c) => findClip(p, c.id)!)).filter((x) => !x.track.locked && f > x.clip.start && f < x.clip.start + x.clip.duration);
  if (!l.length) return toast("Move the playhead over a clip to trim it");
  return edit(l.map((x) => ({ operation: "trim_clip", clip_id: x.clip.id, [edge]: f, ripple: !!app().settings.ripple_trim })), edge === "start" ? "Trim the start" : "Trim the end");
}
/** The selected clips and the ones that share their group or link. */
const withSame = (k: "group" | "link") => { const all = allClips(project()), s = new Set(all.filter((c) => app().sel.includes(c.id)).map((c) => c[k]).filter(Boolean)); return all.filter((c) => c[k] && s.has(c[k])).map((c) => c.id); };
export function toggleGroup() { const l = need(1); if (!l) return; if (l.every((x) => x.clip.group)) return edit([{ operation: "ungroup_clips", clip_ids: withSame("group") }], "Ungroup"); if (need(2)) return edit([{ operation: "group_clips", clip_ids: app().sel }], "Group"); }
export function toggleLink() { const l = need(1); if (!l) return; if (l.every((x) => x.clip.link)) return edit([{ operation: "unlink_clips", clip_ids: withSame("link") }], "Unlink"); if (need(2)) return edit([{ operation: "link_clips", clip_ids: app().sel }], "Link"); }
/** A copy either follows the clip on the timeline, or lies over it as an overlay. */
export const duplicate = async (above = false) => {
  if (!need()) return; const ids = app().sel, v = await edit([{ operation: "duplicate_clips", clip_ids: above ? ids : together(ids), above }], above ? "Duplicate as overlay" : "Duplicate");
  if (v?.created) put({ sel: above || !joined() ? v.created : v.created.slice(0, ids.length), right: "props" });
  if (v) toast(above ? "The copy lies over the original. Move or resize it in the player." : "The copy follows the original", "info", { label: above ? "Place after instead" : "Overlay instead", run: () => act("undo").then(() => { put({ sel: ids }); duplicate(!above); }) });
};
export const duplicateMenu = (): MenuItem[] => [{ label: "After it, on the timeline", key: hint("duplicate"), run: () => duplicate(false) }, { label: "Above it, as an overlay", key: hint("overlay"), run: () => duplicate(true) }];
/** Moves a clip to the track above or below, making one when there is no room. */
export async function raise(d: 1 | -1, id = app().sel[0]) {
  const p = project(), f = findClip(p, id); if (!p || !f) return toast("Select a clip first");
  if (f.track.locked) return toast("That track is locked");
  const { clip: c, track: t } = f, all = seqOf(p).tracks, i = all.indexOf(t), n = all[i + (t.kind === "video" ? d : -d)], end = c.start + c.duration, label = d > 0 ? "Move up a track" : "Move down a track";
  const go = (track_id: string) => [{ operation: "move_clip", clip_id: c.id, start: c.start, track_id }];
  if (n?.kind === t.kind && !n.locked && !n.clips.some((x) => x.start < end && x.start + x.duration > c.start)) return edit(go(n.id), label);
  if (n?.kind !== t.kind && t.clips.length === 1) return toast(d > 0 ? "This is already the top track" : "This is already the bottom track");
  const key = "raise-" + Date.now(), a = await edit([{ operation: "add_track", kind: t.kind, index: (t.kind === "video") === d > 0 ? i + 1 : i }], label, key); if (a?.created) return edit(go(a.created[0]), label, key);
}
export const canCrop = (c?: Clip) => { const m = mediaOf(project(), c); return !!m && m.kind !== "audio"; };
export function crop() { const l = need(); if (!l) return; if (!canCrop(l[0].clip)) return toast("Select a video or picture to crop"); put({ modal: { kind: "crop", clip: l[0].clip.id } }); }
const hasSound = (c?: Clip) => { const m = mediaOf(project(), c); return !!m && (m.kind === "audio" || m.has_audio); };
/** Audio separation: take the sound off the video, keep only one part of it, or give voice and background a track each. */
export function separate(what: "video" | "voice" | "background" | "both" | "whole") {
  const l = need()?.filter((x) => hasSound(x.clip)); if (!l) return; if (!l.length) return toast("Select a clip with sound");
  if (what === "video") { const v = l.filter((x) => x.track.kind === "video" && !x.clip.audio.muted); if (!v.length) return toast("Select a video that still has its sound"); return edit(v.map((x) => ({ operation: "detach_audio", clip_id: x.clip.id })), "Separate sound from video").then((r) => { if (r) { put({ sel: mates(v.map((x) => x.clip.id)) }); toast("The sound is on its own track now"); } }); }
  // A video whose sound was already taken off passes the request on to that sound.
  const t = l.map((x) => (x.clip.audio.muted && x.clip.link ? allClips(project()).find((c) => c.link === x.clip.link && !c.audio.muted && hasSound(c)) ?? x.clip : x.clip)).filter((c, i, a) => a.indexOf(c) === i);
  if (what === "both") return edit(t.map((c) => ({ operation: "separate_audio", clip_id: c.id })), "Separate voice and background").then((r) => { if (r?.created) { put({ sel: r.created.slice(0, 1) }); toast("Voice and background each have a track. The first time, they take a moment to prepare."); } });
  return edit(t.map((c) => ({ operation: "set_audio", clip_id: c.id, audio: { voice_isolation: what === "voice", background_only: what === "background", ...(what === "voice" ? { is_voice: true } : {}) } })), what === "voice" ? "Voice only" : what === "background" ? "Background only" : "Whole sound");
}
export const separateMenu = (): MenuItem[] => { const p = project(), c = findClip(p, app().sel[0]), a = c?.clip.audio, off = !hasSound(c?.clip); return [{ label: "Sound off the video", key: hint("detach"), off: off || c?.track.kind !== "video" || a?.muted, run: () => separate("video") }, { label: "Voice and background on two tracks", key: hint("separate"), off, run: () => separate("both") }, null, { label: "Voice only", on: !!a?.voice_isolation, off, run: () => separate("voice") }, { label: "Background only", on: !!a?.background_only, off, run: () => separate("background") }, { label: "Whole sound", on: !!a && !a.voice_isolation && !a.background_only, off, run: () => separate("whole") }]; };
export const detach = () => separate("video");

// Keyframes
const MOVE = ["transform.x", "transform.y", "transform.scale", "transform.rotation", "transform.opacity"];
/** What the keyframe buttons act on: the open graph's property, or the whole transform. */
export function keyed(c: Clip, kind: string) {
  const all = props(c, app().lib), g = useGraph.getState().path, one = app().dock && all.find((x) => x.path === g);
  if (one) return [one];
  if (c.camera) return all.filter((x) => x.path.startsWith("transform.") || x.path === "camera.lens");
  return all.filter((x) => (kind === "audio" ? x.path === "audio.volume_db" : c.source.type === "adjustment" ? x.path === "transform.opacity" : MOVE.includes(x.path)));
}
/** Adds keyframes for the movement of the selected clips, or takes them away when they are already there. */
export function addKey(at0?: number) {
  const frame = typeof at0 === "number" ? at0 : now(), l = need()?.filter((x) => !x.track.locked && frame >= x.clip.start && frame < x.clip.start + x.clip.duration); if (!l) return; if (!l.length) return toast("Move the playhead over the clip first");
  const list = l.flatMap(({ clip: c, track }) => keyed(c, track.kind).map((x) => ({ c, x, f: frame - c.start }))), has = list.every(({ x, f }) => x.p.keyframes?.some((k) => k.frame === f));
  return edit(list.map(({ c, x, f }) => (has ? { operation: "remove_keyframe", clip_id: c.id, property: x.path, frame: f } : { operation: "add_keyframe", clip_id: c.id, property: x.path, keyframe: { frame: f, value: at(x.p, f), easing: x.p.keyframes?.find((k) => k.frame === f)?.easing ?? "ease_in_out" } })) as Cmd[], has ? "Remove keyframe" : "Add keyframe");
}
/** Keyframes for one kind of movement at a time. */
export const KEYSETS: Record<string, [string, string[]]> = { position: ["Position", ["transform.x", "transform.y"]], scale: ["Size", ["transform.scale"]], rotation: ["Rotation", ["transform.rotation"]], opacity: ["Opacity", ["transform.opacity"]], volume: ["Volume", ["audio.volume_db"]], camera: ["3D camera", ["transform.rotation_x", "transform.rotation_y", "transform.z"]] };
/** Adds or removes keyframes of one kind, at the playhead or at a frame of the timeline, on every selected clip that is there. */
export function keyFor(set: string, frame = now()) {
  const l = need()?.filter((x) => !x.track.locked && frame >= x.clip.start && frame < x.clip.start + x.clip.duration); if (!l) return; if (!l.length) return toast("Move the playhead over the clip first");
  const [name, paths] = KEYSETS[set], cmds: Cmd[] = [], on = l.map(({ clip: c }) => ({ c, f: frame - c.start, p: props(c, app().lib).filter((x) => paths.includes(x.path)) })).filter((x) => x.p.length); if (!on.length) return toast(`This clip has no ${name.toLowerCase()} to animate`);
  const has = on.every((x) => x.p.every((q) => q.p.keyframes?.some((k) => k.frame === x.f)));
  for (const { c, f, p } of on) for (const q of p) cmds.push(has ? { operation: "remove_keyframe", clip_id: c.id, property: q.path, frame: f } : { operation: "add_keyframe", clip_id: c.id, property: q.path, keyframe: { frame: f, value: at(q.p, f), easing: q.p.keyframes?.find((k) => k.frame === f)?.easing ?? "ease_in_out" } });
  return edit(cmds, `${has ? "Remove" : "Add"} ${name.toLowerCase()} keyframe`);
}
const framesOf = (c: Clip) => [...new Set([...props(c, app().lib), { p: c.speed }, { p: c.audio.pan }].flatMap((x: any) => x.p.keyframes?.map((k: Key) => k.frame) ?? []))] as number[];
/** Takes away the keyframes at the playhead, or all of them. */
export function dropKeys(all = false) {
  const l = need(); if (!l) return; const cmds = l.filter((x) => !x.track.locked).map(({ clip: c }) => ({ operation: "remove_keyframes", clip_id: c.id, frames: framesOf(c).filter((f) => all || f === now() - c.start) })).filter((x) => x.frames.length);
  if (!cmds.length) return toast(all ? "This clip has no keyframes" : "There is no keyframe at the playhead"); return edit(cmds, all ? "Remove all keyframes" : "Remove keyframes").then((v) => v && put({ keysel: null }));
}
/** Moves the chosen keyframes, or the ones at the playhead, by a frame. */
export function shiftKeys(d: number) {
  const k = app().keysel ?? (() => { const f = findClip(project(), app().sel[0])?.clip; return f && framesOf(f).includes(now() - f.start) ? { clip: f.id, frames: [now() - f.start] } : null; })(), c = k && findClip(project(), k.clip)?.clip; if (!k || !c) return toast("Choose a keyframe on the clip first");
  if (k.frames.some((f) => f + d < 0 || f + d >= c.duration)) return; return edit([{ operation: "move_keyframes", clip_id: c.id, frames: k.frames, delta: d }], "Move keyframes", "shiftkeys" + c.id).then((v) => v && put({ keysel: { clip: c.id, frames: k.frames.map((f) => f + d) } }));
}
export const keyMenuFor = (frame: number): MenuItem[] => [...Object.entries(KEYSETS).filter(([k]) => k !== "volume" || hasSound(findClip(project(), app().sel[0])?.clip)).map(([k, [n]]) => ({ label: n, key: hint("key_" + k), run: () => keyFor(k, frame) }))];
export function mute() { const l = need()?.filter((x) => hasSound(x.clip)); if (!l) return; if (!l.length) return toast("Select a clip with sound"); const on = !l.every((x) => x.clip.audio.muted); return edit(l.map((x) => ({ operation: "set_audio", clip_id: x.clip.id, audio: { muted: on } })), on ? "Mute" : "Unmute"); }
export function jumpKey(d: number) {
  const l = need(); if (!l) return; const { clip: c } = l[0], f = now() - c.start, all = props(c, app().lib), g = app().dock && all.find((x) => x.path === useGraph.getState().path);
  const k = [...new Set((g ? [g] : all).flatMap((x) => x.p.keyframes?.map((k) => k.frame) ?? []))].sort((a, b) => a - b), n = d > 0 ? k.find((x) => x > f) : k.reverse().find((x) => x < f);
  if (n === undefined) return toast(k.length ? (d > 0 ? "No later keyframe" : "No earlier keyframe") : "This clip has no keyframes yet");
  touch(); seek(c.start + n);
}
/** Gives the keyframes on these frames a curve, for every setting that has one there. */
export function easeKeys(c: Clip, frames: number[], e: Easing) {
  const l = props(c, app().lib).filter((x) => x.p.keyframes?.some((k) => frames.includes(k.frame))); if (!l.length) return;
  return edit(l.map((x) => ({ operation: "set_keyframes", clip_id: c.id, property: x.path, keyframes: x.p.keyframes!.map((k) => (frames.includes(k.frame) ? { ...k, easing: e } : k)) })), "Change curve");
}
/** Writes a ready-made movement as ordinary keyframes, starting from how the clip looks now. */
export function applyMove(id: string) {
  const l = need()?.filter((x) => x.track.kind === "video"), m = MOVES.find((m) => m.id === id), p = project(); if (!l || !m || !p) return; if (!l.length) return toast("Select a video, picture, text or element");
  const r = rate(), cmds = l.flatMap(({ clip: c }): Cmd[] => {
    const last = c.duration - 1; if (last < 2) return [];
    const len = Math.max(2, Math.min(last, Math.round((m.seconds ?? 1e9) * r))), loops = m.at === "all" && m.seconds ? Math.min(200, Math.max(1, Math.floor(last / len))) : 1, from = m.at === "end" ? last - len : 0, to = from + len * loops;
    return Object.entries(m.keys).filter(([k]) => c.source.type !== "adjustment" || k === "opacity").map(([k, list]) => {
      const q = (c.transform as any)[k], v0 = at(q, m.at === "end" ? from : m.at === "start" ? to : 0), unit = k === "x" ? p.settings.width : k === "y" ? p.settings.height : 1, val = (v: number) => (k === "scale" || k === "opacity" ? v0 * v : v0 + v * unit);
      const made = new Map<number, Key>(); for (let n = 0; n < loops; n++) for (const [t, v, e] of list!) made.set(from + n * len + Math.round(t * len), { frame: from + n * len + Math.round(t * len), value: Math.round(val(v) * 1000) / 1000, easing: CURVES.find((x) => x.id === e)?.ease ?? "linear" });
      const keep = (q.keyframes ?? []).filter((x: Key) => x.frame < from || x.frame > to);
      return { operation: "set_keyframes", clip_id: c.id, property: "transform." + k, keyframes: [...keep, ...made.values()].sort((a: Key, b: Key) => a.frame - b.frame) };
    });
  });
  if (!cmds.length) return toast("That clip is too short"); return edit(cmds, m.name);
}
export const openGraph = (path?: string) => { if (path) useGraph.setState({ path, sel: null }); put({ dock: path ? true : !app().dock }); };

// Motion paths
const SHAPES: Record<string, (a: number) => [number, number][]> = {
  line: (a) => [[-a, 0], [a, 0]], curve: (a) => Array.from({ length: 5 }, (_, i) => [-a + (i / 4) * 2 * a, -Math.sin((i / 4) * Math.PI) * a * 0.7]),
  rectangle: (a) => [[-a, -a * 0.6], [a, -a * 0.6], [a, a * 0.6], [-a, a * 0.6], [-a, -a * 0.6]], circle: (a) => Array.from({ length: 9 }, (_, i) => [Math.sin((i / 8) * 2 * Math.PI) * a * 0.7, -Math.cos((i / 8) * 2 * Math.PI) * a * 0.7]),
};
/** Turns points into keyframes with even speed. A round path keeps few keyframes: each one carries the bend to the next in its curve, so the movement has no corners. */
export function pathKeys(c: Clip, pts: [number, number][], ease: string, label: string) {
  const len = pts.map((q, i) => (i ? Math.hypot(q[0] - pts[i - 1][0], q[1] - pts[i - 1][1]) : 0)), sum = len.reduce((a, b) => a + b, 0) || 1, used = new Set<number>(); let run = 0;
  const keys = pts.map((q, i) => { run += len[i]; return { f: Math.round((run / sum) * (c.duration - 1)), q: [...q] }; }).filter((k) => !used.has(k.f) && used.add(k.f)), round = ease === "round" && keys.length > 2, closed = Math.hypot(pts[0][0] - pts.at(-1)![0], pts[0][1] - pts.at(-1)![1]) < 1;
  // A curve is a share of the way between two values, so neighbours may not be exactly equal.
  if (round) for (const n of [0, 1]) for (let i = 1; i < keys.length; i++) if (Math.abs(keys[i].q[n] - keys[i - 1].q[n]) < 0.5) keys[i].q[n] = keys[i - 1].q[n] + 0.5;
  const slope = (i: number, n: number) => { const a = i ? keys[i - 1] : closed ? { f: keys.at(-2)!.f - keys.at(-1)!.f, q: keys.at(-2)!.q } : keys[0], b = i < keys.length - 1 ? keys[i + 1] : closed ? { f: keys[i].f + keys[1].f, q: keys[1].q } : keys[i]; return (b.q[n] - a.q[n]) / Math.max(1, b.f - a.f); };
  const bend = (i: number, n: number): Easing => { const a = keys[i], b = keys[i + 1]; if (!round || !b) return (round ? "linear" : ease) as Easing; const d = b.q[n] - a.q[n], t = (b.f - a.f) / 3, r = (v: number) => Math.round(v * 1000) / 1000; return { bezier: [0.3333, r((slope(i, n) * t) / d), 0.6667, r(1 - (slope(i + 1, n) * t) / d)] }; };
  return edit([0, 1].map((n) => ({ operation: "set_keyframes", clip_id: c.id, property: n ? "transform.y" : "transform.x", keyframes: keys.map((k, i) => ({ frame: k.f, value: Math.round(k.q[n] * 10) / 10, easing: bend(i, n) })) })), label);
}
/** Keeps only the points a hand-drawn line needs, so it stays easy to change afterwards. */
export function thin(p: [number, number][], off: number): [number, number][] {
  if (p.length < 3) return p; const [a, b] = [p[0], p[p.length - 1]], L = Math.hypot(b[0] - a[0], b[1] - a[1]); let far = 0, at = 0;
  for (let i = 1; i < p.length - 1; i++) { const d = L < 1 ? Math.hypot(p[i][0] - a[0], p[i][1] - a[1]) : Math.abs((b[0] - a[0]) * (a[1] - p[i][1]) - (a[0] - p[i][0]) * (b[1] - a[1])) / L; if (d > far) { far = d; at = i; } }
  return far <= off ? [a, b] : [...thin(p.slice(0, at + 1), off).slice(0, -1), ...thin(p.slice(at), off)];
}
export function motionPath(kind: string) {
  const l = need(); if (!l) return; const c = l[0].clip, p = project()!, f = Math.max(0, Math.min(c.duration - 1, now() - c.start));
  if (l[0].track.kind !== "video" || c.source.type === "adjustment") return toast("Select a video, picture, text or element");
  const x = at(c.transform.x, f), y = at(c.transform.y, f);
  if (kind === "clear") return edit([["transform.x", x], ["transform.y", y]].flatMap(([k, v]) => [{ operation: "set_keyframes", clip_id: c.id, property: k, keyframes: [] }, { operation: "set_property", clip_id: c.id, property: k, value: v }]) as Cmd[], "Remove motion path");
  if (kind === "draw") return put({ overlay: { mode: "path" } });
  return pathKeys(c, SHAPES[kind](Math.min(p.settings.width, p.settings.height) * 0.25).map(([a, b]) => [a + x, b + y]), kind === "line" ? "ease_in_out" : kind === "rectangle" ? "linear" : "round", `${nice(kind)} motion path`);
}

// Backgrounds
export function background(effect: "remove_background" | "background_blur") { const l = need()?.filter((x) => x.track.kind === "video" && x.clip.source.type === "media"); if (!l) return; if (!l.length) return toast("Select a video or picture"); const v = l.filter((x) => !x.clip.effects.some((e) => e.kind === effect)); if (!v.length) return toast("Already on this clip"); return edit(v.map((x) => ({ operation: "add_effect", clip_id: x.clip.id, effect })), effect === "remove_background" ? "Remove background" : "Blur background").then((r) => r && put({ clipTab: "effects" })); }
/** Puts something behind a person: the clip moves up a track and the new background fills the space it left. */
export async function replaceBackground(to: { color?: string; scene?: string; media?: string }) {
  const l = need(); if (!l) return; const { clip: c, track: t } = l[0]; if (t.kind !== "video" || c.source.type !== "media") return toast("Select a video or picture of a person");
  const key = "background-" + Date.now(), start = c.start, end = c.start + c.duration, on = (id: string) => findClip(project(), id)?.clip;
  if (!c.effects.some((e) => e.kind === "remove_background") && !(await edit([{ operation: "add_effect", clip_id: c.id, effect: "remove_background" }], "Replace background", key))) return;
  const a = await edit([{ operation: "add_track", kind: "video" }], "Replace background", key); if (!a?.created) return;
  if (!(await edit([{ operation: "move_clip", clip_id: c.id, start, track_id: a.created[0] }], "Replace background", key))) return;
  if (to.color) await edit([{ operation: "add_solid", start, duration: end - start, color: to.color, track_id: t.id }], "Replace background", key);
  else for (let f = start, n = 0; f < end && n < 60; n++) { const r = to.scene ? await act("add_scene", { id: to.scene, start: f, track: t.id }) : await act("media_place", { items: [{ media: to.media }], start: f, track: t.id, what: "video" }); const made = r?.created?.map(on).find((x) => x && findClip(project(), x.id)?.track.kind === "video"); if (!made) break; const e = made.start + made.duration, still = mediaOf(project(), made)?.kind === "image"; if (e > end || still) { await edit([{ operation: "trim_clip", clip_id: made.id, end }], "Replace background"); break; } f = e; }
  put({ sel: [c.id] });
}

// The project's shape
export const ASPECTS: [string, number, number][] = [["16:9", 16, 9], ["9:16", 9, 16], ["1:1", 1, 1], ["4:5", 4, 5], ["4:3", 4, 3], ["21:9", 21, 9]];
export const aspectOf = (w: number, h: number) => ASPECTS.find(([, a, b]) => Math.abs(w / h - a / b) < 0.015)?.[0] ?? `${w}×${h}`;
export function setAspect(v: string) { const a = ASPECTS.find((x) => x[0] === v), p = project(); if (!a || !p) return; const s = Math.min(p.settings.width, p.settings.height), e = (x: number) => Math.round(x / 2) * 2, w = a[1] >= a[2] ? e((s * a[1]) / a[2]) : s, h = a[1] >= a[2] ? s : e((s * a[2]) / a[1]); return edit([{ operation: "set_project", width: w, height: h }], "Change frame shape"); }

/** Ready arrangements. They move the sections and leave your buttons as they are. */
export const LAYOUTS: [string, string, () => void][] = [
  ["default", "Standard", () => plan(PLANS.standard())],
  ["upright", "Vertical video", () => { const p = project()?.settings; plan(PLANS.upright(Math.min(p?.width ?? 9, p?.height ?? 16), Math.max(p?.width ?? 9, p?.height ?? 16))); }],
  ["preview", "Big preview", () => plan(PLANS.standard(210), { left: false, right: false })],
  ["timeline", "Long timeline", () => plan(PLANS.standard(440))],
  ["tall", "Tall side panels", () => plan(PLANS.tall())],
  ["under", "Panels on the right", () => plan(PLANS.under())],
  ["mirror", "Properties on the left", () => plan(PLANS.mirror())],
  ["top", "Timeline on top", () => plan(PLANS.top())],
  ["motion", "Motion", () => { plan(PLANS.standard(230), { graph: true }); put({ tab: "keyframes", right: "props", clipTab: "keyframes" }); }],
  ["colour", "Colour", () => { plan(PLANS.standard(220)); put({ right: "props", tab: "colour", clipTab: "colour" }); }],
];
export const layoutMenu = (): MenuItem[] => { const mine = (app().settings.layouts ?? []) as Saved[]; return [...LAYOUTS.map(([, l, f]) => ({ label: l, run: f })), ...(mine.length ? [null, ...mine.map((l) => ({ label: l.name, run: () => useLayout(l) }))] : []), null, { label: "Customise the workspace…", run: () => put({ custom: true }) }]; };
/** A clip that has a size in the picture. */
export const shown = (f?: { clip: Clip; track: { kind: string } } | null) => !!f && f.track.kind === "video" && !f.clip.camera && f.clip.source.type !== "adjustment";
const sizes = (label: string, to: (c: Clip, now: number) => Record<string, number>) => {
  const p = project(), l = app().sel.map((id) => findClip(p, id)).filter((f) => shown(f) && !f!.track.locked).map((f) => f!.clip); if (!l.length) return toast("Select a video, picture, title or shape first");
  return edit(l.flatMap((c) => { const f = Math.max(0, Math.min(c.duration - 1, now() - c.start)); return Object.entries(to(c, at(c.transform.scale, f))).map(([k, value]) => ({ operation: "set_property", clip_id: c.id, property: "transform." + k, value, frame: (c.transform as any)[k].keyframes?.length ? f : undefined })); }), label);
};
/** Makes the selected clips smaller or bigger. */
export const resize = (by: number) => sizes(by < 1 ? "Make smaller" : "Make bigger", (_, s) => ({ scale: Math.round(Math.max(0.02, Math.min(20, s * by)) * 1000) / 1000 }));
export const resizeTo = (how: "fit" | "fill" | "one") => sizes(how === "one" ? "Usual size" : how === "fit" ? "Fit in the frame" : "Fill the frame", (c): Record<string, number> => {
  if (how === "one") return { scale: 1 };
  const p = project()!, { width: W, height: H } = p.settings, f = Math.max(0, Math.min(c.duration - 1, now() - c.start)), t = c.transform, [w0, h0] = base(p, c, mediaOf(p, c)), r = (at(t.rotation, f) * Math.PI) / 180, w1 = w0 * at(t.scale_x, f), h1 = h0 * at(t.scale_y, f), a = Math.abs(Math.cos(r)), b = Math.abs(Math.sin(r));
  // The room it takes when it is turned; to fill, the frame is measured from the side of the clip instead.
  const s = how === "fit" ? Math.min(W / (w1 * a + h1 * b), H / (w1 * b + h1 * a)) : Math.max((W * a + H * b) / w1, (W * b + H * a) / h1); return { scale: Math.round(s * 1000) / 1000, x: 0, y: 0 };
});
/** Puts the selected clips against a side or the middle of the frame, whatever their size and turn. */
export const align = (x: -1 | 0 | 1 | null, y: -1 | 0 | 1 | null) => sizes("Align", (c, s): Record<string, number> => {
  const p = project()!, { width: W, height: H } = p.settings, f = Math.max(0, Math.min(c.duration - 1, now() - c.start)), t = c.transform, [w0, h0] = base(p, c, mediaOf(p, c)), r = (at(t.rotation, f) * Math.PI) / 180, w = w0 * s * at(t.scale_x, f), h = h0 * s * at(t.scale_y, f), a = Math.abs(Math.cos(r)), b = Math.abs(Math.sin(r));
  return { ...(x === null ? {} : { x: Math.round((x * (W - (w * a + h * b))) / 2) }), ...(y === null ? {} : { y: Math.round((y * (H - (w * b + h * a))) / 2) }) };
});
/** A quarter turn, from wherever the clip stands now. */
export const turn = (by: 90 | -90) => sizes(by > 0 ? "Turn right" : "Turn left", (c) => { const v = at(c.transform.rotation, Math.max(0, now() - c.start)) + by; return { rotation: v > 180 ? v - 360 : v < -180 ? v + 360 : v }; });
/** Something behind a clip that does not fill the frame: a blurred copy of itself, or one colour. */
export async function backdrop(what: "blur" | string) {
  const p = project(), l = (need() ?? []).filter((x) => x.track.kind === "video" && !x.track.locked && x.clip.source.type === "media" && canCrop(x.clip)); if (!p || !l.length) return app().sel.length ? toast("Select a video or picture") : undefined;
  const key = "backdrop-" + Date.now(), label = what === "blur" ? "Blurred background" : "Colour background", ids = l.map((x) => x.clip.id);
  if (what === "blur") {
    for (const x of l) {
      // The copy goes below, so that titles and captions over the clip stay where they are.
      const q = seqOf(project()!), at0 = q.tracks.findIndex((t) => t.id === x.track.id), under = q.tracks[at0 - 1], end = x.clip.start + x.clip.duration, free = under?.kind === "video" && !under.locked && !under.hidden && !under.clips.some((c) => c.start < end && c.start + c.duration > x.clip.start);
      const below = free ? under.id : (await edit([{ operation: "add_track", kind: "video", index: at0 }], label, key))?.created?.[0]; if (!below) return;
      const had = new Set(seqOf(project()!).tracks.map((t) => t.id)), copy = (await edit([{ operation: "duplicate_clips", clip_ids: [x.clip.id], above: true }], label, key))?.created?.at(-1); if (!copy) return;
      const extra = seqOf(project()!).tracks.filter((t) => !had.has(t.id)).map((t) => t.id), still = [["x", 0], ["y", 0], ["rotation", 0], ["scale", 1]] as const;
      await edit([{ operation: "move_clip", clip_id: copy, start: x.clip.start, track_id: below }, ...extra.map((track_id) => ({ operation: "remove_track", track_id })), { operation: "set_clip", clip_id: copy, options: { fit: "cover" } }, ...still.flatMap(([k, value]) => [{ operation: "set_keyframes", clip_id: copy, property: "transform." + k, keyframes: [] }, { operation: "set_property", clip_id: copy, property: "transform." + k, value }]), { operation: "add_effect", clip_id: copy, effect: "gaussian_blur", params: { radius: 60 } }, { operation: "set_audio", clip_id: copy, audio: { muted: true } },
        { operation: "set_clip", clip_id: x.clip.id, options: { fit: "contain" } }, { operation: "group_clips", clip_ids: [x.clip.id, copy] }], label, key);
    }
    put({ sel: ids }); return toast("The clip lies on a blurred copy of itself. Both move together.", "good");
  }
  const t = await edit([{ operation: "add_track", kind: "video", index: seqOf(p).tracks.indexOf(l.reduce((a, b) => (seqOf(p).tracks.indexOf(a.track) < seqOf(p).tracks.indexOf(b.track) ? a : b)).track) }], label, key), track_id = t?.created?.[0]; if (!track_id) return;
  await edit([...l.map((x) => ({ operation: "add_solid", start: x.clip.start, duration: x.clip.duration, track_id, color: what })), ...ids.map((clip_id) => ({ operation: "set_clip", clip_id, options: { fit: "contain" } }))], label, key);
  put({ sel: ids });
}
/** Everything on the timeline from the playhead on, or up to it. */
export function selectSide(after: boolean) {
  const f = now(), l = seqOf(project()!).tracks.filter((t) => !t.locked).flatMap((t) => t.clips).filter((c) => (after ? c.start + c.duration > f : c.start < f));
  if (!l.length) return toast(after ? "Nothing comes after the playhead" : "Nothing comes before the playhead");
  put({ sel: l.map((c) => c.id), focus: "timeline" } as any); toast(`${l.length} ${l.length === 1 ? "clip" : "clips"} selected`);
}
export { useApp, rate };
