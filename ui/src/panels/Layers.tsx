import { ArrowDown, ArrowUp, Contrast, Eye, EyeOff, Image, Lock, LockOpen, PaintBucket, Shapes, Type, Video } from "lucide-react";
import { addCamera } from "./Space";
import { useMemo, useState } from "react";
import { allClips, edit, mediaOf, now, project, put, rate, seqOf, toast, useApp, usePlay, useProject } from "../hooks";
import { nice, type Clip, type Cmd, type Track } from "../types";
import { BLEND, Masks } from "../Inspector";
import { Picks, Sign } from "../Picks";
import { Btn, cx, Empty, Icon, Pic, Prop, Row, Section, Select, Slider } from "../ui";

type On = { c: Clip; t: Track };
/** What is on screen at a frame, the front layer first. */
const stack = (tracks: Track[], f: number): On[] => tracks.filter((t) => t.kind === "video").flatMap((t) => t.clips.filter((c) => f >= c.start && f < c.start + c.duration).map((c) => ({ c, t }))).reverse();
/** Moves a clip in front of, or behind, the next layer on screen. It uses the track there when it has room, or a new one, and takes away a track left empty. */
async function shift({ c, t }: On, past: On | undefined, d: 1 | -1) {
  if (!past) return toast(d > 0 ? "This is already the layer at the front" : "This is already the layer at the back");
  const all = seqOf(project()!).tracks, i = all.indexOf(past.t), end = c.start + c.duration, next = all[i + d], label = d > 0 ? "Bring forward" : "Send back", last = t.clips.length === 1 && /^V\d+$/.test(t.name);
  const move = (track_id: string): Cmd[] => [{ operation: "move_clip", clip_id: c.id, start: c.start, track_id }, ...(last && track_id !== t.id ? [{ operation: "remove_track", track_id: t.id }] : [])];
  if (next?.kind === "video" && next !== t && !next.locked && !next.clips.some((x) => x.start < end && x.start + x.duration > c.start)) return edit(move(next.id), label);
  const key = "layer-" + Date.now(), a = await edit([{ operation: "add_track", kind: "video", index: d > 0 ? i + 1 : i }], label, key);
  if (a?.created) return edit(move(a.created[0]), label, key);
}
/** Puts a clip into part of the frame: centre and size as shares of the frame. Pictures are cropped to the shape of that part, never stretched. */
function fill(c: Clip, [x, y, w, h]: number[]): Cmd[] {
  const p = project()!, W = p.settings.width, H = p.settings.height, m = mediaOf(p, c), at = (k: string, v: number): Cmd[] => [{ operation: "set_keyframes", clip_id: c.id, property: "transform." + k, keyframes: [] }, { operation: "set_property", clip_id: c.id, property: "transform." + k, value: v }];
  const shape = (W * w) / (H * h), set: Cmd[] = []; let k = Math.min(w, h);
  if (m && m.width && m.height) { const a = m.width / m.height, sx = a > shape ? (1 - shape / a) / 2 : 0, sy = a > shape ? 0 : (1 - a / shape) / 2; set.push({ operation: "set_clip", clip_id: c.id, options: { fit: "contain", crop: [sx, sy, sx, sy] } }); k = shape >= W / H ? w : h; }
  return [...set, ...at("x", Math.round((x - 0.5) * W)), ...at("y", Math.round((y - 0.5) * H)), ...at("scale", k), ...at("scale_x", 1), ...at("scale_y", 1), ...at("rotation", 0)];
}
const S = 0.32, L = 0.02 + S / 2, R = 1 - L;
const SPOTS: [string, number[]][] = [["Full frame", [0.5, 0.5, 1, 1]], ["Top left", [L, L, S, S]], ["Top right", [R, L, S, S]], ["Bottom left", [L, R, S, S]], ["Bottom right", [R, R, S, S]], ["Centre", [0.5, 0.5, 0.6, 0.6]], ["Left half", [0.25, 0.5, 0.5, 1]], ["Right half", [0.75, 0.5, 0.5, 1]], ["Top half", [0.5, 0.25, 1, 0.5]], ["Bottom half", [0.5, 0.75, 1, 0.5]], ["Middle strip", [0.5, 0.5, 1, 1 / 3]], ["Small centre", [0.5, 0.5, 0.34, 0.34]]];
const GRIDS: [string, number[][]][] = [["Side by side", [[0.25, 0.5, 0.5, 1], [0.75, 0.5, 0.5, 1]]], ["Above and below", [[0.5, 0.25, 1, 0.5], [0.5, 0.75, 1, 0.5]]], ["Three across", [0, 1, 2].map((i) => [(i + 0.5) / 3, 0.5, 1 / 3, 1])], ["One big, two small", [[1 / 3, 0.5, 2 / 3, 1], [5 / 6, 0.25, 1 / 3, 0.5], [5 / 6, 0.75, 1 / 3, 0.5]]], ["Four", [[0.25, 0.25, 0.5, 0.5], [0.75, 0.25, 0.5, 0.5], [0.25, 0.75, 0.5, 0.5], [0.75, 0.75, 0.5, 0.5]]], ["Three stacked", [0, 1, 2].map((i) => [0.5, (i + 0.5) / 3, 1, 1 / 3])], ["Two small, one big", [[1 / 6, 0.25, 1 / 3, 0.5], [1 / 6, 0.75, 1 / 3, 0.5], [2 / 3, 0.5, 2 / 3, 1]]], ["One over two", [[0.5, 0.3, 1, 0.6], [0.25, 0.8, 0.5, 0.4], [0.75, 0.8, 0.5, 0.4]]]];
const Plan = ({ cells }: { cells: number[][] }) => <svg viewBox="0 0 32 18">{cells.map(([x, y, w, h], i) => <rect key={i} x={(x - w / 2) * 32 + 0.8} y={(y - h / 2) * 18 + 0.8} width={w * 32 - 1.6} height={h * 18 - 1.6} rx="1.2" />)}</svg>;
const face = (c: Clip) => (c.source.type === "text" ? <Type size={13} /> : c.source.type === "solid" ? <i style={{ background: c.source.color }} /> : c.camera ? <Video size={13} /> : c.source.type === "adjustment" ? <Contrast size={13} /> : c.source.type === "media" ? null : <Image size={13} />);
export const addLayer = (kind: "adjustment" | "solid") => { const r = rate(); return edit([kind === "solid" ? { operation: "add_solid", start: now(), duration: Math.round(r * 4), color: "#1c2733" } : { operation: "add_adjustment", start: now(), duration: Math.round(r * 5) }], kind === "solid" ? "Add colour layer" : "Add adjustment layer").then((v) => v?.created && put({ sel: v.created.slice(-1), right: "props", clipTab: kind === "solid" ? "video" : "colour" })); };

export function Layers() {
  const p = useProject()!, sel = useApp((s) => s.sel), seq = seqOf(p), ids = usePlay((s) => stack(seq.tracks, s.frame).map((x) => x.c.id).join()), list = useMemo(() => stack(seq.tracks, now()), [seq, ids]);
  const one = list.find((x) => x.c.id === sel[0]), r = rate(), pics = list.filter((x) => x.c.source.type === "media" && !x.t.locked), chosen = allClips(p).filter((c) => sel.includes(c.id) && c.source.type === "media"), many = (chosen.length > 1 ? chosen : [...pics].reverse().map((x) => x.c)).filter((c) => mediaOf(p, c)?.kind !== "audio");
  const [gap, setGap] = useState(0.2), chosenAll = allClips(p).filter((c) => sel.includes(c.id)).sort((a, b) => a.start - b.start);
  const lay = (cells: number[][], n: string) => { if (many.length < cells.length) return toast(`This layout needs ${cells.length} pictures or videos at the playhead, on separate tracks. There ${many.length === 1 ? "is" : "are"} ${many.length || "none"}.`); edit(cells.flatMap((q, i) => fill(many[i], q)), n); };
  return <><header className="ph"><h2>Layers</h2></header><div className="scrolly">
    <Section title="At the playhead">{!list.length && <Empty title="Nothing here">Move the playhead over a clip. Clips on higher tracks are in front.</Empty>}
      <div className="layers">{list.map((x, i) => { const { c, t } = x, m = mediaOf(p, c); return <div key={c.id} className={cx(sel.includes(c.id) && "on", (!c.enabled || t.hidden) && "dim")} onClick={(e) => put({ sel: e.shiftKey || e.metaKey ? [...new Set([...sel, c.id])] : [c.id], right: "props" })}>
        <span className="face">{m ? <Pic cmd="thumb" args={{ media: m.id, seconds: Math.round((c.source_in / (r || 30)) * 2) / 2 }} version={m.path} /> : face(c)}</span><span className="what"><b>{c.source.type === "text" ? c.source.text.content.replace(/\n/g, " ") : c.name}</b><small>{nice(c.camera ? "3d camera" : c.source.type === "media" ? m?.kind ?? "media" : c.source.type)} · {/^V\d+$/.test(t.name) ? `V${seq.tracks.filter((q) => q.kind === "video").indexOf(t) + 1}` : t.name}</small></span>
        <Icon label="Bring forward" disabled={t.locked} onClick={(e) => { e.stopPropagation(); shift(x, list[i - 1], 1); }}><ArrowUp size={12} /></Icon><Icon label="Send back" disabled={t.locked} onClick={(e) => { e.stopPropagation(); shift(x, list[i + 1], -1); }}><ArrowDown size={12} /></Icon>
        <Icon label={c.enabled ? "Hide this layer" : "Show this layer"} on={!c.enabled} disabled={t.locked} onClick={(e) => { e.stopPropagation(); edit([{ operation: "set_clip", clip_id: c.id, options: { enabled: !c.enabled } }], c.enabled ? "Hide layer" : "Show layer"); }}>{c.enabled ? <Eye size={12} /> : <EyeOff size={12} />}</Icon>
        <Icon label={t.locked ? "Unlock its track" : "Lock its track"} on={t.locked} onClick={(e) => { e.stopPropagation(); edit([{ operation: "set_track", track_id: t.id, options: { locked: !t.locked } }], "Lock track"); }}>{t.locked ? <Lock size={11} /> : <LockOpen size={11} />}</Icon></div>; })}</div></Section>
    <Section title="Add a layer"><Picks list={[{ id: "text", name: "Text", art: <Sign icon={Type} />, run: () => put({ tab: "text" }) }, { id: "media", name: "Photo, video", label: "Picture or video", art: <Sign icon={Image} />, run: () => put({ tab: "media" }) }, { id: "element", name: "Element", label: "Shape, sticker or emoji", art: <Sign icon={Shapes} />, run: () => put({ tab: "elements" }) }, { id: "adjust", name: "Adjustment", label: "Its effects and colour change everything below it", art: <Sign icon={Contrast} />, run: () => { addLayer("adjustment"); } }, { id: "camera", name: "3D camera", label: "Moves through your layers in real depth", art: <Sign icon={Video} />, run: () => { addCamera(); } }, { id: "colour", name: "Colour", art: <Sign icon={PaintBucket} />, run: () => { addLayer("solid"); } }]} /></Section>
    {one && one.c.source.type !== "adjustment" && <Section title="Blend"><fieldset disabled={one.t.locked}><Prop clip={one.c} path="transform.opacity" param={one.c.transform.opacity} label="Opacity" min={0} max={100} scale={100} unit="%" home={100} /><Row label="Blend mode"><Select label="Blend mode" value={one.c.blend} options={BLEND} onChange={(v) => edit([{ operation: "set_clip", clip_id: one.c.id, options: { blend: v } }], "Blend mode")} /></Row></fieldset></Section>}
    {one && one.c.source.type !== "adjustment" && <Section title="Place this layer"><Picks wide list={SPOTS.map(([n, q]) => ({ id: n, name: n, off: one.t.locked, art: <Plan cells={[q]} />, run: () => { edit(fill(one.c, q), n); } }))} /></Section>}
    {chosenAll.length > 1 && <Section title="One after another"><Row label="Gap"><Slider label="Gap" value={gap} min={0.05} max={5} digits={2} unit=" s" home={0.2} onChange={setGap} /></Row><Btn onClick={() => edit([{ operation: "stagger_clips", clip_ids: chosenAll.map((c) => c.id), frames: Math.max(1, Math.round(gap * r)) }], "Start one after another")}>Start one after another</Btn><p className="mute">Each selected clip starts a little after the one before, in the order they lie on the timeline.</p></Section>}
    <Section title="Split the screen"><Picks wide list={GRIDS.map(([n, q]) => ({ id: n, name: n, art: <Plan cells={q} />, run: () => { lay(q, n); } }))} /><p className="mute">Arranges the layers at the playhead, or the clips you selected.</p></Section>
    {one ? <fieldset disabled={one.t.locked}><Masks key={one.c.id} c={one.c} open /></fieldset> : <p className="mute pad">Select a layer to blend, place or mask it.</p>}</div></>;
}
