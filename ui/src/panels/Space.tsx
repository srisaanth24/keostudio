import { Box, Video } from "lucide-react";
import { useState } from "react";
import { act, allClips, app, edit, now, put, rate, toast, useApp, useClip, usePlay, useProject } from "../hooks";
import { cameraAt, cameraDistance } from "../space";
import type { Clip } from "../types";
import { Moving, Picks } from "../Picks";
import { Btn, cx, Example, Prop, Row, Section, Slider, Toggle } from "../ui";

const CAMERA: [string, string][] = [["push_in", "Push in"], ["pull_out", "Pull out"], ["orbit_left", "Orbit left"], ["orbit_right", "Orbit right"], ["truck_left", "Slide left"], ["truck_right", "Slide right"], ["crane_up", "Crane up"], ["crane_down", "Crane down"], ["fly_in", "Fly in"], ["fly_out", "Fly out"], ["vertigo", "Vertigo"], ["handheld", "Handheld"], ["roll", "Roll"], ["swing", "Swing"], ["float", "Float"]];
const LAYER: [string, string][] = [["float", "Float"], ["swing", "Swing"], ["turn", "Turn around"], ["tumble", "Tumble"], ["fly_in", "Fly in"], ["fly_out", "Fly out"], ["push_in", "Come closer"], ["pull_out", "Move away"], ["orbit_left", "Turn left"], ["orbit_right", "Turn right"], ["handheld", "Shake"]];
export const addCamera = () => {
  const p = app().st!.project!, on = cameraAt(p, now()); if (on) { put({ sel: [on.id] }); return toast("This is the 3D camera here"); }
  const sel = allClips(p).filter((c) => app().sel.includes(c.id)), a = sel.length ? Math.min(...sel.map((c) => c.start)) : now(), b = sel.length ? Math.max(...sel.map((c) => c.start + c.duration)) : a + Math.round(rate() * 5);
  return edit([{ operation: "add_camera", start: a, duration: Math.max(1, b - a) }], "Add 3D camera").then((v) => v?.created && put({ sel: v.created.slice(-1), right: "props", rightOpen: true, clipTab: "video", tab: "motion", motionTab: "space", leftOpen: true }));
};
const Moves = ({ list, ids, amount }: { list: [string, string][]; ids: string[]; amount: number }) => <Picks list={list.map(([k, l]) => ({ id: k, name: l, art: <Moving id={"d-" + k} />, run: () => { edit(ids.map((id) => ({ operation: "animate_3d", clip_id: id, movement: k, amount: amount / 100, easing: "ease_in_out" })), l); } }))} />;
/** The numbers of a camera or of a layer in space. */
export function SpaceProps({ c }: { c: Clip }) {
  const p = useProject()!, t = c.transform, far = Math.round(cameraDistance(p)), W = p.settings.width, H = p.settings.height, k = c.camera;
  const reset = () => edit(["z", "rotation_x", "rotation_y", ...(k ? ["x", "y", "rotation"] : [])].flatMap((q) => [{ operation: "set_keyframes", clip_id: c.id, property: "transform." + q, keyframes: [] }, { operation: "set_property", clip_id: c.id, property: "transform." + q, value: 0 }]).concat((k ? [["lens", 50], ["focus", 0], ["blur", 0]] : []).flatMap(([q, v]) => [{ operation: "set_keyframes", clip_id: c.id, property: "camera." + q, keyframes: [] as never[] }, { operation: "set_property", clip_id: c.id, property: "camera." + q, value: v as number }]) as never[]), "Reset 3D");
  const link = <button className="link" onClick={reset}>Reset</button>;
  if (k) return <><Section title="3D camera" right={link}>
    <Prop clip={c} path="transform.z" param={t.z} label="Move in" min={-far} max={Math.round(far * 0.95)} /><Prop clip={c} path="transform.rotation_y" param={t.rotation_y} label="Orbit" min={-180} max={180} digits={1} unit="°" /><Prop clip={c} path="transform.rotation_x" param={t.rotation_x} label="Height" min={-85} max={85} digits={1} unit="°" /><Prop clip={c} path="transform.rotation" param={t.rotation} label="Roll" min={-180} max={180} digits={1} unit="°" />
    <Prop clip={c} path="transform.x" param={t.x} label="Slide X" min={-W} max={W} /><Prop clip={c} path="transform.y" param={t.y} label="Slide Y" min={-H} max={H} /></Section>
    <Section title="Lens and focus"><Prop clip={c} path="camera.lens" param={k.lens} label="Lens" min={12} max={200} unit=" mm" home={50} /><Prop clip={c} path="camera.blur" param={k.blur} label="Background blur" min={0} max={100} unit="%" /><Prop clip={c} path="camera.focus" param={k.focus} label="Sharp at" min={-far} max={far} /><Row label="Motion blur"><Slider label="Motion blur" value={c.motion_blur * 100} min={0} max={100} unit="%" onChange={(v, d) => d && edit([{ operation: "set_clip", clip_id: c.id, options: { motion_blur: v / 100 } }], "Motion blur")} /></Row></Section></>;
  return <Section title="3D" right={link} open={c.three_d || t.z.value !== 0 || t.rotation_x.value !== 0 || t.rotation_y.value !== 0}><Example id="space" alt="A picture turned in depth" />
    <Prop clip={c} path="transform.rotation_y" param={t.rotation_y} label="Turn" min={-180} max={180} digits={1} unit="°" /><Prop clip={c} path="transform.rotation_x" param={t.rotation_x} label="Tilt" min={-180} max={180} digits={1} unit="°" /><Prop clip={c} path="transform.z" param={t.z} label="Distance" min={-Math.round(far * 0.9)} max={far * 3} />
    <Row label="Follow camera" hint="Whether the 3D camera above moves this layer"><Toggle label="Follow the 3D camera" on={!!c.three_d} onChange={(v) => edit(app().sel.map((id) => ({ operation: "set_clip", clip_id: id, options: { three_d: v } })), "Follow camera")} /></Row>
    <Row label="Mirror edges" hint="Continues the picture past its edges, so a moving camera shows no black border"><Toggle label="Mirror edges" on={!!c.mirror_edges} onChange={(v) => edit(app().sel.map((id) => ({ operation: "set_clip", clip_id: id, options: { mirror_edges: v } })), "Mirror edges")} /></Row></Section>;
}
/** The 3D page of the Motion panel. */
export function Space() {
  const p = useProject()!, f = useClip(), sel = useApp((s) => s.sel), camId = usePlay((s) => cameraAt(p, s.frame)?.id), cam = allClips(p).find((c) => c.id === camId), [amt, setAmt] = useState(40), [gap, setGap] = useState(250);
  const c = f?.track.kind === "video" && f.clip.source.type !== "adjustment" ? f.clip : null, seq = p.sequences.find((s) => s.id === p.active_sequence)!, picks = sel.filter((id) => { const x = allClips(p).find((q) => q.id === id); return x && !x.camera && x.source.type !== "adjustment"; });
  const under = () => { const n = now(); return picks.length > 1 ? picks : seq.tracks.filter((t) => t.kind === "video" && !t.hidden && !t.locked).flatMap((t) => t.clips.filter((x) => x.enabled && x.source.type !== "adjustment" && x.start < (cam ? cam.start + cam.duration : n + 1) && x.start + x.duration > (cam?.start ?? n) && (!cam || x.three_d))).map((x) => x.id); };
  return <><Section title="3D camera">{cam ? <Row label="Camera here"><Btn className={cx(sel[0] === cam.id && "on")} onClick={() => put({ sel: [cam.id], right: "props", rightOpen: true, clipTab: "video" })}><Video size={13} />Select</Btn><Btn kind="quiet" onClick={() => act("edit", { commands: [{ operation: "remove_clips", clip_ids: [cam.id] }], label: "Remove 3D camera" })}>Remove</Btn></Row> : <><p className="mute">A camera moves through your layers in real depth. Near layers pass faster than far ones.</p><Btn kind="main" onClick={addCamera}><Video size={13} />Add 3D camera</Btn></>}</Section>
    {(cam || c) && <Section title="Strength"><Row label="Strength"><Slider label="Strength" value={amt} min={5} max={100} unit="%" home={40} onChange={setAmt} /></Row></Section>}
    {cam && <Section title="Move the camera"><Moves list={CAMERA} ids={[cam.id]} amount={amt} /></Section>}
    <Section title="Depth"><Row label="Layer distance"><Slider label="Layer distance" value={gap} min={0} max={1000} home={250} onChange={setGap} /></Row><Btn onClick={() => { const l = under(); if (!l.length) return toast("Move the playhead over some layers"); edit([{ operation: "spread_layers", clip_ids: l, distance: gap }], "Spread layers in depth"); }}><Box size={13} />Spread layers</Btn><p className="mute">Places the layers behind each other without changing how they look. Then move the camera.</p></Section>
    {c && <Section title="Move this layer in 3D"><Moves list={LAYER} ids={picks} amount={amt} /></Section>}</>;
}
