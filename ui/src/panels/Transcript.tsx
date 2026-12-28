import { Check, ClipboardCopy, FileDown, Pencil, Scissors, SkipForward, Wand2 } from "lucide-react";
import { memo, useEffect, useMemo, useRef, useState } from "react";
import { call, pickSave } from "../api";
import { act, app, fail, now, rate, seek, setting, task, toast, useApp, usePlay } from "../hooks";
import { touch } from "../Preview";
import { clock } from "../types";
import { Btn, cx, Empty, Icon, menu, Num, Row, Search, Section, Select, Toggle } from "../ui";
import { Better, SPOKEN } from "./Speech";

/** Index in the file, text, first and last frame on the timeline. */
type Word = [number, string, number, number];
type Part = { clip: string; media: string; name: string; language: string; start: number; end: number; words: Word[] };
type View = { parts: Part[]; todo: [string, string][]; small_model: boolean };
type Flat = { media: string; i: number; text: string; a: number; b: number; part: number };
const FILLER = new Set(["um", "umm", "uh", "uhh", "uhm", "erm", "er", "ah", "ahh", "hmm", "hm", "mm", "mhm", "ஆ", "ம்", "உம்", "ம்ம்", "அஹ்", "ஹ்ம்", "உம", "उम", "उम्म", "हम्म", "अं", "आ", "अम्म", "ऊं"]);
const bare = (s: string) => s.toLowerCase().replace(/[.,!?…।"'“”‘’()\-:;]/g, "");
/** Where a cut should start and end: half way into the pause on each side, so no letter is clipped. */
const around = (w: Flat[], a: number, b: number): [number, number] => {
  const p = w[a - 1], n = w[b + 1], x = w[a], y = w[b], pad = Math.round(rate() * 0.12);
  const from = p && p.part === x.part ? Math.max(Math.round((p.b + x.a) / 2), x.a - pad) : x.a, to = n && n.part === y.part ? Math.max(y.b, n.a - Math.min(pad, Math.round((n.a - y.b) / 2))) : y.b;
  return [Math.min(from, x.a), Math.max(to, x.b, from + 1)];
};
const cut = (ranges: [number, number][], label: string) => act("transcript_cut", { ranges, label });

/** Paragraphs are drawn once; the words of the moment and the chosen words are marked without drawing them again. */
const Para = memo(function Para({ words, from, time, hits }: { words: Flat[]; from: number; time: string; hits: Set<number> }) {
  return <div className="para"><button className="stamp" data-w={from}>{time}</button><p>{words.map((w, n) => <span key={n} data-w={from + n} className={cx(hits.has(from + n) && "hit", FILLER.has(bare(w.text)) && "filler")}>{w.text} </span>)}</p></div>;
});

export function Transcript() {
  const rev = useApp((s) => (s.st?.open ? s.st.revision : 0)), running = useApp((s) => s.status?.tasks.find((t) => t.kind === "transcript" && t.state === "running")), done = useApp((s) => s.status?.tasks.filter((t) => t.kind === "transcript" && t.state === "done").length ?? 0);
  const [v, setV] = useState<View | null>(null), [lang, setLang] = useState<string>(app().settings.spoken ?? ""), [q, setQ] = useState(""), [sel, setSel] = useState<[number, number] | null>(null), [fixing, setFixing] = useState<number | null>(null), [pause, setPause] = useState(0.8), [follow, setFollow] = useState(true), box = useRef<HTMLDivElement>(null), at = useRef(-1), down = useRef<number | null>(null), [hit, setHit] = useState(0);
  const load = () => call<View>("transcript").then(setV).catch(fail);
  useEffect(() => { load(); }, [rev, done]);
  const words = useMemo<Flat[]>(() => (v?.parts ?? []).flatMap((p, part) => p.words.map(([i, text, a, b]) => ({ media: p.media, i, text, a, b, part }))).sort((x, y) => x.a - y.a), [v]);
  useEffect(() => { setSel(null); setFixing(null); at.current = -1; }, [words]);
  const r = rate();
  const paras = useMemo(() => { const o: number[] = []; for (let i = 0; i < words.length; i++) { const p = words[i - 1]; if (!p || words[i].part !== p.part || words[i].a - p.b > r * 1.2 || (i - o[o.length - 1] > 28 && /[.?!।]$/.test(p.text)) || i - o[o.length - 1] > 60) o.push(i); } return o; }, [words, r]);
  const hits = useMemo(() => { const n = bare(q.trim()).split(/\s+/).filter(Boolean), o: number[] = []; if (n.length) for (let i = 0; i + n.length <= words.length; i++) if (n.every((x, k) => (k < n.length - 1 ? bare(words[i + k].text) === x : bare(words[i + k].text).startsWith(x)) || (n.length === 1 && bare(words[i].text).includes(x)))) o.push(i); return o; }, [q, words]);
  const hitset = useMemo(() => { const n = q.trim().split(/\s+/).length; return new Set(hits.flatMap((h) => Array.from({ length: n }, (_, k) => h + k))); }, [hits]);
  const el = (i: number) => box.current?.querySelector<HTMLElement>(`p [data-w="${i}"]`);
  // The word being said, followed without redrawing the page.
  useEffect(() => {
    const go = (f: number, playing: boolean) => { let lo = 0, hi = words.length; while (lo < hi) { const m = (lo + hi) >> 1; if (words[m].a <= f) lo = m + 1; else hi = m; } const i = lo - 1, k = i >= 0 && f < words[i].b + r ? i : -1; if (k === at.current) return; el(at.current)?.classList.remove("now"); at.current = k; const e = el(k); if (!e) return; e.classList.add("now"); if (playing && follow) e.scrollIntoView({ block: "nearest" }); };
    go(now(), false); return usePlay.subscribe((s) => go(s.frame, s.playing));
  }, [words, follow, r]);
  useEffect(() => { const s = box.current; if (!s) return; s.querySelectorAll(".pick").forEach((e) => e.classList.remove("pick")); if (sel) for (let i = sel[0]; i <= sel[1]; i++) el(i)?.classList.add("pick"); }, [sel, paras, fixing]);
  const goto = (i: number) => { touch(); seek(words[i].a); };
  const word = (e: React.PointerEvent | React.MouseEvent) => { const d = (e.target as HTMLElement).closest<HTMLElement>("[data-w]")?.dataset.w; return d === undefined ? null : +d; };
  const press = (e: React.PointerEvent) => { if (e.button) return; const i = word(e); if (i === null) return setSel(null); box.current?.focus({ preventScroll: true }); if (e.shiftKey && sel) return setSel([Math.min(sel[0], i), Math.max(sel[1], i)]); down.current = i; setSel([i, i]); goto(i); };
  const drag = (e: React.PointerEvent) => { if (down.current === null) return; const i = word(e); if (i === null) return; const d = down.current; setSel((s) => { const n: [number, number] = [Math.min(d, i), Math.max(d, i)]; return s && s[0] === n[0] && s[1] === n[1] ? s : n; }); };
  useEffect(() => { const up = () => { down.current = null; }; addEventListener("pointerup", up); return () => removeEventListener("pointerup", up); }, []);
  const remove = () => { if (sel) cut([around(words, sel[0], sel[1])], sel[0] === sel[1] ? `Cut "${words[sel[0]].text}"` : `Cut ${sel[1] - sel[0] + 1} words`); };
  const text = (a = 0, b = words.length - 1) => words.slice(a, b + 1).map((w, i) => (i && w.a - words[a + i - 1].b > r * 1.5 ? "\n\n" : i ? " " : "") + w.text).join("");
  const copy = () => navigator.clipboard.writeText(sel && sel[1] > sel[0] ? text(sel[0], sel[1]) : text()).then(() => toast("Copied", "good"), () => toast("It could not be copied", "error"));
  const keys = (e: React.KeyboardEvent) => { if (fixing !== null) return; const m = e.metaKey || e.ctrlKey; if (!sel) return; if (e.key === "Backspace" || e.key === "Delete") { remove(); } else if (m && e.key === "c") copy(); else if (e.key === "Enter") setFixing(sel[0]); else if (e.key === "ArrowRight" || e.key === "ArrowLeft") { const d = e.key === "ArrowRight" ? 1 : -1, i = Math.max(0, Math.min(words.length - 1, (d > 0 ? sel[1] : sel[0]) + d)); setSel(e.shiftKey ? [Math.min(sel[0], i), Math.max(sel[1], i)] : [i, i]); goto(i); } else if (e.key === "Escape") setSel(null); else return; e.preventDefault(); e.stopPropagation(); };
  const fix = async (t: string) => { const w = words[fixing!]; setFixing(null); if (t.trim() === w.text) return; try { await call("transcript_fix", { media: w.media, index: w.i, text: t }); load(); } catch (e) { fail(e); } };
  const next = (d = 1) => { if (!hits.length) return; const n = (hit + d + hits.length) % hits.length; setHit(n); goto(hits[n]); setSel([hits[n], hits[n]]); el(hits[n])?.scrollIntoView({ block: "center" }); };
  const fillers = words.flatMap((w, i) => (FILLER.has(bare(w.text)) ? [i] : [])), gaps = words.flatMap((w, i): [number, number][] => { const n = words[i + 1], room = Math.round(r * 0.15); return n && n.part === w.part && n.a - w.b > pause * r ? [[w.b + room, n.a - room]] : []; });
  const make = (more: object = {}) => task("transcript_make", { language: lang || undefined, ...more });
  const pick = <Row label="Spoken language"><Select label="Spoken language" value={lang} options={SPOKEN} onChange={(x) => { setLang(x); setting("spoken", x); }} /></Row>;
  if (!v) return null;
  const busy = !!running;
  if (!words.length) return <><Section title="Transcript"><p className="mute">Turns the speech on your timeline into text. Then you can find any sentence, jump to it, and cut the video by deleting words. It runs on this computer.</p>{pick}<Better lang={lang} /><Btn kind="main" disabled={busy || (!v.todo.length && !v.parts.length)} onClick={() => make({ again: !v.todo.length })}><Wand2 size={13} />{busy ? `Listening… ${Math.round(running!.progress * 100)}%` : "Write the transcript"}</Btn></Section>{!v.todo.length && !busy && <Empty title={v.parts.length ? "No speech was found" : "No speech on the timeline"}>{v.parts.length ? "Check the spoken language and try again." : "Add a video or a recording with someone talking."}</Empty>}</>;
  return <div className="script">
    {!!v.todo.length && <div className="note"><span>{v.todo.length === 1 ? `${v.todo[0][1]} is not written down yet.` : `${v.todo.length} files are not written down yet.`}</span><Btn disabled={busy} onClick={() => make()}>{busy ? `Listening… ${Math.round(running!.progress * 100)}%` : "Write them down"}</Btn></div>}
    {v.small_model && <Better lang="ta" />}
    <div className="find"><Search value={q} onChange={(x) => { setQ(x); setHit(0); }} placeholder="Find words" />{q.trim() && <button className="count" title="Go to the next one" onClick={() => next()}>{hits.length ? `${hit + 1} of ${hits.length}` : "None"}</button>}{!!hits.length && <Icon label="Next match" onClick={() => next()}><SkipForward size={13} /></Icon>}</div>
    <div className="words" ref={box} tabIndex={0} role="textbox" aria-readonly aria-label="Transcript" onPointerDown={press} onPointerMove={drag} onDoubleClick={(e) => { const i = word(e); if (i !== null) setFixing(i); }} onKeyDown={keys} onContextMenu={(e) => { const i = word(e); if (i === null) return; if (!sel || i < sel[0] || i > sel[1]) setSel([i, i]); const s: [number, number] = sel && i >= sel[0] && i <= sel[1] ? sel : [i, i]; menu(e, [{ label: "Cut from the video", key: "Del", run: () => cut([around(words, s[0], s[1])], "Cut from the transcript") }, { label: "Correct the word", key: "Enter", run: () => setFixing(i) }, null, { label: "Mark as range", run: () => useApp.setState({ range: [words[s[0]].a, words[s[1]].b] }) }, { label: "Copy", run: () => navigator.clipboard.writeText(text(s[0], s[1])) }]); }}>
      {paras.map((p, n) => <Para key={`${p}:${words[p].media}:${words[p].i}`} from={p} words={words.slice(p, paras[n + 1] ?? words.length)} time={clock(words[p].a / r)} hits={hitset} />)}</div>
    {fixing !== null && words[fixing] && <form className="fixword" onSubmit={(e) => { e.preventDefault(); fix((e.currentTarget.elements[0] as HTMLInputElement).value); }}><input autoFocus aria-label="Correct the word" defaultValue={words[fixing].text} onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Escape") setFixing(null); }} /><Btn kind="main" type="submit"><Check size={13} />Save</Btn></form>}
    <div className="chips bar"><Btn kind="main" disabled={!sel} onClick={remove} title="Takes the chosen words out of the video"><Scissors size={13} />Cut words</Btn><Btn disabled={!sel} onClick={() => setFixing(sel![0])}><Pencil size={13} />Correct</Btn><Btn onClick={copy}><ClipboardCopy size={13} />Copy</Btn><Btn onClick={async () => { const f = await pickSave("Save transcript", "Transcript.txt", [{ name: "Text", extensions: ["txt"] }, { name: "Subtitles", extensions: ["srt"] }]); if (f) call("transcript_save", { path: f }).then(() => toast("Transcript saved", "good")).catch(fail); }}><FileDown size={13} />Save…</Btn></div>
    <Section title="Clean up the talk"><Row label="Filler words" hint="um, uh, hmm and their Tamil and Hindi versions"><Btn disabled={!fillers.length} onClick={() => cut(fillers.map((i) => around(words, i, i)), "Cut filler words")}>{fillers.length ? `Cut ${fillers.length}` : "None found"}</Btn></Row><Row label="Pauses longer than"><Num label="Pauses longer than" value={pause} min={0.3} max={10} step={0.1} digits={1} unit=" s" onChange={setPause} /></Row><Btn disabled={!gaps.length} onClick={() => cut(gaps, "Cut pauses")}>{gaps.length ? `Cut ${gaps.length} ${gaps.length === 1 ? "pause" : "pauses"} (${(gaps.reduce((s, g) => s + g[1] - g[0], 0) / r).toFixed(1)} s)` : "No long pauses"}</Btn></Section>
    <Section title="Use it"><div className="chips"><Btn onClick={() => act("transcript_captions", { style: app().settings.caption_style ?? "caption_box", words: app().settings.caption_words, letters: app().settings.caption_letters })}>Make captions from it</Btn><Btn disabled={busy} onClick={() => make({ again: true })}>{busy ? "Listening…" : "Listen again"}</Btn></div>{pick}<Row label="Follow while playing"><Toggle label="Follow while playing" on={follow} onChange={setFollow} /></Row></Section></div>;
}
