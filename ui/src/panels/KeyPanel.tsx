import { ChevronLeft, ChevronRight, Diamond, Trash2 } from "lucide-react";
import { useRef, useState, useEffect } from "react";
import { addKey, applyMove, jumpKey } from "../actions";
import { MOVES, CURVES, type Move } from "../curves";
import { app, edit, findClip, project, put, rate, seek, seqOf, useApp, useClip, usePlay, useProject } from "../hooks";
import { touch } from "../Preview";
import { dragKeys, keyMenu, keysOf, removeKeys } from "../timeline/Keys";
import { ease, timecode, type Clip } from "../types";
import { Btn, cx, Empty, Icon, Section, Tabs } from "../ui";
import { CurveBox, Graph, KeyFields, pickProp, Presets, props, useGraph, type Animated } from "./Graph";
import { Keyframes, PathTools } from "./Keyframes";
import { KeyTools } from "./KeyTools";

const words = (c: Clip) => (c.source.type === "text" ? c.source.text.content.replace(/\n/g, " ") : c.name);
/** One animated setting as a row of diamonds over the length of the clip. */
function Sheet({ c, a, w, all, locked }: { c: Clip; a: Animated | null; w: number; all: number[]; locked: boolean }) {
  const [d, setD] = useState<number | null>(null), pick = useApp((s) => (s.keysel?.clip === c.id ? s.keysel.frames : null)), on = useGraph((g) => g.path === a?.path), per = (w - 14) / Math.max(1, c.duration - 1), keys = a ? (a.p.keyframes ?? []).map((k) => k.frame) : all;
  return <div className={cx("srow", on && "on", !a && "sum")}><button title={a ? `Show ${a.name} in the graph` : "Every keyframe of this clip"} onClick={() => a && pickProp(a.path)}>{a?.name ?? "All"}</button><div>{keys.map((k) => <u key={k} className={cx(pick?.includes(k) && "on")} style={{ left: 7 + (k + (d && pick?.includes(k) ? d : 0)) * per }} title="Drag to move. Shift-click to choose more." onPointerDown={(e) => { if (a) pickProp(a.path); dragKeys(e, c, k, keys, per, locked, setD, a?.path); }} onContextMenu={(e) => keyMenu(e, c, k, all)} />)}</div></div>;
}
function Line({ c, w }: { c: Clip; w: number }) { const f = usePlay((s) => s.frame) - c.start; return f < 0 || f >= c.duration ? null : <i className="snow" style={{ left: 86 + 7 + (f * (w - 14)) / Math.max(1, c.duration - 1) }} />; }
function Sheets({ c, locked, shown }: { c: Clip; locked: boolean; shown: Animated[] }) {
  const el = useRef<HTMLDivElement>(null), [w, setW] = useState(200), all = keysOf(c), moving = shown.filter((x) => x.p.keyframes?.length), picked = useApp((s) => (s.keysel?.clip === c.id ? s.keysel.frames.length : 0));
  useEffect(() => { const o = new ResizeObserver(([e]) => setW(Math.max(80, e.contentRect.width - 86))); o.observe(el.current!); return () => o.disconnect(); }, []);
  const go = (e: React.PointerEvent) => { if (e.button || (e.target as HTMLElement).closest("u,button")) return; const b = el.current!.getBoundingClientRect(), to = (x: number) => { touch(); seek(c.start + Math.min(c.duration - 1, Math.max(0, Math.round(((x - b.left - 93) / (w - 14)) * (c.duration - 1))))); }; to(e.clientX); const m = (q: PointerEvent) => to(q.clientX), u = () => { removeEventListener("pointermove", m); removeEventListener("pointerup", u); }; addEventListener("pointermove", m); addEventListener("pointerup", u); };
  return <><div className="sheet2" ref={el} onPointerDown={go}>{moving.length > 0 && <Sheet c={c} a={null} w={w} all={all} locked={locked} />}{moving.map((a) => <Sheet key={a.path} c={c} a={a} w={w} all={all} locked={locked} />)}<Line c={c} w={w} /></div>
    {moving.length ? <div className="chips"><Btn disabled={!picked} onClick={removeKeys}><Trash2 size={12} />Delete {picked > 1 ? picked : "selected"}</Btn><Btn onClick={() => edit(moving.map((a) => ({ operation: "set_keyframes", clip_id: c.id, property: a.path, keyframes: [] })), "Clear keyframes")}>Clear all</Btn></div> : <p className="mute">No keyframes on this clip. Press K, or pick a ready-made movement under Moves.</p>}</>;
}
/** A small square that really moves the way the preset does. */
function Demo({ m }: { m: Move }) {
  const el = useRef<HTMLElement>(null), run = useRef(0);
  const at = (k: keyof Move["keys"], t: number, none: number) => { const l = m.keys[k]; if (!l) return none; if (t <= l[0][0]) return l[0][1]; for (let i = 0; i < l.length - 1; i++) if (t < l[i + 1][0]) return l[i][1] + (l[i + 1][1] - l[i][1]) * ease(CURVES.find((c) => c.id === l[i][2])?.ease, (t - l[i][0]) / (l[i + 1][0] - l[i][0])); return l[l.length - 1][1]; };
  const draw = (t: number) => { const e = el.current; if (e) { e.style.transform = `translate(${at("x", t, 0) * 170}%, ${at("y", t, 0) * 120}%) rotate(${at("rotation", t, 0)}deg) scale(${at("scale", t, 1)})`; e.style.opacity = String(at("opacity", t, 1)); } };
  const play = () => { const t0 = performance.now(), long = Math.min(1600, (m.seconds ?? 1.6) * 1000), step = (n: number) => { const t = ((n - t0) % (long + 350)) / long; draw(Math.min(1, t)); run.current = requestAnimationFrame(step); }; cancelAnimationFrame(run.current); run.current = requestAnimationFrame(step); }, still = () => { cancelAnimationFrame(run.current); draw(m.at === "end" ? 0.45 : 0.5); };
  useEffect(() => { still(); return () => cancelAnimationFrame(run.current); }, []);
  return <button className="move" title={`Add ${m.name} to the selected clip`} onPointerEnter={play} onPointerLeave={still} onClick={() => applyMove(m.id)}><span><i ref={el as any} /></span>{m.name}</button>;
}
declare const TAB: ReturnType<typeof useGraph.getState>["tab"];
/** Everything about keyframes in one place: all of them on this timeline, the selected clip's rows, its graph, curves and ready-made moves. */
export function KeyPanel() {
  const p = useProject()!, f = useClip(), lib = useApp((s) => s.lib)!, tab = useGraph((g) => g.tab), setTab = (tab: typeof TAB) => useGraph.setState({ tab }), path = useGraph((g) => g.path), c = f?.clip, sound = f?.track.kind === "audio", shown = c ? props(c, lib).filter((x) => !sound || x.path.startsWith("audio")) : [], a = shown.find((x) => x.path === path) ?? shown.find((x) => x.p.keyframes?.length) ?? shown[0];
  // A clip opens on something that moves, not on the setting that was last looked at.
  useEffect(() => { if (!shown.find((x) => x.path === path)?.p.keyframes?.length) { const m = shown.find((x) => x.p.keyframes?.length); if (m) pickProp(m.path); } }, [c?.id]);
  const animated = seqOf(p).tracks.flatMap((t) => t.clips.map((c) => ({ c, t, n: keysOf(c).length }))).filter((x) => x.n).sort((a, b) => a.c.start - b.c.start), total = animated.reduce((n, x) => n + x.n, 0);
  const jump = (id: string) => { const x = findClip(project(), id); if (x) { put({ sel: [id], right: "props" }); touch(); seek(x.clip.start + (keysOf(x.clip)[0] ?? 0)); } };
  return <><header className="ph"><h2>Keyframes</h2><Icon label="Previous keyframe (J)" disabled={!c} onClick={() => jumpKey(-1)}><ChevronLeft size={14} /></Icon><Btn disabled={!c} title="Add or remove a keyframe at the playhead (K)" onClick={() => addKey()}><Diamond size={11} />Keyframe</Btn><Icon label="Next keyframe (L)" disabled={!c} onClick={() => jumpKey(1)}><ChevronRight size={14} /></Icon></header>
    <Tabs tabs={[["keys", "All"], ["values", "Values"], ["graph", "Graph"], ["curves", "Curves"], ["moves", "Moves"], ["tools", "Tools"]]} value={tab} onChange={setTab} /><div className="scrolly keyp">
      {tab === "tools" ? <KeyTools /> : tab === "moves" ? <>{!c && <p className="mute pad">Select a clip, then pick a movement. It is added as ordinary keyframes you can change.</p>}{(["In", "Out", "Camera", "Loop"] as const).map((g) => <Section key={g} title={{ In: "Coming in", Out: "Going out", Camera: "Camera", Loop: "Repeating" }[g]}><div className="moves">{MOVES.filter((m) => m.group === g).map((m) => <Demo key={m.id} m={m} />)}</div></Section>)}{c && !sound && c.source.type !== "adjustment" && <PathTools c={c} />}</>
      : <>{c && a ? <fieldset disabled={f!.track.locked}>{tab === "keys" && <Section title={words(c)}><Sheets c={c} shown={shown} locked={f!.track.locked} /></Section>}{tab === "values" && <Keyframes c={c} sound={sound} only />}
          {tab === "graph" && <Section title={a.name} right={<button className="link" onClick={() => put({ dock: true })}>Open large</button>}><Prop l={shown} a={a} /><div className="gbox"><Graph key={c.id + a.path} c={c} a={a} /></div><KeyFields c={c} a={a} /></Section>}
          {tab === "curves" && <><Section title="Twenty curves"><Prop l={shown} a={a} /><Presets c={c} a={a} /><p className="mute">Used from the selected keyframe to the next one, or for every keyframe of {a.name.toLowerCase()} when none is selected.</p></Section><Section title="Draw your own"><CurveBox c={c} a={a} /></Section></>}</fieldset> : <Empty title="Select a clip">Its keyframes can be moved, shaped and copied here.</Empty>}
        {tab === "keys" && <Section title="On this timeline" right={<span className="mute">{total}</span>}>{animated.length ? <div className="klist">{animated.map(({ c: x, n }) => <button key={x.id} className={cx(x.id === c?.id && "on")} onClick={() => jump(x.id)}><time>{timecode(x.start, p.settings.fps).slice(3)}</time><span>{words(x)}</span><em>{n}</em></button>)}</div> : <p className="mute">Clips with keyframes are listed here.</p>}</Section>}</>}</div></>;
}
const Prop = ({ l, a }: { l: Animated[]; a: Animated }) => <div className="pickp">{l.slice(0, 6).map((x) => <button key={x.path} className={cx(x.path === a.path && "on", !!x.p.keyframes?.length && "has")} onClick={() => pickProp(x.path)}>{x.name.replace("Position ", "")}</button>)}{l.length > 6 && <select aria-label="More settings" value={l.slice(0, 6).includes(a) ? "" : a.path} onChange={(e) => e.target.value && pickProp(e.target.value)}><option value="">More…</option>{l.slice(6).map((x) => <option key={x.path} value={x.path}>{(x.p.keyframes?.length ? "◆ " : "") + x.name}</option>)}</select>}</div>;
export { app, rate };
