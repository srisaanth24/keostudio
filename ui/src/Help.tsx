import { useEffect, useState } from "react";
import { openGraph } from "./actions";
import { call } from "./api";
import { app, fail, put, toast, useApp } from "./hooks";
import { Btn, cx, Modal } from "./ui";
import { importFiles } from "./modules/media/services";

const DOCS: [string, string[]][] = [
  ["Media", ["Import brings files in without changing them. Choose whether they stay where they are or are copied into the project.", "Drag a file to the timeline, or double-click it to watch it first and pick the part you want.", "When a computer is slow, KEO Studio edits with small copies called proxies. Exports always use your original files."]],
  ["Timeline", ["Split with S. Trim the start or end to the playhead with Q and W, or drag the edges of a clip.", "Group clips to move them together. Link a picture with its sound so that cutting and trimming one also changes the other.", "Drag a clip above the top track to make a new track."]],
  ["Keyframes", ["K adds keyframes at the playhead for position, scale, rotation and opacity. J and L jump between them.", "Open the Graph Editor with G to work on one setting at a time. Double-click the graph to add a keyframe, and drag the round handles to shape its curve.", "Presets such as Bounce and Elastic change how a value moves between keyframes."]],
  ["Cuts and transitions", ["The small block between two clips is the cut. Click it to choose a transition for it; the block at the end of a clip sets how the clip leaves.", "Right-click a block to use the same transition on every cut of the track, or to remove it."]],
  ["Layers and masks", ["The Layers panel lists everything at the playhead, front first. The arrows move a layer forward or back, and Place puts it in a part of the frame.", "Masks are ready-made shapes such as a circle, heart or star. Drag the dashed box in the player to move one."]],
  ["Effects and filters", ["Choose Selected clip to change one clip, or Whole picture to change everything below for a while.", "A clip has one filter at a time. Its strength is on the right."]],
  ["Text and captions", ["Text holds titles, automatic captions made on this computer, and a list where every caption line can be corrected."]],
  ["Settings", ["Settings is at the top right, on the start page and in the editor. Accent colour changes buttons and choices; the workspace stays grey."]],
  ["KEO MCP", ["KEO MCP lets an AI app on this computer, such as Claude, edit the open project. It is off until you turn it on.", "Every change it makes is an ordinary edit with its own undo step. It cannot delete or change your original files.", "Captions, background removal, tracking and scene detection run on this computer and need no account."]],
  ["Colour", ["The Adjust tab holds light, colour, curves and colour wheels for the selected clip.", "An adjustment layer changes every clip below it."]],
  ["Export", ["Press the Export button, choose a size and format, and keep editing while the video is made. The render queue shows progress."]],
];
type Step = [string, string, string, () => void];
const nav = (p: object) => put({ modal: null, ...p } as any);
const LESSONS: [string, Step[]][] = [
  ["Your first video", [["Bring in footage", "Import videos, pictures or music.", "Import", () => { nav({ tab: "media" }); importFiles(); }], ["Build the cut", "Drag clips to the timeline, press S to split and Delete to remove a part.", "Show Media", () => nav({ tab: "media" })], ["Add a title", "Choose a style and it appears at the playhead.", "Show Text", () => nav({ tab: "text" })], ["Save the video", "Choose a size and export.", "Export", () => put({ modal: { kind: "export" } })]]],
  ["Animate with keyframes", [["Select a clip and press K", "This stores where the clip is now.", "Show Keyframes", () => nav({ right: "props", rightOpen: true, clipTab: "keyframes" })], ["Move the playhead, then the clip", "A second keyframe is added by itself.", "Show Keyframes", () => nav({ right: "props", rightOpen: true, clipTab: "keyframes" })], ["Shape the movement", "Open the graph and choose Bounce, or bend the curve yourself.", "Open graph", () => { nav({}); if (!app().dock) openGraph(); }]]],
  ["Edit with Claude", [["Turn on KEO MCP", "It is a switch at the top of the page.", "Show KEO MCP", () => nav({ tab: "ai" })], ["Copy the command", "Run it once in a terminal to add KEO Studio to Claude Code.", "Show KEO MCP", () => nav({ tab: "ai" })], ["Ask for an edit", "For example: remove the pauses and add captions. The page lists everything that was done.", "Show KEO MCP", () => nav({ tab: "ai" })]]],
];
export function HelpModal({ page }: { page: string }) {
  const [on, setOn] = useState(page), [info, setInfo] = useState<any>(null), st = useApp((s) => s.status), open = useApp((s) => !!s.st?.open);
  useEffect(() => { call("about").then(setInfo).catch(fail); }, []);
  const report = info && [`KEO Studio ${info.version}`, `Graphics: ${info.gpu}`, `System: ${navigator.userAgent.match(/\(([^)]+)\)/)?.[1] ?? ""}`, `Memory: ${info.memory_gb ? info.memory_gb + " GB" : "unknown"}, ${navigator.hardwareConcurrency} processor threads`, `Performance: ${info.level ?? "standard"}`, ...(st?.problems?.length ? [`Problems: ${st.problems.join("; ")}`] : [])].join("\n");
  return <Modal title="Help" wide foot={<Btn kind="main" onClick={() => put({ modal: null })}>Close</Btn>}><div className="pills helptabs">{[["docs", "Documentation"], ["tutorials", "Tutorials"], ["support", "Support"]].map(([k, l]) => <button key={k} className={cx(on === k && "on")} onClick={() => setOn(k)}>{l}</button>)}</div>
    {on === "docs" && <div className="helpdoc">{DOCS.map(([t, l]) => <section key={t}><h3>{t}</h3>{l.map((x) => <p key={x}>{x}</p>)}</section>)}<p><button className="link" onClick={() => put({ modal: { kind: "keys" } })}>All keyboard shortcuts</button></p></div>}
    {on === "tutorials" && <div className="helpdoc">{LESSONS.map(([t, l]) => <section key={t}><h3>{t}</h3><ol>{l.map(([a, b, c, f]) => <li key={a}><span><b>{a}</b>{b}</span><Btn disabled={!open} onClick={f}>{c}</Btn></li>)}</ol></section>)}</div>}
    {on === "support" && <div className="helpdoc"><section><h3>If something goes wrong</h3><p>Your project is saved automatically while you work. After a crash, KEO Studio offers to bring the unsaved work back when you open it.</p><p>If playback is slow, choose Half or Quarter quality above the player, or make proxies in Media.</p></section><section><h3>Details for a bug report</h3><p>These describe your computer, not your project. They are only copied, never sent.</p><pre>{report ?? "Reading…"}</pre><Btn disabled={!report} onClick={() => navigator.clipboard.writeText(report!).then(() => toast("Details copied", "good"), () => toast("The details could not be copied", "error"))}>Copy details</Btn></section></div>}</Modal>;
}
