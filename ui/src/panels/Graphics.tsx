import { ArrowLeft, Plus, X } from "lucide-react";
import { useState } from "react";
import { app, edit, now, place, put, rate, toast, useApp } from "../hooks";
import { Picks } from "../Picks";
import { nice } from "../types";
import { Btn, Color, Icon, Pic, Row, Section, Slider, Tabs, Text } from "../ui";
import { Library } from "./Panel";

let last: "shapes" | "emoji" | "back" | "graphics" = "shapes";
let turn: ((v: typeof last, id?: string) => void) | null = null;
/** Opens this panel on a page, for Ask KEO. */
export const showGraphics = (v: typeof last = "graphics") => { last = v; turn?.(v); };
const kept = new Map<string, { lines: string[]; color: string; seconds: number }>();
/** Its words and colour, before it is added. Afterwards every part is an ordinary title or element. */
function Fill({ id, back }: { id: string; back: () => void }) {
  const g = useApp((s) => s.lib!.graphics).find((g) => g.id === id)!, start = kept.get(id) ?? { lines: g.lines.map((l) => l[1]), color: "#ffd60a", seconds: g.seconds };
  const [v, set0] = useState(start), set = (o: Partial<typeof v>) => { const n = { ...v, ...o }; kept.set(id, n); set0(n); }, line = (i: number, t: string) => set({ lines: v.lines.map((x, k) => (k === i ? t : x)) });
  const add = () => place({ kind: "graphic", id, label: g.name, graphic: { lines: v.lines, color: v.color, duration: Math.max(2, Math.round(v.seconds * rate())) } });
  return <div className="scrolly"><div className="fill"><button className="link" onClick={back}><ArrowLeft size={12} />All motion graphics</button><Pic strip="text" args={{ kind: "graphic", id }} /><p className="mute">{g.about}.</p></div>
    <Section title={g.name}>{v.lines.map((t, i) => <Row key={i} label={g.lines[i]?.[0] ?? `Line ${i + 1}`}><Text area={/\n/.test(g.lines[i]?.[1] ?? "")} label={g.lines[i]?.[0] ?? `Line ${i + 1}`} value={t} live={(t) => line(i, t)} onCommit={(t) => line(i, t)} />{g.more && v.lines.length > 1 && <Icon label="Remove this line" onClick={() => set({ lines: v.lines.filter((_, k) => k !== i) })}><X size={12} /></Icon>}</Row>)}
      {g.more && v.lines.length < 8 && <Btn kind="quiet" onClick={() => set({ lines: [...v.lines, id === "bars" ? "New 50" : "New line"] })}><Plus size={12} />Add a line</Btn>}
      <Row label="Colour"><Color label="Colour" value={v.color} onChange={(c) => c && set({ color: c })} /></Row><Row label="Length"><Slider label="Length" value={v.seconds} min={1} max={30} digits={1} unit=" s" home={g.seconds} onChange={(s) => set({ seconds: s })} /></Row>
      <Btn kind="main" onClick={add}><Plus size={13} />Add at the playhead</Btn><p className="mute">Every part stays an ordinary title or element, so you can change its font, place and animation afterwards. Charts and lists open with a double click.</p></Section></div>;
}
const EMOJI: [string, string][] = [["Faces", "😀 😂 🤣 😊 😍 🥰 😘 😎 🤩 🥳 🤔 🤯 😱 😭 😢 😡 🥺 😴 🤫 🙄 😏 😇 🤗 🤪 😬 🤤 🫡 😤"], ["Hands and people", "👍 👎 👏 🙌 🙏 👋 ✌️ 🤞 👌 🤝 💪 👆 👇 👈 👉 ☝️ 🫶 ✍️ 👀 🧠 🏃 💃 🧘 👑"], ["Hearts and signs", "❤️ 🧡 💛 💚 💙 💜 🖤 🤍 💔 💯 ✅ ❌ ❗ ❓ ⚠️ 💥 🔥 ✨ ⭐ 💫 💬 💤 🔔 📌"], ["Things", "🎬 🎥 📸 🎤 🎧 🎵 🎮 💻 📱 💡 📚 ✏️ 📈 📉 💰 💎 🎁 🏆 🥇 🚀 ⏰ 🔑 🔒 🛒"], ["Food, animals and nature", "🍕 🍔 🍟 🍜 🍛 🍦 🎂 ☕ 🍎 🥑 🐶 🐱 🦁 🐼 🦋 🌸 🌹 🌳 🌞 🌙 🌈 ⛄ 🌊 🌍"], ["Travel", "✈️ 🚗 🚲 🚆 🚢 🏠 🏖️ ⛰️ 🏙️ 🗺️ 🎡 ⛺"]];
/** Emoji drawn by this computer's own emoji font, as large titles. */
function Emoji() {
  const add = async (e: string) => { const v = await edit([{ operation: "add_text", start: now(), duration: Math.max(1, Math.round(rate() * (app().settings.title_seconds ?? 4))), text: { content: e, font: "Helvetica Neue", size: 220, weight: 400, animation_in: "word_pop", animation_frames: 10 } }], `Add ${e}`); const id = v?.created?.at(-1); if (id) put({ sel: [id], right: "props" }); };
  return <div className="scrolly">{EMOJI.map(([n, l]) => <Section key={n} title={n}><div className="emos">{l.split(" ").map((e) => <button key={e} type="button" aria-label={`Add ${e}`} onClick={() => add(e)}>{e}</button>)}</div></Section>)}</div>;
}
const COLOURS: [string, string][] = [["#000000", "Black"], ["#ffffff", "White"], ["#6b7280", "Grey"], ["#1f2937", "Slate"], ["#ff2136", "Red"], ["#ff7a00", "Orange"], ["#ffd60a", "Yellow"], ["#23c16b", "Green"], ["#00b8a9", "Teal"], ["#22d3ee", "Sky"], ["#0a84ff", "Blue"], ["#3730a3", "Indigo"], ["#7c5cff", "Violet"], ["#ff4d8d", "Pink"], ["#f3e7c4", "Paper"], ["#00ff00", "Green screen"]];
/** One colour, or a moving scene, over the whole frame. */
function Backgrounds() {
  const lib = useApp((s) => s.lib)!, [own, setOwn] = useState("#334155");
  const add = async (color: string, name: string) => { const v = await edit([{ operation: "add_solid", start: now(), duration: Math.round(rate() * 5), color }], `Add ${name}`); const id = v?.created?.at(-1); if (id) { put({ sel: [id], right: "props" }); toast("Added on top. Drag it below your video to use it as a background.", "info"); } };
  return <div className="scrolly"><Section title="Colours"><Picks cols={4} list={COLOURS.map(([k, name]) => ({ id: k, name, label: `Add ${name}`, art: <em className="dot4" style={{ background: k }} />, run: () => { add(k, name); } }))} /><Row label="Your colour"><Color label="Your colour" value={own} onChange={(v) => v && setOwn(v)} /><Btn onClick={() => add(own, "Your colour")}>Add</Btn></Row></Section>
    <Section title="Plain backgrounds"><Picks cols={4} list={lib.backdrops.map((s) => ({ id: s, name: nice(s), label: `Add ${nice(s)}`, art: <Pic args={{ kind: "scene", id: s }} />, run: () => { place({ kind: "scene", id: s, label: nice(s) }); } }))} /></Section>
    <Section title="Moving scenes"><Picks cols={4} list={lib.scenes.map((s) => ({ id: s, name: nice(s), label: `Add ${nice(s)}`, art: <Pic args={{ kind: "scene", id: s }} />, run: () => { place({ kind: "scene", id: s, label: nice(s) }); } }))} /></Section></div>;
}
export function Elements() {
  const lib = useApp((s) => s.lib)!, [tab, set] = useState(last), [id, setId] = useState<string | null>(null), go = (v: typeof last) => { last = v; set(v); setId(null); }; turn = go;
  return <><header className="ph"><h2>Elements</h2></header><Tabs tabs={[["shapes", "Objects"], ["emoji", "Emoji"], ["back", "Backgrounds"], ["graphics", "Motion graphics"]]} value={tab} onChange={go} />
    {tab === "shapes" ? <Library key="s" bare kind="element" title="Objects" items={lib.elements} /> : tab === "emoji" ? <Emoji /> : tab === "back" ? <Backgrounds /> : id ? <Fill key={id} id={id} back={() => setId(null)} /> : <Library key="g" bare wide kind="graphic" title="Motion graphics" items={lib.graphics.map((g) => ({ ...g, description: g.about }))} pick={setId} />}</>;
}
