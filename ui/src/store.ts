import { create } from "zustand";
import { blob, call, held } from "./api";
import type { Clip, Cmd, Library, Media, Project, Provider, Sequence, Show, State, Status, Track, Transition, Viewed } from "./types";
import { loadIndex, mediaDone, MEDIA_TASKS, showNew } from "./modules/media/store";
import { fps } from "./types";

export type Tab = "media" | "templates" | "effects" | "filters" | "transitions" | "text" | "elements" | "audio" | "colour" | "layers" | "motion" | "keyframes" | "cameras" | "mixer" | "ai";
export type Toast = { id: number; text: string; kind: "info" | "error" | "good"; action?: { label: string; run: () => void } };
export type Overlay = null | { mode: "track"; how: "point" | "object" | "planar" | "face" } | { mode: "mask"; id: string } | { mode: "path" };
export type DragItem = { kind: "media" | "sound" | "scene" | "effect" | "transition" | "text" | "element" | "graphic" | "look"; id: string; label: string; seconds?: number; /** Its own words, colour and length in frames. */ graphic?: { lines?: string[]; color?: string; duration?: number }; /** Everything being dragged, when it is more than one file or part of one. */ items?: Placed[] };
export type Cut = { clip: string; edge: "in" | "out" };
export type Placed = { media: string; range?: [number, number] | null; subclip?: string };
type App = {
  st: State | null; lib: Library | null; status: Status | null; providers: Provider[]; settings: any; ready: boolean;
  tab: Tab; right: "props" | "ai"; rightOpen: boolean; leftOpen: boolean; dock: boolean; sel: string[]; media: string[]; range: [number, number] | null; zoom: number; tool: "select" | "blade"; clipTab: string; motionTab: string;
  modal: null | { kind: string; [k: string]: any }; /** Words waiting to be put into the online chat. */ aiText: string; menu: null | { x: number; y: number; items: MenuItem[] }; toasts: Toast[]; overlay: Overlay; drag: null | (DragItem & { x: number; y: number }); template: string | null; settingsPage: string; full: boolean; chat: { role: "user" | "assistant"; text: string; error?: boolean; meta?: string; /** Questions that fit after this answer. */ next?: string[] }[]; aiMode: string;
  /** What the right panel describes, and the file open in the player. */
  focus: "clip" | "media"; source: Viewed | null;
  /** The cut being given a transition, and whether effects go on the clip or on a layer over everything. */
  cut: Cut | null; fxTo: "clip" | "layer";
  /** Keyframes chosen on the timeline, the marker whose card is open, and the two helpers beside the work. */
  keysel: { clip: string; frames: number[] } | null; marking: string | null; custom: boolean; helper: boolean;
  /** The colour wheel opened from a menu or a tile. */
  wheel: null | { at: { left: number; top: number; bottom: number }; label: string; value: string; use: { label: string; run: (hex: string) => void } };
  /** The file in the small media monitor. It stays there when the timeline plays. */
  watch: Viewed | null;
  set: (p: Partial<App>) => void;
};
export type MenuItem = null | { label: string; key?: string; run?: () => void; off?: boolean; on?: boolean; items?: MenuItem[] };
export const useApp = create<App>((set) => ({
  aiText: "", st: null, lib: null, status: null, providers: [], settings: {}, ready: false, tab: "media", right: "props", rightOpen: true, leftOpen: true, dock: false, sel: [], media: [], range: null, zoom: 4, tool: "select", clipTab: "video", motionTab: "animations", modal: null, menu: null, toasts: [], overlay: null, drag: null, template: null, settingsPage: "general", full: false, chat: [], aiMode: "edit", focus: "clip", source: null, cut: null, fxTo: "clip", keysel: null, marking: null, custom: false, helper: false, watch: null, wheel: null,
  set,
}));
export const app = () => useApp.getState();
/** Selecting clips also turns the right panel to them. */
export const put = (p: Partial<App>) => {
  const o = { ...p };
  if (p.sel) { if (p.sel.length && !p.focus) o.focus = "clip"; if (!p.cut) o.cut = null; if (!("keysel" in p)) o.keysel = null; }
  // A question asked from Settings goes back to Settings.
  if (p.modal?.kind === "confirm" && app().modal?.kind === "settings") o.modal = { ...p.modal, back: app().modal };
  useApp.setState(o);
};
export const openSettings = (page?: string) => put({ modal: { kind: "settings" }, ...(page ? { settingsPage: page } : {}) });
/** Changes many times a second, so it has its own store. */
export const usePlay = create<{ frame: number; /** The position in a file from Media, which leaves the timeline's own playhead where it is. */ at: number; playing: boolean; peaks: [number, number]; ms: number; serial: number }>(() => ({ frame: 0, at: 0, playing: false, peaks: [0, 0], ms: 0, serial: 0 }));
export const now = () => usePlay.getState().frame;

let n = 0;
export function toast(text: string, kind: Toast["kind"] = "info", action?: Toast["action"]) {
  if (!text) return;
  const id = ++n;
  put({ toasts: [...app().toasts.filter((t) => t.text !== text), { id, text, kind, action }].slice(-4) });
  setTimeout(() => put({ toasts: app().toasts.filter((t) => t.id !== id) }), kind === "error" ? 9000 : 4500);
}
/** What went wrong last, and how often something did, so Ask KEO never says a refused job is done. */
export const failed = { times: 0, why: "" };
export const fail = (e: unknown) => { failed.times++; failed.why = typeof e === "string" ? e : e instanceof Error ? e.message : String(e); toast(failed.why, "error"); };

export const project = (): Project | null => (app().st?.open ? app().st!.project : null);
export const seqOf = (p: Project): Sequence => p.sequences.find((s) => s.id === p.active_sequence) ?? p.sequences[0];
export const useProject = () => useApp((s) => (s.st?.open ? s.st.project : null));
export const allClips = (p: Project | null) => (p ? seqOf(p).tracks.flatMap((t) => t.clips) : []);
export const findClip = (p: Project | null, id?: string): { clip: Clip; track: Track } | null => { if (p && id) for (const track of seqOf(p).tracks) { const clip = track.clips.find((c) => c.id === id); if (clip) return { clip, track }; } return null; };
export const useClip = () => { const p = useProject(); const id = useApp((s) => s.sel[0]); return findClip(p, id); };
export const mediaOf = (p: Project | null, c?: Clip | null): Media | undefined => (p && c?.source.type === "media" ? p.media.find((m) => m.id === (c.source as any).media_id) : undefined);
export const length = (p: Project | null) => (p ? Math.max(0, ...seqOf(p).tracks.map((t) => (t.clips.length ? t.clips[t.clips.length - 1].start + t.clips[t.clips.length - 1].duration : 0))) : 0);
export const rate = () => { const p = project(); return p ? fps(p.settings.fps) : 30; };

/** Every answer from the engine is a new copy of the project. Parts that did not change keep the old object, so only what did change is drawn again. */
function share(a: any, b: any): any {
  if (a === b || !a || !b || typeof a !== "object" || typeof b !== "object" || Array.isArray(a) !== Array.isArray(b)) return a === b ? a : b;
  if (Array.isArray(b)) {
    let same = a.length === b.length; const by = !same && b[0]?.id ? new Map(a.map((x: any) => [x?.id, x])) : null;
    for (let i = 0; i < b.length; i++) { b[i] = share(by ? by.get(b[i].id) : a[i]?.id === b[i]?.id ? a[i] : (a.find?.((x: any) => x?.id !== undefined && x.id === b[i]?.id)), b[i]); if (b[i] !== a[i]) same = false; }
    return same ? a : b;
  }
  const k = Object.keys(b); let same = k.length === Object.keys(a).length;
  for (const x of k) { b[x] = share(a[x], b[x]); if (b[x] !== a[x]) same = false; }
  return same ? a : b;
}
/** Puts back the parts the engine left out because they are the same as before. False when the answer belongs to another copy. */
function whole(v: State): boolean {
  if (!v.open || v.base == null) return true;
  const old = app().st;
  if (!old?.open || old.stamp !== v.base || old.project.id !== v.project.id) return false;
  const clips = new Map<string, Clip>(), media = new Map(old.project.media.map((m) => [m.id, m]));
  for (const s of old.project.sequences) for (const t of s.tracks) for (const c of t.clips) clips.set(c.id, c);
  let ok = true;
  const back = <T,>(m: Map<string, T>, x: any): T => { if (typeof x !== "string") return x; const y = m.get(x); if (!y) ok = false; return y as T; };
  for (const s of v.project.sequences) for (const t of s.tracks) t.clips = t.clips.map((c) => back(clips, c));
  v.project.media = v.project.media.map((m) => back(media, m));
  return ok;
}
export function accept(v: State): State {
  // Two answers can cross. The older one is dropped and the present state is asked for again.
  if (v.open && v.stamp && app().st?.stamp && v.stamp < app().st!.stamp! && app().st!.project?.id === v.project.id) return v;
  if (!whole(v)) { held.stamp = 0; call<State>("state").then(accept).catch(() => {}); return v; }
  held.stamp = v.open ? v.stamp ?? 0 : 0;
  const old = app().st; if (old?.open && v.open && old !== v && old.project.id === v.project.id) v.project = share(old.project, v.project);
  const ids = new Set(v.open ? v.project.sequences.flatMap((s) => s.tracks.flatMap((t) => t.clips.map((c) => c.id))) : []);
  const same = app().st?.open && v.open && app().st!.project.id === v.project.id;
  // The cut whose transition is being changed stays open, as long as its clip is still there.
  const cut = app().cut;
  put({ st: v, sel: same ? app().sel.filter((i) => ids.has(i)) : [], cut: same && cut && ids.has(cut.clip) ? cut : null, ...(same ? {} : { range: null, media: [], overlay: null, source: null, watch: null, keysel: null, marking: null, focus: "clip" as const }) });
  return v;
}
/** With a media monitor beside it, the main player always belongs to the timeline. A change to the timeline is shown there at once. */
export const beside = () => (app().settings.workspace?.monitor ?? "right") !== "off";
const keeps = (cmd: string, args: any) => !beside() || !(cmd === "undo" || cmd === "redo" || cmd === "paste" || cmd === "freeze" || cmd === "media_place" || (cmd === "edit" && args.commands?.some((c: Cmd) => !/media|bin|tag|subclip|collection/.test(String(c.operation)))));
export async function release() { if (!app().source) return; setSource(null); usePlay.setState({ playing: false }); await call("source_close").catch(() => {}); }
export async function act(cmd: string, args: object = {}): Promise<State | null> {
  try { const v = await call<State>(cmd, args); if (v && typeof v === "object" && "open" in v) { accept(v); if (app().source && !keeps(cmd, args)) await release(); if (v.message && cmd !== "edit") toast(v.message); } return v; } catch (e) { fail(e); return null; }
}
export async function edit(commands: Cmd[], label?: string, key?: string): Promise<State | null> { return act("edit", { commands, label, key }); }
/** For sliders: only the newest value is sent, and a whole drag is one undo step. */
const queue = new Map<string, { commands: Cmd[]; label?: string }>();
let sending: Promise<void> | null = null;
/** With "Make keyframes while I edit" on, moving something leaves a keyframe at the playhead. The first one keeps the old value at the start, so the change is a movement. */
function byItself(commands: Cmd[]): Cmd[] | null {
  if (!app().settings.auto_key) return null; let did = false;
  const out = commands.flatMap((c): Cmd[] => {
    const f = c.operation === "set_property" && /^(transform|camera|masks)\./.test(c.property) ? findClip(project(), c.clip_id) : null, at = f ? now() - f.clip.start : -1;
    if (!f || at < 0 || at >= f.clip.duration) return [c];
    const [k, a, b] = c.property.split("."), p = k === "masks" ? (f.clip.masks.find((m) => m.id === a) as any)?.[b] : (f.clip as any)[k]?.[a];
    if (!p || typeof p !== "object") return [c]; did = true;
    const key = (frame: number, value: number) => ({ operation: "add_keyframe", clip_id: c.clip_id, property: c.property, keyframe: { frame, value, easing: p.keyframes?.find((q: any) => q.frame === frame)?.easing ?? "ease_in_out" } });
    return [...(p.keyframes?.length || at === 0 ? [] : [key(0, p.value)]), key(at, c.value)];
  });
  return did ? out : null;
}
export async function live(key: string, commands: Cmd[], label?: string) {
  const own = byItself(commands);
  if (own) { commands = own; key = `auto:${now()}:${[...new Set(commands.map((c) => c.clip_id + c.property))].join()}`; }
  queue.set(key, { commands, label });
  return (sending ??= (async () => { while (queue.size) { const [k, v] = queue.entries().next().value!; queue.delete(k); await edit(v.commands, v.label, k); } sending = null; })());
}
/** Ends a drag: what comes next is a new undo step. It waits for the last value of the drag. */
export const settle = async (): Promise<any> => { await sending; await call("settle").catch(() => {}); };
export async function task(cmd: string, args: object = {}) { try { const v = await call(cmd, args); if (v && typeof v === "object" && "open" in v) accept(v); poll(); } catch (e) { fail(e); } }
export const running = (kind: string) => app().status?.tasks.some((t) => t.kind === kind && t.state === "running") ?? false;

const seen = new Set<string>();
if (typeof document !== "undefined") document.addEventListener("visibilitychange", () => { if (!document.hidden && !first) poll(); });
let timer = 0;
export async function poll() {
  clearTimeout(timer);
  try {
    const asked = performance.now(), s = await call<Status>("status");
    // The same answer as last time is not news, and nothing needs to redraw.
    if (JSON.stringify(s) !== JSON.stringify(app().status)) put({ status: s });
    if (asked > sourceAt && JSON.stringify(s.source) !== JSON.stringify(app().source)) put({ source: s.source, ...(s.source && beside() ? { watch: s.source } : {}) });
    loadIndex(`${s.media_rev}:${s.revision}`);
    if (app().st?.open !== undefined && s.revision !== app().st!.revision) { accept(await call<State>("state")); if (!first && s.source && beside()) release(); }
    if (first && s.source && beside()) release();
    if (s.show && s.show.n !== shown) { const old = first; shown = s.show.n; if (!old) show(s.show); }
    if (s.changes !== changes) { changes = s.changes; if (!first) { await refreshSettings(); refreshLibrary(); } }
    for (const t of s.tasks) if (t.state !== "running" && !seen.has(t.id)) { seen.add(t.id); if (first) continue; await finished(t); }
    for (const j of s.exports) { const k = j.id + j.state; if (["done", "failed"].includes(j.state) && !seen.has(k)) { seen.add(k); if (!first) j.state === "done" ? toast(`${j.name} is ready`, "good", { label: "Show", run: () => import("./api").then((a) => a.reveal(j.options.path)) }) : toast(`Export failed: ${j.error}`, "error"); } }
    first = false;
    const busy = s.tasks.some((t) => t.state === "running") || s.exports.some((j) => ["rendering", "waiting"].includes(j.state)) || (s.imports.open > 0 && !s.imports.paused);
    timer = window.setTimeout(poll, busy ? 350 : document.hidden ? 5000 : 1200);
  } catch { timer = window.setTimeout(poll, 1500); }
}
let first = true;
let shown = 0, changes = 0;
/** Does what an AI app connected through KEO MCP asked for. */
function show(v: Show) {
  if (v.home) return put({ sel: [], template: null, full: false, modal: null });
  const p: Partial<App> = {};
  if (v.panel) Object.assign(p, { tab: v.panel === "mcp" ? "ai" : v.panel, leftOpen: true, template: null });
  if (v.clip_ids) { p.sel = v.clip_ids; if (v.clip_ids.length) Object.assign(p, { right: "props", rightOpen: true }); }
  if (v.media_ids) { p.media = v.media_ids; if (v.media_ids.length) p.focus = "media"; }
  if (v.dialog || v.settings_page) p.modal = v.dialog === "none" ? null : { kind: v.dialog ?? "settings" };
  if (v.settings_page) p.settingsPage = v.settings_page;
  put(p);
  if (v.fit_timeline) setTimeout(() => dispatchEvent(new Event("keo-fit")), 60);
}
/** Tells the engine what is open and selected, so an AI app knows what "this clip" is. */
let told = "", telling = 0;
if (typeof document !== "undefined") useApp.subscribe((s) => {
  const v = { panel: s.tab === "ai" ? "mcp" : s.tab, clips: s.sel, media: s.media, dialog: s.modal?.kind ?? null }, k = JSON.stringify(v);
  if (!s.ready || k === told) return;
  told = k; clearTimeout(telling); telling = window.setTimeout(() => call("window", v).catch(() => {}), 150);
});
/** When the player last changed file, so an older answer cannot undo it. */
let sourceAt = 0;
export const setSource = (source: Viewed | null) => { sourceAt = performance.now(); put({ source, ...(source && beside() ? { watch: source } : {}) }); };
async function finished(t: Status["tasks"][number]) {
  if (t.kind === "ai") return aiDone(t);
  if (t.state === "failed") return fail(t.error);
  if (t.state === "cancelled") return;
  const r = t.result ?? {};
  if (MEDIA_TASKS.includes(t.kind)) return mediaDone(t);
  if (["open", "template", "demo"].includes(t.kind)) accept(await call<State>("state"));
  if (t.kind === "template") { put({ sel: [], tab: "media", template: null }); toast("Template built. Every clip, title and effect can be edited.", "good"); setTimeout(() => window.dispatchEvent(new Event("keo-fit")), 60); }
  if (t.kind === "import") { if (r.errors?.length) toast(`${r.errors.length} file${r.errors.length > 1 ? "s" : ""} could not be imported: ${r.errors[0].file} - ${r.errors[0].error}`, "error"); else if (r.added) toast(`Imported ${r.added} ${r.added === 1 ? "file" : "files"}${r.same ? `. ${r.same} ${r.same === 1 ? "has" : "have"} the same contents as media you already had` : ""}`, "good"); else if (r.media?.length) toast("That media is already in this project"); put({ media: r.media ?? [] }); showNew(r.media ?? []); if (r.clips?.length) put({ sel: r.clips }); import("./modules/media/services").then((s) => s.arrived(t.id, r.media ?? [])); }
  if (t.kind === "record") { if (r.clip) put({ sel: [r.clip] }); return r.warn ? toast(r.warn, "error") : toast(r.clip ? "Recording added to the timeline" : "Recording added to Media", "good", { label: "Show file", run: () => import("./api").then((a) => a.reveal(r.path)) }); }
  if (t.kind === "open" && r.imported) import("./Carry").then((c) => c.arrived(r));
  if (t.kind === "archive" && app().modal?.kind !== "export") toast("Project file saved", "good", { label: "Show", run: () => import("./api").then((a) => a.reveal(r.path)) });
  if (t.kind === "voice" || t.kind === "picture") { toast(t.kind === "voice" ? "Voice-over added" : "Picture added", "good"); if (r.clip) put({ sel: [r.clip] }); }
  if (t.kind === "speech_model") refreshLibrary();
  if (r.message) toast(r.message, "good");
}
/** Takes the follow-up questions off the end of an answer: "Next: a | b | c". */
const followed = (s: string) => { const m = /\n?\s*\**Next:\**\s*(.+)\s*$/i.exec(s); return m && m.index > 0 ? { text: s.slice(0, m.index).trim(), next: m[1].split("|").map((x) => x.trim()).filter((x) => x && x.length < 120).slice(0, 3) } : { text: s }; };
function aiDone(t: Status["tasks"][number]) {
  const r = t.result ?? {};
  const cost = r.input_tokens != null ? `${r.model} · ${(r.input_tokens + r.output_tokens).toLocaleString()} tokens · ${r.cost == null ? "cost: see provider" : "about $" + r.cost.toFixed(r.cost < 0.1 ? 3 : 2)}` : undefined;
  const m = t.state === "failed" ? { role: "assistant" as const, text: t.error, error: true } : t.state === "cancelled" ? { role: "assistant" as const, text: "Stopped. Nothing was changed." } : { role: "assistant" as const, ...followed(r.summary || (r.draft ? "The draft is ready." : "No changes were needed.")), meta: cost };
  put({ chat: [...app().chat, m], right: "ai", rightOpen: true });
}
export async function refreshSettings() { put({ settings: await call("settings"), providers: await call("ai_providers") }); }
export async function setting(key: string, value: unknown) { put({ settings: { ...app().settings, [key]: value } }); try { put({ settings: await call("set", { key, value }) }); } catch (e) { fail(e); } }
/** The window does not wait for the computer's fonts, which take a moment to read the first time. */
export const refreshLibrary = async () => { const l = await call<any>("library"); put({ lib: { ...l, fonts: l.fonts ?? app().lib?.fonts ?? [] } }); if (!l.fonts) call<string[]>("fonts").then((fonts) => put({ lib: { ...app().lib!, fonts } })).catch(() => {}); };

export const seek = (f: number) => { if (app().source) setSource(null); const e = length(project()); const g = Math.max(0, Math.min(Math.round(f), Math.max(0, e))); usePlay.setState({ frame: g }); sought = performance.now(); wanted = g; pump(); };
/** When the playhead was last put somewhere. Pictures asked for before that still carry the old place. */
export let sought = 0;
let wanted: number | null = null, seeking = false;
async function pump() { if (seeking) return; seeking = true; while (wanted !== null) { const f = wanted; wanted = null; await call("seek", { frame: f }).catch(() => {}); } seeking = false; sought = performance.now(); }
export const seekPending = () => seeking || wanted !== null;
export const play = async (on = !usePlay.getState().playing || (!!app().source && beside())) => { if (beside()) await release(); usePlay.setState({ playing: on }); call("play", { on }).catch(fail); };

/** Pictures are fetched a few at a time and kept as object URLs. */
const urls = new Map<string, Promise<string>>();
const waiting: (() => void)[] = [];
let active = 0;
export function image(cmd: string, args: object, version = ""): Promise<string> {
  const k = cmd + JSON.stringify(args) + version;
  let p = urls.get(k);
  // Pictures not used for a long time are let go, so a long session does not keep growing.
  if (p) { urls.delete(k); urls.set(k, p); }
  while (urls.size > 900) { const [old, u] = urls.entries().next().value!; urls.delete(old); u.then(URL.revokeObjectURL, () => {}); }
  if (!p) {
    p = (async () => { if (active >= 6) await new Promise<void>((r) => waiting.push(r)); active++; try { return URL.createObjectURL(new Blob([await blob(cmd, args)])); } finally { active--; waiting.shift()?.(); } })();
    p.catch(() => setTimeout(() => urls.delete(k), 4000));
    urls.set(k, p);
  }
  return p;
}
const waves = new Map<string, Promise<Uint8Array>>();
export function wave(args: object): Promise<Uint8Array> { const k = JSON.stringify(args); let p = waves.get(k); if (!p) { p = blob("peaks", { ...args, rate: 40 }).then((b) => new Uint8Array(b)); p.catch(() => setTimeout(() => waves.delete(k), 4000)); waves.set(k, p); } return p; }

/** Text styles the user saved from a title or caption. */
export const ownStyles = (looks: any[] = app().settings.looks ?? []): { id: string; name: string; text: any; y: number }[] => looks.filter((l) => l.text).map((l) => ({ id: l.id, name: l.name, text: l.text, y: l.y ?? 0 }));
/** Add something from a library at the playhead or a chosen place. */
export async function place(i: DragItem, frame = now(), track?: string, clip?: string) {
  const p = project();
  if (!p) return;
  const l = app().lib!, f = Math.round(rate());
  const target = clip ? [clip] : app().sel;
  if (i.kind === "media") { const m = p.media.find((m) => m.id === i.id); if (m?.offline) return toast(`${m.name} is missing. Relink it first.`, "error"); const r = await act("media_place", { items: i.items ?? [{ media: i.id, range: m?.marks }], start: frame, track }); if (r?.created) { put({ sel: r.created.slice(0, 1), focus: "clip" }); if (app().source) (await import("./modules/media/services")).closeSource(); } }
  else if (i.kind === "sound" || i.kind === "scene") { const r = await act("add_" + i.kind, { id: i.id, start: frame, track }); if (r?.created) put({ sel: r.created.slice(-1) }); }
  else if (i.kind === "text") { const t = l.texts.find((t) => t.id === i.id) ?? ownStyles().find((t) => t.id === i.id); if (!t) return; const k = Math.min(p.settings.width, p.settings.height) / 1080; const r = await edit([{ operation: "add_text", start: frame, duration: Math.max(1, Math.round(rate() * (app().settings.title_seconds ?? 4))), text: t.text, y: t.y * k, track_id: track }], `Add ${t.name}`); if (r?.created) put({ sel: r.created.slice(-1), clipTab: "text", right: "props" }); }
  else if (i.kind === "element") { const e = l.elements.find((e) => e.id === i.id)!; const r = await edit([{ operation: "add_shape", start: frame, duration: Math.max(1, Math.round(rate() * (app().settings.title_seconds ?? 4))), track_id: track, shape: { kind: e.id, width: e.width, height: e.height, fill: e.fill, stroke: e.stroke, stroke_width: e.stroke_width, glow: e.id.includes("glow") ? 1 : 0 } }], `Add ${e.name}`); if (r?.created) put({ sel: r.created.slice(-1), clipTab: "text", right: "props" }); }
  else if (i.kind === "graphic") { const r = await edit([{ operation: "add_graphic", graphic: i.id, start: frame, ...i.graphic }], `Add ${i.label}`); if (r?.created) put({ sel: r.created, clipTab: r.created.length > 1 ? "text" : "video", right: "props" }); }
  else if (i.kind === "effect" && !clip && (app().fxTo === "layer" || !target.length)) await overAll(i, frame, track);
  else if (i.kind === "transition" && !clip && app().cut) await cutTo(app().cut!, i.id, i.label);
  else if (!target.length) toast(`Select a clip first, or drag ${i.label} onto one`);
  else if (i.kind === "effect") { if (await edit(target.map((c) => ({ operation: "add_effect", clip_id: c, effect: i.id })), `Add ${i.label}`)) put({ sel: target, clipTab: "effects", right: "props" }); }
  else if (i.kind === "look") await edit(target.map((c) => ({ operation: "set_grade", clip_id: c, grade: { lut: i.id, lut_intensity: 1 } })), `Apply ${i.label}`);
  else if (i.kind === "transition") { const t = { kind: i.id, duration: Math.max(1, Math.round(rate() * (app().settings.transition_seconds ?? 0.6))) }; if (await edit(target.map((c) => ({ operation: "set_transition", clip_id: c, edge: "in", transition: t })), `Add ${i.label}`)) put({ sel: target, clipTab: "effects", right: "props" }); }
}
/** Puts an effect over the whole picture for a few seconds, as an adjustment layer. */
export async function overAll(i: DragItem, frame: number, track?: string) {
  const p = project()!; if (!length(p)) return toast("Add a clip to the timeline first");
  const key = "layer-" + Date.now(), a = await edit([{ operation: "add_adjustment", start: frame, duration: Math.round(rate() * 3), track_id: track }], `Add ${i.label}`, key), id = a?.created?.at(-1);
  if (id && (await edit([{ operation: "add_effect", clip_id: id, effect: i.id }, { operation: "set_clip", clip_id: id, options: { name: i.label } }], `Add ${i.label}`, key))) put({ sel: [id], clipTab: "effects", right: "props" });
}
/** The place where one clip hands over to the next on the same track. */
export const joins = (p: Project) => seqOf(p).tracks.filter((t) => t.kind === "video" && !t.locked).flatMap((t) => t.clips.slice(1).map((c, i) => ({ a: t.clips[i], c })).filter((x) => x.a.start + x.a.duration === x.c.start));
/** Long enough to see, never longer than half of either clip. */
const fits = (n: number, ...c: (Clip | undefined)[]) => Math.max(1, Math.min(n, ...c.filter((x) => !!x).map((x) => Math.floor(x!.duration / 2))));
export async function cutTo(k: Cut, kind: string | null, label = "transition") {
  const p = project(), c = findClip(p, k.clip); if (!p || !c) return put({ cut: null });
  const was = k.edge === "in" ? c.clip.transition_in : c.clip.transition_out, a = k.edge === "in" ? joins(p).find((x) => x.c.id === k.clip)?.a : undefined;
  const v = await edit([{ operation: "set_transition", clip_id: k.clip, edge: k.edge, transition: kind ? { ...(was ?? {}), kind, duration: was?.duration ?? fits(Math.round(rate() * (app().settings.transition_seconds ?? 0.6)), c.clip, a) } : null }], kind ? `Add ${label}` : "Remove transition");
  if (v) put({ cut: k });
}
/** The same transition on every cut of the video tracks. */
export function cutAll(t: Transition | null) {
  const p = project(), l = p ? joins(p).filter((x) => !(x.a.source.type === "text" && x.c.source.type === "text")) : []; if (!l.length) return toast("There are no cuts yet. A cut is where two clips touch.");
  return edit(l.map((x) => ({ operation: "set_transition", clip_id: x.c.id, edge: "in", transition: t && { ...t, duration: fits(t.duration, x.a, x.c) } })), t ? `Transition on ${l.length} cuts` : "Remove all transitions").then((v) => { if (v) toast(t ? `Added to ${l.length} ${l.length === 1 ? "cut" : "cuts"}` : "Transitions removed", "good"); });
}
/** Click adds, dragging places on the timeline. */
export function dragStart(e: React.PointerEvent, item: DragItem) {
  if (e.button !== 0) return;
  const x0 = e.clientX, y0 = e.clientY;
  let on = false;
  const move = (m: PointerEvent) => { if (!on && Math.hypot(m.clientX - x0, m.clientY - y0) > 6) on = true; if (on) put({ drag: { ...item, x: m.clientX, y: m.clientY } }); };
  const up = (m: PointerEvent) => { removeEventListener("pointermove", move); removeEventListener("pointerup", up); removeEventListener("pointercancel", up); if (on) { window.dispatchEvent(new CustomEvent("keo-drop", { detail: { item, x: m.clientX, y: m.clientY } })); put({ drag: null }); const stop = (c: Event) => { c.stopPropagation(); c.preventDefault(); }; addEventListener("click", stop, { capture: true, once: true }); setTimeout(() => removeEventListener("click", stop, true), 30); } };
  addEventListener("pointermove", move); addEventListener("pointerup", up); addEventListener("pointercancel", up);
}
