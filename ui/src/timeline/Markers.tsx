import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Flag, Trash2 } from "lucide-react";
import { app, edit, now, project, put, rate, seek, seqOf, useApp, usePlay } from "../hooks";
import { touch } from "../Preview";
import { timecode, type Sequence } from "../types";
import { cx, Icon, menu } from "../ui";

export type Mark = Sequence["markers"][number];
export const COLOURS: [string, string][] = [["Amber", "#f0b429"], ["Red", "#f0665f"], ["Green", "#43c98a"], ["Blue", "#4a9bf0"], ["Purple", "#a08bf7"], ["Pink", "#ee7dbf"], ["Teal", "#2dd4c4"], ["White", "#dfe3e8"]];
const set = (m: Mark, o: object, label: string) => edit([{ operation: "update_marker", marker_id: m.id, ...o }], label);
/** A marker at the playhead. Its name can be typed at once, unless the video is playing: then marks can be tapped to the beat. */
export async function addMarker() {
  const p = project(); if (!p) return;
  const old = seqOf(p).markers, f = now(), here = old.find((m) => m.frame === f); if (here) return put({ marking: here.id });
  const n = old.length, v = await edit([{ operation: "add_marker", frame: f, name: `Marker ${n + 1}`, color: COLOURS[n % COLOURS.length][1] }], "Add marker");
  const m = v && seqOf(v.project).markers.find((m) => !old.some((o) => o.id === m.id)); if (m && !usePlay.getState().playing) put({ marking: m.id });
}
const drop = (m: Mark) => edit([{ operation: "remove_marker", marker_id: m.id }], "Delete marker");
export function markerMenu(e: React.MouseEvent, m: Mark, all: Mark[]) {
  e.stopPropagation(); menu(e, [{ label: "Rename…", run: () => put({ marking: m.id }) }, { label: "Colour", items: COLOURS.map(([n, c]) => ({ label: n, on: m.color === c, run: () => set(m, { color: c }, "Marker colour") })) }, { label: "Move to the playhead", run: () => set(m, { frame: now() }, "Move marker") }, null, { label: "Delete marker", run: () => drop(m) }, { label: "Delete all markers", run: () => edit(all.map((m) => ({ operation: "remove_marker", marker_id: m.id })), "Delete markers") }]);
}
/** Named flags under the ruler. A flag shows as much of its name as fits before the next one. */
export function Flags({ list, zoom, view, snap }: { list: Mark[]; zoom: number; view: number[]; snap: (f: number, skip: number) => number }) {
  const [d, setD] = useState<{ id: string; frame: number } | null>(null), marking = useApp((s) => s.marking);
  const down = (e: React.PointerEvent, m: Mark) => {
    if (e.button) return; e.stopPropagation(); const x0 = e.clientX; let to: number | null = null;
    const go = (q: PointerEvent) => { if (to === null && Math.abs(q.clientX - x0) < 4) return; to = Math.max(0, snap(Math.round(m.frame + (q.clientX - x0) / zoom), m.frame)); setD({ id: m.id, frame: to }); };
    const up = async () => { removeEventListener("pointermove", go); removeEventListener("pointerup", up); if (to === null) { touch(); seek(m.frame); } else if (to !== m.frame) await set(m, { frame: to }, "Move marker"); setD(null); };
    addEventListener("pointermove", go); addEventListener("pointerup", up);
  };
  return <div className="flags">{list.map((m, i) => { const f = d?.id === m.id ? d.frame : m.frame, x = f * zoom, room = d ? 160 : ((list[i + 1]?.frame ?? Infinity) - m.frame) * zoom - 2; if (x > view[1] + 60 || x < view[0] - 260) return null;
    return <button key={m.id} className={cx("flag", room < 26 && "tight", marking === m.id && "on")} style={{ left: x, background: m.color || COLOURS[0][1], maxWidth: Math.max(7, Math.min(220, room)) }} title={`${m.name}\nClick to go there, drag to move it, double-click to rename`} onPointerDown={(e) => down(e, m)} onDoubleClick={() => put({ marking: m.id })} onContextMenu={(e) => markerMenu(e, m, list)}>{room >= 26 && m.name}</button>; })}</div>;
}
/** Thin lines through the tracks, so clips can be lined up with a marker by eye. */
export const FlagLines = ({ list, zoom, view, head }: { list: Mark[]; zoom: number; view: number[]; head: number }) => <>{list.filter((m) => m.frame * zoom > view[0] - 10 && m.frame * zoom < view[1] + 10).map((m) => <i key={m.id} className="flagline" style={{ left: head + m.frame * zoom, background: m.color || COLOURS[0][1] }} />)}</>;

/** The small card for a marker's name and colour. */
export function MarkerCard({ spot }: { spot: (f: number) => { x: number; y: number } }) {
  const id = useApp((s) => s.marking), m = useApp((s) => (s.marking && s.st?.open ? seqOf(s.st.project).markers.find((m) => m.id === s.marking) : undefined)), [t, setT] = useState(""), box = useRef<HTMLDivElement>(null), input = useRef<HTMLInputElement>(null), name = useRef(""); name.current = t;
  useLayoutEffect(() => { if (m) { setT(m.name); setTimeout(() => input.current?.select()); } }, [id]);
  const done = () => { const v = name.current.trim(), n = m; put({ marking: null }); if (n && v && v !== n.name) set(n, { name: v }, "Rename marker"); };
  useEffect(() => { if (!m) return; const f = (e: PointerEvent) => { if (!box.current?.contains(e.target as Node)) done(); }; addEventListener("pointerdown", f, true); return () => removeEventListener("pointerdown", f, true); }, [id, m?.name]);
  if (!m) return null; const p = spot(m.frame), r = project()!.settings.fps;
  return createPortal(<div ref={box} className="mcard" role="dialog" aria-label="Marker" style={{ left: Math.max(8, Math.min(innerWidth - 236, p.x - 20)), top: Math.max(8, p.y - 104) }}><header><Flag size={12} style={{ color: m.color }} /><b>Marker</b><time>{timecode(m.frame, r).slice(rate() ? 3 : 0)}</time><Icon label="Delete marker" onClick={() => { put({ marking: null }); drop(m); }}><Trash2 size={12} /></Icon></header>
    <input ref={input} autoFocus className="text" aria-label="Marker name" value={t} maxLength={80} onChange={(e) => setT(e.target.value)} onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Enter") done(); if (e.key === "Escape") put({ marking: null }); }} />
    <div className="dots" role="group" aria-label="Marker colour">{COLOURS.map(([n, c]) => <button key={c} title={n} aria-label={n} aria-pressed={m.color === c} className={cx(m.color === c && "on")} style={{ background: c }} onClick={() => set(m, { color: c }, "Marker colour")} />)}</div></div>, document.body);
}
