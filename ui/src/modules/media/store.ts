import { create } from "zustand";
import { call } from "../../api";
import { accept, app, fail, put, toast, useApp } from "../../store";
import type { Media, Project, Task } from "../../types";
import type { Entry, Found, Group, Index, Page } from "./types";

type MediaState = {
  page: Page; index: Index; q: string; type: string; fps: string; aspect: string; open: Record<string, boolean>;
  query: string; found: null | { results: Found[]; studied: number; total: number; looked_for: { word: string; not: boolean; as: string[]; related: boolean }[] }; groups: Group[] | null; checked: number; relink: null | { found: { media: string; name: string; was: string; path: string; how: string }[]; left: number };
};
export const useMedia = create<MediaState>(() => ({ page: "browse", index: { rev: 0, items: {}, collections: {} }, q: "", type: "all", fps: "all", aspect: "all", open: {}, query: "", found: null, groups: null, checked: 0, relink: null }));
export const med = () => useMedia.getState();
export const mset = (p: Partial<MediaState>) => useMedia.setState(p);
export const go = (page: Page) => { mset({ page }); put({ tab: "media" }); };
export const entry = (id: string): Entry | undefined => med().index.items[id];
export const useEntry = (id?: string) => useMedia((s) => (id ? s.index.items[id] : undefined));

/** What is known about each file is read again only when the engine says something changed. */
let have = "", want = "", busy = false, whose = "";
export async function loadIndex(rev: string) {
  want = rev;
  const id = app().st?.open ? app().st!.project.id : "";
  if (id !== whose) { whose = id; have = ""; mset({ page: "browse", found: null, groups: null, relink: null, q: "", query: "", type: "all", fps: "all", aspect: "all" }); }
  if (busy || have === want || !id) return;
  busy = true;
  try { const rev = want; mset({ index: await call<Index>("media_index") }); have = rev; } catch { /* closed meanwhile */ } finally { busy = false; }
}

export const TYPES: [string, string][] = [["videos", "Videos"], ["images", "Images"], ["audio", "Audio"], ["graphics", "Graphics"], ["sequences", "Image Sequences"]];
export const typeOf = (m: Media, e?: Entry) => (m.sequence ? "sequences" : m.kind === "video" ? "videos" : m.kind === "audio" ? "audio" : m.kind === "svg" || e?.alpha ? "graphics" : "images");
export const moving = (m: Media) => m.kind === "video" || m.kind === "audio";
const WEEK = 7 * 86400e3;
/** Everything a page of the module lists, before search and filters. */
export function listed(p: Project, x: Index, page: Page): Media[] {
  const of = (ids: string[]) => ids.map((i) => p.media.find((m) => m.id === i)).filter(Boolean) as Media[];
  if (page.startsWith("bin:")) return p.media.filter((m) => m.bin === page.slice(4));
  if (page.startsWith("coll:")) return of(x.collections[page.slice(5)] ?? []);
  if (page.startsWith("tag:")) return p.media.filter((m) => m.tags.includes(page.slice(4)));
  switch (page) {
    case "browse": return p.media.filter((m) => !m.bin || !p.bins.some((b) => b.id === m.bin));
    case "favourites": return p.media.filter((m) => m.favorite);
    case "recent": { const t = p.media.filter((m) => Date.now() - m.imported < WEEK); return [...t].sort((a, b) => b.imported - a.imported); }
    case "missing": return p.media.filter((m) => m.offline && !x.items[m.id]?.drive);
    case "offline": return p.media.filter((m) => m.offline && x.items[m.id]?.drive);
    case "all": return p.media;
    default: return TYPES.some((t) => t[0] === page) ? p.media.filter((m) => typeOf(m, x.items[m.id]) === page) : p.media;
  }
}
export const aspectOf = (m: Media) => (!m.width ? "" : m.width > m.height * 2 ? "ultrawide" : m.width > m.height * 1.02 ? "landscape" : m.height > m.width * 1.02 ? "portrait" : "square");
export const selected = (p: Project | null, ids: string[]) => ids.map((i) => p?.media.find((m) => m.id === i)).filter(Boolean) as Media[];
export const useSelected = () => { const p = useApp((s) => (s.st?.open ? s.st.project : null)), ids = useApp((s) => s.media); return selected(p, ids); };

/** After an import, move to a list that shows the new files if this one does not. */
export function showNew(ids: string[]) { const p = app().st?.project; if (!p || !ids.length || med().page === "queue") return; const l = listed(p, med().index, med().page); if (!ids.some((i) => l.some((m) => m.id === i))) mset({ page: "recent", q: "", type: "all", fps: "all", aspect: "all" }); }
export const MEDIA_TASKS = ["find", "duplicates", "analysis", "consolidate", "extract", "proxy", "speech"];
/** A background job of this module ended. */
export async function mediaDone(t: Task) {
  const r = t.result ?? {}, errors: string[] = r.errors ?? [];
  if (errors.length) fail(`${errors.length === 1 ? "" : `${errors.length} files had a problem. `}${errors[0]}`);
  if (["extract", "consolidate"].includes(t.kind)) accept(await call("state"));
  switch (t.kind) {
    case "find": mset({ relink: r }); if (r.found.length) put({ modal: { kind: "relink" } }); else toast(r.left ? `${r.left === 1 ? "The missing file was" : `The ${r.left} missing files were`} not found. Try another folder or drive.` : "Nothing is missing"); break;
    case "duplicates": mset({ groups: r.groups, checked: r.checked }); go("duplicates"); break;
    case "analysis": if (r.count) toast(`Analysed ${r.count} ${r.count === 1 ? "file" : "files"} on this computer`, "good"); break;
    case "consolidate": toast(`Copied ${r.count} ${r.count === 1 ? "file" : "files"} into the project folder. The originals are still where they were.`, "good"); break;
    case "extract": put({ media: [r.media], focus: "media" }); toast("The sound is now a file of its own in Media", "good"); break;
    case "proxy": if (r.made) toast(`${r.made} ${r.made === 1 ? "proxy" : "proxies"} ready`, "good"); break;
    case "speech": toast(r.allowed ? "Speech recognition is allowed" : "Speech recognition was not allowed", r.allowed ? "good" : "info"); window.dispatchEvent(new Event("keo-speech")); break;
  }
}
