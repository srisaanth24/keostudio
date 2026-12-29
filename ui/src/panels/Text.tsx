import { Copy, Languages, Plus, Replace, Trash2, Upload } from "lucide-react";
import { useEffect, useState } from "react";
import { call, PC, pickFiles } from "../api";
import { act, app, edit, fail, openSettings, ownStyles, place, put, seek, setting, task, toast, useApp, usePlay, useProject } from "../hooks";
import { withConsent } from "../Assistant";
import { addText, touch } from "../Preview";
import { timecode, type Clip } from "../types";
import { Btn, cx, Empty, Example, Icon, Row, Section, Select, Tabs, Text, Toggle } from "../ui";
import { Library } from "./Panel";
import { CaptionTool } from "./Mcp";
import { Translator } from "./Speech";
import { Transcript } from "./Transcript";

const useRunning = (kind: string) => !!useApp((s) => s.status?.tasks.some((t) => t.kind === kind && t.state === "running"));
/** Styles saved from a title or caption. A click adds a title that looks the same. */
function Own() {
  const looks = useApp((s) => s.settings.looks), own = ownStyles(looks);
  if (!own.length) return null;
  const drop = (x: { id: string; name: string }) => put({ modal: { kind: "confirm", title: `Delete ${x.name}?`, text: "Titles and captions that already use this style keep it.", yes: "Delete", run: () => call("look_delete", { id: x.id }).then((looks) => put({ settings: { ...app().settings, looks } })).catch(fail) } });
  return <div className="ownstyles" aria-label="Your styles"><b>Your styles</b>{own.map(({ id, name, text: t }) => <span key={id}><button title={`Add ${name}`} onClick={() => place({ kind: "text", id, label: name })} style={{ fontFamily: `"${t.font}"`, fontWeight: t.weight, fontStyle: t.italic ? "italic" : undefined, textTransform: t.uppercase ? "uppercase" : undefined, color: t.color, background: t.background ?? undefined, WebkitTextStroke: t.stroke_width > 0 ? `.6px ${t.stroke_color}` : undefined }}>{name}</button><Icon label={`Delete ${name}`} onClick={() => drop({ id, name })}><Trash2 size={11} /></Icon></span>)}</div>;
}
type Line = Clip & { source: { type: "text"; text: any } };
/** Correct a word everywhere at once. Shows each line first, and leaves the timing and look alone. */
function Fix({ list }: { list: Line[] }) {
  const [a, setA] = useState(""), [b, setB] = useState(""), [whole, setWhole] = useState(true), [exact, setExact] = useState(false), [skip, setSkip] = useState<string[]>([]);
  const esc = a.trim().replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace(/\s+/g, "\\s+"), L = "[\\p{L}\\p{M}\\p{N}]", N = "[^\\p{L}\\p{M}\\p{N}]";
  // Word edges are worked out from letters and vowel signs, so Tamil and Hindi words are whole words too.
  const re = esc ? new RegExp(whole ? `(^|${N})(${esc})(?!${L})` : `()(${esc})`, exact ? "gu" : "giu") : null, swap = (t: string) => t.replace(re!, (_, x) => x + b.trim()).replace(/ {2,}/g, " ").trim();
  const hits = re ? list.map((c) => ({ c, from: c.source.text.content as string, to: swap(c.source.text.content) })).filter((h) => h.to !== h.from) : [], go = hits.filter((h) => !skip.includes(h.c.id)), gone = go.filter((h) => !h.to);
  const run = async () => { const r = await edit([...go.filter((h) => h.to).map((h) => ({ operation: "set_text", clip_id: h.c.id, text: { content: h.to } })), ...(gone.length ? [{ operation: "remove_clips", clip_ids: gone.map((h) => h.c.id) }] : [])], `Replace in ${go.length} ${go.length === 1 ? "caption" : "captions"}`); if (r) { toast(`${go.length} ${go.length === 1 ? "line" : "lines"} changed. Undo brings them back.`, "good"); setSkip([]); } };
  return <div className="fixer"><Row label="Find"><Text label="Find" placeholder="Word or phrase" value={a} live={(v) => { setA(v); setSkip([]); }} onCommit={setA} /></Row><Row label="Replace with"><Text label="Replace with" placeholder="Empty removes it" value={b} live={setB} onCommit={setB} /></Row><Row label="Whole words"><Toggle label="Whole words only" on={whole} onChange={setWhole} /></Row><Row label="Match capitals"><Toggle label="Match capitals" on={exact} onChange={setExact} /></Row>
    {a.trim() && !hits.length && <p className="mute">{re && list.some((c) => { re.lastIndex = 0; return re.test(c.source.text.content); }) ? "These lines already read like that." : "No line has this."}</p>}
    {hits.length > 0 && <ul>{hits.slice(0, 200).map(({ c, from, to }) => <li key={c.id}><label><input type="checkbox" checked={!skip.includes(c.id)} onChange={(e) => setSkip(e.target.checked ? skip.filter((x) => x !== c.id) : [...skip, c.id])} /><span><s>{from}</s><b>{to || "Line is removed"}</b></span></label></li>)}</ul>}{hits.length > 200 && <p className="mute">And {hits.length - 200} more.</p>}
    <Btn kind="main" disabled={!go.length} onClick={run}>{go.length ? `Replace in ${go.length} ${go.length === 1 ? "line" : "lines"}` : "Replace"}</Btn></div>;
}
/** Every line of a caption track, to read, correct and jump between. */
function Lines() {
  const p = useProject()!, lib = useApp((s) => s.lib)!, sel = useApp((s) => s.sel), seq = p.sequences.find((s) => s.id === p.active_sequence)!;
  const tracks = seq.tracks.filter((t) => t.clips.some((c) => c.source.type === "text")), [id, setId] = useState(""), t = tracks.find((t) => t.id === id) ?? tracks.find((t) => /caption|subtitle/i.test(t.name)) ?? tracks.at(-1), [style, setStyle] = useState(""), [fix, setFix] = useState(false), own = ownStyles(useApp((s) => s.settings.looks));
  const list = (t?.clips ?? []).filter((c) => c.source.type === "text") as Line[], here = usePlay((s) => list.find((c) => s.frame >= c.start && s.frame < c.start + c.duration)?.id);
  if (!t) return <Empty title="No captions yet">Write them from speech in Auto captions, import a subtitle file, or add a title.</Empty>;
  const dress = (k: string) => { setStyle(k); const x = [...own, ...lib.texts].find((x) => x.id === k); if (!x) return; const { content: _, ...text } = x.text; edit(list.map((c) => ({ operation: "set_text", clip_id: c.id, text })), `Style ${list.length} captions`); };
  return <>{tracks.length > 1 && <Row label="Track"><Select label="Caption track" value={t.id} options={tracks.map((t) => [t.id, t.name])} onChange={setId} /></Row>}
    <Row label="Style for all"><Select label="Style for all captions" value={style} options={[["", "Choose a style"], ...[...own, ...lib.texts].map((x) => [x.id, x.name] as [string, string])]} onChange={dress} /></Row>
    {t.locked ? <p className="note">This track is locked.</p> : <Btn className={cx(fix && "on")} onClick={() => setFix(!fix)}><Replace size={13} />Find and replace</Btn>}{fix && !t.locked && <Fix list={list} />}<fieldset disabled={t.locked} className="lines">{list.map((c) => <div key={c.id} className={cx(here === c.id && "here", sel.includes(c.id) && "on")}><button title="Go to this line" onClick={() => { touch(); seek(c.start); put({ sel: [c.id], clipTab: "text", right: "props" }); }}>{timecode(c.start, p.settings.fps).slice(3)}</button><Text label={`Caption at ${timecode(c.start, p.settings.fps)}`} value={c.source.text.content} onCommit={(v) => edit([{ operation: "set_text", clip_id: c.id, text: { content: v } }], "Change caption")} /><Icon label="Delete this line" onClick={() => edit([{ operation: "remove_clips", clip_ids: [c.id] }], "Delete caption")}><Trash2 size={12} /></Icon></div>)}</fieldset>
    <div className="chips"><Btn onClick={() => put({ modal: { kind: "srt", id: t.id } })}>Save as SRT…</Btn><Btn title="For video on a website" onClick={() => put({ modal: { kind: "srt", id: t.id, web: true } })}>Save as VTT…</Btn></div></>;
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
/** The four things people start with. A click adds one and puts the cursor in it. */
const Start = () => <div className="starttext"><Btn kind="main" onClick={() => addText()}><Plus size={14} />Add text</Btn><div>{([["heading", "Heading", 800], ["subheading", "Subheading", 600], ["body", "Body text", 400], ["list", "• List", 500]] as const).map(([id, name, w]) => <button key={id} type="button" style={{ fontWeight: w }} onClick={() => addText(id)}>{name}</button>)}</div></div>;
let last: "add" | "captions" | "transcript" | "translate" | "lines" = "add";
let turn: ((v: typeof last) => void) | null = null;
export function TextPanel() {
  const lib = useApp((s) => s.lib)!, [tab, set] = useState(last), go = (v: typeof last) => { last = v; set(v); };
  useEffect(() => { turn = set; return () => { turn = null; }; }, []);
  return <><header className="ph"><h2>Text</h2></header><Tabs tabs={[["add", "Add"], ["captions", "Captions"], ["transcript", "Transcript"], ["translate", "Translate"], ["lines", "Lines"]]} value={tab} onChange={go} />
    {tab === "add" ? <Library key="add" kind="text" title="Text" bare wide items={lib.texts} top={<><Start /><Own /></>} /> : <div className="scrolly">{tab === "captions" ? <><Section title="From speech"><CaptionTool /></Section>
      <Section title="From a file"><p className="mute">Subtitle files (SRT) keep their own timing.</p><Btn onClick={async () => { const [f] = await pickFiles("Import subtitles", [{ name: "SubRip", extensions: ["srt"] }]); if (f && (await act("srt_import", { path: f }))) go("lines"); }}><Upload size={13} />Import SRT…</Btn></Section></> : tab === "transcript" ? <Transcript /> : tab === "translate" ? <Translate /> : <Section title="Lines"><Lines /></Section>}</div>}</>;
}
export const openCaptions = (tab: typeof last = "captions") => { last = tab; turn?.(tab); put({ tab: "text", leftOpen: true }); };
