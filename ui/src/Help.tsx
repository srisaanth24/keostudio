import { useEffect, useState } from "react";
import { openGraph } from "./actions";
import { call, keyText } from "./api";
import { app, fail, put, toast, useApp } from "./hooks";
import { BOOK, type Topic } from "./book";
import { answer, related, say } from "./guide";
import { Answer } from "./Helper";
import { PLACES } from "./KeysModal";
import { Btn, cx, Modal, Search } from "./ui";
import { How } from "./App";
import { importFiles } from "./modules/media/services";

/** Every page of the guide book, with a search box. The words come from book.ts, the same source Ask KEO uses. */
function Book() {
  const [at, setAt] = useState(BOOK[0].id), [q, setQ] = useState(""), [open, setOpen] = useState<string | null>(BOOK[0].topics[0].name), hits = q.trim().length > 1 ? answer(q) : null, c = BOOK.find((c) => c.id === at);
  const go = (t: Topic) => { setQ(""); setAt(BOOK.find((c) => c.topics.includes(t))!.id); setOpen(t.name); };
  const page = (t: Topic) => <details key={t.name} open={open === t.name}><summary onClick={(e) => { e.preventDefault(); setOpen(open === t.name ? null : t.name); }}><b>{t.name}</b><span>{keyText(say(t.what))}</span></summary>{open === t.name && <div className="page"><Answer t={t} book />{related(t).length > 0 && <p className="also">See also: {related(t).map((r, i) => <span key={r.name}>{i > 0 && " · "}<button className="link" onClick={() => go(r)}>{r.name}</button></span>)}</p>}</div>}</details>;
  return <div className="book"><nav><Search value={q} onChange={setQ} placeholder="Search the guide" />{BOOK.map((x, i) => <button key={x.id} className={cx(!hits && at === x.id && "on")} onClick={() => { setQ(""); setAt(x.id); setOpen(null); }}><i>{i + 1}</i>{x.title}</button>)}<button className={cx(!hits && at === "hands" && "on")} onClick={() => { setQ(""); setAt("hands"); }}><i>{BOOK.length + 1}</i>Mouse, trackpad and keys</button></nav>
    <div className="pages">{hits ? <><h3>{hits.length ? "Best answers" : "Nothing found"}</h3>{!hits.length && <p className="mute">Try one word, such as captions, music or size.</p>}{hits.map(page)}</> : at === "hands" || !c ? <><h3>Mouse, trackpad and keys</h3>{PLACES.map(([t, l]) => <section key={t}><h4>{t}</h4><dl>{l.map(([a, b]) => <div key={a}><dt>{keyText(a)}</dt><dd>{b}</dd></div>)}</dl></section>)}<Btn onClick={() => put({ modal: { kind: "keys" } })}>All keys, and how to change them</Btn></> : <><h3>{c.title}</h3><p className="mute">{c.about}</p>{c.topics.map(page)}</>}</div></div>;
}
type Step = [string, string, string, () => void];
const nav = (p: object) => put({ modal: null, ...p } as any);
const LESSONS: [string, Step[]][] = [
  ["Your first video", [["Bring in footage", "Import videos, pictures or music.", "Import", () => { nav({ tab: "media" }); importFiles(); }], ["Build the cut", "Drag clips to the timeline, split them with the scissors and delete what you do not need.", "Show Media", () => nav({ tab: "media" })], ["Add a title", "Choose a style and it appears at the playhead.", "Show Text", () => nav({ tab: "text" })], ["Save the video", "Choose a size and export.", "Export", () => put({ modal: { kind: "export" } })]]],
  ["Animate with keyframes", [["Select a clip and press K", "This stores where the clip is now.", "Show Keyframes", () => nav({ right: "props", rightOpen: true, clipTab: "keyframes" })], ["Move the playhead, then the clip", "A second keyframe is added by itself.", "Show Keyframes", () => nav({ right: "props", rightOpen: true, clipTab: "keyframes" })], ["Shape the movement", "Open the graph and choose Bounce, or bend the curve yourself.", "Open graph", () => { nav({}); if (!app().dock) openGraph(); }]]],
  ["Edit with Claude, Codex or ChatGPT", [["Turn on KEO MCP", "It is a switch at the top of the page.", "Show KEO MCP", () => nav({ tab: "ai" })], ["Choose your AI app", "Claude, Codex, ChatGPT, Gemini, Cursor and more. Follow the steps shown for it.", "Show KEO MCP", () => nav({ tab: "ai" })], ["Ask for an edit", "For example: remove the pauses and add captions. The page lists everything that was done.", "Show KEO MCP", () => nav({ tab: "ai" })]]],
];
export function HelpModal({ page }: { page: string }) {
  const [on, setOn] = useState(page), [info, setInfo] = useState<any>(null), st = useApp((s) => s.status), open = useApp((s) => !!s.st?.open);
  useEffect(() => { call("about").then(setInfo).catch(fail); }, []);
  const report = info && [`KEO Studio ${info.version}`, `Graphics: ${info.gpu}`, `System: ${navigator.userAgent.match(/\(([^)]+)\)/)?.[1] ?? ""}`, `Memory: ${info.memory_gb ? info.memory_gb + " GB" : "unknown"}, ${navigator.hardwareConcurrency} processor threads`, `Performance: ${info.level ?? "standard"}`, ...(st?.problems?.length ? [`Problems: ${st.problems.join("; ")}`] : [])].join("\n");
  return <Modal title="Help" wide foot={<Btn kind="main" onClick={() => put({ modal: null })}>Close</Btn>}><div className="pills helptabs">{[["book", "Guide book"], ["tutorials", "Tutorials"], ["support", "Support"]].map(([k, l]) => <button key={k} className={cx(on === k && "on")} onClick={() => setOn(k)}>{l}</button>)}</div>
    {on === "book" && <Book />}
    {on === "tutorials" && <div className="helpdoc"><How />{LESSONS.map(([t, l]) => <section key={t}><h3>{t}</h3><ol>{l.map(([a, b, c, f]) => <li key={a}><span><b>{a}</b>{b}</span><Btn disabled={!open} onClick={f}>{c}</Btn></li>)}</ol></section>)}</div>}
    {on === "support" && <div className="helpdoc"><section><h3>If something goes wrong</h3><p>Your project is saved automatically while you work. After a crash, KEO Studio offers to bring the unsaved work back when you open it.</p><p>If playback is slow, choose Half or Quarter quality above the player, or make proxies in Media.</p></section><section><h3>Details for a bug report</h3><p>These describe your computer, not your project. They are only copied, never sent.</p><pre>{report ?? "Reading…"}</pre><Btn disabled={!report} onClick={() => navigator.clipboard.writeText(report!).then(() => toast("Details copied", "good"), () => toast("The details could not be copied", "error"))}>Copy details</Btn></section></div>}</Modal>;
}
