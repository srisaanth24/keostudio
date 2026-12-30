import { ChevronLeft, ChevronRight, Diamond, Maximize, MousePointer2, PenTool, RotateCcw, Trash2, Undo2, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { create } from "zustand";
import { act, app, edit, put, seek, setting, toast, useApp, useClip, usePlay } from "../hooks";
import { CURVES } from "../curves";
import { easeList, fromEase, toEase } from "../Inspector";
import { touch } from "../Preview";
import { at, ease, nice, type Clip, type Easing, type Key, type Param } from "../types";
import { Btn, cx, Empty, Icon, menu, Num, Row, Select } from "../ui";

/** Every number on a clip that can be animated. */
export type Animated = { path: string; name: string; p: Param; scale: number };
export function props(c: Clip, lib: any): Animated[] {
  const t = c.transform, l: Animated[] = c.source.type === "adjustment" ? [] : ([["x", "Position X", 1], ["y", "Position Y", 1], ["scale", "Scale", 100], ["rotation", "Rotation", 1]] as [string, string, number][]).map(([k, n, s]) => ({ path: "transform." + k, name: n, p: (t as any)[k], scale: s }));
  if (c.camera) return [["transform.z", "Move in", t.z], ["transform.rotation_y", "Orbit", t.rotation_y], ["transform.rotation_x", "Height", t.rotation_x], ["transform.rotation", "Roll", t.rotation], ["transform.x", "Slide X", t.x], ["transform.y", "Slide Y", t.y], ["camera.lens", "Lens", c.camera.lens], ["camera.focus", "Sharp at", c.camera.focus], ["camera.blur", "Background blur", c.camera.blur]].map(([path, name, p]) => ({ path, name, p, scale: 1 }) as Animated);
  l.push({ path: "transform.opacity", name: "Opacity", p: t.opacity, scale: 100 }); if (c.audio) l.push({ path: "audio.volume_db", name: "Volume", p: c.audio.volume_db, scale: 1 });
  l.push({ path: "grade.intensity", name: "Colour intensity", p: c.grade.intensity, scale: 100 });
  c.effects.forEach((e) => { const d = lib.effects.find((x: any) => x.id === e.kind); d?.params.forEach((q: any) => q.kind !== "toggle" && q.kind !== "color" && l.push({ path: `effects.${e.id}.${q.id}`, name: `${d.name}: ${q.name}`, p: e.params[q.id] ?? { value: q.default }, scale: 1 })); });
  c.masks.forEach((m, i) => (["x", "y", "width", "height", "rotation", "feather", "opacity"] as const).forEach((k) => l.push({ path: `masks.${m.id}.${k}`, name: `Mask ${i + 1}: ${nice(k)}`, p: m[k], scale: 1 })));
  if (c.source.type !== "adjustment") ([["rotation_y", "Turn (3D)"], ["rotation_x", "Tilt (3D)"], ["z", "Distance (3D)"]] as const).forEach(([k, n]) => l.push({ path: "transform." + k, name: n, p: t[k], scale: 1 }));
  (["scale_x", "scale_y"] as const).forEach((k) => l.push({ path: "transform." + k, name: k === "scale_x" ? "Width" : "Height", p: t[k], scale: 100 })); return l;
}
/** Which property and keyframe the graph, the presets and the keyframe buttons work on. */
export const useGraph = create<{ path: string; sel: number | null; add: boolean; tab: "keys" | "values" | "graph" | "curves" | "moves" | "tools" }>(() => ({ path: "transform.y", sel: null, add: false, tab: "keys" }));
export const pickProp = (path: string) => useGraph.setState({ path, sel: null });
const saveKeys = (c: Clip, path: string, l: Key[], name: string) => edit([{ operation: "set_keyframes", clip_id: c.id, property: path, keyframes: l }], name);
const BZ: Record<string, [number, number, number, number]> = { ease_in: [0.42, 0, 1, 1], ease_out: [0, 0, 0.58, 1], ease_in_out: [0.42, 0, 0.58, 1] };

export function Graph({ c, a }: { c: Clip; a: Animated }) {
  const { path, p, scale } = a, sel = useGraph((s) => s.sel), add = useGraph((s) => s.add), [d, setD] = useState<Key[] | null>(null), [size, setSize] = useState([280, 150]), [win, setWin] = useState<[number, number] | null>(null);
  const el = useRef<SVGSVGElement>(null), f = usePlay((s) => s.frame) - c.start, keys = d ?? p.keyframes ?? [], [W, H] = size, setSel = (sel: number | null) => useGraph.setState({ sel });
  useEffect(() => { const o = new ResizeObserver(([e]) => { const b = e.contentRect; if (b.width > 20 && b.height > 20) setSize([Math.round(b.width), Math.round(b.height)]); }); o.observe(el.current!); return () => o.disconnect(); }, []);
  const [fa, fb] = win ?? [0, Math.max(1, c.duration)], curve = Array.from({ length: 81 }, (_, i) => at({ ...p, keyframes: keys }, fa + (i / 80) * (fb - fa))), vals = keys.length ? [...keys.map((k) => k.value), ...curve] : [p.value];
  let lo = Math.min(...vals), hi = Math.max(...vals); const pad = Math.max((hi - lo) * 0.2, Math.abs(hi) * 0.05, 0.05); lo -= pad; hi += pad; const box = useRef({ lo, hi }); if (!d) box.current = { lo, hi }; ({ lo, hi } = box.current);
  const L = 44, X = (f: number) => L + ((f - fa) / (fb - fa)) * (W - L - 8), Y = (v: number) => H - 8 - ((v - lo) / (hi - lo)) * (H - 16), Fr = (x: number) => fa + ((x - L) / (W - L - 8)) * (fb - fa), V = (y: number) => lo + ((H - 8 - y) / (H - 16)) * (hi - lo);
  const pp = { ...p, keyframes: keys }, k = sel !== null ? keys.find((k) => k.frame === sel) : undefined, next = k && keys[keys.indexOf(k) + 1], N = Math.min(400, Math.max(80, Math.round(W / 2)));
  const line = Array.from({ length: N + 1 }, (_, i) => { const f = fa + (i / N) * (fb - fa); return `${i ? "L" : "M"}${X(f).toFixed(1)} ${Y(at(pp, f)).toFixed(1)}`; }).join("");
  const bz: [number, number, number, number] | null = typeof k?.easing === "object" ? k.easing.bezier : k?.easing ? BZ[k.easing as string] ?? (k.easing === "linear" ? [0.33, 0.33, 0.67, 0.67] : null) : [0.33, 0.33, 0.67, 0.67];
  const loc = (e: PointerEvent | React.PointerEvent) => { const b = el.current!.getBoundingClientRect(); return [((e.clientX - b.left) / b.width) * W, ((e.clientY - b.top) / b.height) * H]; };
  const drag = (e: React.PointerEvent, move: (x: number, y: number) => Key[], l: string) => { e.stopPropagation(); const t = el.current!; t.setPointerCapture(e.pointerId); let last: Key[] | null = null; const m = (q: PointerEvent) => { const [x, y] = loc(q); last = move(x, y); setD(last); }, u = () => { t.removeEventListener("pointermove", m); t.removeEventListener("pointerup", u); t.removeEventListener("pointercancel", u); if (last) saveKeys(c, path, last, l).finally(() => setD(null)); }; t.addEventListener("pointermove", m); t.addEventListener("pointerup", u); t.addEventListener("pointercancel", u); };
  const moveKey = (e: React.PointerEvent, k: Key, n: number) => { if (e.button) return; setSel(k.frame); const a = n ? keys[n - 1].frame + 1 : 0, b = n < keys.length - 1 ? keys[n + 1].frame - 1 : c.duration - 1; drag(e, (x, y) => { const fr = Math.round(Math.min(b, Math.max(a, Fr(x)))); setSel(fr); return keys.map((q, j) => (j === n ? { ...q, frame: fr, value: Math.round(V(y) * 1000) / 1000 } : q)); }, "Move keyframe"); };
  const h = k && next && bz && next.value !== k.value ? [0, 1].map((n) => ({ x: X(k.frame + (next.frame - k.frame) * bz[n * 2]), y: Y(k.value + (next.value - k.value) * bz[n * 2 + 1]) })) : null;
  const bend = (n: number) => (e: React.PointerEvent) => drag(e, (x, y) => { const u = (x - X(k!.frame)) / (X(next!.frame) - X(k!.frame)), v = (y - Y(k!.value)) / (Y(next!.value) - Y(k!.value)), b = [...bz!] as [number, number, number, number]; b[n * 2] = Math.min(1, Math.max(0, u)); b[n * 2 + 1] = Math.min(2, Math.max(-1, v)); return keys.map((q) => (q.frame === k!.frame ? { ...q, easing: { bezier: b.map((x) => Math.round(x * 100) / 100) as any } } : q)); }, "Change easing");
  const put1 = (x: number, y: number) => { const fr = Math.round(Math.min(c.duration - 1, Math.max(0, Fr(x)))); saveKeys(c, path, [...keys.filter((q) => q.frame !== fr), { frame: fr, value: Math.round(V(y) * 1000) / 1000, easing: "ease_in_out" as Easing }].sort((a, b) => a.frame - b.frame), "Add keyframe").then((v) => v && setSel(fr)); };
  const down = (e: React.PointerEvent) => { if (e.button) return; const [x, y] = loc(e); if (add) return put1(x, y); setSel(null); const go = (x: number) => { touch(); seek(c.start + Math.min(c.duration - 1, Math.max(0, Math.round(Fr(x))))); }; go(x); const t = el.current!; t.setPointerCapture(e.pointerId); const m = (q: PointerEvent) => go(loc(q)[0]), u = () => { t.removeEventListener("pointermove", m); t.removeEventListener("pointerup", u); }; t.addEventListener("pointermove", m); t.addEventListener("pointerup", u); };
  useEffect(() => { const s = el.current!; const w = (e: WheelEvent) => { e.preventDefault(); const b = s.getBoundingClientRect(), D = Math.max(1, c.duration), [a, z] = win ?? [0, D], span = z - a; let n = span, at0 = a; if (Math.abs(e.deltaX) > Math.abs(e.deltaY)) at0 = a + (e.deltaX / W) * span; else { n = Math.min(D, Math.max(8, span * Math.exp(e.deltaY * 0.004))); const u = Math.min(1, Math.max(0, (e.clientX - b.left - L) / (b.width - L - 8))); at0 = a + span * u - n * u; } at0 = Math.min(D - n, Math.max(0, at0)); setWin(n >= D ? null : [at0, at0 + n]); }; s.addEventListener("wheel", w, { passive: false }); return () => s.removeEventListener("wheel", w); });
  useEffect(() => { const f = () => setWin(null); addEventListener("keo-graph-fit", f); return () => removeEventListener("keo-graph-fit", f); }, []);
  const lab = [hi - (hi - lo) * 0.08, (hi + lo) / 2, lo + (hi - lo) * 0.08];
  return <svg ref={el} className={cx("graph", add && "adding")} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={`${a.name} graph`} onPointerDown={down} onDoubleClick={(e) => { if (e.target === el.current || (e.target as Element).classList.contains("g")) { const [x, y] = loc(e as any); put1(x, y); } }}>
    {lab.map((v, i) => <g key={i}><path className="g" d={`M${L} ${Y(v)}H${W - 6}`} /><text x={L - 5} y={Y(v) + 3} textAnchor="end">{(v * scale).toFixed(Math.abs(hi - lo) * scale < 10 ? 1 : 0).replace(/^-(0(\.0)?)$/, "$1")}</text></g>)}
    {f >= fa && f <= fb && <path className="now" d={`M${X(f)} 0V${H}`} />}<path className="line" d={line} />{h && <><path className="arm" d={`M${X(k!.frame)} ${Y(k!.value)}L${h[0].x} ${h[0].y}M${X(next!.frame)} ${Y(next!.value)}L${h[1].x} ${h[1].y}`} />{h.map((q, n) => <circle key={n} className="hand" cx={q.x} cy={q.y} r={4.5} onPointerDown={bend(n)} />)}</>}
    {keys.map((q, n) => q.frame >= fa - 1 && q.frame <= fb + 1 && <rect key={n} className={cx("kf", q.frame === sel && "on")} x={X(q.frame) - 4.5} y={Y(q.value) - 4.5} width={9} height={9} transform={`rotate(45 ${X(q.frame)} ${Y(q.value)})`} onPointerDown={(e) => moveKey(e, q, n)} onDoubleClick={(e) => { e.stopPropagation(); touch(); seek(c.start + q.frame); }} />)}</svg>;
}
/** Set the curve of the selected keyframe, or of every keyframe when none is selected. */
export function setCurve(c: Clip, a: Animated, e: Easing) {
  const keys = a.p.keyframes ?? [], s = useGraph.getState().sel, on = keys.some((k) => k.frame === s);
  if (keys.length < 2) return toast(`Add two or more keyframes to ${a.name} first`);
  return saveKeys(c, a.path, keys.map((k) => (!on || k.frame === s ? { ...k, easing: e } : k)), "Change easing");
}
/** The line of a curve in a small picture. */
export const drawn = (e: Easing, w = 50, h = 34) => Array.from({ length: 41 }, (_, i) => `${i ? "L" : "M"}${(w * 0.1 + (i / 40) * w * 0.8).toFixed(1)} ${(h * 0.76 - ease(e, i / 40) * h * 0.52).toFixed(1)}`).join("");
type Mine = { name: string; bezier: [number, number, number, number] };
const same = (a: number[], b: number[]) => a.every((x, i) => Math.abs(x - b[i]) < 0.006);
/** Twenty ready curves, and the ones you saved. */
export function Presets({ c, a }: { c: Clip; a: Animated }) {
  const s = useGraph((g) => g.sel), mine = (useApp((x) => x.settings.curves) ?? []) as Mine[], keys = a.p.keyframes ?? [], k = keys.find((k) => k.frame === s), used = k ? [k] : keys, cur = used.map((k) => fromEase(k.easing)), one = cur.length && cur.every((x) => x === cur[0]) ? cur[0] : "", own = used[0] && typeof used[0].easing === "object" ? used[0].easing.bezier : null;
  return <div className="curves">{CURVES.map((q) => <button key={q.id} title={q.about} className={cx(one === q.id && "on")} aria-pressed={one === q.id} onClick={() => setCurve(c, a, q.ease)}><svg viewBox="0 0 50 34" aria-hidden><path d={drawn(q.ease)} /></svg>{q.name}</button>)}
    {mine.map((q) => <button key={"m" + q.name} title="Your curve. Right-click to delete it." className={cx("mine", one === "custom" && own && same(own, q.bezier) && "on")} onClick={() => setCurve(c, a, { bezier: q.bezier })} onContextMenu={(e) => menu(e, [{ label: "Delete this curve", run: () => setting("curves", mine.filter((x) => x.name !== q.name)) }])}><svg viewBox="0 0 50 34" aria-hidden><path d={drawn({ bezier: q.bezier })} /></svg>{q.name}</button>)}</div>;
}
/** A square where any curve can be drawn with two handles, then used and saved. */
export function CurveBox({ c, a }: { c: Clip; a: Animated }) {
  const sel = useGraph((g) => g.sel), keys = a.p.keyframes ?? [], k = keys.find((k) => k.frame === sel) ?? keys[0], from = k && typeof k.easing === "object" ? k.easing.bezier : k ? BZ[k.easing as string] ?? [0.33, 0, 0.67, 1] : [0.33, 0, 0.67, 1], [d, setD] = useState<number[] | null>(null), b = (d ?? from) as [number, number, number, number], el = useRef<SVGSVGElement>(null), mine = (useApp((x) => x.settings.curves) ?? []) as Mine[];
  const [w, h, L, T, B] = [240, 170, 20, 45, 125], X = (v: number) => L + v * (w - L * 2), Y = (v: number) => B - v * (B - T);
  useEffect(() => { setD(null); }, [c.id, a.path, sel, JSON.stringify(from)]);
  const grab = (n: 0 | 1) => (e: React.PointerEvent) => { e.preventDefault(); const t = el.current!; t.setPointerCapture(e.pointerId); let v = [...b]; const m = (q: PointerEvent) => { const r = t.getBoundingClientRect(), x = ((q.clientX - r.left) / r.width) * w, y = ((q.clientY - r.top) / r.height) * h; v = [...v]; v[n * 2] = Math.round(Math.min(1, Math.max(0, (x - L) / (w - L * 2))) * 100) / 100; v[n * 2 + 1] = Math.round(Math.min(1.5, Math.max(-0.5, (B - y) / (B - T))) * 100) / 100; setD(v); }, u = () => { t.removeEventListener("pointermove", m); t.removeEventListener("pointerup", u); t.removeEventListener("pointercancel", u); if (keys.length > 1) setCurve(c, a, { bezier: v as Mine["bezier"] }); }; t.addEventListener("pointermove", m); t.addEventListener("pointerup", u); t.addEventListener("pointercancel", u); };
  const keep = () => put({ modal: { kind: "rename", title: "Save curve", value: `My curve ${mine.length + 1}`, done: (name: string) => setting("curves", [...mine.filter((x) => x.name !== name), { name, bezier: b }]) } });
  return <div className="cbox"><svg ref={el} viewBox={`0 0 ${w} ${h}`} role="img" aria-label="Curve editor"><path className="g" d={`M${X(0)} ${Y(0)}H${X(1)}M${X(0)} ${Y(1)}H${X(1)}M${X(0)} ${Y(0)}V${Y(1)}M${X(1)} ${Y(0)}V${Y(1)}`} /><path className="arm" d={`M${X(0)} ${Y(0)}L${X(b[0])} ${Y(b[1])}M${X(1)} ${Y(1)}L${X(b[2])} ${Y(b[3])}`} /><path className="line" d={`M${X(0)} ${Y(0)}C${X(b[0])} ${Y(b[1])} ${X(b[2])} ${Y(b[3])} ${X(1)} ${Y(1)}`} />{([0, 1] as const).map((n) => <circle key={n} className="hand" cx={X(b[n * 2])} cy={Y(b[n * 2 + 1])} r={6.5} onPointerDown={grab(n)} />)}</svg>
    <p className="mute">{keys.length > 1 ? "Drag the two handles. The clip changes when you let go." : `Add two keyframes to ${a.name} to use a curve. You can already draw and save one.`}</p><div className="chips"><Btn onClick={keep}>Save this curve…</Btn></div></div>;
}
/** Frame, value and easing of the keyframe that is selected in the graph. */
export function KeyFields({ c, a }: { c: Clip; a: Animated }) {
  const s = useGraph((g) => g.sel), keys = a.p.keyframes ?? [], k = keys.find((k) => k.frame === s), sel = (sel: number | null) => useGraph.setState({ sel });
  if (!k) return <p className="mute">{keys.length ? "Drag keyframes in the graph. Select one to shape its curve." : "No keyframes yet. Double-click the graph, or press K at the playhead."}</p>;
  return <><Row label="Frame"><Num label="Keyframe frame" value={k.frame} min={0} max={c.duration - 1} onChange={(v, done) => { if (done) { sel(Math.round(v)); saveKeys(c, a.path, keys.filter((q) => q === k || q.frame !== Math.round(v)).map((q) => (q === k ? { ...q, frame: Math.round(v) } : q)).sort((a, b) => a.frame - b.frame), "Move keyframe"); } }} /><Num label="Keyframe value" value={k.value * a.scale} digits={1} onChange={(v, done) => done && saveKeys(c, a.path, keys.map((q) => (q === k ? { ...q, value: v / a.scale } : q)), "Change keyframe")} /><Icon label="Delete keyframe" onClick={() => { sel(null); saveKeys(c, a.path, keys.filter((q) => q !== k), "Delete keyframe"); }}><Trash2 size={12} /></Icon></Row>
    <Row label="Easing"><Select label="Easing to the next keyframe" value={fromEase(k.easing)} options={easeList(k.easing)} onChange={(v) => v !== "custom" && setCurve(c, a, toEase(v))} /></Row></>;
}
export function GraphDock({ onAdd, onJump }: { onAdd: () => void; onJump: (d: number) => void }) {
  const f = useClip(), lib = useApp((s) => s.lib)!, g = useGraph(), undo = useApp((s) => s.st?.undo), c = f?.clip, all = c ? props(c, lib) : [], shown = f?.track.kind === "audio" ? all.filter((x) => x.path.startsWith("audio")) : all, a = shown.find((x) => x.path === g.path) ?? shown[0], main = shown.filter((x) => x.path.startsWith("transform") && !/scale_/.test(x.path)), more = shown.filter((x) => !main.includes(x)), k = a?.p.keyframes?.find((k) => k.frame === g.sel);
  useEffect(() => { useGraph.setState({ sel: null }); }, [c?.id]);
  const item = (x: Animated) => <button key={x.path} className={cx(x === a && "on")} onClick={() => pickProp(x.path)} title={x.name}><Diamond size={8} fill={x.p.keyframes?.length ? "currentColor" : "none"} />{x.name}</button>;
  return <section className="dock" aria-label="Graph editor"><header><b>Graph Editor{a && <em> – {a.name}</em>}</b>
    <Icon label="Select and move" on={!g.add} onClick={() => useGraph.setState({ add: false })}><MousePointer2 size={13} /></Icon><Icon label="Add keyframes by clicking" on={g.add} onClick={() => useGraph.setState({ add: true })}><PenTool size={13} /></Icon><s /><Icon label="Previous keyframe (J)" onClick={() => onJump(-1)}><ChevronLeft size={14} /></Icon><Icon label="Add or remove a keyframe (K)" onClick={onAdd}><Diamond size={12} /></Icon><Icon label="Next keyframe (L)" onClick={() => onJump(1)}><ChevronRight size={14} /></Icon><s />
    {c && a && <div className="easer"><Select label="Easing" value={fromEase((k ?? a.p.keyframes?.[0])?.easing)} options={easeList((k ?? a.p.keyframes?.[0])?.easing)} onChange={(v) => v !== "custom" && setCurve(c, a, toEase(v))} /></div>}
    <Icon label="Fit the graph" onClick={() => window.dispatchEvent(new Event("keo-graph-fit"))}><Maximize size={12} /></Icon><Icon label="Clear this animation" disabled={!a?.p.keyframes?.length} onClick={() => c && a && saveKeys(c, a.path, [], "Clear animation")}><RotateCcw size={12} /></Icon><Icon label="Undo" disabled={!undo} onClick={() => act("undo")}><Undo2 size={13} /></Icon><span className="grow" /><b className="pt">Curves</b><Icon label="Close the graph editor" onClick={() => put({ dock: false })}><X size={13} /></Icon></header>
    {c && a ? <div className="dockin"><nav>{main.length > 0 && <small>Transform</small>}{main.map(item)}{more.length > 0 && <small>More</small>}{more.map(item)}</nav><Graph key={c.id + a.path} c={c} a={a} /><Presets c={c} a={a} /></div> : <Empty title="Select a clip">Its movement, size and other settings can be animated here.</Empty>}</section>;
}
export const selOne = () => app().sel[0];
