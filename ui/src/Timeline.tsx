import { AudioLines, ChevronDown, Lock, LockOpen, LayoutPanelTop, Maximize, Minus, Plus, Eye, EyeOff, Volume2, VolumeX } from "lucide-react";
import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { addKey, canCrop, crop, duplicateMenu, keyMenuFor, layoutMenu, linked, mates, raise, separateMenu, together, toggleGroup, toggleLink } from "./actions";
import { edgeScroll, usePinch } from "./gestures";
import { hint } from "./shortcuts";
import { act, allClips, app, call_edit_key, cutAll, cutTo, edit, fail, findClip, image, length, mediaOf, now, overAll, place, project, put, rate, seek, toast, useApp, usePlay, useProject, wave, type DragItem, type MenuItem } from "./hooks";
import { call } from "./api";
import { addLayer } from "./panels/Layers";
import { addCamera } from "./panels/Space";
import { touch } from "./Preview";
import { removeSel, splitAt } from "./timeline/edits";
import { Keys } from "./timeline/Keys";
import { FlagLines, Flags, MarkerCard } from "./timeline/Markers";
import { ClipBar, ToolBar } from "./timeline/tools";
import { at, fps, timecode, type Clip, type Media, type Project, type Track, sourceAt } from "./types";
import { cx, Icon, menu, Slider } from "./ui";
import { ROWS, setWs, useWs } from "./workspace";

export { removeSel, splitAt };
export const HEAD = 176; const TICKS = 26, FLAGS = 18;
const rows = (tracks: Track[]) => [...tracks.filter((t) => t.kind === "video").reverse(), ...tracks.filter((t) => t.kind === "audio")];
/** What happens to clips that are in the way of a dropped one. */
const cover = () => app().settings.drop_over === "cover", onto = () => (cover() ? "overwrite" : "above");
type Drag = { mode: "move" | "start" | "end"; ids: string[]; delta: number; row: number; line: number | null; fresh: boolean; main: string; lone: boolean; /** Something is in the way, so it goes on a free track above. */ over?: boolean };

const strips = new Map<string, Promise<{ img: HTMLImageElement; count: number; interval: number; w: number; h: number }>>();
/** The whole file as one long row of small pictures. */
export function filmstrip(m: Media) {
  let s = strips.get(m.path);
  if (!s) { s = (async () => { const i = m.kind === "video" ? await call("strip", { media: m.id }) : { count: 1, interval: 1e9, w: 0, h: 0 }; const u = await image(m.kind === "video" ? "strip" : "thumb", { media: m.id }, m.path); const img = new Image(); img.src = u; await img.decode(); return { img, ...i, w: i.w || img.width, h: i.h || img.height }; })(); s.catch(() => setTimeout(() => strips.delete(m.path), 5000)); strips.set(m.path, s); }
  return s;
}
const Picture = memo(function Picture({ c, m, zoom, a, b, h, r, audio }: { c: Clip; m: Media; zoom: number; a: number; b: number; h: number; r: number; audio: boolean }) {
  const el = useRef<HTMLCanvasElement>(null), w = Math.max(1, Math.round(b - a)), drawn = useRef(0);
  useEffect(() => {
    let live = true;
    // During a zoom the picture that is there is stretched, and drawn sharp once when the zoom rests.
    const draw = () => { drawn.current = zoom; const cv = el.current!, d = Math.min(2, devicePixelRatio); cv.width = w * d; cv.height = h * d; const g = cv.getContext("2d")!; g.scale(d, d);
    const src = sourceAt(c, r), sound = m.has_audio && (audio || (m.kind === "video" && !c.audio.muted)), wh = audio ? h : 14, top = h - wh;
    if (!audio && m.kind !== "audio") filmstrip(m).then((s) => { if (!live) return; const tw = Math.max(20, (top + (sound ? 0 : wh)) * (s.w / s.h)), hh = sound ? top : h; for (let x = Math.floor(a / tw) * tw; x < b; x += tw) { const i = Math.min(s.count - 1, Math.max(0, Math.round(src((x + tw / 2) / zoom) / s.interval))); g.drawImage(s.img, i * s.w, 0, s.w, s.h, x - a, 0, tw, hh); } }).catch(() => {});
    if (sound) wave({ media: m.id }).then((v) => {
      if (!live) return; g.fillStyle = audio ? "rgba(6,14,14,.55)" : "rgba(8,12,14,.72)"; if (!audio) g.fillRect(0, top, w, wh); g.fillStyle = audio ? "rgba(210,255,240,.78)" : "#43c98a"; const vol = c.audio.muted ? 0 : Math.min(1.6, 10 ** (at(c.audio.volume_db, 0) / 40)); g.beginPath();
      const s = src((a + 0) / zoom) * 40, e = src((a + w) / zoom) * 40, line = !c.speed.keyframes?.length;
      for (let x = 0; x < w; x++) { const i0 = line ? s + ((e - s) * x) / w : src((a + x) / zoom) * 40, i1 = line ? s + ((e - s) * (x + 1)) / w : src((a + x + 1) / zoom) * 40; let pk = 0; for (let i = Math.floor(Math.min(i0, i1)); i <= Math.max(i0, i1) && i < v.length; i++) if (v[i] > pk) pk = v[i]; const y = Math.min(1, (pk / 255) ** 1.4 * vol) * (wh / 2 - 1); g.rect(x, top + wh / 2 - y, 1, Math.max(0.6, y * 2)); }
      g.fill();
    }).catch(() => {}); };
    const wait = drawn.current && drawn.current !== zoom ? window.setTimeout(draw, 110) : (draw(), 0);
    return () => { live = false; clearTimeout(wait); };
  }, [c.source_in, c.duration, c.reverse, c.speed, c.audio.volume_db, c.audio.muted, m.path, zoom, a, b, h]);
  return <canvas ref={el} style={{ left: a, width: w, height: h }} />;
});

const ClipView = memo(function ClipView({ c, t, m, h, zoom, on, dx, dy, trim, alt, x0, x1, down, ctx, fpsv, shade, tint }: { c: Clip; t: Track; m?: Media; h: number; zoom: number; on: boolean; dx: number; dy: number; trim: [number, number]; alt: boolean; x0: number; x1: number; down: (e: React.PointerEvent, c: Clip, t: Track) => void; ctx: (e: React.MouseEvent, c: Clip) => void; fpsv: number; shade: boolean; tint: string }) {
  const s = c.start + trim[0], d = Math.max(1, c.duration - trim[0] + trim[1]), left = s * zoom, wide = d * zoom, width = Math.max(2, wide > 9 ? wide - 2 : wide);
  const a = Math.max(0, Math.floor((x0 - left - 300) / 200) * 200), b = Math.min(width, Math.ceil((x1 - left + 300) / 200) * 200);
  const kind = c.source.type === "media" ? (t.kind === "audio" ? "audio" + tint : m?.offline ? "gone" : "video") : c.source.type;
  return <div data-clip={c.id} className={cx("clip", kind, width > 22 && "caps", alt && "alt", on && "on", !c.enabled && "off", shade && "shade")} style={{ left, width, height: h, transform: dx || dy ? `translate(${dx}px,${dy}px)` : undefined, zIndex: dx || dy ? 5 : undefined }} onPointerDown={(e) => down(e, c, t)} onContextMenu={(e) => ctx(e, c)} title={`${c.name}\n${timecode(c.duration, { num: Math.round(fpsv * 1000), den: 1000 })}`}>
    {m && !m.offline && b > a && <Picture c={trim[0] || trim[1] ? { ...c, source_in: c.source_in + trim[0], duration: d } : c} m={m} zoom={zoom} a={a} b={b} h={h} r={fpsv} audio={t.kind === "audio"} />}
    <span className="name" style={{ left: Math.max(0, Math.min(width - 40, x0 - left)) }}>{c.effects.length > 0 && <em>fx</em>}{c.speed.keyframes?.length ? <em>ramp</em> : c.speed.value !== 1 ? <em>{Math.round(c.speed.value * 100)}%</em> : null}{c.source.type === "text" ? c.source.text.content.replace(/\n/g, " ") : c.name}{m?.offline && " (missing)"}</span>
    {c.transition_in && <i className="tr in" style={{ width: Math.min(width, c.transition_in.duration * zoom) }} />}{c.transition_out && <i className="tr out" style={{ width: Math.min(width, c.transition_out.duration * zoom) }} />}
    {c.animation_in && <i className="an" title="In animation" style={{ left: 0, width: Math.min(width, c.animation_in.duration * zoom) }} />}{c.animation_out && <i className="an" title="Out animation" style={{ right: 0, width: Math.min(width, c.animation_out.duration * zoom) }} />}{c.animation_combo && <i className="an all" title="Combo animation" />}
    {c.audio.fade_in > 0 && <i className="fade in" style={{ width: Math.min(width, c.audio.fade_in * zoom) }} />}{c.audio.fade_out > 0 && <i className="fade out" style={{ width: Math.min(width, c.audio.fade_out * zoom) }} />}
    {zoom > 0.08 && <Keys c={c} zoom={zoom} a={x0 - left} b={x1 - left} on={on} locked={t.locked} />}</div>;
}, (a, b) => {
  // A track is a new object after any change on it. Only its kind and lock matter to a clip that stayed the same.
  for (const k of Object.keys(b) as (keyof typeof b)[]) if (a[k] !== b[k] && !(k === "t" && a.t.id === b.t.id && a.t.kind === b.t.kind && a.t.locked === b.t.locked)) return false;
  return true;
});
/** The block where one clip ends and the next begins. It shows the transition there, and a click chooses that place for one. */
const Joint = memo(function Joint({ x, h, clip, edge, has, on, name }: { x: number; h: number; clip: string; edge: "in" | "out"; has: boolean; on: boolean; name: string }) {
  const pick = () => put({ cut: { clip, edge }, tab: "transitions", leftOpen: true, right: "props" });
  return <button className={cx("joint", edge, has && "has", on && "on")} style={{ left: x, top: 2 + h / 2 }} title={name} aria-label={name} onPointerDown={(e) => e.stopPropagation()} onClick={pick} onContextMenu={(e) => { e.stopPropagation(); const f = findClip(project(), clip)?.clip, t = edge === "in" ? f?.transition_in : f?.transition_out; menu(e, [{ label: has ? "Change transition…" : "Add transition…", run: pick }, { label: "Use on every cut", off: !t, run: () => cutAll(t!) }, null, { label: "Remove transition", off: !has, run: () => cutTo({ clip, edge }, null) }]); }}>{has ? <svg viewBox="0 0 10 10"><path d="M0 1L5 5L0 9ZM10 1L5 5L10 9Z" /></svg> : <svg viewBox="0 0 10 10"><path d="M4.2 1h1.6v3.2H9v1.6H5.8V9H4.2V5.8H1V4.2h3.2Z" /></svg>}</button>;
});
/** True while a hand holds the playhead, and when the timeline was last scrolled by hand. */
let holding = false, away = 0;
function Playhead({ zoom, h, scroller }: { zoom: number; h: number; scroller: React.RefObject<HTMLDivElement | null> }) {
  // Behind the full preview nothing moves, so the blurred picture of the window is made once.
  const full = useApp((s) => s.full), held = useRef(0), f = usePlay((s) => (full && s.playing ? held.current : (held.current = s.frame))), playing = usePlay((s) => s.playing);
  useEffect(() => {
    const s = scroller.current; if (!s || holding) return; const x = f * zoom, w = s.clientWidth - HEAD, out = x > s.scrollLeft + w - (playing ? 30 : 4) || x < s.scrollLeft; if (!out) return;
    // While it plays, someone who scrolled away to look at something else is left alone for a moment.
    if (playing) { if (app().settings.follow_play !== false && performance.now() - away > 4000) s.scrollLeft = Math.max(0, x - 40); }
    else s.scrollLeft = Math.max(0, x - w / 2);
  }, [f, playing]);
  return <div className="playhead" style={{ transform: `translateX(${HEAD + f * zoom}px)`, height: h }} />;
}
/** The part of the playhead that can be held. It lives in the ruler, so it is never hidden behind clips or track names. */
const Handle = ({ zoom }: { zoom: number }) => <b className="phead" title="Drag to move through the video" style={{ transform: `translateX(${usePlay((s) => s.frame) * zoom}px)` }} />;
export const fit = () => { const p = project(), el = document.querySelector(".tl .scroll"); if (!p || !el) return; const n = length(p); if (n) put({ zoom: Math.min(24, Math.max(0.005, (el.clientWidth - HEAD - 40) / n)) }); el.scrollLeft = 0; requestAnimationFrame(() => (el.scrollLeft = 0)); };
/** Moves the view along by most of a screen, and the playhead with it. */
export const page = (d: 1 | -1) => { const el = document.querySelector(".tl .scroll"); if (!el) return; touch(); seek(now() + (d * (el.clientWidth - HEAD) * 0.8) / app().zoom); };
export function clipMenu(c: Clip): MenuItem[] {
  const p = project(), s = app().sel.includes(c.id) ? app().sel : [c.id], m = mediaOf(p, c), on = (commands: any[], l: string) => edit(commands, l);
  return [
    { label: "Split at playhead", key: hint("split"), run: () => splitAt(s, now()) }, { label: "Copy", key: hint("copy"), run: () => call("copy", { clips: s }).catch(fail) }, { label: "Paste look (effects and colour)", run: () => act("paste_look", { clips: s }) }, { label: "Duplicate", items: duplicateMenu() }, null,
    { label: "Move to the track above", key: hint("raise"), run: () => raise(1, c.id) }, { label: "Move to the track below", key: hint("lower"), run: () => raise(-1, c.id) }, { label: "Select everything linked with it", off: !c.link && !c.group, run: () => put({ sel: mates([c.id]) }) },
    { label: c.enabled ? "Disable" : "Enable", run: () => on(s.map((i) => ({ operation: "set_clip", clip_id: i, options: { enabled: !c.enabled } })), c.enabled ? "Disable" : "Enable") },
    { label: "Animate…", off: c.source.type === "adjustment" || m?.kind === "audio", run: () => put({ sel: s, tab: "motion", motionTab: "animations" }) },
    { label: "Crop…", off: !canCrop(c), run: () => { put({ sel: s }); crop(); } }, { label: c.group ? "Ungroup" : "Group", off: !c.group && s.length < 2, run: () => { put({ sel: s }); toggleGroup(); } }, { label: c.link ? "Unlink" : "Link", off: !c.link && s.length < 2, run: () => { put({ sel: s }); toggleLink(); } },
    { label: "Audio separation", off: !(m?.has_audio || m?.kind === "audio"), items: separateMenu() }, { label: "Add keyframe at playhead", items: [{ label: "Position, size, rotation, opacity", key: hint("key"), run: () => addKey() }, null, ...keyMenuFor(now())] },
    { label: "Freeze frame at playhead", off: c.source.type === "adjustment" || m?.kind === "audio", run: () => act("freeze", { clip: c.id, frame: now(), seconds: 2 }) },
    { label: "Make a nested sequence", run: () => on([{ operation: "nest_clips", clip_ids: s, name: "Group" }], "Nest clips") }, ...(c.source.type === "sequence" ? [{ label: "Open nested sequence", run: () => on([{ operation: "open_sequence", sequence_id: (c.source as any).sequence_id }], "Open sequence") }] : []),
    { label: "Remove effects and colour", run: () => on([...c.effects.map((e) => ({ operation: "remove_effect", clip_id: c.id, effect_id: e.id })), { operation: "reset_grade", clip_id: c.id }], "Remove looks") }, { label: "Save look…", run: () => put({ modal: { kind: "look", clip: c.id, name: c.name } }) }, null,
    { label: "Ask AI about this selection", run: () => put({ sel: s, right: "ai", rightOpen: true, aiMode: "selection" }) }, null,
    { label: "Delete", key: hint("delete"), run: () => { put({ sel: s }); removeSel(); } }, { label: "Delete and close gap", key: hint("delete_gap"), run: () => { put({ sel: s }); removeSel(true); } },
  ];
}

export function Timeline() {
  const p = useProject()!, sel = useApp((s) => s.sel), zoom = useApp((s) => s.zoom), tool = useApp((s) => s.tool), settings = useApp((s) => s.settings), range = useApp((s) => s.range), drag = useApp((s) => s.drag), cut = useApp((s) => s.cut), size = useWs().rows, bar = useWs().showBar;
  const [VH, AH] = ROWS[size] ?? ROWS.normal, rowH = (t: Track) => (t.kind === "video" ? VH : AH);
  const seq = p.sequences.find((s) => s.id === p.active_sequence)!, RULER = TICKS + (seq.markers.length ? FLAGS : 0), list = useMemo(() => rows(seq.tracks), [seq]), end = length(p), r = fps(p.settings.fps);
  const scroller = useRef<HTMLDivElement>(null), [view, setView] = useState([0, 1200]), [dg, setDg] = useState<Drag | null>(null), [box, setBox] = useState<null | { x: number; y: number; w: number; h: number }>(null), [hover, setHover] = useState<null | { x: number; y: number; w: number; h: number }>(null), [lift, setLift] = useState<null | { id: string; y: number }>(null);
  const snapOn = settings.snapping !== false, [floor, setFloor] = useState(200);
  const tops = useMemo(() => { let y = RULER + 22; return list.map((t) => { const v = y; y += rowH(t); return v; }); }, [list, RULER, VH]), total = (tops.at(-1) ?? RULER) + (list.length ? rowH(list.at(-1)!) : 0) + 34;
  const media = useMemo(() => new Map(p.media.map((m) => [m.id, m])), [p.media]);
  const see = () => { const s = scroller.current; if (s) setFloor(s.clientHeight); if (s) setView((v) => { const a = Math.floor(s.scrollLeft / 200) * 200, b = a + Math.ceil(s.clientWidth / 200) * 200 + 200; return v[0] === a && v[1] === b ? v : [a, b]; }); };
  useEffect(() => { see(); const o = new ResizeObserver(see); o.observe(scroller.current!); const f = () => fit(); addEventListener("keo-fit", f); return () => { o.disconnect(); removeEventListener("keo-fit", f); }; }, []);
  useEffect(() => { fit(); }, [p.id, p.active_sequence]);
  const frameAt = (x: number) => { const s = scroller.current!, b = s.getBoundingClientRect(); return (x - b.left - HEAD + s.scrollLeft) / zoom; };
  const points = (skip: string[]) => [0, now(), ...(range ?? []), ...seq.markers.map((m) => m.frame), ...seq.tracks.flatMap((t) => t.clips.filter((c) => !skip.includes(c.id)).flatMap((c) => [c.start, c.start + c.duration]))];
  const snap = (v: number[], pts: number[]) => { if (!snapOn) return null; let best: [number, number] | null = null; for (const a of v) for (const q of pts) { const d = q - a; if (Math.abs(d) * zoom < 8 && (!best || Math.abs(d) < Math.abs(best[0]))) best = [d, q]; } return best; };
  // Whatever changes the zoom, one moment stays where it is on the screen: the one under the pointer, or else the playhead.
  const pin = useRef<{ f: number; x: number } | null>(null), was = useRef(zoom);
  // Zooming out stops when the whole film takes a fifth of the room, so it never shrinks to a line.
  const room = Math.max(120, (scroller.current?.clientWidth ?? 900) - HEAD), least = Math.min(2, Math.max(0.005, (room * 0.2) / Math.max(1, end)));
  const zoomTo = (z: number, cx?: number) => { const s = scroller.current!, nz = Math.min(40, Math.max(Math.min(least, app().zoom), z)); if (nz === app().zoom) return; if (cx !== undefined) { const x = Math.max(0, cx - s.getBoundingClientRect().left - HEAD); if (!pin.current || Math.abs(pin.current.x - x) > 1) pin.current = { f: (x + s.scrollLeft) / was.current, x }; } put({ zoom: nz }); };
  useLayoutEffect(() => {
    const s = scroller.current!, z = was.current; if (z === zoom) return; was.current = zoom; const q = pin.current; pin.current = null;
    if (q) s.scrollLeft = q.f * zoom - q.x; else { const w = s.clientWidth - HEAD, x = now() * z - s.scrollLeft; s.scrollLeft = now() * zoom - (x >= 0 && x <= w ? x : w / 2); } see();
  }, [zoom]);
  usePinch(scroller, (by, x) => by !== 1 && zoomTo(app().zoom * by, x), (e) => {
    // A mouse wheel only turns one way. When there is nothing to scroll up or down, or Shift is held, or the pointer is on the ruler, it moves along the time.
    const s = scroller.current!, side = e.shiftKey || s.scrollHeight <= s.clientHeight + 1 || !!(e.target as HTMLElement).closest(".ruler"), unit = e.deltaMode === 1 ? 30 : 1; away = performance.now();
    if (side && Math.abs(e.deltaY) > Math.abs(e.deltaX)) { e.preventDefault(); s.scrollLeft += e.deltaY * unit; }
  });
  const rowAt = (y: number) => { const b = scroller.current!.getBoundingClientRect(), v = y - b.top + scroller.current!.scrollTop; return tops.findIndex((t, i) => v >= t && v < t + rowH(list[i])); };

  const down = (e: React.PointerEvent, c: Clip, t: Track) => {
    if (e.button) return;
    e.stopPropagation(); if (cut) put({ cut: null });
    if (tool === "blade") { const f = Math.round(frameAt(e.clientX)); if (!t.locked && f > c.start && f < c.start + c.duration) edit(linked(c).filter((x) => f > x.start && f < x.start + x.duration).map((x) => ({ operation: "split_clip", clip_id: x.id, frame: f })), "Split"); return; }
    const multi = e.shiftKey || e.metaKey || e.ctrlKey, was = sel.includes(c.id);
    if (multi) return put({ sel: was ? sel.filter((i) => i !== c.id) : [...sel, c.id] });
    if (!was) put({ sel: [c.id], right: app().right === "ai" && !app().st?.draft && app().aiMode === "selection" ? "ai" : "props" });
    if (was && app().keysel) put({ keysel: null });
    if (t.locked) return;
    // One clip is selected, and what is linked with it comes along when it moves.
    const ids = together(was ? sel : [c.id]), el = e.currentTarget as HTMLElement, b = el.getBoundingClientRect(), edge = Math.min(8, b.width / 4), mode: Drag["mode"] = e.clientX - b.left < edge ? "start" : b.right - e.clientX < edge ? "end" : "move";
    const x0 = e.clientX, y0 = e.clientY, copy = e.altKey, moving = ids.map((i) => findClip(p, i)!).filter(Boolean), row0 = list.findIndex((q) => q.id === t.id), twins = mode === "move" ? [] : linked(c).filter((x) => x.id === c.id || (mode === "start" ? x.start === c.start : x.start + x.duration === c.start + c.duration)), pts = points(mode === "move" ? ids : twins.map((x) => x.id)), lone = moving.filter((x) => x.track.kind === t.kind).length === 1;
    const m = mediaOf(p, c), still = !m || m.kind === "image" || m.kind === "svg";
    const src = still || c.speed.keyframes?.length ? Infinity : Math.floor((m!.duration * r - c.source_in) / c.speed.value);
    let g: Drag | null = null;
    const s0 = scroller.current!.scrollLeft, roll = edgeScroll(scroller.current!, { left: HEAD, top: RULER }, (clientX, clientY) => step({ clientX, clientY }), mode === "move");
    const move = (q: PointerEvent) => { if (!g && Math.hypot(q.clientX - x0, q.clientY - y0) < 4) return; holding = true; roll.at(q); step(q); };
    const step = (q: { clientX: number; clientY: number }) => {
      let d = Math.round((q.clientX - x0 + scroller.current!.scrollLeft - s0) / zoom), line: number | null = null, row = 0, fresh = false;
      if (mode === "move") {
        const lo = Math.min(...moving.map((x) => x.clip.start)); d = Math.max(d, -lo);
        const s = snap(moving.flatMap((x) => [x.clip.start + d, x.clip.start + x.clip.duration + d]), pts); if (s && lo + d + s[0] >= 0) { d += s[0]; line = s[1]; }
        if (lone || moving.every((x) => x.track.kind === t.kind)) { const target = rowAt(q.clientY); if (target >= 0 && list[target].kind === t.kind && !list[target].locked) row = target - row0; else if (lone) { const v = q.clientY - scroller.current!.getBoundingClientRect().top + scroller.current!.scrollTop; if (t.kind === "video" ? v < tops[0] - 4 : v > total - 34) fresh = true; } }
      } else if (mode === "start") { const s = snap([c.start + d], pts); if (s) { d += s[0]; line = s[1]; } d = Math.min(c.duration - 1, Math.max(d, -c.start, still ? -1e9 : -Math.floor(c.source_in / c.speed.value))); }
      else { const s = snap([c.start + c.duration + d], pts); if (s) { d += s[0]; line = s[1]; } d = Math.max(1 - c.duration, Math.min(d, src - c.duration)); }
      const at = !fresh && mode === "move" && (lone || moving.length === 1) && !cover() ? list[row0 + row] : null, over = !!at && at.clips.some((x) => !(ids.includes(x.id) && !copy) && x.start < c.start + d + c.duration && x.start + x.duration > c.start + d);
      g = { over, mode, ids: mode === "move" ? ids : twins.map((x) => x.id), delta: d, row, line, fresh, main: c.id, lone }; setDg(g);
    };
    const up = async () => {
      removeEventListener("pointermove", move); removeEventListener("pointerup", up); removeEventListener("pointercancel", up); removeEventListener("keydown", drop, true); roll.stop(); holding = false;
      if (!g) { if (copy) { put({ sel: [c.id], menu: { x: x0, y: y0 + 6, items: duplicateMenu() } }); return; } if (was && sel.length > 1) put({ sel: [c.id] }); if (app().settings.click_moves !== false) { touch(); seek(Math.floor(frameAt(x0))); } return; }
      const { delta, row, fresh } = g, others = ids.filter((i) => i !== c.id), rest = others.length && delta ? [{ operation: "move_clips", clip_ids: others, delta, track_delta: 0, mode: onto() }] : [];
      if (mode === "move") {
        if (copy) await act("copy", { clips: ids }).then(async () => { const to = fresh ? (await edit([{ operation: "add_track", kind: t.kind }], "Copy to a new track"))?.created?.[0] : lone || moving.length === 1 ? list[row0 + row].id : undefined; return act("paste", { start: Math.min(...moving.map((x) => x.clip.start)) + delta, track: to }); }).then((r) => r?.created && put({ sel: r.created }));
        else if (fresh) { const k = "new-track-" + Date.now(), a = await edit([{ operation: "add_track", kind: t.kind }], "Move to a new track", k); if (a?.created) await edit([{ operation: "move_clip", clip_id: c.id, start: c.start + delta, track_id: a.created[0] }, ...rest], "Move to a new track", k); }
        else if (moving.length === 1 || (lone && row)) { if (delta || row) await edit([{ operation: "move_clip", clip_id: c.id, start: c.start + delta, track_id: list[row0 + row].id, mode: onto() }, ...rest], "Move"); }
        else if (delta || row) await edit([{ operation: "move_clips", clip_ids: ids, delta, track_delta: t.kind === "video" ? -row : row, mode: onto() }], "Move clips");
      } else if (delta) await edit(twins.map((x) => ({ operation: "trim_clip", clip_id: x.id, [mode]: (mode === "start" ? x.start : x.start + x.duration) + delta, ripple: !!app().settings.ripple_trim })), "Trim");
      setDg(null);
    };
    // Esc puts everything back where it was.
    const drop = (e: KeyboardEvent) => { if (e.key !== "Escape" || !g) return; e.preventDefault(); e.stopPropagation(); removeEventListener("pointermove", move); removeEventListener("pointerup", up); removeEventListener("pointercancel", up); removeEventListener("keydown", drop, true); roll.stop(); holding = false; g = null; setDg(null); };
    addEventListener("pointermove", move); addEventListener("pointerup", up); addEventListener("pointercancel", up); addEventListener("keydown", drop, true);
  };
  // The clips keep the same two handlers for good, so moving one does not redraw the rest.
  const hands = useRef({ down, sel }); hands.current = { down, sel };
  const list0 = useRef(list); list0.current = list;
  const press = useCallback((e: React.PointerEvent, c: Clip, t: Track) => hands.current.down(e, c, list0.current.find((x) => x.id === t.id) ?? t), []), open = useCallback((e: React.MouseEvent, c: Clip) => { if (!hands.current.sel.includes(c.id)) put({ sel: [c.id] }); menu(e, clipMenu(c)); }, []);
  const chosen = useMemo(() => new Set(sel), [sel]);
  /** The middle button takes hold of the timeline itself, like a hand on paper. */
  const pan = (e: React.PointerEvent) => { if (e.button !== 1) return; e.preventDefault(); e.stopPropagation(); const s = scroller.current!, x = e.clientX + s.scrollLeft, y = e.clientY + s.scrollTop, move = (m: PointerEvent) => { away = performance.now(); s.scrollLeft = x - m.clientX; s.scrollTop = y - m.clientY; }, up = () => { removeEventListener("pointermove", move); removeEventListener("pointerup", up); removeEventListener("pointercancel", up); }; addEventListener("pointermove", move); addEventListener("pointerup", up); addEventListener("pointercancel", up); };
  const blank = (e: React.PointerEvent) => {
    if (e.button) return;
    const s = scroller.current!, b = s.getBoundingClientRect(), X = (x: number) => x - b.left + s.scrollLeft, Y = (y: number) => y - b.top + s.scrollTop, x0 = X(e.clientX), y0 = Y(e.clientY), keep = e.shiftKey ? sel : []; let moved = false;
    const step = (m: { clientX: number; clientY: number }) => { const q = { x: Math.min(x0, X(m.clientX)), y: Math.min(y0, Y(m.clientY)), w: Math.abs(X(m.clientX) - x0), h: Math.abs(Y(m.clientY) - y0) }; if (!moved && q.w + q.h < 6) return; moved = holding = true; setBox(q); const a = (q.x - HEAD) / zoom, z = (q.x + q.w - HEAD) / zoom; const got = [...new Set([...keep, ...list.flatMap((t, i) => (tops[i] < q.y + q.h && tops[i] + rowH(t) > q.y && !t.locked ? t.clips.filter((c) => c.start < z && c.start + c.duration > a).map((c) => c.id) : []))])]; put({ sel: got }); };
    const roll = edgeScroll(s, { left: HEAD, top: RULER }, (clientX, clientY) => step({ clientX, clientY }), true), move = (m: PointerEvent) => { step(m); if (moved) roll.at(m); };
    const up = () => { removeEventListener("pointermove", move); removeEventListener("pointerup", up); removeEventListener("pointercancel", up); roll.stop(); holding = false; setBox(null); if (!moved) { put({ sel: [] }); touch(); seek(frameAt(e.clientX)); } };
    addEventListener("pointermove", move); addEventListener("pointerup", up); addEventListener("pointercancel", up);
  };
  const scrub = (e: React.PointerEvent) => {
    if (e.button) return; e.preventDefault(); e.stopPropagation(); holding = true; const marks = [0, end, ...seq.markers.map((m) => m.frame), ...allClips(p).flatMap((c) => [c.start, c.start + c.duration])], x0 = e.clientX; let moved = false;
    // It holds on to cuts and markers only lightly, and not at all with ⌘ or Ctrl.
    const go = (x: number, free: boolean) => { let f = frameAt(x); if (snapOn && !free) for (const q of marks) if (Math.abs(q - f) * zoom < 5) { f = q; break; } touch(); seek(f); };
    const roll = edgeScroll(scroller.current!, { left: HEAD }, (x) => go(x, true)), move = (m: PointerEvent) => { if (!moved && Math.abs(m.clientX - x0) < 2) return; moved = true; roll.at(m); go(m.clientX, m.metaKey || m.ctrlKey); };
    const up = () => { removeEventListener("pointermove", move); removeEventListener("pointerup", up); removeEventListener("pointercancel", up); roll.stop(); holding = false; };
    if (!(e.target as HTMLElement).closest(".phead")) go(e.clientX, e.metaKey || e.ctrlKey); addEventListener("pointermove", move); addEventListener("pointerup", up); addEventListener("pointercancel", up);
  };
  // Things dragged from the panels.
  const target = (x: number, y: number, item: DragItem) => {
    const s = scroller.current!, b = s.getBoundingClientRect(); if (x < b.left + HEAD || x > b.right || y < b.top || y > b.bottom) return null;
    const i = rowAt(y), t = list[i], f0 = Math.max(0, Math.round(frameAt(x))), c = t?.clips.find((c) => f0 >= c.start && f0 < c.start + c.duration);
    if (["effect", "transition", "look"].includes(item.kind)) return { t, i, c: item.kind === "effect" && app().fxTo === "layer" ? undefined : c, f: f0 };
    const n = snap([f0], points([])), kind = item.kind === "sound" || (item.kind === "media" && media.get(item.id)?.kind === "audio") ? "audio" : "video";
    return { t: t?.kind === kind && !t.locked ? t : undefined, i, c: undefined, f: n ? f0 + n[0] : f0 };
  };
  const carried = useRef<ReturnType<typeof edgeScroll> | null>(null);
  useEffect(() => { const s = scroller.current!; if (!drag) { carried.current?.stop(); carried.current = null; return; } const b = s.getBoundingClientRect(); if (drag.y < b.top || drag.y > b.bottom || drag.x < b.left + HEAD - 30) return carried.current?.stop(); carried.current ??= edgeScroll(s, { left: HEAD, top: RULER }, () => { const d = app().drag; if (d) put({ drag: { ...d } }); }, true); carried.current.at({ clientX: drag.x, clientY: drag.y }); }, [drag]);
  useEffect(() => { if (!drag) return setHover(null); const q = target(drag.x, drag.y, drag); if (!q) return setHover(null); if (q.c) setHover({ x: HEAD + q.c.start * zoom, y: tops[q.i], w: q.c.duration * zoom, h: rowH(q.t!) - 6 }); else if (!["transition", "look"].includes(drag.kind)) setHover({ x: HEAD + q.f * zoom, y: q.t ? tops[q.i] : RULER, w: Math.max(30, (drag.seconds || (drag.kind === "effect" ? 3 : 4)) * r * zoom), h: q.t ? rowH(q.t) - 6 : 20 }); else setHover(null); }, [drag]);
  useEffect(() => { const f = (e: Event) => { const { item, x, y } = (e as CustomEvent).detail as { item: DragItem; x: number; y: number }; const q = target(x, y, item); if (!q) return; if (item.kind === "effect" && !q.c) return void overAll(item, q.f); if (item.kind === "effect" || item.kind === "look") return q.c ? void place(item, q.f, undefined, q.c.id) : toast("Drop it on a clip");
      if (item.kind === "transition") { if (!q.c || !q.t) return toast("Drop it on a clip near the cut"); const late = q.f > q.c.start + q.c.duration / 2, next = late && q.t.clips.find((c) => c.start === q.c!.start + q.c!.duration), clip = next || q.c; return void edit([{ operation: "set_transition", clip_id: clip.id, edge: late && !next ? "out" : "in", transition: { kind: item.id, duration: Math.round(r * 0.6) } }], `Add ${item.label}`).then((v) => v && put({ sel: [clip.id], clipTab: "effects", right: "props" })); }
      place(item, q.f, q.t?.id); }; addEventListener("keo-drop", f); return () => removeEventListener("keo-drop", f); });

  const named = (k?: string) => app().lib?.transitions.find((x) => x.id === k)?.name;
  const joints = (t: Track) => t.clips.flatMap((c, i): { x: number; clip: string; edge: "in" | "out"; has: boolean; name: string }[] => {
    const end = c.start + c.duration, x = end * zoom, n = t.clips[i + 1]; if (x < view[0] - 40 || x > view[1] + 40 || c.duration * zoom < 30) return [];
    if (n && n.start === end) return n.duration * zoom < 30 || (c.source.type === "text" && n.source.type === "text" && !n.transition_in) ? [] : [{ x, clip: n.id, edge: "in", has: !!n.transition_in, name: n.transition_in ? `${named(n.transition_in.kind) ?? "Transition"} between ${c.name} and ${n.name}` : `Add a transition between ${c.name} and ${n.name}` }];
    return n && (n.start - end) * zoom < 24 ? [] : [{ x, clip: c.id, edge: "out", has: !!c.transition_out, name: c.transition_out ? `${named(c.transition_out.kind) ?? "Transition"} at the end of ${c.name}` : `Add an ending to ${c.name}` }];
  });
  const step = useMemo(() => { const o = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800, 3600, 7200].map((s) => s * r); const f = [1, 2, 5, 10].filter((v) => v < r / 2); return [...f, ...o].find((s) => s * zoom >= 84) ?? 7200 * r; }, [zoom, r]);
  const ticks = []; for (let f = Math.floor(view[0] / zoom / step) * step; f * zoom < view[1]; f += step) ticks.push(Math.round(f));
  const track = (t: Track, o: object, l: string) => edit([{ operation: "set_track", track_id: t.id, options: o }], l);
  const audio = seq.tracks.filter((t) => t.kind === "audio"), marks = useMemo(() => [...seq.markers].sort((a, b) => a.frame - b.frame), [seq.markers]);
  const snapFlag = (f: number, skip: number) => { const s = snap([f], points([]).filter((x) => x !== skip)); return s ? f + s[0] : f; };
  const spot = (f: number) => { const b = scroller.current!.getBoundingClientRect(); return { x: b.left + HEAD + f * app().zoom - scroller.current!.scrollLeft, y: b.top }; };
  /** Tracks change places by dragging their heads. */
  const carry = (e: React.PointerEvent, t: Track) => {
    e.stopPropagation(); if (e.button || (e.target as HTMLElement).closest("button")) return;
    const own = list.filter((x) => x.kind === t.kind), from = own.indexOf(t), y0 = e.clientY; let to = from, on = false; if (own.length < 2) return;
    const move = (q: PointerEvent) => { if (!on && Math.abs(q.clientY - y0) < 5) return; on = true; const h = rowH(t); to = Math.min(own.length - 1, Math.max(0, from + Math.round((q.clientY - y0) / h))); const base = tops[list.indexOf(own[0])]; setLift({ id: t.id, y: base + (to > from ? to + 1 : to) * h }); };
    const up = async () => { removeEventListener("pointermove", move); removeEventListener("pointerup", up); if (on && to !== from) await edit([{ operation: "move_track", track_id: t.id, position: t.kind === "video" ? own.length - 1 - to : to }], "Move track"); setLift(null); };
    addEventListener("pointermove", move); addEventListener("pointerup", up);
  };
  const trackMenu = (t: Track): MenuItem[] => { const own = seq.tracks.filter((x) => x.kind === t.kind), i = own.indexOf(t), up = t.kind === "video" ? 1 : -1; return [
    { label: "Rename…", run: () => put({ modal: { kind: "rename", title: "Rename track", value: t.name, done: (v: string) => track(t, { name: v }, "Rename track") } }) }, { label: "Move track up", off: !own[i + up], run: () => edit([{ operation: "move_track", track_id: t.id, position: i + up }], "Move track") }, { label: "Move track down", off: !own[i - up], run: () => edit([{ operation: "move_track", track_id: t.id, position: i - up }], "Move track") }, { label: "Row height", items: (["small", "normal", "large"] as const).map((k) => ({ label: { small: "Small", normal: "Normal", large: "Large" }[k], on: size === k, run: () => setWs({ rows: k }) })) }, null,
    { label: "Select all clips", run: () => put({ sel: t.clips.map((c) => c.id) }) }, { label: "Close gaps", run: () => edit([{ operation: "close_gaps", track_id: t.id }], "Close gaps") }, { label: "Track volume…", run: () => put({ modal: { kind: "track", id: t.id } }) }, { label: "Save as subtitles (SRT)…", off: !t.clips.some((c) => c.source.type === "text"), run: () => put({ modal: { kind: "srt", id: t.id } }) }, null, { label: "Delete track", run: () => edit([{ operation: "remove_track", track_id: t.id }], "Delete track") }]; };
  const adds: MenuItem[] = [{ label: "Picture or video over this", run: () => put({ tab: "media", leftOpen: true }) }, { label: "Text", run: () => put({ tab: "text", leftOpen: true }) }, { label: "Sticker or shape", run: () => put({ tab: "elements", leftOpen: true }) }, { label: "Adjustment layer", run: () => addLayer("adjustment") }, { label: "3D camera", run: () => addCamera() }, { label: "Colour", run: () => addLayer("solid") }, null, { label: "Empty video track", run: () => edit([{ operation: "add_track", kind: "video" }], "Add video track") }, { label: "Empty audio track", run: () => edit([{ operation: "add_track", kind: "audio" }], "Add audio track") }];
  const width = Math.max((scroller.current?.clientWidth ?? 800) - HEAD, end * zoom + 400);
  return <section className={cx("tl", tool === "blade" && "blade")} aria-label="Timeline">
    <header>
      <button className="add main" data-help="add-layer" title="Add a layer over the video, or a new track" onClick={(e) => menu(e, adds)}><Plus size={13} />Layer<ChevronDown size={11} /></button><ToolBar />
      <div className="seqs">{p.sequences.length > 1 && p.sequences.map((s) => <button key={s.id} className={cx(s.id === seq.id && "on")} onClick={() => s.id !== seq.id && edit([{ operation: "open_sequence", sequence_id: s.id }], "Open sequence")}>{s.name}</button>)}</div>
      <Icon label="Layout" onClick={(e) => menu(e, layoutMenu())}><LayoutPanelTop size={14} /></Icon><Icon label="Fit timeline (⇧Z)" onClick={fit}><Maximize size={13} /></Icon>
      <Icon label="Zoom out (-)" onClick={() => zoomTo(zoom / 1.4)}><Minus size={13} /></Icon><div className="zoomer"><Slider label="Timeline zoom" value={Math.log(zoom)} min={Math.log(least)} max={Math.log(24)} digits={2} num={false} home={Math.log(4)} onChange={(v) => zoomTo(Math.exp(v))} /></div><Icon label="Zoom in (+)" onClick={() => zoomTo(zoom * 1.4)}><Plus size={13} /></Icon>
    </header><ClipBar />
    <div className="scroll" ref={scroller} onScroll={see} onPointerDownCapture={pan} onAuxClick={(e) => e.preventDefault()}>
      <div className="inner" style={{ width: HEAD + width, height: Math.max(total, floor) }} onPointerDown={blank}>
        <div className="ruler" style={{ height: RULER }}><div className="corner" style={{ width: HEAD }} onPointerDown={(e) => e.stopPropagation()}>{timecode(end, p.settings.fps)}</div><div className="ticks" onPointerDown={scrub}>{ticks.map((f) => <i key={f} style={{ left: f * zoom }}>{timecode(f, p.settings.fps).slice(f >= 3600 * r ? 0 : 3)}</i>)}
          {range && <span className="range" style={{ left: range[0] * zoom, width: (range[1] - range[0]) * zoom }} />}{marks.length > 0 && <Flags list={marks} zoom={zoom} view={view} snap={snapFlag} />}<Handle zoom={zoom} /></div></div>
        <FlagLines list={marks} zoom={zoom} view={view} head={HEAD} />{range && <div className="shade-range" style={{ top: RULER, left: HEAD + range[0] * zoom, width: (range[1] - range[0]) * zoom }} />}
        {list.map((t, i) => <div key={t.id} className={cx("lane", t.kind, t.kind === "audio" && "a" + (audio.indexOf(t) % 4), t.locked && "locked", lift?.id === t.id && "lifted", (t.hidden || t.muted) && "quiet")} style={{ top: tops[i], height: rowH(t) }}>
          <div className="head" style={{ width: HEAD }} title="Drag to move this track. Right-click for more." onPointerDown={(e) => carry(e, t)} onContextMenu={(e) => menu(e, trackMenu(t))}>
            <b>{t.kind === "video" ? "V" : "A"}{seq.tracks.filter((x) => x.kind === t.kind).indexOf(t) + 1}</b><span title={t.name}>{/^[VA]\d+$/.test(t.name) ? "" : t.name}</span>
            <Icon label={t.locked ? "Unlock track" : "Lock track"} on={t.locked} onClick={() => track(t, { locked: !t.locked }, "Lock track")}>{t.locked ? <Lock size={11} /> : <LockOpen size={11} />}</Icon>
            {t.kind === "video" && <Icon label={t.hidden ? "Show track" : "Hide track"} on={t.hidden} onClick={() => track(t, { hidden: !t.hidden }, "Hide track")}>{t.hidden ? <EyeOff size={12} /> : <Eye size={12} />}</Icon>}
            <Icon label={t.muted ? "Unmute track" : "Mute track"} on={t.muted} onClick={() => track(t, { muted: !t.muted }, "Mute track")}>{t.muted ? <VolumeX size={12} /> : <Volume2 size={12} />}</Icon>{t.kind === "audio" && <button className={cx("solo", t.solo && "on")} title="Solo" aria-label="Solo" aria-pressed={t.solo} onClick={() => track(t, { solo: !t.solo }, "Solo track")}>S</button>}
            {t.kind === "audio" && t.ducking_db > 0 && <AudioLines size={11} className="duck" aria-label="Ducks under speech" />}</div>
          <div className="clips">{t.clips.map((c, ci) => { const mine = dg?.ids.includes(c.id); if (!mine && ((c.start + c.duration) * zoom <= view[0] - 400 || c.start * zoom >= view[1] + 400)) return null; const mv = mine && dg!.mode === "move"; return <ClipView key={c.id} c={c} t={t} h={rowH(t) - 6} m={c.source.type === "media" ? media.get(c.source.media_id) : undefined} zoom={zoom} on={chosen.has(c.id)} dx={mv ? dg!.delta * zoom : 0} dy={mv && (c.id === dg!.main || !dg!.lone) ? (dg!.fresh ? (t.kind === "video" ? tops[0] - 24 : total - 30) : tops[i + dg!.row] ?? tops[i]) - tops[i] : 0} trim={mine && dg!.mode === "start" ? [dg!.delta, 0] : mine && dg!.mode === "end" ? [0, dg!.delta] : NONE} alt={ci % 2 === 1} x0={view[0]} x1={view[1]} down={press} ctx={open} fpsv={r} tint={t.kind === "audio" ? " a" + (audio.indexOf(t) % 4) : ""} shade={!!range && (c.start >= range[1] || c.start + c.duration <= range[0])} />; })}{!dg && t.kind === "video" && !t.locked && joints(t).map((j) => <Joint key={j.clip + j.edge} {...j} h={rowH(t) - 6} on={cut?.clip === j.clip && cut.edge === j.edge} />)}</div></div>)}
        {dg?.line != null && <div className="snap" style={{ top: RULER, left: HEAD + dg.line * zoom }} />}{dg?.fresh && <div className="fresh" style={{ top: list[0] && findClip(p, dg.ids[0])?.track.kind === "video" ? RULER : total - 30 }}>New track</div>}{dg?.over && !dg.fresh && <div className="fresh over" style={{ top: RULER }}>Goes above, so nothing is covered</div>}
        {lift && <div className="lift" style={{ top: lift.y }} />}{box && <div className="marquee" style={{ left: box.x, top: box.y, width: box.w, height: box.h }} />}{hover && <div className="dropzone" style={{ left: hover.x, top: hover.y, width: hover.w, height: hover.h }} />}
        <Playhead zoom={zoom} h={Math.max(total, floor)} scroller={scroller} />
        <div className="gutter" aria-hidden="true"><i style={{ width: HEAD }} /></div>
      </div></div><MarkerCard spot={spot} /></section>;
}
const NONE: [number, number] = [0, 0];
export { call_edit_key, rate };
