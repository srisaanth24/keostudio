import { ArrowDown, ArrowUp, GripVertical, Lock, LockOpen, RotateCcw, Trash2, Undo2, X } from "lucide-react";
import { useState } from "react";
import { LAYOUTS } from "./actions";
import { app, put, setting, useApp } from "./hooks";
import { PLACES } from "./modules/media/components/Monitor";
import { Look, plainLook } from "./Look";
import { canUnmove, hide, isShown, nameOf, show, unmove, WorkspaceMap } from "./Sections";
import { PROPS } from "./Inspector";
import { TOPBAR } from "./topbar";
import { TABS } from "./tabs";
import { BAR, TOOLS } from "./timeline/tools";
import { Btn, cx, Icon, Row, Section, Select, Slider, Tabs, Toggle } from "./ui";
import { arrange, BASE, parts, saveLayout, setWs, useLayout, usual, useWs, type Saved, type Shown } from "./workspace";

type Item = { id: string; name: string; icon: any };
/** A list whose rows can be dragged into another order and switched off. */
function Order({ items, value, onChange, must = [] }: { items: Item[]; value: Shown; onChange: (v: Shown) => void; must?: string[] }) {
  const list = arrange(items, (x) => x.id, value, true), [d, setD] = useState<{ id: string; to: number } | null>(null), H = 29;
  const move = (id: string, to: number) => { const l = list.map((x) => x.id).filter((x) => x !== id); l.splice(Math.max(0, Math.min(l.length, to)), 0, id); onChange({ ...value, order: l }); };
  const grab = (e: React.PointerEvent, id: string, from: number) => { if (e.button) return; e.preventDefault(); const y0 = e.clientY; let to = from; const m = (q: PointerEvent) => { to = Math.max(0, Math.min(list.length - 1, from + Math.round((q.clientY - y0) / H))); setD({ id, to }); }, u = () => { removeEventListener("pointermove", m); removeEventListener("pointerup", u); setD(null); if (to !== from) move(id, to); }; addEventListener("pointermove", m); addEventListener("pointerup", u); };
  const seen = d ? (() => { const l = list.filter((x) => x.id !== d.id); l.splice(d.to, 0, list.find((x) => x.id === d.id)!); return l; })() : list;
  return <div className="order">{seen.map((x, i) => { const off = value.hidden.includes(x.id), I = x.icon; return <div key={x.id} className={cx(off && "off", d?.id === x.id && "held")}><i title="Drag to reorder" onPointerDown={(e) => grab(e, x.id, i)}><GripVertical size={12} /></i><I size={13} /><span>{x.name}</span><Icon label={`Move ${x.name} up`} disabled={!i} onClick={() => move(x.id, i - 1)}><ArrowUp size={11} /></Icon><Icon label={`Move ${x.name} down`} disabled={i === seen.length - 1} onClick={() => move(x.id, i + 1)}><ArrowDown size={11} /></Icon><Toggle label={`Show ${x.name}`} on={!off} onChange={(v) => !must.includes(x.id) && onChange({ ...value, hidden: v ? value.hidden.filter((h) => h !== x.id) : [...value.hidden, x.id] })} /></div>; })}</div>;
}
const PAGES = [["layout", "Layout"], ["look", "Look"], ["buttons", "Buttons"]] as [string, string][], SETS = [["tabs", "Panels"], ["props", "Properties"], ["tools", "Timeline"], ["clip", "Clip"], ["top", "Top bar"]] as [string, string][];
/** The Customise page. It stands beside the workspace, so each change is seen as it is made. */
export function Customise() {
  const w = useWs(), s = useApp((x) => x.settings), [tab, setTab] = useState("layout"), [set, setSet] = useState("tabs"), mine = (s.layouts ?? []) as Saved[]; useApp((x) => `${x.leftOpen}${x.rightOpen}${x.dock}`);
  const items = (l: { id: string; name: string; icon: any }[]) => l.map((t) => ({ id: t.id, name: t.name, icon: t.icon })), all = parts(w), free = TABS.filter((t) => !all.includes("tab:" + t[0]));
  return <aside className="custom" aria-label="Customise"><header><h2>Customise</h2><Icon label="Close" onClick={() => put({ custom: false })}><X size={14} /></Icon></header><Tabs tabs={PAGES} value={tab} onChange={setTab} /><div className="scrolly">
    {tab === "layout" && <><Section title="Arrange"><WorkspaceMap /><p className="mute">Drag a section here, or drag the small bar at its top in the workspace. Near a side it docks there, in the middle it floats.</p><div className="chips"><Btn disabled={!canUnmove()} onClick={unmove}><Undo2 size={12} />Undo move</Btn><Btn className={cx(w.locked && "on")} aria-pressed={w.locked} onClick={() => setWs({ locked: !w.locked })}>{w.locked ? <Lock size={12} /> : <LockOpen size={12} />}{w.locked ? "Locked" : "Lock"}</Btn></div></Section>
      <Section title="Start from"><div className="chips">{LAYOUTS.map(([k, l, f]) => <Btn key={k} onClick={f}>{l}</Btn>)}</div>{mine.map((l) => <div key={l.name} className="saved"><button className="link" onClick={() => useLayout(l)}>{l.name}</button><Icon label={`Delete ${l.name}`} onClick={() => setting("layouts", mine.filter((x) => x !== l))}><Trash2 size={11} /></Icon></div>)}<Btn onClick={() => put({ modal: { kind: "rename", title: "Save this layout", value: `Layout ${mine.length + 1}`, done: (n: string) => { const t = n.trim(); if (t) saveLayout(t); } } })}>Save this layout…</Btn></Section>
      <Section title="Sections">{all.map((p) => <Row key={p} label={nameOf(p)}><Toggle label={nameOf(p)} on={isShown(p)} disabled={p === "player"} onChange={(v) => (v ? show(p) : hide(p))} />{!BASE.includes(p) && <span className="mute">own section</span>}</Row>)}{free.length > 0 && <Row label="Open more" hint="Keeps a panel open in a section of its own"><Select label="Open a panel as its own section" value="" options={[["", "Choose a panel"], ...free.map((t) => [t[0], t[1]] as [string, string])]} onChange={(v) => v && show("tab:" + v)} /></Row>}</Section>
      <Section title="Panel buttons"><Row label="Where"><Select label="Panel buttons" value={w.railAt} options={[["left", "Left side"], ["right", "Right side"], ["top", "Top"], ["bottom", "Bottom"]]} onChange={(v) => setWs({ railAt: v as any })} /></Row><Row label="Names"><Toggle label="Names of the panel buttons" on={w.railNames} onChange={(v) => setWs({ railNames: v })} /></Row></Section>
      <Section title="Size"><Row label="Track rows"><Select label="Track rows" value={w.rows} options={[["small", "Small"], ["normal", "Normal"], ["large", "Large"]]} onChange={(v) => setWs({ rows: v as any })} /></Row><Row label="Whole interface"><Select label="Whole interface" value={String(s.scale ?? 1)} options={[0.8, 0.9, 1, 1.1, 1.25].map((v) => [String(v), `${Math.round(v * 100)}%`])} onChange={(v) => setting("scale", +v)} /></Row><Row label="Media monitor"><Select label="Media monitor" value={w.monitor} options={PLACES} onChange={(v) => setWs({ monitor: v as any })} /></Row><Row label="Monitor height"><Slider label="Media monitor height" value={w.watch} min={110} max={460} home={usual().watch} onChange={(v, d) => setWs({ watch: Math.round(v) }, d)} /></Row><p className="mute">Drag the edges between the sections to resize them.</p></Section></>}
    {tab === "look" && <Look />}
    {tab === "buttons" && <><Tabs pills tabs={SETS} value={set} onChange={setSet} />
      {set === "tabs" && <Section title="Panel buttons"><Order items={TABS.map(([id, name, icon]) => ({ id, name, icon }))} value={w.rail} onChange={(rail) => setWs({ rail })} must={["media"]} /></Section>}
      {set === "props" && <Section title="Tabs of the properties"><Order items={items(PROPS)} value={w.props} onChange={(props) => setWs({ props })} must={["video", "audio", "text"]} /></Section>}
      {set === "tools" && <Section title="Buttons above the timeline"><Order items={items(TOOLS)} value={w.tools} onChange={(tools) => setWs({ tools })} /></Section>}
      {set === "clip" && <Section title="Buttons for the selected clip"><Row label="Show this row"><Toggle label="Clip buttons" on={w.showBar} onChange={(v) => setWs({ showBar: v })} /></Row><Order items={items(BAR)} value={w.bar} onChange={(bar) => setWs({ bar })} /></Section>}
      {set === "top" && <Section title="Buttons at the top right"><Order items={items(TOPBAR)} value={w.top} onChange={(top) => setWs({ top })} must={["customise", "settings", "export"]} /></Section>}</>}</div>
    <footer><Btn onClick={() => { if (tab === "look") return void plainLook(); const u = usual(); if (tab === "buttons") setWs({ rail: u.rail, tools: u.tools, bar: u.bar, top: u.top, props: u.props, showBar: true }); else { LAYOUTS[0][2](); setWs({ railAt: "left", railNames: true, locked: false, rows: "normal", monitor: "right", watch: u.watch }); } }}><RotateCcw size={12} />{tab === "look" ? "Back to the original look" : tab === "buttons" ? "Back to the original buttons" : "Back to the original layout"}</Btn></footer></aside>;
}
