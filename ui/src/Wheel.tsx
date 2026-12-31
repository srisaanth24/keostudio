import { X } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { app, put, setting, settle, useApp } from "./store";

type Hsv = [number, number, number];
const two = (n: number) => Math.round(n * 255).toString(16).padStart(2, "0");
export const toHex = ([h, s, v]: Hsv) => { const f = (n: number) => { const k = (n + h / 60) % 6; return two(v - v * s * Math.max(0, Math.min(k, 4 - k, 1))); }; return "#" + f(5) + f(3) + f(1); };
export const toHsv = (hex: string): Hsv => {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255), v = Math.max(r, g, b), d = v - Math.min(r, g, b);
  return [d ? (60 * (v === r ? (g - b) / d + 6 : v === g ? (b - r) / d + 2 : (r - g) / d + 4)) % 360 : 0, v ? d / v : 0, v];
};
const plain = (v: string | null | undefined) => (/^#[0-9a-f]{6}/i.test(v ?? "") ? v!.slice(0, 7).toLowerCase() : "#ffffff");
const QUICK = ["#ffffff", "#8f8f8f", "#141414", "#ff2136", "#ff9500", "#ffd60a", "#23c16b", "#22d3ee", "#0a84ff", "#7c5cff", "#ff4d8d", "#f3e7c4"];
const NAMES = ["Red", "Orange", "Yellow", "Lime", "Green", "Mint", "Cyan", "Sky blue", "Blue", "Violet", "Magenta", "Pink"];
/** The colours chosen last, newest first. */
const remember = (c: string) => { const l: string[] = app().settings.colors ?? []; if (l[0] !== c) setting("colors", [c, ...l.filter((x) => x !== c)].slice(0, 12)); };
/** Follows the pointer from the press to the release. */
function follow(e: React.PointerEvent, go: (q: { clientX: number; clientY: number }) => void, end: () => void) {
  if (e.button) return; const t = e.currentTarget as HTMLElement; t.setPointerCapture(e.pointerId); go(e);
  const m = (q: PointerEvent) => go(q), u = () => { t.removeEventListener("pointermove", m); t.removeEventListener("pointerup", u); t.removeEventListener("pointercancel", u); end(); };
  t.addEventListener("pointermove", m); t.addEventListener("pointerup", u); t.addEventListener("pointercancel", u);
}
type Box = { left: number; top: number; bottom: number };
/** KEO Studio's own colour wheel. `onChange` gets every step of a drag, and `done` with the last one. */
export function Wheel({ at, label, value, onChange, close, use }: { at: Box; label: string; value: string | null | undefined; onChange: (hex: string, done: boolean) => void; close: () => void; use?: { label: string; run: (hex: string) => void } }) {
  const el = useRef<HTMLDivElement>(null), disc = useRef<HTMLDivElement>(null), bar = useRef<HTMLDivElement>(null), cur = plain(value), [hsv, setHsv] = useState(() => toHsv(cur)), last = useRef(hsv), busy = useRef(false), picked = useRef<string | null>(null), [text, setText] = useState<string | null>(null), [pos, setPos] = useState({ left: at.left, top: at.bottom + 6 }), recent = useApp((s) => s.settings.colors) as string[] | undefined;
  // Grey has no hue of its own, so the wheel keeps the one it had.
  useEffect(() => { if (!busy.current && toHex(last.current) !== cur) { last.current = toHsv(cur); setHsv(last.current); } }, [cur]);
  useLayoutEffect(() => { const b = el.current!.getBoundingClientRect(), below = at.bottom + 6; setPos({ left: Math.max(8, Math.min(at.left, innerWidth - b.width - 8)), top: Math.max(8, below + b.height <= innerHeight - 8 ? below : at.top - 6 - b.height >= 8 ? at.top - 6 - b.height : innerHeight - b.height - 8) }); }, [at.left, at.top, at.bottom]);
  useEffect(() => { const was = document.activeElement as HTMLElement | null, back = was?.matches(":focus-visible") ? was : null; disc.current?.focus({ preventScroll: true }); return () => { if (picked.current) remember(picked.current); back?.focus?.({ preventScroll: true }); }; }, []);
  useEffect(() => { const f = (e: PointerEvent) => { const t = e.target as Element; if (!el.current?.contains(t) && !t.closest?.("[data-wheel=open]")) close(); }; addEventListener("pointerdown", f, true);
    // A press beside the controls takes the keyboard out of the box, and Escape still belongs to it.
    const k = (e: KeyboardEvent) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(); } }; addEventListener("keydown", k, true);
    return () => { removeEventListener("pointerdown", f, true); removeEventListener("keydown", k, true); }; }, [close]);
  const step = (n: Hsv, done: boolean) => { last.current = n; setHsv(n); const x = toHex(n); if (done) picked.current = x; onChange(x, done); };
  const end = () => { busy.current = false; step(last.current, true); };
  const spin = (e: React.PointerEvent) => { busy.current = true; const b = disc.current!.getBoundingClientRect(); follow(e, (q) => { const x = ((q.clientX - b.left) / b.width) * 2 - 1, y = ((q.clientY - b.top) / b.height) * 2 - 1, n = Math.min(1, Math.hypot(x, y)), v = last.current[2]; step([n < 0.03 ? last.current[0] : ((Math.atan2(y, x) * 180) / Math.PI + 360) % 360, n < 0.03 ? 0 : n, v < 0.02 ? 1 : v], false); }, end); };
  const slide = (e: React.PointerEvent) => { busy.current = true; const b = bar.current!.getBoundingClientRect(); follow(e, (q) => step([last.current[0], last.current[1], Math.max(0, Math.min(1, (q.clientX - b.left) / b.width))], false), end); };
  const keys = (e: React.KeyboardEvent, on: "disc" | "bar") => { const x = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0, y = e.key === "ArrowUp" ? 1 : e.key === "ArrowDown" ? -1 : 0; if (!x && !y) return; e.preventDefault(); const [h, s, v] = last.current, n = e.shiftKey ? 5 : 1, lim = (a: number) => Math.max(0, Math.min(1, a)); step(on === "disc" ? [(h + x * 2 * n + 360) % 360, lim(s + y * 0.02 * n), v] : [h, s, lim(v + (x + y) * 0.02 * n)], true); };
  const take = (c: string) => step(toHsv(c), true), typed = () => { if (text !== null && /^#?[0-9a-f]{6}$/i.test(text.trim())) take("#" + text.trim().replace("#", "").toLowerCase()); setText(null); };
  const [h, s, v] = hsv, hex = toHex(hsv), a = (h * Math.PI) / 180, dots = (l: string[], name: string) => <div className="chosen" role="group" aria-label={name}>{l.map((c) => <button key={c} type="button" aria-label={c} title={c} aria-pressed={c === hex} className={c === hex ? "on" : ""} style={{ background: c }} onClick={() => take(c)} />)}</div>;
  const trap = (e: React.KeyboardEvent) => { e.stopPropagation(); if (e.key === "Escape" || (e.key === "Enter" && e.target === disc.current)) { e.preventDefault(); close(); } if (e.key === "Tab") { const f = [...el.current!.querySelectorAll<HTMLElement>("button,input,[tabindex='0']")], i = f.indexOf(document.activeElement as HTMLElement); if (e.shiftKey ? i <= 0 : i === f.length - 1) { e.preventDefault(); f[e.shiftKey ? f.length - 1 : 0].focus(); } } };
  return createPortal(<div ref={el} className="wheelbox" role="dialog" aria-label={`${label}: colour wheel`} style={pos} onKeyDown={trap} onPointerDown={(e) => e.stopPropagation()}>
    <header><b>{label}</b><button type="button" aria-label="Close" title="Close" onClick={close}><X size={13} /></button></header>
    <div ref={disc} className="hue" role="slider" tabIndex={0} aria-label="Colour" aria-valuemin={0} aria-valuemax={360} aria-valuenow={Math.round(h)} aria-valuetext={s < 0.03 ? "No colour" : `${NAMES[Math.round(h / 30) % 12]}, ${Math.round(s * 100)}%`} onPointerDown={spin} onKeyDown={(e) => keys(e, "disc")}><b style={{ left: `${50 + Math.cos(a) * s * 50}%`, top: `${50 + Math.sin(a) * s * 50}%`, background: hex }} /></div>
    <div ref={bar} className="shade" role="slider" tabIndex={0} aria-label="Brightness" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(v * 100)} style={{ background: `linear-gradient(90deg, #000, ${toHex([h, s, 1])})` }} onPointerDown={slide} onKeyDown={(e) => keys(e, "bar")}><b style={{ left: `${v * 100}%`, background: hex }} /></div>
    <div className="pick"><i style={{ background: hex }} /><input className="num hex" aria-label={`${label} code`} value={text ?? hex} onFocus={(e) => { setText(hex); const t = e.target; requestAnimationFrame(() => t.select()); }} onChange={(e) => setText(e.target.value)} onBlur={typed} onKeyDown={(e) => { if (e.key === "Enter") typed(); }} />{use && <button type="button" className="btn main" onClick={() => { picked.current = hex; close(); use.run(hex); }}>{use.label}</button>}</div>
    {dots(QUICK, "Often used colours")}{!!recent?.length && <><small>Used last</small>{dots(recent, "Colours used last")}</>}
  </div>, document.body);
}
/** A button that opens the colour wheel beside itself. */
export function WheelBtn({ value, label, onChange, className, style, title, children }: { value: string | null | undefined; label: string; onChange: (hex: string, done: boolean) => void; className?: string; style?: React.CSSProperties; title?: string; children?: React.ReactNode }) {
  const [at, set] = useState<Box | null>(null);
  return <><button type="button" className={className} style={style} title={title ?? `Choose ${label.toLowerCase()}`} aria-label={label} aria-haspopup="dialog" aria-expanded={!!at} data-wheel={at ? "open" : undefined} onClick={(e) => { const b = e.currentTarget.getBoundingClientRect(); set(at ? null : { left: b.left, top: b.top, bottom: b.bottom }); }}>{children}</button>
    {at && <Wheel at={at} label={label} value={value} onChange={(v, d) => { onChange(v, d); if (d) settle(); }} close={() => set(null)} />}</>;
}
export const boxOf = (e: { currentTarget?: unknown }): Box => { const r = (e.currentTarget as Element).getBoundingClientRect(); return { left: r.left, top: r.top, bottom: r.bottom }; };
/** Opens the wheel from a menu or a tile. The colour is used once, when the button in it is pressed. */
export const askColour = (at: Box, label: string, use: string, run: (hex: string) => void, value = "#2f7cf6") => put({ wheel: { at, label, value, use: { label: use, run } } });
export function AskedColour() {
  const w = useApp((s) => s.wheel), [v, set] = useState("#2f7cf6"); useEffect(() => { if (w) set(w.value); }, [w]);
  return w ? <Wheel at={w.at} label={w.label} value={v} use={w.use} onChange={set} close={() => put({ wheel: null })} /> : null;
}
