import { app, put, setting, useApp } from "./store";

/** How the window is arranged. Everything here is changed on the Customise page and kept in Settings. */
export type Shown = { order: string[]; hidden: string[] };
export type Col = "left" | "player" | "right";
export type Place = "bottom" | "top" | "left" | "right" | "float";
export type Workspace = {
  cols: Col[]; railRight: boolean; railNames: boolean; /** Where the timeline is, the width of the tall preview beside it (0 fits the picture) and the place of a floating one. */ timeline: Place; pw: number; box: null | { x: number; y: number; w: number; h: number }; offered: boolean; rows: "small" | "normal" | "large"; monitor: "right" | "left" | "float" | "off";
  left: number; media: number; right: number; watch: number; rail: Shown; tools: Shown; bar: Shown; showBar: boolean;
};
const small = () => typeof innerWidth !== "undefined" && innerWidth < 1450;
export const usual = (): Workspace => ({ cols: ["left", "player", "right"], railRight: false, railNames: true, timeline: "bottom", pw: 0, box: null, offered: false, rows: "normal", monitor: "right", left: small() ? 372 : 412, media: small() ? 400 : 440, right: small() ? 326 : 348, watch: small() ? 150 : 176, rail: { order: [], hidden: [] }, tools: { order: [], hidden: [] }, bar: { order: [], hidden: [] }, showBar: true });
let last: any = NaN, made: Workspace = usual();
/** The saved arrangement on top of the usual one. The same object is given back until it changes. */
export function read(v: any): Workspace {
  if (v === last) return made;
  last = v; const u = usual(); made = { ...u, ...(v ?? {}) };
  if (v?.timelineTop && !v.timeline) made.timeline = "top";
  if (!["bottom", "top", "left", "right", "float"].includes(made.timeline)) made.timeline = "bottom";
  // The width it came with before tiles stood four in a row.
  if (made.left === 290 || made.left === 312) made.left = u.left;
  if (made.cols?.length !== 3 || u.cols.some((c) => !made.cols.includes(c))) made.cols = u.cols;
  return made;
}
export const ws = () => read(app().settings.workspace);
export const useWs = () => useApp((s) => read(s.settings.workspace));
/** While something is dragged only the window changes; letting go saves it. */
export const setWs = (p: Partial<Workspace>, save = true) => { const v = { ...ws(), ...p }; put({ settings: { ...app().settings, workspace: v } }); if (save) setting("workspace", v); };
/** Puts a list in the user's order. Things added by an update go to their usual place at the end. */
export function arrange<T>(all: T[], id: (x: T) => string, s: Shown, every = false): T[] {
  const at = (x: T) => { const i = s.order.indexOf(id(x)); return i < 0 ? 1000 + all.indexOf(x) : i; };
  return [...all].sort((a, b) => at(a) - at(b)).filter((x) => every || !s.hidden.includes(id(x)));
}
export const ROWS = { small: [38, 32], normal: [56, 46], large: [86, 66] } as const;

export type Saved = { name: string; workspace: Workspace; leftOpen: boolean; rightOpen: boolean; dock: boolean; height: number };
export const saveLayout = (name: string) => setting("layouts", [...((app().settings.layouts as Saved[]) ?? []).filter((x) => x.name !== name), { name, workspace: ws(), leftOpen: app().leftOpen, rightOpen: app().rightOpen, dock: app().dock, height: app().settings.timeline_height ?? 300 }]);
export const useLayout = (l: Saved) => { put({ leftOpen: l.leftOpen, rightOpen: l.rightOpen, dock: l.dock }); setWs({ ...usual(), ...l.workspace }); setting("timeline_height", l.height); };
