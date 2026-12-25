import { ArrowRight, MousePointerClick, Sparkles, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { keyText } from "./api";
import { about, answer, STARTERS, type Topic } from "./guide";
import { app, put, useApp } from "./hooks";
import { Btn, cx, Icon, Search } from "./ui";

/** Draws a ring around a button for a moment. */
export function point(at?: string) {
  if (!at) return false; const el = [...document.querySelectorAll<HTMLElement>(at)].find((e) => e.offsetParent !== null || e.getClientRects().length); if (!el) return false;
  el.scrollIntoView({ block: "nearest", inline: "nearest" }); const b = el.getBoundingClientRect(), r = document.createElement("div"); r.className = "ring"; Object.assign(r.style, { left: b.left - 5 + "px", top: b.top - 5 + "px", width: b.width + 10 + "px", height: b.height + 10 + "px" }); document.body.append(r); setTimeout(() => r.remove(), 3200); return true;
}
const show = (t: Topic) => { t.show?.(); setTimeout(() => point(t.at), 120); };
const Answer = ({ t, open }: { t: Topic; open: boolean }) => { const [o, set] = useState(open); useEffect(() => set(open), [open, t]); return <article className={cx(o && "on")}><button onClick={() => set(!o)}><b>{t.name}</b><span>{keyText(t.what)}</span></button>{o && <>{t.steps && <ol>{t.steps.map((s) => <li key={s}>{keyText(s)}</li>)}</ol>}{(t.at || t.show) && <Btn onClick={() => show(t)}>Show me<ArrowRight size={12} /></Btn>}</>}</article>; };
/** A small guide that knows every tool. It works from what is written into the app, so nothing is sent anywhere. */
export function Helper() {
  const [q, setQ] = useState(""), [aim, setAim] = useState(false), [seen, setSeen] = useState<Topic | null>(null), found = q.trim() ? answer(q) : [], connected = useApp((s) => s.providers.some((p) => p.connected)), box = useRef<HTMLDivElement>(null);
  useEffect(() => { box.current?.querySelector("input")?.focus(); }, []);
  useEffect(() => {
    if (!aim) return; let last: HTMLElement | null = null; document.body.classList.add("asking");
    const mark = (el: HTMLElement | null) => { if (el === last) return; last?.classList.remove("asked"); el?.classList.add("asked"); last = el; };
    const move = (e: PointerEvent) => { const a = about(e.target as HTMLElement); mark(a?.el ?? null); if (a) setSeen(a.topic); }, stop = (e: Event) => { if ((e.target as HTMLElement).closest(".helper")) return; e.preventDefault(); e.stopPropagation(); if (e.type === "click") { mark(null); setAim(false); } }, key = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); mark(null); setAim(false); } }, kinds = ["pointerdown", "pointerup", "click", "dblclick", "contextmenu"];
    addEventListener("pointermove", move, true); kinds.forEach((k) => addEventListener(k, stop, true)); addEventListener("keydown", key, true);
    return () => { mark(null); document.body.classList.remove("asking"); removeEventListener("pointermove", move, true); kinds.forEach((k) => removeEventListener(k, stop, true)); removeEventListener("keydown", key, true); };
  }, [aim]);
  const ask = () => { put({ right: "ai", rightOpen: true, aiMode: "assist", helper: false }); };
  return <div className="helper" ref={box} role="dialog" aria-label="Guide" onKeyDown={(e) => { if (e.key === "Escape") put({ helper: false }); e.stopPropagation(); }}><header><b>Guide</b><Btn kind="quiet" className={cx(aim && "on")} title="Then point at any button to read what it does" onClick={() => { setQ(""); setAim(!aim); }}><MousePointerClick size={12} />What is this?</Btn><Icon label="Close the guide" onClick={() => put({ helper: false })}><X size={13} /></Icon></header>
    <Search value={q} onChange={(v) => { setQ(v); setSeen(null); }} placeholder="What do you want to do?" /><div className="answers">
      {aim && !seen && <p className="mute">Point at anything. Click, or press Esc, to stop.</p>}{seen && !q && <Answer t={seen} open />}
      {!q && !seen && !aim && STARTERS.map((s) => <button key={s} className="ask" onClick={() => setQ(s)}>{s}</button>)}
      {found.map((t, i) => <Answer key={t.name} t={t} open={i === 0} />)}{q.trim() && !found.length && <p className="mute">Nothing matches those words. Try naming the thing, such as "captions" or "shake".</p>}
      {q.trim() && connected && <button className="link" onClick={ask}><Sparkles size={11} />Ask the AI assistant instead</button>}</div></div>;
}
export { app };
