import { checkUpdates, UpdateButton } from "./update";
import { ChevronDown, CircleHelp, Clapperboard, FolderOpen, Gauge, HardDriveDownload, HardDrive, Images, LayoutPanelLeft, LayoutTemplate, PanelRight, Plus, Settings as Cog, Sparkles, TriangleAlert, Upload, X } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useShallow } from "zustand/react/shallow";
import { Component, memo, useEffect, useRef, useState, type ReactNode } from "react";
import { call, inApp, mac, openLink, pickFiles, pickSave } from "./api";
import { Assistant } from "./Assistant";
import { act, allClips, app, edit, fail, length, now, openSettings, play, poll, project, put, refreshLibrary, refreshSettings, seek, setting, task, toast, useApp, usePlay, useProject, type MenuItem } from "./hooks";
import { Inspector } from "./Inspector";
import { Modals } from "./Modals";
import { Panel } from "./panels/Panel";
import { cutsFrom, Preview, saveFrame, touch } from "./Preview";
import { openRecord, RecordBar } from "./Record";
import { clipMenu, fit, removeSel, splitAt, Timeline } from "./Timeline";
import { addKey, duplicate, duplicateMenu, jumpKey, layoutMenu, openGraph, toggleGroup, trimTo } from "./actions";
import { GraphDock } from "./panels/Graph";
import { openCaptions } from "./panels/Text";
import { paint } from "./accent";
import { analyse, bringIn, closeSource, importFiles, importFolder, mediaKeys } from "./modules/media/services";
import { go as mediaGo } from "./modules/media/store";
import { bytes, clock, fps } from "./types";
import { Customise } from "./Customise";
import { Helper } from "./Helper";
import { Monitor, useMonitor } from "./modules/media/components/Monitor";
import { TABS } from "./tabs";
import { addMarker as marker } from "./timeline/Markers";
import { HEAD } from "./Timeline";
import { arrange, setWs, usual, useWs } from "./workspace";
import { Btn, cx, Drag, Empty, Icon, Menu, menu, Pic, Select } from "./ui";

const M = mac ? "⌘" : "Ctrl+", SH = mac ? "⇧" : "Shift+";

// These follow the shared state themselves, so the frame around them does not need to redraw them.
const [LeftPanel, Player, Right, Chat, Lanes, Dock, TopBar] = [memo(Panel), memo(Preview), memo(Inspector), memo(Assistant), memo(Timeline), memo(GraphDock), memo(Top)];
/** Leave the current project, offering to save first. */
export async function leave(then: () => void) {
  if (await call("record_status").catch(() => null)) return toast("Stop the recording first");
  if (app().st?.ai_busy) return toast("Stop the AI task first");
  // An AI app may have changed the project a moment ago, so ask the engine and not this window.
  const st = await call("state").catch(() => null); if (st) put({ st });
  if (!app().st?.open || !app().st!.dirty) return then();
  put({ modal: { kind: "unsaved", then } });
}
export const openProject = () => leave(async () => { const [f] = await pickFiles("Open project", [{ name: "KEO project", extensions: ["keo", "keoz"] }]); if (f) task("open", { path: f }); });
export const newProject = () => leave(() => put({ modal: { kind: "new" } }));
export const closeProject = () => leave(async () => { if (app().st?.dirty) await call("discard").catch(() => {}); await call("close").catch(fail); put({ st: await call("state"), sel: [], template: null, full: false }); });
const save = async () => { const v = await act("save"); if (v) toast("Saved", "good"); };
export const saveAs = async () => { const p = project()!; const f = await pickSave("Save project as", `${p.name}.keo`, [{ name: "KEO project", extensions: ["keo"] }]); if (f) act("save_as", { path: f }); };
const archive = async () => { const p = project()!; const f = await pickSave("Export project archive", `${p.name}.keoz`, [{ name: "KEO archive", extensions: ["keoz"] }]); if (f) task("archive", { path: f }); };

const subtitles = async () => { const [f] = await pickFiles("Import subtitles", [{ name: "SubRip", extensions: ["srt"] }]); if (f) act("srt_import", { path: f }); };
const copyProject = () => leave(() => act("duplicate").then((v) => v && toast("You are now editing the copy", "good")));
const fileMenu = (): MenuItem[] => [{ label: "New", key: M + "N", run: newProject }, { label: "Open…", key: M + "O", run: openProject }, { label: "Close project", key: M + "W", run: closeProject }, null, { label: "Save", key: M + "S", run: save }, { label: "Save as…", key: SH + M + "S", run: saveAs }, { label: "Duplicate project", run: copyProject }, { label: "Version history…", run: () => put({ modal: { kind: "versions" } }) }, null, { label: "Import", items: [{ label: "Media…", key: M + "I", run: () => importFiles() }, { label: "Folder…", run: () => importFolder() }, { label: "Subtitles…", run: subtitles }] }, { label: "Export", items: [{ label: "Video…", key: M + "E", run: () => put({ modal: { kind: "export" } }) }, { label: "Frame as a picture…", run: saveFrame }, { label: "Project archive…", run: archive }] }, { label: "Media storage and missing files", run: () => mediaGo("storage") }, null, { label: "Project settings", run: () => openSettings("project") }];
function menus(): Record<string, MenuItem[]> {
  const st = app().st!, sel = app().sel, one = sel[0] && allClips(project()).find((c) => c.id === sel[0]), s = app().settings, range = app().range, p = project()!, guide = s.guides ?? "none";
  return {
    Project: fileMenu(),
    Edit: [{ label: st.undo ? `Undo ${st.undo}` : "Undo", key: M + "Z", off: !st.undo, run: () => act("undo") }, { label: st.redo ? `Redo ${st.redo}` : "Redo", key: SH + M + "Z", off: !st.redo, run: () => act("redo") }, null, { label: "Cut", key: M + "X", off: !sel.length, run: () => copy().then(() => removeSel()) }, { label: "Copy", key: M + "C", off: !sel.length, run: copy }, { label: "Paste at playhead", key: M + "V", run: paste }, { label: "Paste look", off: !sel.length, run: () => act("paste_look", { clips: sel }) }, { label: "Delete", key: "⌫", off: !sel.length, run: () => removeSel() }, { label: "Delete and close gap", key: SH + "⌫", off: !sel.length, run: () => removeSel(true) }, { label: "Duplicate", off: !sel.length, items: duplicateMenu() }, { label: "Select all", key: M + "A", run: () => put({ sel: allClips(p).map((c) => c.id) }) }, null,
      { label: "Clip", off: !one, items: one ? clipMenu(one) : [] }, { label: "Trim", items: [{ label: "Split at playhead", key: "S", run: () => splitAt(sel, now()) }, { label: "Start to playhead", key: "Q", run: () => trimTo("start") }, { label: "End to playhead", key: "W", run: () => trimTo("end") }, null, { label: "Close gaps when trimming", on: !!s.ripple_trim, run: () => setting("ripple_trim", !s.ripple_trim) }, { label: "Snapping", key: "N", on: s.snapping !== false, run: () => setting("snapping", s.snapping === false) }] }, { label: one && one.group ? "Ungroup" : "Group", key: (one && one.group ? SH : "") + M + "G", off: !one || (!one.group && sel.length < 2), run: toggleGroup }, { label: "Keyframes", items: [{ label: "Add or remove here", key: "K", off: !one, run: addKey }, { label: "Previous", key: "J", off: !one, run: () => jumpKey(-1) }, { label: "Next", key: "L", off: !one, run: () => jumpKey(1) }] }, { label: "Range", items: [{ label: "Start here", key: "I", run: () => mark(0) }, { label: "End here", key: "O", run: () => mark(1) }, { label: "Around the selection", off: !sel.length, run: () => { const c = allClips(p).filter((c) => sel.includes(c.id)); put({ range: [Math.min(...c.map((c) => c.start)), Math.max(...c.map((c) => c.start + c.duration))] }); } }, { label: "Clear", off: !range, run: () => put({ range: null }) }] }, { label: "Add marker", key: "M", run: marker }],
    Tools: [{ label: "Auto Edit…", run: () => put({ tab: "templates" }) }, { label: "Auto captions…", run: () => openCaptions() }, { label: "Layers and split screen", run: () => put({ tab: "layers", leftOpen: true }) }, { label: "Analyse media", items: [{ label: "Analyse everything", off: !p.media.length, run: () => analyse(p.media.map((m) => m.id)) }, { label: "Find shots", run: () => mediaGo("scenes") }, { label: "Find people and objects", run: () => mediaGo("objects") }, { label: "Read speech", run: () => mediaGo("speech") }, { label: "Check quality", run: () => mediaGo("quality") }] }, { label: "Selected clip", off: !one, items: [{ label: "Detect scenes", run: () => task("scenes", { clip: sel[0] }) }, { label: "Remove silence…", run: () => put({ modal: { kind: "silence" } }) }, { label: "Auto colour", run: () => task("auto_color", { clips: sel }) }, { label: "Track the main person", run: () => task("track", { clip: sel[0], mode: "auto", frame: now() }) }] }, { label: "Record", items: [{ label: "Voice…", key: "R", run: () => openRecord("voice") }, { label: "Screen…", run: () => openRecord("screen") }] }, null, { label: "Render Queue", run: () => put({ modal: { kind: "queue" } }) }, null, { label: "KEO MCP", run: () => put({ tab: "ai", leftOpen: true }) }, { label: "KEO assistant", key: M + "K", run: () => put({ right: "ai", rightOpen: true }) }, { label: "Extensions", run: () => openSettings("extensions") }],
    View: [{ label: "Customise…", run: () => put({ custom: true }) }, { label: "Layouts", items: layoutMenu() }, { label: "Panels", items: [{ label: "Left panel", on: app().leftOpen, run: () => put({ leftOpen: !app().leftOpen }) }, { label: "Right panel", on: app().rightOpen, run: () => put({ rightOpen: !app().rightOpen }) }, { label: "Graph editor", key: "G", on: app().dock, run: () => openGraph() }] }, { label: "Full preview", key: "F", on: app().full, run: () => put({ full: !app().full }) }, null, { label: "Zoom", items: [{ label: "Fit timeline", key: SH + "Z", run: fit }, { label: "Zoom in", key: "+", run: () => put({ zoom: Math.min(24, app().zoom * 1.4) }) }, { label: "Zoom out", key: "-", run: () => put({ zoom: Math.max(0.01, app().zoom / 1.4) }) }, null, ...[0.8, 0.9, 1, 1.1, 1.25].map((v) => ({ label: `Interface ${Math.round(v * 100)}%`, on: (s.scale ?? 1) === v, run: () => setting("scale", v) }))] }, { label: "Guides", items: [["none", "Off"], ["thirds", "Thirds"], ["grid", "Grid"], ["centre", "Centre"]].map(([k, l]) => ({ label: l, on: guide === k, run: () => setting("guides", k) })) }, { label: "Safe Area", on: !!s.safe_area, run: () => setting("safe_area", !s.safe_area) }, { label: "Motion path", on: s.motion_path !== false, run: () => setting("motion_path", s.motion_path === false) }],
    Help: [{ label: "Guide", run: () => put({ helper: true }) }, { label: "Shortcuts", key: "?", run: () => put({ modal: { kind: "keys" } }) }, { label: "Documentation", run: () => put({ modal: { kind: "help", page: "docs" } }) }, { label: "Tutorials", run: () => put({ modal: { kind: "help", page: "tutorials" } }) }, { label: "Support", run: () => put({ modal: { kind: "help", page: "support" } }) }, null, { label: "App settings", run: () => openSettings() }, { label: "Check for updates…", run: () => checkUpdates() }, { label: "About KEO Studio", run: () => put({ modal: { kind: "about" } }) }],
  };
}
const copy = () => call("copy", { clips: app().sel }).catch(fail);
const paste = () => act("paste", { start: now() }).then((v) => v?.created && put({ sel: v.created }));
function mark(i: 0 | 1) { const f = now(), r = app().range, end = length(project()); const v: [number, number] = i === 0 ? [f, r && r[1] > f ? r[1] : end] : [r && r[0] < f ? r[0] : 0, f]; if (v[1] > v[0]) put({ range: v }); else toast("Move the playhead first"); }

function keys(e: KeyboardEvent) {
  const t = e.target as HTMLElement, m = mac ? e.metaKey : e.ctrlKey, k = e.key.toLowerCase();
  if (t.closest("input,textarea,select,[contenteditable]") && !(m && ["s", "k", "e"].includes(k))) return;
  if (app().modal) return;
  const go = (f: () => void) => { e.preventDefault(); f(); };
  if (m && k === "n") return go(newProject); if (m && k === "o") return go(openProject);
  if (!app().st?.open) return;
  if (!(t.closest("button,[role=slider]") && (k === " " || k === "enter")) && mediaKeys(e)) return e.preventDefault();
  if (m) { const s = e.shiftKey; const o: Record<string, () => void> = { s: () => (s ? saveAs() : save()), z: () => act(s ? "redo" : "undo"), y: () => act("redo"), c: () => app().sel.length && copy(), x: () => app().sel.length && copy().then(() => removeSel()), v: paste, d: () => app().sel.length && duplicate(s), g: () => { const l = allClips(project()).filter((c) => app().sel.includes(c.id)); if (l.length && s === l.every((c) => !!c.group)) toggleGroup(); }, a: () => put({ sel: allClips(project()).map((c) => c.id) }), i: () => importFiles(), e: () => put({ modal: { kind: "export" } }), k: () => put({ right: "ai", rightOpen: true }), w: closeProject }; if (o[k]) go(o[k]); return; }
  if (e.altKey) return;
  const step = (d: number) => { touch(); seek(now() + d); }, big = Math.round(fps(project()!.settings.fps)), jump = (d: number) => { const c = cutsFrom(project()), f = now(); step((d > 0 ? c.find((x) => x > f) ?? f : [...c].reverse().find((x) => x < f) ?? 0) - f); };
  const nudge = (d: number) => { const c = allClips(project()).filter((c) => app().sel.includes(c.id)); if (c.length) edit(c.length === 1 ? [{ operation: "move_clip", clip_id: c[0].id, start: Math.max(0, c[0].start + d) }] : [{ operation: "move_clips", clip_ids: c.map((c) => c.id), delta: d }], "Nudge", "nudge" + c[0].id); };
  const o: Record<string, () => void> = { " ": () => { touch(); play(); }, arrowleft: () => step(e.shiftKey ? -big : -1), arrowright: () => step(e.shiftKey ? big : 1), arrowup: () => jump(-1), arrowdown: () => jump(1), home: () => { touch(); seek(0); }, end: () => { touch(); seek(length(project()) - 1); }, s: () => splitAt(app().sel, now()), r: () => openRecord("voice"), q: () => trimTo("start"), w: () => trimTo("end"), k: addKey, j: () => jumpKey(-1), l: () => jumpKey(1), g: () => openGraph(), b: () => put({ tool: "blade" }), v: () => put({ tool: "select" }), m: marker, n: () => setting("snapping", app().settings.snapping === false), i: () => mark(0), o: () => mark(1), f: () => put({ full: !app().full }), z: () => e.shiftKey && fit(), "+": () => put({ zoom: Math.min(24, app().zoom * 1.4) }), "=": () => put({ zoom: Math.min(24, app().zoom * 1.4) }), "-": () => put({ zoom: Math.max(0.01, app().zoom / 1.4) }), delete: () => removeSel(e.shiftKey), backspace: () => removeSel(e.shiftKey), ",": () => nudge(-1), ".": () => nudge(1), "?": () => put({ modal: { kind: "keys" } }), escape: () => { if (app().overlay) put({ overlay: null }); else if (app().full) put({ full: false }); else if (app().tool === "blade") put({ tool: "select" }); else if (app().keysel) put({ keysel: null }); else put({ sel: [], range: null }); } };
  if (t.closest("button,[role=slider]") && (k === " " || k === "enter" || (t.closest("[role=slider]") && k.startsWith("arrow")))) return;
  if (o[k]) go(o[k]);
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
    <UpdateButton /><Icon label="Guide: what is what, and how to use it" data-help="guide" on={helper} onClick={() => put({ helper: !helper })}><CircleHelp size={15} /></Icon><button className={cx("add", "cust", custom && "on")} data-help="customise" title="Change the order, size and place of panels and buttons" onClick={() => put({ custom: !custom })}><LayoutPanelLeft size={13} /><span>Customise</span></button><Icon label="Settings" onClick={() => openSettings()}><Cog size={15} /></Icon><Icon label="Right panel" on={rightOpen} onClick={() => put({ rightOpen: !rightOpen })}><PanelRight size={15} /></Icon>
    {jobs.length > 0 && <button className="btn quiet" onClick={() => put({ modal: { kind: "queue" } })}>Exporting {j ? Math.round((j.done / Math.max(1, j.total)) * 100) : 0}%</button>}
    <Btn kind="main" data-help="export" onClick={() => put({ modal: { kind: "export" } })}><Upload size={13} />Export</Btn></header>;
}
function Tasks() {
  const t = useApp((s) => s.status?.tasks)?.filter((t) => t.state === "running" && t.kind !== "ai" && t.kind !== "record") ?? [], q = useApp((s) => s.status?.imports);
  return t.length || q?.open ? <div className="tasks">{!!q?.open && !t.some((t) => t.kind === "import") && <div><span><b>{q.paused ? "Import paused" : "Preparing media"}</b>{q.now?.name ?? `${q.open} left`}</span><progress value={q.total - q.open} max={q.total} /><button className="link" onClick={() => mediaGo("queue")}>Show</button></div>}{t.map((t) => <div key={t.id}><span><b>{t.title}</b>{t.note}</span><progress value={t.progress} max={1} />{t.kind === "analysis" && <button className="link" onClick={() => call("task_pause", { id: t.id, on: !t.paused }).then(poll)}>{t.paused ? "Resume" : "Pause"}</button>}<Icon label={`Cancel ${t.title}`} onClick={() => call("task_cancel", { id: t.id })}><X size={12} /></Icon></div>)}</div> : null;
}
function Toasts() { const t = useApp((s) => s.toasts); return <div className="toasts" role="status" aria-live="polite">{t.map((t) => <div key={t.id} className={t.kind}>{t.kind === "error" && <TriangleAlert size={14} />}<span>{t.text}</span>{t.action && <button onClick={t.action.run}>{t.action.label}</button>}<Icon label="Dismiss" onClick={() => put({ toasts: app().toasts.filter((x) => x.id !== t.id) })}><X size={12} /></Icon></div>)}</div>; }

function Home() {
  const [h, set] = useState<any>(null), load = () => call("home").then(set).catch(fail);
  useEffect(() => { load(); }, []);
  const ago = (t: number) => new Date(t).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
  const saved = h?.recover?.filter((r: any, i: number, a: any[]) => a.findIndex((x) => x.project_id === r.project_id) === i) ?? [];
  return <main className="home"><div className="hero"><img src="./logo.png" alt="" /><div><h1>KEO Studio</h1><p>Create beyond the timeline.</p></div><span className="grow" /><Btn onClick={openProject}><FolderOpen size={14} />Open</Btn><Btn kind="main" onClick={newProject}><Plus size={14} />New project</Btn><Btn onClick={() => openSettings()}><Cog size={14} />Settings</Btn><UpdateButton /></div>
    {saved.length > 0 && <div className="rescue">{saved.map((r: any) => <p key={r.id}><TriangleAlert size={14} /><span><b>{r.name}</b> has unsaved work from {new Date(r.at).toLocaleString()}.</span><Btn kind="main" onClick={() => act("recover", { id: r.id })}>Recover</Btn><Btn kind="quiet" onClick={() => put({ modal: { kind: "confirm", title: "Discard recovered work?", text: `The unsaved changes in ${r.name} cannot be brought back afterwards. The saved project file stays.`, yes: "Discard", run: () => call("forget_recovery", { project: r.project_id }).then(load) } })}>Discard</Btn></p>)}</div>}
    <h2>Start</h2><div className="starts"><button onClick={newProject}><Plus size={20} /><b>Blank project</b><span>Pick a size and frame rate, then edit by hand or with AI</span></button><button onClick={() => leave(async () => { await act("new", { name: "Untitled" }); put({ tab: "templates" }); })}><LayoutTemplate size={20} /><b>Start from a template</b><span>Twenty adaptable styles that build a full timeline</span></button><button onClick={() => task("sample")}><Clapperboard size={20} /><b>Explore the sample</b><span>A finished 25-second film with titles, grade and music</span></button></div>
    <h2>Recent projects</h2>{h && !h.recents.length ? <Empty title="No projects yet">Projects you make or open appear here.</Empty> : <div className="recents">{h?.recents.map((r: any) => <button key={r.id} disabled={!r.exists} title={r.path} onClick={() => task("open", { path: r.path })} onContextMenu={(e) => menu(e, [{ label: "Open", off: !r.exists, run: () => task("open", { path: r.path }) }, { label: "Remove from this list", run: () => call("forget", { id: r.id }).then(load) }])}><Pic cmd="cover" args={{ id: r.id }} version={String(r.opened)} fallback={<Clapperboard size={22} />} /><b>{r.name}</b><span>{r.exists ? `${r.width}×${r.height} · ${clock(r.seconds)} · ${ago(r.opened)}` : "File not found"}</span></button>)}</div>}</main>;
}
class Guard extends Component<{ children: ReactNode; name: string }, { e: string }> { state = { e: "" }; static getDerivedStateFromError(e: Error) { return { e: e.message }; } render() { return this.state.e ? <div className="empty"><strong>{this.props.name} stopped working</strong><p>{this.state.e}</p><p>Your project is safe.</p><Btn onClick={() => this.setState({ e: "" })}>Try again</Btn></div> : this.props.children; } }

export function App() {
  const s = useApp(useShallow((s) => ({ st: s.st, lib: s.lib, ready: s.ready, settings: s.settings, tab: s.tab, leftOpen: s.leftOpen, rightOpen: s.rightOpen, right: s.right, dock: s.dock, menu: s.menu, custom: s.custom, helper: s.helper }))), open = !!s.st?.open, [drop, setDrop] = useState(false), w = useWs(), wide = s.tab === "media", mon = useMonitor();
  const [, tick] = useState(0), lw = wide ? Math.min(w.media, Math.max(300, innerWidth - 780)) : w.left, dockH = s.dock ? (innerHeight <= 760 ? 162 : 184) : 0, th = Math.max(150, Math.min(s.settings.timeline_height ?? 300, innerHeight - 330 - dockH));
  useEffect(() => { const f = () => tick((n) => n + 1); addEventListener("resize", f); return () => removeEventListener("resize", f); }, []);
  useEffect(() => {
    (async () => { for (;;) { try { put({ st: await call("state") }); break; } catch { await new Promise((r) => setTimeout(r, 500)); } } await Promise.all([refreshLibrary(), refreshSettings()]).catch(fail); put({ ready: true }); poll(); if (app().settings.updates !== false) checkUpdates(true); })();
    addEventListener("keydown", keys);
    // A clicked button gives focus back, so Space always means play.
    const rest = () => setTimeout(() => { const a = document.activeElement as HTMLElement | null; if (a?.closest("button,[role=slider]") && !a.matches(":focus-visible") && !a.closest(".modal")) a.blur(); }); addEventListener("pointerup", rest);
    const ask = (e: Event) => put({ modal: { kind: "path", ...(e as CustomEvent).detail } }); addEventListener("keo-ask-path", ask);
    const ctx = (e: Event) => { if (!(e.target as HTMLElement).closest("input,textarea")) e.preventDefault(); }; addEventListener("contextmenu", ctx);
    let off: (() => void)[] = [];
    if (inApp) (async () => { const quit = () => invoke("quit"); off.push(await getCurrentWebview().onDragDropEvent((e) => { if (e.payload.type === "enter") setDrop(true); else if (e.payload.type === "leave") setDrop(false); else if (e.payload.type === "drop") { setDrop(false); const { x, y } = e.payload.position, p = e.payload.paths; getCurrentWindow().scaleFactor().then((k) => { k *= app().settings.scale ?? 1; dropped(p, x / k, y / k); }); } })); off.push(await listen("keo-close", () => leave(async () => { if (app().st?.open && app().st!.dirty) await call("discard").catch(() => {}); if (app().status?.exports.some((j) => ["rendering", "waiting"].includes(j.state))) put({ modal: { kind: "confirm", title: "Stop exporting and quit?", text: "An export is still running. Quitting now stops it.", yes: "Quit", run: quit } }); else quit(); }))); const openFile = async () => { const f = await invoke<string | null>("pending"); if (f) leave(() => task("open", { path: f })); }; off.push(await listen("keo-open", openFile)); openFile(); off.push(await listen<string>("keo-menu", (e) => { const o: Record<string, () => void> = { new: newProject, open: openProject, save: () => app().st?.open && save(), about: () => put({ modal: { kind: "about" } }), settings: () => openSettings() }; o[e.payload]?.(); })); })();
    return () => { removeEventListener("keydown", keys); removeEventListener("pointerup", rest); removeEventListener("keo-ask-path", ask); removeEventListener("contextmenu", ctx); off.forEach((f) => f()); };
  }, []);
  useEffect(() => paint(s.settings.accent), [s.settings.accent]);
  // Slower computers only play the preview you point at, and nothing competes with the video while it plays.
  const mode = s.settings.previews ?? "auto", light = useApp((s) => s.status?.level === "light"); useEffect(() => { document.body.dataset.previews = mode === "auto" && light ? "hover" : mode; }, [mode, light]);
  useEffect(() => usePlay.subscribe((p) => document.body.classList.toggle("playing", p.playing)), []);
  useEffect(() => { if (inApp) getCurrentWebview().setZoom(s.settings.scale ?? 1).catch(() => {}); else document.documentElement.style.zoom = String(s.settings.scale ?? 1); }, [s.settings.scale]);
  useEffect(() => { if (inApp) getCurrentWindow().setTitle(s.st?.open ? `${s.st.project.name}${s.st.dirty ? " (edited)" : ""}` : "KEO Studio").catch(() => {}); }, [s.st?.open && s.st.project.name, s.st?.dirty]);
  const resize = (e: React.PointerEvent, move: (x: number, y: number) => void, done?: () => void) => { e.preventDefault(); const m = (q: PointerEvent) => move(q.clientX, q.clientY), u = () => { removeEventListener("pointermove", m); removeEventListener("pointerup", u); done?.(); }; addEventListener("pointermove", m); addEventListener("pointerup", u); };
  if (!s.ready || !s.lib) return <div className="boot"><img src="./logo.png" alt="" /><p>Starting the engine</p></div>;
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
