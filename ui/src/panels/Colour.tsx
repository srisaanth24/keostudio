import { useEffect, useRef, useState } from "react";
import { pickFiles } from "../api";
import { edit, length, live, project, put, settle, task, toast, useApp, useClip } from "../hooks";
import { onPixels, pixels } from "../Preview";
import type { Clip, Grade } from "../types";
import { Picks } from "../Picks";
import { Custom } from "./Custom";
import { Btn, cx, dragless, Pic, Prop, Row, Section, Slider, Tabs } from "../ui";

const send = (c: Clip, g: Partial<Grade> | object, done: boolean, l = "Change colour") => live(c.id + "g" + Object.keys(g)[0], [{ operation: "set_grade", clip_id: c.id, grade: g }], l).then(() => { if (done) settle(); });
type Tone = "lift" | "gamma" | "gain";
const TONES: [Tone, string][] = [["lift", "Shadows"], ["gamma", "Midtones"], ["gain", "Highlights"]];
// Three colour offsets that sum to zero, shown as a point on the wheel: red points right, green and blue a third of a turn away.
const spot = (v: number[]) => { const x = v[0] - (v[1] + v[2]) / 2, y = ((v[2] - v[1]) * Math.sqrt(3)) / 2; return [(x * 4) / 3, (y * 4) / 3]; };
const push = (x: number, y: number) => { const n = Math.hypot(x, y); if (n > 1) { x /= n; y /= n; } return [x / 2, (-x / 2 - (y * Math.sqrt(3)) / 2) / 2, (-x / 2 + (y * Math.sqrt(3)) / 2) / 2].map((a) => Math.round(a * 1000) / 1000); };
const NAMES = ["Red", "Orange", "Yellow", "Lime", "Green", "Mint", "Cyan", "Sky blue", "Blue", "Violet", "Magenta", "Pink"];
const hueOf = (x: number, y: number) => ((Math.atan2(-y, x) * 180) / Math.PI + 360) % 360;
/** The round colour picker. Drag anywhere on it; arrow keys move it a little. */
function Disc({ v, label, onChange, off }: { v: number[]; label: string; onChange: (v: number[], done: boolean) => void; off?: boolean }) {
  const el = useRef<HTMLDivElement>(null), [d, setD] = useState<number[] | null>(null), now = d ?? v, [x, y] = spot(now), n = Math.min(1, Math.hypot(x, y));
  const down = (e: React.PointerEvent) => { if (e.button || off) return; const b = el.current!.getBoundingClientRect(), t = el.current!; t.setPointerCapture(e.pointerId); let last = now; const go = (q: { clientX: number; clientY: number }) => { let a = (q.clientX - b.left) / b.width * 2 - 1, c = -((q.clientY - b.top) / b.height * 2 - 1); if (Math.hypot(a, c) < 0.05) a = c = 0; last = [...push(a, c), v[3]]; setD(last); onChange(last, false); }; go(e); const m = (q: PointerEvent) => go(q), u = () => { t.removeEventListener("pointermove", m); t.removeEventListener("pointerup", u); t.removeEventListener("pointercancel", u); onChange(last, true); setTimeout(() => setD(null), 150); }; t.addEventListener("pointermove", m); t.addEventListener("pointerup", u); t.addEventListener("pointercancel", u); };
  const key = (e: React.KeyboardEvent) => { const k = ({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] } as Record<string, number[]>)[e.key]; if (!k || off) return; e.preventDefault(); e.stopPropagation(); const s = e.shiftKey ? 0.1 : 0.02; onChange([...push(x + k[0] * s, y + k[1] * s), v[3]], true); };
  return <div ref={el} className={cx("disc", off && "off")} role="slider" tabIndex={off ? -1 : 0} aria-disabled={off} aria-label={`${label} colour wheel`} aria-valuenow={Math.round(n * 100)} aria-valuemin={0} aria-valuemax={100} aria-valuetext={n < 0.01 ? "No tint" : `${NAMES[Math.round(hueOf(x, y) / 30) % 12]}, ${Math.round(n * 100)}%`} onPointerDown={down} onKeyDown={key} onDoubleClick={() => !off && onChange([0, 0, 0, v[3]], true)}><b style={{ left: `${50 + x * 50}%`, top: `${50 - y * 50}%`, background: n < 0.01 ? "#fff" : `hsl(${hueOf(x, y)} 100% ${100 - n * 50}%)` }} /></div>;
}
function Wheel({ c, k, label }: { c: Clip; k: Tone; label: string }) {
  const v = c.grade[k]; return <div className="wheel"><span>{label}</span><Disc v={v} label={label} onChange={(x, d) => send(c, { [k]: x }, d)} /><Slider label={`${label} brightness`} value={v[3] * 100} min={-100} max={100} num={false} onChange={(m, done) => send(c, { [k]: [...v.slice(0, 3), m / 100] }, done)} /></div>;
}
const NONE = [0, 0, 0, 0];
/** The big wheel at the top of Colour and of Custom: pick a part of the picture, then drag towards a colour. */
export function BigWheel() {
  const f = useClip(), c = f?.track.kind === "video" ? f.clip : undefined;
  const [k, setK] = useState<Tone>("gamma"), v = c?.grade[k] ?? NONE, [x, y] = spot(v), n = Math.min(1, Math.hypot(x, y)), hue = useRef(30), label = TONES.find((t) => t[0] === k)![1]; if (n > 0.01) hue.current = hueOf(x, y);
  const set = (x: number[], done: boolean) => c && send(c, { [k]: x }, done, `Change ${label.toLowerCase()} colour`), any = !!c && TONES.some(([t]) => c.grade[t].some((q) => q));
  return <div className="bigwheel"><div className="tones" role="tablist">{TONES.map(([t, l]) => { const q = c?.grade[t] ?? NONE, [a, b] = spot(q), m = Math.min(1, Math.hypot(a, b)); return <button key={t} role="tab" aria-selected={t === k} className={cx(t === k && "on")} onClick={() => setK(t)}><i style={{ background: m < 0.01 ? "var(--line2)" : `hsl(${hueOf(a, b)} 90% ${88 - m * 33}%)` }} />{l}</button>; })}</div>
    <Disc v={v} label={label} onChange={set} off={!c} /><p className="mute">{!c ? "Select a clip to colour it" : n < 0.01 ? `Drag towards a colour to tint the ${label.toLowerCase()}` : `${NAMES[Math.round(hueOf(x, y) / 30) % 12]} ${label.toLowerCase()}`}</p>
    {c && <><Row label="Tint strength"><Slider label="Tint strength" value={n * 100} min={0} max={100} unit="%" onChange={(s, d) => { const a = (-hue.current * Math.PI) / 180; set([...push((Math.cos(a) * s) / 100, (Math.sin(a) * s) / 100), v[3]], d); }} /></Row><Row label="Brightness"><Slider label={`${label} brightness`} value={v[3] * 100} min={-100} max={100} onChange={(m, d) => set([...v.slice(0, 3), m / 100], d)} /></Row>
      <div className="chips"><Btn kind="quiet" disabled={!v.some((q) => q)} onClick={() => set(NONE, true)}>Reset {label.toLowerCase()}</Btn><Btn kind="quiet" disabled={!any} onClick={() => send(c, { lift: NONE, gamma: NONE, gain: NONE }, true, "Reset colour wheels")}>Reset all three</Btn></div></>}</div>;
}
const CH = { curve_master: ["Master", "#dfe5ea"], curve_r: ["Red", "#ff5f5f"], curve_g: ["Green", "#4fd68b"], curve_b: ["Blue", "#5b9dff"] } as const;
/** Same smooth curve the renderer draws (monotone cubic). */
export function curveAt(p: [number, number][], x: number) {
  const n = p.length; if (!n) return x; if (x <= p[0][0]) return p[0][1]; if (x >= p[n - 1][0]) return p[n - 1][1];
  const d = p.slice(1).map((q, i) => (q[1] - p[i][1]) / Math.max(1e-6, q[0] - p[i][0])), m = p.map((_, i) => (i === 0 ? d[0] : i === n - 1 ? d[n - 2] : d[i - 1] * d[i] <= 0 ? 0 : (d[i - 1] + d[i]) / 2));
  for (let i = 0; i < n - 1; i++) { if (!d[i]) { m[i] = m[i + 1] = 0; continue; } const a = m[i] / d[i], b = m[i + 1] / d[i], s = a * a + b * b; if (s > 9) { const t = 3 / Math.sqrt(s); m[i] = t * a * d[i]; m[i + 1] = t * b * d[i]; } }
  const i = p.findIndex((_, i) => x <= p[i + 1]?.[0]), h = p[i + 1][0] - p[i][0], t = (x - p[i][0]) / h, t2 = t * t, t3 = t2 * t;
  return Math.min(1, Math.max(0, (2 * t3 - 3 * t2 + 1) * p[i][1] + (t3 - 2 * t2 + t) * h * m[i] + (-2 * t3 + 3 * t2) * p[i + 1][1] + (t3 - t2) * h * m[i + 1]));
}
function Curves({ c }: { c: Clip }) {
  const [ch, setCh] = useState<keyof typeof CH>("curve_master"), [d, setD] = useState<[number, number][] | null>(null), el = useRef<SVGSVGElement>(null);
  const raw = d ?? c.grade[ch], pts: [number, number][] = raw.length ? raw : [[0, 0], [1, 1]];
  const down = (e: React.PointerEvent) => {
    if (e.button) return; const b = el.current!.getBoundingClientRect(), at = (q: { clientX: number; clientY: number }): [number, number] => [Math.min(1, Math.max(0, (q.clientX - b.left) / b.width)), Math.min(1, Math.max(0, 1 - (q.clientY - b.top) / b.height))];
    const s = at(e); let l = [...pts], i = l.findIndex((p) => Math.hypot((p[0] - s[0]) * b.width, (p[1] - s[1]) * b.height) < 12); if (i < 0) { l.push([s[0], s[1]]); l.sort((a, b) => a[0] - b[0]); i = l.findIndex((p) => p[0] === s[0]); }
    el.current!.setPointerCapture(e.pointerId); const move = (q: PointerEvent) => { const [x, y] = at(q), lo = i ? l[i - 1][0] + 0.01 : 0, hi = i < l.length - 1 ? l[i + 1][0] - 0.01 : 1; l = l.map((p, j) => (j === i ? [Math.round(Math.min(hi, Math.max(lo, x)) * 1000) / 1000, Math.round(y * 1000) / 1000] : p)); setD(l); send(c, { [ch]: l }, false, "Change curve"); }; setD(l);
    const t = el.current!, up = () => { t.removeEventListener("pointermove", move); t.removeEventListener("pointerup", up); send(c, { [ch]: l }, true, "Change curve"); setTimeout(() => setD(null), 150); }; t.addEventListener("pointermove", move); t.addEventListener("pointerup", up);
  };
  const path = Array.from({ length: 65 }, (_, i) => `${i ? "L" : "M"}${(i / 64) * 100} ${100 - curveAt(pts, i / 64) * 100}`).join("");
  return <><div className="chan">{Object.entries(CH).map(([k, [n, col]]) => <button key={k} className={cx(ch === k && "on")} onClick={() => setCh(k as any)}><i style={{ background: col }} />{n}</button>)}<button className="link" onClick={() => send(c, { [ch]: [] }, true, "Reset curve")}>Reset</button></div><svg ref={el} className="curve" viewBox="0 0 100 100" preserveAspectRatio="none" onPointerDown={down} aria-label={`${CH[ch][0]} curve`} role="img">{[25, 50, 75].map((g) => <path key={g} className="g" d={`M${g} 0V100M0 ${g}H100`} />)}<path d={path} stroke={CH[ch][1]} />{pts.map((p, i) => <circle key={i} cx={p[0] * 100} cy={100 - p[1] * 100} r={2.2} fill={CH[ch][1]} onDoubleClick={(e) => { e.stopPropagation(); if (pts.length > 2) send(c, { [ch]: pts.filter((_, j) => j !== i) }, true, "Remove curve point"); }} />)}</svg><p className="mute">Click to add a point. Double-click a point to remove it.</p></>;
}
const HUES = [["Red", "#ff5f5f"], ["Orange", "#ffa04d"], ["Yellow", "#f5dc4a"], ["Green", "#4fd68b"], ["Aqua", "#4ad5d5"], ["Blue", "#5b9dff"], ["Purple", "#9a7bff"], ["Magenta", "#f06bd0"]];
function Hsl({ c }: { c: Clip }) { const [i, set] = useState(0), h = c.grade.hsl, put = (n: number, v: number, d: boolean) => send(c, { hsl: h.map((x, j) => (j === i ? x.map((y, k) => (k === n ? v : y)) : x)) }, d, "Change HSL"); return <><div className="hues">{HUES.map(([n, col], j) => <button key={n} aria-label={n} title={n} className={cx(i === j && "on", h[j].some((v) => v) && "set")} style={{ background: col }} onClick={() => set(j)} />)}</div>{["Hue", "Saturation", "Lightness"].map((n, k) => <Row key={n} label={n}><Slider label={`${HUES[i][0]} ${n}`} value={h[i][k]} min={-100} max={100} onChange={(v, d) => put(k, v, d)} /></Row>)}</>; }

export function ColourControls({ c }: { c: Clip }) {
  const g = c.grade, lib = useApp((s) => s.lib)!, sl = (k: "exposure" | "contrast" | "saturation" | "vibrance" | "temperature" | "tint" | "highlights" | "shadows" | "whites" | "blacks", l: string, fill = "", r = 100, d = 0) => <Row label={l}><Slider label={l} value={g[k]} min={-r} max={r} digits={d} fill={fill} onChange={(v, q) => send(c, { [k]: v }, q, `Change ${l.toLowerCase()}`)} /></Row>;
  return <><Section title="Basic" right={<><button className="link" onClick={() => task("auto_color", { clips: [c.id] })}>Auto</button><button className="link" onClick={() => edit([{ operation: "reset_grade", clip_id: c.id }], "Reset colour")}>Reset</button></>}>{sl("exposure", "Exposure", "", 4, 2)}{sl("contrast", "Contrast")}{sl("highlights", "Highlights")}{sl("shadows", "Shadows")}{sl("whites", "Whites")}{sl("blacks", "Blacks")}{sl("temperature", "Temperature", "temp")}{sl("tint", "Tint", "tint")}{sl("saturation", "Saturation")}{sl("vibrance", "Vibrance")}</Section>
    <Section title="Colour wheels"><div className="wheels"><Wheel c={c} k="lift" label="Shadows" /><Wheel c={c} k="gamma" label="Midtones" /><Wheel c={c} k="gain" label="Highlights" /></div></Section>
    <Section title="Look (LUT)"><Row label="Current"><span className="mute clip1">{g.lut ? lib.looks.find((l) => "builtin:" + l.id === g.lut)?.name ?? g.lut.split("/").pop() : "None"}</span><Btn kind="quiet" onClick={async () => { const [f] = await pickFiles("Choose a LUT", [{ name: "Cube LUT", extensions: ["cube"] }]); if (f) send(c, { lut: f, lut_intensity: 1 }, true, "Apply LUT"); }}>Load .cube</Btn>{g.lut && <Btn kind="quiet" onClick={() => send(c, { lut: null }, true, "Remove LUT")}>Remove</Btn>}</Row>{g.lut && <Row label="Intensity"><Slider label="LUT intensity" value={g.lut_intensity * 100} min={0} max={100} unit="%" home={100} onChange={(v, d) => send(c, { lut_intensity: v / 100 }, d)} /></Row>}<Picks list={lib.looks.map((l) => ({ id: l.id, name: l.name, on: g.lut === "builtin:" + l.id, art: <Pic args={{ kind: "look", id: l.id }} />, run: () => send(c, g.lut === "builtin:" + l.id ? { lut: null } : { lut: "builtin:" + l.id, lut_intensity: g.lut ? g.lut_intensity : 1 }, true, l.name) }))} /></Section>
    <Section title="Curves" open={false}><Curves c={c} /></Section><Section title="HSL" open={false}><Hsl c={c} /></Section><Section title="Whole grade" open={false}><Prop clip={c} path="grade.intensity" param={g.intensity} label="Intensity" min={0} max={100} scale={100} unit="%" home={100} /></Section></>;
}
function Scopes() {
  const [kind, set] = useState("histogram"), el = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    let last = 0, t = 0;
    const draw = () => {
      const g = el.current?.getContext("2d"); if (!g || !pixels) return; last = performance.now(); const { data, width: w, height: h } = pixels, W = 280, H = 150, st = Math.max(1, Math.round(Math.sqrt((w * h) / 24000)));
      g.fillStyle = "#0a0c0f"; g.fillRect(0, 0, W, H); const px: number[][] = []; for (let y = 0; y < h; y += st) for (let x = 0; x < w; x += st) { const i = (y * w + x) * 4; px.push([data[i], data[i + 1], data[i + 2], x / w]); }
      if (kind === "histogram") { g.globalCompositeOperation = "lighter"; ["#c04545", "#3aa86a", "#4478d0"].forEach((col, k) => { const b = new Float32Array(140); px.forEach((p) => b[Math.min(139, (p[k] / 256) * 140 | 0)]++); const m = [...b].sort((a, b) => b - a)[3] || 1; g.fillStyle = col; g.beginPath(); g.moveTo(0, H); b.forEach((v, i) => g.lineTo(i * 2 + 1, H - Math.min(1, v / m) * (H - 8))); g.lineTo(W, H); g.fill(); }); g.globalCompositeOperation = "source-over"; return; }
      const im = g.getImageData(0, 0, W, H), add = (x: number, y: number, r: number, gg: number, b: number) => { x |= 0; y |= 0; if (x < 0 || y < 0 || x >= W || y >= H) return; const i = (y * W + x) * 4; im.data[i] = Math.min(255, im.data[i] + r); im.data[i + 1] = Math.min(255, im.data[i + 1] + gg); im.data[i + 2] = Math.min(255, im.data[i + 2] + b); };
      for (const [r, gr, b, x] of px) { if (kind === "waveform") { const l = 0.2126 * r + 0.7152 * gr + 0.0722 * b; add(x * W, H - 4 - (l / 255) * (H - 8), 40, 70, 60); } else if (kind === "parade") { [r, gr, b].forEach((v, k) => add((k + x * 0.96) * (W / 3), H - 4 - (v / 255) * (H - 8), k === 0 ? 90 : 14, k === 1 ? 90 : 14, k === 2 ? 110 : 14)); } else { const y = 0.2126 * r + 0.7152 * gr + 0.0722 * b, cb = (b - y) / 1.8556 / 255, cr = (r - y) / 1.5748 / 255; add(W / 2 + cb * H * 0.95, H / 2 - cr * H * 0.95, 20 + r / 5, 20 + gr / 5, 20 + b / 5); } }
      g.putImageData(im, 0, 0); g.strokeStyle = "rgba(255,255,255,.12)"; g.beginPath(); if (kind === "vectorscope") { g.arc(W / 2, H / 2, H * 0.46, 0, 7); g.moveTo(W / 2 - H * 0.46, H / 2); g.lineTo(W / 2 + H * 0.46, H / 2); g.moveTo(W / 2, 4); g.lineTo(W / 2, H - 4); } else [0.25, 0.5, 0.75].forEach((v) => { g.moveTo(0, H * v); g.lineTo(W, H * v); }); g.stroke();
    };
    draw(); const off = onPixels(() => { clearTimeout(t); const d = performance.now() - last; if (d > 110) draw(); else t = window.setTimeout(draw, 110 - d); }); return () => { off(); clearTimeout(t); };
  }, [kind]);
  return <div className="scopes"><Tabs tabs={[["histogram", "Histogram"], ["waveform", "Waveform"], ["parade", "Parade"], ["vectorscope", "Vector"]]} value={kind} onChange={set} /><canvas ref={el} width={280} height={150} aria-label={`${kind} of the preview`} role="img" /></div>;
}
/** One adjustment layer over everything, ready to colour. */
const gradeAll = async () => { const n = length(project()!); if (!n) return toast("Add a clip to the timeline first"); const v = await edit([{ operation: "add_adjustment", start: 0, duration: n }], "Colour the whole edit"); if (v?.created) put({ sel: v.created.slice(-1), right: "props", clipTab: "colour" }); };
export function ColourPanel() {
  const f = useClip(), lib = useApp((s) => s.lib)!, sel = useApp((s) => s.sel), ok = f && f.track.kind === "video", cur = f?.clip.grade.lut;
  return <><header className="ph"><h2>Colour</h2><Btn disabled={!ok} onClick={() => task("auto_color", { clips: sel })}>Auto colour</Btn></header>
    <div className="scrolly"><BigWheel />
    {!ok && <div className="chips mid"><Btn onClick={gradeAll}>Colour the whole edit</Btn></div>}<Section title="Custom: copy the colours of a picture" open={false}><Custom /></Section><h3 className="sub">Looks</h3>
    <div className="grid">{lib.looks.map((l) => <div key={l.id} className={cx("tile", cur === "builtin:" + l.id && "on")}><button className="hit" disabled={!ok} aria-label={`Apply ${l.name}`} onPointerDown={dragless} onClick={() => edit(sel.map((c) => ({ operation: "set_grade", clip_id: c, grade: { lut: cur === "builtin:" + l.id ? null : "builtin:" + l.id, lut_intensity: 1 } })), l.name)}><Pic strip="wipe" args={{ kind: "look", id: l.id }} /></button><span>{l.name}</span></div>)}</div><Section title="Scopes" open={false}><p className="mute">Measurements of the picture in the player, for checking brightness and colour.</p><Scopes /></Section></div></>;
}
