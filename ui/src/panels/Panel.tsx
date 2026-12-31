import { Flag, Mic, Music2, Heart, Pause, Play, Plus } from "lucide-react";
import { openRecord } from "../Record";
import { lazy, Suspense, useEffect, useMemo, useState } from "react";
import { call, pickFiles } from "../api";
import { act, app, dragStart, edit, fail, findClip, joins, now, place, put, rate, refreshLibrary, setting, task, toast, useApp, useClip, useProject, type DragItem } from "../hooks";
import { clock, nice, type EffectDef } from "../types";
import { Btn, cx, Empty, Icon, Pic, Row, Search, Section, Select, Slider, Tabs } from "../ui";
import { MediaPanel } from "../modules/media";
import { importFiles } from "../modules/media/services";
import { Mcp } from "./Mcp";
import { BigWheel, ColourPanel } from "./Colour";
import { Custom } from "./Custom";
import { Layers } from "./Layers";
import { Cameras } from "./Cameras";
import { Mixer } from "./Mixer";
import type { Tab } from "../store";
import { TextPanel } from "./Text";
import { cutName } from "../Inspector";
import { Elements } from "./Graphics";
import { Wave } from "./Wave";
import { Picks, Sign } from "../Picks";

const Motion = lazy(() => import("./Motion").then((m) => ({ default: m.Motion }))), KeyPanel = lazy(() => import("./KeyPanel").then((m) => ({ default: m.KeyPanel }))), Templates = lazy(() => import("./Templates").then((m) => ({ default: m.Templates })));
const fav = (id: string) => (app().settings.favorites ?? []).includes(id);
const toggleFav = (id: string) => setting("favorites", fav(id) ? app().settings.favorites.filter((x: string) => x !== id) : [...(app().settings.favorites ?? []), id]);

export function Library({ kind, items, title, note, wide, bare, top, pick }: { pick?: (id: string) => void; bare?: boolean; top?: any; kind: DragItem["kind"]; items: { id: string; name: string; category: string; description?: string; plugin?: string | null; off?: string; group?: string; new?: boolean }[]; title: string; note?: string; wide?: boolean }) {
  const [q, setQ] = useState(""), [cat, setCat] = useState("all"), favs: string[] = useApp((s) => s.settings.favorites) ?? [], key = (id: string) => `${kind}:${id}`;
  const cats = useMemo(() => [...new Set(items.map((i) => i.category))], [items]);
  const list = items.filter((i) => (cat === "all" || (cat === "fav" ? favs.includes(key(i.id)) : cat === "new" ? i.new : i.category === cat)) && (i.name + i.category + (i.description ?? "")).toLowerCase().includes(q.toLowerCase()));
  return <>{!bare && <header className="ph"><h2>{title}</h2></header>}{top}<Search value={q} onChange={setQ} placeholder={`Search ${title.toLowerCase()}`} />{note && <p className="mute pad">{note}</p>}
    <div className="shelfbox"><div className="shelf"><nav aria-label="Categories">{([["all", "All"], ["fav", "Favourites"], ...(items.some((i) => i.new) ? [["new", "New"]] : []), ...cats.map((c) => [c, nice(c).replace(/^Color$/, "Colour")])] as [string, string][]).map(([k, l]) => <button key={k} aria-current={cat === k} className={cx(cat === k && "on")} onClick={() => setCat(k)}>{l}</button>)}</nav><div className="pile" key={cat}><div className={cx("grid", wide && "two")}>{list.map((i) => <div key={i.id} className="tile" title={i.description ?? i.name}><button className="hit" onPointerDown={(e) => dragStart(e, { kind, id: i.id, label: i.name })} onClick={() => (pick ? pick(i.id) : place({ kind, id: i.id, label: i.name }))} aria-label={pick ? i.name : `Add ${i.name}`}><Pic strip={kind === "effect" ? (i.group === "filter" ? "wipe" : "fx") : kind === "transition" ? "cut" : kind === "text" || kind === "graphic" ? "text" : undefined} args={{ kind, id: i.id }} /></button><span>{i.name}</span><button className={cx("heart", favs.includes(key(i.id)) && "on")} aria-label={`Favourite ${i.name}`} aria-pressed={favs.includes(key(i.id))} onClick={() => toggleFav(key(i.id))}><Heart size={12} fill={favs.includes(key(i.id)) ? "currentColor" : "none"} /></button></div>)}</div>{!list.length && <Empty title={cat === "fav" ? "No favourites yet" : "Nothing found"}>{cat === "fav" ? "Use the heart on any item to keep it here." : "Try another word or category."}</Empty>}</div></div></div></>;
}

/** A sound as a tile: its loudness as the picture, a round button to listen, a click or a drag to use it. */
function SoundTile({ s, kind, on, hear, star }: { s: { id: string; name: string; seconds: number; bpm: number }; kind: "media" | "sound"; on: boolean; hear: () => void; star?: boolean }) {
  const liked = useApp((x) => (x.settings.favorites ?? []).includes("sound:" + s.id));
  return <div className={cx("tile snd", on && "on")} title={`${s.name} · ${clock(s.seconds)}${s.bpm > 0 ? ` · ${s.bpm} BPM` : ""}`}><button className="hit" aria-label={`Add ${s.name}`} onPointerDown={(e) => dragStart(e, { kind, id: s.id, label: s.name, seconds: s.seconds })} onClick={() => place({ kind, id: s.id, label: s.name })}><Wave args={kind === "media" ? { media: s.id } : { sound: s.id }} /><time>{clock(s.seconds)}</time></button><button className="hear" aria-label={on ? `Stop ${s.name}` : `Listen to ${s.name}`} title={on ? "Stop" : "Listen"} onClick={hear}>{on ? <Pause size={11} fill="currentColor" /> : <Play size={11} fill="currentColor" />}</button><span>{s.name}</span>{star && <button className={cx("heart", liked && "on")} aria-label={`Favourite ${s.name}`} aria-pressed={liked} onClick={() => toggleFav("sound:" + s.id)}><Heart size={12} fill={liked ? "currentColor" : "none"} /></button>}</div>;
}
function AudioPanel() {
  const lib = useApp((s) => s.lib)!, p = useProject()!, aud = useApp((s) => s.status?.audition), f = useClip(), [tab, setTab] = useState("music"), [q, setQ] = useState(""), [on, setOn] = useState<string | null>(null), favs: string[] = useApp((s) => s.settings.favorites) ?? [], [every, setEvery] = useState("1");
  useEffect(() => { if (aud === false) setOn(null); }, [aud]); useEffect(() => () => { call("audition").catch(() => {}); }, []);
  const hear = (id: string, k: string) => { if (on === id) { call("audition"); setOn(null); } else call("audition", { [k]: id }).then(() => setOn(id)).catch(fail); };
  const own = p.media.filter((m) => m.kind === "audio" || m.has_audio), rows = tab === "mine" ? own.map((m) => ({ id: m.id, name: m.name, seconds: m.duration, bpm: 0, category: "mine" })) : lib.sounds.filter((s) => (tab === "fav" ? favs.includes("sound:" + s.id) : s.category === tab));
  const beds = p.sequences.find((s) => s.id === p.active_sequence)!.tracks.filter((t) => t.kind === "audio").flatMap((t) => t.clips), [bed, setBed] = useState(""), b = beds.find((c) => c.id === bed) ?? beds.find((c) => /rise|beat|pulse|groove|music|lo|drive|synth|piano/i.test(c.name)) ?? beds[0], sel = useApp((s) => s.sel);
  const music = p.sequences.find((s) => s.id === p.active_sequence)!.tracks.filter((t) => t.kind === "audio");
  return <><header className="ph"><h2>Audio</h2><Btn onClick={() => openRecord("voice")}><Mic size={13} />Record</Btn><Btn onClick={() => importFiles()}><Plus size={13} />Import</Btn></header><Tabs tabs={[["music", "Music"], ["sfx", "SFX"], ["ambient", "Ambience"], ["mine", "In project"], ["fav", "Favourites"], ["tools", "Tools"]]} value={tab} onChange={setTab} />
    {tab !== "tools" ? <><Search value={q} onChange={setQ} placeholder="Search audio" /><div className="grid snds">{rows.filter((s) => s.name.toLowerCase().includes(q.toLowerCase())).map((s) => { const kind = tab === "mine" ? "media" : "sound"; return <SoundTile key={s.id} s={s} kind={kind} on={on === s.id} hear={() => hear(s.id, kind)} star={kind === "sound"} />; })}</div>{!rows.length && <Empty title={tab === "fav" ? "No favourites yet" : "No sound in this project"}>{tab === "fav" ? "Use the heart on any sound to keep it here." : "Imported audio and video with sound appear here."}</Empty>}</> :
      <div className="scrolly"><Section title="Rhythm"><Row label="Music clip"><Select label="Music clip" value={b?.id ?? ""} options={beds.map((c) => [c.id, c.name])} onChange={setBed} /></Row><Row label="Cut on"><Select label="Cut on" value={every} options={[["1", "Every beat"], ["2", "Every 2nd beat"], ["4", "Every 4th beat"], ["8", "Every 8th beat"]]} onChange={setEvery} /></Row><Picks list={[{ id: "sync", name: "Cut to beat", label: "Sync cuts to the beat", off: !b, art: <Sign icon={Music2} />, run: () => { task("beat_sync", { clips: sel.length > 1 ? sel : [], music: b!.id, every: +every }); } }, { id: "mark", name: "Mark beats", off: !b, art: <Sign icon={Flag} />, run: () => { task("beat_markers", { music: b!.id }); } }]} /><p className="mute">Uses the selected clips, or the main video track when fewer than two are selected.</p></Section>
        <Section title="Speech"><Picks list={[{ id: "silence", name: "Cut pauses", label: "Remove silence…", off: !f, art: <img src="./help/cuts.svg" alt="" />, run: () => put({ modal: { kind: "silence" } }) }, { id: "clean", name: "Clean voice", label: "Clean up voice", off: !f, art: <img src="./help/voice.svg" alt="" />, run: () => { f && edit(app().sel.map((c) => ({ operation: "set_audio", clip_id: c, audio: { noise_reduction: 0.7, is_voice: true } })), "Clean up voice"); } }, { id: "alone", name: "Voice only", label: "Isolate voice", off: !f, art: <img src="./help/separate.svg" alt="" />, run: () => { f && edit(app().sel.map((c) => ({ operation: "set_audio", clip_id: c, audio: { voice_isolation: true, is_voice: true } })), "Isolate voice"); } }, { id: "record", name: "Record", label: "Record your voice", art: <Sign icon={Mic} />, run: () => openRecord("voice") }]} />{!f && <p className="mute">Select a clip with speech first.</p>}</Section>
        <Section title="Track mix">{music.map((t) => <div key={t.id} className="card"><header><b>{t.name}</b></header><Row label="Volume"><Slider label={`${t.name} volume`} value={t.volume_db} min={-60} max={12} digits={1} unit=" dB" fill="green" onChange={(v, d) => d && edit([{ operation: "set_track", track_id: t.id, options: { volume_db: v } }], "Track volume")} /></Row><Row label="Duck under speech" hint="Lowers this track while clips marked as speech play"><Slider label={`${t.name} ducking`} value={t.ducking_db} min={0} max={30} digits={0} unit=" dB" onChange={(v, d) => d && edit([{ operation: "set_track", track_id: t.id, options: { ducking_db: v } }], "Ducking")} /></Row></div>)}</Section></div>}</>;
}
/** Your files, things saved for every project, and what comes with the app. */
let place0: "local" | "library" | "stock" = "local";
function MediaHome() {
  const [at0, setAt] = useState(place0), set = (v: typeof place0) => { place0 = v; setAt(v); };
  return <div className="mhome"><Tabs tabs={[["local", "Local"], ["library", "KEO Library"], ["stock", "Stock"]]} value={at0} onChange={set} />{at0 === "local" ? <MediaPanel /> : at0 === "library" ? <Assets /> : <Stock />}</div>;
}
function Stock() {
  const lib = useApp((s) => s.lib)!, [tab, setTab] = useState("scenes"), [q, setQ] = useState(""), [on, setOn] = useState<string | null>(null), aud = useApp((s) => s.status?.audition), hit = (n: string) => n.toLowerCase().includes(q.trim().toLowerCase());
  useEffect(() => { if (aud === false) setOn(null); }, [aud]); useEffect(() => () => { call("audition").catch(() => {}); }, []);
  const hear = (id: string) => { if (on === id) { call("audition"); setOn(null); } else call("audition", { sound: id }).then(() => setOn(id)).catch(fail); };
  const scenes = lib.scenes.filter((s) => hit(nice(s))), sounds = lib.sounds.filter((s) => s.category === tab && hit(s.name));
  return <><p className="mute pad">Comes with KEO Studio, works offline and is free to use in your videos.</p><Search value={q} onChange={setQ} placeholder="Search stock" /><Tabs pills tabs={[["scenes", "Backgrounds"], ["music", "Music"], ["sfx", "Sound effects"], ["ambient", "Ambience"]]} value={tab} onChange={setTab} />
    {tab === "scenes" ? <div className="grid">{scenes.map((s) => <div key={s} className="tile"><button className="hit" onPointerDown={(e) => dragStart(e, { kind: "scene", id: s, label: nice(s), seconds: 5 })} onClick={() => place({ kind: "scene", id: s, label: nice(s) })} aria-label={`Add ${nice(s)}`}><Pic args={{ kind: "scene", id: s }} /></button><span>{nice(s)}</span></div>)}</div> : <div className="grid snds">{sounds.map((s) => <SoundTile key={s.id} s={s} kind="sound" on={on === s.id} hear={() => hear(s.id)} star />)}</div>}
    {!(tab === "scenes" ? scenes : sounds).length && <Empty title="Nothing found">Try another word.</Empty>}</>;
}
function Assets() {
  const p = useProject()!, stills = p.media.filter((m) => m.kind === "image" && /[/\\]Generated Media[/\\]/.test(m.path));
  const lib = useApp((s) => s.lib)!, looks: any[] = useApp((s) => s.settings.looks) ?? [], sel = useApp((s) => s.sel), f = useClip(), [tab, setTab] = useState("looks");
  return <><Tabs pills tabs={[["looks", "Saved looks"], ["fonts", "Fonts"], ["frames", "Frames"]]} value={tab} onChange={setTab} />
    {tab === "frames" ? <><p className="mute pad">Frames you captured in the media player and pictures made for this project.</p>{!stills.length && <Empty title="No frames yet">Open a file in Media and use the camera button above the picture.</Empty>}<div className="grid">{stills.map((m) => <div key={m.id} className="tile media"><button className="hit" aria-label={`Add ${m.name}`} onPointerDown={(e) => dragStart(e, { kind: "media", id: m.id, label: m.name, seconds: 5 })} onClick={() => place({ kind: "media", id: m.id, label: m.name })}><Pic cmd="thumb" args={{ media: m.id, seconds: 0 }} version={m.path} /></button><span>{m.name}</span></div>)}</div></> : tab === "looks" ? <><div className="pad"><Btn disabled={!f} onClick={() => f && put({ modal: { kind: "look", clip: f.clip.id, name: f.clip.name } })}>Save look from selected clip…</Btn></div>{!looks.length && <Empty title="No saved looks">A look keeps a clip's effects and colour so you can use them again in any project.</Empty>}<div className="rows">{looks.map((l) => <div key={l.id}><span><b>{l.name}</b><small>{l.effects.length} {l.effects.length === 1 ? "effect" : "effects"} and colour{l.text ? ", with text style" : ""}</small></span><Btn disabled={!sel.length} onClick={() => act("look_apply", { id: l.id, clips: sel })}>Apply</Btn>{l.text && <Btn onClick={() => edit([{ operation: "add_text", start: now(), duration: Math.round(rate() * 4), text: l.text }], "Add saved title")}>Add title</Btn>}<Btn kind="quiet" onClick={() => put({ modal: { kind: "confirm", title: `Delete ${l.name}?`, text: "Clips that already use this look keep it.", yes: "Delete", run: () => call("look_delete", { id: l.id }).then((v) => put({ settings: { ...app().settings, looks: v } })) } })}>Delete</Btn></div>)}</div></> :
        <><div className="pad"><Btn onClick={async () => { const [p] = await pickFiles("Add font", [{ name: "Font", extensions: ["ttf", "otf", "ttc"] }]); if (p) call("font_add", { path: p }).then((r) => { toast(r.message, "good"); refreshLibrary(); }).catch(fail); }}><Plus size={13} />Add font file</Btn></div><div className="grid faces">{lib.fonts.map((n) => <button key={n} title={`${n}: ${f?.clip.source.type === "text" ? "use it for the selected text" : "select a text clip to use it"}`} onClick={() => (f?.clip.source.type === "text" ? edit([{ operation: "set_text", clip_id: f.clip.id, text: { font: n } }], "Change font") : toast("Select a text clip first"))}><b style={{ fontFamily: `"${n}"` }}>Aa</b><span>{n}</span></button>)}</div></>}</>;
}
/** Whether a click changes the selected clip or everything on screen for a while. */
function Target() { const to = useApp((s) => s.fxTo), none = useApp((s) => !s.sel.length); return <><div className="target"><span>Add to</span><Tabs pills tabs={[["clip", "Selected clip"], ["layer", "Whole picture"]]} value={to} onChange={(v) => put({ fxTo: v })} /></div>{to === "clip" && none && <p className="mute pad">No clip is selected. Click one in the timeline first, or choose Whole picture.</p>}</>; }
/** Where a click on a transition puts it. */
function Where() {
  const p = useProject()!, cut = useApp((s) => s.cut), sel = useApp((s) => s.sel), f = findClip(p, cut?.clip), j = joins(p);
  if (!cut || !f) return <p className="mute pad">{j.length ? "Click the block between two clips, then choose a transition." : sel.length ? "Added to the start of the selected clip." : "A transition goes where two clips touch."}</p>;
  const a = cut.edge === "in" ? j.find((x) => x.c.id === cut.clip)?.a : undefined;
  return <div className="target"><b title={cutName(cut, f.clip, a)}>{cutName(cut, f.clip, a)}</b><button className="link" onClick={() => put({ cut: null })}>Done</button></div>;
}
/** Ready-made filters, and Custom: the colours of a picture or clip of your own. */
let filters0: "ready" | "custom" = "ready";
function Filters({ items }: { items: EffectDef[] }) {
  const [t, set] = useState(filters0);
  return <><header className="ph"><h2>Filters</h2></header><Tabs tabs={[["ready", "Filters"], ["custom", "Custom"]]} value={t} onChange={(v) => { filters0 = v; set(v); }} />{t === "custom" ? <Custom top={<BigWheel />} /> : <Library key="filters" bare kind="effect" title="Filters" items={items} top={<Target />} />}</>;
}
/** The chosen tools panel, or always the same one when it has a section of its own. */
export const Panel = (o: { only?: Tab }) => <Suspense fallback={null}><Chosen {...o} /></Suspense>;
function Chosen({ only }: { only?: Tab }) {
  const chosen = useApp((s) => s.tab), tab = only ?? chosen, lib = useApp((s) => s.lib)!, fx = (filter: boolean) => lib.effects.filter((e) => (e.group === "filter") === filter && (lib.person_tools || !e.needs_matte));
  switch (tab) {
    case "media": return <MediaHome />; case "templates": return <Templates />;
    case "effects": return <Library kind="effect" title="Effects" items={fx(false)} top={<Target />} />;
    case "filters": return <Filters items={fx(true)} />;
    case "transitions": return <Library kind="transition" title="Transitions" items={lib.transitions} top={<Where />} />;
    case "text": return <TextPanel />; case "layers": return <Layers />; case "keyframes": return <KeyPanel />;
    case "elements": return <Elements />;
    case "audio": return <AudioPanel />; case "colour": return <ColourPanel />; case "motion": return <Motion />; case "ai": return <Mcp />; case "cameras": return <Cameras />; case "mixer": return <Mixer />;
  }
}
