import { ArrowLeftRight, ArrowUpDown, AudioLines, ChevronsDown, ChevronsUp, ClipboardPaste, Copy, FlipHorizontal2, FoldHorizontal, Footprints, ListOrdered, Repeat, Rewind, StretchHorizontal, UnfoldHorizontal, type LucideIcon } from "lucide-react";
import { useState } from "react";
import { setting, useApp, useClip } from "../hooks";
import { copyKeys, fitKeys, FOLLOW, flipKeys, followSound, hasKeys, pasteKeys, repeatKeys, reverseKeys, staggerKeys, stepKeys, strengthKeys, stretchKeys } from "../keytools";
import { hint } from "../shortcuts";
import { cx, Row, Section, Toggle } from "../ui";

type T = [string, string, LucideIcon, () => unknown];
const Tiles = ({ l }: { l: T[] }) => <div className="ktools">{l.map(([n, about, I, run]) => <button key={n} title={about} onClick={() => run()}><I size={17} /><span>{n}</span></button>)}</div>;
/** What can be done with a whole group of keyframes at once. */
export function KeyTools() {
  const f = useClip(), auto = useApp((s) => !!s.settings.auto_key), pick = useApp((s) => (s.keysel && s.keysel.clip === f?.clip.id ? s.keysel.frames.length : 0)), many = useApp((s) => s.sel.length), [much, setMuch] = useState(0.6), [what, setWhat] = useState("scale");
  return <><Section title="Automatic keyframes"><Row label="Make keyframes while I edit" hint="Move, size or turn something and KEO adds a keyframe at the playhead"><Toggle label="Make keyframes while I edit" on={auto} onChange={(v) => setting("auto_key", v)} /></Row></Section>
    <p className="mute pad">{!f ? "Select a clip that has keyframes." : pick > 1 ? `These work on the ${pick} keyframes you chose.` : "These work on all keyframes of the clip. Choose a few with Shift to change only those."}</p>
    <fieldset disabled={!f || f.track.locked}>
      <Section title="Copy"><Tiles l={[["Copy", `Copy the keyframes (${hint("key_copy")})`, Copy, copyKeys], ["Paste here", `Paste at the playhead, on every selected clip (${hint("key_paste")})`, ClipboardPaste, () => pasteKeys()], ["Paste to fit", "Paste so the movement fills each selected clip", StretchHorizontal, () => pasteKeys(true)], ["One by one", many > 1 ? "Each selected clip starts a little later than the one before" : "Select two or more clips: each starts a little later than the one before", ListOrdered, () => staggerKeys()]]} />{!hasKeys() && <p className="mute">Keyframes can go from one clip to another, also to text and pictures.</p>}</Section>
      <Section title="Time"><Tiles l={[["Reverse", `The movement plays backwards (${hint("key_reverse")})`, Rewind, reverseKeys], ["Fit to clip", "Spread the keyframes over the whole clip", UnfoldHorizontal, fitKeys], ["Faster", "The same movement in half the time", FoldHorizontal, () => stretchKeys(0.5)], ["Slower", "The same movement in twice the time", ArrowLeftRight, () => stretchKeys(2)], ["Repeat", "Do it again and again until the clip ends", Repeat, () => repeatKeys(false)], ["There and back", "Forwards, backwards, forwards, until the clip ends", ArrowUpDown, () => repeatKeys(true)], ["Stop motion", "Hold still between eight poses a second", Footprints, () => stepKeys()]]} /></Section>
      <Section title="Movement"><Tiles l={[["Stronger", "A quarter more movement", ChevronsUp, () => strengthKeys(1.25)], ["Softer", "A fifth less movement", ChevronsDown, () => strengthKeys(0.8)], ["Mirror", "Left becomes right", FlipHorizontal2, () => flipKeys("x")], ["Upside down", "Up becomes down", ArrowUpDown, () => flipKeys("y")]]} /></Section>
      <Section title="Follow the sound"><p className="mute">KEO listens to the music and voices under the clip and writes keyframes that move with them.</p><div className="pickp">{Object.entries(FOLLOW).map(([k, v]) => <button key={k} className={cx(what === k && "on")} onClick={() => setWhat(k)}>{v.name}</button>)}</div>
        <label className="howmuch"><span>How much</span><input type="range" min={0.15} max={1} step={0.05} value={much} onChange={(e) => setMuch(+e.target.value)} /><em>{Math.round(much * 100)} %</em></label><Tiles l={[["Follow", "Write the keyframes", AudioLines, () => followSound(what, much)]]} /></Section></fieldset></>;
}
