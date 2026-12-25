import { act, allClips, app, edit, findClip, mediaOf, now, project, put, rate, seek, toast, useApp, type MenuItem } from "./hooks";
import { props, useGraph } from "./panels/Graph";
import { touch } from "./Preview";
import { at, nice, type Clip, type Cmd, type Project } from "./types";

/** The clip that was clicked first, then every clip grouped or linked with the given ones. */
export function mates(ids: string[], p: Project | null = project()): string[] {
  const all = allClips(p), s = new Set(ids);
  if (!all.some((c) => c.group || c.link)) return ids;
  for (let n = 0; n !== s.size; ) { n = s.size; const near = all.filter((c) => s.has(c.id)), g = new Set(near.map((c) => c.group).filter(Boolean)), l = new Set(near.map((c) => c.link).filter(Boolean)); for (const c of all) if ((c.group && g.has(c.group)) || (c.link && l.has(c.link))) s.add(c.id); }
  return [...s];
}
/** Picture and sound that belong together, without the rest of a group. */
export const linked = (c: Clip, p = project()) => (c.link ? allClips(p).filter((x) => x.link === c.link && !findClip(p, x.id)?.track.locked) : [c]);
const chosen = () => { const p = project(); return app().sel.map((i) => findClip(p, i)).filter((x) => !!x).map((x) => x!); };
const need = (n = 1) => { const c = chosen(); if (c.length < n) toast(n > 1 ? "Select two or more clips first" : "Select a clip first"); return c.length >= n ? c : null; };

/** Cut away everything before or after the playhead. */
export function trimTo(edge: "start" | "end") {
  const f = now(), p = project(), l = (app().sel.length ? chosen() : allClips(p).map((c) => findClip(p, c.id)!)).filter((x) => !x.track.locked && f > x.clip.start && f < x.clip.start + x.clip.duration);
  if (!l.length) return toast("Move the playhead over a clip to trim it");
  return edit(l.map((x) => ({ operation: "trim_clip", clip_id: x.clip.id, [edge]: f, ripple: !!app().settings.ripple_trim })), edge === "start" ? "Trim the start" : "Trim the end");
}
export function toggleGroup() { const l = need(1); if (!l) return; if (l.every((x) => x.clip.group)) return edit([{ operation: "ungroup_clips", clip_ids: app().sel }], "Ungroup"); if (need(2)) return edit([{ operation: "group_clips", clip_ids: app().sel }], "Group"); }
export function toggleLink() { const l = need(1); if (!l) return; if (l.every((x) => x.clip.link)) return edit([{ operation: "unlink_clips", clip_ids: app().sel }], "Unlink").then((v) => { if (v) put({ sel: app().sel.slice(0, 1) }); }); if (need(2)) return edit([{ operation: "link_clips", clip_ids: app().sel }], "Link"); }
export const duplicate = () => { if (need()) return edit([{ operation: "duplicate_clips", clip_ids: app().sel }], "Duplicate"); };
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
export const openGraph = (path?: string) => { if (path) useGraph.setState({ path, sel: null }); put({ dock: path ? true : !app().dock }); };

// Motion paths
const SHAPES: Record<string, (a: number) => [number, number][]> = {
  line: (a) => [[-a, 0], [a, 0]], curve: (a) => Array.from({ length: 7 }, (_, i) => [-a + (i / 6) * 2 * a, -Math.sin((i / 6) * Math.PI) * a * 0.7]),
  rectangle: (a) => [[-a, -a * 0.6], [a, -a * 0.6], [a, a * 0.6], [-a, a * 0.6], [-a, -a * 0.6]], circle: (a) => Array.from({ length: 17 }, (_, i) => [Math.sin((i / 16) * 2 * Math.PI) * a * 0.7, -Math.cos((i / 16) * 2 * Math.PI) * a * 0.7]),
};
export function pathKeys(c: Clip, pts: [number, number][], ease: string, label: string) {
  const len = pts.map((q, i) => (i ? Math.hypot(q[0] - pts[i - 1][0], q[1] - pts[i - 1][1]) : 0)), sum = len.reduce((a, b) => a + b, 0) || 1; let run = 0; const used = new Set<number>();
  // Even speed along the whole path.
  const keys = pts.map((q, i) => { run += len[i]; return { frame: Math.round((run / sum) * (c.duration - 1)), q }; }).filter((k) => !used.has(k.frame) && used.add(k.frame));
  return edit([0, 1].map((n) => ({ operation: "set_keyframes", clip_id: c.id, property: n ? "transform.y" : "transform.x", keyframes: keys.map((k) => ({ frame: k.frame, value: Math.round(k.q[n]), easing: ease })) })), label);
}
export function motionPath(kind: string) {
  const l = need(); if (!l) return; const c = l[0].clip, p = project()!, f = Math.max(0, Math.min(c.duration - 1, now() - c.start));
  if (l[0].track.kind !== "video" || c.source.type === "adjustment") return toast("Select a video, picture, text or element");
  const x = at(c.transform.x, f), y = at(c.transform.y, f);
  if (kind === "clear") return edit([["transform.x", x], ["transform.y", y]].flatMap(([k, v]) => [{ operation: "set_keyframes", clip_id: c.id, property: k, keyframes: [] }, { operation: "set_property", clip_id: c.id, property: k, value: v }]) as Cmd[], "Remove motion path");
  if (kind === "draw") return put({ overlay: { mode: "path" } });
  return pathKeys(c, SHAPES[kind](Math.min(p.settings.width, p.settings.height) * 0.25).map(([a, b]) => [a + x, b + y]), kind === "line" ? "ease_in_out" : "linear", `${nice(kind)} motion path`);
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

export const LAYOUTS: [string, string, () => void][] = [
  ["default", "Standard", () => put({ leftOpen: true, rightOpen: true, dock: false, settings: { ...app().settings, timeline_height: 300 } })],
  ["preview", "Big preview", () => put({ leftOpen: false, rightOpen: false, dock: false, settings: { ...app().settings, timeline_height: 200 } })],
  ["timeline", "Long timeline", () => put({ leftOpen: true, rightOpen: true, dock: false, settings: { ...app().settings, timeline_height: 420 } })],
  ["motion", "Motion", () => put({ leftOpen: false, rightOpen: true, right: "props", clipTab: "keyframes", dock: true, settings: { ...app().settings, timeline_height: 230 } })],
  ["colour", "Colour", () => put({ leftOpen: true, rightOpen: true, right: "props", tab: "colour", clipTab: "colour", dock: false, settings: { ...app().settings, timeline_height: 220 } })],
];
export const layoutMenu = (): MenuItem[] => LAYOUTS.map(([, l, f]) => ({ label: l, run: f }));
export { useApp, rate };
