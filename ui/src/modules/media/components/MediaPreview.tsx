import { Camera, ChevronFirst, ChevronLast, Columns2, FastForward, Grid2x2, Image as Poster, Maximize2, Pause, Play, Repeat, Rewind, SkipBack, SkipForward, SquarePlay, StepBack, StepForward, Volume2, VolumeX, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { image, put, useApp, usePlay, useProject } from "../../../store";
import { timecode, type Media, type Viewed } from "../../../types";
import { Btn, Icon, menu, Select, Slider } from "../../../ui";
import { Wave } from "../../../panels/Wave";
import { act } from "../../../store";
import { capture, closeSource, here, mark, placed, playSource, saveSubclips, seekSource, setMarks, sourceOption, srcFps, srcTime, stepSource, toTimeline, replaceClip } from "../services";
import { moving, useEntry } from "../store";
import { volume } from "../../../Preview";

export type Look = { zoom: number; guides: string[]; compare: boolean };
export const GUIDES: [string, string][] = [["safe", "Safe areas"], ["thirds", "Thirds"], ["centre", "Centre cross"], ["16:9", "16:9 frame"], ["9:16", "9:16 frame"], ["1:1", "Square frame"], ["4:5", "4:5 frame"], ["2.39:1", "2.39:1 frame"]];
const speeds: [string, string][] = [["0.25", "0.25×"], ["0.5", "0.5×"], ["1", "1×"], ["1.5", "1.5×"], ["2", "2×"], ["4", "4×"], ["8", "8×"]];
export const useSource = (): { s: Viewed; m: Media } | null => { const s = useApp((s) => s.source), p = useProject(), m = p?.media.find((m) => m.id === s?.media); return s && m ? { s, m } : null; };

export function SourceHead({ s, m, look, set }: { s: Viewed; m: Media; look: Look; set: (l: Partial<Look>) => void }) {
  const full = useApp((s) => s.full), px = useEntry(m.id)?.proxy.state === "ready";
  return <header><span className="ab"><button onClick={closeSource}>Timeline</button><button className="on">Media</button></span><strong className="clip1" title={m.path}>{m.name}</strong><span className="grow" />
    {m.width > 0 && <Select label="Zoom" value={String(look.zoom)} options={[["0", "Fit"], ["0.5", "50%"], ["1", "Original size"], ["2", "200%"]]} onChange={(v) => { set({ zoom: +v }); sourceOption({ full: +v >= 1 }); }} />}
    {px && <Select label="Play from" value={s.proxy ? "p" : "o"} options={[["o", "Original"], ["p", "Proxy"]]} onChange={(v) => sourceOption({ proxy: v === "p" })} />}
    {px && <Icon label="Compare original and proxy" on={look.compare} onClick={() => set({ compare: !look.compare })}><Columns2 size={14} /></Icon>}
    {m.width > 0 && <><Icon label="Guides" on={look.guides.length > 0} onClick={(e) => menu(e, [...GUIDES.map(([k, l]) => ({ label: l, on: look.guides.includes(k), run: () => set({ guides: look.guides.includes(k) ? look.guides.filter((g) => g !== k) : [...look.guides, k] }) })), null, { label: "None", run: () => set({ guides: [] }) }])}><Grid2x2 size={14} /></Icon>
      <Icon label="Save this frame as a picture in Media" onClick={capture}><Camera size={14} /></Icon>{m.kind === "video" && <Icon label="Use this frame as the thumbnail" onClick={() => act("media_thumbframe", { media: m.id, seconds: here() })}><Poster size={14} /></Icon>}</>}
    <Icon label={full ? "Leave full view (Esc)" : "Full view (F)"} on={full} onClick={() => put({ full: !full })}><Maximize2 size={13} /></Icon><Icon label="Close and return to the timeline (Esc)" onClick={closeSource}><X size={14} /></Icon></header>;
}
export function SourceOverlay({ s, m, look, w, h }: { s: Viewed; m: Media; look: Look; w: number; h: number }) {
  const box = (r: number) => { const k = Math.min(w, h * r); return { width: k, height: k / r }; };
  return <div className="overlay guides">{m.kind === "audio" && <Wave args={{ media: m.id }} />}{look.guides.includes("safe") && <><i className="safe" style={{ inset: "5%" }} /><i className="safe" style={{ inset: "10%" }} /></>}{look.guides.includes("thirds") && <><i className="v" style={{ left: "33.33%" }} /><i className="v" style={{ left: "66.67%" }} /><i className="hz" style={{ top: "33.33%" }} /><i className="hz" style={{ top: "66.67%" }} /></>}{look.guides.includes("centre") && <><i className="v" style={{ left: "50%" }} /><i className="hz" style={{ top: "50%" }} /></>}
    {look.guides.filter((g) => g.includes(":")).map((g) => { const [a, b] = g.split(":").map(Number); return <i key={g} className="shape" data-name={g} style={box(a / b)} />; })}{look.compare && <Compare s={s} m={m} />}</div>;
}
/** The original on the left, the proxy on the right, at the same moment. */
function Compare({ s, m }: { s: Viewed; m: Media }) {
  const f = usePlay((x) => x.at), playing = usePlay((x) => x.playing), [at, setAt] = useState(50), [u, set] = useState<[string, string] | null>(null), el = useRef<HTMLDivElement>(null), t = Math.round(srcTime(s, f) * 100) / 100;
  useEffect(() => { if (playing) return; let on = true; const w = setTimeout(() => Promise.all([image("compare", { media: m.id, seconds: t, proxy: false }, m.path), image("compare", { media: m.id, seconds: t, proxy: true }, m.proxy ?? "")]).then((v) => on && set(v)).catch(() => {}), 120); return () => { on = false; clearTimeout(w); }; }, [t, playing, m.id]);
  const go = (e: React.PointerEvent) => { const b = el.current!.getBoundingClientRect(); setAt(Math.min(98, Math.max(2, ((e.clientX - b.left) / b.width) * 100))); };
  if (playing) return <p className="hint">Pause to compare</p>;
  return <div ref={el} className="compare" onPointerDown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); go(e); }} onPointerMove={(e) => e.buttons & 1 && go(e)}>{u && <><img src={u[1]} alt="Proxy" /><img src={u[0]} alt="Original" style={{ clipPath: `inset(0 ${100 - at}% 0 0)` }} /></>}<b style={{ left: at + "%" }} /><em>Original</em><em>Proxy</em></div>;
}
export function Bar({ s, m }: { s: Viewed; m: Media }) {
  const t = srcTime(s, usePlay((x) => x.at)), n = Math.max(1 / srcFps(s), m.duration), el = useRef<HTMLDivElement>(null), pc = (v: number) => `${Math.min(100, Math.max(0, (v / n) * 100))}%`;
  const at = (x: number) => { const b = el.current!.getBoundingClientRect(); return Math.min(n, Math.max(0, ((x - b.left) / b.width) * n)); };
  const edge = (i: 0 | 1) => (e: React.PointerEvent) => { e.stopPropagation(); const el = e.currentTarget as HTMLElement; el.setPointerCapture(e.pointerId); const go = (q: PointerEvent) => { const v: [number, number] = [...m.marks!]; v[i] = i ? Math.max(v[0] + 0.05, at(q.clientX)) : Math.min(v[1] - 0.05, at(q.clientX)); setMarks(m, v); seekSource(i ? v[1] - 1 / srcFps(s) : v[0]); }, up = () => { el.removeEventListener("pointermove", go); el.removeEventListener("pointerup", up); }; el.addEventListener("pointermove", go); el.addEventListener("pointerup", up); };
  return <div className="scrub src" ref={el} role="slider" aria-label="Position in the file" aria-valuemin={0} aria-valuemax={n} aria-valuenow={t} tabIndex={-1} onPointerDown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); seekSource(at(e.clientX)); }} onPointerMove={(e) => e.buttons & 1 && e.target === e.currentTarget && seekSource(at(e.clientX))}>
    {m.marks && <u style={{ left: pc(m.marks[0]), right: `calc(100% - ${pc(m.marks[1])})` }} />}<i style={{ width: pc(t) }} /><b style={{ left: pc(t) }} />{m.marks && <><s className="in" style={{ left: pc(m.marks[0]) }} title="In" onPointerDown={edge(0)} /><s className="out" style={{ left: pc(m.marks[1]) }} title="Out" onPointerDown={edge(1)} /></>}</div>;
}
export function SourceControls({ s, m }: { s: Viewed; m: Media }) {
  const frame = usePlay((x) => x.at), playing = usePlay((x) => x.playing), vol = useApp((x) => x.settings.volume) ?? 1, one = useApp((x) => x.sel.length === 1), [loop, setLoop] = useState(false), [speed, setSpeed] = useState("1"), move = moving(m), t = srcTime(s, frame), f = srcFps(s), len = m.marks ? m.marks[1] - m.marks[0] : m.duration;
  const go = (rate: number) => playSource(true, { rate, loop });
  return <>{move && <Bar s={s} m={m} />}
    <footer>{move ? <span className="clock" title={`${+f.toFixed(3)} frames per second`}><b>{timecode(Math.floor(t * f + 1e-3), s.fps)}</b> / {timecode(s.frames, s.fps)} · {+f.toFixed(2)} fps</span> : <span className="clock">{m.width}×{m.height}</span>}<span className="grow" />
      {move && <><Icon label="Go to start (Home)" onClick={() => seekSource(m.marks && t > m.marks[0] + 0.05 ? m.marks[0] : 0)}><ChevronFirst size={16} /></Icon><Icon label="Rewind (J)" on={playing && s.rate < 0} onClick={() => go(playing && s.rate < 0 ? Math.max(-8, s.rate * 2) : -2)}><Rewind size={14} /></Icon><Icon label="One frame back (←)" onClick={() => stepSource(-1)}><StepBack size={14} /></Icon>
        <Icon label={playing ? "Pause (Space)" : "Play (Space)"} className="big" onClick={() => (playing ? playSource(false) : go(+speed))}>{playing ? <Pause size={18} fill="currentColor" /> : <Play size={18} fill="currentColor" />}</Icon>
        <Icon label="One frame forward (→)" onClick={() => stepSource(1)}><StepForward size={14} /></Icon><Icon label="Fast forward (L)" on={playing && s.rate > 1} onClick={() => go(playing && s.rate >= 2 ? Math.min(8, s.rate * 2) : 2)}><FastForward size={14} /></Icon><Icon label="Go to end (End)" onClick={() => seekSource(m.duration)}><ChevronLast size={16} /></Icon>
        <Icon label="Loop" on={loop} onClick={() => { setLoop(!loop); if (playing) playSource(true, { rate: s.rate, loop: !loop }); }}><Repeat size={14} /></Icon><div className="spd"><Select label="Speed" value={playing && s.rate > 0 ? String(s.rate) : speed} options={speeds} onChange={(v) => { setSpeed(v); if (playing) playSource(true, { rate: +v, loop }); }} /></div></>}<span className="grow" />
      {(m.has_audio || m.kind === "audio") && <><Icon label={vol > 0 ? "Mute" : "Unmute"} onClick={() => volume(vol > 0 ? 0 : 1)}>{vol > 0 ? <Volume2 size={15} /> : <VolumeX size={15} />}</Icon><div className="vol"><Slider label="Volume" value={vol} min={0} max={1.5} digits={2} num={false} home={1} onChange={(v) => volume(v)} /></div></>}</footer>
    <div className="srcbar">{move && <><Btn kind="quiet" title="I" onClick={() => mark(0)}><SkipBack size={12} />In</Btn><Btn kind="quiet" title="O" onClick={() => mark(1)}>Out<SkipForward size={12} /></Btn>{m.marks && <><Icon label="Play from In to Out" onClick={() => playSource(true, { range: true, loop })}><SquarePlay size={14} /></Icon><Btn kind="quiet" onClick={() => saveSubclips(m, [{ name: `${m.name.replace(/\.[^.]+$/, "")} ${timecode(Math.floor(m.marks![0] * f), s.fps).slice(3, 8)}`, start: m.marks![0], end: m.marks![1] }])} title="Save this part as a subclip">Subclip</Btn><button className="link" onClick={() => setMarks(m, null)}>Clear</button></>}<span className="mute" title={m.marks ? "Length of the range" : "Length"}>{timecode(Math.round(len * f), s.fps)}</span></>}<span className="grow" />
      {m.kind === "video" && m.has_audio && <Btn kind="quiet" title="Add only the picture, or only the sound" onClick={(e) => menu(e, [{ label: "Picture only", run: () => toTimeline([placed(m)], { what: "video" }) }, { label: "Sound only", run: () => toTimeline([placed(m)], { what: "audio" }) }, ...(m.marks ? [{ label: "Whole file", run: () => toTimeline([placed(m, true)]) }] : [])])}>Add part ▾</Btn>}
      {one && <Btn kind="quiet" title="Swap the selected timeline clip for this file" onClick={() => replaceClip(m)}>Replace clip</Btn>}<Btn kind="quiet" title="Push later clips along (,)" onClick={() => toTimeline([placed(m)], { insert: true })}>Insert</Btn><Btn kind="main" title="Place at the playhead (.)" onClick={() => toTimeline([placed(m)])}>{m.marks ? "Add range" : "Add to timeline"}</Btn></div></>;
}
