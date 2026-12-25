import { ArrowRightToLine, ChevronLeft, ChevronRight, Copy, CopyPlus, Crop, Diamond, FoldHorizontal, Group, Layers, LayoutPanelTop, Link2, Spline, Ungroup, Unlink, Mic, AudioLines, Flag, Lock, LockOpen, Magnet, Maximize, Minus, MousePointer2, Plus, Redo2, Scissors, Slice, Trash2, Undo2, Eye, EyeOff, ArrowLeftToLine, Volume2, VolumeX } from "lucide-react";
import { openRecord } from "./Record";
import { addKey, canCrop, crop, detach, duplicate, jumpKey, layoutMenu, linked, mates, openGraph, toggleGroup, toggleLink, trimTo } from "./actions";
import { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { act, allClips, app, call_edit_key, cutAll, cutTo, edit, fail, findClip, image, length, mediaOf, now, overAll, place, project, put, rate, seek, setting, toast, useApp, usePlay, useProject, wave, type DragItem, type MenuItem } from "./hooks";
import { call } from "./api";
import { addLayer } from "./panels/Layers";
import { touch } from "./Preview";
import { at, fps, timecode, type Clip, type Media, type Project, type Track } from "./types";
import { cx, Icon, menu, Slider } from "./ui";

const HEAD = 176, RULER = 26, VH = 56, AH = 46;
const rowH = (t: Track) => (t.kind === "video" ? VH : AH);
const rows = (tracks: Track[]) => [...tracks.filter((t) => t.kind === "video").reverse(), ...tracks.filter((t) => t.kind === "audio")];
type Drag = { mode: "move" | "start" | "end"; ids: string[]; delta: number; row: number; line: number | null; fresh: boolean; main: string; lone: boolean };

/** Seconds of source shown at a clip frame. */
function sourceAt(c: Clip, r: number) {
  const v = Math.max(0.01, c.speed.value);
  if (!c.speed.keyframes?.length) return (f: number) => (c.source_in + (c.reverse ? c.duration - f : f) * v) / r;
  const n = 120, s = [0];
  for (let i = 0; i < n; i++) s.push(s[i] + (at(c.speed, ((i + 0.5) / n) * c.duration) * c.duration) / n);
  const g = (f: number) => { const x = Math.min(1, Math.max(0, f / c.duration)) * n, i = Math.min(n - 1, Math.floor(x)); return s[i] + (s[i + 1] - s[i]) * (x - i); };
  return (f: number) => (c.source_in + (c.reverse ? s[n] - g(f) : g(f))) / r;
}
const strips = new Map<string, Promise<{ img: HTMLImageElement; count: number; interval: number; w: number; h: number }>>();
function strip(m: Media) {
  let s = strips.get(m.path);
  if (!s) { s = (async () => { const i = m.kind === "video" ? await call("strip", { media: m.id }) : { count: 1, interval: 1e9, w: 0, h: 0 }; const u = await image(m.kind === "video" ? "strip" : "thumb", { media: m.id }, m.path); const img = new Image(); img.src = u; await img.decode(); return { img, ...i, w: i.w || img.width, h: i.h || img.height }; })(); s.catch(() => setTimeout(() => strips.delete(m.path), 5000)); strips.set(m.path, s); }
  return s;
}
const Picture = memo(function Picture({ c, m, zoom, a, b, h, r, audio }: { c: Clip; m: Media; zoom: number; a: number; b: number; h: number; r: number; audio: boolean }) {
  const el = useRef<HTMLCanvasElement>(null), w = Math.max(1, Math.round(b - a));
  useEffect(() => {
    let live = true; const cv = el.current!, d = Math.min(2, devicePixelRatio); cv.width = w * d; cv.height = h * d; const g = cv.getContext("2d")!; g.scale(d, d);
    const src = sourceAt(c, r), sound = m.has_audio && (audio || (m.kind === "video" && !c.audio.muted)), wh = audio ? h : 14, top = h - wh;
    if (!audio && m.kind !== "audio") strip(m).then((s) => { if (!live) return; const tw = Math.max(20, (top + (sound ? 0 : wh)) * (s.w / s.h)), hh = sound ? top : h; for (let x = Math.floor(a / tw) * tw; x < b; x += tw) { const i = Math.min(s.count - 1, Math.max(0, Math.round(src((x + tw / 2) / zoom) / s.interval))); g.drawImage(s.img, i * s.w, 0, s.w, s.h, x - a, 0, tw, hh); } }).catch(() => {});
    if (sound) wave({ media: m.id }).then((v) => {
      if (!live) return; g.fillStyle = audio ? "rgba(6,14,14,.55)" : "rgba(8,12,14,.72)"; if (!audio) g.fillRect(0, top, w, wh); g.fillStyle = audio ? "rgba(210,255,240,.78)" : "#43c98a"; const vol = c.audio.muted ? 0 : Math.min(1.6, 10 ** (at(c.audio.volume_db, 0) / 40)); g.beginPath();
      const s = src((a + 0) / zoom) * 40, e = src((a + w) / zoom) * 40, line = !c.speed.keyframes?.length;
      for (let x = 0; x < w; x++) { const i0 = line ? s + ((e - s) * x) / w : src((a + x) / zoom) * 40, i1 = line ? s + ((e - s) * (x + 1)) / w : src((a + x + 1) / zoom) * 40; let pk = 0; for (let i = Math.floor(Math.min(i0, i1)); i <= Math.max(i0, i1) && i < v.length; i++) if (v[i] > pk) pk = v[i]; const y = Math.min(1, (pk / 255) ** 1.4 * vol) * (wh / 2 - 1); g.rect(x, top + wh / 2 - y, 1, Math.max(0.6, y * 2)); }
      g.fill();
    }).catch(() => {});
    return () => { live = false; };
  }, [c.source_in, c.duration, c.reverse, c.speed, c.audio.volume_db, c.audio.muted, m.path, zoom, a, b, h]);
  return <canvas ref={el} style={{ left: a, width: w, height: h }} />;
});
function keysOf(c: Clip) { const s = new Set<number>(); const add = (p: any) => p?.keyframes?.forEach((k: any) => s.add(k.frame)); Object.values(c.transform).forEach((v) => typeof v === "object" && add(v)); add(c.audio.volume_db); add(c.speed); add(c.grade.intensity); c.effects.forEach((e) => Object.values(e.params).forEach(add)); c.masks.forEach((m) => [m.x, m.y, m.width, m.opacity].forEach(add)); return [...s]; }

const ClipView = memo(function ClipView({ c, t, m, zoom, on, dx, dy, trim, alt, x0, x1, down, ctx, fpsv, shade, tint }: { c: Clip; t: Track; m?: Media; zoom: number; on: boolean; dx: number; dy: number; trim: [number, number]; alt: boolean; x0: number; x1: number; down: (e: React.PointerEvent, c: Clip, t: Track) => void; ctx: (e: React.MouseEvent, c: Clip) => void; fpsv: number; shade: boolean; tint: string }) {
  const s = c.start + trim[0], d = Math.max(1, c.duration - trim[0] + trim[1]), left = s * zoom, wide = d * zoom, width = Math.max(2, wide > 9 ? wide - 2 : wide), h = rowH(t) - 6;
  const a = Math.max(0, Math.floor((x0 - left - 300) / 200) * 200), b = Math.min(width, Math.ceil((x1 - left + 300) / 200) * 200);
  const kind = c.source.type === "media" ? (t.kind === "audio" ? "audio" + tint : m?.offline ? "gone" : "video") : c.source.type;
  return <div data-clip={c.id} className={cx("clip", kind, width > 22 && "caps", alt && "alt", on && "on", !c.enabled && "off", shade && "shade")} style={{ left, width, height: h, transform: dx || dy ? `translate(${dx}px,${dy}px)` : undefined, zIndex: dx || dy ? 5 : undefined }} onPointerDown={(e) => down(e, c, t)} onContextMenu={(e) => ctx(e, c)} title={`${c.name}\n${timecode(c.duration, { num: Math.round(fpsv * 1000), den: 1000 })}`}>
    {m && !m.offline && b > a && <Picture c={trim[0] || trim[1] ? { ...c, source_in: c.source_in + trim[0], duration: d } : c} m={m} zoom={zoom} a={a} b={b} h={h} r={fpsv} audio={t.kind === "audio"} />}
    <span className="name" style={{ left: Math.max(0, Math.min(width - 40, x0 - left)) }}>{c.effects.length > 0 && <em>fx</em>}{c.speed.keyframes?.length ? <em>ramp</em> : c.speed.value !== 1 ? <em>{Math.round(c.speed.value * 100)}%</em> : null}{c.source.type === "text" ? c.source.text.content.replace(/\n/g, " ") : c.name}{m?.offline && " (missing)"}</span>
    {c.transition_in && <i className="tr in" style={{ width: Math.min(width, c.transition_in.duration * zoom) }} />}{c.transition_out && <i className="tr out" style={{ width: Math.min(width, c.transition_out.duration * zoom) }} />}
    {c.animation_in && <i className="an" title="In animation" style={{ left: 0, width: Math.min(width, c.animation_in.duration * zoom) }} />}{c.animation_out && <i className="an" title="Out animation" style={{ right: 0, width: Math.min(width, c.animation_out.duration * zoom) }} />}{c.animation_combo && <i className="an all" title="Combo animation" />}
    {c.audio.fade_in > 0 && <i className="fade in" style={{ width: Math.min(width, c.audio.fade_in * zoom) }} />}{c.audio.fade_out > 0 && <i className="fade out" style={{ width: Math.min(width, c.audio.fade_out * zoom) }} />}
    {zoom > 0.15 && keysOf(c).filter((k) => k >= 0 && k <= c.duration && k * zoom + left > x0 - 20 && k * zoom + left < x1 + 20).slice(0, 200).map((k) => <u key={k} style={{ left: k * zoom }} />)}</div>;
});
/** The block where one clip ends and the next begins. It shows the transition there, and a click chooses that place for one. */
function Joint({ x, h, clip, edge, has, on, name }: { x: number; h: number; clip: string; edge: "in" | "out"; has: boolean; on: boolean; name: string }) {
  const pick = () => put({ cut: { clip, edge }, tab: "transitions", leftOpen: true, right: "props" });
  return <button className={cx("joint", edge, has && "has", on && "on")} style={{ left: x, top: 2 + h / 2 }} title={name} aria-label={name} onPointerDown={(e) => e.stopPropagation()} onClick={pick} onContextMenu={(e) => { e.stopPropagation(); const f = findClip(project(), clip)?.clip, t = edge === "in" ? f?.transition_in : f?.transition_out; menu(e, [{ label: has ? "Change transition…" : "Add transition…", run: pick }, { label: "Use on every cut", off: !t, run: () => cutAll(t!) }, null, { label: "Remove transition", off: !has, run: () => cutTo({ clip, edge }, null) }]); }}>{has ? <svg viewBox="0 0 10 10"><path d="M0 1L5 5L0 9ZM10 1L5 5L10 9Z" /></svg> : <svg viewBox="0 0 10 10"><path d="M4.2 1h1.6v3.2H9v1.6H5.8V9H4.2V5.8H1V4.2h3.2Z" /></svg>}</button>;
}
function Playhead({ zoom, h, scroller }: { zoom: number; h: number; scroller: React.RefObject<HTMLDivElement | null> }) {
  const f = usePlay((s) => s.frame), playing = usePlay((s) => s.playing);
  useEffect(() => { const s = scroller.current; if (!playing || !s) return; const x = f * zoom, w = s.clientWidth - HEAD; if (x > s.scrollLeft + w - 30 || x < s.scrollLeft) s.scrollLeft = Math.max(0, x - 40); }, [f]);
  return <div className="playhead" style={{ transform: `translateX(${HEAD + f * zoom}px)`, height: h }}><b /></div>;
}
export const splitAt = (ids: string[], f: number) => { const p = project(); const v = ids.length ? mates(ids, p) : allClips(p).map((c) => c.id); const c = v.map((i) => findClip(p, i)).filter((x) => x && !x.track.locked && f > x.clip.start && f < x.clip.start + x.clip.duration); if (!c.length) return toast("Move the playhead over a clip to split it"); return edit(c.map((x) => ({ operation: "split_clip", clip_id: x!.clip.id, frame: f })), "Split"); };
export const removeSel = (ripple = false) => { const s = app().sel; if (s.length) edit([{ operation: "remove_clips", clip_ids: s, ripple }], ripple ? "Ripple delete" : "Delete").then((r) => r && put({ sel: [] })); };
export const fit = () => { const p = project(), el = document.querySelector(".tl .scroll"); if (!p || !el) return; const n = length(p); if (n) put({ zoom: Math.min(24, Math.max(0.01, (el.clientWidth - HEAD - 40) / n)) }); el.scrollLeft = 0; };
export function clipMenu(c: Clip): MenuItem[] {
  const p = project(), s = app().sel.includes(c.id) ? app().sel : mates([c.id]), m = mediaOf(p, c), on = (commands: any[], l: string) => edit(commands, l);
  return [
    { label: "Split at playhead", key: "S", run: () => splitAt(s, now()) }, { label: "Copy", key: "⌘C", run: () => call("copy", { clips: s }).catch(fail) }, { label: "Paste look (effects and colour)", run: () => act("paste_look", { clips: s }) }, { label: "Duplicate", key: "⌘D", run: () => on([{ operation: "duplicate_clips", clip_ids: s }], "Duplicate") }, null,
    { label: c.enabled ? "Disable" : "Enable", run: () => on(s.map((i) => ({ operation: "set_clip", clip_id: i, options: { enabled: !c.enabled } })), c.enabled ? "Disable" : "Enable") },
    { label: "Animate…", off: c.source.type === "adjustment" || m?.kind === "audio", run: () => put({ sel: s, tab: "motion", motionTab: "animations" }) },
    { label: "Crop…", off: !canCrop(c), run: () => { put({ sel: s }); crop(); } }, { label: c.group ? "Ungroup" : "Group", off: !c.group && s.length < 2, run: () => { put({ sel: s }); toggleGroup(); } }, { label: c.link ? "Unlink" : "Link", off: !c.link && s.length < 2, run: () => { put({ sel: s }); toggleLink(); } },
    { label: "Detach sound", off: !m?.has_audio || m.kind !== "video", run: () => on([{ operation: "detach_audio", clip_id: c.id }], "Detach sound") },
    { label: "Freeze frame at playhead", off: c.source.type === "adjustment" || m?.kind === "audio", run: () => act("freeze", { clip: c.id, frame: now(), seconds: 2 }) },
    { label: "Make a nested sequence", run: () => on([{ operation: "nest_clips", clip_ids: s, name: "Group" }], "Nest clips") }, ...(c.source.type === "sequence" ? [{ label: "Open nested sequence", run: () => on([{ operation: "open_sequence", sequence_id: (c.source as any).sequence_id }], "Open sequence") }] : []),
    { label: "Remove effects and colour", run: () => on([...c.effects.map((e) => ({ operation: "remove_effect", clip_id: c.id, effect_id: e.id })), { operation: "reset_grade", clip_id: c.id }], "Remove looks") }, { label: "Save look…", run: () => put({ modal: { kind: "look", clip: c.id, name: c.name } }) }, null,
    { label: "Ask AI about this selection", run: () => put({ sel: s, right: "ai", rightOpen: true, aiMode: "selection" }) }, null,
    { label: "Delete", key: "⌫", run: () => { put({ sel: s }); removeSel(); } }, { label: "Delete and close gap", key: "⇧⌫", run: () => { put({ sel: s }); removeSel(true); } },
  ];
}

export function Timeline({ height }: { height: number }) {
  const p = useProject()!, sel = useApp((s) => s.sel), zoom = useApp((s) => s.zoom), tool = useApp((s) => s.tool), settings = useApp((s) => s.settings), range = useApp((s) => s.range), st = useApp((s) => s.st)!, drag = useApp((s) => s.drag), cut = useApp((s) => s.cut);
  const seq = p.sequences.find((s) => s.id === p.active_sequence)!, list = useMemo(() => rows(seq.tracks), [seq]), end = length(p), r = fps(p.settings.fps);
  const scroller = useRef<HTMLDivElement>(null), [view, setView] = useState([0, 1200]), [dg, setDg] = useState<Drag | null>(null), [box, setBox] = useState<null | { x: number; y: number; w: number; h: number }>(null), [hover, setHover] = useState<null | { x: number; y: number; w: number; h: number }>(null);
  const snapOn = settings.snapping !== false, ripple = !!settings.ripple_trim;
  const tops = useMemo(() => { let y = RULER + 22; return list.map((t) => { const v = y; y += rowH(t); return v; }); }, [list]), total = (tops.at(-1) ?? RULER) + (list.length ? rowH(list.at(-1)!) : 0) + 34;
  const media = useMemo(() => new Map(p.media.map((m) => [m.id, m])), [p.media]);
  const see = () => { const s = scroller.current; if (s) setView((v) => { const a = Math.floor(s.scrollLeft / 200) * 200, b = a + Math.ceil(s.clientWidth / 200) * 200 + 200; return v[0] === a && v[1] === b ? v : [a, b]; }); };
  useEffect(() => { see(); const o = new ResizeObserver(see); o.observe(scroller.current!); const f = () => fit(); addEventListener("keo-fit", f); return () => { o.disconnect(); removeEventListener("keo-fit", f); }; }, []);
  useEffect(() => { fit(); }, [p.id, p.active_sequence]);
  const frameAt = (x: number) => { const s = scroller.current!, b = s.getBoundingClientRect(); return (x - b.left - HEAD + s.scrollLeft) / zoom; };
  const points = (skip: string[]) => [0, now(), ...(range ?? []), ...seq.markers.map((m) => m.frame), ...seq.tracks.flatMap((t) => t.clips.filter((c) => !skip.includes(c.id)).flatMap((c) => [c.start, c.start + c.duration]))];
  const snap = (v: number[], pts: number[]) => { if (!snapOn) return null; let best: [number, number] | null = null; for (const a of v) for (const q of pts) { const d = q - a; if (Math.abs(d) * zoom < 8 && (!best || Math.abs(d) < Math.abs(best[0]))) best = [d, q]; } return best; };
  const zoomTo = (z: number, cx?: number) => { const s = scroller.current!, nz = Math.min(40, Math.max(0.005, z)), b = s.getBoundingClientRect(), x = cx === undefined ? now() * zoom - s.scrollLeft : cx - b.left - HEAD, f = (x + s.scrollLeft) / zoom; put({ zoom: nz }); requestAnimationFrame(() => { s.scrollLeft = f * nz - x; see(); }); };
  useEffect(() => { const s = scroller.current!; const w = (e: WheelEvent) => { if (e.ctrlKey || e.metaKey) { e.preventDefault(); zoomTo(app().zoom * Math.exp(-e.deltaY * (e.ctrlKey && !e.metaKey ? 0.012 : 0.003)), e.clientX); } }; s.addEventListener("wheel", w, { passive: false }); return () => s.removeEventListener("wheel", w); });
  const rowAt = (y: number) => { const b = scroller.current!.getBoundingClientRect(), v = y - b.top + scroller.current!.scrollTop; return tops.findIndex((t, i) => v >= t && v < t + rowH(list[i])); };

  const down = (e: React.PointerEvent, c: Clip, t: Track) => {
    if (e.button) return;
    e.stopPropagation(); if (cut) put({ cut: null });
    if (tool === "blade") { const f = Math.round(frameAt(e.clientX)); if (!t.locked && f > c.start && f < c.start + c.duration) edit(linked(c).filter((x) => f > x.start && f < x.start + x.duration).map((x) => ({ operation: "split_clip", clip_id: x.id, frame: f })), "Split"); return; }
    const multi = e.shiftKey || e.metaKey || e.ctrlKey, was = sel.includes(c.id);
    if (multi) return put({ sel: was ? sel.filter((i) => !mates([c.id]).includes(i)) : [...new Set([...sel, ...mates([c.id])])] });
    if (!was) put({ sel: mates([c.id]), right: app().right === "ai" && !app().st?.draft && app().aiMode === "selection" ? "ai" : "props" });
    if (t.locked) return;
    const ids = was ? sel : mates([c.id]), el = e.currentTarget as HTMLElement, b = el.getBoundingClientRect(), edge = Math.min(8, b.width / 4), mode: Drag["mode"] = e.clientX - b.left < edge ? "start" : b.right - e.clientX < edge ? "end" : "move";
    const x0 = e.clientX, y0 = e.clientY, copy = e.altKey, moving = ids.map((i) => findClip(p, i)!).filter(Boolean), row0 = list.findIndex((q) => q.id === t.id), twins = mode === "move" ? [] : linked(c).filter((x) => x.id === c.id || (mode === "start" ? x.start === c.start : x.start + x.duration === c.start + c.duration)), pts = points(mode === "move" ? ids : twins.map((x) => x.id)), lone = moving.filter((x) => x.track.kind === t.kind).length === 1;
    const m = mediaOf(p, c), still = !m || m.kind === "image" || m.kind === "svg";
    const src = still || c.speed.keyframes?.length ? Infinity : Math.floor((m!.duration * r - c.source_in) / c.speed.value);
    let g: Drag | null = null;
    const move = (q: PointerEvent) => {
      if (!g && Math.hypot(q.clientX - x0, q.clientY - y0) < 4) return;
      let d = Math.round((q.clientX - x0) / zoom), line: number | null = null, row = 0, fresh = false;
      if (mode === "move") {
        const lo = Math.min(...moving.map((x) => x.clip.start)); d = Math.max(d, -lo);
        const s = snap(moving.flatMap((x) => [x.clip.start + d, x.clip.start + x.clip.duration + d]), pts); if (s && lo + d + s[0] >= 0) { d += s[0]; line = s[1]; }
        if (lone || moving.every((x) => x.track.kind === t.kind)) { const target = rowAt(q.clientY); if (target >= 0 && list[target].kind === t.kind && !list[target].locked) row = target - row0; else if (lone) { const v = q.clientY - scroller.current!.getBoundingClientRect().top + scroller.current!.scrollTop; if (t.kind === "video" ? v < tops[0] - 4 : v > total - 34) fresh = true; } }
      } else if (mode === "start") { const s = snap([c.start + d], pts); if (s) { d += s[0]; line = s[1]; } d = Math.min(c.duration - 1, Math.max(d, -c.start, still ? -1e9 : -Math.floor(c.source_in / c.speed.value))); }
      else { const s = snap([c.start + c.duration + d], pts); if (s) { d += s[0]; line = s[1]; } d = Math.max(1 - c.duration, Math.min(d, src - c.duration)); }
      g = { mode, ids: mode === "move" ? ids : twins.map((x) => x.id), delta: d, row, line, fresh, main: c.id, lone }; setDg(g);
    };
    const up = async () => {
      removeEventListener("pointermove", move); removeEventListener("pointerup", up); removeEventListener("pointercancel", up);
      if (!g) { if (was && ids.length > 1) put({ sel: mates([c.id]) }); return; }
      const { delta, row, fresh } = g, others = ids.filter((i) => i !== c.id), rest = others.length && delta ? [{ operation: "move_clips", clip_ids: others, delta, track_delta: 0 }] : [];
      if (mode === "move") {
        if (copy) await act("copy", { clips: ids }).then(() => act("paste", { start: Math.min(...moving.map((x) => x.clip.start)) + delta })).then((r) => r?.created && put({ sel: r.created }));
        else if (fresh) { const k = "new-track-" + Date.now(), a = await edit([{ operation: "add_track", kind: t.kind }], "Move to a new track", k); if (a?.created) await edit([{ operation: "move_clip", clip_id: c.id, start: c.start + delta, track_id: a.created[0] }, ...rest], "Move to a new track", k); }
        else if (moving.length === 1 || (lone && row)) { if (delta || row) await edit([{ operation: "move_clip", clip_id: c.id, start: c.start + delta, track_id: list[row0 + row].id }, ...rest], "Move"); }
        else if (delta || row) await edit([{ operation: "move_clips", clip_ids: ids, delta, track_delta: t.kind === "video" ? -row : row }], "Move clips");
      } else if (delta) await edit(twins.map((x) => ({ operation: "trim_clip", clip_id: x.id, [mode]: (mode === "start" ? x.start : x.start + x.duration) + delta, ripple: !!app().settings.ripple_trim })), "Trim");
      setDg(null);
    };
    addEventListener("pointermove", move); addEventListener("pointerup", up); addEventListener("pointercancel", up);
  };
  // The clips keep the same two handlers for good, so moving one does not redraw the rest.
  const hands = useRef({ down, sel }); hands.current = { down, sel };
  const press = useCallback((e: React.PointerEvent, c: Clip, t: Track) => hands.current.down(e, c, t), []), open = useCallback((e: React.MouseEvent, c: Clip) => { if (!hands.current.sel.includes(c.id)) put({ sel: [c.id] }); menu(e, clipMenu(c)); }, []);
  const chosen = useMemo(() => new Set(sel), [sel]);
  const blank = (e: React.PointerEvent) => {
    if (e.button) return;
    const s = scroller.current!, b = s.getBoundingClientRect(), X = (x: number) => x - b.left + s.scrollLeft, Y = (y: number) => y - b.top + s.scrollTop, x0 = X(e.clientX), y0 = Y(e.clientY), keep = e.shiftKey ? sel : []; let moved = false;
    const move = (m: PointerEvent) => { const q = { x: Math.min(x0, X(m.clientX)), y: Math.min(y0, Y(m.clientY)), w: Math.abs(X(m.clientX) - x0), h: Math.abs(Y(m.clientY) - y0) }; if (!moved && q.w + q.h < 6) return; moved = true; setBox(q); const a = (q.x - HEAD) / zoom, z = (q.x + q.w - HEAD) / zoom; const got = [...new Set([...keep, ...list.flatMap((t, i) => (tops[i] < q.y + q.h && tops[i] + rowH(t) > q.y && !t.locked ? t.clips.filter((c) => c.start < z && c.start + c.duration > a).map((c) => c.id) : []))])]; put({ sel: got }); };
    const up = () => { removeEventListener("pointermove", move); removeEventListener("pointerup", up); setBox(null); if (moved) put({ sel: mates(app().sel) }); if (!moved) { put({ sel: [] }); touch(); seek(frameAt(e.clientX)); } };
    addEventListener("pointermove", move); addEventListener("pointerup", up);
  };
  const scrub = (e: React.PointerEvent) => { if (e.button) return; e.stopPropagation(); const el = e.currentTarget; el.setPointerCapture(e.pointerId); const go = (x: number) => { let f = frameAt(x); const s = snap([f], [0, ...seq.markers.map((m) => m.frame), ...allClips(p).flatMap((c) => [c.start, c.start + c.duration])]); if (s) f += s[0]; touch(); seek(f); }; go(e.clientX); const move = (m: PointerEvent) => go(m.clientX), up = () => { el.removeEventListener("pointermove", move as any); el.removeEventListener("pointerup", up); }; el.addEventListener("pointermove", move as any); el.addEventListener("pointerup", up); };
  // Things dragged from the panels.
  const target = (x: number, y: number, item: DragItem) => {
    const s = scroller.current!, b = s.getBoundingClientRect(); if (x < b.left + HEAD || x > b.right || y < b.top || y > b.bottom) return null;
    const i = rowAt(y), t = list[i], f0 = Math.max(0, Math.round(frameAt(x))), c = t?.clips.find((c) => f0 >= c.start && f0 < c.start + c.duration);
    if (["effect", "transition", "look"].includes(item.kind)) return { t, i, c: item.kind === "effect" && app().fxTo === "layer" ? undefined : c, f: f0 };
    const n = snap([f0], points([])), kind = item.kind === "sound" || (item.kind === "media" && media.get(item.id)?.kind === "audio") ? "audio" : "video";
    return { t: t?.kind === kind && !t.locked ? t : undefined, i, c: undefined, f: n ? f0 + n[0] : f0 };
  };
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
  const audio = seq.tracks.filter((t) => t.kind === "audio"), first = findClip(p, sel[0])?.clip, grouped = !!first?.group, joined = !!first?.link, dock = useApp((s) => s.dock), tab = useApp((s) => (s.leftOpen ? s.tab : null));
  const width = Math.max((scroller.current?.clientWidth ?? 800) - HEAD, end * zoom + 400);
  return <section className={cx("tl", tool === "blade" && "blade")} style={{ height }} aria-label="Timeline">
    <header>
      <Icon label={st.undo ? `Undo ${st.undo} (⌘Z)` : "Nothing to undo"} disabled={!st.undo} onClick={() => act("undo")}><Undo2 size={14} /></Icon><Icon label={st.redo ? `Redo ${st.redo} (⇧⌘Z)` : "Nothing to redo"} disabled={!st.redo} onClick={() => act("redo")}><Redo2 size={14} /></Icon><s />
      <Icon label="Select tool (V)" on={tool === "select"} onClick={() => put({ tool: "select" })}><MousePointer2 size={14} /></Icon><Icon label="Blade tool (B)" on={tool === "blade"} onClick={() => put({ tool: "blade" })}><Slice size={14} /></Icon>
      <Icon label="Split at playhead (S)" onClick={() => splitAt(sel, now())}><Scissors size={14} /></Icon><Icon label="Trim the start to the playhead (Q)" onClick={() => trimTo("start")}><ArrowRightToLine size={14} /></Icon><Icon label="Trim the end to the playhead (W)" onClick={() => trimTo("end")}><ArrowLeftToLine size={14} /></Icon><Icon label="Delete (⌫)" disabled={!sel.length} onClick={() => removeSel()}><Trash2 size={14} /></Icon>
      <Icon label="Crop" disabled={!canCrop(first)} onClick={crop}><Crop size={14} /></Icon><Icon label="Duplicate (⌘D)" disabled={!sel.length} onClick={duplicate}><Copy size={14} /></Icon><s />
      <Icon label={joined ? "Unlink picture and sound" : "Link the selected clips"} on={joined} disabled={!joined && sel.length < 2} onClick={toggleLink}>{joined ? <Unlink size={14} /> : <Link2 size={14} />}</Icon><Icon label={grouped ? "Ungroup (⇧⌘G)" : "Group (⌘G)"} on={grouped} disabled={!grouped && sel.length < 2} onClick={toggleGroup}>{grouped ? <Ungroup size={14} /> : <Group size={14} />}</Icon><s />
      <button className="add keyb" title="Add or remove keyframes at the playhead (K)" disabled={!sel.length} onClick={addKey}><Diamond size={12} /><span className="lbl">Add Keyframe</span></button><button className="add" title="Previous keyframe (J)" disabled={!sel.length} onClick={() => jumpKey(-1)}><ChevronLeft size={14} /><span className="lbl">Prev</span></button><button className="add" title="Next keyframe (L)" disabled={!sel.length} onClick={() => jumpKey(1)}><span className="lbl">Next</span><ChevronRight size={14} /></button><button className={cx("add", dock && "on")} title="Graph editor (G)" aria-pressed={dock} onClick={() => openGraph()}><Spline size={13} /><span className="lbl">Graph Editor</span></button><button className={cx("add", tab === "layers" && "on")} title="Layers, overlays, split screen and masks" onClick={() => put(tab === "layers" && app().leftOpen ? { leftOpen: false } : { tab: "layers", leftOpen: true })}><Layers size={13} /><span className="lbl">Layers</span></button><s />
      <Icon label="Record your voice (R)" onClick={() => openRecord("voice")}><Mic size={14} /></Icon><Icon label="Detach the sound from the video" disabled={!sel.length} onClick={detach}><AudioLines size={14} /></Icon><Icon label="Add marker (M)" className="opt" onClick={() => edit([{ operation: "add_marker", frame: now(), name: "Marker", color: "#f0b429" }], "Add marker")}><Flag size={14} /></Icon>
      <Icon label="Snapping (N)" className="opt" on={snapOn} onClick={() => setting("snapping", !snapOn)}><Magnet size={14} /></Icon><Icon label="Close gaps when trimming" className="opt" on={ripple} onClick={() => setting("ripple_trim", !ripple)}><FoldHorizontal size={14} /></Icon>
      <div className="seqs">{p.sequences.length > 1 && p.sequences.map((s) => <button key={s.id} className={cx(s.id === seq.id && "on")} onClick={() => s.id !== seq.id && edit([{ operation: "open_sequence", sequence_id: s.id }], "Open sequence")}>{s.name}</button>)}</div>
      <Icon label="Add a track, layer or colour" onClick={(e) => menu(e, [{ label: "Video track", run: () => edit([{ operation: "add_track", kind: "video" }], "Add video track") }, { label: "Audio track", run: () => edit([{ operation: "add_track", kind: "audio" }], "Add audio track") }, null, { label: "Adjustment layer at playhead", run: () => addLayer("adjustment") }, { label: "Colour clip at playhead", run: () => addLayer("solid") }])}><CopyPlus size={14} /></Icon><Icon label="Layout" onClick={(e) => menu(e, layoutMenu())}><LayoutPanelTop size={14} /></Icon><Icon label="Fit timeline (⇧Z)" onClick={fit}><Maximize size={13} /></Icon>
      <Icon label="Zoom out (-)" onClick={() => zoomTo(zoom / 1.4)}><Minus size={13} /></Icon><div className="zoomer"><Slider label="Timeline zoom" value={Math.log(zoom)} min={Math.log(0.01)} max={Math.log(24)} digits={2} num={false} home={Math.log(4)} onChange={(v) => zoomTo(Math.exp(v))} /></div><Icon label="Zoom in (+)" onClick={() => zoomTo(zoom * 1.4)}><Plus size={13} /></Icon>
    </header>
    <div className="scroll" ref={scroller} onScroll={see}>
      <div className="inner" style={{ width: HEAD + width, height: Math.max(total, height - 44) }} onPointerDown={blank}>
        <div className="ruler" style={{ height: RULER }}><div className="corner" style={{ width: HEAD }} onPointerDown={(e) => e.stopPropagation()}>{timecode(end, p.settings.fps)}</div><div className="ticks" onPointerDown={scrub}>{ticks.map((f) => <i key={f} style={{ left: f * zoom }}>{timecode(f, p.settings.fps).slice(f >= 3600 * r ? 0 : 3)}</i>)}
          {range && <span className="range" style={{ left: range[0] * zoom, width: (range[1] - range[0]) * zoom }} />}{seq.markers.map((m) => <b key={m.id} className="marker" title={m.name} style={{ left: m.frame * zoom, background: m.color || "#f0b429" }} onPointerDown={(e) => { e.stopPropagation(); if (!e.button) { touch(); seek(m.frame); } }} onContextMenu={(e) => menu(e, [{ label: "Delete marker", run: () => edit([{ operation: "remove_marker", marker_id: m.id }], "Delete marker") }, { label: "Delete all markers", run: () => edit(seq.markers.map((m) => ({ operation: "remove_marker", marker_id: m.id })), "Delete markers") }])} />)}</div></div>
        {range && <div className="shade-range" style={{ left: HEAD + range[0] * zoom, width: (range[1] - range[0]) * zoom }} />}
        {list.map((t, i) => <div key={t.id} className={cx("lane", t.kind, t.kind === "audio" && "a" + (audio.indexOf(t) % 4), t.locked && "locked", (t.hidden || t.muted) && "quiet")} style={{ top: tops[i], height: rowH(t) }}>
          <div className="head" style={{ width: HEAD }} onPointerDown={(e) => e.stopPropagation()} onContextMenu={(e) => menu(e, [{ label: "Rename…", run: () => put({ modal: { kind: "rename", title: "Rename track", value: t.name, done: (v: string) => track(t, { name: v }, "Rename track") } }) }, { label: "Close gaps", run: () => edit([{ operation: "close_gaps", track_id: t.id }], "Close gaps") }, { label: "Select all clips", run: () => put({ sel: t.clips.map((c) => c.id) }) }, { label: "Track volume…", run: () => put({ modal: { kind: "track", id: t.id } }) }, { label: "Save as subtitles (SRT)…", off: !t.clips.some((c) => c.source.type === "text"), run: () => put({ modal: { kind: "srt", id: t.id } }) }, null, { label: "Delete track", run: () => edit([{ operation: "remove_track", track_id: t.id }], "Delete track") }])}>
            <b>{t.kind === "video" ? "V" : "A"}{seq.tracks.filter((x) => x.kind === t.kind).indexOf(t) + 1}</b><span title={t.name}>{/^[VA]\d+$/.test(t.name) ? "" : t.name}</span>
            <Icon label={t.locked ? "Unlock track" : "Lock track"} on={t.locked} onClick={() => track(t, { locked: !t.locked }, "Lock track")}>{t.locked ? <Lock size={11} /> : <LockOpen size={11} />}</Icon>
            {t.kind === "video" && <Icon label={t.hidden ? "Show track" : "Hide track"} on={t.hidden} onClick={() => track(t, { hidden: !t.hidden }, "Hide track")}>{t.hidden ? <EyeOff size={12} /> : <Eye size={12} />}</Icon>}
            <Icon label={t.muted ? "Unmute track" : "Mute track"} on={t.muted} onClick={() => track(t, { muted: !t.muted }, "Mute track")}>{t.muted ? <VolumeX size={12} /> : <Volume2 size={12} />}</Icon>{t.kind === "audio" && <button className={cx("solo", t.solo && "on")} title="Solo" aria-label="Solo" aria-pressed={t.solo} onClick={() => track(t, { solo: !t.solo }, "Solo track")}>S</button>}
            {t.kind === "audio" && t.ducking_db > 0 && <AudioLines size={11} className="duck" aria-label="Ducks under speech" />}</div>
          <div className="clips">{t.clips.map((c, ci) => { const mine = dg?.ids.includes(c.id); if (!mine && ((c.start + c.duration) * zoom <= view[0] - 400 || c.start * zoom >= view[1] + 400)) return null; const mv = mine && dg!.mode === "move"; return <ClipView key={c.id} c={c} t={t} m={c.source.type === "media" ? media.get(c.source.media_id) : undefined} zoom={zoom} on={chosen.has(c.id)} dx={mv ? dg!.delta * zoom : 0} dy={mv && (c.id === dg!.main || !dg!.lone) ? (dg!.fresh ? (t.kind === "video" ? tops[0] - 24 : total - 30) : tops[i + dg!.row] ?? tops[i]) - tops[i] : 0} trim={mine && dg!.mode === "start" ? [dg!.delta, 0] : mine && dg!.mode === "end" ? [0, dg!.delta] : NONE} alt={ci % 2 === 1} x0={view[0]} x1={view[1]} down={press} ctx={open} fpsv={r} tint={t.kind === "audio" ? " a" + (audio.indexOf(t) % 4) : ""} shade={!!range && (c.start >= range[1] || c.start + c.duration <= range[0])} />; })}{!dg && t.kind === "video" && !t.locked && joints(t).map((j) => <Joint key={j.clip + j.edge} {...j} h={rowH(t) - 6} on={cut?.clip === j.clip && cut.edge === j.edge} />)}</div></div>)}
        {dg?.line != null && <div className="snap" style={{ left: HEAD + dg.line * zoom }} />}{dg?.fresh && <div className="fresh" style={{ top: list[0] && findClip(p, dg.ids[0])?.track.kind === "video" ? RULER : total - 30 }}>New track</div>}
        {box && <div className="marquee" style={{ left: box.x, top: box.y, width: box.w, height: box.h }} />}{hover && <div className="dropzone" style={{ left: hover.x, top: hover.y, width: hover.w, height: hover.h }} />}
        <Playhead zoom={zoom} h={Math.max(total, height - 44)} scroller={scroller} />
      </div></div></section>;
}
const NONE: [number, number] = [0, 0];
export { call_edit_key, rate };
