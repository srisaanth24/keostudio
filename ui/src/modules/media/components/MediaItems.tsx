import { Check, Star, TriangleAlert, Unplug } from "lucide-react";
import { memo } from "react";
import { app, put, useApp, useProject } from "../../../store";
import { bytes, clock, type Media } from "../../../types";
import { cx, Pic } from "../../../ui";
import { Wave } from "../../../panels/Wave";
import { colour, drag, mediaMenu, openSource, placed, toTimeline } from "../services";
import { moving, useEntry } from "../store";
import type { View } from "../types";

/** The usual picture: the chosen frame, or one a little way in. */
export function Thumb({ m, at }: { m: Media; at?: number }) {
  if (m.kind === "audio") return <Wave args={{ media: m.id }} />;
  if (m.offline) return <span className="pic"><TriangleAlert size={16} /></span>;
  return <Pic cmd="thumb" args={{ media: m.id, seconds: at ?? m.poster ?? (moving(m) ? Math.min(1, m.duration / 3) : 0) }} version={m.path} fallback={<TriangleAlert size={16} />} />;
}
export function Badges({ m }: { m: Media }) {
  const e = useEntry(m.id), px = e?.proxy;
  return <>{e?.used && <i className="used" title="Used on the timeline"><Check size={10} /></i>}{m.favorite && <i className="star" title="Favourite"><Star size={10} fill="currentColor" /></i>}
    {m.offline ? <em className="mstate bad" title={e?.drive ? `On the drive ${e.drive}` : m.path}>{e?.drive ? <Unplug size={9} /> : <TriangleAlert size={9} />}{e?.drive ? "Offline" : "Missing"}</em> : px?.state === "generating" ? <em className="mstate">Proxy {Math.round((px.progress ?? 0) * 100)}%</em> : px?.state === "queued" ? <em className="mstate">Proxy waiting</em> : px?.state === "failed" ? <em className="mstate bad" title={px.error}>Proxy failed</em> : px?.state === "ready" ? <em className={cx("mstate p", !px.on && "dim")} title={px.on ? "Plays from a proxy" : "Proxy switched off"}>P</em> : null}
    {moving(m) && m.duration > 0 && <time>{clock(m.duration)}</time>}{m.marks && m.duration > 0 && <i className="marks" title="In and Out are set"><b style={{ left: `${(m.marks[0] / m.duration) * 100}%`, right: `${100 - (m.marks[1] / m.duration) * 100}%` }} /></i>}</>;
}
let anchor = "";
/** Click selects and previews, ⌘ adds, Shift takes everything between. */
export function pick(e: { metaKey: boolean; ctrlKey: boolean; shiftKey: boolean }, m: Media, all: Media[]) {
  const sel = app().media;
  if (e.shiftKey && anchor && all.some((x) => x.id === anchor)) { const a = all.findIndex((x) => x.id === anchor), b = all.findIndex((x) => x.id === m.id); put({ media: [m.id, ...all.slice(Math.min(a, b), Math.max(a, b) + 1).map((x) => x.id).filter((i) => i !== m.id)], focus: "media" }); return false; }
  anchor = m.id;
  if (e.metaKey || e.ctrlKey) { put({ media: sel.includes(m.id) ? sel.filter((i) => i !== m.id) : [m.id, ...sel], focus: "media" }); return false; }
  return true;
}
const hit = (m: Media, all: Media[]) => ({
  "aria-label": m.name,
  onPointerDown: (e: React.PointerEvent) => { if (e.button || e.shiftKey || e.metaKey || e.ctrlKey) return; if (!app().media.includes(m.id)) put({ media: [m.id], focus: "media" }); if (!m.offline) drag(e, m); },
  onClick: (e: React.MouseEvent) => { if (pick(e, m, all)) { put({ media: [m.id], focus: "media" }); openSource(m.id); } },
  onDoubleClick: () => !m.offline && toTimeline([placed(m)]),
});
const facts = (m: Media) => [m.width ? `${m.width}×${m.height}` : "", m.kind === "video" ? `${+m.fps.toFixed(2)} fps` : "", moving(m) ? clock(m.duration) : "", bytes(m.size)].filter(Boolean).join(" · ");
const strip = (m: Media, n: number) => (moving(m) && m.kind === "video" ? Array.from({ length: n }, (_, i) => (m.duration * (i + 0.5)) / n) : [0]);

const One = memo(function One({ m, on, view, all }: { m: Media; on: boolean; view: View; all: () => Media[] }) {
  const h = hit(m, []), c = { ...h, onClick: (e: React.MouseEvent) => { if (pick(e, m, all())) { put({ media: [m.id], focus: "media" }); openSource(m.id); } } };
  const cls = cx("tile media", on && "on", m.offline && "gone"), tint = <i className="tint" style={{ background: colour(m.label) }} />;
  if (view === "list") return <tr className={cls} data-media={m.id} onContextMenu={(e) => mediaMenu(e, m)}><td><button className="hit" {...c}><Thumb m={m} /><Badges m={m} /></button></td><td className="mname" title={m.path} onClick={(e) => c.onClick(e)} onDoubleClick={h.onDoubleClick} onPointerDown={h.onPointerDown}>{m.label && tint}{m.name}</td><td>{moving(m) ? clock(m.duration) : ""}</td><td>{m.width ? `${m.width}×${m.height}` : ""}</td><td>{m.kind === "video" ? +m.fps.toFixed(2) : ""}</td><td>{m.codec}</td><td>{bytes(m.size)}</td><td>{m.imported ? new Date(m.imported).toLocaleDateString(undefined, { day: "numeric", month: "short" }) : ""}</td><td>{"★".repeat(m.rating)}</td></tr>;
  if (view === "film") return <div className={cx(cls, "film", !moving(m) && "still")} data-media={m.id} onContextMenu={(e) => mediaMenu(e, m)}><span title={m.path}>{m.label && tint}<b>{m.name}</b><small>{facts(m)}</small></span><div className="frames"><Badges m={m} />{m.kind === "audio" ? <button className="hit" {...c}><Wave args={{ media: m.id }} /></button> : strip(m, 8).map((t, i) => <button key={i} className="hit" {...h} aria-label={`${m.name} at ${clock(t)}`} title={clock(t)} onClick={(e) => { if (pick(e, m, all())) { put({ media: [m.id], focus: "media" }); openSource(m.id, moving(m) ? t : undefined); } }}><Thumb m={m} at={t} /></button>)}</div></div>;
  if (view === "sheet") return <div className={cx(cls, "sheet")} data-media={m.id} onContextMenu={(e) => mediaMenu(e, m)}><div className="cells">{m.kind === "video" ? strip(m, 9).map((t, i) => <button key={i} className="hit" {...h} aria-label={`${m.name} at ${clock(t)}`} title={clock(t)} onClick={(e) => { if (pick(e, m, all())) { put({ media: [m.id], focus: "media" }); openSource(m.id, t); } }}><Thumb m={m} at={t} /></button>) : <button className="hit one" {...c}><Thumb m={m} /></button>}<Badges m={m} /></div><span title={m.path}>{m.label && tint}{m.name}<small>{facts(m)}</small></span></div>;
  return <div className={cls} data-media={m.id} onContextMenu={(e) => mediaMenu(e, m)}><button className="hit" {...c}><Thumb m={m} /><Badges m={m} /></button><span title={m.path}>{m.label && tint}{m.name}{m.rating > 0 && <small className="stars">{m.rating}★</small>}</span></div>;
});
export function MediaItems({ items, view, size, dense }: { items: Media[]; view: View; size: number; dense: boolean }) {
  const sel = useApp((s) => s.media), p = useProject();
  latest = items; void p;
  const list = items.map((m) => <One key={m.id} m={m} on={sel.includes(m.id)} view={view} all={current} />);
  if (view === "list") return <div className="mtable"><table><thead><tr><th /><th>Name</th><th>Length</th><th>Size</th><th>fps</th><th>Codec</th><th>File</th><th>Added</th><th>Rating</th></tr></thead><tbody>{list}</tbody></table></div>;
  if (view === "film") return <div className="mfilm">{list}</div>;
  return <div className={cx("mgrid", dense && "dense", view === "sheet" && "sheets")} style={{ ["--tile" as any]: (view === "sheet" ? size * 1.04 : size) + "px" }}>{list}</div>;
}
let latest: Media[] = [];
const current = () => latest;
