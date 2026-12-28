import { ArrowRight, MousePointerClick, Plus, SendHorizontal, Sparkles, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { keyText } from "./api";
import { about, again, answer, inLibrary, keysFor, say, STARTERS, where, type Found, type Topic } from "./guide";
import { app, place, put, useApp } from "./hooks";
import { Btn, cx, Icon } from "./ui";

/** Draws a ring around a button for a moment. */
export function point(at?: string) {
  if (!at) return false; const el = [...document.querySelectorAll<HTMLElement>(at)].find((e) => e.offsetParent !== null || e.getClientRects().length); if (!el) return false;
  el.scrollIntoView({ block: "nearest", inline: "nearest" }); const b = el.getBoundingClientRect(), r = document.createElement("div"); r.className = "ring"; Object.assign(r.style, { left: b.left - 5 + "px", top: b.top - 5 + "px", width: b.width + 10 + "px", height: b.height + 10 + "px" }); document.body.append(r); setTimeout(() => r.remove(), 3200); return true;
}
const show = (t: Topic) => { t.show?.(); setTimeout(() => point(t.at), 120); };
const text = (s: string) => keyText(say(s));
const Topic1 = ({ t }: { t: Topic }) => { const at = where(t); return <><p><b>{t.name}.</b> {text(t.what)}</p>{at && <p className="spot"><b>Where:</b> {at}</p>}{t.steps && <ol>{t.steps.map((s) => <li key={s}>{text(s)}</li>)}</ol>}{(t.at || t.show) && <Btn onClick={() => show(t)}>Show me<ArrowRight size={12} /></Btn>}</>; };
type Turn = { q: string; t: Topic | null; more: Topic[]; lib: Found[]; keys: { name: string; key?: string }[] };
const reply = (q: string): Turn => { const keys = keysFor(q), l = answer(q); return { q, keys, t: keys.length ? null : l[0] ?? null, more: keys.length ? l.slice(0, 2) : l.slice(1, 4), lib: keys.length ? [] : inLibrary(q) }; };
// Kept while the app is open, so closing the guide does not lose the conversation.
let talk: Turn[] = [];
/** A small guide that knows every tool. It works from what is written into the app, so nothing is sent anywhere. */
export function Helper() {
  const [q, setQ] = useState(""), [turns, setTurns] = useState(talk), end = useRef<HTMLDivElement>(null), [aim, setAim] = useState(false), [seen, setSeen] = useState<Topic | null>(null), connected = useApp((s) => s.providers.some((p) => p.connected)), box = useRef<HTMLDivElement>(null);
  useEffect(() => { box.current?.querySelector("input")?.focus(); }, []);
  useEffect(() => {
    if (!aim) return; let last: HTMLElement | null = null; document.body.classList.add("asking");
    const mark = (el: HTMLElement | null) => { if (el === last) return; last?.classList.remove("asked"); el?.classList.add("asked"); last = el; };
    const move = (e: PointerEvent) => { const a = about(e.target as HTMLElement); mark(a?.el ?? null); if (a) setSeen(a.topic); }, stop = (e: Event) => { if ((e.target as HTMLElement).closest(".helper")) return; e.preventDefault(); e.stopPropagation(); if (e.type === "click") { mark(null); setAim(false); } }, key = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); mark(null); setAim(false); } }, kinds = ["pointerdown", "pointerup", "click", "dblclick", "contextmenu"];
    addEventListener("pointermove", move, true); kinds.forEach((k) => addEventListener(k, stop, true)); addEventListener("keydown", key, true);
    return () => { mark(null); document.body.classList.remove("asking"); removeEventListener("pointermove", move, true); kinds.forEach((k) => removeEventListener(k, stop, true)); removeEventListener("keydown", key, true); };
  }, [aim]);
  const ask = () => { put({ right: "ai", rightOpen: true, aiMode: "assist", helper: false }); };
  const ask1 = (s: string) => {
    const x = s.trim(); if (!x) return; setQ(""); setSeen(null); const last = [...talk].reverse().find((t) => t.t)?.t;
    if (last && again(x)) { show(last); return; }
    talk = [...talk, reply(x)].slice(-30); setTurns(talk);
  };
  useEffect(() => { end.current?.scrollIntoView({ block: "nearest" }); }, [turns]);
  return <div className="helper" ref={box} role="dialog" aria-label="Ask KEO" onKeyDown={(e) => { if (e.key === "Escape") put({ helper: false }); e.stopPropagation(); }}><header><b>Ask KEO</b>{turns.length > 0 && <Btn kind="quiet" onClick={() => { talk = []; setTurns([]); }}>Clear</Btn>}<Btn kind="quiet" className={cx(aim && "on")} title="Then point at any button to read what it does" onClick={() => setAim(!aim)}><MousePointerClick size={12} />What is this?</Btn><Icon label="Close Ask KEO" onClick={() => put({ helper: false })}><X size={13} /></Icon></header>
    <div className="answers" aria-live="polite">
      {!turns.length && !seen && !aim && <><p className="mute">Ask where something is or how to do it. The answer comes from KEO Studio itself, so nothing leaves this computer.</p>{STARTERS.map((s) => <button key={s} className="ask" onClick={() => ask1(s)}>{s}</button>)}</>}
      {turns.map((t, i) => <div key={i} className="turn" ref={i === turns.length - 1 ? end : undefined}><p className="mine">{t.q}</p><div className="reply">
        {t.keys.length > 0 && <><p>{t.keys.length > 1 ? "These are the closest:" : "Here it is:"}</p><ul>{t.keys.map((k) => <li key={k.name}>{k.name}{k.key ? <kbd>{k.key}</kbd> : <i>no key yet</i>}</li>)}</ul><Btn onClick={() => put({ modal: { kind: "keys" } })}>Change keys…</Btn></>}
        {t.t && <Topic1 t={t.t} />}
        {t.lib.length > 0 && <div className="lib"><p className="mute">In the library:</p>{t.lib.map((x) => <button key={x.kind + x.id} title={`Add ${x.name}. It is in ${x.place}.`} onClick={() => place({ kind: x.kind, id: x.id, label: x.name })}><Plus size={11} />{x.name}<small>{x.place}</small></button>)}</div>}
        {!t.t && !t.keys.length && !t.lib.length && <p>I could not find that. Name the thing you are looking for, such as captions, shake or volume.</p>}
        {t.more.length > 0 && <div className="more"><p className="mute">Did you mean:</p>{t.more.map((m) => <button key={m.name} onClick={() => { talk = [...talk, { q: m.name, t: m, more: [], lib: [], keys: [] }].slice(-30); setTurns(talk); }}>{m.name}</button>)}</div>}
      </div></div>)}
      {aim && !seen && <p className="mute">Point at anything. Click, or press Esc, to stop.</p>}{seen && <div className="reply"><Topic1 t={seen} /></div>}
      {turns.length > 0 && connected && <button className="link" onClick={ask}><Sparkles size={11} />Ask the AI assistant instead</button>}</div>
    <form onSubmit={(e) => { e.preventDefault(); ask1(q); }}><input aria-label="Ask KEO" placeholder="Ask in English, Tanglish or Hinglish…" value={q} onChange={(e) => setQ(e.target.value)} /><Icon label="Ask" disabled={!q.trim()} onClick={() => ask1(q)}><SendHorizontal size={14} /></Icon></form></div>;
}
export { app };
