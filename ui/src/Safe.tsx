import { put, setting, useApp, useProject } from "./hooks";
import { cx, Select } from "./ui";

/** Parts of the frame that apps cover, as fractions from the top, right, bottom and left. Apps change these, so they are kept generous. */
export type Zone = { id: string; name: string; note: string; in: [number, number, number, number]; app?: "tiktok" | "reels" | "shorts" | "video"; hard?: boolean };
const TALL: Zone[] = [
  { id: "all", name: "All phone apps", note: "Clear of the buttons in TikTok, Reels and Shorts.", in: [0.14, 0.13, 0.25, 0.06], app: "reels" },
  { id: "tiktok", name: "TikTok", note: "Clear of TikTok's buttons and caption.", in: [0.07, 0.12, 0.2, 0.055], app: "tiktok" },
  { id: "reels", name: "Instagram Reels", note: "Clear of the Reels buttons and caption.", in: [0.14, 0.12, 0.22, 0.06], app: "reels" },
  { id: "shorts", name: "YouTube Shorts", note: "Clear of the Shorts buttons and title.", in: [0.1, 0.13, 0.25, 0.045], app: "shorts" },
  { id: "grid", name: "Instagram profile grid", note: "What is left when the cover is cropped to 3:4.", in: [0.125, 0, 0.125, 0], hard: true },
];
const TV: Zone = { id: "tv", name: "TV and titles", note: "The usual 5% margin for words.", in: [0.05, 0.05, 0.05, 0.05] };
/** The safe zones that make sense for a frame of this shape. */
export function zones(w: number, h: number): Zone[] {
  const r = w / h, side = Math.max(0, (1 - 0.75 / r) / 2);
  if (r < 0.7) return TALL;
  if (r < 1.2) return [{ id: "all", name: "Feed post", note: "A small margin, so words do not touch the edge.", in: [0.05, 0.05, 0.05, 0.05] }, { id: "grid", name: "Instagram profile grid", note: "What is left when the post is cropped to 3:4.", in: [0, side, 0, side], hard: true }];
  return [{ id: "all", name: "YouTube", note: "Clear of the progress bar, the length label and captions.", in: [0.05, 0.05, 0.14, 0.05], app: "video" }, TV, { id: "vertical", name: "Vertical crop", note: "What is left when this is cropped to 9:16.", in: [0, (1 - 0.5625 / r) / 2, 0, (1 - 0.5625 / r) / 2], hard: true }, { id: "square", name: "Square crop", note: "What is left when this is cropped to 1:1.", in: [0, Math.max(0, (1 - 1 / r) / 2), 0, Math.max(0, (1 - 1 / r) / 2)], hard: true }];
}
export const zoneOf = (w: number, h: number, id: string) => { const l = zones(w, h); return l.find((z) => z.id === id) ?? l[0]; };

/** The zone drawn over a picture, with the outlines of what the app puts there. */
export function ZoneLines({ w, h, zone }: { w: number; h: number; zone: Zone }) {
  const [t, r, b, l] = zone.in, x = l * w, y = t * h, a = w - (l + r) * w, c = h - (t + b) * h, u = Math.min(w, h) / 100;
  return <svg className="zone" viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none" aria-hidden><path className={cx("out", zone.hard && "hard")} fillRule="evenodd" d={`M0 0H${w}V${h}H0ZM${x} ${y}V${y + c}H${x + a}V${y}Z`} /><rect x={x} y={y} width={a} height={c} rx={zone.hard ? 0 : u * 1.5} />
    <g className="ghost">{zone.app && zone.app !== "video" && <>{[0, 1, 2, 3].map((i) => <circle key={i} cx={w - u * 7} cy={h * (zone.app === "tiktok" ? 0.52 : 0.56) + i * u * 13.5} r={u * 3.6} />)}<rect x={u * 5} y={h * 0.83} width={u * 34} height={u * 3.4} rx={u * 1.7} /><rect x={u * 5} y={h * 0.83 + u * 6} width={u * 62} height={u * 3} rx={u * 1.5} /><rect x={u * 5} y={h * 0.83 + u * 11} width={u * 48} height={u * 3} rx={u * 1.5} /><rect x={w * 0.32} y={h * 0.045} width={w * 0.36} height={u * 3.4} rx={u * 1.7} /></>}
      {zone.app === "video" && <><rect x={w * 0.02} y={h * 0.925} width={w * 0.96} height={u * 0.9} rx={u * 0.45} />{[0, 1, 2].map((i) => <circle key={i} cx={w * 0.035 + i * u * 6} cy={h * 0.963} r={u * 1.6} />)}</>}</g></svg>;
}
export function useZone() { const p = useProject(), s = useApp((x) => x.settings), w = p?.settings.width ?? 16, h = p?.settings.height ?? 9; return { w, h, on: !!s.safe_area, zone: zoneOf(w, h, s.safe_app ?? "all"), list: zones(w, h) }; }
const choose = (v: string) => { if (v !== "off") { put({ settings: { ...useApp.getState().settings, safe_app: v } }); setting("safe_app", v); } setting("safe_area", v !== "off"); };
export function SafeSelect() { const { on, zone, list } = useZone(); return <span data-help="safe" title={on ? zone.note : "Show which parts other apps cover"}><Select label="Safe zones" value={on ? zone.id : "off"} options={[["off", "Safe zones: off"], ...list.map((z) => [z.id, z.name] as [string, string])]} onChange={choose} /></span>; }
