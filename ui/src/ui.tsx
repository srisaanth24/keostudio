import { Check, ChevronDown, ChevronRight, Diamond, Search as SearchIcon, X } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { app, call_edit_key, edit, image, live, now, put, settle, useApp, usePlay, type MenuItem } from "./hooks";
import { call, keyText } from "./api";
import { WheelBtn } from "./Wheel";
import { at, type Clip, type Param } from "./types";

export const cx = (...a: (string | false | null | undefined)[]) => a.filter(Boolean).join(" ");
export function Btn({ children, kind = "", className, ...p }: React.ButtonHTMLAttributes<HTMLButtonElement> & { kind?: "" | "main" | "quiet" | "danger" | "ai" }) { return <button type="button" {...p} className={cx("btn", kind, className)}>{children}</button>; }
export function Icon({ label, on, children, ...p }: { label: string; on?: boolean } & React.ButtonHTMLAttributes<HTMLButtonElement>) { return <button type="button" title={keyText(label)} aria-label={keyText(label)} aria-pressed={on} {...p} className={cx("icon", on && "on", p.className)}>{children}</button>; }
export function Tabs<T extends string>({ tabs, value, onChange, pills }: { tabs: [T, string][]; value: T; onChange: (v: T) => void; pills?: boolean }) { return <div className={pills ? "pills" : "tabs"} role="tablist">{tabs.map(([k, l]) => <button key={k} role="tab" aria-selected={k === value} className={cx(k === value && "on")} onClick={() => onChange(k)}>{l}</button>)}</div>; }
export function Search({ value, onChange, placeholder }: { value: string; onChange: (v: string) => void; placeholder: string }) { return <label className="search"><SearchIcon size={13} /><input value={value} placeholder={placeholder} aria-label={placeholder} onChange={(e) => onChange(e.target.value)} />{value && <button type="button" aria-label="Clear search" onClick={() => onChange("")}><X size={12} /></button>}</label>; }
export function Section({ title, children, open = true, right }: { title: string; children: ReactNode; open?: boolean; right?: ReactNode }) {
  const [o, set] = useState(open);
  return <section className="sect"><header><button type="button" aria-expanded={o} onClick={() => set(!o)}>{o ? <ChevronDown size={13} /> : <ChevronRight size={13} />}{title}</button>{right}</header>{o && <div className="body">{children}</div>}</section>;
}
export function Row({ label, children, hint }: { label: string; children: ReactNode; hint?: string }) { return <div className="row" title={hint}><span>{label}{hint && <small>{hint}</small>}</span><div>{children}</div></div>; }
export function Toggle({ on, onChange, label, disabled }: { on: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean }) { return <button type="button" disabled={disabled} role="switch" aria-checked={on} aria-label={label} className={cx("toggle", on && "on")} onClick={() => onChange(!on)}><i /></button>; }
export function Select({ value, options, onChange, label }: { value: string; options: [string, string][]; onChange: (v: string) => void; label: string }) { return <div className="select"><select value={value} aria-label={label} onChange={(e) => onChange(e.target.value)}>{!options.some((o) => o[0] === value) && <option value={value}>{value || "Choose"}</option>}{options.map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select><ChevronDown size={12} /></div>; }
export function Num({ value, onChange, step = 1, min = -1e9, max = 1e9, digits = 0, unit = "", label, width }: { value: number; onChange: (v: number, done: boolean) => void; step?: number; min?: number; max?: number; digits?: number; unit?: string; label: string; width?: number }) {
  const [t, set] = useState<string | null>(null);
  const clamp = (v: number) => Math.min(max, Math.max(min, v));
  const commit = () => { if (t !== null) { const v = parseFloat(t.replace(",", ".")); if (isFinite(v)) onChange(clamp(v), true); set(null); } };
  return <input className="num" style={{ width }} aria-label={label} value={t ?? value.toFixed(digits) + unit} onFocus={(e) => { set(value.toFixed(digits)); requestAnimationFrame(() => e.target.select()); }} onChange={(e) => set(e.target.value)} onBlur={commit}
    onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Enter") e.currentTarget.blur(); if (e.key === "Escape") { set(null); e.currentTarget.blur(); } if (e.key === "ArrowUp" || e.key === "ArrowDown") { e.preventDefault(); const v = clamp(value + (e.key === "ArrowUp" ? 1 : -1) * step * (e.shiftKey ? 10 : 1)); onChange(v, true); set(v.toFixed(digits)); } }} />;
}
/** Double-click the track to return to the usual value. */
export function Slider({ value, min, max, onChange, label, home = 0, step, digits = 0, unit = "", fill = "", num = true }: { value: number; min: number; max: number; onChange: (v: number, done: boolean) => void; label: string; home?: number; step?: number; digits?: number; unit?: string; fill?: string; num?: boolean }) {
  const [drag, set] = useState<number | null>(null);
  const el = useRef<HTMLDivElement>(null);
  const v = drag ?? value, k = Math.min(1, Math.max(0, (v - min) / (max - min))), s = step ?? 10 ** -digits;
  const from = min < 0 && max > 0 ? -min / (max - min) : 0;
  const round = (x: number) => Math.min(max, Math.max(min, Math.round(x / s) * s));
  const down = (e: React.PointerEvent) => {
    if (e.button) return;
    const box = el.current!.getBoundingClientRect(), id = e.pointerId; let last = v;
    el.current!.setPointerCapture(id);
    const go = (x: number) => { last = round(min + ((x - box.left - 6) / (box.width - 12)) * (max - min)); set(last); onChange(last, false); };
    go(e.clientX);
    const move = (m: PointerEvent) => go(m.clientX), up = () => { el.current?.removeEventListener("pointermove", move); el.current?.removeEventListener("pointerup", up); onChange(last, true); setTimeout(() => set(null), 120); };
    el.current!.addEventListener("pointermove", move); el.current!.addEventListener("pointerup", up);
  };
  return <div className="slide"><div ref={el} className={cx("slider", fill)} role="slider" tabIndex={0} aria-label={label} aria-valuemin={min} aria-valuemax={max} aria-valuenow={Number(v.toFixed(3))} onPointerDown={down} onDoubleClick={() => onChange(home, true)}
    onKeyDown={(e) => { const d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0; if (d) { e.preventDefault(); e.stopPropagation(); onChange(round(v + d * (e.shiftKey ? 10 : 1) * Math.max(s, (max - min) / 200)), true); } }}>
    <i style={{ left: `calc(6px + ${Math.min(k, from)} * (100% - 12px))`, width: `calc(${Math.abs(k - from)} * (100% - 12px))` }} /><b style={{ left: `calc(6px + ${k} * (100% - 12px))` }} /></div>
    {num && <Num value={v} onChange={onChange} min={min} max={max} digits={digits} unit={unit} step={s} label={label} width={52} />}</div>;
}
/** One animatable property: value at the playhead plus a keyframe button. */
export function Prop({ clip, path, param, label, min, max, scale = 1, digits = 0, unit = "", home = 0, fill, locked }: { clip: Clip; path: string; param: Param; label: string; min: number; max: number; scale?: number; digits?: number; unit?: string; home?: number; fill?: string; locked?: boolean }) {
  const f = Math.max(0, Math.min(clip.duration - 1, usePlay((s) => (param.keyframes?.length ? s.frame : clip.start)) - clip.start));
  const v = at(param, f), keys = param.keyframes ?? [], here = keys.find((k) => k.frame === f);
  const ids = app().sel.includes(clip.id) && path.startsWith("transform") ? [clip.id] : [clip.id];
  const send = (x: number, done: boolean) => { live(call_edit_key(clip.id, path, keys.length ? f : -1), ids.map((c) => ({ operation: "set_property", clip_id: c, property: path, value: x / scale, frame: keys.length ? f : undefined })), `Change ${label.toLowerCase()}`).then(() => { if (done) settle(); }); };
  const key = () => { const f = Math.max(0, Math.min(clip.duration - 1, now() - clip.start)); const h = keys.find((k) => k.frame === f); edit([h ? { operation: "remove_keyframe", clip_id: clip.id, property: path, frame: f } : { operation: "add_keyframe", clip_id: clip.id, property: path, keyframe: { frame: f, value: at(param, f), easing: "ease_in_out" } }], h ? "Remove keyframe" : "Add keyframe"); };
  return <div className="row prop"><span>{label}</span><div><Slider label={label} value={v * scale} min={min} max={max} digits={digits} unit={unit} home={home} fill={fill} onChange={locked ? () => {} : send} />
    <button type="button" className={cx("key", keys.length > 0 && "some", here && "on")} aria-label={`${here ? "Remove" : "Add"} ${label} keyframe`} title={here ? "Remove keyframe" : "Add keyframe at the playhead"} onClick={key}><Diamond size={10} fill={here ? "currentColor" : "none"} /></button></div></div>;
}
/** A colour: the swatch opens the colour wheel, the box takes a code. */
export function Color({ value, onChange, label, clearable }: { value: string | null; onChange: (v: string | null, done: boolean) => void; label: string; clearable?: boolean }) {
  return <span className="color"><WheelBtn className={cx("chip", !value && "none")} style={value ? { background: value } : undefined} label={label} value={value} onChange={onChange} /><Hex value={value} onChange={(v) => onChange(v, true)} label={label} />{clearable && value && <button type="button" aria-label={`Remove ${label}`} title={`Remove ${label.toLowerCase()}`} onClick={() => onChange(null, true)}><X size={11} /></button>}</span>;
}
function Hex({ value, onChange, label }: { value: string | null; onChange: (v: string) => void; label: string }) { const [t, set] = useState<string | null>(null); return <input className="num hex" aria-label={`${label} hex`} value={t ?? value ?? "None"} onFocus={(e) => { set(value ?? "#ffffff"); e.target.select(); }} onChange={(e) => set(e.target.value)} onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Enter") e.currentTarget.blur(); }} onBlur={() => { if (t && /^#?[0-9a-f]{6}([0-9a-f]{2})?$/i.test(t)) onChange(t.startsWith("#") ? t : "#" + t); set(null); }} />; }
export function Text({ value, onCommit, label, area, placeholder, type = "text", live: onLive }: { value: string; onCommit: (v: string) => void; label: string; area?: boolean; placeholder?: string; type?: string; live?: (v: string) => void }) {
  const [t, set] = useState(value), sent = useRef<string[]>([]), typed = useRef(0);
  // While someone types, answers to earlier letters arrive late. Those must not replace the newer words in the box.
  useEffect(() => {
    const i = sent.current.indexOf(value), late = i >= 0 && i < sent.current.length - 1 && performance.now() - typed.current < 3000;
    sent.current = i < 0 ? [] : sent.current.slice(i + 1); if (!late) set(value);
  }, [value]);
  const p = { value: t, "aria-label": label, placeholder, className: "text", spellCheck: false, onChange: (e: any) => { set(e.target.value); if (onLive) { typed.current = performance.now(); sent.current.push(e.target.value); onLive(e.target.value); } }, onBlur: () => t !== value && onCommit(t) };
  return area ? <textarea rows={3} {...p} onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Escape") e.currentTarget.blur(); }} /> : <input type={type} {...p} onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Enter") e.currentTarget.blur(); }} />;
}
/** How a moving preview is played: what kind of thing it shows decides its speed and the frame it rests on. */
export type Strip = "fx" | "wipe" | "cut" | "in" | "out" | "combo" | "text" | "film";
/** One watcher for every picture on screen: a library has hundreds, and a watcher each makes scrolling slow. */
const seen = new Map<Element, (near: boolean) => void>();
let eye: IntersectionObserver | undefined;
function watch(el: Element, f: (near: boolean) => void) {
  eye ??= new IntersectionObserver((l) => l.forEach((e) => seen.get(e.target)?.(e.isIntersecting)), { rootMargin: "120px" });
  seen.set(el, f); eye.observe(el);
  return () => { seen.delete(el); eye!.unobserve(el); };
}
/** A picture from the engine. With `strip` it is 16 frames side by side, played by style.css, and only kept while it is on screen. */
export function Pic({ cmd = "picture", args, version, alt = "", fallback, strip }: { cmd?: string; args: object; version?: string; alt?: string; fallback?: ReactNode; strip?: Strip }) {
  const off = useApp((s) => s.settings.previews === "off"), clip = strip === "in" || strip === "out" || strip === "combo", film = strip && (clip || !off), a = film && !clip ? { ...args, moving: true } : args;
  const [u, set] = useState<string | null>(null), [bad, fail] = useState(false), k = cmd + JSON.stringify(a) + (version ?? "");
  const el = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    let live = true, near = false; set(null); fail(false);
    const stop = watch(el.current!, (on) => {
      near = on;
      if (near) { if (!film) stop(); image(cmd, a, version).then((u) => live && (near || !film) && set(u)).catch(() => live && fail(true)); } else if (film) set(null);
    });
    return () => { live = false; stop(); };
  }, [k]);
  // The engine gets an effect ready while the pointer rests on it, so a click shows it at once.
  const kind = (args as { kind?: string }).kind, wait = useRef(0), own = cmd === "picture" && ["effect", "transition", "animation"].includes(kind!);
  return <span ref={el} className={cx("pic", film && `strip ${strip}`)} onPointerEnter={own ? () => { clearTimeout(wait.current); wait.current = window.setTimeout(() => call("prepare", args).catch(() => {}), 90); } : undefined} onPointerLeave={own ? () => clearTimeout(wait.current) : undefined}>{u ? <img src={u} alt={alt} draggable={false} decoding="async" /> : bad ? fallback : <i className="load" />}</span>;
}
export function Modal({ title, children, wide, onClose, foot }: { title: string; children: ReactNode; wide?: boolean; onClose?: () => void; foot?: ReactNode }) {
  const close = onClose ?? (() => put({ modal: null })), el = useRef<HTMLDivElement>(null);
  useEffect(() => { const prev = document.activeElement as HTMLElement | null; if (!el.current?.contains(prev)) (el.current?.querySelector("[autofocus],input,textarea,select,.btn.main") as HTMLElement | null)?.focus(); return () => prev?.focus?.(); }, []);
  return <div className="veil" onPointerDown={(e) => e.target === e.currentTarget && close()} onKeyDown={(e) => { if (e.key === "Escape") { e.stopPropagation(); close(); } if (e.key === "Tab") { const f = [...el.current!.querySelectorAll<HTMLElement>("button,input,select,textarea,[tabindex='0']")].filter((x) => !x.hasAttribute("disabled")); if (!f.length) return; const i = f.indexOf(document.activeElement as HTMLElement); if (e.shiftKey ? i <= 0 : i === f.length - 1) { e.preventDefault(); f[e.shiftKey ? f.length - 1 : 0].focus(); } } }}>
    <div ref={el} className={cx("modal", wide && "wide")} role="dialog" aria-modal="true" aria-label={title}><header><h2>{title}</h2><Icon label="Close" onClick={close}><X size={15} /></Icon></header><div className="inside">{children}</div>{foot && <footer>{foot}</footer>}</div></div>;
}
export function Menu({ x, y, items, close }: { x: number; y: number; items: MenuItem[]; close: () => void }) {
  const el = useRef<HTMLDivElement>(null), [pos, set] = useState({ x, y });
  useLayoutEffect(() => { const b = el.current!.getBoundingClientRect(); set({ x: Math.max(4, Math.min(x, innerWidth - b.width - 6)), y: Math.max(4, Math.min(y, innerHeight - b.height - 6)) }); }, [x, y]);
  useEffect(() => { const f = (e: PointerEvent) => { if (!el.current?.contains(e.target as Node) && !(e.target as HTMLElement).closest?.(".menubar")) close(); }; const k = (e: KeyboardEvent) => e.key === "Escape" && (e.stopPropagation(), close()); addEventListener("pointerdown", f, true); addEventListener("keydown", k, true); addEventListener("blur", close); return () => { removeEventListener("pointerdown", f, true); removeEventListener("keydown", k, true); removeEventListener("blur", close); }; }, []);
  const [sub, setSub] = useState<{ n: number; x: number; y: number } | null>(null);
  const open = (n: number, b: DOMRect) => setSub({ n, x: b.right + 214 > innerWidth ? b.left - 216 : b.right + 2, y: b.top - 5 });
  return <div ref={el} className="menu" role="menu" style={{ left: pos.x, top: pos.y }}>{items.map((i, n) => i === null ? n > 0 && items[n - 1] !== null && n < items.length - 1 && <hr key={n} /> : <button key={n} role="menuitem" disabled={i.off} aria-haspopup={i.items ? "menu" : undefined} aria-expanded={i.items ? sub?.n === n : undefined} className={cx(sub?.n === n && "open")} onPointerEnter={(e) => (i.items ? open(n, e.currentTarget.getBoundingClientRect()) : setSub(null))} onClick={(e) => { if (i.items) return open(n, e.currentTarget.getBoundingClientRect()); close(); i.run?.(); }}><em>{i.on && <Check size={12} />}</em><span>{i.label}</span>{i.items ? <ChevronRight size={12} /> : <kbd>{i.key && keyText(i.key)}</kbd>}</button>)}
    {sub && items[sub.n]?.items && <SubMenu {...sub} items={items[sub.n]!.items!} close={close} />}</div>;
}
function SubMenu({ x, y, items, close }: { x: number; y: number; items: MenuItem[]; close: () => void }) {
  const el = useRef<HTMLDivElement>(null), [top, set] = useState(y); useLayoutEffect(() => { set(Math.max(4, Math.min(y, innerHeight - el.current!.offsetHeight - 6))); }, [y, items]);
  return <div ref={el} className="menu" role="menu" style={{ left: x, top }}>{items.map((i, n) => i === null ? <hr key={n} /> : <button key={n} role="menuitem" disabled={i.off} onClick={(e) => { e.stopPropagation(); close(); i.run?.(); }}><em>{i.on && <Check size={12} />}</em><span>{i.label}</span><kbd>{i.key && keyText(i.key)}</kbd></button>)}</div>;
}
let spot = { x: 0, y: 0 };
/** Opens a menu at the pointer. Opened from the keyboard there is no pointer, so it goes under the button, or where the last menu was. */
export const menu = (e: { clientX: number; clientY: number; preventDefault(): void; currentTarget?: unknown }, items: MenuItem[]) => {
  e.preventDefault(); const r = !e.clientX && !e.clientY && e.currentTarget instanceof Element ? e.currentTarget.getBoundingClientRect() : null;
  if (r || e.clientX || e.clientY) spot = r ? { x: r.left, y: r.bottom + 4 } : { x: e.clientX, y: e.clientY }; put({ menu: { ...spot, items } });
};
const DRAWN = new Set(["select", "separate", "voice", "transcript", "connect", "search", "keyframes", "cuts", "assistant", "voiceover", "picture", "drop", "loud", "sync"]);
export const helpPic = (id: string) => `./help/${id}.${DRAWN.has(id) ? "svg" : "webp"}`;
/** A picture that shows what a tool does. Can be turned off in Settings. */
export function Example({ id, alt }: { id: string; alt: string }) { return useApp((s) => s.settings.examples === false) ? null : <img className="example" src={helpPic(id)} alt={alt} draggable={false} />; }
export function Empty({ title, children, pic }: { title: string; children?: ReactNode; pic?: string }) { return <div className="empty">{pic && <Example id={pic} alt="" />}<strong>{title}</strong><p>{children}</p></div>; }
export function Drag() { const d = useApp((s) => s.drag); return d ? <div className="ghost" style={{ left: d.x + 12, top: d.y + 10 }}>{d.label}</div> : null; }
export const dragless = () => {};
