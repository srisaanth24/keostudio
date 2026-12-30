import { Check, Video } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { create } from "zustand";
import { act, app, now, project, put, task, toast, useApp, usePlay, useProject } from "../hooks";
import { blob } from "../api";
import type { Clip, Project, Track } from "../types";
import { Btn, cx, Empty, Section } from "../ui";

/** Tracks that are over the picture on purpose, such as an overlay, are left alone when the camera changes. */
const useSkip = create<{ not: string[] }>(() => ({ not: [] }));
export type Angle = { n: number; track: Track; clip: Clip };
const film = (p: Project, c: Clip) => c.source.type === "sequence" || (c.source.type === "media" && p.media.find((m) => m.id === (c.source as any).media_id)?.kind === "video");
const tracks = (p: Project) => (p.sequences.find((s) => s.id === p.active_sequence)?.tracks ?? []).filter((t) => t.kind === "video" && !t.hidden && t.clips.some((c) => film(p, c)));
const free = (t: Track) => !t.locked && !useSkip.getState().not.includes(t.id);
/** The cameras that were recording at this moment. Camera 1 is on the lowest track. */
export const angles = (p: Project, f: number): Angle[] => tracks(p).flatMap((track, i) => { const clip = track.clips.find((c) => c.start <= f && c.start + c.duration > f); return clip && free(track) && film(p, clip) ? [{ n: i + 1, track, clip }] : []; });
const shown = (l: Angle[]) => [...l].reverse().find((a) => a.clip.enabled);
export async function cutTo(n: number) {
  const p = project(); if (!p) return; const f = Math.floor(now()), l = angles(p, f), a = l.find((x) => x.n === n);
  if (l.length < 2) return toast("Put the videos of two or more cameras above each other, then open Cameras.", "info", { label: "Cameras", run: () => put({ tab: "cameras", leftOpen: true }) });
  if (!a) return toast(`Camera ${n} was not recording here.`);
  await act("camera_switch", { clip: a.clip.id, frame: f, not: tracks(p).filter((t) => !free(t)).map((t) => t.id) });
}
/** What one camera saw. The next picture is asked for only when the last one is there, so slow computers show fewer of them. */
function Live({ a, wait }: { a: Angle; wait: number }) {
  const [src, setSrc] = useState(""), id = useRef(a.clip.id); id.current = a.clip.id;
  useEffect(() => {
    let on = true, last = "", url = "", timer = 0;
    const go = async () => {
      const key = id.current + ":" + Math.floor(now());
      if (key !== last && !document.hidden) try { const b = await blob("angle", { clip: id.current, frame: Math.floor(now()), size: 320 }); if (!on) return; last = key; const next = URL.createObjectURL(new Blob([b], { type: "image/jpeg" })); setSrc(next); if (url) { const old = url; setTimeout(() => URL.revokeObjectURL(old), 400); } url = next; } catch { last = key; }
      if (on) timer = window.setTimeout(go, usePlay.getState().playing ? wait : 120);
    };
    go(); return () => { on = false; clearTimeout(timer); if (url) URL.revokeObjectURL(url); };
  }, [a.track.id, wait]);
  return src ? <img src={src} alt="" draggable={false} /> : <span className="wait" />;
}
export function Cameras() {
  const p = useProject()!, sel = useApp((s) => s.sel), not = useSkip((s) => s.not), all = tracks(p), busy = !!useApp((s) => s.status?.tasks.some((t) => t.kind === "tool" && t.state === "running"));
  // Which clips are under the playhead changes far less often than the playhead does.
  const key = usePlay((s) => angles(p, Math.floor(s.frame)).map((a) => a.clip.id).join()), l = useMemo(() => angles(p, Math.floor(now())), [key, p, not]), live = shown(l);
  const chosen = sel.length > 1 ? sel : all.flatMap((t) => t.clips.filter((c) => film(p, c)).slice(0, 1)).map((c) => c.id), loud = l.filter((a) => !a.clip.audio.muted && a.clip.source.type === "media" && p.media.find((m) => m.id === (a.clip.source as any).media_id)?.has_audio);
  return <><header className="ph"><h2>Cameras</h2></header><div className="scrolly">
    {l.length < 2 ? <Empty title={all.length < 2 ? "Film with two or more cameras" : "One camera here"}>{all.length < 2 ? "Put the video of each camera on a track of its own, one above the other. Then line them up here and click who is seen." : "Move the playhead to a place where two or more cameras were recording."}</Empty>
      : <><div className={cx("angles", l.length > 4 && "many")}>{l.map((a) => <button key={a.track.id} type="button" className={cx(live === a && "on")} aria-pressed={live === a} title={`Cut to camera ${a.n} (${a.n < 10 ? "Alt+" + a.n : "click"})`} onClick={() => cutTo(a.n)}><Live a={a} wait={260 * l.length} /><b>{a.n}</b><span>{a.clip.name}</span>{live === a && <em>Seen</em>}</button>)}</div>
        <p className="mute pad">Press Play and click the camera to be seen, like a live show. Each click is a cut that you can undo or change later.</p></>}
    {all.length > 1 && <><Section title="Get ready"><div className="chips"><Btn kind={l.length > 1 && loud.length > 1 ? "main" : ""} disabled={busy || chosen.length < 2} title="Listens to all cameras, puts them in step and keeps one sound" onClick={() => task("cameras_line_up", { clips: chosen })}>Line up by sound</Btn><Btn disabled={!live || !loud.length} title="The sound of the camera that is seen now stays for the whole video" onClick={() => act("cameras_sound", { clip: live!.clip.id, not })}>Keep this camera's sound</Btn></div>
      {loud.length > 1 && <p className="mute">More than one camera has sound, so the sound changes with the picture. Line them up, or keep the sound of one.</p>}</Section>
      <Section title="Which tracks are cameras" open={all.length !== l.length}><div className="camlist">{all.map((t, i) => <button key={t.id} type="button" role="switch" aria-checked={!not.includes(t.id)} disabled={t.locked} title={t.locked ? "This track is locked" : undefined} onClick={() => useSkip.setState({ not: not.includes(t.id) ? not.filter((x) => x !== t.id) : [...not, t.id] })}><i>{!not.includes(t.id) && !t.locked && <Check size={11} />}</i><Video size={13} /><b>{i + 1}</b><span>{/^V\d+$/.test(t.name) ? t.clips.find((c) => film(p, c))?.name : t.name}</span></button>)}</div></Section></>}
  </div></>;
}
export const canCut = () => { const p = app().st?.project; return !!p && angles(p, Math.floor(now())).length > 1; };
