import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ArrowDownToLine, ExternalLink } from "lucide-react";
import { useEffect, useState } from "react";
import { create } from "zustand";
import { leave } from "./App";
import { call, inApp, openLink, PC } from "./api";
import { app, fail, put, setting, toast, useApp } from "./hooks";
import { bytes } from "./types";
import { Btn, Modal, Row, Toggle } from "./ui";

export const RELEASES = "https://github.com/srisaanth24/KEO-EDIT-/releases";
type Found = { version: string; current: string; notes?: string | null; ready: boolean };
/** One place for the state of an update, so closing the card does not stop or forget a download. */
export const useUpdate = create<{ found: Found | null; busy: "" | "check" | "load" | "install"; got: number; total: number | null; ready: boolean; error: string }>(() => ({ found: null, busy: "", got: 0, total: null, ready: false, error: "" }));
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
  set({ busy: "check", error: "" }); if (!quiet) put({ modal: { kind: "update" } });
  try { const found = await invoke<Found | null>("update_check"); set({ found, ready: !!found?.ready, busy: "" }); }
  catch (e) { set({ busy: "", error: quiet ? "" : String(e) }); }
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
  if (!u.found) return null;
  const part = u.busy === "load" && u.total ? ` ${Math.round((u.got / u.total) * 100)}%` : "";
  return <button className="add upd" title={`KEO Studio ${u.found.version} is available`} onClick={() => put({ modal: { kind: "update" } })}><ArrowDownToLine size={13} /><span>{u.busy === "load" ? `Updating${part}` : "Update"}</span></button>;
}
export function UpdateCard({ shut }: { shut: () => void }) {
  const u = useUpdate(), f = u.found, [v, setV] = useState(""); useEffect(() => { call("about").then((a) => setV(a.version)).catch(() => {}); }, []);
  const title = u.busy === "check" ? "Looking for updates" : f ? `KEO Studio ${f.version}` : u.error ? "Could not check for updates" : "KEO Studio is up to date";
  const foot = <><Btn kind="quiet" onClick={() => openLink(RELEASES).catch(fail)}>All versions<ExternalLink size={11} /></Btn><span className="grow" />
    {u.busy === "load" ? <><Btn onClick={stop}>Stop</Btn><Btn kind="main" onClick={shut}>Keep editing</Btn></> : u.busy ? null : !f ? <><Btn onClick={shut}>Close</Btn>{u.error && <Btn kind="main" onClick={() => checkUpdates()}>Try again</Btn>}</> : <><Btn onClick={shut}>Later</Btn>{u.ready ? <Btn kind="main" onClick={install}>Install and restart</Btn> : <Btn kind="main" onClick={load}>Download</Btn>}</>}</>;
  return <Modal title={title} foot={foot}><div className="update" aria-live="polite">
    {u.busy === "check" && <p>Asking GitHub for the newest version…</p>}
    {!f && !u.busy && !u.error && <p>Version {v} is the newest one.</p>}
    {f && <p className="mute">You have {f.current}. Your projects, settings and media stay as they are.</p>}
    {f?.notes && <div className="notes">{f.notes.split("\n").map((l) => l.replace(/^#+\s*|\*\*/g, "").trim()).filter(Boolean).map((l, i) => <p key={i} className={/^[-*] /.test(l) ? "li" : ""}>{l.replace(/^[-*] /, "")}</p>)}</div>}
    {u.busy === "load" && <><progress aria-label="Download" value={u.total ? u.got : undefined} max={u.total ?? undefined} /><p className="mute">{bytes(u.got)}{u.total ? ` of ${bytes(u.total)}` : ""}. You can keep editing while it downloads.</p></>}
    {u.busy === "install" && <p>Installing. KEO Studio opens again by itself.</p>}
    {u.ready && !u.busy && <p>Downloaded and checked. KEO Studio asks about unsaved work first, then closes and opens again.</p>}
    {u.error && <p className="bad" role="alert">{u.error}</p>}
  </div></Modal>;
}
export function UpdateRows() {
  const on = useApp((s) => s.settings.updates) !== false, f = useUpdate((s) => s.found);
  return <><Row label="Updates" hint={f ? `Version ${f.version} is available` : "New versions come from KEO Studio's page on GitHub"}><Btn kind={f ? "main" : "quiet"} onClick={() => (f ? put({ modal: { kind: "update" } }) : checkUpdates())}>{f ? "Show update" : "Check now"}</Btn></Row>
    <Row label="Look for updates when KEO opens" hint={`Only asks for the newest version number. Nothing about you, this ${PC} or your projects is added, and nothing is downloaded until you say so`}><Toggle label="Look for updates when KEO opens" on={on} onChange={(v) => setting("updates", v)} /></Row></>;
}
