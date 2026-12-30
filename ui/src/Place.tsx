import { GripVertical } from "lucide-react";
import { useEffect, useLayoutEffect, useState } from "react";
import { app, put, setting, toast, useApp, type MenuItem } from "./store";
import { Icon, menu } from "./ui";
import { setWs, useWs, ws, type Place } from "./workspace";

/** Where the timeline can be. At the left or right the preview beside it is as tall as the window. */
export const PLACED: [Place, string][] = [["bottom", "At the bottom"], ["top", "At the top"], ["left", "Left, with a tall preview"], ["right", "Right, with a tall preview"], ["float", "In a floating window"]];
export const beside = (p: Place) => p === "left" || p === "right";
type Box = { x: number; y: number; w: number; h: number };
const MIN_W = 460, MIN_H = 190;
/** Keeps a floating timeline inside the window, whatever size the window has now. */
export const inWindow = (b: Box): Box => { const w = Math.max(MIN_W, Math.min(b.w, innerWidth - 16)), h = Math.max(MIN_H, Math.min(b.h, innerHeight - 58)); return { w, h, x: Math.round(Math.max(8, Math.min(b.x, innerWidth - w - 8))), y: Math.round(Math.max(48, Math.min(b.y, innerHeight - h - 8))) }; };
export const placeTimeline = (timeline: Place, box?: Box) => setWs({ timeline, ...(box ? { box: inWindow(box) } : {}) });
export const placeMenu = (): MenuItem[] => [...PLACED.map(([k, label]) => ({ label, on: ws().timeline === k, run: () => placeTimeline(k) })), null, { label: "Usual place and size", run: () => { setWs({ timeline: "bottom", pw: 0, box: null }); setting("timeline_height", 300); } }];

const desk = () => document.querySelector(".desk")!.getBoundingClientRect();
const float = (x: number, y: number): Box => { const b = ws().box ?? { x: 0, y: 0, w: Math.min(900, innerWidth * 0.62), h: 300 }; return inWindow({ ...b, x: x - 16, y: y - 18 }); };
/** What letting go at a point does: near an edge the timeline settles there, anywhere else it floats. */
export function landing(x: number, y: number): { at: Place; box: Box } {
  const d = desk(), fx = (x - d.left) / d.width, fy = (y - d.top) / d.height, half = d.width * 0.62, low = Math.min(320, d.height * 0.45);
  if (fy > 0.86) return { at: "bottom", box: { x: d.left, y: d.bottom - low, w: d.width, h: low } };
  if (fy < 0.1) return { at: "top", box: { x: d.left, y: d.top, w: d.width, h: low } };
  if (fx < 0.14) return { at: "left", box: { x: d.left, y: d.bottom - low, w: half, h: low } };
  if (fx > 0.86) return { at: "right", box: { x: d.right - half, y: d.bottom - low, w: half, h: low } };
  return { at: "float", box: float(x, y) };
}
let show: ((v: null | ReturnType<typeof landing>) => void) | null = null;
/** Drags the timeline by its handle or, when it floats, by its bar. A press without a move opens the list of places. */
export function carryTimeline(e: React.PointerEvent, tap = false) {
  if (e.button) return; e.preventDefault(); e.stopPropagation();
  const x0 = e.clientX, y0 = e.clientY, from = ws().timeline === "float" && ws().box ? inWindow(ws().box!) : null, at = { clientX: x0, clientY: y0, preventDefault() {} };
  let to: ReturnType<typeof landing> | null = null;
  const m = (q: PointerEvent) => {
    if (!to && Math.hypot(q.clientX - x0, q.clientY - y0) < 6) return;
    to = landing(q.clientX, q.clientY); if (to.at === "float" && from) to.box = inWindow({ ...from, x: from.x + q.clientX - x0, y: from.y + q.clientY - y0 });
    show?.(to);
  };
  const end = () => { removeEventListener("pointermove", m); removeEventListener("pointerup", u); removeEventListener("keydown", k, true); show?.(null); };
  const u = () => { end(); if (to) placeTimeline(to.at, to.at === "float" ? to.box : undefined); else if (tap) menu(at, placeMenu()); };
  const k = (q: KeyboardEvent) => { if (q.key === "Escape") { q.stopPropagation(); end(); } };
  addEventListener("pointermove", m); addEventListener("pointerup", u); addEventListener("keydown", k, true);
}
export const TimelineHandle = () => <Icon label="Move the timeline: drag it anywhere, or click to choose" className="carry" data-help="move-timeline" onPointerDown={(e: React.PointerEvent) => carryTimeline(e, true)} onClick={(e) => { if (!e.detail) menu(e, placeMenu()); }}><GripVertical size={14} /></Icon>;
/** Shows where the timeline will land while it is carried. */
export function Landing() {
  const [v, set] = useState<null | ReturnType<typeof landing>>(null);
  useEffect(() => { show = set; return () => { show = null; }; }, []);
  if (!v) return null;
  return <div className="landing"><i className="t" /><i className="b" /><i className="l" /><i className="r" /><div style={{ left: v.box.x, top: v.box.y, width: v.box.w, height: v.box.h }}><b>{PLACED.find((x) => x[0] === v.at)![1]}</b></div></div>;
}
/** The edges of a floating timeline that change its size. */
export function Edges() {
  const pull = (e: React.PointerEvent, side: string) => {
    if (e.button) return; e.preventDefault(); e.stopPropagation(); const b = inWindow(ws().box!), x0 = e.clientX, y0 = e.clientY;
    const m = (q: PointerEvent) => { const dx = q.clientX - x0, dy = q.clientY - y0, n = { ...b }; if (side.includes("e")) n.w = Math.min(b.w + dx, innerWidth - 8 - b.x); if (side.includes("s")) n.h = Math.min(b.h + dy, innerHeight - 8 - b.y); if (side.includes("w")) { n.w = Math.max(MIN_W, Math.min(b.w - dx, b.x + b.w - 8)); n.x = b.x + b.w - n.w; } if (side.includes("n")) { n.h = Math.max(MIN_H, Math.min(b.h - dy, b.y + b.h - 48)); n.y = b.y + b.h - n.h; } setWs({ box: inWindow(n) }, false); };
    const u = () => { removeEventListener("pointermove", m); removeEventListener("pointerup", u); setWs({}); }; addEventListener("pointermove", m); addEventListener("pointerup", u);
  };
  return <>{["n", "e", "s", "w", "nw", "ne", "sw", "se"].map((s) => <i key={s} className={"edge " + s} onPointerDown={(e) => pull(e, s)} />)}</>;
}
/** How wide the tall preview is when nobody has pulled its edge: as wide as the picture needs, within reason. */
export function tallWidth(w: number, h: number) { const wide = ws().pw, room = innerWidth - 70, most = Math.max(280, room - (app().leftOpen && app().rightOpen ? ws().right + 290 : MIN_W)); return Math.round(Math.max(280, Math.min(most, wide || Math.min(room * 0.46, ((innerHeight - 150) * w) / h + 28)))); }
/** Offers the tall preview once when a project is upright and the timeline takes its height. */
export function useTallOffer(id: string | undefined, w = 0, h = 0) {
  const at = useWs().timeline, ready = useApp((s) => s.ready);
  useLayoutEffect(() => {
    if (!ready || !id || h <= w || beside(at) || at === "float" || ws().offered) return;
    const t = setTimeout(() => { setWs({ offered: true }); toast("This video is upright. The preview can use the whole height.", "info", { label: "Make it tall", run: () => { placeTimeline("left"); put({ toasts: app().toasts.filter((x) => x.action?.label !== "Make it tall") }); } }); }, 900);
    return () => clearTimeout(t);
  }, [id, h > w, at, ready]);
}
