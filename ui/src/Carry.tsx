import { AudioLines, Check, FileImage, FileVideo, FolderOpen, PackageOpen, Send, TriangleAlert } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { call, inApp, pickFiles, pickFolder, reveal } from "./api";
import { app, fail, now, poll, put, setting, task, toast, useApp, useProject } from "./hooks";
import { go as mediaGo } from "./modules/media/store";
import { Thumb } from "./modules/media/components/MediaItems";
import { bytes, clock } from "./types";
import { Btn, cx, Modal, Row, Search, Tabs, Toggle } from "./ui";

const shut = () => put({ modal: null });
const many = (n: number, w: string) => `${n} ${w}${n === 1 ? "" : "s"}`;
type Item = { id: string; name: string; kind: string; size: number; used: boolean; missing: boolean; pictures?: number };
type Contents = { media: Item[]; fonts: { name: string; size: number }[]; system_fonts: string[]; plugins: string[]; versions: number };

/** Export, turned to "Project": the half-finished edit and the files it needs, in one file for another device. */
export function ProjectOut({ flip }: { flip: ReactNode }) {
  const p = useProject()!, where = useApp((s) => s.settings.export_folder) as string;
  const [c, setC] = useState<Contents | null>(null), [off, setOff] = useState<Set<string>>(new Set()), [name, setName] = useState(p.name), [q, setQ] = useState(""), [fonts, setFonts] = useState(true), [versions, setVersions] = useState(true), [notes, setNotes] = useState(true), [job, setJob] = useState<string | null>(null), [busy, setBusy] = useState(false);
  const t = useApp((s) => s.status?.tasks.find((t) => t.id === job)), load = () => call<Contents>("project_contents").then(setC).catch(fail);
  useEffect(() => { load(); }, []);
  if (!c) return <Modal title="Export" wide foot={<Btn onClick={shut}>Cancel</Btn>}><div className="flip">{flip}</div><p className="mute">Looking at the files in this project…</p></Modal>;
  const here = c.media.filter((m) => !m.missing), lost = c.media.filter((m) => m.missing), inside = here.filter((m) => !off.has(m.id)), away = here.filter((m) => off.has(m.id)), needed = away.filter((m) => m.used);
  const spare = here.filter((m) => !m.used), total = inside.reduce((n, m) => n + m.size, 0) + (fonts ? c.fonts.reduce((n, f) => n + f.size, 0) : 0);
  const mode = !here.length ? "all" : !away.length ? "all" : !inside.length ? "none" : away.length === spare.length && !needed.length ? "used" : "own";
  const turn = (v: string) => { if (v !== "own") setOff(new Set(v === "all" ? [] : (v === "used" ? spare : here).map((m) => m.id))); };
  const list = [...c.media].filter((m) => m.name.toLowerCase().includes(q.trim().toLowerCase())).sort((a, b) => +b.used - +a.used || b.size - a.size);
  const go = async () => { setBusy(true); try { const file = await call("export_place", { name: name.trim() || p.name, ext: "keoz" }); const r = await call("archive", { path: file, media: "all", skip: [...off], missing_ok: true, fonts, versions, notes, view: { frame: now(), zoom: app().zoom } }); await poll(); setJob(r.task); } catch (e) { fail(e); } setBusy(false); };
  if (job) {
    const on = !t || t.state === "running", ok = t?.state === "done", k = t?.progress ?? 0, r = t?.result ?? {};
    return <Modal title={ok ? "Your project file is ready" : on ? "Exporting the project" : "Export stopped"} foot={on ? <><Btn onClick={() => call("task_cancel", { id: job }).then(poll)}>Cancel</Btn><Btn kind="main" onClick={shut}>Keep editing</Btn></> : <>{ok ? <Btn onClick={() => reveal(r.path)}><FolderOpen size={13} />Show the file</Btn> : <Btn onClick={() => setJob(null)}>Back to export</Btn>}<Btn kind="main" onClick={shut}>Done</Btn></>}>
      <div className={cx("progress1", ok && "ok")}><div className="ring1" style={{ ["--k" as any]: ok ? 1 : k }}><b>{ok ? <Check size={30} /> : `${Math.floor(k * 100)}%`}</b></div><div><b>{name.trim() || p.name}</b><p className="mute">{ok ? `${bytes(r.size)} · ${many(r.files, "file")} inside${r.left_out?.length ? `, ${r.left_out.length} left out` : ""}` : on ? "It goes on in the background. You can keep editing." : ""}</p>{t?.error && <p className="bad">{t.error}</p>}{ok && <p className="mute">{r.path}</p>}</div></div>
      {ok && <ol className="carry"><li>Copy this file to the other device, for example on a USB drive.</li><li>Open KEO Studio there and press Import project on the start page.</li><li>To come back, export the project there and import it here.</li></ol>}</Modal>;
  }
  return <Modal title="Export" wide foot={<><span className="mute grow">{many(inside.length, "file")} · about {bytes(total)}</span><Btn onClick={shut}>Cancel</Btn><Btn kind="main" disabled={busy} onClick={go}><Send size={13} />Export project</Btn></>}><div className="flip">{flip}<span className="mute">Go on editing on another device. The timeline and its files travel in one file.</span></div>
    <div className="export pack"><div className="packs"><Tabs pills tabs={[["all", "All files"], ["used", "Only what is used"], ["none", "No files"], ...(mode === "own" ? [["own", "My choice"] as [string, string]] : [])]} value={mode} onChange={turn} />{c.media.length > 9 && <Search value={q} onChange={setQ} placeholder="Search files" />}
      <div className="rows">{list.map((m) => { const x = p.media.find((y) => y.id === m.id), on = !m.missing && !off.has(m.id), I = m.kind === "audio" ? AudioLines : m.kind === "video" ? FileVideo : FileImage; return <div key={m.id} className={cx(!on && "off")}><Toggle label={`Take ${m.name} along`} disabled={m.missing} on={on} onChange={(v) => { const n = new Set(off); v ? n.delete(m.id) : n.add(m.id); setOff(n); }} /><i className="pthumb">{x && m.kind !== "audio" ? <Thumb m={x} /> : <I size={15} />}</i><span><b title={m.name}>{m.name}</b><small className={cx(m.missing && "bad")}>{m.missing ? "Cannot be found on this computer" : [bytes(m.size), m.pictures ? many(m.pictures, "picture") : "", m.used ? "on the timeline" : "not used"].filter(Boolean).join(" · ")}</small></span></div>; })}{!list.length && <p className="mute none">{c.media.length ? "No file has that name." : "This project has no media files. The titles and shapes are part of the timeline."}</p>}</div></div>
      <div className="exset"><Row label="Name"><input className="text" autoFocus aria-label="Name" value={name} onFocus={(e) => e.target.select()} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Enter" && !busy) go(); if (e.key === "Escape") shut(); }} /></Row>
        <Row label="Save in"><span className="clip1" title={where || undefined}>{where || (inApp ? "KEO Studio, Exports" : "Exports")}</span><Btn kind="quiet" onClick={async () => { const d = await pickFolder("Where to save exports", where || undefined); if (d) setting("export_folder", d); }}>Change…</Btn></Row><hr />
        <Row label="Timeline"><span className="mute">Always inside</span></Row>
        {c.fonts.length > 0 && <Row label="Fonts you added" hint={c.fonts.map((f) => f.name).join(", ")}><Toggle label="Fonts you added" on={fonts} onChange={setFonts} /></Row>}
        {c.versions > 0 && <Row label="Saved versions" hint={many(c.versions, "version")}><Toggle label="Saved versions" on={versions} onChange={setVersions} /></Row>}
        <Row label="Transcripts" hint="And what KEO found in your media"><Toggle label="Transcripts and analysis" on={notes} onChange={setNotes} /></Row>
        {lost.length > 0 && <div className="warn"><span>{lost.length === 1 ? `${lost[0].name} cannot` : `${lost.length} files cannot`} be found here, so {lost.length === 1 ? "it is" : "they are"} not taken along.</span><Btn onClick={() => { shut(); mediaGo("missing"); }}>Find</Btn></div>}
        {needed.length > 0 && <div className="warn"><span>{needed.length === 1 ? `${needed[0].name} is` : `${needed.length} files left out are`} on the timeline. On the other device {needed.length === 1 ? "it shows" : "they show"} as missing until you choose {needed.length === 1 ? "the file" : "the files"} there.</span></div>}
        {c.plugins.length > 0 && <p className="mute">Needs {c.plugins.length === 1 ? "the plugin" : "the plugins"} {c.plugins.join(", ")}. Install {c.plugins.length === 1 ? "it" : "them"} on the other device as well.</p>}
        <p className="mute">Your files here are only copied and never changed. Passwords and AI keys are never inside.</p></div></div></Modal>;
}

type Peek = { file: string; bytes: number; project: string; name: string; app: string; system: string; at: number; width: number; height: number; fps: number; seconds: number; clips: number; media: { size: number; inside: boolean; used: boolean }[]; away: string[]; versions: number; fonts_missing: string[]; plugins_missing: string[]; here: null | { name: string; path: string; changed: number | null } };
/** Looks into a project file and asks before it is opened. */
export async function bringProject(path: string) { try { const f = await call<Peek>("project_peek", { path }); put({ modal: { kind: "bring", f } }); } catch (e) { fail(e); } }
export async function pickProject() { const [f] = await pickFiles("Import project", [{ name: "KEO project", extensions: ["keoz", "keo"] }]); if (f) openAny(f); }
/** A packed project is shown first, a plain one opens at once. */
export const openAny = (path: string) => (/\.keoz$/i.test(path) ? bringProject(path) : task("open", { path }));
export function Bring({ f }: { f: Peek }) {
  const [how, setHow] = useState<"update" | "copy">(f.here && (f.here.changed ?? 0) <= f.at ? "update" : "copy"), day = (t: number) => new Date(t).toLocaleString(undefined, { day: "numeric", month: "short", year: "numeric", hour: "numeric", minute: "2-digit" });
  const n = f.media.filter((m) => m.inside).length, spare = f.media.length - n - f.away.length, newer = f.here && (f.here.changed ?? 0) > f.at, go = () => { shut(); task("project_import", { path: f.file, mode: f.here ? how : "auto" }); };
  return <Modal title="Import project" foot={<><Btn onClick={shut}>Cancel</Btn><Btn kind="main" autoFocus onClick={go}><PackageOpen size={13} />{f.here && how === "update" ? "Continue here" : "Import"}</Btn></>}>
    <div className="bring"><i><PackageOpen size={26} strokeWidth={1.5} /></i><div><b>{f.name}</b><p className="mute">{f.width}×{f.height} · {clock(f.seconds)} · {many(f.clips, "clip")}</p><p className="mute">{many(n, "file")} inside · {bytes(f.bytes)}{spare > 0 && ` · ${spare} unused left out`}{f.versions > 0 && ` · ${many(f.versions, "saved version")}`}</p><p className="mute">Exported {f.at > 0 ? day(f.at) : ""}{f.system && ` on ${f.system}`}{f.app && `, KEO Studio ${f.app}`}</p></div></div>
    {f.here && <div className="ways" role="radiogroup" aria-label="This project is already on this computer"><p>This project is already on this computer.</p>{([["update", "Continue it here", "Puts the edit from the file in place. What is here now is kept in Version history."], ["copy", "Keep both", "Imports it as a separate project. The one here stays as it is."]] as const).map(([k, l, d]) => <button key={k} type="button" role="radio" aria-checked={how === k} className={cx(how === k && "on")} onClick={() => setHow(k)}><i /><span><b>{l}</b><small>{d}</small></span></button>)}{newer && <p className="warn"><TriangleAlert size={14} /><span>The project here was saved later than this file: {day(f.here.changed!)}.</span></p>}</div>}
    {f.away.length > 0 && <div className="warn"><span>{f.away.length === 1 ? `${f.away[0]} was` : `${f.away.length} files were`} left out but used on the timeline. After importing, choose {f.away.length === 1 ? "it" : "them"} in Media, Missing.</span></div>}
    {f.plugins_missing.length > 0 && <div className="warn"><span>Uses {f.plugins_missing.join(", ")}, which is not installed here. Install it in Settings, Plugins.</span></div>}
    {f.fonts_missing.length > 0 && <p className="mute">{f.fonts_missing.join(", ")} {f.fonts_missing.length === 1 ? "is" : "are"} not on this computer, so a similar font is shown.</p>}</Modal>;
}
/** Told once a project from another device is open: what still needs a hand. */
export function arrived(r: any) {
  const { frame, zoom } = r.view ?? {};
  setTimeout(() => import("./hooks").then((h) => { if (typeof zoom === "number" && zoom > 0) put({ zoom: Math.min(24, Math.max(0.005, zoom)) }); if (typeof frame === "number") h.seek(frame); }), 120);
  if (r.new_fonts) import("./hooks").then((h) => h.refreshLibrary());
  if (r.missing) toast(`${r.name} is open. ${many(r.missing, "file")} still ${r.missing === 1 ? "has" : "have"} to be chosen on this computer.`, "error", { label: "Find", run: () => mediaGo("missing") });
  else toast(r.updated ? `${r.name} is up to date. Go on where you stopped.` : `${r.name} is imported. Go on where you stopped.`, "good");
}
