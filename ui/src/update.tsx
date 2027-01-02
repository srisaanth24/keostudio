import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ArrowDownToLine, ChevronDown, ChevronRight, Copy, ExternalLink } from "lucide-react";
import { useEffect, useState } from "react";
import { create } from "zustand";
import { leave } from "./App";
import { call, inApp, openLink, PC } from "./api";
import { app, fail, put, setting, toast, useApp, type MenuItem } from "./hooks";
import { bytes } from "./types";
import { Btn, cx, menu, Modal, Row, Tabs, Toggle } from "./ui";

export const RELEASES = "https://github.com/srisaanth24/keostudiobetaprogram/releases";
export const ISSUES = "https://github.com/srisaanth24/keostudiobetaprogram/issues";
type Found = { version: string; current: string; notes?: string | null; ready: boolean; older?: boolean };
type Version = { version: string; date: string; notes?: string | null; now: boolean; older: boolean };
/** One place for the state of an update, so closing the card does not stop or forget a download. */
export const useUpdate = create<{ found: Found | null; busy: "" | "check" | "load" | "install"; got: number; total: number | null; ready: boolean; error: string; want: string }>(() => ({ found: null, busy: "", got: 0, total: null, ready: false, error: "", want: "" }));
const set = useUpdate.setState;

let wired = false;
function wire() {
  if (wired || !inApp) return; wired = true;
  listen<{ got?: number; total?: number | null; ready?: boolean; error?: string }>("keo-update", ({ payload: p }) => {
    if (useUpdate.getState().busy !== "load") return;
    if (p.error) { set({ busy: "", error: p.error }); if (app().modal?.kind !== "update") toast(p.error, "error"); }
    else if (p.ready) { set({ busy: "", ready: true }); if (app().modal?.kind !== "update") toast(`KEO Studio ${useUpdate.getState().found?.version} is ready to install`, "good"); }
    else set({ got: p.got ?? 0, total: p.total ?? null });
  });
}
/** `quiet` is the look when the app opens: it says nothing unless there is something new. */
export async function checkUpdates(quiet = false) {
  if (!inApp) { if (!quiet) toast("Updates work in the installed app"); return; }
  wire(); if (useUpdate.getState().busy) { if (!quiet) put({ modal: { kind: "update" } }); return; }
  set({ busy: "check", error: "", want: "" }); if (!quiet) put({ modal: { kind: "update" } });
  try { const found = await invoke<Found | null>("update_check"); set({ found, ready: !!found?.ready, busy: "" }); }
  catch (e) { set({ busy: "", error: quiet ? "" : String(e) }); }
}
/** Looks up one chosen version, older or newer. */
async function pick(version: string) {
  set({ busy: "check", error: "", found: null, ready: false, want: version });
  try { const found = await invoke<Found>("update_pick", { version }); set({ found, ready: found.ready, busy: "" }); } catch (e) { set({ busy: "", error: String(e) }); }
}
function load() { set({ busy: "load", got: 0, total: null, error: "" }); invoke("update_download").catch((e) => set({ busy: "", error: String(e) })); }
function stop() { invoke("update_cancel").catch(fail); set({ busy: "", got: 0 }); }
const install = () => leave(async () => {
  put({ modal: { kind: "update" } }); set({ busy: "install", error: "" });
  // Still unsaved here means the user chose not to save.
  const discard = !!app().st?.open && !!app().st!.dirty; if (discard) await call("discard").catch(() => {});
  try { await invoke("update_install", { discard }); } catch (e) { set({ busy: "", error: String(e), ready: !/Download it again|not a genuine/.test(String(e)) }); }
});

/** Shown at the top only when there is a newer version. */
export function UpdateButton() {
  const u = useUpdate();
  if (!u.found || u.found.older) return null;
  const part = u.busy === "load" && u.total ? ` ${Math.round((u.got / u.total) * 100)}%` : "";
  return <button className="add upd" title={`KEO Studio ${u.found.version} is available`} onClick={() => put({ modal: { kind: "update" } })}><ArrowDownToLine size={13} /><span>{u.busy === "load" ? `Updating${part}` : "Update"}</span></button>;
}
const Notes = ({ text }: { text: string }) => <div className="notes">{text.split("\n").map((l) => l.replace(/^#+\s*|\*\*|`/g, "").trim()).filter(Boolean).map((l, i) => <p key={i} className={/^[-*] /.test(l) ? "li" : ""}>{l.replace(/^[-*] /, "")}</p>)}</div>;
/** Newer and older versions in one window. An older one is installed the same careful way as an update. */
export function UpdateCard({ shut, start }: { shut: () => void; start?: string }) {
  const u = useUpdate(), f = u.found, [v, setV] = useState(""), [tab, setTab] = useState<"new" | "all">(start === "all" ? "all" : "new"), [l, setL] = useState<Version[] | null>(null), [bad, setBad] = useState(""), [open, setOpen] = useState("");
  useEffect(() => { call("about").then((a) => setV(a.version)).catch(() => {}); }, []);
  const list = () => { setBad(""); if (!inApp) return setBad("Versions can be changed in the installed app."); wire(); invoke<{ versions: Version[] }>("update_versions").then((r) => setL(r.versions)).catch((e) => setBad(String(e))); };
  useEffect(() => { if (tab === "all" && !l) list(); }, [tab]);
  const title = u.busy === "check" ? "Looking on GitHub" : f ? (f.older ? `Go back to KEO Studio ${f.version}` : `KEO Studio ${f.version}`) : u.error ? (u.want ? `KEO Studio ${u.want} could not be reached` : "Could not check for updates") : "KEO Studio is up to date";
  const foot = tab === "all" ? <><Btn kind="quiet" onClick={() => openLink(RELEASES).catch(fail)}>See them on GitHub<ExternalLink size={11} /></Btn><span className="grow" /><Btn onClick={shut}>Close</Btn></> : <>{!f?.older && <Btn kind="quiet" onClick={() => openLink(RELEASES).catch(fail)}>All versions<ExternalLink size={11} /></Btn>}<span className="grow" />
    {u.busy === "load" ? <><Btn onClick={stop}>Stop</Btn><Btn kind="main" onClick={shut}>Keep editing</Btn></> : u.busy ? null : !f ? <><Btn onClick={shut}>Close</Btn><Btn kind={u.error ? "main" : undefined} onClick={() => (u.error && u.want ? pick(u.want) : checkUpdates())}>{u.error ? "Try again" : "Check again"}</Btn></> : <>{f.older && <Btn onClick={() => { set({ found: null, ready: false }); setTab("all"); }}>Choose another</Btn>}<Btn onClick={shut}>Later</Btn>{u.ready ? <Btn kind="main" onClick={install}>Install and restart</Btn> : <Btn kind="main" onClick={load}>Download</Btn>}</>}</>;
  return <Modal title={tab === "all" ? "All versions" : title} foot={foot}><Tabs tabs={[["new", "New update"], ["all", "Go back to an older one"]]} value={tab} onChange={(t) => !u.busy && setTab(t)} />
    {tab === "all" ? <div className="update"><p className="mute">Pick the version you want. Your projects, settings and media stay where they are. A project that uses something new may not open in an older version, so keep a copy of important ones.</p>
      {bad ? <><p className="bad" role="alert">{bad}</p>{inApp && <div className="chips"><Btn onClick={list}>Try again</Btn></div>}</> : !l ? <p className="mute">Asking GitHub for the list…</p>
        : <div className="versions">{l.map((x) => <article key={x.version} className={cx(x.now && "on")}><header><button aria-expanded={open === x.version} title="What changed" onClick={() => setOpen(open === x.version ? "" : x.version)}>{open === x.version ? <ChevronDown size={13} /> : <ChevronRight size={13} />}<b>{x.version}</b><span>{new Date(x.date).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" })}</span></button>{x.now ? <em>You have this one</em> : <Btn onClick={() => { setTab("new"); pick(x.version); }}>{x.older ? "Go back" : "Update"}</Btn>}</header>{open === x.version && <Notes text={x.notes || "There are no notes for this version."} />}</article>)}</div>}</div>
    : <div className="update" aria-live="polite">
      {u.busy === "check" && <p>Asking GitHub…</p>}
      {!f && !u.busy && !u.error && <p>Version {v} is the newest one.</p>}
      {f && <p className="mute">You have {f.current}. Your projects, settings and media stay as they are.{f.older && " You can come back to the newest version here at any time."}</p>}
      {f?.notes && <Notes text={f.notes} />}
      {u.busy === "load" && <><progress aria-label="Download" value={u.total ? u.got : undefined} max={u.total ?? undefined} /><p className="mute">{bytes(u.got)}{u.total ? ` of ${bytes(u.total)}` : ""}. You can keep editing while it downloads.</p></>}
      {u.busy === "install" && <p>Installing. KEO Studio opens again by itself.</p>}
      {u.ready && !u.busy && <p>Downloaded and checked. KEO Studio asks about unsaved work first, then closes and opens again.</p>}
      {u.error && <p className="bad" role="alert">{u.error}</p>}
    </div>}</Modal>;
}
/** A bug report or an idea. KEO sends nothing itself: it opens the filled-in page on GitHub, where the user reads it and posts it. */
export function Feedback({ shut, about }: { shut: () => void; about: "bug" | "idea" }) {
  const bug = about === "bug", [name, setName] = useState(""), [what, setWhat] = useState(""), [how, setHow] = useState(""), [tell, setTell] = useState(true), [info, setInfo] = useState("");
  useEffect(() => { call("about").then((a) => setInfo(`KEO Studio ${a.version} on ${navigator.userAgent.includes("Windows") ? "Windows" : /Mac/.test(navigator.userAgent) ? "macOS" : "Linux"}`)).catch(() => {}); }, []);
  const parts = [[bug ? "What happened" : "The idea", what], [bug ? "How to make it happen again" : "What it would help with", how], ...(bug && tell && info ? [["Version", info]] : [])].filter(([, t]) => t.trim()), text = parts.map(([h, t]) => `### ${h}\n${t.trim()}`).join("\n\n"), ok = name.trim().length > 2 && what.trim().length > 4;
  const post = () => { const url = `${ISSUES}/new?title=${encodeURIComponent(name.trim())}&labels=${bug ? "bug" : "enhancement"}&body=`, body = encodeURIComponent(text); if (url.length + body.length > 6800) return toast("That is too long for the page. Press Copy and paste it on GitHub."); openLink(url + body.replace(/'/g, "%27")).then(shut).catch(fail); };
  return <Modal title={bug ? "Report a bug" : "Request a feature"} foot={<><Btn kind="quiet" onClick={() => openLink(ISSUES).catch(fail)}>See what others wrote<ExternalLink size={11} /></Btn><span className="grow" /><Btn disabled={!ok} onClick={() => navigator.clipboard.writeText(`${name.trim()}\n\n${text}`).then(() => toast("Copied"), fail)}><Copy size={12} />Copy</Btn><Btn kind="main" disabled={!ok} onClick={post}>Open on GitHub</Btn></>}>
    <div className="feedback"><label>{bug ? "In a few words, what is wrong?" : "In a few words, what would you like?"}<input autoFocus maxLength={120} value={name} onChange={(e) => setName(e.target.value)} placeholder={bug ? "The sound is late after an export" : "Save my own export sizes"} /></label>
      <label>{bug ? "What happened, and what did you expect?" : "How should it work?"}<textarea rows={4} maxLength={2500} value={what} onChange={(e) => setWhat(e.target.value)} /></label>
      <label>{bug ? "What did you do just before? (optional)" : "What would it help you with? (optional)"}<textarea rows={3} maxLength={1500} value={how} onChange={(e) => setHow(e.target.value)} /></label>
      {bug && <Row label="Add the version" hint={info || "Which KEO Studio and which system"}><Toggle label="Add the version" on={tell} onChange={setTell} /></Row>}
      <p className="mute">This opens a filled-in page on GitHub in your browser. Nothing is sent until you press the button there. You need a GitHub account, and everyone can read what you post, so leave out names and private details.</p></div></Modal>;
}
/** The opening screen has one button for everything about versions and feedback. It lights up when a new version is out. */
export function UpdateMenu() {
  const u = useUpdate(), news = !!u.found && !u.found.older, part = u.busy === "load" && u.total ? ` ${Math.round((u.got / u.total) * 100)}%` : "";
  const items = (): MenuItem[] => [
    { label: u.busy === "load" ? `Downloading${part}` : news ? `Get KEO Studio ${u.found!.version}` : "Look for updates", run: () => (u.found || u.busy ? put({ modal: { kind: "update" } }) : checkUpdates()) },
    { label: "Go back to an older version", run: () => put({ modal: { kind: "update", tab: "all" } }) }, { label: "What is new", run: () => put({ modal: { kind: "news" } }) },
    { label: "Look for updates when KEO opens", on: app().settings.updates !== false, run: () => setting("updates", app().settings.updates === false) }, null,
    { label: "Request a feature", run: () => put({ modal: { kind: "feedback", about: "idea" } }) }, { label: "Report a bug", run: () => put({ modal: { kind: "feedback", about: "bug" } }) }];
  return <Btn kind={news ? "main" : undefined} title="New versions, older versions, ideas and bug reports" onClick={(e: any) => { const b = e.currentTarget.getBoundingClientRect(); menu({ clientX: b.left, clientY: b.bottom + 4, preventDefault() {}, currentTarget: e.currentTarget }, items()); }}><ArrowDownToLine size={14} />{u.busy === "load" ? `Updating${part}` : news ? `Update to ${u.found!.version}` : "Updates"}<ChevronDown size={12} /></Btn>;
}
export function UpdateRows() {
  const on = useApp((s) => s.settings.updates) !== false, f = useUpdate((s) => s.found);
  return <><Row label="Updates" hint={f ? `Version ${f.version} is available` : "New versions come from KEO Studio's page on GitHub"}><Btn kind={f ? "main" : "quiet"} onClick={() => (f ? put({ modal: { kind: "update" } }) : checkUpdates())}>{f ? "Show update" : "Check now"}</Btn><Btn kind="quiet" onClick={() => put({ modal: { kind: "update", tab: "all" } })}>Older versions</Btn></Row>
    <Row label="Look for updates when KEO opens" hint={`Only asks for the newest version number. Nothing about you, this ${PC} or your projects is added, and nothing is downloaded until you say so`}><Toggle label="Look for updates when KEO opens" on={on} onChange={(v) => setting("updates", v)} /></Row></>;
}
