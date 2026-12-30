import { Children, isValidElement, useEffect, useState, type ReactElement, type ReactNode } from "react";
import { mediaOf, rate, useApp, useProject, wave } from "./hooks";
import { at, sourceAt, type Clip } from "./types";
import { cx, helpPic, Pic, type Strip } from "./ui";

/** Choices shown as pictures. */
export type Pick = { id: string; name: string; art: ReactNode; on?: boolean; off?: boolean; label?: string; run: (e: React.MouseEvent) => void };
export function Picks({ list, cols = 4, wide }: { list: Pick[]; cols?: number; wide?: boolean }) {
  return <div className={cx("picks", wide && "wide")} style={{ gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))` }}>{list.map((x) => <button key={x.id} type="button" className={cx("hit", x.on && "on")} aria-label={x.label ?? x.name} aria-pressed={x.on} disabled={x.off} title={x.label ?? x.name} onClick={x.run}><i>{x.art}</i><span>{x.name}</span></button>)}</div>;
}
/** An action as a picture-sized button: its symbol in the middle. */
export const Sign = ({ icon: I }: { icon: any }) => <em className="sign"><I size={22} strokeWidth={1.6} /></em>;
export const photo = "./help/photo.webp";
/** A photo that really makes the camera move or the 3D move it stands for. Played by style.css, by the same rules as every moving preview. */
export const Moving = ({ id }: { id: string }) => <b className="mv" data-mv={id}><img src="./help/place.webp" alt="" draggable={false} /></b>;
/** Tools as tiles, four in a row. The chosen one opens above them. Every child is a tool with a name, a picture or a symbol. */
export function Shelf({ children, first }: { children: ReactNode; first?: boolean }) {
  const list = Children.toArray(children).filter(isValidElement) as ReactElement<{ name: string; pic?: string; icon?: any }>[], [at, setAt] = useState(first ? list[0]?.props.name : ""), on = list.find((x) => x.props.name === at), plain = useApp((s) => s.settings.examples === false);
  return <>{on && <div className="shelfon" key={at}>{on}</div>}<Picks list={list.map(({ props: { name, pic, icon } }) => ({ id: name, name, on: name === at, art: pic && !plain ? <img src={helpPic(pic)} alt="" draggable={false} /> : icon ? <Sign icon={icon} /> : <i />, run: () => setAt(name === at ? "" : name) }))} /></>;
}
/** The same two pictures in every blend mode, mixed by the window itself. */
export const Blend = ({ mode }: { mode: string }) => <b className="blend"><img src={photo} alt="" draggable={false} /><em style={{ mixBlendMode: (mode === "add" ? "plus-lighter" : mode.replace("_", "-")) as any }} /></b>;
/** A photo cut out in a shape drawn on an 18 by 18 square. */
export const Cutout = ({ id, d }: { id: string; d: string }) => <svg viewBox="0 0 18 18" preserveAspectRatio="xMidYMid slice"><defs><clipPath id={"m-" + id}><path d={d} /></clipPath></defs><image href={photo} x="-8" y="0" width="34" height="19" preserveAspectRatio="xMidYMid slice" opacity=".16" /><image href={photo} x="-8" y="0" width="34" height="19" preserveAspectRatio="xMidYMid slice" clipPath={`url(#m-${id})`} /><path d={d} fill="none" stroke="#fff" strokeWidth=".45" opacity=".8" /></svg>;
/** Speed over the length of a clip: high is fast. */
export const Ramp = ({ points }: { points: number[][] }) => { const y = (v: number) => 27 - Math.log2(Math.max(0.25, v) * 4) * 6.2, at = points.map(([x, v]) => [4 + x * 52, y(v)]); return <svg viewBox="0 0 60 32"><path d={`M4 ${y(1)}H56`} stroke="#666" strokeDasharray="2 3" fill="none" /><path d={at.map(([x, v], i) => (i ? `C${(at[i - 1][0] + x) / 2} ${at[i - 1][1]} ${(at[i - 1][0] + x) / 2} ${v} ${x} ${v}` : `M${x} ${v}`)).join("")} fill="none" stroke="var(--link)" strokeWidth="2.2" strokeLinecap="round" /></svg>; };
/** How loud the clip really is from start to end, with its volume and fades. */
export function Loudness({ c }: { c: Clip }) {
  const p = useProject(), m = mediaOf(p, c), r = rate(), [w, set] = useState<Uint8Array | null>(null), id = m?.has_audio && !m.offline ? m.id : "";
  useEffect(() => { let live = true; set(null); if (id) wave({ media: id }).then((v) => live && set(v)).catch(() => {}); return () => { live = false; }; }, [id]);
  if (!id) return null;
  const a = c.audio, k = a.muted ? 0 : Math.min(1.6, 10 ** (at(a.volume_db, 0) / 40)), n = Math.max(1, c.duration), src = sourceAt(c, r), N = 107;
  const bar = (i: number) => { const f = ((i + 0.5) / N) * n, x0 = src((i / N) * n) * 40, x1 = src(((i + 1) / N) * n) * 40; let pk = 0; for (let q = Math.floor(Math.min(x0, x1)); w && q <= Math.max(x0, x1) && q < w.length; q++) if (w[q] > pk) pk = w[q]; return Math.max(0.6, Math.min(25, (pk / 255) ** 1.4 * 25 * k * Math.min(1, a.fade_in ? f / a.fade_in : 1, a.fade_out ? (n - f) / a.fade_out : 1))); };
  return <svg className="show" viewBox="0 0 321 54" preserveAspectRatio="none" role="img" aria-label="How loud the clip is from start to end"><path d={Array.from({ length: N }, (_, i) => { const h = bar(i); return `M${i * 3 + 1.5} ${27 - h}V${27 + h}`; }).join("")} stroke="var(--green)" strokeWidth="1.8" /><path d={`M0 52L${Math.min(321, (a.fade_in / n) * 321)} 3H${Math.max(0, 321 - (a.fade_out / n) * 321)}L321 52`} fill="none" stroke="#fff" strokeWidth="1.2" opacity=".5" vectorEffect="non-scaling-stroke" /></svg>;
}
/** The three equaliser bands as one line: low sounds left, high sounds right. */
export function Tone({ low, mid, high, small }: { low: number; mid: number; high: number; small?: boolean }) {
  const H = small ? 32 : 60, y = (x: number) => { const s = (a: number, b: number) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); }, l = 1 - s(0.2, 0.42), h = s(0.6, 0.82), m = 1 - l - h; return H / 2 - ((low * l + mid * m + high * h) / 26) * (H / 2 - 3); }, d = Array.from({ length: 41 }, (_, i) => `${i ? "L" : "M"}${i * 8} ${y(i / 40).toFixed(1)}`).join("");
  return <svg className={small ? "" : "show"} viewBox={`0 0 320 ${H}`} preserveAspectRatio="none" role={small ? undefined : "img"} aria-label={small ? undefined : "The equaliser as a line"}><path d={`M0 ${H / 2}H320`} stroke="#666" strokeDasharray="3 4" fill="none" vectorEffect="non-scaling-stroke" /><path d={`${d}V${H}H0Z`} fill="var(--wash)" /><path d={d} fill="none" stroke="var(--link)" strokeWidth="2" vectorEffect="non-scaling-stroke" /></svg>;
}
/** The moving picture of a library entry, for the head of a card. */
export const Face = ({ kind, id, strip }: { kind: string; id: string; strip?: Strip }) => <span className="mini hit"><Pic strip={strip} args={{ kind, id }} fallback={<i />} /></span>;
/** Some entries to start with, for a clip that has none yet. */
export function Try({ kind, ids, strip, run }: { kind: "effect" | "transition" | "animation"; ids: string[]; strip: Strip; run: (id: string, name: string) => void }) {
  const lib = useApp((s) => s.lib)!, l = (kind === "effect" ? lib.effects : kind === "transition" ? lib.transitions : lib.animations.filter((a) => !a.combo)) as { id: string; name: string }[];
  return <Picks list={ids.map((id) => l.find((x) => x.id === id)).filter((x) => !!x).map((x) => ({ id: x!.id, name: x!.name, label: `Add ${x!.name}`, art: <Pic strip={strip} args={{ kind, id: kind === "animation" ? "in:" + x!.id : x!.id }} />, run: () => run(x!.id, x!.name) }))} />;
}
