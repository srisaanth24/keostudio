import { ArrowLeft, Plus, X } from "lucide-react";
import { useState } from "react";
import { place, rate, useApp } from "../hooks";
import { Btn, Color, Icon, Pic, Row, Section, Slider, Tabs, Text } from "../ui";
import { Library } from "./Panel";

let last: "shapes" | "graphics" = "graphics";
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
export function Elements() {
  const lib = useApp((s) => s.lib)!, [tab, set] = useState(last), [id, setId] = useState<string | null>(null), go = (v: typeof last) => { last = v; set(v); setId(null); }; turn = go;
  return <><header className="ph"><h2>Elements</h2></header><Tabs tabs={[["graphics", "Motion graphics"], ["shapes", "Shapes and stickers"]]} value={tab} onChange={go} />
    {tab === "shapes" ? <Library key="s" bare kind="element" title="Elements" items={lib.elements} /> : id ? <Fill key={id} id={id} back={() => setId(null)} /> : <Library key="g" bare wide kind="graphic" title="Motion graphics" items={lib.graphics.map((g) => ({ ...g, description: g.about }))} pick={setId} />}</>;
}
