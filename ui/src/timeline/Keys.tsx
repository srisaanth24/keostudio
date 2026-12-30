import { memo, useMemo, useState } from "react";
import { addKey, dropKeys, easeKeys, keyMenuFor, openGraph } from "../actions";
import { copyKeys, fitKeys, hasKeys, pasteKeys, repeatKeys, reverseKeys } from "../keytools";
import { hint } from "../shortcuts";
import { CURVES } from "../curves";
import { app, edit, now, put, seek, useApp } from "../hooks";
import { useGraph } from "../panels/Graph";
import { touch } from "../Preview";
import type { Clip } from "../types";
import { cx, menu } from "../ui";

/** Every frame of a clip that has a keyframe, whichever setting it belongs to. */
export function keysOf(c: Clip) { const s = new Set<number>(); const add = (p: any) => p?.keyframes?.forEach((k: any) => s.add(k.frame)); Object.values(c.transform).forEach((v) => typeof v === "object" && add(v)); if (c.camera) Object.values(c.camera).forEach(add); add(c.audio.volume_db); add(c.audio.pan); add(c.speed); add(c.grade.intensity); c.effects.forEach((e) => Object.values(e.params).forEach(add)); c.masks.forEach((m) => [m.x, m.y, m.width, m.height, m.rotation, m.feather, m.opacity].forEach(add)); return [...s].sort((a, b) => a - b); }

export const removeKeys = () => { const k = app().keysel; if (k) edit([{ operation: "remove_keyframes", clip_id: k.clip, frames: k.frames }], k.frames.length > 1 ? "Delete keyframes" : "Delete keyframe").then((v) => v && put({ keysel: null })); };
/** Drags the chosen keyframes along the clip. `move` hears the distance while dragging, and once more with null at the end. */
export function dragKeys(e: React.PointerEvent, c: Clip, k: number, all: number[], per: number, locked: boolean, move: (d: number | null) => void, property?: string) {
  if (e.button) return;
  e.stopPropagation(); e.preventDefault();
  const was = app().keysel?.clip === c.id ? app().keysel!.frames : [], multi = e.shiftKey || e.metaKey || e.ctrlKey, pick = multi ? (was.includes(k) ? was.filter((x) => x !== k) : [...was, k]) : was.includes(k) ? was : [k];
  put({ sel: app().sel.includes(c.id) ? app().sel : [c.id], keysel: pick.length ? { clip: c.id, frames: pick } : null }); useGraph.setState({ sel: k });
  if (locked || multi) return;
  const x0 = e.clientX, lo = -Math.min(...pick), hi = c.duration - 1 - Math.max(...pick), to = [now() - c.start, 0, c.duration - 1, ...all.filter((x) => !pick.includes(x))]; let d = 0, on = false;
  const go = (q: PointerEvent) => { if (!on && Math.abs(q.clientX - x0) < 3) return; on = true; let v = Math.round((q.clientX - x0) / per); if (app().settings.snapping !== false && !q.altKey) { const s = to.map((t) => t - k).find((t) => Math.abs(t - v) * per < 6); if (s !== undefined) v = s; } v = Math.min(hi, Math.max(lo, v)); if (v !== d) { d = v; move(d); } };
  const up = async () => {
    removeEventListener("pointermove", go); removeEventListener("pointerup", up); removeEventListener("pointercancel", up);
    if (!on) { if (was.length > 1) put({ keysel: { clip: c.id, frames: [k] } }); touch(); seek(c.start + k); return; }
    if (d && (await edit([{ operation: "move_keyframes", clip_id: c.id, frames: pick, delta: d, property }], pick.length > 1 ? "Move keyframes" : "Move keyframe"))) { put({ keysel: { clip: c.id, frames: pick.map((x) => x + d) } }); useGraph.setState({ sel: k + d }); }
    move(null);
  };
  addEventListener("pointermove", go); addEventListener("pointerup", up); addEventListener("pointercancel", up);
}
export const keyMenu = (e: React.MouseEvent, c: Clip, k: number, all: number[]) => {
  e.stopPropagation(); const was = app().keysel?.clip === c.id ? app().keysel!.frames : [], l = was.includes(k) ? was : [k];
  put({ sel: app().sel.includes(c.id) ? app().sel : [c.id], keysel: { clip: c.id, frames: l } });
  menu(e, [{ label: "Go to this keyframe", run: () => { touch(); seek(c.start + k); } }, { label: "Curve to the next one", items: CURVES.map((q) => ({ label: q.name, run: () => easeKeys(c, l, q.ease) })) }, null, { label: l.length > 1 ? `Copy ${l.length} keyframes` : "Copy the keyframes of this clip", key: hint("key_copy"), run: () => copyKeys() }, { label: "Paste keyframes at the playhead", key: hint("key_paste"), off: !hasKeys(), run: () => pasteKeys() }, { label: "Change", items: [{ label: "Reverse in time", run: () => reverseKeys() }, { label: "Fit to the whole clip", run: () => fitKeys() }, { label: "Repeat to the end", run: () => repeatKeys(false) }, { label: "There and back to the end", run: () => repeatKeys(true) }, { label: "More tools…", run: () => { put({ tab: "keyframes", leftOpen: true }); useGraph.setState({ tab: "tools" }); } }] }, null, { label: "Select all keyframes of this clip", run: () => put({ keysel: { clip: c.id, frames: all } }) }, { label: "Show in Keyframes", run: () => put({ tab: "keyframes", leftOpen: true }) }, { label: "Graph editor", key: hint("graph"), run: () => app().dock || openGraph() }, null, { label: l.length > 1 ? `Delete ${l.length} keyframes` : "Delete keyframe", key: hint("delete"), run: removeKeys }]);
};
export const Keys = memo(function Keys({ c, zoom, a, b, on, locked }: { c: Clip; zoom: number; a: number; b: number; on: boolean; locked: boolean }) {
  const pick = useApp((s) => (s.keysel?.clip === c.id ? s.keysel.frames : null)), [d, setD] = useState<number | null>(null), all = useMemo(() => keysOf(c).filter((k) => k >= 0 && k <= c.duration), [c]);
  if (!all.length && !on) return null;
  const frame = (e: React.MouseEvent) => c.start + Math.min(c.duration - 1, Math.max(0, Math.round((e.clientX - e.currentTarget.getBoundingClientRect().left) / zoom)));
  return <span className={cx("keys", on && "mine")}>
    {on && !locked && <s className="lane" title="Double-click to add a keyframe here. Right-click to choose which kind." onDoubleClick={(e) => { e.stopPropagation(); addKey(frame(e)); }} onContextMenu={(e) => { e.stopPropagation(); const f = frame(e); menu(e, [{ label: "Add keyframe here", run: () => addKey(f) }, null, ...keyMenuFor(f), null, { label: "Go here", run: () => { touch(); seek(f); } }, { label: "Remove all keyframes of this clip", key: hint("key_clear"), off: !all.length, run: () => dropKeys(true) }]); }} />}
    {all.filter((k) => k * zoom > a - 20 && k * zoom < b + 20).slice(0, 300).map((k) => <u key={k} className={cx(pick?.includes(k) && "on")} style={{ left: (k + (d && pick?.includes(k) ? d : 0)) * zoom }} title="Keyframe. Drag to move it, double-click to remove it, Shift-click to choose more." onPointerDown={(e) => app().tool !== "blade" && dragKeys(e, c, k, all, zoom, locked, setD)} onDoubleClick={(e) => { e.stopPropagation(); if (!locked) edit([{ operation: "remove_keyframes", clip_id: c.id, frames: [k] }], "Delete keyframe").then((v) => v && put({ keysel: null })); }} onContextMenu={(e) => keyMenu(e, c, k, all)} />)}</span>;
});
