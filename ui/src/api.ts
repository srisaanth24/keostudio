// The only bridge to the engine. In the app it is Tauri; during interface work it is the local dev server.
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";

export const inApp = "__TAURI_INTERNALS__" in window;
export const mac = navigator.userAgent.includes("Mac");
/** Platform words, and shortcuts written the way each system shows them. */
export const PC = mac ? "Mac" : "PC", FILES = mac ? "Finder" : "File Explorer";
export const keyText = (s: string) => (mac ? s : s.replace(/⌘/g, "Ctrl+").replace(/⇧\s?/g, "Shift+").replace(/⌫/g, "Del").replace(/⌥/g, "Alt"));
const DEV = "http://127.0.0.1:7420";
async function post(path: string, args: unknown) {
  const r = await fetch(DEV + path, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(args) });
  if (!r.ok) throw await r.text();
  return r;
}
/** The project the window has, so the engine can answer with only what changed. */
export const held = { stamp: 0 };
export async function call<T = any>(cmd: string, args: object = {}): Promise<T> {
  args = { ...args, _have: held.stamp };
  if (inApp) return invoke<T>("call", { cmd, args });
  return (await post("/call/" + cmd, args)).json();
}
export async function blob(cmd: string, args: object = {}): Promise<ArrayBuffer> {
  if (inApp) return invoke<ArrayBuffer>("blob", { cmd, args });
  return (await post("/blob/" + cmd, args)).arrayBuffer();
}
export type Filter = { name: string; extensions: string[] };
const typed = (what: string) => new Promise<string | null>((ok) => window.dispatchEvent(new CustomEvent("keo-ask-path", { detail: { what, ok } })));
export async function pickFiles(title: string, filters: Filter[], multiple = false, defaultPath?: string): Promise<string[]> {
  if (!inApp) { const p = await typed(title); return p ? p.split("\n") : []; }
  const r = await open({ title, filters, multiple, defaultPath });
  return r == null ? [] : Array.isArray(r) ? r : [r];
}
export async function pickFolder(title: string, defaultPath?: string): Promise<string | null> { return inApp ? ((await open({ title, directory: true, defaultPath })) as string | null) : typed(title); }
export async function pickSave(title: string, name: string, filters: Filter[]): Promise<string | null> { return inApp ? save({ title, defaultPath: name, filters }) : typed(title); }
export const reveal = (path: string) => (inApp ? invoke("reveal", { path }) : Promise.resolve());
export const openMedia = (path: string) => (inApp ? invoke("open_media", { path }) : Promise.resolve());
export const openLink = (url: string) => (inApp ? invoke("link", { url }) : (window.open(url, "_blank", "noopener"), Promise.resolve()));
/** The system settings page where the user allows recording. */
export const privacy = (what: "mic" | "screen") => (inApp ? invoke("privacy", { what }) : Promise.resolve());
export const minimize = () => (inApp ? invoke("minimize") : Promise.resolve());
export const MEDIA: Filter[] = [{ name: "Media", extensions: ["mp4", "mov", "m4v", "mkv", "webm", "avi", "mxf", "mts", "m2ts", "ts", "mpg", "mpeg", "wmv", "flv", "3gp", "wav", "mp3", "m4a", "aac", "flac", "ogg", "opus", "aif", "aiff", "wma", "png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif", "svg"] }];
