import { Ellipsis, ArrowDownToLine, ArrowLeftToLine, ArrowRightToLine, ArrowUpToLine, AudioLines, Blend, Boxes, ChevronLeft, ChevronRight, CopyPlus, Copy, Crop, Diamond, Eye, EyeOff, Flag, FlipHorizontal2, FoldHorizontal, Gauge, Group, Layers, Link2, Magnet, Mic, MousePointer2, Move3d, PersonStanding, Redo2, Replace, Rewind, Scissors, Slice, SlidersHorizontal, Snowflake, Spline, SquareDashed, Trash2, Type, Undo2, Volume2, Wand2, type LucideIcon } from "lucide-react";
import { useLayoutEffect, useRef, useState } from "react";
import { addKey, background, canCrop, crop, duplicateMenu, jumpKey, openGraph, raise, separateMenu, toggleGroup, toggleLink, trimTo } from "../actions";
import { act, app, edit, mediaOf, now, project, put, setting, useApp, useClip } from "../hooks";
import { openRecord } from "../Record";
import type { Clip, Media, Track } from "../types";
import { hint } from "../shortcuts";
import { cx, Icon, menu } from "../ui";
import { arrange, useWs } from "../workspace";
import { addMarker } from "./Markers";
import { removeSel, splitAt } from "./edits";

type Ctx = { sel: string[]; c?: Clip; t?: Track; m?: Media; undo: string | null; redo: string | null; tool: string; s: any; dock: boolean; tab: string | null };
export type Tool = { id: string; name: string; key?: string; icon: LucideIcon | ((x: Ctx) => LucideIcon); live?: boolean; group: number; text?: string; run: (e: React.MouseEvent) => unknown; on?: (x: Ctx) => boolean; off?: (x: Ctx) => boolean; label?: (x: Ctx) => string };
const none = (x: Ctx) => !x.sel.length;
const T = (id: string, name: string, icon: LucideIcon, group: number, run: Tool["run"], o: Partial<Tool> = {}): Tool => ({ id, name, icon, group, run, ...o });
/** Buttons above the timeline. Their order and which are shown can be changed on the Customise page. */
export const TOOLS: Tool[] = [
  T("undo", "Undo", Undo2, 0, () => act("undo"), { key: "undo", off: (x) => !x.undo, label: (x) => (x.undo ? `Undo ${x.undo}` : "Nothing to undo") }), T("redo", "Redo", Redo2, 0, () => act("redo"), { key: "redo", off: (x) => !x.redo, label: (x) => (x.redo ? `Redo ${x.redo}` : "Nothing to redo") }),
  T("select", "Select tool", MousePointer2, 1, () => put({ tool: "select" }), { key: "select", on: (x) => x.tool === "select" }), T("blade", "Blade tool", Slice, 1, () => put({ tool: "blade" }), { key: "blade", on: (x) => x.tool === "blade" }),
  T("split", "Split at playhead", Scissors, 2, () => splitAt(app().sel, now()), { key: "split" }), T("trim_start", "Trim the start to the playhead", ArrowRightToLine, 2, () => trimTo("start"), { key: "trim_start" }), T("trim_end", "Trim the end to the playhead", ArrowLeftToLine, 2, () => trimTo("end"), { key: "trim_end" }), T("delete", "Delete", Trash2, 2, () => removeSel(), { key: "delete", off: none }),
  T("duplicate", "Duplicate", Copy, 3, (e) => menu(e, duplicateMenu()), { key: "duplicate", off: none }), T("group", "Group", Group, 3, toggleGroup, { key: "group", on: (x) => !!x.c?.group, off: (x) => !x.c?.group && x.sel.length < 2, label: (x) => (x.c?.group ? "Ungroup" : "Group the selected clips") }), T("link", "Link", Link2, 3, toggleLink, { key: "link", on: (x) => !!x.c?.link, off: (x) => !x.c?.link && x.sel.length < 2, label: (x) => (x.c?.link ? "Unlink picture and sound" : "Link the selected clips") }),
  T("marker", "Add marker", Flag, 4, addMarker, { key: "marker" }), T("key", "Keyframe", Diamond, 4, () => addKey(), { key: "key", off: none, label: () => "Add or remove a keyframe at the playhead" }), T("key_prev", "Previous keyframe", ChevronLeft, 4, () => jumpKey(-1), { key: "key_prev", off: none }), T("key_next", "Next keyframe", ChevronRight, 4, () => jumpKey(1), { key: "key_next", off: none }), T("graph", "Graph", Spline, 4, () => openGraph(), { key: "graph", on: (x) => x.dock, label: () => "Graph editor" }),
  T("layers", "Layers", Layers, 5, () => put(app().tab === "layers" && app().leftOpen ? { leftOpen: false } : { tab: "layers", leftOpen: true }), { on: (x) => x.tab === "layers", label: () => "Layers, split screen and masks" }), T("record", "Record your voice", Mic, 5, () => openRecord("voice"), { key: "record" }),
  T("snap", "Snapping", Magnet, 6, () => setting("snapping", app().settings.snapping === false), { key: "snap", on: (x) => x.s.snapping !== false }), T("linked", "Move linked clips together", Boxes, 6, () => setting("move_linked", app().settings.move_linked === false), { on: (x) => x.s.move_linked !== false, label: (x) => (x.s.move_linked !== false ? "Linked and grouped clips move together. Click to move each alone" : "Each clip moves alone. Click to keep linked clips together") }), T("ripple", "Close gaps when trimming", FoldHorizontal, 6, () => setting("ripple_trim", !app().settings.ripple_trim), { on: (x) => !!x.s.ripple_trim }),
];
const named = (t: Tool, x: Ctx) => { const l = t.label?.(x) ?? t.name; const k = t.key && hint(t.key); return k ? `${l} (${k})` : l; };
function useCtx(): Ctx {
  const f = useClip(), sel = useApp((s) => s.sel), undo = useApp((s) => s.st?.undo ?? null), redo = useApp((s) => s.st?.redo ?? null), tool = useApp((s) => s.tool), s = useApp((s) => s.settings), dock = useApp((s) => s.dock), tab = useApp((s) => (s.leftOpen ? s.tab : null)), p = useApp((s) => s.st?.project ?? null);
  return { sel, c: f?.clip, t: f?.track, m: mediaOf(p, f?.clip), undo, redo, tool, s, dock, tab };
}
export function ToolBar() {
  const x = useCtx(), w = useWs(), l = arrange(TOOLS, (t) => t.id, w.tools);
  return <div className="tools">{l.map((t, i) => { const I = t.icon as LucideIcon; return <span key={t.id} className={cx(i > 0 && l[i - 1].group !== t.group && "gap")}><Icon label={named(t, x)} data-help={"tool:" + t.id} on={t.on?.(x)} disabled={t.off?.(x)} onClick={t.run}><I size={14} /></Icon></span>; })}</div>;
}

const props = (clipTab: string) => () => put({ right: "props", rightOpen: true, clipTab, focus: "clip" });
const flag = (o: object, l: string) => edit(app().sel.map((clip_id) => ({ operation: "set_clip", clip_id, options: o })), l);
const look = (x: Ctx) => x.t?.kind === "video" && !x.c?.camera, pic = (x: Ctx) => x.t?.kind === "video" && x.c?.source.type !== "adjustment", film = (x: Ctx) => x.t?.kind === "video" && x.m?.kind === "video", heard = (x: Ctx) => !!x.m?.has_audio || x.m?.kind === "audio";
type BarTool = Tool & { when: (x: Ctx) => boolean };
const B = (id: string, name: string, icon: LucideIcon, when: BarTool["when"], run: Tool["run"], o: Partial<Tool> = {}): BarTool => ({ id, name, icon, group: 0, run, when, ...o });
const always = () => true;
/** One button for each thing that can be done to the selected clip. Only what fits the kind of clip is shown. */
export const BAR: BarTool[] = [
  B("split", "Split", Scissors, always, () => splitAt(app().sel, now())), B("text", "Edit text", Type, (x) => x.c?.source.type === "text", props("text")),
  B("up", "Up", ArrowUpToLine, always, () => raise(1), { label: () => "Move to the track above" }), B("down", "Down", ArrowDownToLine, always, () => raise(-1), { label: () => "Move to the track below" }), B("duplicate", "Duplicate", CopyPlus, always, (e) => menu(e, duplicateMenu()), { label: () => "Copy after the clip, or above it as an overlay" }),
  B("speed", "Speed", Gauge, (x) => film(x) || heard(x), props("speed")), B("volume", "Volume", Volume2, heard, props("audio")), B("animate", "Animate", Move3d, pic, () => put({ tab: "motion", motionTab: "animations", leftOpen: true })), B("keyframes", "Keyframes", Diamond, always, () => put({ tab: "keyframes", leftOpen: true })),
  B("effects", "Effects", Wand2, look, () => put({ tab: "effects", leftOpen: true })), B("filters", "Filters", Blend, look, () => put({ tab: "filters", leftOpen: true })), B("adjust", "Adjust", SlidersHorizontal, look, props("colour")), B("mask", "Mask", SquareDashed, pic, () => put({ tab: "layers", leftOpen: true })),
  B("crop", "Crop", Crop, (x) => x.t?.kind === "video" && canCrop(x.c), crop), B("cutout", "Cut out", PersonStanding, (x) => x.t?.kind === "video" && !!x.m && x.m.kind !== "audio", () => background("remove_background"), { label: () => "Remove the background behind a person" }), B("freeze", "Freeze", Snowflake, film, () => act("freeze", { clip: app().sel[0], frame: now(), seconds: 2 }), { label: () => "Hold this frame for two seconds" }),
  B("reverse", "Reverse", Rewind, film, () => { const c = one(); if (c) flag({ reverse: !c.reverse }, "Reverse"); }, { on: (x) => !!x.c?.reverse }), B("flip", "Flip", FlipHorizontal2, pic, () => { const c = one(); if (c) flag({ flip_h: !c.transform.flip_h }, "Flip"); }, { on: (x) => !!x.c?.transform.flip_h }), B("detach", "Audio separation", AudioLines, heard, (e) => menu(e, separateMenu()), { label: () => "Sound off the video, voice only, background only, or both on two tracks" }),
  B("replace", "Replace", Replace, (x) => !!x.m, () => put({ modal: { kind: "swap" } }), { label: () => "Use another file in this place" }), B("show", "Hide", EyeOff, always, () => { const c = one(); if (c) flag({ enabled: !c.enabled }, c.enabled ? "Hide clip" : "Show clip"); }, { on: (x) => x.c?.enabled === false, icon: Eye, label: (x) => (x.c?.enabled === false ? "Show this clip" : "Hide this clip") }), B("delete", "Delete", Trash2, always, () => removeSel()),
];
const one = () => { const p = project(), id = app().sel[0]; return p?.sequences.flatMap((s) => s.tracks.flatMap((t) => t.clips)).find((c) => c.id === id); };
export function ClipBar() {
  const x = useCtx(), w = useWs(), row = useRef<HTMLDivElement>(null), [fit, setFit] = useState(99);
  const c = x.c, l = c ? arrange(BAR, (t) => t.id, w.bar).filter((t) => t.when(x)) : [], lock = !!x.t?.locked, key = l.map((t) => t.id).join();
  // Buttons that do not fit wait under More, so nothing is cut off.
  useLayoutEffect(() => {
    const e = row.current; if (!e) return;
    const look = () => { const end = e.clientWidth, b = [...e.children] as HTMLElement[]; setFit(b.filter((k) => k.offsetLeft + k.offsetWidth <= end + 1).length); };
    look(); const o = new ResizeObserver(look); o.observe(e); return () => o.disconnect();
  }, [key, w.showBar, !!c]);
  if (!w.showBar) return null;
  const name = (t: BarTool) => t.label?.(x) ?? t.name, rest = (e: React.MouseEvent) => menu(e, l.slice(fit).map((t) => (t.id === "duplicate" ? { label: t.name, items: duplicateMenu() } : t.id === "detach" ? { label: t.name, items: separateMenu() } : { label: t.name, on: t.on?.(x), run: () => void t.run(e) })));
  return <div className="cbar">{c ? <><b title={c.name}>{x.sel.length > 1 ? `${x.sel.length} clips` : c.source.type === "text" ? c.source.text.content.replace(/\n/g, " ") : c.name}</b><div ref={row}>{l.map((t, i) => { const I = t.icon as LucideIcon; return <button key={t.id} data-help={"bar:" + t.id} className={cx(t.on?.(x) && "on", i >= fit && "away")} tabIndex={i >= fit ? -1 : undefined} aria-hidden={i >= fit || undefined} title={name(t)} aria-pressed={t.on?.(x)} disabled={lock} onClick={t.run}><I size={13} />{t.name}</button>; })}</div>{fit < l.length && <button className="rest" title="Everything else this clip can do" disabled={lock} onClick={rest}><Ellipsis size={13} />More</button>}{lock && <em>This track is locked</em>}</> : <em>Select a clip to see what can be done with it</em>}</div>;
}
