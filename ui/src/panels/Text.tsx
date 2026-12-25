import { Trash2, Upload } from "lucide-react";
import { useState } from "react";
import { pickFiles } from "../api";
import { act, edit, put, seek, useApp, usePlay, useProject } from "../hooks";
import { touch } from "../Preview";
import { timecode, type Clip } from "../types";
import { Btn, cx, Empty, Icon, Row, Section, Select, Tabs, Text } from "../ui";
import { Library } from "./Panel";
import { CaptionTool } from "./Mcp";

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
let last: "add" | "captions" | "lines" = "add";
export function TextPanel() {
  const lib = useApp((s) => s.lib)!, [tab, set] = useState(last), go = (v: typeof last) => { last = v; set(v); };
  return <><header className="ph"><h2>Text</h2></header><Tabs tabs={[["add", "Add text"], ["captions", "Captions"], ["lines", "Edit captions"]]} value={tab} onChange={go} />
    {tab === "add" ? <Library key="add" kind="text" title="Text" bare wide items={lib.texts} /> : <div className="scrolly">{tab === "captions" ? <><Section title="From speech"><CaptionTool /></Section>
      <Section title="From a file"><p className="mute">Subtitle files (SRT) keep their own timing.</p><Btn onClick={async () => { const [f] = await pickFiles("Import subtitles", [{ name: "SubRip", extensions: ["srt"] }]); if (f && (await act("srt_import", { path: f }))) go("lines"); }}><Upload size={13} />Import SRT…</Btn></Section></> : <Section title="Lines"><Lines /></Section>}</div>}</>;
}
export const openCaptions = (tab: typeof last = "captions") => { last = tab; put({ tab: "text", leftOpen: true }); };
