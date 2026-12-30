/** The arithmetic of the workspace: which section stands where. Nothing here draws or stores anything. */
export type Side = "left" | "right" | "top" | "bottom";
export type Rect = { x: number; y: number; w: number; h: number };
/** A section, or a row or column of them. `s` is its wish in pixels along the row or column it stands in. */
export type Leaf = { p: string; s: number };
export type Split = { dir: "row" | "col"; s: number; kids: Node[] };
export type Node = Leaf | Split;
export type Grip = Rect & { dir: "row" | "col"; a: Node; b: Node; of: Split };
export const GAP = 5;
/** The usual width and height of a section and the smallest it can be. */
const SIZE: Record<string, [number, number, number, number]> = { left: [412, 380, 240, 150], player: [640, 420, 280, 190], right: [348, 380, 250, 150], timeline: [840, 312, 360, 150], graph: [760, 196, 360, 140], "tab:mixer": [430, 330, 200, 220], "tab:cameras": [420, 360, 240, 180] };
export const sizeOf = (p: string) => SIZE[p] ?? [380, 340, 240, 150];
export const isSplit = (n: Node): n is Split => "kids" in n;
export const leaves = (n: Node | null): string[] => (!n ? [] : isSplit(n) ? n.kids.flatMap(leaves) : [n.p]);
export const has = (n: Node | null, p: string) => leaves(n).includes(p);
type Seen = (p: string) => boolean;
const live = (n: Node, seen: Seen): boolean => (isSplit(n) ? n.kids.some((k) => live(k, seen)) : seen(n.p));
function least(n: Node, dir: "row" | "col", seen: Seen): number {
  if (!isSplit(n)) return sizeOf(n.p)[dir === "row" ? 2 : 3];
  const l = n.kids.filter((k) => live(k, seen)).map((k) => least(k, dir, seen));
  return n.dir === dir ? l.reduce((a, b) => a + b, 0) + GAP * Math.max(0, l.length - 1) : Math.max(0, ...l);
}
/** How long each visible child is. The one with the player takes what is left; without it they share by their wishes. */
export function share(n: Split, room: number, seen: Seen): { kids: Node[]; px: number[] } {
  const kids = n.kids.filter((k) => live(k, seen)), free = Math.max(0, room - GAP * Math.max(0, kids.length - 1)), min = kids.map((k) => least(k, n.dir, seen)), px = kids.map((k, i) => Math.max(min[i], k.s)), flex = kids.findIndex((k) => has(k, "player") && live(k, (p) => p === "player" && seen(p)));
  const sum = (l: number[]) => l.reduce((a, b) => a + b, 0), low = sum(min);
  if (low >= free) return { kids, px: min.map((v) => (v * free) / Math.max(1, low)) };
  if (flex >= 0) {
    const others = sum(px) - px[flex], most = free - min[flex];
    if (others > most) { const spare = others - (low - min[flex]), k = spare > 0 ? (most - (low - min[flex])) / spare : 0; px.forEach((v, i) => { if (i !== flex) px[i] = min[i] + (v - min[i]) * k; }); }
    px[flex] = free - (sum(px) - px[flex]);
  } else { const spare = sum(px) - low; if (spare > 0) px.forEach((v, i) => { px[i] = min[i] + ((v - min[i]) * (free - low)) / spare; }); else px.forEach((v, i) => { px[i] = v + (free - low) / px.length; }); }
  return { kids, px };
}
/** Turns the arrangement into rectangles and the edges between them that can be dragged. */
export function solve(tree: Node | null, box: Rect, seen: Seen): { at: Record<string, Rect>; grips: Grip[] } {
  const at: Record<string, Rect> = {}, grips: Grip[] = [];
  const lay = (n: Node, r: Rect) => {
    if (!isSplit(n)) { at[n.p] = r; return; }
    const row = n.dir === "row", { kids, px } = share(n, row ? r.w : r.h, seen); let o = row ? r.x : r.y;
    kids.forEach((k, i) => {
      const a = Math.round(o), b = Math.round(o + px[i]); lay(k, row ? { x: a, y: r.y, w: b - a, h: r.h } : { x: r.x, y: a, w: r.w, h: b - a }); o += px[i];
      if (i < kids.length - 1) grips.push({ ...(row ? { x: b, y: r.y, w: GAP, h: r.h } : { x: r.x, y: b, w: r.w, h: GAP }), dir: n.dir, a: k, b: kids[i + 1], of: n }); o += GAP;
    });
  };
  if (tree && live(tree, seen)) lay(tree, box);
  return { at, grips };
}
/** Takes out rows of one and folds a row in a row into one. */
function tidy(n: Node | null): Node | null {
  if (!n || !isSplit(n)) return n;
  const kids = n.kids.map(tidy).filter((k): k is Node => !!k).flatMap((k) => (isSplit(k) && k.dir === n.dir ? k.kids : [k]));
  return !kids.length ? null : kids.length === 1 ? { ...kids[0], s: n.s } : { ...n, kids };
}
const drop = (n: Node, p: string): Node | null => (isSplit(n) ? { ...n, kids: n.kids.map((k) => drop(k, p)).filter((k): k is Node => !!k) } : n.p === p ? null : n);
export const without = (n: Node | null, p: string) => tidy(n && drop(n, p));
const dirOf = (side: Side) => (side === "left" || side === "right" ? "row" : "col") as "row" | "col", first = (side: Side) => side === "left" || side === "top";
/** Writes the sizes seen now into the tree, so putting something in moves nothing else more than it must. */
export function settle(tree: Node | null, box: Rect, seen: Seen): Node | null {
  const go = (n: Node, r: number[]): Node => { if (!isSplit(n)) return n; const row = n.dir === "row", { kids, px } = share(n, row ? r[0] : r[1], seen); return { ...n, kids: n.kids.map((k) => { const i = kids.indexOf(k); return i < 0 ? k : { ...go(k, row ? [px[i], r[1]] : [r[0], px[i]]), s: Math.round(px[i]) }; }) }; };
  return tree && go(tree, [box.w, box.h]);
}
/** Puts a section beside another one, or along a whole edge of the workspace when no neighbour is named. */
export function insert(tree: Node | null, p: string, side: Side, next: string | null, box: Rect, seen: Seen): Node {
  const dir = dirOf(side), ax = dir === "row" ? 0 : 1, wish = sizeOf(p)[ax], less = sizeOf(p)[ax + 2], base = settle(without(tree, p), box, seen);
  if (!base) return { p, s: wish };
  const now = solve(base, box, seen).at, r = next ? now[next] : box, long = r ? (ax ? r.h : r.w) : wish * 2, s = Math.round(Math.max(less, Math.min(p === "player" ? long * 0.6 : wish, long * (next ? 0.5 : 0.42)))), leaf: Leaf = { p, s };
  // A row that gets a new neighbour in the same row makes room for it in proportion.
  const thin = (n: Node, to: number): Node => { if (!isSplit(n) || n.dir !== dir) return { ...n, s: to }; const kids = n.kids.filter((k) => live(k, seen)), sum = kids.reduce((a, k) => a + k.s, 0) || 1; return { ...n, s: to, kids: n.kids.map((k) => (kids.includes(k) ? { ...k, s: Math.round((k.s * (to - GAP * (kids.length - 1))) / sum) } : k)) }; };
  const pair = (n: Node, len: number): Split => { const rest = thin(n, Math.max(1, len - s - GAP)); return { dir, s: n.s, kids: first(side) ? [leaf, rest] : [rest, leaf] }; };
  if (!next || !has(base, next)) return tidy(pair(base, ax ? box.h : box.w))!;
  const go = (n: Node): Node => (isSplit(n) ? { ...n, kids: n.kids.map(go) } : n.p === next ? pair(n, long) : n);
  return tidy(go(base))!;
}
/** Two sections change places. Each takes the room the other had. */
export const swap = (tree: Node | null, a: string, b: string): Node | null => { const go = (n: Node): Node => (isSplit(n) ? { ...n, kids: n.kids.map(go) } : n.p === a ? { p: b, s: n.s } : n.p === b ? { p: a, s: n.s } : n); return tree && go(tree); };
/** Moves the edge between two neighbours. */
export function pull(tree: Node, g: Grip, by: number, box: Rect, seen: Seen): Node {
  const { at } = solve(tree, box, seen), len = (n: Node) => { const l = leaves(n).map((p) => at[p]).filter(Boolean); return g.dir === "row" ? Math.max(...l.map((r) => r.x + r.w)) - Math.min(...l.map((r) => r.x)) : Math.max(...l.map((r) => r.y + r.h)) - Math.min(...l.map((r) => r.y)); };
  const a = len(g.a), b = len(g.b), d = Math.max(least(g.a, g.dir, seen) - a, Math.min(b - least(g.b, g.dir, seen), by));
  const go = (n: Node): Node => (!isSplit(n) ? n : n === g.of ? { ...n, kids: n.kids.map((k) => (k === g.a ? { ...k, s: Math.round(a + d) } : k === g.b ? { ...k, s: Math.round(b - d) } : live(k, seen) ? { ...k, s: Math.round(len(k)) } : k)) } : { ...n, kids: n.kids.map(go) });
  return go(tree);
}
/** Whether something that was saved can be used: every part is a section or a row of them, and none is there twice. */
export function sound(n: any): n is Node {
  const ok = (x: any): boolean => !!x && typeof x === "object" && Number.isFinite(x.s) && (Array.isArray(x.kids) ? (x.dir === "row" || x.dir === "col") && x.kids.length > 0 && x.kids.every(ok) : typeof x.p === "string"); if (!ok(n)) return false; const l = leaves(n); return new Set(l).size === l.length;
}
export type Target = { side: Side | "float" | "same"; next: string | null };
/** Where letting go at a point puts a section: along a whole edge, beside the section under the pointer, or floating. */
export function aim(x: number, y: number, box: Rect, at: Record<string, Rect>, self: string, rim = 22): Target {
  const near = (r: Rect, px: number, py: number) => { const d: [number, Side][] = [[px - r.x, "left"], [r.x + r.w - px, "right"], [py - r.y, "top"], [r.y + r.h - py, "bottom"]]; return d; };
  const e = near(box, x, y).sort((a, b) => a[0] - b[0])[0]; if (e[0] < rim) return { side: e[1], next: null };
  const hit = Object.entries(at).find(([, r]) => x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h); if (!hit) return { side: "float", next: null };
  const [p, r] = hit; if (p === self) return { side: "same", next: null };
  const d = near(r, x, y).map(([v, s]) => [v / (s === "left" || s === "right" ? r.w : r.h), s] as [number, Side]).sort((a, b) => a[0] - b[0])[0];
  return d[0] < 0.3 ? { side: d[1], next: p } : { side: "float", next: null };
}
