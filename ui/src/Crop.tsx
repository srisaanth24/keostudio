import { useRef, useState } from "react";
import { edit, findClip, mediaOf, now, put, useProject } from "./hooks";
import { at } from "./types";
import { Btn, cx, Modal, Pic } from "./ui";

const SHAPES: [string, number][] = [["Free", 0], ["Original", -1], ["16:9", 16 / 9], ["9:16", 9 / 16], ["1:1", 1], ["4:5", 4 / 5], ["4:3", 4 / 3]];
type Box = [number, number, number, number];
/** Left, top, right and bottom are the parts cut away, as fractions of the picture. */
export function CropModal({ id }: { id: string }) {
  const p = useProject()!, c = findClip(p, id)?.clip, m = mediaOf(p, c), [v, setV] = useState<Box>(c?.crop ?? [0, 0, 0, 0]), [shape, setShape] = useState(0), el = useRef<HTMLDivElement>(null);
  if (!c || !m) return null;
  const W = m.width || 16, H = m.height || 9, f = Math.max(0, Math.min(c.duration - 1, now() - c.start)), r = p.settings.fps.num / p.settings.fps.den, seconds = m.kind === "video" ? Math.max(0, Math.min(m.duration, (c.source_in + f * at(c.speed, f)) / r)) : 0, close = () => put({ modal: null });
  const fit = (k: number) => { setShape(k); if (!k) return; if (k < 0) return setV([0, 0, 0, 0]); const w = Math.min(1, (k * H) / W), h = Math.min(1, W / k / H); setV([(1 - w) / 2, (1 - h) / 2, (1 - w) / 2, (1 - h) / 2]); };
  const drag = (part: string) => (e: React.PointerEvent) => {
    e.preventDefault(); e.stopPropagation(); const b = el.current!.getBoundingClientRect(), x0 = e.clientX, y0 = e.clientY, s = v, t = e.currentTarget as HTMLElement; t.setPointerCapture(e.pointerId);
    const go = (q: PointerEvent) => {
      const dx = (q.clientX - x0) / b.width, dy = (q.clientY - y0) / b.height, n = [...s] as Box, lim = (a: number, z: number) => Math.min(z, Math.max(0, a));
      if (part === "move") { const x = Math.min(s[2], Math.max(-s[0], dx)), y = Math.min(s[3], Math.max(-s[1], dy)); return setV([s[0] + x, s[1] + y, s[2] - x, s[3] - y]); }
      if (part.includes("l")) n[0] = lim(s[0] + dx, 0.93 - s[2]); if (part.includes("r")) n[2] = lim(s[2] - dx, 0.93 - s[0]); if (part.includes("t")) n[1] = lim(s[1] + dy, 0.93 - s[3]); if (part.includes("b")) n[3] = lim(s[3] - dy, 0.93 - s[1]);
      if (shape > 0) { const w = 1 - n[0] - n[2], h = Math.max(0.06, (w * W) / shape / H), d = 1 - h - (part.includes("t") ? n[3] : n[1]); if (d < 0) return; if (part.includes("t")) n[1] = d; else n[3] = d; }
      setV(n);
    }, up = () => { t.removeEventListener("pointermove", go); t.removeEventListener("pointerup", up); t.removeEventListener("pointercancel", up); };
    t.addEventListener("pointermove", go); t.addEventListener("pointerup", up); t.addEventListener("pointercancel", up);
  };
  const apply = () => { const q = v.map((x) => Math.round(x * 10000) / 10000); edit([{ operation: "set_clip", clip_id: id, options: { crop: q } }], q.some((x) => x) ? "Crop" : "Remove crop").then((r) => r && close()); };
  return <Modal title={`Crop ${c.name}`} wide foot={<><span className="grow mute">{Math.round((1 - v[0] - v[2]) * W)} × {Math.round((1 - v[1] - v[3]) * H)} of {W} × {H}</span><Btn onClick={() => { setShape(0); setV([0, 0, 0, 0]); }}>Reset</Btn><Btn onClick={close}>Cancel</Btn><Btn kind="main" onClick={apply}>Apply</Btn></>}>
    <div className="pills croppills">{SHAPES.map(([l, k]) => <button key={l} className={cx(shape === k && "on")} aria-pressed={shape === k} onClick={() => fit(k)}>{l}</button>)}</div>
    <div className="cropper"><div ref={el} className="croppic" style={{ aspectRatio: `${W} / ${H}`, width: `min(100%, calc(52vh * ${W / H}))` }}><Pic cmd="compare" args={{ media: m.id, seconds: Math.round(seconds * 100) / 100 }} version={m.path} />
      <div className="croprect" style={{ left: `${v[0] * 100}%`, top: `${v[1] * 100}%`, right: `${v[2] * 100}%`, bottom: `${v[3] * 100}%` }} onPointerDown={drag("move")}>{(shape > 0 ? ["lt", "rt", "lb", "rb"] : ["l", "r", "t", "b", "lt", "rt", "lb", "rb"]).map((k) => <b key={k} className={"h-" + k} onPointerDown={drag(k)} />)}</div></div></div></Modal>;
}
