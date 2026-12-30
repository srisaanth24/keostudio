import { ArrowRight, Check, CornerDownLeft, MousePointerClick, Plus, SendHorizontal, Sparkles, Undo2, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { keyText } from "./api";
import { aboutJob, asks, bare, ideas, job, type Job } from "./ask";
import { about, again, answer, inLibrary, keysFor, related, say, STARTERS, topic, where, type Found, type Topic } from "./guide";
import { act, app, failed, place, project, put, useApp } from "./hooks";
import { Btn, cx, Icon } from "./ui";

/** Draws a ring around a button for a moment. */
export function point(at?: string) {
  if (!at) return false; const el = [...document.querySelectorAll<HTMLElement>(at)].find((e) => e.offsetParent !== null || e.getClientRects().length); if (!el) return false;
  el.scrollIntoView({ block: "nearest", inline: "nearest" }); const b = el.getBoundingClientRect(), r = document.createElement("div"); r.className = "ring"; Object.assign(r.style, { left: b.left - 5 + "px", top: b.top - 5 + "px", width: b.width + 10 + "px", height: b.height + 10 + "px" }); document.body.append(r); setTimeout(() => r.remove(), 3200); return true;
}
export const showTopic = (t: Topic) => { t.show?.(); setTimeout(() => point(t.at), 160); };
const text = (s: string) => keyText(say(s));
/** One answer: what it is, where it is, how to do it, and what the open project says about it. */
export const Answer = ({ t, book }: { t: Topic; book?: boolean }) => { const at = where(t), found = t.check?.(); return <>{!book && <p><b>{t.name}.</b> {text(t.what)}</p>}{found && !!project() && <ul className="found">{found.map((f) => <li key={f}>{f}</li>)}</ul>}{at && <p className="spot"><b>Where:</b> {at}</p>}{t.steps && <ol>{t.steps.map((s) => <li key={s}>{text(s)}</li>)}</ol>}{(t.at || t.show) && !!project() && <Btn onClick={() => showTopic(t)}>Show me<ArrowRight size={12} /></Btn>}</>; };
type Turn = { q: string; t: Topic | null; more: Topic[]; lib: Found[]; keys: { name: string; key?: string }[]; job?: Job | null; /** The job was done, and the project's revision after it. */ done?: boolean; rev?: number };
const reply = (q: string): Turn => {
  const keys = keysFor(q), j = keys.length ? null : job(q), own = j && topic(aboutJob(j) ?? ""), l = own ? [own, ...(asks(q) ? answer(q) : [])] : answer(q), t = keys.length ? null : l[0] ?? null, near = t ? related(t) : [];
  return { q, keys, t: j && !asks(q) && !bare(q) ? null : t, more: [...new Set([...(own && !asks(q) && !bare(q) ? [own] : []), ...near, ...l.slice(t ? 1 : 0)])].filter((x) => x !== t || (!!own && !asks(q) && !bare(q))).slice(0, 4), lib: keys.length || (j && !asks(q)) ? [] : inLibrary(q), job: j };
};
// Kept while the app is open, so closing the guide does not lose the conversation.
let talk: Turn[] = [];
/** Knows every tool, does simple jobs, and says what goes well with them. It works from what is written into the app, so nothing is sent anywhere. */
export function Helper() {
  const [q, setQ] = useState(""), [turns, setTurns] = useState(talk), end = useRef<HTMLDivElement>(null), [aim, setAim] = useState(false), [seen, setSeen] = useState<Topic | null>(null), [pick, setPick] = useState(-1), connected = useApp((s) => s.providers.some((p) => p.connected)), name = useApp((s) => (s.providers.find((p) => p.id === s.settings.provider) ?? s.providers.find((p) => p.connected))?.name ?? "the AI"), revision = useApp((s) => s.st?.revision), sel = useApp((s) => s.sel), box = useRef<HTMLDivElement>(null);
  useEffect(() => { box.current?.querySelector("input")?.focus(); }, []);
  useEffect(() => {
    if (!aim) return; let last: HTMLElement | null = null; document.body.classList.add("asking");
    const mark = (el: HTMLElement | null) => { if (el === last) return; last?.classList.remove("asked"); el?.classList.add("asked"); last = el; };
    const move = (e: PointerEvent) => { const a = about(e.target as HTMLElement); mark(a?.el ?? null); if (a) setSeen(a.topic); }, stop = (e: Event) => { if ((e.target as HTMLElement).closest(".helper")) return; e.preventDefault(); e.stopPropagation(); if (e.type === "click") { mark(null); setAim(false); } }, key = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); mark(null); setAim(false); } }, kinds = ["pointerdown", "pointerup", "click", "dblclick", "contextmenu"];
    addEventListener("pointermove", move, true); kinds.forEach((k) => addEventListener(k, stop, true)); addEventListener("keydown", key, true);
    return () => { mark(null); document.body.classList.remove("asking"); removeEventListener("pointermove", move, true); kinds.forEach((k) => removeEventListener(k, stop, true)); removeEventListener("keydown", key, true); };
  }, [aim]);
  /** Hands the question to the connected AI, with the words already typed. */
  const online = (words: string) => put({ right: "ai", rightOpen: true, aiMode: asks(words) ? "assist" : "edit", aiText: words, helper: false });
  const keep = (l: Turn[]) => { talk = l.slice(-30); setTurns(talk); };
  const run = async (i: number, l = talk) => { const t = l[i]; if (!t.job || t.job.miss) return; const before = failed.times; await t.job.run(); const n = [...talk], at = n.indexOf(t); if (at < 0) return; n[at] = failed.times > before ? { ...t, job: { ...t.job, miss: failed.why } } : { ...t, done: true, rev: app().st?.revision }; keep(n); };
  const say1 = (t: Topic) => keep([...talk, { q: t.name, t, more: related(t), lib: [], keys: [] }]);
  const ask1 = (s: string) => {
    const x = s.trim(); if (!x) return; setQ(""); setPick(-1); setSeen(null); const last = [...talk].reverse().find((t) => t.t)?.t;
    if (last && again(x)) { showTopic(last); return; }
    keep([...talk, reply(x)]); if (talk.at(-1)!.job && !asks(x) && !bare(x)) void run(talk.length - 1);
  };
  // While typing: what Enter will do, and the questions that begin like this one.
  const can = useMemo(() => (q.trim().length > 2 && !asks(q) ? job(q) : null), [q, sel]), close = useMemo(() => { const own = can && topic(aboutJob(can) ?? ""); return q.trim().length > 1 ? [...new Set([...(own ? [own] : []), ...answer(q)])].slice(0, can ? 3 : 4) : []; }, [q, can]), next = useMemo(() => ideas().map(topic).filter((t): t is Topic => !!t), [sel, turns.length, revision]);
  useEffect(() => { end.current?.scrollIntoView({ block: "nearest" }); }, [turns]);
  return <div className="helper" ref={box} role="dialog" aria-label="Ask KEO" onKeyDown={(e) => { if (e.key === "Escape") put({ helper: false }); e.stopPropagation(); }}><header><b>Ask KEO</b>{turns.length > 0 && <Btn kind="quiet" onClick={() => { talk = []; setTurns([]); }}>Clear</Btn>}<Btn kind="quiet" className={cx(aim && "on")} title="Then point at any button to read what it does" onClick={() => setAim(!aim)}><MousePointerClick size={12} />What is this?</Btn><Icon label="Close Ask KEO" onClick={() => put({ helper: false })}><X size={13} /></Icon></header>
    <div className="answers" aria-live="polite">
      {!turns.length && !seen && !aim && <><p className="mute">Ask a question, or say what to do. Answers come from KEO Studio itself, so nothing leaves this computer.</p>{STARTERS.map((s) => <button key={s} className="ask" onClick={() => { setQ(s); box.current?.querySelector("input")?.focus(); }}>{s}</button>)}
        {next.length > 0 && <div className="reply next"><div className="more"><p className="mute">{sel.length === 1 ? "For the selected clip:" : "Good next steps:"}</p>{next.map((m) => <button key={m.name} onClick={() => say1(m)}>{m.name}</button>)}</div></div>}</>}
      {turns.map((t, i) => <div key={i} className="turn" ref={i === turns.length - 1 ? end : undefined}><p className="mine">{t.q}</p><div className="reply">
        {t.job && <div className="job">{t.done ? <p className="did"><Check size={13} />{t.job.name}</p> : t.job.miss ? <p>{t.job.name}: {t.job.miss}</p> : <p>I can do this for you:</p>}{!t.done && !t.job.miss && <Btn kind="main" onClick={() => run(i)}>{t.job.name}</Btn>}{t.job.miss && !t.done && <Btn onClick={() => { const n = [...talk]; n[i] = reply(t.q); keep(n); if (n[i].job && !n[i].job!.miss) void run(i); }}>Try again</Btn>}{t.done && t.job.undo && t.rev === revision && <Btn kind="quiet" onClick={() => act("undo")}><Undo2 size={12} />Undo</Btn>}</div>}
        {t.keys.length > 0 && <><p>{t.keys.length > 1 ? "These are the closest:" : "Here it is:"}</p><ul>{t.keys.map((k) => <li key={k.name}>{k.name}{k.key ? <kbd>{k.key}</kbd> : <i>no key yet</i>}</li>)}</ul><Btn onClick={() => put({ modal: { kind: "keys" } })}>Change keys…</Btn></>}
        {t.t && <Answer t={t.t} />}
        {t.lib.length > 0 && <div className="lib"><p className="mute">In the library:</p>{t.lib.map((x) => <button key={x.kind + x.id} title={`Add ${x.name}. It is in ${x.place}.`} onClick={() => place({ kind: x.kind, id: x.id, label: x.name })}><Plus size={11} />{x.name}<small>{x.place}</small></button>)}</div>}
        {!t.t && !t.job && !t.keys.length && !t.lib.length && <><p>I do not know that one. Name the thing you are looking for, such as captions, shake or volume, or open the guide book.</p><Btn onClick={() => put({ modal: { kind: "help", page: "book" } })}>Guide book</Btn></>}
        {t.more.length > 0 && <div className="more"><p className="mute">{t.t || t.job ? "Related:" : "Did you mean:"}</p>{t.more.map((m) => <button key={m.name} onClick={() => say1(m)}>{m.name}</button>)}</div>}
        {connected && i === turns.length - 1 && !t.done && <button className="link" onClick={() => online(t.q)}><Sparkles size={11} />Ask {name}</button>}
      </div></div>)}
      {aim && !seen && <p className="mute">Point at anything. Click, or press Esc, to stop.</p>}{seen && <div className="reply"><Answer t={seen} /></div>}</div>
    {(can || close.length > 0) && <div className="guess" role="listbox" aria-label="Suggestions">{can && <button role="option" aria-selected={pick < 0} className={cx("do", pick < 0 && "on")} onClick={() => ask1(q)}><CornerDownLeft size={12} />{can.name}</button>}{close.map((t, i) => <button key={t.name} role="option" aria-selected={pick === i} className={cx(pick === i && "on")} onClick={() => { setQ(""); setPick(-1); say1(t); }}>{t.name}</button>)}</div>}
    <form onSubmit={(e) => { e.preventDefault(); if (pick >= 0 && close[pick]) { say1(close[pick]); setQ(""); setPick(-1); } else ask1(q); }}><input aria-label="Ask KEO" placeholder="Ask, or say what to do…" value={q} onChange={(e) => { setQ(e.target.value); setPick(-1); }} onKeyDown={(e) => { if (!close.length || (e.key !== "ArrowDown" && e.key !== "ArrowUp")) return; e.preventDefault(); setPick(Math.max(-1, Math.min(close.length - 1, pick + (e.key === "ArrowDown" ? 1 : -1)))); }} /><Icon label="Ask" disabled={!q.trim()} onClick={() => ask1(q)}><SendHorizontal size={14} /></Icon></form></div>;
}
