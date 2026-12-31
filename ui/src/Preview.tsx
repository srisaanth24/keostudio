import { Minus, Plus, ChevronFirst, ChevronLast, Maximize2, Pause, Play, Repeat, StepBack, StepForward, Volume2, VolumeX, X, Camera } from "lucide-react";
import { corners, within } from "./space";
import { useEffect, useRef, useState } from "react";
import { blob, call, pickSave, reveal } from "./api";
import { usePinch } from "./gestures";
import { act, allClips, app, beside, edit, fail, findClip, length, live, mediaOf, now, place, play, project, put, release, seek, seekPending, sought, settle, task, toast, useApp, usePlay, useProject } from "./hooks";
import { at, timecode, type Clip, type Media, type Project } from "./types";
import { SafeSelect, useZone, ZoneLines } from "./Safe";
import { ASPECTS, aspectOf, pathKeys, resize, resizeTo, setAspect, shown, thin } from "./actions";
import { cx, Icon, Select, Slider } from "./ui";
import { SourceControls, SourceHead, SourceOverlay, useSource, type Look } from "./modules/media/components/MediaPreview";
import { openSource } from "./modules/media/services";
import { useWs } from "./workspace";

export let pixels: ImageData | null = null;
/** The last picture of the file in the media monitor. */
export let sourcePixels: ImageData | null = null;
const watchers = new Set<() => void>();
export const onPixels = (f: () => void) => { watchers.add(f); return () => { watchers.delete(f); }; };
let canvas: HTMLCanvasElement | null = null, started = false;
export let touched = 0;
export const touch = () => { touched = performance.now(); };
function paint() { if (!canvas || !pixels) return; if (canvas.width !== pixels.width || canvas.height !== pixels.height) { canvas.width = pixels.width; canvas.height = pixels.height; } canvas.getContext("2d", { alpha: false })!.putImageData(pixels, 0, 0); }
export async function frames() {
  if (started) return;
  started = true;
  let after = 0;
  for (;;) {
    const began = performance.now();
    try {
      const b = await blob("frame", { after, wait: usePlay.getState().playing ? 60 : 300 });
      const d = new DataView(b);
      after = d.getUint32(0, true);
      const playing = d.getUint32(4, true) === 1, w = d.getUint32(8, true), h = d.getUint32(12, true), pos = d.getInt32(16, true);
      const fresh = began > Math.max(touched, sought) && !seekPending();
      usePlay.setState({ peaks: [d.getFloat32(24, true), d.getFloat32(28, true)], ms: d.getFloat32(32, true), serial: after, ...(fresh ? { playing, [d.getFloat32(36, true) > 0.5 ? "at" : "frame"]: pos } : {}) });
      if (w) { const px = new ImageData(new Uint8ClampedArray(b, 40, w * h * 4), w, h); if (d.getFloat32(36, true) > 0.5 && beside()) sourcePixels = px; else { pixels = px; paint(); } watchers.forEach((f) => f()); }
      if (!playing && !w) await new Promise((r) => setTimeout(r, 15));
    } catch { await new Promise((r) => setTimeout(r, 600)); }
  }
}
/** Size a clip has on screen before its own scale, in project pixels. */
let ruler: CanvasRenderingContext2D | null = null;
export function base(p: Project, c: Clip, m?: Media): [number, number] {
  const { width: W, height: H } = p.settings, u = Math.min(W, H) / 1080;
  if (c.source.type === "shape") return [c.source.shape.width * u, c.source.shape.height * u];
  if (c.source.type === "text") {
    const t = c.source.text; ruler ??= document.createElement("canvas").getContext("2d")!;
    ruler.font = `${t.italic ? "italic " : ""}${t.weight} ${t.size}px "${t.font}"`;
    const lines = (t.uppercase ? t.content.toUpperCase() : t.content).split("\n"), out: number[] = [];
    for (const l of lines) { let cur = 0; const sp = ruler.measureText(" ").width; if (!t.wrap_width) { out.push(ruler.measureText(l).width + t.tracking * l.length); continue; } for (const w of l.split(" ")) { const x = ruler.measureText(w).width + t.tracking * w.length; if (cur && cur + sp + x > t.wrap_width) { out.push(cur); cur = x; } else cur += (cur ? sp : 0) + x; } out.push(cur); }
    const pad = t.background ? t.background_padding * 2 : 0;
    // Bent text is as wide as its bow and as high as the bow and its lines.
    if (t.curve) { const wide = Math.max(...out, 20), a = (Math.min(100, Math.abs(t.curve)) / 100) * Math.PI * 2 * 0.96, r = Math.max(wide / a, t.size * 0.4), tall = out.length * t.size * t.line_height; return [((a >= Math.PI ? 2 * r : 2 * r * Math.sin(a / 2)) + t.size + pad) * u, (r * (1 - Math.cos(a / 2)) + tall + pad) * u]; }
    return [(Math.max(...out, 20) + pad) * u, (out.length * t.size * t.line_height + pad) * u];
  }
  if (m && c.fit !== "stretch") { const q = c.crop ?? [0, 0, 0, 0], mw = m.width * (1 - q[0] - q[2]), mh = m.height * (1 - q[1] - q[3]); const k = (c.fit === "cover" ? Math.max : Math.min)(W / mw, H / mh); return [mw * k, mh * k]; }
  return [W, H];
}
const local = (c: Clip) => Math.max(0, Math.min(c.duration - 1, now() - c.start));
/** Frame position to a normalised source position. */
function toSource(p: Project, c: Clip, m: Media, x: number, y: number): [number, number] {
  const f = local(c), t = c.transform, [w, h] = base(p, c, m), r = (-at(t.rotation, f) * Math.PI) / 180, s = at(t.scale, f), dx = x - at(t.x, f), dy = y - at(t.y, f);
  const qx = (dx * Math.cos(r) - dy * Math.sin(r)) / (s * at(t.scale_x, f)) + at(t.anchor_x, f), qy = (dx * Math.sin(r) + dy * Math.cos(r)) / (s * at(t.scale_y, f)) + at(t.anchor_y, f);
  const q = c.crop ?? [0, 0, 0, 0], u = qx / w * (t.flip_h ? -1 : 1) + 0.5, v = qy / h * (t.flip_v ? -1 : 1) + 0.5;
  return [q[0] + u * (1 - q[0] - q[2]), q[1] + v * (1 - q[1] - q[3])];
}

function Overlay({ k }: { k: number }) {
  const p = useProject()!, sel = useApp((s) => s.sel), overlay = useApp((s) => s.overlay), draft = useApp((s) => s.st?.draft);
  const frame = usePlay((s) => (s.playing && !beside() ? -1 : s.frame)), file = useApp((s) => !!s.source), playing = usePlay((s) => s.playing) && !file; // Nothing to hold while it plays, so nothing is drawn again either.
  const [box, setBox] = useState<null | { x: number; y: number; w: number; h: number }>(null);
  const [hold, setHold] = useState<{ f: number; x: number; y: number } | null>(null), showPath = useApp((s) => s.settings.motion_path !== false);
  /** Lines shown while a clip sits exactly in the middle or at an edge, in project pixels from the middle. */
  const [lines, setLines] = useState<{ x: number | null; y: number | null }>({ x: null, y: null });
  const [ghost, setGhost] = useState<null | { x: number; y: number; s: number; r: number }>(null);
  const el = useRef<HTMLDivElement>(null);
  const { width: W, height: H } = p.settings;
  const f = findClip(p, sel[0]), c = f?.clip, m = mediaOf(p, c);
  const visual = c && f.track.kind === "video" && !f.track.hidden && !f.track.locked && c.source.type !== "adjustment" && frame >= c.start && frame < c.start + c.duration;
  // Two fingers on the trackpad, or ⌘, Ctrl or Alt with the wheel, change the size of the selected clip.
  const near = useRef<number | null>(null);
  usePinch(el, (by, _x, _y, done) => {
    if (!visual || !c || draft || playing || overlay) return void (near.current = null);
    if (done) { near.current = null; setTimeout(() => setGhost(null), 80); return void settle(); }
    const l = local(c), t = c.transform; near.current ??= at(t.scale, l); near.current = Math.max(0.02, Math.min(20, near.current * by)); let s = near.current; if (Math.abs(s - 1) < 0.012) s = 1; s = Math.round(s * 1000) / 1000;
    setGhost({ x: at(t.x, l), y: at(t.y, l), s, r: at(t.rotation, l) }); send(c, { scale: s }, "Resize");
  });
  const pt = (e: { clientX: number; clientY: number }) => { const b = el.current!.getBoundingClientRect(); return [(e.clientX - b.left) / k - W / 2, (e.clientY - b.top) / k - H / 2] as const; };
  const drag = (e: React.PointerEvent, move: (m: PointerEvent) => void, up: () => void) => { e.stopPropagation(); (e.target as HTMLElement).setPointerCapture(e.pointerId); const t = e.target as HTMLElement; const end = () => { t.removeEventListener("pointermove", move); t.removeEventListener("pointerup", end); t.removeEventListener("pointercancel", end); up(); }; t.addEventListener("pointermove", move); t.addEventListener("pointerup", end); t.addEventListener("pointercancel", end); };

  if (overlay?.mode === "track" && c && m) {
    const go = (q: { x: number; y: number; w: number; h: number }) => {
      const point = overlay.how === "point", [x, y] = toSource(p, c, m, q.x + q.w / 2, q.y + q.h / 2), [bw, bh] = base(p, c, m), s = at(c.transform.scale, local(c));
      const cr = c.crop ?? [0, 0, 0, 0], w = point ? 0.06 : (q.w / (bw * s)) * (1 - cr[0] - cr[2]), h = point ? (0.06 * m.width) / m.height : (q.h / (bh * s)) * (1 - cr[1] - cr[3]);
      put({ overlay: null }); setBox(null);
      if (x < 0 || y < 0 || x > 1 || y > 1) return toast("Draw inside the picture");
      task("track", { clip: c.id, mode: overlay.how, region: { x, y, w, h }, frame: now() });
    };
    return <div ref={el} className="overlay aim" onPointerDown={(e) => { const [x, y] = pt(e); const q = { x, y, w: 0, h: 0 }; if (overlay.how === "point") return go(q); setBox(q); drag(e, (m) => { const [a, b] = pt(m); Object.assign(q, { x: Math.min(x, a), y: Math.min(y, b), w: Math.abs(a - x), h: Math.abs(b - y) }); setBox({ ...q }); }, () => { if (q.w * k < 8 || q.h * k < 8) { setBox(null); toast("Drag a box around what you want to follow"); } else go(q); }); }}>
      {box && <i className="region" style={{ left: (box.x + W / 2) * k, top: (box.y + H / 2) * k, width: box.w * k, height: box.h * k }} />}
      <p className="hint">{overlay.how === "point" ? "Click a spot with clear contrast" : overlay.how === "face" ? "Drag a box around the face" : "Drag a box around what to follow"}<button onClick={() => put({ overlay: null })}>Cancel</button></p></div>;
  }
  if (overlay?.mode === "path" && c) {
    return <Pen c={c} k={k} W={W} H={H} />;
  }
  const pick = (e: React.PointerEvent) => {
    if (e.button || playing) return;
    const [x, y] = pt(e), fr = now();
    const hit = [...p.sequences.find((s) => s.id === p.active_sequence)!.tracks].reverse().filter((t) => t.kind === "video" && !t.hidden && !t.locked).flatMap((t) => t.clips.filter((c) => fr >= c.start && fr < c.start + c.duration && c.source.type !== "adjustment")).find((c) => { const [w, h] = base(p, c, mediaOf(p, c)), solid = corners(p, c, w, h, fr); if (solid) return within(solid, x, y); const t = c.transform, l = local(c), r = (-at(t.rotation, l) * Math.PI) / 180, dx = x - at(t.x, l), dy = y - at(t.y, l), s = at(t.scale, l); return Math.abs(dx * Math.cos(r) - dy * Math.sin(r)) <= (w * s * at(t.scale_x, l)) / 2 && Math.abs(dx * Math.sin(r) + dy * Math.cos(r)) <= (h * s * at(t.scale_y, l)) / 2; });
    put({ sel: hit ? [hit.id] : [] });
    if (hit && !draft) grab(e, hit);
  };
  const send = (c: Clip, props: Record<string, number>, name: string) => { const f = local(c); live(`${c.id}:move:${f}`, Object.entries(props).map(([k, v]) => ({ operation: "set_property", clip_id: c.id, property: "transform." + k, value: v, frame: (c.transform as any)[k].keyframes?.length ? f : undefined })), name); };
  const grab = (e: React.PointerEvent, c: Clip) => {
    const [x0, y0] = pt(e), l = local(c), ox = at(c.transform.x, l), oy = at(c.transform.y, l), s = at(c.transform.scale, l), r = at(c.transform.rotation, l); let moved = false;
    // Half of the room it takes, also when it is turned. It holds on to the middle and to the edges of the frame, unless ⌘ or Ctrl is held.
    const [w0, h0] = base(p, c, mediaOf(p, c)), q0 = (r * Math.PI) / 180, w = Math.abs(w0 * s * at(c.transform.scale_x, l)), h = Math.abs(h0 * s * at(c.transform.scale_y, l)), hw = (w * Math.abs(Math.cos(q0)) + h * Math.abs(Math.sin(q0))) / 2, hh = (w * Math.abs(Math.sin(q0)) + h * Math.abs(Math.cos(q0))) / 2;
    const hold = (v: number, half: number, side: number): [number, number | null] => { for (const [to, line] of [[0, 0], [half - side, -side], [side - half, side]] as const) if (Math.abs(v - to) * k < 6) return [to, line]; return [v, null]; };
    drag(e, (q) => { const [x, y] = pt(q); let nx = ox + x - x0, ny = oy + y - y0; if (!moved && Math.hypot(nx - ox, ny - oy) * k < 3) return; moved = true; let lx: number | null = null, ly: number | null = null; if (!q.metaKey && !q.ctrlKey) { [nx, lx] = hold(nx, hw, W / 2); [ny, ly] = hold(ny, hh, H / 2); } setLines({ x: lx, y: ly }); setGhost({ x: nx, y: ny, s, r }); send(c, { x: Math.round(nx), y: Math.round(ny) }, "Move in frame"); }, () => { setLines({ x: null, y: null }); setTimeout(() => setGhost(null), 80); if (moved) settle(); });
  };
  /** Where the corners can be held. A video that fills the frame, or is larger, keeps them inside the picture, so they can always be reached. */
  const grips = (x: number, y: number, hw: number, hh: number, r: number): [number, number, string][] => {
    const q = (r * Math.PI) / 180, on = (u: number, v: number): [number, number] => [(x + u * Math.cos(q) - v * Math.sin(q) + W / 2) * k, (y + u * Math.sin(q) + v * Math.cos(q) + H / 2) * k], hold = ([a, b]: [number, number]): [number, number] => [Math.max(9, Math.min(W * k - 9, a)), Math.max(9, Math.min(H * k - 9, b))];
    const c: [number, number][] = [[-hw, -hh], [hw, -hh], [-hw, hh], [hw, hh]], top = on(0, -hh), away = 20, up = hold([top[0] + Math.sin(q) * away, top[1] - Math.cos(q) * away]);
    return [...c.map(([u, v]) => { const a = ((Math.atan2(v, u) * 180) / Math.PI + r + 360) % 180; return [...hold(on(u, v)), a < 22.5 || a > 157.5 ? "ew-resize" : a < 67.5 ? "nwse-resize" : a < 112.5 ? "ns-resize" : "nesw-resize"] as [number, number, string]; }), [...up, "grab"]];
  };
  let frameEl = null;
  const [bw, bh] = c && visual ? base(p, c, m) : [0, 0], solid = c && visual ? corners(p, c, bw, bh, frame, ghost ?? undefined) : null;
  if (solid) frameEl = playing || draft || !solid.length ? null : <svg className="solid" width={W * k} height={H * k}><polygon points={solid.map(([x, y]) => `${(x + W / 2) * k},${(y + H / 2) * k}`).join(" ")} /></svg>;
  else if (visual && c && !playing && !draft) {
    const t = c.transform, l = local(c), [w, h] = base(p, c, m), g = ghost ?? { x: at(t.x, l), y: at(t.y, l), s: at(t.scale, l), r: at(t.rotation, l) };
    const sx = g.s * at(t.scale_x, l), sy = g.s * at(t.scale_y, l);
    const size = (e: React.PointerEvent) => { const s0 = g.s, [a, b] = pt(e), d0 = Math.max(24 / k, Math.hypot(a - g.x, b - g.y)); drag(e, (q) => { const [x, y] = pt(q); const s = Math.max(0.02, Math.round((s0 * Math.hypot(x - g.x, y - g.y)) / d0 * 1000) / 1000); setGhost({ ...g, s }); send(c, { scale: s }, "Resize"); }, () => { setTimeout(() => setGhost(null), 80); settle(); }); };
    const turn = (e: React.PointerEvent) => drag(e, (q) => { const [x, y] = pt(q); let r = (Math.atan2(y - g.y, x - g.x) * 180) / Math.PI + 90; if (r > 180) r -= 360; if (q.shiftKey) r = Math.round(r / 15) * 15; else for (const s of [-90, 0, 90, 180, -180]) if (Math.abs(r - s) < 3) r = s; r = Math.round(r * 10) / 10; setGhost({ ...g, r }); send(c, { rotation: r }, "Rotate"); }, () => { setTimeout(() => setGhost(null), 80); settle(); });
    frameEl = <><div className="frame" style={{ left: (g.x + W / 2) * k, top: (g.y + H / 2) * k, width: w * sx * k, height: h * sy * k, transform: `translate(-50%,-50%) rotate(${g.r}deg)` }} />{grips(g.x, g.y, w * sx / 2, h * sy / 2, g.r).map(([x, y, cur], i) => <b key={i} className={cx("pullbox", i === 4 && "turn")} title={i === 4 ? "Drag to turn" : "Drag to make it smaller or bigger"} style={{ left: x, top: y, cursor: cur }} onPointerDown={i === 4 ? turn : size} />)}</>;
  }
  const mask = overlay?.mode === "mask" ? c?.masks.find((m) => m.id === overlay.id) : null;
  let maskEl = null;
  if (mask && c && visual) {
    // A mask belongs to the clip, so its handles go through the clip's position, size and rotation.
    const lt = local(c), tr = c.transform, a0 = (at(tr.rotation, lt) * Math.PI) / 180, sx = at(tr.scale, lt) * at(tr.scale_x, lt) || 0.01, sy = at(tr.scale, lt) * at(tr.scale_y, lt) || 0.01, X = at(tr.x, lt), Y = at(tr.y, lt), AX = at(tr.anchor_x, lt), AY = at(tr.anchor_y, lt);
    const out = (x: number, y: number) => { const u = (x - AX) * sx, v = (y - AY) * sy; return [X + u * Math.cos(a0) - v * Math.sin(a0), Y + u * Math.sin(a0) + v * Math.cos(a0)]; }, into = (e: { clientX: number; clientY: number }) => { const [x, y] = pt(e), u = x - X, v = y - Y; return [(u * Math.cos(a0) + v * Math.sin(a0)) / sx + AX, (-u * Math.sin(a0) + v * Math.cos(a0)) / sy + AY]; };
    const l = local(c), g = { x: at(mask.x, l), y: at(mask.y, l), w: at(mask.width, l), h: at(mask.height, l), r: at(mask.rotation, l) };
    const put2 = (v: Record<string, number>) => live(`${mask.id}:${l}`, Object.entries(v).map(([n, x]) => ({ operation: "set_property", clip_id: c.id, property: `masks.${mask.id}.${n}`, value: Math.round(x), frame: (mask as any)[n].keyframes?.length ? l : undefined })), "Change mask");
    maskEl = <div className={cx("frame mask", mask.shape)} style={{ left: (out(g.x, g.y)[0] + W / 2) * k, top: (out(g.x, g.y)[1] + H / 2) * k, width: g.w * sx * k, height: g.h * sy * k, transform: `translate(-50%,-50%) rotate(${g.r + at(tr.rotation, lt)}deg)` }} onPointerDown={(e) => { const [a, b] = into(e); drag(e, (q) => { const [x, y] = into(q); put2({ x: g.x + x - a, y: g.y + y - b }); }, settle); }}>
      <b className="c3" onPointerDown={(e) => drag(e, (q) => { const [x, y] = into(q), t = (-g.r * Math.PI) / 180, u = x - g.x, v = y - g.y; put2({ width: Math.max(8, Math.abs(u * Math.cos(t) - v * Math.sin(t)) * 2), height: Math.max(8, Math.abs(u * Math.sin(t) + v * Math.cos(t)) * 2) }); }, settle)} /></div>;
  }
  let pathEl = null;
  const kx = c?.transform.x.keyframes ?? [], ky = c?.transform.y.keyframes ?? [];
  if (visual && c && showPath && !playing && !draft && !mask && kx.length + ky.length > 1) {
    // The point under the hand is drawn from here at once; the picture follows as fast as it can.
    const moved = (q: any, v: number) => (hold ? { ...q, keyframes: [...(q.keyframes ?? []).filter((x: any) => x.frame !== hold.f), { easing: "linear", ...(q.keyframes ?? []).find((x: any) => x.frame === hold.f), frame: hold.f, value: v }].sort((a: any, b: any) => a.frame - b.frame) } : q), px = moved(c.transform.x, hold?.x ?? 0), py = moved(c.transform.y, hold?.y ?? 0);
    const at2 = (f: number) => [(at(px, f) + W / 2) * k, (at(py, f) + H / 2) * k], fr = [...new Set([...kx, ...ky].map((q) => q.frame))].sort((a, b) => a - b), n = Math.min(160, Math.max(2, c.duration));
    const dot = (f: number) => (e: React.PointerEvent) => { const [a, b] = pt(e), x0 = at(c.transform.x, f), y0 = at(c.transform.y, f); let on = false; drag(e, (q) => { const [x, y] = pt(q); if (!on && Math.hypot(x - a, y - b) * k < 3) return; on = true; const v = { f, x: Math.round(x0 + x - a), y: Math.round(y0 + y - b) }; setHold(v); live(`${c.id}:path:${f}`, [["x", v.x], ["y", v.y]].map(([p, v]) => ({ operation: "set_property", clip_id: c.id, property: "transform." + p, value: v, frame: f })), "Move path point"); }, () => { setTimeout(() => setHold(null), 120); if (on) settle(); else { touch(); seek(c.start + f); } }); };
    pathEl = <><svg className="mpath" aria-hidden><polyline points={Array.from({ length: n + 1 }, (_, i) => at2((i / n) * (c.duration - 1)).join(",")).join(" ")} /></svg>{fr.map((f) => { const [x, y] = at2(f); return <b key={f} className={cx("pdot", f === frame - c.start && "on")} style={{ left: x, top: y }} title="Drag to move this point. Click to go to it." onPointerDown={dot(f)} />; })}</>;
  }
  return <div ref={el} className="overlay" onPointerDown={pick} onDoubleClick={(e) => { if (c?.source.type === "text" && !(e.target as HTMLElement).closest(".pullbox")) editWords(c.id); }}>{lines.x !== null && <i className="snapline" style={{ left: Math.max(0, Math.min(W * k - 1, (lines.x + W / 2) * k)), top: 0, bottom: 0, width: 1 }} />}{lines.y !== null && <i className="snapline" style={{ top: Math.max(0, Math.min(H * k - 1, (lines.y + H / 2) * k)), left: 0, right: 0, height: 1 }} />}{frameEl}{maskEl}{pathEl}</div>;
}
/** The pen for motion paths. The line is drawn straight into the page, without waiting for anything else, so it keeps up with the hand.
 *  One stroke draws freely; single clicks place points, and a double click or Enter ends the path. */
function Pen({ c, k, W, H }: { c: Clip; k: number; W: number; H: number }) {
  const el = useRef<HTMLDivElement>(null), line = useRef<SVGPathElement>(null), tip = useRef<SVGCircleElement>(null), pts = useRef<[number, number][]>([]), next = useRef<[number, number] | null>(null), due = useRef(0), [n, setN] = useState(0);
  const pt = (e: { clientX: number; clientY: number }): [number, number] => { const b = el.current!.getBoundingClientRect(); return [(e.clientX - b.left) / k - W / 2, (e.clientY - b.top) / k - H / 2]; };
  const show = () => { due.current = 0; const l = next.current ? [...pts.current, next.current] : pts.current, s = l.map(([x, y]) => [(x + W / 2) * k, (y + H / 2) * k]); if (!s.length) return line.current?.setAttribute("d", "");
    // Through the middle of each pair of points, which rounds off the small steps of a hand.
    let d = `M${s[0][0].toFixed(1)} ${s[0][1].toFixed(1)}`; for (let i = 1; i < s.length - 1; i++) d += `Q${s[i][0].toFixed(1)} ${s[i][1].toFixed(1)} ${((s[i][0] + s[i + 1][0]) / 2).toFixed(1)} ${((s[i][1] + s[i + 1][1]) / 2).toFixed(1)}`; const z = s[s.length - 1]; if (s.length > 1) d += `L${z[0].toFixed(1)} ${z[1].toFixed(1)}`;
    line.current?.setAttribute("d", d); tip.current?.setAttribute("cx", String(z[0])); tip.current?.setAttribute("cy", String(z[1])); };
  const soon = () => { if (!due.current) due.current = requestAnimationFrame(show); };
  const done = (free: boolean) => {
    const p = pts.current; pts.current = []; next.current = null; if (p.length < 2) { setN(0); soon(); return void toast("Draw a line, or click two or more points"); }
    put({ overlay: null }); if (!free) return void pathKeys(c, p, "round", "Draw motion path");
    // Rounded a little, then only as many points as the shape needs.
    let q = p; for (let r = 0; r < 2; r++) q = q.map((v, i) => (i && i < q.length - 1 ? [(q[i - 1][0] + v[0] * 2 + q[i + 1][0]) / 4, (q[i - 1][1] + v[1] * 2 + q[i + 1][1]) / 4] : v)) as [number, number][];
    let off = 5 / k, l = thin(q, off); const most = Math.max(3, Math.min(24, Math.floor(c.duration / 4))); while (l.length > most) { off *= 1.35; l = thin(q, off); } if (l.length === 2) l = [l[0], q[Math.floor(q.length / 2)], l[1]]; pathKeys(c, l, "round", "Draw motion path");
  };
  const down = (e: React.PointerEvent) => {
    if (e.button) return; e.preventDefault(); const t = el.current!; t.setPointerCapture(e.pointerId); const a = pt(e), had = pts.current.length; let free = false; next.current = null; pts.current.push(a); soon();
    const move = (q: PointerEvent) => { if (had) return; for (const m of q.getCoalescedEvents?.().length ? q.getCoalescedEvents() : [q]) { const v = pt(m), l = pts.current[pts.current.length - 1]; if (Math.hypot(v[0] - l[0], v[1] - l[1]) * k > (free ? 2 : 5)) { free = true; pts.current.push(v); } } soon(); };
    const up = () => { t.removeEventListener("pointermove", move); t.removeEventListener("pointerup", up); t.removeEventListener("pointercancel", up); if (free) done(true); else setN(pts.current.length); };
    t.addEventListener("pointermove", move); t.addEventListener("pointerup", up); t.addEventListener("pointercancel", up);
  };
  useEffect(() => { const f = (e: KeyboardEvent) => { if (e.key === "Enter" && pts.current.length > 1) { e.preventDefault(); e.stopPropagation(); done(false); } if (e.key === "Backspace" && pts.current.length) { e.preventDefault(); e.stopPropagation(); pts.current.pop(); setN(pts.current.length); soon(); } }; addEventListener("keydown", f, true); return () => { removeEventListener("keydown", f, true); cancelAnimationFrame(due.current); }; });
  return <div ref={el} className="overlay aim" onPointerDown={down} onPointerMove={(e) => { if (n && !e.buttons) { next.current = pt(e); soon(); } }} onDoubleClick={() => { pts.current.pop(); done(false); }}><svg className="mpath pen"><path ref={line} /><circle ref={tip} r={4} cx={-20} cy={-20} />{pts.current.slice(0, n).map(([x, y], i) => <rect key={i} x={(x + W / 2) * k - 3.5} y={(y + H / 2) * k - 3.5} width={7} height={7} />)}</svg>
    <p className="hint" onPointerDown={(e) => e.stopPropagation()}>{n ? `${n} ${n === 1 ? "point" : "points"}. Double-click or press Enter to finish` : "Draw in one stroke, or click point by point"}{n > 1 && <button onClick={() => done(false)}>Finish</button>}<button onClick={() => put({ overlay: null })}>Cancel</button></p></div>;
}
/** Lines that help with framing. They are never part of the video. */
function Guides() {
  const g = useApp((s) => s.settings.guides), { w, h, on, zone } = useZone();
  return <>{g && g !== "none" && <svg className="gl" aria-hidden preserveAspectRatio="none" viewBox="0 0 100 100"><path d={g === "thirds" ? "M33.33 0V100M66.67 0V100M0 33.33H100M0 66.67H100" : g === "centre" ? "M50 0V100M0 50H100" : Array.from({ length: 11 }, (_, i) => `M${(i + 1) * 8.333} 0V100M0 ${(i + 1) * 8.333}H100`).join("")} /></svg>}{on && <ZoneLines w={w} h={h} zone={zone} />}</>;
}
/** Opens the words of a title for typing. */
export const editWords = (id: string) => { put({ sel: [id], right: "props", rightOpen: true, clipTab: "text", focus: "clip" }); setTimeout(() => { const t = document.querySelector<HTMLTextAreaElement>('.right textarea[aria-label="Text"], textarea[aria-label="Text"]'); t?.focus(); t?.select(); }, 90); };
/** A plain title at the playhead, with its words ready to be typed over. */
export const addText = async (id = "plain") => { const p = project(); if (!p) return; const had = new Set(allClips(p).map((c) => c.id)), name = app().lib?.texts.find((t) => t.id === id)?.name ?? "Text"; await place({ kind: "text", id, label: name }); const n = app().sel[0]; if (n && !had.has(n)) editWords(n); };
/** The time, and a place to type one: 12 is twelve seconds, 1:05 is a minute and five, 0:01:05:12 adds frames. */
function Clock({ p }: { p: Project }) {
  const f = usePlay((s) => s.frame), [t, set] = useState<string | null>(null), r = p.settings.fps;
  const go = () => { const n = (t ?? "").trim().split(/[:;]/).map((x) => parseFloat(x.replace(",", ".") || "0")), v = r.num / r.den; set(null); if (!t?.trim() || n.some((x) => !isFinite(x)) || n.length > 4) return; const s = n.length === 4 ? n[0] * 3600 + n[1] * 60 + n[2] + n[3] / v : n.reduce((a, x) => a * 60 + x, 0); touch(); seek(s * v); };
  return <span className="clock">{t === null ? <button title="Click to type a time to go to" onClick={() => set("")}><b>{timecode(f, r)}</b></button> : <input autoFocus aria-label="Go to this time" placeholder="0:05" value={t} onChange={(e) => set(e.target.value)} onBlur={go} onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Enter") e.currentTarget.blur(); if (e.key === "Escape") { set(null); } }} />} / {timecode(length(p), r)}</span>;
}
/** The size of the selected clip, one click away from the picture. */
function Size() {
  const p = useProject(), sel = useApp((s) => s.sel), f = findClip(p, sel[0]), c = f?.clip, k = usePlay((s) => (c?.transform.scale.keyframes?.length ? s.frame : 0));
  if (!c || !shown(f) || f!.track.locked) return null;
  const v = at(c.transform.scale, Math.max(0, Math.min(c.duration - 1, k - c.start)));
  return <span className="sizer" data-help="sizer" role="group" aria-label="Size of the selected clip"><Icon label="Make it smaller" onClick={() => resize(1 / 1.1)}><Minus size={13} /></Icon><button title="Back to 100 %" onClick={() => resizeTo("one")}>{Math.round(v * 100)}%</button><Icon label="Make it bigger" onClick={() => resize(1.1)}><Plus size={13} /></Icon><button title="Show all of it, with bars if needed" onClick={() => resizeTo("fit")}>Fit</button><button title="Cover the whole frame" onClick={() => resizeTo("fill")}>Fill</button></span>;
}
function Scrub({ p }: { p: Project }) {
  const f = usePlay((s) => s.frame), n = Math.max(1, length(p) - 1), el = useRef<HTMLDivElement>(null);
  const go = (x: number) => { const b = el.current!.getBoundingClientRect(); touch(); seek(((x - b.left) / b.width) * n); };
  return <div className="scrub" ref={el} role="slider" aria-label="Position" aria-valuemin={0} aria-valuemax={n} aria-valuenow={f} tabIndex={-1} onPointerDown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); go(e.clientX); }} onPointerMove={(e) => e.buttons & 1 && go(e.clientX)}><i style={{ width: `${Math.min(100, (f / n) * 100)}%` }} /><b style={{ left: `${Math.min(100, (f / n) * 100)}%` }} /></div>;
}
function Meter() { const p = usePlay((s) => s.peaks); const w = (v: number) => `${Math.min(100, Math.max(0, (20 * Math.log10(Math.max(v, 1e-5)) + 54) / 54 * 100))}%`; return <span className="meter" aria-hidden>{p.map((v, i) => <i key={i}><b style={{ width: w(v) }} className={v > 0.98 ? "hot" : ""} /></i>)}</span>; }
export function cutsFrom(p: Project | null) { return [...new Set([0, length(p), ...allClips(p).flatMap((c) => [c.start, c.start + c.duration])])].sort((a, b) => a - b); }
export async function saveFrame() { const p = project(); if (!p) return; const f = await pickSave("Save frame", `${p.name} ${timecode(now(), p.settings.fps).replace(/:/g, ".")}.png`, [{ name: "PNG image", extensions: ["png"] }]); if (f) call("save_frame", { path: f, frame: now() }).then((r) => toast("Frame saved", "good", { label: "Show", run: () => reveal(r.path) })).catch(fail); }

export function Preview() {
  const p = useProject()!, holder = useRef<HTMLDivElement>(null), cv = useRef<HTMLCanvasElement>(null);
  const [box, setBox] = useState([0, 0]);
  const viewing = useSource(), aside = useWs().monitor !== "off", src = aside ? null : viewing, playing = usePlay((s) => s.playing) && !(aside && viewing), status = useApp((s) => s.status), full = useApp((s) => s.full), settings = useApp((s) => s.settings), draft = useApp((s) => s.st?.draft), range = useApp((s) => s.range);
  const last = useApp((s) => s.media[0]), [look, setLook] = useState<Look>({ zoom: 0, guides: [], compare: false });
  const empty = length(p) === 0 && !status?.demo && !src;
  const { width: W, height: H } = src ? (src.m.width ? src.m : { width: 1280, height: 720 }) : p.settings;
  useEffect(() => { canvas = cv.current; paint(); frames(); const o = new ResizeObserver(([e]) => setBox([e.contentRect.width, e.contentRect.height])); o.observe(holder.current!); return () => { o.disconnect(); canvas = null; }; }, []);
  const [dw, dh] = status?.demo && pixels && !src ? [pixels.width, pixels.height] : [W, H];
  const k = Math.max(0.01, src && look.zoom ? look.zoom / devicePixelRatio : Math.min(box[0] / dw, box[1] / dh));
  const vol = settings.volume ?? 1, loop = !!status?.loop;
  return <section className={cx("preview", full && "full")} aria-label="Preview" data-help="player" onPointerDownCapture={() => { if (aside && viewing) release(); }}>
    {src ? <SourceHead {...src} look={look} set={(l) => setLook({ ...look, ...l })} /> : <header>{last && !aside && !status?.demo ? <span className="ab"><button className="on">Timeline</button><button onClick={() => openSource(last)}>Media</button></span> : <strong>{status?.demo ? "Template preview" : "Timeline"}</strong>}
      <Select label="Preview quality" value={String(status?.quality ?? 0)} options={[["0", "Auto quality"], [String(Math.max(W, H)), "Full quality"], [String(Math.round(Math.max(W, H) / 2)), "Half"], [String(Math.round(Math.max(W, H) / 4)), "Quarter"]]} onChange={(v) => call("quality", { value: +v }).then(() => put({ status: { ...app().status!, quality: +v } }))} />
      <span className="grow" />{draft && <span className="ab"><button className={cx(!draft.after && "on")} onClick={() => act("ai_view", { after: false })}>Before</button><button className={cx(draft.after && "on")} onClick={() => act("ai_view", { after: true })}>After</button></span>}
      {status?.demo && <Icon label="Close template preview" onClick={() => call("template_demo_end").then(() => act("state"))}><X size={14} /></Icon>}
      {!status?.demo && !draft && <Size />}{!status?.demo && <SafeSelect />}<Icon className="cam" label="Save this frame as a picture" onClick={saveFrame}><Camera size={14} /></Icon></header>}
    <div className={cx("holder", !!src && look.zoom > 0 && "zoomed")} ref={holder}><div className="stage" style={{ width: dw * k, height: dh * k }}><canvas ref={cv} />
      {empty ? <div className="start"><p>Import footage or drag it onto the timeline to begin.</p></div> : src ? <SourceOverlay {...src} look={look} w={dw * k} h={dh * k} /> : !status?.demo && <><Guides /><Overlay k={k} /></>}{status?.error && <p className="hint bad">{status.error}</p>}</div></div>
    {src ? <SourceControls {...src} /> : <><Scrub p={p} />
    <footer><Clock p={p} /><span className="grow" /><Icon label="Go to start (Home)" onClick={() => { touch(); seek(0); }}><ChevronFirst size={16} /></Icon><Icon label="Previous frame (←)" onClick={() => { touch(); seek(now() - 1); }}><StepBack size={15} /></Icon>
      <Icon label={playing ? "Pause (Space)" : "Play (Space)"} className="big" onClick={() => { touch(); play(); }}>{playing ? <Pause size={18} fill="currentColor" /> : <Play size={18} fill="currentColor" />}</Icon>
      <Icon label="Next frame (→)" onClick={() => { touch(); seek(now() + 1); }}><StepForward size={15} /></Icon><Icon label="Go to end (End)" onClick={() => { touch(); seek(length(p) - 1); }}><ChevronLast size={16} /></Icon>
      <Icon label={range ? "Loop the selected range" : "Loop"} on={loop} onClick={() => call("loop", { range: loop ? null : range ?? [0, length(p)] }).then(() => put({ status: { ...app().status!, loop: loop ? null : range ?? [0, length(p)] } }))}><Repeat size={14} /></Icon><span className="grow" />
      <Meter /><Icon label={vol > 0 ? "Mute" : "Unmute"} onClick={() => volume(vol > 0 ? 0 : 1)}>{vol > 0 ? <Volume2 size={15} /> : <VolumeX size={15} />}</Icon><div className="vol"><Slider label="Volume" value={vol} min={0} max={1.5} digits={2} num={false} home={1} onChange={(v) => volume(v)} /></div><div className="shape"><Select label="Frame shape" value={aspectOf(W, H)} options={ASPECTS.map((a) => [a[0], a[0]])} onChange={setAspect} /></div><Icon label={full ? "Leave full view (Esc)" : "Full view (F)"} on={full} onClick={() => put({ full: !full })}><Maximize2 size={13} /></Icon></footer></>}
  </section>;
}
export const volume = (v: number) => { put({ settings: { ...app().settings, volume: v } }); call("volume", { value: v }).catch(() => {}); };
export { edit };
