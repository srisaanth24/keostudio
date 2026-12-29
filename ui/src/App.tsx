import { checkUpdates, UpdateButton } from "./update";
import { ChevronDown, Clapperboard, FolderOpen, Gauge, HardDriveDownload, HardDrive, Images, Keyboard, LayoutPanelLeft, LayoutTemplate, PanelRight, Plus, Settings as Cog, Sparkles, TriangleAlert, Upload, X } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useShallow } from "zustand/react/shallow";
import { Component, memo, useEffect, useRef, useState, type ReactNode } from "react";
import { call, inApp, mac, openLink, pickFiles, pickSave } from "./api";
import { Assistant } from "./Assistant";
import { accept, act, allClips, app, edit, fail, length, now, openSettings, play, poll, project, put, refreshLibrary, refreshSettings, seek, setting, task, toast, useApp, usePlay, useProject, type MenuItem } from "./hooks";
import { Inspector } from "./Inspector";
import { Modals } from "./Modals";
import { Panel } from "./panels/Panel";
import { cutsFrom, Preview, saveFrame, touch } from "./Preview";
import { openRecord, RecordBar } from "./Record";
import { clipMenu, fit, removeSel, splitAt, Timeline } from "./Timeline";
import { addKey, background, detach, dropKeys, duplicate, duplicateMenu, jumpKey, keyFor, keyMenuFor, KEYSETS, layoutMenu, mute, openGraph, raise, separate, separateMenu, shiftKeys, toggleGroup, toggleLink, trimTo } from "./actions";
import { bind, comboOf, find, hint, runShortcut } from "./shortcuts";
import { GraphDock } from "./panels/Graph";
import { openCaptions } from "./panels/Text";
import { paint } from "./accent";
import { Credits, MAKER, RIGHTS } from "./About";
import { dressUp } from "./Look";
import { analyse, bringIn, closeSource, importFiles, importFolder, mediaKeys } from "./modules/media/services";
import { go as mediaGo } from "./modules/media/store";
import { bytes, clock, fps } from "./types";
import { Customise } from "./Customise";
import { Helper } from "./Helper";
import { Monitor, useMonitor } from "./modules/media/components/Monitor";
import { TABS } from "./tabs";
import { addMarker as marker } from "./timeline/Markers";
import { HEAD } from "./Timeline";
import { arrange, setWs, usual, useWs, ws } from "./workspace";
import { Btn, cx, Drag, Empty, Icon, Menu, menu, Pic, Select } from "./ui";

const M = mac ? "⌘" : "Ctrl+", SH = mac ? "⇧" : "Shift+";

// These follow the shared state themselves, so the frame around them does not need to redraw them.
const [LeftPanel, Player, Right, Chat, Lanes, Dock, TopBar] = [memo(Panel), memo(Preview), memo(Inspector), memo(Assistant), memo(Timeline), memo(GraphDock), memo(Top)];
/** A file the app was opened with goes before the last project. */
let given = false;
/** Leave the current project, offering to save first. */
export async function leave(then: () => void) {
  if (await call("record_status").catch(() => null)) return toast("Stop the recording first");
  if (app().st?.ai_busy) return toast("Stop the AI task first");
  // An AI app may have changed the project a moment ago, so ask the engine and not this window.
  const st = await call("state").catch(() => null); if (st) accept(st);
  if (!app().st?.open || !app().st!.dirty) return then();
  put({ modal: { kind: "unsaved", then } });
}
export const openProject = () => leave(async () => { const [f] = await pickFiles("Open project", [{ name: "KEO project", extensions: ["keo", "keoz"] }]); if (f) task("open", { path: f }); });
export const newProject = () => leave(() => put({ modal: { kind: "new" } }));
export const closeProject = () => leave(async () => { if (app().st?.dirty) await call("discard").catch(() => {}); await call("close").catch(fail); accept(await call("state")); put({ sel: [], template: null, full: false }); });
const save = async () => { const v = await act("save"); if (v) toast("Saved", "good"); };
export const saveAs = async () => { const p = project()!; const f = await pickSave("Save project as", `${p.name}.keo`, [{ name: "KEO project", extensions: ["keo"] }]); if (f) act("save_as", { path: f }); };
const archive = async () => { const p = project()!; const f = await pickSave("Export project archive", `${p.name}.keoz`, [{ name: "KEO archive", extensions: ["keoz"] }]); if (f) task("archive", { path: f }); };

const subtitles = async () => { const [f] = await pickFiles("Import subtitles", [{ name: "SubRip", extensions: ["srt"] }]); if (f) act("srt_import", { path: f }); };
const copyProject = () => leave(() => act("duplicate").then((v) => v && toast("You are now editing the copy", "good")));
const fileMenu = (): MenuItem[] => [{ label: "New", key: hint("new"), run: newProject }, { label: "Open…", key: hint("open"), run: openProject }, { label: "Close project", key: hint("close"), run: closeProject }, null, { label: "Save", key: hint("save"), run: save }, { label: "Save as…", key: hint("save_as"), run: saveAs }, { label: "Duplicate project", run: copyProject }, { label: "Version history…", run: () => put({ modal: { kind: "versions" } }) }, null, { label: "Import", items: [{ label: "Media…", key: hint("import"), run: () => importFiles() }, { label: "Folder…", run: () => importFolder() }, { label: "Subtitles…", run: subtitles }] }, { label: "Export", items: [{ label: "Video…", key: hint("export"), run: () => put({ modal: { kind: "export" } }) }, { label: "Frame as a picture…", run: saveFrame }, { label: "Project archive…", run: archive }] }, { label: "Media storage and missing files", run: () => mediaGo("storage") }, null, { label: "Project settings", run: () => openSettings("project") }];
function menus(): Record<string, MenuItem[]> {
  const st = app().st!, sel = app().sel, one = sel[0] && allClips(project()).find((c) => c.id === sel[0]), s = app().settings, range = app().range, p = project()!, guide = s.guides ?? "none";
  return {
    Project: fileMenu(),
    Edit: [{ label: st.undo ? `Undo ${st.undo}` : "Undo", key: hint("undo"), off: !st.undo, run: () => act("undo") }, { label: st.redo ? `Redo ${st.redo}` : "Redo", key: hint("redo"), off: !st.redo, run: () => act("redo") }, null, { label: "Cut", key: hint("cut"), off: !sel.length, run: () => copy().then(() => removeSel()) }, { label: "Copy", key: hint("copy"), off: !sel.length, run: copy }, { label: "Paste at playhead", key: hint("paste"), run: paste }, { label: "Paste look", off: !sel.length, run: () => act("paste_look", { clips: sel }) }, { label: "Delete", key: hint("delete"), off: !sel.length, run: () => removeSel() }, { label: "Delete and close gap", key: hint("delete_gap"), off: !sel.length, run: () => removeSel(true) }, { label: "Duplicate", off: !sel.length, items: duplicateMenu() }, { label: "Select all", key: hint("select_all"), run: () => put({ sel: allClips(p).map((c) => c.id) }) }, null,
      { label: "Clip", off: !one, items: one ? clipMenu(one) : [] }, { label: "Trim", items: [{ label: "Split at playhead", key: hint("split"), run: () => splitAt(sel, now()) }, { label: "Start to playhead", key: hint("trim_start"), run: () => trimTo("start") }, { label: "End to playhead", key: hint("trim_end"), run: () => trimTo("end") }, null, { label: "Close gaps when trimming", on: !!s.ripple_trim, run: () => setting("ripple_trim", !s.ripple_trim) }, { label: "Snapping", key: hint("snap"), on: s.snapping !== false, run: () => setting("snapping", s.snapping === false) }] }, { label: one && one.group ? "Ungroup" : "Group", key: hint(one && one.group ? "ungroup" : "group"), off: !one || (!one.group && sel.length < 2), run: toggleGroup }, { label: "Keyframes", items: [{ label: "Add or remove here", key: hint("key"), off: !one, run: () => addKey() }, { label: "Previous", key: hint("key_prev"), off: !one, run: () => jumpKey(-1) }, { label: "Next", key: hint("key_next"), off: !one, run: () => jumpKey(1) }, null, ...keyMenuFor(now()).map((x) => ({ ...x!, off: !one })), null, { label: "Remove here", key: hint("key_remove"), off: !one, run: () => dropKeys() }, { label: "Remove all of this clip", key: hint("key_clear"), off: !one, run: () => dropKeys(true) }] }, { label: "Range", items: [{ label: "Start here", key: hint("range_start"), run: () => mark(0) }, { label: "End here", key: hint("range_end"), run: () => mark(1) }, { label: "Around the selection", off: !sel.length, run: () => { const c = allClips(p).filter((c) => sel.includes(c.id)); put({ range: [Math.min(...c.map((c) => c.start)), Math.max(...c.map((c) => c.start + c.duration))] }); } }, { label: "Clear", off: !range, run: () => put({ range: null }) }] }, { label: "Add marker", key: hint("marker"), run: marker }],
    Tools: [{ label: "Auto Edit…", run: () => put({ tab: "templates" }) }, { label: "Auto captions…", key: hint("captions"), run: () => openCaptions() }, { label: "Transcript", key: hint("transcript"), run: () => openCaptions("transcript") }, { label: "Audio separation", off: !one, items: separateMenu() }, { label: "Remove background", key: hint("cutout"), off: !one, run: () => background("remove_background") }, { label: "Layers and split screen", run: () => put({ tab: "layers", leftOpen: true }) }, { label: "Analyse media", items: [{ label: "Analyse everything", off: !p.media.length, run: () => analyse(p.media.map((m) => m.id)) }, { label: "Find shots", run: () => mediaGo("scenes") }, { label: "Find people and objects", run: () => mediaGo("objects") }, { label: "Read speech", run: () => mediaGo("speech") }, { label: "Check quality", run: () => mediaGo("quality") }] }, { label: "Selected clip", off: !one, items: [{ label: "Detect scenes", run: () => task("scenes", { clip: sel[0] }) }, { label: "Remove silence…", run: () => put({ modal: { kind: "silence" } }) }, { label: "Match loudness", items: [{ label: "Like the first clip", off: sel.length < 2, run: () => task("loudness", { clips: sel }) }, { label: "For Reels and YouTube (-14 LUFS)", run: () => task("loudness", { clips: sel, target: -14 }) }, { label: "For a podcast (-16 LUFS)", run: () => task("loudness", { clips: sel, target: -16 }) }] }, { label: "Sync a separate recording", off: sel.length < 2, run: () => task("sound_sync", { clips: sel, mute: true }) }, { label: "Auto colour", run: () => task("auto_color", { clips: sel }) }, { label: "Track the main person", run: () => task("track", { clip: sel[0], mode: "auto", frame: now() }) }] }, { label: "Record", items: [{ label: "Voice…", key: hint("record"), run: () => openRecord("voice") }, { label: "Screen…", run: () => openRecord("screen") }] }, null, { label: "Render Queue", run: () => put({ modal: { kind: "queue" } }) }, null, { label: "KEO MCP", run: () => put({ tab: "ai", leftOpen: true }) }, { label: "KEO assistant", key: hint("assistant"), run: () => put({ right: "ai", rightOpen: true }) }, { label: "Extensions", run: () => openSettings("extensions") }],
    View: [{ label: "Customise…", run: () => put({ custom: true }) }, { label: "Layouts", items: layoutMenu() }, { label: "Panels", items: [{ label: "Left panel", on: app().leftOpen, run: () => put({ leftOpen: !app().leftOpen }) }, { label: "Right panel", on: app().rightOpen, run: () => put({ rightOpen: !app().rightOpen }) }, { label: "Graph editor", key: hint("graph"), on: app().dock, run: () => openGraph() }] }, { label: "Full preview", key: hint("full"), on: app().full, run: () => put({ full: !app().full }) }, null, { label: "Zoom", items: [{ label: "Fit timeline", key: hint("fit"), run: fit }, { label: "Zoom in", key: hint("zoom_in"), run: () => put({ zoom: Math.min(24, app().zoom * 1.4) }) }, { label: "Zoom out", key: hint("zoom_out"), run: () => put({ zoom: Math.max(0.01, app().zoom / 1.4) }) }, null, ...[0.8, 0.9, 1, 1.1, 1.25].map((v) => ({ label: `Interface ${Math.round(v * 100)}%`, on: (s.scale ?? 1) === v, run: () => setting("scale", v) }))] }, { label: "Guides", items: [["none", "Off"], ["thirds", "Thirds"], ["grid", "Grid"], ["centre", "Centre"]].map(([k, l]) => ({ label: l, on: guide === k, run: () => setting("guides", k) })) }, { label: "Safe Area", on: !!s.safe_area, run: () => setting("safe_area", !s.safe_area) }, { label: "Motion path", on: s.motion_path !== false, run: () => setting("motion_path", s.motion_path === false) }],
    Help: [{ label: "Ask KEO", key: hint("ask"), run: () => put({ helper: true }) }, { label: "Keyboard shortcuts…", key: hint("keys"), run: () => put({ modal: { kind: "keys" } }) }, { label: "Documentation", run: () => put({ modal: { kind: "help", page: "docs" } }) }, { label: "Tutorials", run: () => put({ modal: { kind: "help", page: "tutorials" } }) }, { label: "Support", run: () => put({ modal: { kind: "help", page: "support" } }) }, null, { label: "App settings", run: () => openSettings() }, { label: "Check for updates…", run: () => checkUpdates() }, { label: "What is new", run: () => put({ modal: { kind: "news" } }) }, { label: "Rights and licences", run: () => put({ modal: { kind: "rights" } }) }, { label: "About KEO Studio", run: () => put({ modal: { kind: "about" } }) }],
  };
}
const copy = () => call("copy", { clips: app().sel }).catch(fail);
const paste = () => act("paste", { start: now() }).then((v) => v?.created && put({ sel: v.created }));
function mark(i: 0 | 1) { const f = now(), r = app().range, end = length(project()); const v: [number, number] = i === 0 ? [f, r && r[1] > f ? r[1] : end] : [r && r[0] < f ? r[0] : 0, f]; if (v[1] > v[0]) put({ range: v }); else toast("Move the playhead first"); }

const step = (d: number) => { touch(); seek(now() + d); }, big = () => Math.round(fps(project()!.settings.fps));
const jump = (d: number) => { const c = cutsFrom(project()), f = now(); step((d > 0 ? c.find((x) => x > f) ?? f : [...c].reverse().find((x) => x < f) ?? 0) - f); };
const nudge = (d: number) => { const c = allClips(project()).filter((c) => app().sel.includes(c.id)); if (c.length) edit(c.length === 1 ? [{ operation: "move_clip", clip_id: c[0].id, start: Math.max(0, c[0].start + d) }] : [{ operation: "move_clips", clip_ids: c.map((c) => c.id), delta: d }], "Nudge", "nudge" + c[0].id); };
const zoomBy = (k: number) => put({ zoom: Math.min(24, Math.max(0.01, app().zoom * k)) }), panel = (n: number) => { const t = arrange(TABS, (t) => t[0], ws().rail)[n]?.[0]; if (t) put(app().tab === t && app().leftOpen ? { leftOpen: false } : { tab: t, leftOpen: true }); };
const askWhere = () => { if (!app().sel.length) return toast("Select a clip first"); const b = document.querySelector(".clip.on")?.getBoundingClientRect(); put({ menu: { x: Math.max(80, Math.min(innerWidth - 260, b?.left ?? innerWidth / 2)), y: Math.max(60, (b?.top ?? innerHeight / 2) - 70), items: duplicateMenu() } }); };
bind({
  play: () => { touch(); play(); }, back: () => step(-1), forward: () => step(1), back_second: () => step(-big()), forward_second: () => step(big()), prev_cut: () => jump(-1), next_cut: () => jump(1), start: () => { touch(); seek(0); }, end: () => { touch(); seek(length(project()) - 1); }, full: () => put({ full: !app().full }),
  split: () => splitAt(app().sel, now()), trim_start: () => trimTo("start"), trim_end: () => trimTo("end"), blade: () => put({ tool: "blade" }), select: () => put({ tool: "select" }), delete: () => removeSel(), delete_gap: () => removeSel(true), nudge_back: () => nudge(-1), nudge_forward: () => nudge(1), snap: () => setting("snapping", app().settings.snapping === false),
  duplicate: () => duplicate(false), overlay: () => duplicate(true), duplicate_ask: askWhere, copy: () => app().sel.length && copy(), cut: () => app().sel.length && copy().then(() => removeSel()), paste, paste_look: () => app().sel.length && act("paste_look", { clips: app().sel }), group: () => { if (!allClips(project()).filter((c) => app().sel.includes(c.id)).every((c) => c.group)) toggleGroup(); }, ungroup: () => { if (allClips(project()).some((c) => app().sel.includes(c.id) && c.group)) toggleGroup(); }, link: toggleLink, raise: () => raise(1), lower: () => raise(-1), select_all: () => put({ sel: allClips(project()).map((c) => c.id) }),
  key: () => addKey(), key_remove: () => dropKeys(), key_clear: () => dropKeys(true), ...Object.fromEntries(Object.keys(KEYSETS).map((k) => ["key_" + k, () => keyFor(k)])), key_prev: () => jumpKey(-1), key_next: () => jumpKey(1), key_left: () => shiftKeys(-1), key_right: () => shiftKeys(1), graph: () => openGraph(),
  detach, separate: () => separate("both"), mute, record: () => openRecord("voice"), captions: () => openCaptions(), transcript: () => openCaptions("transcript"), cutout: () => background("remove_background"), assistant: () => put({ right: "ai", rightOpen: true }),
  marker, range_start: () => mark(0), range_end: () => mark(1), fit, zoom_in: () => zoomBy(1.4), zoom_out: () => zoomBy(1 / 1.4), left_panel: () => put({ leftOpen: !app().leftOpen }), right_panel: () => put({ rightOpen: !app().rightOpen }), ...Object.fromEntries(Array.from({ length: 10 }, (_, i) => [`panel_${i + 1}`, () => panel(i)])),
  new: () => newProject(), open: () => openProject(), save: () => save(), save_as: () => saveAs(), close: () => closeProject(), import: () => importFiles(), export: () => put({ modal: { kind: "export" } }), undo: () => act("undo"), redo: () => act("redo"), ask: () => put({ helper: true }), keys: () => put({ modal: { kind: "keys" } }),
  escape: () => { if (app().overlay) put({ overlay: null }); else if (app().full) put({ full: false }); else if (app().tool === "blade") put({ tool: "select" }); else if (app().keysel) put({ keysel: null }); else put({ sel: [], range: null }); },
});
/** These also work while typing in a field, and the first two without an open project. */
const ANYWHERE = new Set(["new", "open"]), TYPING = new Set(["save", "save_as", "assistant", "export"]);
function keys(e: KeyboardEvent) {
  const t = e.target as HTMLElement, combo = comboOf(e); if (!combo) return;
  const id = find(combo), k = e.key.toLowerCase();
  if (t.closest("input,textarea,select,[contenteditable]") && !(id && TYPING.has(id) && (e.metaKey || e.ctrlKey))) return;
  if (app().modal) return;
  if (!app().st?.open) { if (id && ANYWHERE.has(id)) { e.preventDefault(); runShortcut(id); } return; }
  // A button or slider that has the focus keeps its own keys.
  if (t.closest("button,[role=slider]") && !e.metaKey && !e.ctrlKey && !e.altKey && (k === " " || k === "enter" || (t.closest("[role=slider]") && k.startsWith("arrow")))) return;
  if (mediaKeys(e)) return e.preventDefault();
  if (!id) return;
  e.preventDefault(); runShortcut(id);
}

function Top() {
  const p = useProject()!, st = useApp((s) => s.st)!, status = useApp((s) => s.status), rightOpen = useApp((s) => s.rightOpen), helper = useApp((s) => s.helper), custom = useApp((s) => s.custom), [open, setOpen] = useState<string | null>(null), [gpu, setGpu] = useState(""), soft = /llvmpipe|warp|basic render|software|swiftshader/i.test(gpu);
  useEffect(() => { call("about").then((a) => setGpu(a.gpu)); }, []);
  const show = (n: string, el: HTMLElement) => { const b = el.getBoundingClientRect(); setOpen(n); put({ menu: { x: b.left, y: b.bottom + 3, items: menus()[n] } }); };
  const live = useApp((s) => s.menu); useEffect(() => { if (!live) setOpen(null); }, [live]);
  const jobs = status?.exports.filter((j) => ["rendering", "waiting"].includes(j.state)) ?? [], j = jobs.find((j) => j.state === "rendering"), short = Math.min(p.settings.width, p.settings.height);
  const sizes: [string, string][] = [["720", "720p"], ["1080", "1080p"], ["1440", "1440p"], ["2160", "4K"], ["4320", "8K"]];
  return <header className="top"><button className="logo" title="Home" onClick={closeProject}><img src="./logo.png" alt="" />KEO Studio</button>
    <nav className="menubar">{Object.keys(menus()).map((n) => <button key={n} className={cx(open === n && "on")} aria-haspopup="menu" onPointerDown={(e) => { if (open === n) put({ menu: null }); else show(n, e.currentTarget); }} onPointerEnter={(e) => open && open !== n && show(n, e.currentTarget)} onKeyDown={(e) => ["Enter", " ", "ArrowDown"].includes(e.key) && (e.preventDefault(), show(n, e.currentTarget))}>{n}</button>)}</nav>
    <span className="grow" /><button className="pname" title={`${st.path}\n${st.dirty ? "Changes not saved yet" : "Saved on this computer"}`} onClick={(e) => menu(e, [{ label: "Rename…", run: () => put({ modal: { kind: "rename", title: "Rename project", value: p.name, done: (v: string) => edit([{ operation: "set_project", name: v }], "Rename project") } }) }, { label: "Save", key: M + "S", run: save }, { label: "Save as…", key: SH + M + "S", run: saveAs }, { label: "Duplicate project", run: copyProject }, { label: "Version history…", run: () => put({ modal: { kind: "versions" } }) }])}>{st.dirty ? <HardDriveDownload size={13} /> : <HardDrive size={13} />}<span>{p.name}</span>{st.dirty && <i title="Unsaved changes" />}<ChevronDown size={12} /></button><span className="grow" />
    <span className="gpu" title={`Rendering on ${gpu}`}><i className={cx(soft && "soft")} />{soft ? "Software" : "GPU Accel."}</span>
    <div className="res"><Select label="Project resolution" value={String(short)} options={sizes.some((s) => s[0] === String(short)) ? sizes : [[String(short), short + "p"], ...sizes]} onChange={(v) => { const k = +v / short, e = (x: number) => Math.round((x * k) / 2) * 2; edit([{ operation: "set_project", width: e(p.settings.width), height: e(p.settings.height) }], "Change resolution"); }} /></div>
    <UpdateButton /><button className={cx("askkeo", helper && "on")} data-help="guide" title="Ask where something is and how to use it" onClick={() => put({ helper: !helper })}><Sparkles size={13} /><span>Ask KEO</span>{hint("ask") && <kbd>{hint("ask")}</kbd>}</button><Icon label="Keyboard shortcuts: see them and change them" data-help="keys" onClick={() => put({ modal: { kind: "keys" } })}><Keyboard size={15} /></Icon><button className={cx("add", "cust", custom && "on")} data-help="customise" title="Change the order, size and place of panels and buttons" onClick={() => put({ custom: !custom })}><LayoutPanelLeft size={13} /><span>Customise</span></button><Icon label="Settings" onClick={() => openSettings()}><Cog size={15} /></Icon><Icon label="Right panel" on={rightOpen} onClick={() => put({ rightOpen: !rightOpen })}><PanelRight size={15} /></Icon>
    {jobs.length > 0 && <button className="btn quiet" onClick={() => put({ modal: { kind: "queue" } })}>Exporting {j ? Math.round((j.done / Math.max(1, j.total)) * 100) : 0}%</button>}
    <Btn kind="main" data-help="export" onClick={() => put({ modal: { kind: "export" } })}><Upload size={13} />Export</Btn></header>;
}
function Tasks() {
  const t = useApp((s) => s.status?.tasks)?.filter((t) => t.state === "running" && t.kind !== "ai" && t.kind !== "record") ?? [], q = useApp((s) => s.status?.imports);
  return t.length || q?.open ? <div className="tasks">{!!q?.open && !t.some((t) => t.kind === "import") && <div><span><b>{q.paused ? "Import paused" : "Preparing media"}</b>{q.now?.name ?? `${q.open} left`}</span><progress value={q.total - q.open} max={q.total} /><button className="link" onClick={() => mediaGo("queue")}>Show</button></div>}{t.map((t) => <div key={t.id}><span><b>{t.title}</b>{t.note}</span><progress value={t.progress} max={1} />{t.kind === "analysis" && <button className="link" onClick={() => call("task_pause", { id: t.id, on: !t.paused }).then(poll)}>{t.paused ? "Resume" : "Pause"}</button>}<Icon label={`Cancel ${t.title}`} onClick={() => call("task_cancel", { id: t.id })}><X size={12} /></Icon></div>)}</div> : null;
}
function Toasts() { const t = useApp((s) => s.toasts); return <div className="toasts" role="status" aria-live="polite">{t.map((t) => <div key={t.id} className={t.kind}>{t.kind === "error" && <TriangleAlert size={14} />}<span>{t.text}</span>{t.action && <button onClick={t.action.run}>{t.action.label}</button>}<Icon label="Dismiss" onClick={() => put({ toasts: app().toasts.filter((x) => x.id !== t.id) })}><X size={12} /></Icon></div>)}</div>; }

const STEPS: [string, string, string][] = [["add", "Add your clips", "Press Import, or drop videos, pictures and music on the window."], ["cut", "Cut the best parts", "Move the playhead, split, and delete what you do not need."], ["captions", "Add captions", "KEO Studio listens and writes them. Correct a word in Text, Lines."], ["export", "Export and share", "Pick Reels, Shorts or YouTube, and save the finished video."]];
/** The whole way from clips to a finished video, in four pictures. */
export function How() { return useApp((s) => s.settings.examples === false) ? null : <><h2>How it works</h2><ol className="how">{STEPS.map(([k, t, d], i) => <li key={k}><img src={`./help/how-${k}.webp`} alt="" draggable={false} /><b><i>{i + 1}</i>{t}</b><span>{d}</span></li>)}</ol></>; }
function Home() {
  const [h, set] = useState<any>(null), load = () => call("home").then(set).catch(fail);
  useEffect(() => { load(); }, []);
  const ago = (t: number) => new Date(t).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
  const saved = h?.recover?.filter((r: any, i: number, a: any[]) => a.findIndex((x) => x.project_id === r.project_id) === i) ?? [];
  return <main className="home"><div className="hero"><img src="./logo.png" alt="" /><div><h1>KEO Studio</h1><p>Create beyond the timeline.</p><p className="by">Built by {MAKER}</p></div><span className="grow" /><Btn onClick={openProject}><FolderOpen size={14} />Open</Btn><Btn onClick={() => openSettings()}><Cog size={14} />Settings</Btn><UpdateButton /></div>
    {saved.length > 0 && <div className="rescue">{saved.map((r: any) => <p key={r.id}><TriangleAlert size={14} /><span><b>{r.name}</b> has unsaved work from {new Date(r.at).toLocaleString()}.</span><Btn kind="main" onClick={() => act("recover", { id: r.id })}>Recover</Btn><Btn kind="quiet" onClick={() => put({ modal: { kind: "confirm", title: "Discard recovered work?", text: `The unsaved changes in ${r.name} cannot be brought back afterwards. The saved project file stays.`, yes: "Discard", run: () => call("forget_recovery", { project: r.project_id }).then(load) } })}>Discard</Btn></p>)}</div>}
    <h2>Start</h2><div className="starts"><button onClick={newProject}><img src="./help/select.svg" alt="" /><b>New project</b><span>Pick a size and frame rate, then edit by hand or with AI</span></button><button onClick={() => leave(async () => { await act("new", { name: "Untitled" }); put({ tab: "templates" }); })}><Pic strip="film" args={{ kind: "template", id: "travel-film" }} /><b>Start from a template</b><span>Twenty adaptable styles that build a full timeline</span></button><button onClick={() => task("sample")}><Pic args={{ kind: "scene", id: "sunset" }} /><b>Explore the sample</b><span>A finished 25-second film with titles, grade and music</span></button></div>
    <h2>Recent projects</h2>{h && !h.recents.length ? <Empty title="No projects yet" pic="drop">Projects you make or open appear here.</Empty> : <div className="recents">{h?.recents.map((r: any) => <button key={r.id} disabled={!r.exists} title={r.path} onClick={() => task("open", { path: r.path })} onContextMenu={(e) => menu(e, [{ label: "Open", off: !r.exists, run: () => task("open", { path: r.path }) }, { label: "Remove from this list", run: () => call("forget", { id: r.id }).then(load) }])}><Pic cmd="cover" args={{ id: r.id }} version={String(r.opened)} fallback={<Clapperboard size={22} />} /><b>{r.name}</b><span>{r.exists ? `${r.width}×${r.height} · ${clock(r.seconds)} · ${ago(r.opened)}` : "File not found"}</span></button>)}</div>}<How /><Credits /></main>;
}
class Guard extends Component<{ children: ReactNode; name: string }, { e: string }> { state = { e: "" }; static getDerivedStateFromError(e: Error) { return { e: e.message }; } render() { return this.state.e ? <div className="empty"><strong>{this.props.name} stopped working</strong><p>{this.state.e}</p><p>Your project is safe.</p><Btn onClick={() => this.setState({ e: "" })}>Try again</Btn></div> : this.props.children; } }

export function App() {
  const s = useApp(useShallow((s) => ({ st: s.st, lib: s.lib, ready: s.ready, settings: s.settings, tab: s.tab, leftOpen: s.leftOpen, rightOpen: s.rightOpen, right: s.right, dock: s.dock, menu: s.menu, custom: s.custom, helper: s.helper }))), open = !!s.st?.open, [drop, setDrop] = useState(false), w = useWs(), wide = s.tab === "media", mon = useMonitor();
  const [, tick] = useState(0), lw = wide ? Math.min(w.media, Math.max(300, innerWidth - 780)) : w.left, dockH = s.dock ? (innerHeight <= 760 ? 162 : 184) : 0, th = Math.max(150, Math.min(s.settings.timeline_height ?? 300, innerHeight - 330 - dockH));
  useEffect(() => { const f = () => tick((n) => n + 1); addEventListener("resize", f); return () => removeEventListener("resize", f); }, []);
  useEffect(() => {
    (async () => { for (;;) { try { accept(await call("state")); break; } catch { await new Promise((r) => setTimeout(r, 500)); } } await Promise.all([refreshLibrary(), refreshSettings()]).catch(fail); put({ ready: true }); poll(); if (app().settings.updates !== false) checkUpdates(true); call("translator_auto").then(poll).catch(() => {}); if (app().settings.start_with === "last" && !given && !app().st?.open) { const h = await call("home").catch(() => null), r = h?.recents.find((r: any) => r.exists); if (r && !h.recover?.length && !given && !app().st?.open) task("open", { path: r.path }); } })();
    addEventListener("keydown", keys);
    // A clicked button gives focus back, so Space always means play.
    const rest = () => setTimeout(() => { const a = document.activeElement as HTMLElement | null; if (a?.closest("button,[role=slider]") && !a.matches(":focus-visible") && !a.closest(".modal")) a.blur(); }); addEventListener("pointerup", rest);
    const ask = (e: Event) => put({ modal: { kind: "path", ...(e as CustomEvent).detail } }); addEventListener("keo-ask-path", ask);
    const ctx = (e: Event) => { if (!(e.target as HTMLElement).closest("input,textarea")) e.preventDefault(); }; addEventListener("contextmenu", ctx);
    let off: (() => void)[] = [];
    if (inApp) (async () => { const quit = () => invoke("quit"); off.push(await getCurrentWebview().onDragDropEvent((e) => { if (e.payload.type === "enter") setDrop(true); else if (e.payload.type === "leave") setDrop(false); else if (e.payload.type === "drop") { setDrop(false); const { x, y } = e.payload.position, p = e.payload.paths; getCurrentWindow().scaleFactor().then((k) => { k *= app().settings.scale ?? 1; dropped(p, x / k, y / k); }); } })); off.push(await listen("keo-close", () => leave(async () => { if (app().st?.open && app().st!.dirty) await call("discard").catch(() => {}); if (app().status?.exports.some((j) => ["rendering", "waiting"].includes(j.state))) put({ modal: { kind: "confirm", title: "Stop exporting and quit?", text: "An export is still running. Quitting now stops it.", yes: "Quit", run: quit } }); else quit(); }))); const openFile = async () => { const f = await invoke<string | null>("pending"); if (f) given = true; if (f) leave(() => task("open", { path: f })); }; off.push(await listen("keo-open", openFile)); openFile(); off.push(await listen<string>("keo-menu", (e) => { const o: Record<string, () => void> = { new: newProject, open: openProject, save: () => app().st?.open && save(), about: () => put({ modal: { kind: "about" } }), settings: () => openSettings() }; o[e.payload]?.(); })); })();
    return () => { removeEventListener("keydown", keys); removeEventListener("pointerup", rest); removeEventListener("keo-ask-path", ask); removeEventListener("contextmenu", ctx); off.forEach((f) => f()); };
  }, []);
  useEffect(() => paint(s.settings.accent), [s.settings.accent]);
  useEffect(() => dressUp(s.settings), [s.settings.shade, s.settings.corners, s.settings.app_font, s.settings.clip_colors]);
  // Slower computers only play the preview you point at, and nothing competes with the video while it plays.
  const mode = s.settings.previews ?? "auto", light = useApp((s) => s.status?.level === "light"); useEffect(() => { document.body.dataset.previews = mode === "auto" && light ? "hover" : mode; }, [mode, light]);
  useEffect(() => usePlay.subscribe((p) => document.body.classList.toggle("playing", p.playing)), []);
  useEffect(() => { if (inApp) getCurrentWebview().setZoom(s.settings.scale ?? 1).catch(() => {}); else document.documentElement.style.zoom = String(s.settings.scale ?? 1); }, [s.settings.scale]);
  useEffect(() => { if (inApp) getCurrentWindow().setTitle(s.st?.open ? `${s.st.project.name}${s.st.dirty ? " (edited)" : ""}` : "KEO Studio").catch(() => {}); }, [s.st?.open && s.st.project.name, s.st?.dirty]);
  const resize = (e: React.PointerEvent, move: (x: number, y: number) => void, done?: () => void) => { e.preventDefault(); const m = (q: PointerEvent) => move(q.clientX, q.clientY), u = () => { removeEventListener("pointermove", m); removeEventListener("pointerup", u); done?.(); }; addEventListener("pointermove", m); addEventListener("pointerup", u); };
  if (!s.ready || !s.lib) return <div className="boot"><img src="./logo.png" alt="" /><h1>KEO Studio</h1><p>Built by {MAKER}</p><small>{RIGHTS}</small></div>;
  return <div className={cx("app", !open && "atHome")}>
    {open ? <><TopBar /><div className={cx("desk", w.railRight && "flip")}><nav className={cx("rail", !w.railNames && "bare")} aria-label="Panels">{arrange(TABS, (t) => t[0], w.rail).map(([k, l, I]) => <button key={k} data-help={"tab:" + k} title={w.railNames ? undefined : l} className={cx(s.tab === k && s.leftOpen && "on")} aria-current={s.tab === k} onClick={() => put(s.tab === k && s.leftOpen ? { leftOpen: false } : { tab: k, leftOpen: true })}><I size={17} strokeWidth={1.7} />{w.railNames && l}</button>)}</nav><div className={cx("stack", w.timelineTop && "flip")}><div className="work" style={{ ["--left" as any]: lw + "px", ["--right" as any]: w.right + "px" }}>
      {w.cols.flatMap((k, i) => {
        const before = i < w.cols.indexOf("player"), grip = <i key={"g" + k} className="grip" title="Drag to resize. Double-click for the usual size." onDoubleClick={() => setWs({ [k === "left" ? (wide ? "media" : "left") : "right"]: usual()[k === "left" ? (wide ? "media" : "left") : "right"] })} onPointerDown={(e) => { const x0 = e.clientX, from = k === "left" ? lw : w.right, name = k === "right" ? "right" : wide ? "media" : "left", [lo, hi] = k === "right" ? [260, 520] : wide ? [300, Math.max(420, innerWidth - 700)] : [250, 560]; resize(e, (x) => setWs({ [name]: Math.round(Math.min(hi, Math.max(lo, from + (before ? x - x0 : x0 - x)))) }, false), () => setWs({})); }} />;
        const box = k === "player" ? <Guard key="player" name="The preview"><Player key={s.st!.project.id} /></Guard>
          : k === "left" ? s.leftOpen && <aside key="left" className="left">{mon === "left" && <Monitor at="left" />}<Guard key={s.tab} name="This panel"><LeftPanel /></Guard></aside>
          : s.rightOpen && <aside key="right" className="right">{(s.right === "ai" || s.st!.draft) && <div className="tabs"><button className={cx(s.right === "props" && "on")} onClick={() => put({ right: "props" })}>Properties</button><button className={cx(s.right === "ai" && "on")} onClick={() => put({ right: "ai" })}><Sparkles size={12} />Assistant{s.st!.draft && <i className="dot" />}</button></div>}{mon === "right" && <Monitor at="right" />}<Guard key={s.right} name="This panel">{s.right === "ai" ? <Chat /> : <Right />}</Guard></aside>;
        return !box ? [] : k === "player" ? [box] : before ? [box, grip] : [grip, box];
      })}
    </div><i className="grip flat" onPointerDown={(e) => { const y0 = e.clientY; resize(e, (_, y) => put({ settings: { ...app().settings, timeline_height: Math.min(innerHeight - 330 - dockH, Math.max(150, w.timelineTop ? th + y - y0 : th - y + y0)) } }), () => setting("timeline_height", app().settings.timeline_height)); }} /><Guard name="The timeline"><div className="tlhold" onPointerDownCapture={(e) => { if (app().source && e.button === 0 && (e.target as HTMLElement).closest(".scroll")) closeSource(); }}><Lanes height={th} /></div></Guard>{s.dock && <Guard name="The graph editor"><Dock onAdd={addKey} onJump={jumpKey} /></Guard>}</div>{s.custom && <Customise />}</div>{mon === "float" && <Monitor at="float" />}{s.helper && <Helper />}</> : <Home />}
    <RecordBar /><Tasks /><Toasts />{s.menu && <Menu {...s.menu} close={() => put({ menu: null })} />}<Modals /><Drag />{drop && <div className="dropveil"><Images size={30} />Drop to {open ? "import" : "open a project or start one from these files"}</div>}</div>;
}
async function dropped(paths: string[], x: number, y: number) {
  const k = paths.find((p) => /\.keoz?$/i.test(p));
  if (k) return leave(() => task("open", { path: k }));
  const plug = paths.length === 1 && /\.keoplugin$/i.test(paths[0]); if (plug) return call("plugin_install", { path: paths[0] }).then(refreshLibrary).catch(fail);
  if (!app().st?.open) await act("new", { name: "Untitled" });
  const el = document.elementFromPoint(x, y)?.closest(".tl .scroll"), args: any = {};
  if (el) { const b = el.getBoundingClientRect(); args.start = Math.max(0, Math.round((x - b.left - HEAD + el.scrollLeft) / app().zoom)); }
  const over = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-bin]"); bringIn(paths, { ...args, ...(over ? { bin: over.dataset.bin || null } : {}) });
}
export { bytes, Gauge, openLink, usePlay };
