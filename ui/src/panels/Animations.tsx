import { Trash2 } from "lucide-react";
import { useState } from "react";
import { app, edit, live, play, put, rate, seek, settle, useApp, usePlay, useProject } from "../hooks";
import { touch } from "../Preview";
import { seqOf } from "../store";
import { Face, Try } from "../Picks";
import type { AnimationDef, Clip, ClipAnimation, Slot } from "../types";
import { Btn, cx, Empty, Icon, Pic, Row, Search, Section, Slider, Tabs } from "../ui";

export const SLOTS: [Slot, string][] = [["in", "In"], ["out", "Out"], ["combo", "Combo"]];
const VERB: Record<Slot, string> = { in: "Plays as the clip appears.", out: "Plays as the clip ends.", combo: "Repeats for the whole clip. You can use it with In and Out." };
export const animationOf = (c: Clip, s: Slot): ClipAnimation | null => c[`animation_${s}`] ?? null;
export const canAnimate = (c: Clip) => c.source.type !== "adjustment";
/** The selected clips an animation can go on. */
const targets = () => seqOf(app().st!.project).tracks.filter((t) => t.kind === "video" && !t.locked).flatMap((t) => t.clips).filter((c) => app().sel.includes(c.id) && canAnimate(c));

let stop: (() => void) | null = null;
/** Plays just the animated part of a clip, then pauses. */
export function watch(c: Clip, s: Slot) {
  const a = animationOf(c, s); if (!a) return;
  stop?.(); play(false);
  const end = c.start + c.duration, pad = Math.round(rate() * 0.3), len = s === "combo" ? Math.max(a.duration, Math.round(rate() * 1.5)) : a.duration;
  const from = s === "out" ? Math.max(c.start, end - len - pad) : c.start, to = s === "out" ? end - 1 : Math.min(end - 1, from + len + pad);
  touch(); seek(from); play(true);
  let begun = false;
  const off = usePlay.subscribe((p) => { if (p.playing) begun = true; else if (begun) return done(); if (p.frame >= to && p.frame < to + rate()) { done(); play(false); touch(); seek(to); } else if (p.frame > to || p.frame < from - 1) done(); });
  const done = () => { off(); if (stop === done) stop = null; }; stop = done;
}
const send = (l: Clip[], s: Slot, make: (c: Clip) => ClipAnimation | null, name: string) => edit(l.map((c) => ({ operation: "set_animation", clip_id: c.id, slot: s, animation: make(c) })), name);
async function apply(d: AnimationDef | null, s: Slot) {
  const l = targets(); if (!l.length) return;
  const v = await send(l, s, (c) => { const old = animationOf(c, s); return d && { kind: d.id, duration: old?.duration ?? Math.max(1, Math.round(d.seconds * rate())), intensity: old?.intensity ?? 1 }; }, d ? `${d.name} animation` : "Remove animation");
  const c = v && d && seqOf(v.project).tracks.flatMap((t) => t.clips).find((x) => x.id === l[0].id); if (c) watch(c, s);
}
/** Length and strength of the animation in one slot. */
export function AnimationCard({ c, slot }: { c: Clip; slot: Slot }) {
  const lib = useApp((s) => s.lib)!, p = useProject()!, a = animationOf(c, slot), r = p.settings.fps.num / p.settings.fps.den, d = a && lib.animations.find((x) => x.id === a.kind && x.combo === (slot === "combo"));
  if (!a) return null;
  const other = slot === "in" ? c.animation_out : slot === "out" ? c.animation_in : null, max = slot === "combo" ? 10 : Math.max(0.1, Math.min(5, slot === "out" ? (c.duration - (other?.duration ?? 0)) / r : c.duration / r));
  const set = (v: Partial<ClipAnimation>, done: boolean) => live(`${c.id}an${slot}`, [{ operation: "set_animation", clip_id: c.id, slot, animation: { ...a, ...v } }], "Change animation").then(() => { if (done) settle(); });
  return <div className="card"><header><Face kind="animation" id={`${slot}:${a.kind}`} strip={slot} /><b>{SLOTS.find((x) => x[0] === slot)![1]}: {d?.name ?? a.kind}</b><button className="link" onClick={() => watch(c, slot)}>Play</button><Icon label={`Remove ${slot} animation`} onClick={() => send([c], slot, () => null, "Remove animation")}><Trash2 size={12} /></Icon></header>
    <Row label={slot === "combo" ? "Cycle" : "Length"}><Slider label={slot === "combo" ? "Length of one cycle" : "Length"} value={a.duration / r} min={0.1} max={max} digits={2} unit="s" home={d?.seconds ?? 0.6} onChange={(v, done) => set({ duration: Math.max(1, Math.round(v * r)) }, done)} /></Row>
    {d?.adjustable && <Row label="Intensity"><Slider label="Intensity" value={a.intensity * 100} min={0} max={200} unit="%" home={100} onChange={(v, done) => set({ intensity: v / 100 }, done)} /></Row>}</div>;
}
/** Shown with a clip's other effects. */
export function AnimationSection({ c }: { c: Clip }) {
  const lib = useApp((s) => s.lib)!, none = SLOTS.every(([s]) => !animationOf(c, s));
  return canAnimate(c) ? <Section title="Animations" right={<button className="link" onClick={() => put({ tab: "motion", motionTab: "animations" })}>Browse</button>}>{none && <Try kind="animation" strip="in" ids={["pop", "rise", "zoom_in"].filter((id) => lib.animations.some((a) => a.id === id && !a.combo)).slice(0, 3)} run={(id) => { const d = lib.animations.find((a) => a.id === id && !a.combo); if (d) apply(d, "in"); }} />}{SLOTS.map(([s]) => <AnimationCard key={s} c={c} slot={s} />)}</Section> : null;
}
export function Animations({ c }: { c: Clip }) {
  const lib = useApp((s) => s.lib)!, n = useApp((s) => s.sel.length), [slot, setSlot] = useState<Slot>("in"), [q, setQ] = useState(""), [cat, setCat] = useState("all"), on = animationOf(c, slot);
  const every = lib.animations.filter((a) => a.combo === (slot === "combo")), cats = [...new Set(every.map((a) => a.category))], group = cats.includes(cat) ? cat : "all", list = every.filter((a) => (group === "all" || a.category === group) && (a.name + a.category).toLowerCase().includes(q.trim().toLowerCase()));
  if (!canAnimate(c)) return <Empty title="Nothing to animate">An adjustment layer has no picture of its own. Select a video, photo, text or element.</Empty>;
  return <><Tabs tabs={SLOTS.map(([s, l]) => [s, animationOf(c, s) ? `${l} ●` : l] as [Slot, string])} value={slot} onChange={setSlot} /><p className="mute pad">{VERB[slot]}{n > 1 ? ` Applies to all ${n} selected clips.` : ""}</p>
    {on && <div className="pad"><AnimationCard c={c} slot={slot} /></div>}
    <Search value={q} onChange={setQ} placeholder="Search animations" /><Tabs pills tabs={[["all", "All"], ...cats.map((x) => [x, x] as [string, string])]} value={group} onChange={setCat} />
    <div className="grid anims">{!q && group === "all" && <div className={cx("tile", !on && "on")}><button className="hit nil" aria-label="No animation" aria-pressed={!on} disabled={!on} onClick={() => apply(null, slot)}>None</button><span>None</span></div>}
      {list.map((a) => <div key={a.id} className={cx("tile", on?.kind === a.id && "on")} title={a.name}><button className="hit" aria-label={a.name} aria-pressed={on?.kind === a.id} onClick={() => apply(a, slot)}><Pic strip={slot} args={{ kind: "animation", id: `${slot}:${a.id}` }} /></button><span>{a.name}</span></div>)}</div>
    {!list.length && <Empty title="Nothing found">Try another word or group. <Btn onClick={() => { setQ(""); setCat("all"); }}>Show all</Btn></Empty>}</>;
}
