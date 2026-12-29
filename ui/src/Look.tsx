import { useRef } from "react";
import { ACCENTS } from "./accent";
import { app, put, setting, useApp } from "./hooks";
import { Btn, cx, Row, Section, Select, Toggle } from "./ui";

export const SHADES: [string, string, string, string][] = [["charcoal", "Charcoal", "#1f1f1f", "#343434"], ["black", "Black", "#111111", "#262626"], ["grey", "Soft grey", "#2d2d2d", "#454545"], ["slate", "Slate", "#1c2127", "#313a44"], ["warm", "Warm", "#23201d", "#3a3530"]];
const KINDS: [string, string, string][] = [["video", "Video", "#2b3947"], ["audio", "Sound", "#2c7355"], ["text", "Text", "#a3543a"], ["shape", "Shapes", "#35768a"], ["layer", "Layers", "#5f54a0"]];
/** Puts the user's look on the window. Colours of the workspace are always greys, so pictures are judged fairly. */
export function dressUp(s: Record<string, any>) {
  const r = document.documentElement; r.dataset.shade = s.shade ?? "charcoal"; r.dataset.corners = s.corners ?? "soft"; r.style.fontFamily = s.app_font ? `"${String(s.app_font).replace(/["\\]/g, "")}", -apple-system, "Segoe UI", system-ui, sans-serif` : "";
  for (const [k] of KINDS) { const v = s.clip_colors?.[k]; if (/^#[0-9a-f]{6}$/i.test(v ?? "")) r.style.setProperty("--c-" + k, v); else r.style.removeProperty("--c-" + k); }
}
/** Shows a colour at once and saves it when the user stops moving. */
function useLater() { const t = useRef(0); return (k: string, v: any) => { put({ settings: { ...app().settings, [k]: v } }); clearTimeout(t.current); t.current = window.setTimeout(() => setting(k, v), 300); }; }
/** Back to how KEO Studio looks when it is new. */
export async function plainLook() { for (const [k, v] of Object.entries({ accent: ACCENTS[0][1], shade: "charcoal", corners: "soft", app_font: "", clip_colors: {}, scale: 1, examples: true, previews: "auto" })) await setting(k, v); }
export function Look() {
  const s = useApp((x) => x.settings), fonts = useApp((x) => x.lib?.fonts) ?? [], later = useLater(), now = (s.accent ?? ACCENTS[0][1]).toLowerCase(), mine = s.clip_colors ?? {};
  return <><Section title="Colours"><Row label="Button colour" hint="For buttons and options only. The workspace stays grey"><div className="accents">{ACCENTS.map(([n, c]) => <button key={c} title={n} aria-label={`${n} accent`} aria-pressed={now === c} className={cx(now === c && "on")} style={{ background: c }} onClick={() => setting("accent", c)} />)}<label title="Choose any colour" className={cx("own", !ACCENTS.some((a) => a[1] === now) && "on")}><input type="color" aria-label="Any accent colour" value={now} onChange={(e) => later("accent", e.target.value)} /></label></div></Row>
      <Row label="Workspace"><div className="shades">{SHADES.map(([k, n, a, b]) => <button key={k} title={n} aria-label={`${n} workspace`} aria-pressed={(s.shade ?? "charcoal") === k} className={cx((s.shade ?? "charcoal") === k && "on")} onClick={() => setting("shade", k)}><i style={{ background: a }}><b style={{ background: b }} /><b style={{ background: b }} /></i><span>{n}</span></button>)}</div></Row>
      <Row label="Clips in the timeline"><div className="kinds">{KINDS.map(([k, n, c]) => <label key={k} title={`Colour of ${n.toLowerCase()} clips`}><i style={{ background: mine[k] ?? c }} /><span>{n}</span><input type="color" aria-label={`Colour of ${n.toLowerCase()} clips`} value={mine[k] ?? c} onChange={(e) => later("clip_colors", { ...(app().settings.clip_colors ?? {}), [k]: e.target.value })} /></label>)}{Object.keys(mine).length > 0 && <button className="link" onClick={() => setting("clip_colors", {})}>Reset</button>}</div></Row></Section>
    <Section title="Shape and size"><Row label="Corners"><div className="chips">{[["square", "Square"], ["soft", "Soft"], ["round", "Round"]].map(([k, n]) => <Btn key={k} kind="quiet" className={cx((s.corners ?? "soft") === k && "on")} onClick={() => setting("corners", k)}>{n}</Btn>)}</div></Row>
      <Row label="Text and button size"><Select label="Interface size" value={String(s.scale ?? 1)} options={[["0.8", "Smallest, 80%"], ["0.9", "Small, 90%"], ["1", "Normal"], ["1.1", "Large, 110%"], ["1.25", "Largest, 125%"]]} onChange={(v) => setting("scale", +v)} /></Row>
      <Row label="Letters" hint="The font of menus and buttons"><Select label="Font of the interface" value={s.app_font ?? ""} options={[["", "As this computer"], ...fonts.map((f) => [f, f] as [string, string])]} onChange={(v) => setting("app_font", v)} /></Row></Section>
    <Section title="Pictures"><Row label="Explaining pictures" hint="Show what a tool does with a picture. Off shows words"><Toggle label="Explaining pictures" on={s.examples !== false} onChange={(v) => setting("examples", v)} /></Row>
      <Row label="Moving previews" hint="Shows what each effect, filter, transition and animation does"><Select label="Moving previews" value={s.previews ?? "auto"} options={[["auto", "Always moving"], ["hover", "When I point at one"], ["off", "Off, still pictures"]]} onChange={(v) => setting("previews", v)} /></Row></Section></>;
}
