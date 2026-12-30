import { app, put, setting, useApp } from "./store";
import { has, insert, leaves, sound, type Leaf, type Node, type Rect, type Side } from "./dock";

/** How the window is arranged. Everything here is changed by dragging or on the Customise page and kept in Settings. */
export type Shown = { order: string[]; hidden: string[] };
export type Workspace = {
  /** The docked sections as rows and columns, the floating ones with their places, and the ones that are put away. */
  tree: Node | null; floats: Record<string, Rect>; gone: string[]; locked: boolean;
  railAt: Side; railNames: boolean; offered: boolean; rows: "small" | "normal" | "large"; monitor: "right" | "left" | "float" | "off"; watch: number;
  rail: Shown; tools: Shown; bar: Shown; top: Shown; props: Shown; showBar: boolean;
};
/** The sections every workspace has. A panel that was pulled out of the panel buttons is one more, called tab:effects and so on. */
export const BASE = ["left", "player", "right", "timeline", "graph"];
export const area = { x: 66, y: 48, w: typeof innerWidth === "undefined" ? 1300 : innerWidth - 66, h: typeof innerHeight === "undefined" ? 750 : innerHeight - 48 };
const small = () => typeof innerWidth !== "undefined" && innerWidth < 1450, none = (): Shown => ({ order: [], hidden: [] });
const leaf = (p: string, s: number): Leaf => ({ p, s }), row = (s: number, ...kids: Node[]): Node => ({ dir: "row", s, kids }), col = (s: number, ...kids: Node[]): Node => ({ dir: "col", s, kids });
const L = () => leaf("left", small() ? 372 : 412), R = () => leaf("right", small() ? 326 : 348), P = () => leaf("player", 600), T = (h = 312) => leaf("timeline", h), G = () => leaf("graph", 196);
/** Ready arrangements. The upright one gives the player the width the picture needs. */
export const PLANS = {
  standard: (h = 312) => col(0, row(480, L(), P(), R()), T(h), G()),
  upright: (w = 9, h = 16, mirror = false) => { const pw = Math.round(Math.max(290, Math.min(area.w * 0.46, ((area.h - 130) * w) / h + 28))), rest = col(area.w - pw - 5, row(400, L(), R()), T(), G()), p = leaf("player", pw); return mirror ? row(0, p, rest) : row(0, rest, p); },
  tall: () => row(0, L(), col(700, P(), T(), G()), R()), top: () => col(0, T(), row(480, L(), P(), R()), G()), mirror: () => col(0, row(480, R(), P(), L()), T(), G()), under: () => row(0, col(700, P(), T(), G()), col(400, leaf("left", 380), leaf("right", 380))),
};
export const usual = (): Workspace => ({ tree: PLANS.standard(), floats: {}, gone: [], locked: false, railAt: "left", railNames: true, offered: false, rows: "normal", monitor: "right", watch: small() ? 150 : 176, rail: none(), tools: none(), bar: none(), top: none(), props: none(), showBar: true });
/** An arrangement from before sections could go anywhere. */
function older(v: any, h: number): Partial<Workspace> {
  const cols: string[] = Array.isArray(v.cols) && v.cols.length === 3 ? v.cols : ["left", "player", "right"], one = (k: string) => (k === "left" ? leaf(k, v.left && v.left !== 290 && v.left !== 312 ? v.left : L().s) : k === "right" ? leaf(k, v.right || R().s) : P()), r = row(480, ...cols.map(one)), at = v.timeline ?? (v.timelineTop ? "top" : "bottom"), b = v.box;
  return { railAt: v.railRight ? "right" : "left", ...(at === "top" ? { tree: col(0, T(h), r, G()) } : at === "left" || at === "right" ? { tree: PLANS.upright(9, 16, at === "right") } : at === "float" && b ? { tree: col(0, r, G()), floats: { timeline: { x: b.x - 66, y: b.y - 48, w: b.w, h: b.h } } } : { tree: col(0, r, T(h), G()) }) };
}
const box = (r: any): r is Rect => !!r && ["x", "y", "w", "h"].every((k) => Number.isFinite(r[k])), shown = (s: any): Shown => ({ order: Array.isArray(s?.order) ? s.order : [], hidden: Array.isArray(s?.hidden) ? s.hidden : [] });
let last: any = NaN, made: Workspace = usual();
/** The saved arrangement on top of the usual one. The same object is given back until it changes. */
export function read(v: any, h = app().settings.timeline_height): Workspace {
  if (v === last) return made;
  last = v; const u = usual(), old = v && !("tree" in v) ? older(v, h ?? 312) : {}; made = { ...u, ...(v ?? {}), ...old };
  for (const k of ["rail", "tools", "bar", "top", "props"] as const) made[k] = shown(made[k]);
  if (!Array.isArray(made.gone)) made.gone = []; if (!["left", "right", "top", "bottom"].includes(made.railAt)) made.railAt = "left";
  if (made.tree && !sound(made.tree)) made.tree = u.tree;
  made.floats = Object.fromEntries(Object.entries(made.floats ?? {}).filter(([k, r]) => box(r) && !has(made.tree, k)));
  for (const p of BASE) if (!has(made.tree, p) && !made.floats[p]) made.tree = insert(made.tree, p, "bottom", null, { x: 0, y: 0, w: area.w, h: area.h }, () => true);
  return made;
}
export const ws = () => read(app().settings.workspace);
export const useWs = () => useApp((s) => read(s.settings.workspace, s.settings.timeline_height));
/** While something is dragged only the window changes; letting go saves it. */
export const setWs = (p: Partial<Workspace>, save = true) => { const v = { ...ws(), ...p }; put({ settings: { ...app().settings, workspace: v } }); if (save) setting("workspace", v); };
/** Every section there is now, docked or floating. */
export const parts = (w = ws()) => { const l = [...leaves(w.tree), ...Object.keys(w.floats)]; return [...BASE.filter((p) => l.includes(p)), ...l.filter((p) => !BASE.includes(p)).sort()]; };
/** Puts a list in the user's order. Things added by an update go to their usual place at the end. */
export function arrange<T>(all: T[], id: (x: T) => string, s: Shown, every = false): T[] {
  const at = (x: T) => { const i = s.order.indexOf(id(x)); return i < 0 ? 1000 + all.indexOf(x) : i; };
  return [...all].sort((a, b) => at(a) - at(b)).filter((x) => every || !s.hidden.includes(id(x)));
}
export const ROWS = { small: [38, 32], normal: [56, 46], large: [86, 66] } as const;

export type Saved = { name: string; workspace: any; leftOpen: boolean; rightOpen: boolean; dock: boolean; height?: number };
export const saveLayout = (name: string) => setting("layouts", [...((app().settings.layouts as Saved[]) ?? []).filter((x) => x.name !== name), { name, workspace: ws(), leftOpen: app().leftOpen, rightOpen: app().rightOpen, dock: app().dock }]);
export const useLayout = (l: Saved) => { put({ leftOpen: l.leftOpen, rightOpen: l.rightOpen, dock: l.dock }); setWs({ ...usual(), ...read(l.workspace, l.height) }); };
/** Puts the sections in a ready arrangement and leaves the buttons as they are. */
export const plan = (tree: Node, open: { left?: boolean; right?: boolean; graph?: boolean } = {}) => { put({ leftOpen: open.left !== false, rightOpen: open.right !== false, dock: !!open.graph }); setWs({ tree, floats: {}, gone: [] }); };
