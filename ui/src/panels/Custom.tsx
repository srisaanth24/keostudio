import { useEffect, useState, type ReactNode } from "react";
import { call, MEDIA, pickFiles, pickSave } from "../api";
import { edit, fail, task, toast, useApp, useClip, useProject } from "../hooks";
import { Btn, cx, Pic, Row, Section, Slider, Tabs } from "../ui";

type From = { path: string } | { media: string } | { clip: string };
type Study = { name: string; about: string; colors: string[]; picture: string };
const START = { strength: 85, light: 70, color: 100, skin: 70 };
// Kept while the panel is closed, so a look can be tried on one clip after another.
let kept: { from: From | null; study: Study | null; how: typeof START } = { from: null, study: null, how: START };
const LOOKS = MEDIA[0].extensions.filter((e) => !["wav", "mp3", "m4a", "aac", "flac", "ogg", "opus", "aif", "aiff", "wma"].includes(e));

/** Custom colour: takes the light and colours of a picture or clip and gives them to the timeline. */
export function Custom({ top }: { top?: ReactNode }) {
  const p = useProject()!, f = useClip(), sel = useApp((s) => s.sel), [from, setFrom] = useState(kept.from), [study, setStudy] = useState(kept.study), [how, setHow] = useState(kept.how), [busy, setBusy] = useState(false), [all, setAll] = useState(false);
  useEffect(() => { kept = { from, study, how }; }, [from, study, how]);
  const learn = (r: From) => { setBusy(true); call<Study>("custom_study", { from: r }).then((s) => { setFrom(r); setStudy(s); }).catch(fail).finally(() => setBusy(false)); };
  const seen = p.media.filter((m) => m.kind !== "audio" && !m.offline), tracks = p.sequences.find((s) => s.id === p.active_sequence)!.tracks.filter((t) => t.kind === "video").flatMap((t) => t.clips);
  const own = from && "clip" in from ? from.clip : null, coloured = (c: { source: { type: string } }) => c.source.type === "media", chosen = tracks.filter((c) => sel.includes(c.id) && coloured(c) && c.id !== own), every = tracks.filter((c) => coloured(c) && c.id !== own), on = all || !chosen.length ? every : chosen;
  const made = on.filter((c) => c.grade.lut && !c.grade.lut.startsWith("builtin:")), one = made.length ? made[0] : null;
  const apply = () => from && task("custom_color", { from, clips: on === every ? null : on.map((c) => c.id), strength: how.strength / 100, how: { light: how.light / 100, color: how.color / 100, skin: how.skin / 100 } });
  const amount = (k: keyof typeof START, label: string, hint: string) => <Row label={label} hint={hint}><Slider label={label} value={how[k]} min={0} max={100} unit="%" home={START[k]} onChange={(v) => setHow((h) => ({ ...h, [k]: v }))} /></Row>;
  const pick = async () => { const [x] = await pickFiles("Choose a picture or video with the colours you want", [{ name: "Pictures and videos", extensions: LOOKS }]); if (x) learn({ path: x }); };
  const save = async () => { if (!one || !study) return; const x = await pickSave("Save this look", `${study.name}.cube`, [{ name: "Cube LUT", extensions: ["cube"] }]); if (x) call("lut_export", { clip: one.id, path: x }).then(() => toast("Look saved")).catch(fail); };
  return <div className="scrolly mimic">{top}
    {study ? <figure className="ref"><img src={study.picture} alt={`Colours come from ${study.name}`} /><figcaption><b>{study.name}</b><span className="mute">{study.about}</span></figcaption><div className="swatches" role="img" aria-label={`Main colours: ${study.colors.join(", ")}`}>{study.colors.map((c, i) => <i key={i} style={{ background: c }} title={c} />)}</div></figure>
      : <p className="mute pad">Choose a picture or a clip that has the colours you like. KEO studies its light and colours on this computer and gives them to your timeline.</p>}
    <div className="chips pad"><Btn kind={study ? "" : "main"} disabled={busy} onClick={pick}>{busy ? "Studying…" : study ? "Choose another" : "Choose a picture or video"}</Btn><Btn disabled={busy || !f || f.track.kind !== "video"} title="Uses the selected clip the way it looks now" onClick={() => f && learn({ clip: f.clip.id })}>Use the selected clip</Btn></div>
    {!!seen.length && <Section title="From this project" open={!study}><div className="grid refs">{seen.slice(0, 60).map((m) => <div key={m.id} className={cx("tile", from && "media" in from && from.media === m.id && "on")} title={m.name}><button className="hit" disabled={busy} aria-label={`Use the colours of ${m.name}`} onClick={() => learn({ media: m.id })}><Pic cmd="thumb" args={{ media: m.id }} version={m.path} /></button><span>{m.name}</span></div>)}</div></Section>}
    {study && <><Section title="How much">{amount("strength", "Match", "How far the clips move towards the picture")}{amount("light", "Brightness", "How much of its light and contrast to take")}{amount("color", "Colours", "How much of its colours to take")}{amount("skin", "Keep skin", "How much faces keep their own colour")}</Section>
      <Section title="Put it on"><Tabs pills tabs={[["sel", chosen.length > 1 ? `${chosen.length} selected clips` : "Selected clip"], ["all", "Whole timeline"]]} value={all || !chosen.length ? "all" : "sel"} onChange={(v) => { if (v === "sel" && !chosen.length) toast("Select a video or photo clip on the timeline first"); setAll(v === "all"); }} />
        <div className="chips"><Btn kind="main" disabled={!on.length} onClick={apply}>{made.length ? "Apply again" : "Apply these colours"}</Btn><Btn disabled={!made.length} onClick={() => edit(made.map((c) => ({ operation: "set_grade", clip_id: c.id, grade: { lut: null } })), "Remove custom colour")}>Remove</Btn><Btn kind="quiet" disabled={!one} onClick={save}>Save as .cube</Btn></div>
        {!every.length && <p className="mute">Add a video or photo to the timeline first.</p>}</Section></>}
  </div>;
}
