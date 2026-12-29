import { Copy, Languages, Trash2, Upload } from "lucide-react";
import { useEffect, useState } from "react";
import { PC, pickFiles } from "../api";
import { act, app, edit, openSettings, put, seek, setting, task, toast, useApp, usePlay, useProject } from "../hooks";
import { withConsent } from "../Assistant";
import { touch } from "../Preview";
import { timecode, type Clip } from "../types";
import { Btn, cx, Empty, Example, Icon, Row, Section, Select, Tabs, Text, Toggle } from "../ui";
import { Library } from "./Panel";
import { CaptionTool } from "./Mcp";
import { Translator } from "./Speech";
import { Transcript } from "./Transcript";

const useRunning = (kind: string) => !!useApp((s) => s.status?.tasks.some((t) => t.kind === kind && t.state === "running"));
/** Every line of a caption track, to read, correct and jump between. */
function Lines() {
  const p = useProject()!, lib = useApp((s) => s.lib)!, sel = useApp((s) => s.sel), seq = p.sequences.find((s) => s.id === p.active_sequence)!;
  const tracks = seq.tracks.filter((t) => t.clips.some((c) => c.source.type === "text")), [id, setId] = useState(""), t = tracks.find((t) => t.id === id) ?? tracks.find((t) => /caption|subtitle/i.test(t.name)) ?? tracks.at(-1), [style, setStyle] = useState("");
  const list = (t?.clips ?? []).filter((c) => c.source.type === "text") as (Clip & { source: { type: "text"; text: any } })[], here = usePlay((s) => list.find((c) => s.frame >= c.start && s.frame < c.start + c.duration)?.id);
  if (!t) return <Empty title="No captions yet">Write them from speech in Auto captions, import a subtitle file, or add a title.</Empty>;
  const dress = (k: string) => { setStyle(k); const x = lib.texts.find((x) => x.id === k); if (!x) return; const { content: _, ...text } = x.text; edit(list.map((c) => ({ operation: "set_text", clip_id: c.id, text })), `Style ${list.length} captions`); };
  return <>{tracks.length > 1 && <Row label="Track"><Select label="Caption track" value={t.id} options={tracks.map((t) => [t.id, t.name])} onChange={setId} /></Row>}
    <Row label="Style for all"><Select label="Style for all captions" value={style} options={[["", "Choose a style"], ...lib.texts.map((x) => [x.id, x.name] as [string, string])]} onChange={dress} /></Row>
    {t.locked && <p className="note">This track is locked.</p>}<fieldset disabled={t.locked} className="lines">{list.map((c) => <div key={c.id} className={cx(here === c.id && "here", sel.includes(c.id) && "on")}><button title="Go to this line" onClick={() => { touch(); seek(c.start); put({ sel: [c.id], clipTab: "text", right: "props" }); }}>{timecode(c.start, p.settings.fps).slice(3)}</button><Text label={`Caption at ${timecode(c.start, p.settings.fps)}`} value={c.source.text.content} onCommit={(v) => edit([{ operation: "set_text", clip_id: c.id, text: { content: v } }], "Change caption")} /><Icon label="Delete this line" onClick={() => edit([{ operation: "remove_clips", clip_ids: [c.id] }], "Delete caption")}><Trash2 size={12} /></Icon></div>)}</fieldset>
    <div className="chips"><Btn onClick={() => put({ modal: { kind: "srt", id: t.id } })}>Save as SRT…</Btn></div></>;
}
const own = (t: string) => navigator.clipboard.writeText(t).then(() => toast("Copied. Paste it to your AI app.", "good"), () => toast("It could not be copied", "error"));
/** Captions in another language, with the timing and look of the captions that are there. */
function Translate() {
  const p = useProject()!, lib = useApp((s) => s.lib)!, seq = p.sequences.find((s) => s.id === p.active_sequence)!, tracks = seq.tracks.filter((t) => t.clips.some((c) => c.source.type === "text")), pick = tracks.find((t) => /caption|subtitle/i.test(t.name) && !t.hidden) ?? tracks.find((t) => !t.hidden) ?? tracks[0], [id, setId] = useState(""), t = tracks.find((t) => t.id === id) ?? pick;
  const [to, setTo] = useState<string>(app().settings.translate_to ?? "ta"), [both, setBoth] = useState(false), busy = useRunning("translate"), pro = useApp((s) => s.providers).filter((x) => x.connected), by = useApp((s) => s.settings.translate_with) ?? "", use = pro.find((x) => x.id === by), mcp = !!useApp((s) => s.settings.mcp), name = lib.languages.find((l) => l[0] === to)?.[1] ?? to;
  if (!t) return <Empty title="Make captions first" pic="translate">Then they can be put in another language, with the same timing.</Empty>;
  const go = () => { const f = () => task("translate_captions", { language: to, track: t.id, both, provider: use?.id ?? "" }); use ? withConsent(f, use.id) : f(); };
  return <><Section title="Translate captions"><Example id="translate" alt="The same caption in English and in Tamil" />{tracks.length > 1 && <Row label="From"><Select label="Captions to translate" value={t.id} options={tracks.map((t) => [t.id, t.name])} onChange={setId} /></Row>}
      <Row label="Into"><Select label="Language" value={to} options={lib.languages.map(([k, n, o]) => [k, n === o ? n : `${n}  ${o}`])} onChange={(v) => { setTo(v); setting("translate_to", v); }} /></Row><Row label="Show both" hint="The new language sits above the first"><Toggle label="Show both languages" on={both} onChange={setBoth} /></Row>
      {pro.length > 0 && <Row label="With"><Select label="Translate with" value={use?.id ?? ""} options={[["", `This ${PC}`], ...pro.map((x) => [x.id, x.name] as [string, string])]} onChange={(v) => setting("translate_with", v)} /></Row>}
      <Btn kind="main" disabled={busy || (!use && !lib.translator)} onClick={go}><Languages size={13} />{busy ? "Translating…" : `Translate to ${name}`}</Btn>{use && <p className="mute">Only the caption text goes to {use.name}, with your key. It is billed to you.</p>}</Section><Translator always />
    <Section title="With Claude, through KEO MCP" open={false}><p className="mute">{mcp ? "Send this to the AI app that is connected to KEO Studio. The captions appear here when it is done." : "Turn on KEO MCP and connect Claude or another AI app. It can then translate for you."}</p>{mcp ? <><pre className="code">{`Translate the captions in KEO Studio to ${name}${both ? " and keep both languages" : ""}.`}</pre><Btn onClick={() => own(`Translate the captions in KEO Studio to ${name}${both ? " and keep both languages" : ""}.`)}><Copy size={12} />Copy</Btn></> : <div className="chips"><Btn onClick={() => put({ tab: "ai", leftOpen: true })}>Open KEO MCP</Btn><Btn kind="quiet" onClick={() => openSettings("connections")}>Connect a provider</Btn></div>}</Section>
    <p className="mute pad">The captions you have are hidden, not removed. Show them again with the eye on their track.</p></>;
}
let last: "add" | "captions" | "transcript" | "translate" | "lines" = "add";
let turn: ((v: typeof last) => void) | null = null;
export function TextPanel() {
  const lib = useApp((s) => s.lib)!, [tab, set] = useState(last), go = (v: typeof last) => { last = v; set(v); };
  useEffect(() => { turn = set; return () => { turn = null; }; }, []);
  return <><header className="ph"><h2>Text</h2></header><Tabs tabs={[["add", "Add"], ["captions", "Captions"], ["transcript", "Transcript"], ["translate", "Translate"], ["lines", "Lines"]]} value={tab} onChange={go} />
    {tab === "add" ? <Library key="add" kind="text" title="Text" bare wide items={lib.texts} /> : <div className="scrolly">{tab === "captions" ? <><Section title="From speech"><CaptionTool /></Section>
      <Section title="From a file"><p className="mute">Subtitle files (SRT) keep their own timing.</p><Btn onClick={async () => { const [f] = await pickFiles("Import subtitles", [{ name: "SubRip", extensions: ["srt"] }]); if (f && (await act("srt_import", { path: f }))) go("lines"); }}><Upload size={13} />Import SRT…</Btn></Section></> : tab === "transcript" ? <Transcript /> : tab === "translate" ? <Translate /> : <Section title="Lines"><Lines /></Section>}</div>}</>;
}
export const openCaptions = (tab: typeof last = "captions") => { last = tab; turn?.(tab); put({ tab: "text", leftOpen: true }); };
