import { chosen } from "./actions";
import { app, edit, findClip, mediaOf, now, project, put, rate, seqOf, toast, wave } from "./hooks";
import { props, type Animated } from "./panels/Graph";
import { at, type Clip, type Cmd, type Easing, type Key } from "./types";

/** Tools for whole groups of keyframes. Each one is a single step to undo. They work on the chosen keyframes when there are two or more, otherwise on all of the clip. */
type Row = { a: Animated; mine: Key[]; rest: Key[] };
const neat = (v: number) => Math.round(v * 1000) / 1000;
function clips() {
  const l = chosen().filter((x) => !x.track.locked);
  if (!l.length) toast("Select a clip first");
  return l.map((x) => x.clip);
}
export function rowsOf(c: Clip): { rows: Row[]; from: number; to: number; some: boolean } {
  const k = app().keysel, pick = k?.clip === c.id && k.frames.length > 1 ? k.frames : null;
  // Speed has its own editor: its keyframes change how long the clip is.
  const rows = props(c, app().lib).filter((x) => x.path !== "speed" && x.p.keyframes?.length).map((a) => { const all = a.p.keyframes!, mine = pick ? all.filter((q) => pick.includes(q.frame)) : all; return { a, mine, rest: all.filter((q) => !mine.includes(q)) }; }).filter((r) => r.mine.length);
  const f = rows.flatMap((r) => r.mine.map((q) => q.frame));
  return { rows, from: Math.min(...f), to: Math.max(...f), some: !!pick };
}
/** Later keyframes win when two land on the same frame; nothing lands outside the clip. */
const tidy = (c: Clip, l: Key[]) => { const m = new Map<number, Key>(); for (const k of l) { const f = Math.round(k.frame); if (f >= 0 && f < c.duration) m.set(f, { ...k, frame: f, value: neat(k.value) }); } return [...m.values()].sort((a, b) => a.frame - b.frame); };
const write = (c: Clip, a: { path: string }, l: Key[]): Cmd => ({ operation: "set_keyframes", clip_id: c.id, property: a.path, keyframes: tidy(c, l) });

/** The same movement seen backwards. */
const back = (e: Easing | undefined): Easing | undefined => (typeof e === "object" ? { bezier: [1 - e.bezier[2], 1 - e.bezier[3], 1 - e.bezier[0], 1 - e.bezier[1]].map(neat) as [number, number, number, number] } : e === "ease_in" ? "ease_out" : e === "ease_out" ? "ease_in" : e);
export const turned = (l: Key[], from: number, to: number): Key[] => l.map((k, i) => ({ frame: from + to - k.frame, value: k.value, easing: back(l[i - 1]?.easing) ?? "linear" })).reverse();

type Change = (r: Row, w: { c: Clip; from: number; to: number }) => Key[];
async function change(label: string, f: Change, low = 2) {
  const l = clips(); if (!l.length) return;
  const all = l.map((c) => ({ c, ...rowsOf(c) })).filter((x) => x.rows.some((r) => r.mine.length >= low));
  if (!all.length) return toast(low > 1 ? "This needs at least two keyframes on the clip" : "This clip has no keyframes yet");
  const v = await edit(all.flatMap(({ c, rows, from, to }) => rows.map((r) => write(c, r.a, [...r.rest, ...f(r, { c, from, to })]))), label);
  if (v) put({ keysel: null });
}
/** Where a value comes to rest: at the end it stays on longest. */
const home = (r: Row, c: Clip) => (r.mine[0].frame > c.duration - 1 - r.mine[r.mine.length - 1].frame ? r.mine[0].value : r.mine[r.mine.length - 1].value);

export const reverseKeys = () => change("Reverse keyframes", (r, w) => turned(r.mine, w.from, w.to));
export const stretchKeys = (by: number) => change(by > 1 ? "Slower keyframes" : "Faster keyframes", (r, w) => { const k = Math.min(by, (w.c.duration - 1 - w.from) / Math.max(1, w.to - w.from)); return r.mine.map((q) => ({ ...q, frame: w.from + (q.frame - w.from) * k })); });
export const fitKeys = () => change("Fit keyframes to the clip", (r, w) => r.mine.map((q) => ({ ...q, frame: ((q.frame - w.from) * (w.c.duration - 1)) / Math.max(1, w.to - w.from) })));
export const strengthKeys = (by: number) => change(by > 1 ? "Stronger movement" : "Softer movement", (r, w) => { const h = home(r, w.c), [lo, hi] = /opacity$/.test(r.a.path) ? [0, 1] : /scale/.test(r.a.path) ? [0.01, 50] : [-1e5, 1e5]; return r.mine.map((q) => ({ ...q, value: Math.min(hi, Math.max(lo, h + (q.value - h) * by)) })); });
export const flipKeys = (way: "x" | "y") => {
  const turn = way === "x" ? ["transform.x", "transform.rotation", "transform.rotation_y"] : ["transform.y", "transform.rotation", "transform.rotation_x"];
  if (!chosen().some((x) => rowsOf(x.clip).rows.some((r) => turn.includes(r.a.path)))) return clips().length ? toast("Flipping needs keyframes for position or rotation") : undefined;
  return change(way === "x" ? "Mirror the movement" : "Flip the movement", (r) => (turn.includes(r.a.path) ? r.mine.map((q) => ({ ...q, value: -q.value })) : r.mine), 1);
};
/** Repeats the movement until the clip ends, either from its start again or there and back. */
export const repeatKeys = (pong: boolean) => change(pong ? "There and back" : "Repeat keyframes", (r, w) => {
  const len = w.to - w.from; if (len < 1) return r.mine;
  const out = [...r.mine], again = turned(r.mine, w.from, w.to), n = Math.min(200, Math.ceil((w.c.duration - 1 - w.to) / len));
  for (let i = 1; i <= n; i++) {
    const l = pong && i % 2 ? again : r.mine;
    // The last keyframe of one round and the first of the next share a frame: the curve of the next one counts.
    for (const k of l) out.push({ ...k, frame: k.frame + len * i + (pong || r.mine[0].value === r.mine[r.mine.length - 1].value || k !== l[0] ? 0 : 1) });
  }
  // A cut-off round still ends on the right value.
  const end = w.c.duration - 1, before = tidy({ ...w.c, duration: 1e9 }, out);
  return before.some((k) => k.frame > end) ? [...before.filter((k) => k.frame < end), { frame: end, value: at({ value: 0, keyframes: before } as any, end), easing: "linear" }] : before;
});
/** Turns a smooth movement into a few held poses, like stop motion. */
export const stepKeys = (perSecond = 8) => change("Stop motion", (r) => {
  const every = Math.max(1, Math.round(rate() / perSecond)), a = r.mine[0].frame, b = r.mine[r.mine.length - 1].frame, p = { value: 0, keyframes: r.mine } as any, out: Key[] = [];
  for (let f = a; f < b; f += every) out.push({ frame: f, value: at(p, f), easing: "hold" });
  return [...out, r.mine[r.mine.length - 1]];
});
/** Fewer keyframes with the same movement: ones on a straight line between their neighbours go. */
export const thin = (l: Key[], slack: number): Key[] => {
  if (l.length < 3) return l;
  let far = 0, i = 0; const a = l[0], b = l[l.length - 1];
  l.forEach((k, n) => { const d = Math.abs(k.value - (a.value + ((b.value - a.value) * (k.frame - a.frame)) / (b.frame - a.frame))); if (d > far) { far = d; i = n; } });
  return far <= slack ? [a, b] : [...thin(l.slice(0, i + 1), slack).slice(0, -1), ...thin(l.slice(i), slack)];
};
/** Starts the movement of each selected clip a little later than the one before it. */
export async function staggerKeys(seconds = 0.1) {
  const l = clips().map((c) => ({ c, ...rowsOf(c) })).filter((x) => x.rows.length); if (!l.length) return;
  if (l.length < 2) return toast("Select two or more clips that have keyframes");
  l.sort((a, b) => a.c.start - b.c.start || b.c.transform.y.value - a.c.transform.y.value);
  const step = Math.max(1, Math.round(seconds * rate())), cmds = l.flatMap(({ c, rows, to }, i) => { const d = Math.min(i * step, c.duration - 1 - to); return d > 0 ? rows.map((r) => write(c, r.a, r.a.p.keyframes!.map((k) => ({ ...k, frame: k.frame + d })))) : []; });
  if (!cmds.length) return toast("There is no room left at the end of these clips");
  return edit(cmds, "One after the other");
}

// Copy and paste
type Copied = { path: string; keys: Key[] }[];
let kept: { rows: Copied; len: number; full: number } | null = null;
export const hasKeys = () => !!kept;
export function copyKeys() {
  const c = clips()[0]; if (!c) return; const { rows, from, to } = rowsOf(c);
  if (!rows.length) return toast("This clip has no keyframes yet");
  kept = { rows: rows.map((r) => ({ path: r.a.path, keys: r.mine.map((k) => ({ ...k, frame: k.frame - from })) })), len: to - from, full: c.duration };
  put({ copied: Date.now() } as any); toast(`Copied ${rows.reduce((n, r) => n + r.mine.length, 0)} keyframes. Paste them on any clip.`);
}
/** Paste at the playhead, or stretched so the movement fills each selected clip. */
export async function pasteKeys(fit = false) {
  if (!kept) return toast("Copy some keyframes first");
  const l = clips(); if (!l.length) return; const cmds: Cmd[] = [], sel: number[] = [];
  for (const c of l) {
    const has = props(c, app().lib), f0 = fit ? 0 : now() >= c.start && now() < c.start + c.duration ? now() - c.start : 0, k = fit ? (c.duration - 1) / Math.max(1, kept.len) : 1;
    for (const r of kept.rows) {
      const a = has.find((x) => x.path === r.path); if (!a) continue;
      const add = r.keys.map((q) => ({ ...q, frame: Math.round(f0 + q.frame * k) })).filter((q) => q.frame < c.duration); if (!add.length) continue;
      const lo = add[0].frame, hi = add[add.length - 1].frame;
      cmds.push(write(c, a, [...(a.p.keyframes ?? []).filter((q) => q.frame < lo || q.frame > hi), ...add])); if (c === l[0]) sel.push(...add.map((q) => q.frame));
    }
  }
  if (!cmds.length) return toast("These clips do not have the settings that were copied");
  if (await edit(cmds, "Paste keyframes")) put({ keysel: { clip: l[0].id, frames: [...new Set(sel)] } });
}

// The sound drives the picture
export const FOLLOW: Record<string, { name: string; path: string; to: (v0: number, level: number, much: number) => number; slack: number }> = {
  scale: { name: "Size", path: "transform.scale", to: (v, l, m) => v * (1 + 0.35 * l * m), slack: 0.006 }, y: { name: "Jump", path: "transform.y", to: (v, l, m) => v - 140 * l * m, slack: 2.5 },
  rotation: { name: "Turn", path: "transform.rotation", to: (v, l, m) => v + 14 * l * m, slack: 0.25 }, opacity: { name: "Light", path: "transform.opacity", to: (v, l, m) => v * (1 - 0.75 * m * (1 - l)), slack: 0.015 },
};
/** How loud the timeline is on each frame of a stretch, 0 to 1. Quiet parts are 0 and the loudest beat is 1. */
export async function loudness(start: number, length: number): Promise<number[]> {
  const p = project()!, r = rate(), out = new Array<number>(length).fill(0);
  for (const t of seqOf(p).tracks) for (const c of t.clips) {
    if (t.muted || c.audio.muted || !c.enabled || c.start >= start + length || c.start + c.duration <= start) continue;
    const m = mediaOf(p, c); if (!m || !(m as any).has_audio) continue;
    const w = await wave({ media: m.id }).catch(() => null); if (!w) continue;
    const speed = c.speed.keyframes?.length ? null : c.speed.value || 1; let src = c.source_in / r; const gain = 10 ** ((at(c.audio.volume_db, 0) + t.volume_db) / 20), end = (c.source_in + c.duration * (speed ?? 1)) / r;
    for (let f = 0; f < c.duration; f++) {
      const s = speed ? speed : at(c.speed, f), sec = c.reverse ? end - (f * s) / r : speed ? c.source_in / r + (f * s) / r : src; src += s / r;
      const i = c.start + f - start; if (i < 0 || i >= length) continue;
      const a = Math.floor(sec * 40), v = Math.max(w[a] ?? 0, w[a + 1] ?? 0) / 255; out[i] = Math.max(out[i], v * gain);
    }
  }
  const top = Math.max(...out); if (top < 0.02) return [];
  const sorted = [...out].sort((a, b) => a - b), floor = sorted[Math.floor(sorted.length * 0.35)];
  // Beats rise at once and fall slowly, which looks calmer than the raw sound.
  let v = 0; return out.map((x) => { const l = Math.max(0, (x - floor) / Math.max(0.02, top - floor)) ** 1.5; v = l > v ? l : v * 0.8 + l * 0.2; return Math.min(1, v); });
}
export async function followSound(what: string, much = 0.6) {
  const l = clips().filter((c) => findClip(project(), c.id)?.track.kind === "video"); if (!l.length) return; const w = FOLLOW[what], cmds: Cmd[] = [];
  for (const c of l) {
    const a = props(c, app().lib).find((x) => x.path === w.path), v = await loudness(c.start, c.duration); if (!a || !v.length) continue;
    const v0 = a.p.keyframes?.length ? a.p.keyframes[0].value : a.p.value, all = v.map((x, f) => ({ frame: f, value: neat(w.to(v0, x, much)), easing: "linear" as Easing }));
    cmds.push(write(c, a, thin(all, w.slack)));
  }
  if (!cmds.length) return toast("There is no sound under this clip to follow");
  return edit(cmds, "Follow the sound");
}
