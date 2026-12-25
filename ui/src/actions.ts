import { act, allClips, app, edit, findClip, mediaOf, now, project, put, rate, seek, seqOf, setting, toast, useApp, type MenuItem } from "./hooks";
import { CURVES, MOVES } from "./curves";
import { props, useGraph } from "./panels/Graph";
import { touch } from "./Preview";
import { at, nice, type Clip, type Cmd, type Easing, type Key, type Project } from "./types";
import { setWs, usual, useLayout, ws, type Saved } from "./workspace";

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
const chosen = () => { const p = project(); return app().sel.map((i) => findClip(p, i)).filter((x) => !!x).map((x) => x!); };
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
export const duplicateMenu = (): MenuItem[] => [{ label: "After it, on the timeline", key: "⌘D", run: () => duplicate(false) }, { label: "Above it, as an overlay", key: "⇧⌘D", run: () => duplicate(true) }];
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
export function detach() { const l = need(); if (!l) return; const m = mediaOf(project(), l[0].clip); if (m?.kind !== "video" || !m.has_audio || l[0].track.kind !== "video") return toast("Select a video with sound"); return edit([{ operation: "detach_audio", clip_id: l[0].clip.id }], "Detach sound").then((v) => { if (v) put({ sel: mates([l[0].clip.id]) }); }); }

// Keyframes
const MOVE = ["transform.x", "transform.y", "transform.scale", "transform.rotation", "transform.opacity"];
/** What the keyframe buttons act on: the open graph's property, or the whole transform. */
export function keyed(c: Clip, kind: string) {
  const all = props(c, app().lib), g = useGraph.getState().path, one = app().dock && all.find((x) => x.path === g);
  if (one) return [one];
  return all.filter((x) => (kind === "audio" ? x.path === "audio.volume_db" : c.source.type === "adjustment" ? x.path === "transform.opacity" : MOVE.includes(x.path)));
}
export function addKey() {
  const l = need(); if (!l) return; const { clip: c, track } = l[0], f = now() - c.start;
  if (f < 0 || f >= c.duration) return toast("Move the playhead over the clip first");
  const list = keyed(c, track.kind), has = list.every((x) => x.p.keyframes?.some((k) => k.frame === f));
  return edit(list.map((x) => (has ? { operation: "remove_keyframe", clip_id: c.id, property: x.path, frame: f } : { operation: "add_keyframe", clip_id: c.id, property: x.path, keyframe: { frame: f, value: at(x.p, f), easing: x.p.keyframes?.find((k) => k.frame === f)?.easing ?? "ease_in_out" } })) as Cmd[], has ? "Remove keyframe" : "Add keyframe");
}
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

const tall = (n: number) => setting("timeline_height", n);
export const LAYOUTS: [string, string, () => void][] = [
  ["default", "Standard", () => { put({ leftOpen: true, rightOpen: true, dock: false }); setWs({ ...usual(), rail: ws().rail, tools: ws().tools, bar: ws().bar }); tall(300); }],
  ["preview", "Big preview", () => { put({ leftOpen: false, rightOpen: false, dock: false }); tall(200); }],
  ["timeline", "Long timeline", () => { put({ leftOpen: true, rightOpen: true, dock: false }); tall(420); }],
  ["motion", "Motion", () => { put({ leftOpen: true, tab: "keyframes", rightOpen: true, right: "props", clipTab: "keyframes", dock: true }); tall(230); }],
  ["colour", "Colour", () => { put({ leftOpen: true, rightOpen: true, right: "props", tab: "colour", clipTab: "colour", dock: false }); tall(220); }],
];
export const layoutMenu = (): MenuItem[] => { const mine = (app().settings.layouts ?? []) as Saved[]; return [...LAYOUTS.map(([, l, f]) => ({ label: l, run: f })), ...(mine.length ? [null, ...mine.map((l) => ({ label: l.name, run: () => useLayout(l) }))] : []), null, { label: "Customise the workspace…", run: () => put({ custom: true }) }]; };
export { useApp, rate };
