import { X } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { create } from "zustand";
import { aim, insert, pull, sizeOf, solve, swap, without, type Grip, type Rect, type Side, type Target } from "./dock";
import { app, put, toast, useApp, type MenuItem } from "./store";
import { TABS } from "./tabs";
import { cx, Icon, menu } from "./ui";
import { area, parts, plan, PLANS, setWs, useWs, ws, type Workspace } from "./workspace";

const NAMES: Record<string, string> = { left: "Tools panel", player: "Player", right: "Properties", timeline: "Timeline", graph: "Graph editor", rail: "Panel buttons" };
export const nameOf = (p: string) => NAMES[p] ?? TABS.find((t) => "tab:" + t[0] === p)?.[1] ?? p;
/** What is carried now and where it would land, which section fills the window, and which one was just asked for. */
export const useDock = create<{ go: null | { p: string; to: Rect | null; say: string }; max: string | null; flash: string | null; top: string | null; size: [number, number] }>(() => ({ go: null, max: null, flash: null, top: null, size: [area.w, area.h] }));
const room = (): Rect => ({ x: 0, y: 0, w: area.w, h: area.h });
type Open = { leftOpen: boolean; rightOpen: boolean; dock: boolean };
export const seen = (w: Workspace, o: Open) => (p: string) => (p === "left" ? o.leftOpen : p === "right" ? o.rightOpen : p === "graph" ? o.dock : !w.gone.includes(p));
const now = () => seen(ws(), app());
export const isShown = (p: string) => now()(p);
/** Keeps a floating section inside the workspace, whatever size the window has now. */
export const inside = (b: Rect, p: string): Rect => { const [, , lw, lh] = sizeOf(p), w = Math.min(area.w - 8, Math.max(lw, b.w)), h = Math.min(area.h - 8, Math.max(lh, b.h)); return { w, h, x: Math.round(Math.max(4, Math.min(b.x, area.w - w - 4))), y: Math.round(Math.max(4, Math.min(b.y, area.h - h - 4))) }; };

let before: Pick<Workspace, "tree" | "floats" | "gone" | "railAt">[] = [];
const keep = () => { const { tree, floats, gone, railAt } = ws(); before = [...before.slice(-19), { tree, floats, gone, railAt }]; };
export const canUnmove = () => before.length > 0;
export const unmove = () => { const b = before.pop(); if (b) setWs(b); };
/** The workspace after a section was put somewhere. */
function placed(p: string, t: Target, b?: Rect): Partial<Workspace> {
  const w = ws(), floats = { ...w.floats }, gone = w.gone.filter((x) => x !== p); delete floats[p];
  if (t.side === "same") return {};
  if (t.side === "float") { const [fw, fh] = sizeOf(p); return { tree: without(w.tree, p), gone, floats: { ...floats, [p]: inside(b ?? w.floats[p] ?? { x: (area.w - fw) / 2, y: area.h - fh - 60, w: fw, h: fh }, p) } }; }
  return { tree: insert(w.tree, p, t.side, t.next, room(), now()), gone, floats };
}
const reveal = (p: string) => { if (p === "left") put({ leftOpen: true }); else if (p === "right") put({ rightOpen: true }); else if (p === "graph") put({ dock: true }); };
export const move = (p: string, side: Side | "float", next: string | null = null, b?: Rect) => { keep(); reveal(p); setWs(placed(p, { side, next }, b)); };
export const change = (a: string, b: string) => { const w = ws(); keep(); const f = { ...w.floats }, fa = f[a], fb = f[b]; if (fa && !fb) { delete f[a]; f[b] = inside(fa, b); } else if (fb && !fa) { delete f[b]; f[a] = inside(fb, a); } else if (fa && fb) { f[a] = fb; f[b] = fa; } setWs({ tree: swap(w.tree, a, b), floats: f }); };
export function hide(p: string) {
  if (useDock.getState().max === p) useDock.setState({ max: null });
  if (p === "left") put({ leftOpen: false }); else if (p === "right") put({ rightOpen: false }); else if (p === "graph") put({ dock: false });
  else if (p.startsWith("tab:")) { const w = ws(), floats = { ...w.floats }; delete floats[p]; keep(); setWs({ tree: without(w.tree, p), floats }); } else if (p !== "player") setWs({ gone: [...ws().gone, p] });
}
export const show = (p: string) => { reveal(p); if (ws().gone.includes(p)) setWs({ gone: ws().gone.filter((x) => x !== p) }); else if (p.startsWith("tab:") && !parts().includes(p)) move(p, "right", has("left") ? "left" : null); };
const has = (p: string) => parts().includes(p) && isShown(p);
const EDGES: [Side, string][] = [["left", "Along the left side"], ["right", "Along the right side"], ["top", "Along the top"], ["bottom", "Along the bottom"]];
/** Everything that can be done with a section, for a click on its bar and for the View menu. */
export function sectionMenu(p: string): MenuItem[] {
  const w = ws(), max = useDock.getState().max === p, others = parts(w).filter((x) => x !== p && isShown(x));
  return [...EDGES.map(([k, label]) => ({ label, run: () => move(p, k) })), { label: "In a floating window", on: !!w.floats[p], run: () => move(p, "float") }, null, { label: "Beside", off: !others.length, items: others.filter((o) => !w.floats[o]).map((o) => ({ label: nameOf(o), items: ([["left", "On its left"], ["right", "On its right"], ["top", "Above it"], ["bottom", "Below it"]] as [Side, string][]).map(([k, label]) => ({ label, run: () => move(p, k, o) })) })) }, { label: "Change places with", off: !others.length, items: others.map((o) => ({ label: nameOf(o), run: () => change(p, o) })) }, null,
    { label: "Fill the workspace", on: max, run: () => useDock.setState({ max: max ? null : p }) }, ...(p === "player" ? [] : [{ label: p.startsWith("tab:") ? "Close this section" : "Hide", run: () => hide(p) }]), null, { label: "Undo the last move", off: !canUnmove(), run: unmove }, { label: "Lock the sections in place", on: w.locked, run: () => setWs({ locked: !w.locked }) }, { label: "Usual places", run: usualPlaces }];
}
export const usualPlaces = () => { keep(); plan(PLANS.standard()); setWs({ railAt: "left" }); };
export const placeMenu = (): MenuItem[] => [...parts().map((p) => ({ label: nameOf(p), items: isShown(p) ? sectionMenu(p) : [{ label: "Show", run: () => show(p) }] })), { label: "Open a panel as its own section", items: TABS.filter((t) => !parts().includes("tab:" + t[0])).map((t) => ({ label: t[1], run: () => show("tab:" + t[0]) })) }, null, { label: "Undo the last move", off: !canUnmove(), run: unmove }, { label: "Lock the sections in place", on: ws().locked, run: () => setWs({ locked: !ws().locked }) }, { label: "Usual places", run: usualPlaces }];

const words = (t: Target) => (t.side === "float" ? "Floats here" : t.side === "same" ? "" : t.next ? { left: `Left of ${nameOf(t.next)}`, right: `Right of ${nameOf(t.next)}`, top: `Above ${nameOf(t.next)}`, bottom: `Below ${nameOf(t.next)}` }[t.side] : EDGES.find((e) => e[0] === t.side)![1]);
/** Carries a section to a new place. A press without a move opens its menu. With `map` the drag happens on the small map in Customise. */
export function carry(e: React.PointerEvent, p: string, o: { tap?: boolean; map?: HTMLElement } = {}) {
  if (e.button) return; if (!p.startsWith("tab:")) e.preventDefault(); e.stopPropagation();
  const x0 = e.clientX, y0 = e.clientY, r = (o.map ?? document.querySelector(".area")!).getBoundingClientRect(), k = o.map ? r.width / area.w : 1, w = ws(), from = w.floats[p] ? inside(w.floats[p], p) : null, at = solve(w.tree, room(), now()).at, spot = { clientX: x0, clientY: y0, preventDefault() {} };
  let to: Target | null = null, b: Rect | undefined, tick = 0;
  const look = (x: number, y: number) => {
    if (p === "rail") { const d = ([[x, "left"], [area.w - x, "right"], [y, "top"], [area.h - y, "bottom"]] as [number, Side][]).sort((q, z) => q[0] - z[0])[0][1]; to = { side: d, next: null }; useDock.setState({ go: { p, say: EDGES.find((q) => q[0] === d)![1], to: d === "left" ? { x: 0, y: 0, w: 60, h: area.h } : d === "right" ? { x: area.w - 60, y: 0, w: 60, h: area.h } : d === "top" ? { x: 0, y: 0, w: area.w, h: 46 } : { x: 0, y: area.h - 46, w: area.w, h: 46 } } }); return; }
    to = aim(x, y, room(), at, p, o.map ? 60 : 22); const [fw, fh] = sizeOf(p);
    b = from ? inside({ ...from, x: from.x + (x - (x0 - r.left) / k), y: from.y + (y - (y0 - r.top) / k) }, p) : inside({ x: x - 60, y: y - 8, w: Math.min(fw, area.w * 0.75), h: Math.min(fh, area.h * 0.75) }, p);
    const n = { ...w, ...placed(p, to, b) }; useDock.setState({ go: { p, say: words(to), to: to.side === "same" ? null : to.side === "float" ? b : solve(n.tree, room(), (q) => q === p || now()(q)).at[p] } });
  };
  const m = (q: PointerEvent) => { if (!to && Math.hypot(q.clientX - x0, q.clientY - y0) < 6) return; cancelAnimationFrame(tick); const x = (q.clientX - r.left) / k, y = (q.clientY - r.top) / k; if (!to) look(x, y); else tick = requestAnimationFrame(() => look(x, y)); };
  const end = () => { cancelAnimationFrame(tick); removeEventListener("pointermove", m); removeEventListener("pointerup", u); removeEventListener("pointercancel", end); removeEventListener("keydown", esc, true); useDock.setState({ go: null }); };
  const u = (q: PointerEvent) => { if (to) look((q.clientX - r.left) / k, (q.clientY - r.top) / k); end(); if (!to) { if (o.tap) menu(spot, sectionMenu(p)); } else if (p === "rail") { keep(); setWs({ railAt: to.side as Side }); } else if (to.side !== "same") { move(p, to.side, to.next, b); if (!app().settings.moved) { put({ settings: { ...app().settings, moved: true } }); toast("Moved. View, Sections can undo it.", "info", { label: "Undo", run: unmove }); } } };
  const esc = (q: KeyboardEvent) => { if (q.key === "Escape") { q.stopPropagation(); end(); } };
  addEventListener("pointermove", m); addEventListener("pointerup", u); addEventListener("pointercancel", end); addEventListener("keydown", esc, true);
}
const drag = (e: React.PointerEvent, f: (dx: number, dy: number) => void, done: () => void) => { if (e.button) return; e.preventDefault(); e.stopPropagation(); const x0 = e.clientX, y0 = e.clientY; let t = 0; const m = (q: PointerEvent) => { cancelAnimationFrame(t); t = requestAnimationFrame(() => f(q.clientX - x0, q.clientY - y0)); }, u = (q: PointerEvent) => { cancelAnimationFrame(t); f(q.clientX - x0, q.clientY - y0); removeEventListener("pointermove", m); removeEventListener("pointerup", u); done(); }; addEventListener("pointermove", m); addEventListener("pointerup", u); };
/** The edges of a floating section that change its size. */
function Edges({ p, b }: { p: string; b: Rect }) {
  const [, , lw, lh] = sizeOf(p), grow = (e: React.PointerEvent, s: string) => drag(e, (dx, dy) => { const n = { ...b }; if (s.includes("e")) n.w = Math.min(b.w + dx, area.w - 4 - b.x); if (s.includes("s")) n.h = Math.min(b.h + dy, area.h - 4 - b.y); if (s.includes("w")) { n.w = Math.max(lw, Math.min(b.w - dx, b.x + b.w - 4)); n.x = b.x + b.w - n.w; } if (s.includes("n")) { n.h = Math.max(lh, Math.min(b.h - dy, b.y + b.h - 4)); n.y = b.y + b.h - n.h; } setWs({ floats: { ...ws().floats, [p]: inside(n, p) } }, false); }, () => setWs({}));
  return <>{["n", "e", "s", "w", "nw", "ne", "sw", "se"].map((s) => <i key={s} className={"edge " + s} onPointerDown={(e) => grow(e, s)} />)}</>;
}
function GripLine({ g }: { g: Grip }) {
  const go = (e: React.PointerEvent) => { const t = ws().tree!; drag(e, (dx, dy) => setWs({ tree: pull(t, g, g.dir === "row" ? dx : dy, room(), now()) }, false), () => setWs({})); };
  const back = () => { const t = ws().tree!, a = "p" in g.a && g.a.p !== "player" ? g.a : "p" in g.b ? g.b : null; if (!a || !("p" in a)) return; const at = solve(t, room(), now()).at[a.p], i = g.dir === "row" ? 0 : 1, d = sizeOf(a.p)[i] - (i ? at.h : at.w); setWs({ tree: pull(t, g, a === g.a ? d : -d, room(), now()) }); };
  return <i className={cx("grip", g.dir === "col" && "flat")} style={{ left: g.x, top: g.y, width: g.w, height: g.h }} title="Drag to resize. Double-click for the usual size." onPointerDown={go} onDoubleClick={back} />;
}
/** Draws every section in its place. They are never taken apart when they move, so the player and the timeline keep what they were doing. */
export function Sections({ draw }: { draw: (p: string) => ReactNode }) {
  const w = useWs(), leftOpen = useApp((s) => s.leftOpen), rightOpen = useApp((s) => s.rightOpen), dock = useApp((s) => s.dock), tab = useApp((s) => s.tab), { max, flash, top } = useDock((s) => s) as any, el = useRef<HTMLDivElement>(null), [size, setSize] = useState<[number, number] | null>(null), vis = seen(w, { leftOpen, rightOpen, dock });
  useLayoutEffect(() => { const see = () => { const r = el.current!.getBoundingClientRect(), z = el.current!; Object.assign(area, { x: r.left, y: r.top, w: z.clientWidth, h: z.clientHeight }); setSize([z.clientWidth, z.clientHeight]); useDock.setState({ size: [z.clientWidth, z.clientHeight] }); }; see(); const o = new ResizeObserver(see); o.observe(el.current!); return () => o.disconnect(); }, []);
  // A panel that has its own section is shown there, not a second time in the tools panel.
  const all = parts(w), own = all.filter((p) => p.startsWith("tab:")).join(), was = useRef<[string, boolean]>([tab, leftOpen]);
  useEffect(() => { const mine = own.split(","); if (!mine.includes("tab:" + tab)) { was.current = [tab, leftOpen]; return; } const free = mine.includes("tab:" + was.current[0]) ? TABS.find((t) => !mine.includes("tab:" + t[0]))?.[0] : was.current[0]; if (!free) return; put({ tab: free as any, leftOpen: was.current[1] }); useDock.setState({ flash: "tab:" + tab, top: "tab:" + tab }); setTimeout(() => useDock.setState({ flash: null }), 700); }, [tab, leftOpen, own]);
  const full = max && all.includes(max) && vis(max) ? max : null, box = { x: 0, y: 0, w: size?.[0] ?? 0, h: size?.[1] ?? 0 }, { at, grips } = size ? solve(w.tree, box, vis) : { at: {} as Record<string, Rect>, grips: [] };
  return <div className="area" ref={el}>{size && all.filter((p) => (full ? p === full || p === "player" : vis(p))).map((p) => {
    const f = full === p ? null : w.floats[p] && inside(w.floats[p], p), r = full === p ? box : f ?? at[p]; if (!r) return null;
    return <div key={p} data-sec={p} className={cx("sec", "s-" + p.replace(":", "-"), f && "float", flash === p && "flash", full && full !== p && "under")} style={{ left: r.x, top: r.y, width: r.w, height: r.h, zIndex: full === p ? 34 : f ? (top === p ? 31 : 30) : undefined }} onPointerDownCapture={f && top !== p ? () => useDock.setState({ top: p }) : undefined}>
      {!w.locked && <div className="sbar" data-help={p === "timeline" ? "move-timeline" : p === "player" ? "move-section" : undefined} role="button" tabIndex={-1} aria-label={`Move ${nameOf(p)}`} title={`${nameOf(p)}: drag to move it anywhere, click for more, double-click to fill the workspace`} onPointerDown={(e) => carry(e, p, { tap: true })} onContextMenu={(e) => menu(e, sectionMenu(p))} onDoubleClick={() => { put({ menu: null }); useDock.setState({ max: full === p ? null : p }); }}><i />{(f || full === p) && <span>{nameOf(p)}</span>}{(f || full === p || p.startsWith("tab:")) && p !== "player" && <Icon label={full === p ? "Back to its place" : `Close ${nameOf(p)}`} onPointerDown={(e: any) => e.stopPropagation()} onClick={() => (full === p ? useDock.setState({ max: null }) : hide(p))}><X size={11} /></Icon>}</div>}
      <div className="secin">{draw(p)}</div>{f && !w.locked && <Edges p={p} b={f} />}</div>;
  })}{!full && grips.map((g, i) => <GripLine key={i} g={g} />)}<Landing /></div>;
}
/** Shows where the section will land while it is carried. */
function Landing() {
  const go = useDock((s) => s.go); if (!go) return null;
  return <div className="landing">{go.to && <div style={{ left: go.to.x, top: go.to.y, width: go.to.w, height: go.to.h }}><b>{go.say}</b></div>}<p>{go.p === "rail" ? "Let go at any side" : "Near a side it docks there, in the middle it floats. Esc puts it back."}</p></div>;
}
/** The whole workspace drawn small. Sections can be dragged here too. */
export function WorkspaceMap() {
  const w = useWs(), o = useApp((s) => s.leftOpen), r = useApp((s) => s.rightOpen), d = useApp((s) => s.dock), go = useDock((s) => s.go), size = useDock((s) => s.size), el = useRef<HTMLDivElement>(null), vis = seen(w, { leftOpen: o, rightOpen: r, dock: d }), { at } = solve(w.tree, { x: 0, y: 0, w: size[0], h: size[1] }, vis), pc = (b: Rect) => ({ left: `${(b.x / size[0]) * 100}%`, top: `${(b.y / size[1]) * 100}%`, width: `${(b.w / size[0]) * 100}%`, height: `${(b.h / size[1]) * 100}%` });
  return <div className="wmap" ref={el} style={{ aspectRatio: `${size[0]} / ${size[1]}` }} aria-label="Map of the workspace">{[...Object.entries(at), ...Object.entries(w.floats).filter(([p]) => vis(p)).map(([p, b]) => [p, inside(b, p)] as [string, Rect])].map(([p, b]) => <button key={p} className={cx(w.floats[p] && "up", go?.p === p && "held")} style={pc(b)} title={`${nameOf(p)}: drag to move it, click for more`} onPointerDown={(e) => carry(e, p, { tap: true, map: el.current! })}><span>{nameOf(p)}</span></button>)}{go?.to && go.p !== "rail" && <i style={pc(go.to)} />}</div>;
}
/** Offers the tall preview once when a project is upright and the player is not tall. */
export function useTallOffer(id: string | undefined, w = 0, h = 0) {
  const ready = useApp((s) => s.ready);
  useEffect(() => {
    if (!ready || !id || h <= w || ws().offered) return;
    const t = setTimeout(() => { const p = solve(ws().tree, room(), now()).at.player; if (ws().offered || !p || p.h > area.h * 0.75) return; setWs({ offered: true }); toast("This video is upright. The preview can use the whole height.", "info", { label: "Make it tall", run: () => { keep(); plan(PLANS.upright(w, h)); put({ toasts: app().toasts.filter((x) => x.action?.label !== "Make it tall") }); } }); }, 900);
    return () => clearTimeout(t);
  }, [id, h > w, ready]);
}
