import { CircleHelp, FilePlus2, Pause, Play, Plus, Scissors, ScissorsLineDashed, Volume2, VolumeX, X, ZoomIn, ZoomOut } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { app, edit, length, put, seek, setting, toast, useApp, usePlay, useProject, type Placed } from "../../../store";
import { usePinch } from "../../../gestures";
import { onPixels, sourcePixels, volume } from "../../../Preview";
import { filmstrip } from "../../../Timeline";
import { clock, type Media } from "../../../types";
import { Btn, cx, Icon, Modal, Row, Select, Toggle } from "../../../ui";
import { closeSource, openSource, playSource, seekSource, srcFps, srcTime, stepSource, toTimeline } from "../services";

type Part = [number, number];
type How = "whole" | "trim" | "part";
const HOW: [How, string, string, typeof Scissors][] = [["part", "Use only a part", "Pick one or more moments. The rest stays out.", ScissorsLineDashed], ["trim", "Trim the start and end", "Cut off what you don't need at both ends.", Scissors], ["whole", "Add it as it is", "The whole video goes on the timeline.", FilePlus2]];
/** 75, 1:15, 1:15.5 and 0:01:15 all mean the same kind of thing. */
const readTime = (s: string) => { const p = s.trim().split(":").map(Number); return !s.trim() || p.length > 3 || p.some((n) => !isFinite(n) || n < 0) ? null : p.reduce((a, n) => a * 60 + n, 0); };
const show = (t: number) => `${Math.floor(t / 60)}:${(Math.floor((t % 60) * 10 + 1e-6) / 10).toFixed(1).padStart(4, "0")}`;
function Time({ label, value, set }: { label: string; value: number; set: (t: number) => void }) {
  const [t, setT] = useState<string | null>(null), done = () => { const v = t === null ? null : readTime(t); if (v !== null) set(v); setT(null); };
  return <label className="ptime"><span>{label}</span><input className="text" aria-label={label} value={t ?? show(value)} onFocus={(e) => { setT(show(value)); const i = e.target; requestAnimationFrame(() => i.select()); }} onChange={(e) => setT(e.target.value)} onBlur={done} onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Enter") e.currentTarget.blur(); if (e.key === "Escape") { setT(null); requestAnimationFrame(() => (document.activeElement as HTMLElement)?.blur()); } }} /></label>;
}
/** The whole video as small pictures. Handles set where a part starts and ends, a click moves the player there. */
function Film({ m, parts, on, whole, setOn, move, at }: { m: Media; parts: Part[]; on: number; whole: boolean; setOn: (i: number) => void; move: (i: number, p: Part, end: 0 | 1 | null) => void; at: number }) {
  const box = useRef<HTMLDivElement>(null), cv = useRef<HTMLCanvasElement>(null), [view, setView] = useState<Part>([0, m.duration]), [w, setW] = useState(600), span = view[1] - view[0], x = (t: number) => ((t - view[0]) / span) * w, least = 1 / Math.max(1, m.fps || 30);
  useEffect(() => { const o = new ResizeObserver(([e]) => setW(Math.max(50, e.contentRect.width))); o.observe(box.current!); return () => o.disconnect(); }, []);
  useEffect(() => { setView([0, m.duration]); }, [m.id]);
  const look = (a: number, s: number) => { const n = Math.max(Math.min(1, m.duration), Math.min(m.duration, s)), b = Math.max(0, Math.min(m.duration - n, a)); setView([b, b + n]); };
  const zoom = (by: number, px?: number) => { const b = box.current!.getBoundingClientRect(), k = px === undefined ? Math.max(0, Math.min(1, (at - view[0]) / span)) : (px - b.left) / b.width, t = view[0] + k * span; look(t - (k * span) / by, span / by); };
  usePinch(box, (by, px) => zoom(by, px), (e) => { const d = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY; if (span < m.duration) { e.preventDefault(); look(view[0] + (d / w) * span, span); } });
  // While it plays, the view goes along.
  useEffect(() => { if (at > view[1] || at < view[0]) look(at - span * 0.1, span); }, [at]);
  useEffect(() => {
    let live = true; const c = cv.current!, d = Math.min(2, devicePixelRatio), h = 58; c.width = w * d; c.height = h * d; const g = c.getContext("2d")!; g.scale(d, d); g.fillStyle = "#0006"; g.fillRect(0, 0, w, h);
    filmstrip(m).then((s) => { if (!live) return; const tw = Math.max(30, h * (s.w / s.h)); for (let px = 0; px < w; px += tw) { const i = Math.max(0, Math.min(s.count - 1, Math.round((view[0] + ((px + tw / 2) / w) * span) / s.interval))); g.drawImage(s.img, i * s.w, 0, s.w, s.h, px, 0, tw, h); } }).catch(() => {});
    return () => { live = false; };
  }, [m.id, w, view[0], view[1]]);
  const time = (e: { clientX: number }) => { const b = box.current!.getBoundingClientRect(); return Math.max(0, Math.min(m.duration, view[0] + ((e.clientX - b.left) / b.width) * span)); };
  const hold = (e: React.PointerEvent, f: (q: { clientX: number }) => void) => { if (e.button) return; e.preventDefault(); e.stopPropagation(); const up = () => { removeEventListener("pointermove", f as any); removeEventListener("pointerup", up); }; addEventListener("pointermove", f as any); addEventListener("pointerup", up); };
  const grab = (e: React.PointerEvent, i: number, end: 0 | 1) => { setOn(i); hold(e, (q) => { const t = time(q), p = [...parts[i]] as Part; p[end] = end ? Math.max(p[0] + least, t) : Math.min(p[1] - least, t); move(i, p, end); }); };
  const slide = (e: React.PointerEvent, i: number) => { setOn(i); const t0 = time(e), [a, b] = parts[i]; let far = false; const x0 = e.clientX; hold(e, (q) => { if (!far && Math.abs(q.clientX - x0) < 4) return; far = true; const d = Math.max(-a, Math.min(m.duration - b, time(q) - t0)); move(i, [a + d, b + d], null); }); seekSource(t0); };
  return <><div className={cx("pfilm", whole && "whole")} ref={box} onPointerDown={(e) => { const go = (q: { clientX: number }) => seekSource(time(q)); go(e); hold(e, go); }}><canvas ref={cv} style={{ width: "100%", height: 58 }} />
    {!whole && parts.map((p, i) => { const a = x(p[0]), b = x(p[1]); const l = Math.max(-1, a), r = Math.min(w + 1, b); return b < -8 || a > w + 8 ? null : <div key={i} className={cx("pbox", i === on && "on")} style={{ left: l, width: Math.max(2, r - l) }} onPointerDown={(e) => slide(e, i)}>{a > -9 && <i className="pend" role="slider" aria-label={`Start of part ${i + 1}`} aria-valuenow={p[0]} tabIndex={-1} onPointerDown={(e) => grab(e, i, 0)} />}{parts.length > 1 && <b>{i + 1}</b>}{b < w + 9 && <i className="pend r" role="slider" aria-label={`End of part ${i + 1}`} aria-valuenow={p[1]} tabIndex={-1} onPointerDown={(e) => grab(e, i, 1)} />}</div>; })}
    <u style={{ left: Math.max(0, Math.min(w, x(at))) }} /></div>
    <div className="pzoom"><time>{clock(view[0])}</time><span className="grow" /><Icon label="See more of the video" disabled={span >= m.duration - 1e-6} onClick={() => zoom(1 / 1.8)}><ZoomOut size={13} /></Icon><Icon label="Look closer, for exact cuts" disabled={span <= 1.01} onClick={() => zoom(1.8)}><ZoomIn size={13} /></Icon><span className="grow" /><time>{clock(view[1])}</time></div></>;
}
export type Fresh = { ids: string[]; others: string[]; start?: number; track?: string };
/** What happens with a video that was just imported: a part of it, its middle, or all of it. */
export function AddVideo({ m: q }: { m: Fresh }) {
  const p = useProject()!, list = useMemo(() => q.ids.filter((i) => p.media.some((m) => m.id === i)), []), [n, setN] = useState(0), m = p.media.find((x) => x.id === list[n]), empty = !length(p), first = useRef(empty);
  const [how, setHow] = useState<How>("part"), [parts, setParts] = useState<Part[]>([]), [on, setOn] = useState(0), [trim, setTrim] = useState<Part>([0, 0]), [where, setWhere] = useState<"end" | "here" | "drop">(q.start !== undefined && !empty ? "drop" : "end"), [shape, setShape] = useState(true), [busy, setBusy] = useState(false), saved = useRef<Placed[]>([]), want = useRef<[number, number] | null>(null);
  const src = useApp((s) => s.source), live = src?.media === m?.id ? src : null, frame = usePlay((s) => s.at), playing = usePlay((s) => s.playing) && !!live, at = live ? srcTime(live, frame) : 0, vol = useApp((s) => s.settings.volume) ?? 1, again = useApp((s) => s.settings.video_ask !== false), cv = useRef<HTMLCanvasElement>(null), stop = useRef<number | null>(null);
  useEffect(() => { if (!m) return; const d = m.duration; setParts([m.marks ? [m.marks[0], m.marks[1]] : [0, Math.min(d, Math.max(1, d / 3))]]); setTrim([0, d]); setOn(0); void openSource(m.id); }, [m?.id]);
  useEffect(() => { const draw = () => { const c = cv.current, x = sourcePixels; if (!c || !x) return; if (c.width !== x.width || c.height !== x.height) { c.width = x.width; c.height = x.height; } c.getContext("2d")!.putImageData(x, 0, 0); }; draw(); return onPixels(draw); }, []);
  // A part that is being played stops at its end.
  useEffect(() => { if (playing && stop.current !== null && at >= stop.current) { stop.current = null; void playSource(false); } if (!playing) stop.current = null; }, [at, playing]);
  const leave = async () => { put({ modal: null }); await closeSource(); put({ watch: null }); };
  const now = how === "trim" ? [trim] : parts, cur = now[how === "trim" ? 0 : on] ?? now[0];
  const change = (i: number, v: Part) => { if (how === "trim") setTrim(v); else setParts((l) => l.map((x, k) => (k === i ? v : x))); };
  const set = (end: 0 | 1, t: number) => { if (!m || how === "whole" || !cur) return; const f = 1 / Math.max(1, m.fps || 30), v = [...cur] as Part, s = Math.max(0, Math.min(m.duration, t)); v[end] = s; if (v[1] - v[0] < f) { if (end) v[0] = Math.max(0, s - f); else v[1] = Math.min(m.duration, s + f); } change(on, v); };
  const run = (part?: Part) => { if (playing) return void playSource(false); if (part) { stop.current = part[1]; seekSource(part[0]).then(() => playSource(true)); } else void playSource(true); };
  const add = () => { if (!m) return; const len = Math.max(0.5, Math.min(m.duration, m.duration / 6)), over = parts.find((r) => at >= r[0] - 0.05 && at < r[1] + 0.05), a = Math.min(Math.max(0, m.duration - len), over ? over[1] : at); setParts([...parts, [a, a + len]]); setOn(parts.length); seekSource(a); };
  const drop = (i: number) => { setParts(parts.filter((_, k) => k !== i)); setOn(Math.max(0, i - 1)); };
  useEffect(() => { const f = (e: KeyboardEvent) => {
    const t = e.target as HTMLElement; if (t.closest?.("input,select")) return; const k = e.key.toLowerCase(); if (e.metaKey || e.ctrlKey || e.altKey) return;
    if (k === " ") run(); else if (k === "i") set(0, at); else if (k === "o") set(1, at + 1 / Math.max(1, m?.fps || 30)); else if (k === "arrowleft") stepSource(e.shiftKey ? -(live ? srcFps(live) : 30) : -1); else if (k === "arrowright") stepSource(e.shiftKey ? (live ? srcFps(live) : 30) : 1); else if (k === "n" && how === "part") add(); else return;
    e.preventDefault(); e.stopPropagation();
  }; addEventListener("keydown", f, true); return () => removeEventListener("keydown", f, true); });
  if (!m) return null;
  const more = list.length - n - 1, items = (): Placed[] => (how === "whole" ? [{ media: m.id, range: null }] : (how === "trim" && trim[0] <= 0 && trim[1] >= m.duration ? [{ media: m.id, range: null }] : now.map((r) => ({ media: m.id, range: r }))));
  /** Upright and square videos get a project of their own shape, as long as nothing has been edited yet. */
  const [W, H] = [p.settings.width, p.settings.height], ratio = (m.width || W) / (m.height || H), odd = first.current && !saved.current.length && Math.abs(Math.log(ratio / (W / H))) > 0.03, short = Math.min(W, H), even = (v: number) => Math.round(v / 2) * 2, size: [number, number] = ratio >= 1 ? [even(short * ratio), short] : [short, even(short / ratio)];
  const place = async (l: Placed[]) => {
    setBusy(true);
    if (!l.length) return leave();
    const s = want.current ?? (odd && shape ? size : null); if (s) await edit([{ operation: "set_project", width: s[0], height: s[1] }], "Match the project to the video");
    const cur = app().st!.project!, seq = cur.sequences.find((s) => s.id === cur.active_sequence)!, main = seq.tracks.find((t) => t.kind === "video" && !t.locked && t.clips.length), end = main ? Math.max(...main.clips.map((c) => c.start + c.duration)) : 0;
    const o = where === "end" ? { start: end, track: main?.id } : where === "drop" ? { start: q.start, track: q.track } : { start: usePlay.getState().frame, insert: true };
    await leave(); await toTimeline([...l, ...q.others.map((i) => ({ media: i, range: null }))], o);
    const c = app().st?.project?.sequences.flatMap((s) => s.tracks.flatMap((t) => t.clips)).find((c) => c.id === app().sel[0]); if (c) seek(c.start);
    if (first.current) setTimeout(() => dispatchEvent(new Event("keo-fit")), 80);
  };
  const next = () => { if (odd && shape) want.current = size; saved.current = [...saved.current, ...items()]; if (more) setN(n + 1); else void place(saved.current); };
  const total = items().reduce((s, i) => s + (i.range ? i.range[1] - i.range[0] : m.duration), 0);
  return <Modal title={list.length > 1 ? `How do you want to use this video? (${n + 1} of ${list.length})` : "How do you want to use this video?"} wide onClose={leave} foot={<><Row label=""><Toggle label="Ask for every video" on={again} onChange={(v) => setting("video_ask", v)} /><span className="mute">Ask for every video</span></Row><span className="grow" />
      {more > 0 ? <Btn disabled={busy} title="This one as you set it, all the others whole" onClick={() => place([...saved.current, ...items(), ...list.slice(n + 1).map((i) => ({ media: i, range: null }))])}>Add the rest as they are</Btn> : null}
      <Btn disabled={busy} title="It is already in Media. Nothing goes on the timeline." onClick={() => { if (more) setN(n + 1); else if (saved.current.length) void place(saved.current); else { void leave(); toast("It is in Media, ready when you need it"); } }}>{more ? "Skip this one" : "Keep in Media only"}</Btn><Btn kind="main" autoFocus disabled={busy} onClick={next}>{more ? "Next video" : `Add ${clock(total)} to the timeline`}</Btn></>}>
    <div className="addvid"><div className="phow" role="radiogroup" aria-label="How to use the video">{HOW.map(([k, name, text, I]) => <button key={k} type="button" role="radio" aria-checked={how === k} className={cx(how === k && "on")} onClick={() => setHow(k)}><I size={18} /><b>{name}</b><span>{text}</span></button>)}</div>
      <div className="pview" onClick={() => run()}><canvas ref={cv} style={{ aspectRatio: `${m.width || 16}/${m.height || 9}` }} /><b className="pname1">{m.name}</b></div>
      <div className="pbar"><Icon label={playing ? "Pause (Space)" : "Play (Space)"} className="big" onClick={() => run()}>{playing ? <Pause size={15} fill="currentColor" /> : <Play size={15} fill="currentColor" />}</Icon><time>{show(at)} / {show(m.duration)}</time>{m.has_audio && <Icon label={vol > 0 ? "Mute" : "Unmute"} onClick={() => volume(vol > 0 ? 0 : 1)}>{vol > 0 ? <Volume2 size={13} /> : <VolumeX size={13} />}</Icon>}<span className="grow" />
        {how !== "whole" && cur && <><Btn kind="quiet" title="Start here (I)" onClick={() => set(0, at)}>Start here</Btn><Btn kind="quiet" title="End here (O)" onClick={() => set(1, at)}>End here</Btn><Btn kind="quiet" onClick={() => run(cur)}>Play {how === "trim" ? "what stays" : "this part"}</Btn></>}</div>
      <Film m={m} parts={now} on={how === "trim" ? 0 : on} whole={how === "whole"} setOn={(i) => how === "part" && setOn(i)} at={at} move={(i, v, end) => { change(i, v); seekSource(end === 1 ? Math.max(0, v[1] - 1 / Math.max(1, m.fps || 30)) : v[0]); }} />
      {how !== "whole" && cur && <div className="pparts">{how === "part" && parts.map((r, i) => <span key={i} className={cx("pchip", i === on && "on")}><button type="button" onClick={() => { setOn(i); seekSource(r[0]); }}>{i + 1}. {show(r[0])} to {show(r[1])}</button>{parts.length > 1 && <Icon label={`Remove part ${i + 1}`} onClick={() => drop(i)}><X size={11} /></Icon>}</span>)}{how === "part" && <Btn kind="quiet" title="Another part, from where the player stands (N)" onClick={add}><Plus size={12} />Another part</Btn>}<span className="grow" /><Time label="From" value={cur[0]} set={(t) => set(0, t)} /><Time label="To" value={cur[1]} set={(t) => set(1, t)} /></div>}
      <div className="pend2"><Row label="Put it"><Select label="Where it goes" value={where} options={[["end", empty ? "At the start" : "After the last clip"], ...(empty ? [] : [["here", "At the playhead"] as [string, string]]), ...(q.start !== undefined && !empty ? [["drop", "Where I dropped it"] as [string, string]] : [])]} onChange={(v) => setWhere(v as typeof where)} /></Row>{odd && <Row label="Shape" hint="So nothing is cut off and no black bars show"><Toggle label="Make the project the shape of this video" on={shape} onChange={setShape} /><span className="mute">Make the project {size[0]} × {size[1]}, like this video</span></Row>}</div>
      <p className="mute pnote"><CircleHelp size={12} />Your file is never changed. You can bring back anything you cut off by pulling the ends of the clip on the timeline.</p></div></Modal>;
}
