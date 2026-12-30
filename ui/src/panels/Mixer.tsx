import { useEffect, useRef, useState } from "react";
import { call } from "../api";
import { live, project, put, settle, edit, usePlay, useProject } from "../hooks";
import type { Track } from "../types";
import { cx, Slider } from "../ui";

const LOW = -60, HIGH = 12;
/** Most of the way of a fader is where the ear hears the difference. */
const place = (db: number) => (db <= LOW ? 0 : db < -20 ? ((db + 60) / 40) * 0.3 : 0.3 + ((db + 20) / 32) * 0.7), from = (k: number) => (k <= 0 ? LOW : k < 0.3 ? -60 + (k / 0.3) * 40 : -20 + ((k - 0.3) / 0.7) * 32);
const loud = (v: number) => place(20 * Math.log10(Math.max(v, 1e-4)));
const set = (t: Track, o: object, label: string, done = true) => live(t.id + Object.keys(o)[0], [{ operation: "set_track", track_id: t.id, options: o }], label).then(() => { if (done) settle(); });

function Fader({ t, name }: { t: Track; name: string }) {
  const el = useRef<HTMLDivElement>(null), [drag, setDrag] = useState<number | null>(null), v = drag ?? t.volume_db, round = (x: number) => Math.round(Math.max(LOW, Math.min(HIGH, x)) * 10) / 10;
  const down = (e: React.PointerEvent) => {
    if (e.button) return; e.preventDefault(); el.current!.focus(); const b = el.current!.getBoundingClientRect(), grab = (e.target as HTMLElement).closest(".cap") ? e.clientY - (b.bottom - 9 - place(v) * (b.height - 18)) : 0; let last = v;
    el.current!.setPointerCapture(e.pointerId);
    const go = (y: number, fine: boolean) => { let x = round(from((b.bottom - 9 - y + grab) / (b.height - 18))); if (!fine && Math.abs(x) < 0.6) x = 0; last = x; setDrag(x); set(t, { volume_db: x }, "Track volume", false); };
    if (!grab) go(e.clientY, e.shiftKey);
    const move = (q: PointerEvent) => go(q.clientY, q.shiftKey), up = () => { el.current?.removeEventListener("pointermove", move); el.current?.removeEventListener("pointerup", up); el.current?.removeEventListener("pointercancel", up); set(t, { volume_db: last }, "Track volume"); setTimeout(() => setDrag(null), 150); };
    el.current!.addEventListener("pointermove", move); el.current!.addEventListener("pointerup", up); el.current!.addEventListener("pointercancel", up);
  };
  const key = (e: React.KeyboardEvent) => { const d = ({ ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1, PageUp: 6, PageDown: -6 } as Record<string, number>)[e.key]; if (d) { e.preventDefault(); e.stopPropagation(); set(t, { volume_db: round(t.volume_db + d * (e.shiftKey ? 0.1 : 1)) }, "Track volume"); } };
  return <><div className="fader" ref={el} role="slider" tabIndex={0} aria-orientation="vertical" aria-label={`${name} volume`} aria-valuemin={LOW} aria-valuemax={HIGH} aria-valuenow={v} aria-valuetext={`${v.toFixed(1)} dB`} title="Drag to change the volume. Double-click for 0 dB." onPointerDown={down} onKeyDown={key} onDoubleClick={() => set(t, { volume_db: 0 }, "Track volume")}>
    {[6, 0, -10, -20, -40].map((d) => <s key={d} className={cx(!d && "zero")} style={{ bottom: `calc(9px + (100% - 18px) * ${place(d)})` }}>{d > 0 ? "+" + d : d}</s>)}<i className="cap" style={{ bottom: `calc((100% - 18px) * ${place(v)})` }} /></div><output>{v <= LOW ? "Off" : `${v > 0 ? "+" : ""}${v.toFixed(1)}`}</output></>;
}
/** Two bars that jump up and fall slowly, with a line that stays at the loudest moment for a while. */
function Bars({ get }: { get: () => [number, number] }) {
  const el = useRef<HTMLSpanElement>(null), f = useRef(get); f.current = get;
  useEffect(() => {
    let raf = 0, at = [0, 0], top = [0, 0], held = [0, 0], was = performance.now();
    const go = (t: number) => {
      raf = requestAnimationFrame(go); const dt = Math.min(0.1, (t - was) / 1000); was = t; const v = f.current();
      for (const i of [0, 1]) { const n = loud(v[i]); at[i] = Math.max(n, at[i] - dt * 0.9); if (n >= top[i]) { top[i] = n; held[i] = t; } else if (t - held[i] > 1200) top[i] = Math.max(at[i], top[i] - dt * 0.6); const b = el.current?.children[i] as HTMLElement | undefined; if (b) { (b.children[0] as HTMLElement).style.transform = `scaleY(${1 - at[i]})`; (b.children[1] as HTMLElement).style.bottom = `${top[i] * 100}%`; b.classList.toggle("hot", top[i] > place(-0.2)); } }
    };
    raf = requestAnimationFrame(go); return () => cancelAnimationFrame(raf);
  }, []);
  return <span className="bars" ref={el} aria-hidden>{[0, 1].map((i) => <i key={i}><b /><u /></i>)}</span>;
}
export function Mixer() {
  const p = useProject()!, seq = p.sequences.find((s) => s.id === p.active_sequence)!, playing = usePlay((s) => s.playing), levels = useRef<Record<string, [number, number]>>({});
  const has = (t: Track) => t.kind === "audio" || t.clips.some((c) => !c.audio.muted && (c.source.type === "sequence" || (c.source.type === "media" && p.media.find((m) => m.id === (c.source as any).media_id)?.has_audio))), list = [...seq.tracks.filter((t) => t.kind === "video" && has(t)).reverse(), ...seq.tracks.filter((t) => t.kind === "audio")], solo = list.some((t) => t.solo);
  useEffect(() => { if (!playing) { levels.current = {}; return; } let on = true, timer = 0; const go = async () => { try { const v = await call("levels"); if (on) levels.current = v; } catch { /* asked again below */ } if (on) timer = window.setTimeout(go, 70); }; go(); return () => { on = false; clearTimeout(timer); }; }, [playing]);
  const nr = (t: Track) => `${t.kind === "video" ? "V" : "A"}${seq.tracks.filter((x) => x.kind === t.kind).indexOf(t) + 1}`;
  return <><header className="ph"><h2>Mixer</h2></header><div className="mixer" onWheel={(e) => { if (!e.deltaX && e.currentTarget.scrollWidth > e.currentTarget.clientWidth) e.currentTarget.scrollLeft += e.deltaY; }}>
    {list.map((t) => { const name = /^[VA]\d+$/.test(t.name) ? nr(t) : t.name, off = t.muted || (solo && !t.solo); return <div key={t.id} className={cx("channel", t.kind, off && "off")} onContextMenu={(e) => { e.preventDefault(); put({ modal: { kind: "track", id: t.id } }); }}>
      <Slider label={`${name}: left or right`} value={Math.round((t.pan ?? 0) * 100)} min={-100} max={100} num={false} onChange={(v, d) => set(t, { pan: Math.abs(v) < 5 ? 0 : v / 100 }, "Track pan", d)} /><small>{!t.pan ? "Middle" : `${Math.abs(Math.round(t.pan * 100))} ${t.pan < 0 ? "left" : "right"}`}</small>
      <div className="run"><Fader t={t} name={name} /><Bars get={() => levels.current[t.id] ?? [0, 0]} /></div>
      <div className="ms"><button type="button" className={cx(t.muted && "on")} aria-pressed={t.muted} title={t.muted ? "Turn the sound on" : "Mute"} aria-label={`Mute ${name}`} onClick={() => edit([{ operation: "set_track", track_id: t.id, options: { muted: !t.muted } }], "Mute track")}>M</button><button type="button" className={cx("solo", t.solo && "on")} aria-pressed={t.solo} title="Hear only this track" aria-label={`Solo ${name}`} onClick={() => edit([{ operation: "set_track", track_id: t.id, options: { solo: !t.solo } }], "Solo track")}>S</button></div>
      <button type="button" className="nm" title={`${name}: more`} onClick={() => put({ modal: { kind: "track", id: t.id } })}><b>{nr(t)}</b>{name !== nr(t) && <span>{name}</span>}</button></div>; })}
    <div className="channel all"><small>All</small><div className="run"><Bars get={() => (usePlay.getState().playing ? usePlay.getState().peaks : [0, 0])} /></div><b className="nm">Out</b></div>
  </div>{!project()?.sequences[0].tracks.some((t) => t.clips.length) && <p className="mute pad">Every track with sound gets a fader here.</p>}</>;
}
