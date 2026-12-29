import { openRecord } from "../../Record";
// Everything the Media screens can do. The player, inspector, menus and keyboard all call the same functions.
import { call, FILES, MEDIA, openMedia, pickFiles, pickFolder, reveal } from "../../api";
import { act, openSettings, app, dragStart, edit, fail, now, play, poll, project, put, seek, setSource, task, toast, useApp, usePlay, type MenuItem, type Placed } from "../../store";
import type { Media, Subclip, Viewed } from "../../types";
import { menu } from "../../ui";
import { touch } from "../../Preview";
import { entry, go, med, moving, mset, selected } from "./store";
import type { Fresh } from "./components/AddVideo";
import type { ImportOptions } from "./types";

export const LABELS: [string, string][] = [["red", "#f0665f"], ["orange", "#f0913c"], ["yellow", "#f0c429"], ["green", "#43c98a"], ["teal", "#2dd4c4"], ["blue", "#4a9bf0"], ["purple", "#8b6cf5"], ["pink", "#e56bb5"]];
export const colour = (n: string | null | undefined) => LABELS.find((l) => l[0] === n)?.[1] ?? "transparent";
export const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
export const say = (s: string) => cap(s.replace(/_/g, " "));
const ask = (title: string, value: string, done: (v: string) => void) => put({ modal: { kind: "rename", title, value, done } });
const confirm = (title: string, text: string, yes: string, run: () => void) => put({ modal: { kind: "confirm", title, text, yes, run } });
export const many = (n: number, one = "file", more = one + "s") => `${n} ${n === 1 ? one : more}`;

// Player
export async function openSource(id: string, seconds?: number) {
  const m = project()?.media.find((m) => m.id === id);
  put({ media: app().media.includes(id) ? app().media : [id], focus: "media" });
  if (!m) return;
  if (m.offline) { if (app().source) closeSource(); return; }
  touch();
  try { const same = app().source?.media === id, s = await call<Viewed>("source_open", { media: id, seconds }); setSource(s); if (!same && seconds === undefined) usePlay.setState({ at: 0, playing: false }); if (seconds !== undefined) usePlay.setState({ at: Math.floor(seconds * (s.fps.num / s.fps.den) + 1e-3), playing: false }); } catch (e) { fail(e); }
}
export async function closeSource() { if (!app().source) return; setSource(null); touch(); await call("source_close").catch(fail); }
export const srcFps = (s: Viewed) => s.fps.num / s.fps.den;
/** The file's own time, whatever the playing speed or direction. */
export const srcTime = (s: Viewed, frame: number) => { const t = (frame * Math.abs(s.rate)) / srcFps(s); return s.rate < 0 ? Math.max(0, (s.frames - 1) / srcFps(s) - t) : t; };
export const here = () => { const s = app().source; return s ? srcTime(s, usePlay.getState().at) : 0; };
let next: number | null = null, going = false;
export async function seekSource(seconds: number) {
  const s = app().source; if (!s) return;
  const f = Math.max(0, Math.min(s.frames - 1, Math.floor(seconds * srcFps(s) + 1e-3)));
  touch(); if (s.rate !== 1) setSource({ ...s, rate: 1 });
  usePlay.setState({ at: f, playing: false }); next = (f + 0.01) / srcFps(s);
  if (going) return; going = true;
  while (next !== null) { const t = next; next = null; await call("source_seek", { seconds: t }).catch(() => {}); }
  going = false; touch();
}
export const stepSource = (n: number) => { const s = app().source; if (s) seekSource(here() + (n + 0.02) / srcFps(s)); };
export async function playSource(on: boolean, o: { rate?: number; range?: boolean; loop?: boolean } = {}) {
  const s = app().source; if (!s) return;
  const rate = on ? o.rate ?? 1 : 1, t = here(); touch();
  usePlay.setState({ playing: on, at: rate === s.rate ? usePlay.getState().at : Math.round((rate < 0 ? (s.frames - 1) / srcFps(s) - t : t) * srcFps(s) / Math.abs(rate)) }); setSource({ ...s, rate });
  await call("source_play", { on, rate, range: o.range, loop: o.loop }).catch(fail);
}
export const setMarks = (m: Media, v: [number, number] | null) => edit([{ operation: "update_media", media_id: m.id, marks: v }], v ? "Set In and Out" : "Clear In and Out", "marks" + m.id);
export function mark(end: 0 | 1) {
  const s = app().source, m = project()?.media.find((m) => m.id === s?.media); if (!s || !m || !moving(m)) return;
  const t = here() + (end ? 1 / srcFps(s) : 0), v: [number, number] = end ? [m.marks && m.marks[0] < t ? m.marks[0] : 0, t] : [t, m.marks && m.marks[1] > t ? m.marks[1] : m.duration];
  if (v[1] - v[0] > 0.01) setMarks(m, v);
}
export const capture = async () => { try { const r = await call<any>("source_capture"); const v = await act("state"); if (v) toast("Frame saved to Media", "good", { label: "Show", run: () => reveal(r.path) }); } catch (e) { fail(e); } };
export const sourceOption = async (o: { proxy?: boolean; full?: boolean }) => { try { setSource(await call<Viewed>("source_options", o)); } catch (e) { fail(e); } };

// Timeline
export async function toTimeline(items: Placed[], o: { insert?: boolean; what?: "both" | "audio" | "video"; start?: number; track?: string } = {}) {
  const p = project(), gone = items.map((i) => p?.media.find((m) => m.id === i.media)).find((m) => m?.offline);
  if (gone) return toast(`${gone.name} is missing. Relink it first.`, "error");
  const start = o.start ?? now();
  const open = !!app().source || !!app().watch, v = await act("media_place", { items, start, track: o.track, insert: o.insert, what: o.what, follow: true });
  if (v?.created) {
    // From the player, the playhead moves past what was added, so the next one follows it.
    if (open && v.next != null) { if (app().source) usePlay.setState({ frame: v.next }); else seek(v.next); }
    put({ sel: v.created, focus: open ? "media" : "clip" }); toast(items.length === 1 ? "Added to the timeline" : `Added ${items.length} clips to the timeline`, "good", { label: "Show", run: () => closeSource() }); }
}
/** A file as it is marked: In to Out when set, otherwise all of it. */
export const placed = (m: Media, whole = false): Placed => ({ media: m.id, range: whole ? null : m.marks });
export function drag(e: React.PointerEvent, m: Media) {
  const ids = app().media.includes(m.id) ? app().media : [m.id], all = selected(project(), ids), len = (m: Media) => (m.marks ? m.marks[1] - m.marks[0] : moving(m) ? m.duration : 5);
  dragStart(e, { kind: "media", id: m.id, label: all.length > 1 ? many(all.length) : m.name, seconds: all.reduce((n, m) => n + len(m), 0), items: all.map((m) => placed(m)) });
}
export const dragPart = (e: React.PointerEvent, m: Media, r: [number, number], label = m.name) => dragStart(e, { kind: "media", id: m.id, label, seconds: r[1] - r[0], items: [{ media: m.id, range: r }] });
export const replaceClip = (m: Media) => edit([{ operation: "replace_media", clip_id: app().sel[0], media_id: m.id }], "Replace media");
export async function showOnTimeline(m: Media) { const r = await call<{ clips: { id: string; start: number }[] }>("media_reveal", { media: m.id }).catch(() => ({ clips: [] })); if (!r.clips.length) return toast("This file is not on the timeline yet"); await closeSource(); const { seek } = await import("../../store"); put({ sel: r.clips.map((c) => c.id) }); seek(r.clips[0].start); }

// Import
const AUDIO = ["wav", "mp3", "m4a", "aac", "flac", "ogg", "opus", "aif", "aiff", "wma"], PICTURE = ["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff"];
export const DEFAULTS: ImportOptions = { copy: false, folder: null, structure: true, thumbnails: true, waveforms: true, metadata: true, proxies: true, analysis: false, duplicates: true, sequences: true, sequence_fps: 24 };
export const savedOptions = (): ImportOptions => ({ ...DEFAULTS, proxies: app().settings.auto_proxies !== false, ...(app().settings.import_options ?? {}) });
/** Imports started here by the user. What an AI app imports is never asked about. */
const asked = new Map<string, { start?: number; track?: string }>();
let waiting: Fresh[] = [];
/** Shows the question as soon as no other window is open. */
const question = () => { if (app().modal || !waiting.length) return; const w = waiting; waiting = []; const old = w.find((x) => x.start !== undefined); put({ modal: { kind: "addvideo", ids: w.flatMap((x) => x.ids), others: w.flatMap((x) => x.others), start: old?.start, track: old?.track } }); };
if (typeof document !== "undefined") useApp.subscribe((s, o) => { if (o.modal && !s.modal && waiting.length) setTimeout(question, 60); });
/** An import has finished. Videos are asked about, and other files go where they were dropped. */
export function arrived(id: string, media: string[]) {
  const a = asked.get(id); if (!a) return; asked.delete(id);
  const l = media.map((i) => project()?.media.find((m) => m.id === i)).filter((m): m is Media => !!m && !m.offline), films = l.filter((m) => m.kind === "video" && !m.sequence && m.duration > 0.2), others = l.filter((m) => !films.includes(m)).map((m) => m.id);
  if (films.length) { waiting.push({ ids: films.map((m) => m.id), others: a.start !== undefined ? others : [], ...a }); question(); }
  else if (a.start !== undefined && others.length) void toTimeline(others.map((i) => ({ media: i, range: null })), a);
}
/** New files land in the folder that is open. */
const into = () => (app().tab === "media" && med().page.startsWith("bin:") ? med().page.slice(4) : null);
export function bringIn(paths: string[], o: { bin?: string | null; start?: number; track?: string; extra?: Partial<ImportOptions> } = {}) {
  if (!paths.length) return;
  const bin = o.bin === undefined ? into() : o.bin, run = async (x: ImportOptions) => {
    // When videos are asked about, nothing goes on the timeline before the answer.
    const ask = app().settings.video_ask !== false && !o.extra?.sound_only, args = ask ? { bin } : { bin, start: o.start, track: o.track };
    try { const v = await call<{ task: string }>("import", { paths, ...args, options: { ...x, ...o.extra } }); if (ask && v?.task) asked.set(v.task, { start: o.start, track: o.track }); poll(); } catch (e) { fail(e); }
  };
  if (app().settings.import_details === true) put({ modal: { kind: "import", paths, run, extra: o.extra } }); else void run(savedOptions());
}
export const importFiles = async (bin?: string | null) => bringIn(await pickFiles("Import media", [{ name: "Media and projects", extensions: [...MEDIA[0].extensions, "keoz", "keo"] }], true), { bin });
export const importFolder = async (sound = false, from?: string) => { const d = await pickFolder(sound ? "Choose a folder of sounds" : "Choose a folder to import", from); if (d) bringIn([d], { extra: sound ? { sound_only: true } : undefined }); };
export const importSequence = async () => { const f = await pickFiles("Choose any picture of the sequence", [{ name: "Pictures", extensions: PICTURE }]); if (f.length) bringIn(f, { extra: { whole_set: true, sequences: true } }); };
export async function importMenu(e: { currentTarget: EventTarget; preventDefault(): void }) {
  const b = (e.currentTarget as HTMLElement).getBoundingClientRect(), at = { clientX: b.left, clientY: b.bottom + 3, preventDefault: () => e.preventDefault() };
  const drives = await call<any>("media_storage").then((r) => r.drives.filter((d: any) => d.kind !== "computer" && d.connected)).catch(() => []);
  menu(at, [{ label: "Files…", key: "⌘I", run: () => importFiles() }, { label: "Folder…", run: () => importFolder() }, { label: "Image sequence…", run: importSequence }, { label: "Folder of sounds…", run: () => importFolder(true) }, { label: "Media from another project…", run: async () => bringIn(await pickFiles("Choose a KEO project or archive", [{ name: "KEO project", extensions: ["keoz", "keo"] }])) }, { label: "From the KEO Library…", run: () => put({ modal: { kind: "keolib" } }) },
    ...(drives.length ? [null, ...drives.map((d: any) => ({ label: `From ${d.name}…`, run: () => importFolder(false, d.path) }))] : []), null, { label: "Record voice…", key: "R", run: () => openRecord("voice") }, { label: "Record screen…", run: () => openRecord("screen") }, null, { label: "Import settings…", run: () => openSettings("media") }]);
}

// Files
export const change = (ids: string[], o: object, label: string) => edit(ids.map((i) => ({ operation: "update_media", media_id: i, ...o })), label);
export const rename = (m: Media) => ask("Rename media", m.name, (v) => change([m.id], { name: v }, "Rename media"));
export const relinkOne = async (m: Media) => { const [f] = await pickFiles(m.offline ? `Find ${m.name}` : `Replace ${m.name}`, MEDIA); if (f) act("relink", { media: m.id, path: f }); };
export const findMissing = async (folder: boolean) => { if (!folder) return task("media_find"); const d = await pickFolder("Choose a folder or drive to search"); if (d) task("media_find", { folder: d }); };
export const locate = (m: Media) => reveal(m.path).catch(fail);
export const external = (m: Media) => openMedia(m.path).catch(fail);
export const copyPath = (m: Media) => navigator.clipboard.writeText(m.path).then(() => toast("Location copied", "good"), () => toast("The location could not be copied", "error"));
export function remove(ids: string[]) {
  const l = selected(project(), ids); if (!l.length) return;
  const used = l.some((m) => entry(m.id)?.used), run = () => { if (ids.includes(app().source?.media ?? "")) closeSource(); edit([{ operation: "remove_media", media_ids: ids }], "Remove media"); };
  used ? confirm("Remove media and its clips?", "Clips on the timeline that use this media are removed too. You can undo this. The files stay on your computer.", "Remove", run) : run();
}
export const proxies = (ids: string[], force = false) => task("media_proxies", { media: ids, force });
export const analyse = (ids: string[], kinds: string[] = [], force = false) => task("media_analyse", { media: ids, kinds, force });
export const extractAudio = (m: Media) => task("media_extract_audio", { media: m.id });
export const taskOf = (kind: string) => app().status?.tasks.find((t) => t.kind === kind && t.state === "running");

// Folders, collections, tags
export const newFolder = (parent: string | null) => ask("New folder", "", async (v) => { const r = await edit([{ operation: "add_bin", name: v, parent }], "New folder"); if (parent) mset({ open: { ...med().open, [parent]: true } }); if (r?.created) go("bin:" + r.created[0]); });
export const moveTo = (ids: string[], bin: string | null) => change(ids, { bin }, "Move to folder");
export const newCollection = (smart: boolean) => put({ modal: { kind: "collection", smart } });
export const addToCollection = (id: string, ids: string[]) => { const c = project()!.collections.find((c) => c.id === id)!; if (c.rules.length) return toast(`${c.name} fills itself from its rules`); return edit([{ operation: "update_collection", collection_id: id, items: [...new Set([...c.items, ...ids])] }], `Add to ${c.name}`); };
export const dropFromCollection = (id: string, ids: string[]) => { const c = project()!.collections.find((c) => c.id === id)!; return edit([{ operation: "update_collection", collection_id: id, items: c.items.filter((i) => !ids.includes(i)) }], `Take out of ${c.name}`); };
export const tag = (ids: string[], add: string[], off: string[] = []) => edit([{ operation: "tag_media", media_ids: ids, add, remove: off }], add.length ? "Add tag" : "Remove tag");
export const newTag = (ids: string[]) => ask(ids.length ? `Tag ${many(ids.length)}` : "New tag", "", (v) => tag(ids, v.split(",").map((s) => s.trim()).filter(Boolean)));
export const saveSubclips = (m: Media, l: { name: string; start: number; end: number }[]) => edit([{ operation: "add_subclips", subclips: l.map((s) => ({ id: "", media_id: m.id, ...s })) }], l.length === 1 ? "Save subclip" : "Save scenes as subclips").then((v) => v && toast(l.length === 1 ? "Subclip saved" : `Saved ${l.length} subclips`, "good", { label: "Show", run: () => go("subclips") }));
export const subclipMenu = (e: React.MouseEvent, s: Subclip) => menu(e, [{ label: "Preview", run: () => openSource(s.media_id, s.start) }, { label: "Add at playhead", run: () => toTimeline([{ media: s.media_id, subclip: s.id }]) }, null, { label: "Rename…", run: () => ask("Rename subclip", s.name, (v) => edit([{ operation: "update_subclip", subclip_id: s.id, name: v }], "Rename subclip")) }, { label: "Remove", run: () => edit([{ operation: "remove_subclips", subclip_ids: [s.id] }], "Remove subclip") }]);
export function mediaMenu(e: React.MouseEvent, m: Media) {
  const p = project()!, s = app().media.includes(m.id) ? app().media : [m.id], l = selected(p, s), one = l.length === 1, x = entry(m.id), page = med().page, coll = page.startsWith("coll:") && p.collections.find((c) => c.id === page.slice(5));
  put({ media: s, focus: "media" });
  const live = !l.some((m) => m.offline), video = l.filter((m) => m.kind === "video" && !m.offline), sub = (title: string, items: MenuItem[]) => ({ label: title, run: () => menu({ clientX: e.clientX, clientY: e.clientY, preventDefault() {} }, items) });
  menu(e, [
    ...(one ? [{ label: "Preview", off: !live, run: () => openSource(m.id) } as MenuItem] : []),
    { label: "Add at playhead", off: !live, run: () => toTimeline(l.map((m) => placed(m))) }, { label: "Insert at playhead", off: !live, run: () => toTimeline(l.map((m) => placed(m)), { insert: true }) },
    ...(one && m.kind === "video" && m.has_audio ? [{ label: "Add sound only", off: !live, run: () => toTimeline([placed(m)], { what: "audio" }) }, { label: "Add picture only", off: !live, run: () => toTimeline([placed(m)], { what: "video" }) }] : []),
    ...(one ? [{ label: "Replace selected clip with this", off: app().sel.length !== 1 || !live, run: () => replaceClip(m) }, { label: "Show on the timeline", off: !x?.used, run: () => showOnTimeline(m) }] : []), null,
    ...(one ? [{ label: "Rename…", run: () => rename(m) }, { label: "Duplicate reference", run: () => edit([{ operation: "duplicate_media", media_id: m.id }], "Duplicate media") }] : []),
    { label: m.favorite ? "Remove from favourites" : "Add to favourites", run: () => change(s, { favorite: !m.favorite }, "Favourite") },
    sub("Colour label ▸", [...LABELS.map(([n]) => ({ label: cap(n), on: m.label === n, run: () => change(s, { label: n }, "Colour label") })), { label: "None", on: !m.label, run: () => change(s, { label: null }, "Colour label") }]),
    sub("Rating ▸", [5, 4, 3, 2, 1, 0].map((n) => ({ label: n ? "★".repeat(n) : "No rating", on: m.rating === n, run: () => change(s, { rating: n }, "Rating") }))),
    sub("Tags ▸", [...p.tags.map((t) => ({ label: t.name, on: m.tags.includes(t.id), run: () => (m.tags.includes(t.id) ? tag(s, [], [t.id]) : tag(s, [t.name])) })), { label: "New tag…", run: () => newTag(s) }]),
    sub("Move to folder ▸", [{ label: "Top level", on: !m.bin, run: () => moveTo(s, null) }, ...p.bins.map((b) => ({ label: path(p.bins, b.id), on: m.bin === b.id, run: () => moveTo(s, b.id) }))]),
    sub("Add to collection ▸", [...p.collections.filter((c) => !c.rules.length).map((c) => ({ label: c.name, on: c.items.includes(m.id), run: () => addToCollection(c.id, s) })), { label: "New collection…", run: () => newCollection(false) }]),
    ...(coll && !coll.rules.length ? [{ label: `Take out of ${coll.name}`, run: () => dropFromCollection(coll.id, s) }] : []), null,
    { label: video.some((m) => m.proxy) ? "Remake proxies" : "Make proxies", off: !video.length, run: () => proxies(s, true) }, { label: "Analyse on this computer", off: !live, run: () => analyse(s) },
    ...(one ? [{ label: "Extract sound", off: !live || m.kind !== "video" || !m.has_audio, run: () => extractAudio(m) }] : []), null,
    ...(one ? [{ label: m.offline ? "Relink…" : "Replace with another file…", run: () => relinkOne(m) }, { label: `Show in ${FILES}`, off: m.offline, run: () => locate(m) }, { label: "Copy location", run: () => copyPath(m) }, { label: "Open in another app", off: m.offline, run: () => external(m) }] : []), null,
    { label: "Remove from project", key: "⌫", run: () => remove(s) }]);
}
export function path(bins: { id: string; name: string; parent: string | null }[], id: string): string { const b = bins.find((b) => b.id === id); return b ? (b.parent ? path(bins, b.parent) + " / " : "") + b.name : ""; }

/** Keys while a file is in the player or media is selected. Returns true when the key was used. */
export function mediaKeys(e: KeyboardEvent): boolean {
  const k = e.key.toLowerCase(), s = app().source, mod = e.metaKey || e.ctrlKey, m = s && project()?.media.find((m) => m.id === s.media), on = usePlay.getState().playing;
  if (app().focus === "media" && app().tab === "media" && app().media.length) {
    if ((k === "delete" || k === "backspace") && !mod) { remove(app().media); return true; }
    if (mod && k === "a") { window.dispatchEvent(new Event("keo-media-all")); return true; }
    if (k === "enter" && !mod) { toTimeline(selected(project(), app().media).map((m) => placed(m))); return true; }
  }
  if (!s || !m || mod || e.altKey) return false;
  const o: Record<string, () => void> = {
    " ": () => playSource(!on), arrowleft: () => stepSource(e.shiftKey ? -Math.round(srcFps(s)) : -1), arrowright: () => stepSource(e.shiftKey ? Math.round(srcFps(s)) : 1), home: () => seekSource(0), end: () => seekSource(m.duration),
    j: () => playSource(true, { rate: on && s.rate < 0 ? Math.max(-8, s.rate * 2) : -1 }), k: () => playSource(false), l: () => playSource(true, { rate: on && s.rate > 0 ? Math.min(8, s.rate * 2) : 1 }),
    i: () => mark(0), o: () => mark(1), ",": () => toTimeline([placed(m)], { insert: true }), ".": () => toTimeline([placed(m)]), escape: () => (app().full ? put({ full: false }) : closeSource()),
  };
  if (!o[k]) return false;
  o[k](); return true;
}
export { play, poll };
