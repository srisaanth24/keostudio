import { RotateCcw, X } from "lucide-react";
import { useEffect, useState } from "react";
import { keyText } from "./api";
import { put, useApp } from "./hooks";
import { assign, changed, comboOf, find, FIXED, keysOf, original, pretty, RESERVED, SHORTCUTS } from "./shortcuts";
import { Btn, cx, Icon, Modal, Search } from "./ui";

/** Keys and clicks that belong to a place rather than to the whole app, so they are listed but not changed here. */
export const PLACES: [string, [string, string][]][] = [
  ["With the mouse", [["Click", "Anywhere in the timeline, ahead or behind: the playhead goes there"], ["Drag", "The playhead or the time line above the tracks: move through the video. Hold at the edge to keep going"], ["Wheel", "Up and down the tracks. Over the time line, or with ⇧, along the video"], ["Middle button", "Hold and move the whole timeline"], ["Drag a clip", "On the timeline: move it. In the player: place it, with lines for the middle and the edges. ⌘ switches the snapping off"], ["Drag an edge", "Of a clip on the timeline: trim it"], ["Drag a corner", "In the player: make the clip smaller or bigger"], ["Drag the round handle", "In the player: turn the clip. ⇧ goes in steps of 15°"], ["Double-click a slider", "Back to its usual value"], ["Double-click", "A title in the player: change its words"], ["⌥ click", "On a clip: ask where the duplicate goes"], ["⌥ drag", "Copy a clip to where you drop it"], ["⇧ click", "Select more clips or keyframes"], ["Double click", "On the strip under a selected clip: add or remove a keyframe"], ["Right-click", "Everything that can be done to a clip"], ["⌘ scroll", "Over the timeline: zoom. Over the player: size of the selected clip"]]],
  ["With the trackpad", [["Two fingers", "Move along the timeline and through the tracks"], ["Pinch", "Over the timeline: zoom in and out"], ["Pinch the player", "Make the selected clip smaller or bigger"], ["Two-finger click", "Everything that can be done to a clip"]]],
  ["In the media monitor", [["J K L", "Backwards, stop, forwards"], ["I / O", "In and Out"], [",", "Insert at the playhead"], [".", "Add at the playhead"], ["↩", "Add the selected media"], ["Esc", "Back to the timeline"]]],
];
const nameOf = (id?: string) => SHORTCUTS.find((s) => s.id === id)?.name;
/** The list of all keys. Click one, then press the new combination. */
export function Shortcuts() {
  const own = useApp((s) => s.settings.keys) as Record<string, string[]> | undefined, [q, setQ] = useState(""), [on, setOn] = useState<string | null>(null), [note, setNote] = useState<{ text: string; bad?: boolean } | null>(null);
  useEffect(() => {
    if (!on) return;
    const press = (e: KeyboardEvent) => {
      e.preventDefault(); e.stopPropagation(); if (e.key === "Escape") return setOn(null);
      const c = comboOf(e); if (!c) return;
      if (RESERVED.has(c)) return setNote({ text: `${pretty(c)} is kept by the system. Press another combination.`, bad: true });
      const was = find(c); assign(on, c); setOn(null); setNote({ text: was && was !== on ? `${pretty(c)} now does "${nameOf(on)}". "${nameOf(was)}" lost it${keysOf(was).length ? "" : " and has no key"}.` : `${pretty(c)} now does "${nameOf(on)}".` });
    };
    addEventListener("keydown", press, true); return () => removeEventListener("keydown", press, true);
  }, [on]);
  const w = q.toLowerCase().trim(), hit = (s: { id: string; name: string; group: string }) => !w || `${s.name} ${s.group} ${keysOf(s.id).map(pretty).join(" ")}`.toLowerCase().includes(w), l = SHORTCUTS.filter(hit), groups = [...new Set(l.map((s) => s.group))], some = Object.keys(own ?? {}).length > 0, places = PLACES.map(([t, r]) => [t, r.filter((x) => !w || `${t} ${x.join(" ")}`.toLowerCase().includes(w))] as const).filter((x) => x[1].length);
  return <Modal title="Keyboard shortcuts" wide foot={<><Btn disabled={!some} onClick={() => { original(); setNote({ text: "All keys are back to how they came." }); }}><RotateCcw size={12} />Reset all</Btn><span className="grow" /><Btn kind="main" onClick={() => put({ modal: null })}>Done</Btn></>}>
    <Search value={q} onChange={setQ} placeholder="Find a command or a key" /><p className={cx("keynote", note?.bad ? "bad" : "mute")} role="status">{on ? `Press the new keys for "${nameOf(on)}". Esc cancels.` : note?.text ?? "Click a key to change it."}</p>
    <div className="keylist">{groups.map((g) => <section key={g}><h3>{g}</h3>{l.filter((s) => s.group === g).map((s) => { const k = keysOf(s.id), fixed = FIXED.has(s.id); return <div key={s.id} className={cx(on === s.id && "on")}><span>{s.name}</span>{changed(s.id) && <Icon label={`Original key for ${s.name}`} onClick={() => { original(s.id); setNote({ text: `"${s.name}" has its original key again.` }); }}><RotateCcw size={11} /></Icon>}{!fixed && k.length > 0 && <Icon label={`No key for ${s.name}`} onClick={() => { assign(s.id, null); setNote({ text: `"${s.name}" has no key now.` }); }}><X size={11} /></Icon>}<button disabled={fixed} aria-label={`Change the key for ${s.name}`} title={fixed ? "This key cannot be changed" : "Click, then press the new keys"} onClick={() => { setNote(null); setOn(on === s.id ? null : s.id); }}>{on === s.id ? <kbd className="wait">Press keys</kbd> : k.length ? k.map((x) => <kbd key={x}>{pretty(x)}</kbd>) : <kbd className="none">Add</kbd>}</button></div>; })}</section>)}
      {places.map(([t, r]) => <section key={t}><h3>{t}</h3>{r.map(([k, d]) => <div key={k}><span>{d}</span><kbd>{keyText(k)}</kbd></div>)}</section>)}{!l.length && !places.length && <p className="mute">Nothing matches those words.</p>}</div></Modal>;
}
