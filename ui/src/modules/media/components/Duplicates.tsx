import { useState } from "react";
import { edit, put, task, useApp, useProject } from "../../../store";
import { bytes, clock, type Media } from "../../../types";
import { Btn, cx, Empty } from "../../../ui";
import { many, openSource } from "../services";
import { moving, mset, useMedia } from "../store";
import type { Group } from "../types";
import { Thumb } from "./MediaItems";

const WORD: Record<Group["kind"], string> = { exact: "Exact copies", image: "Nearly the same picture", similar: "Looks the same", frames: "Shares some shots" };
function One({ g }: { g: Group }) {
  const p = useProject()!, [keep, setKeep] = useState(g.keep), l = g.media.map((x) => p.media.find((m) => m.id === x.id)).filter(Boolean) as Media[], drop = () => mset({ groups: useMedia.getState().groups!.filter((x) => x !== g) });
  if (l.length < 2) return null;
  const others = l.filter((m) => m.id !== keep).map((m) => m.id), used = g.media.filter((x) => x.used && x.id !== keep).length, best = l.find((m) => m.id === keep) ?? l[0];
  const merge = () => put({ modal: { kind: "confirm", title: `Keep only ${best.name}?`, text: `${many(others.length, "other entry", "other entries")} will be removed from this project${used ? ", and clips that use them will use the one you keep" : ""}. You can undo this. No file on your computer is deleted.`, yes: "Keep one", run: () => edit([{ operation: "merge_media", keep, others }], "Keep one copy").then((v) => v && drop()) } });
  return <section className="dup"><header><b>{WORD[g.kind]}</b><small>{g.kind === "exact" ? "Same contents" : g.kind === "frames" ? "Different files" : `${Math.round(g.score * 100)}% alike`}</small><button className="link" onClick={drop}>Ignore</button></header><div>{l.map((m) => <div key={m.id} className={cx("tile media", keep === m.id && "on")}><button className="hit" onClick={() => openSource(m.id)} aria-label={`Preview ${m.name}`}><Thumb m={m} />{moving(m) && <time>{clock(m.duration)}</time>}</button><span title={m.path}>{m.name}<small>{m.width ? `${m.width}×${m.height} · ` : ""}{bytes(m.size)}{g.media.find((x) => x.id === m.id)?.used ? " · used" : ""}</small></span>{g.kind !== "frames" && <label><input type="radio" checked={keep === m.id} onChange={() => setKeep(m.id)} />{keep === m.id ? "Keep" : "Keep this"}</label>}</div>)}</div>{g.kind !== "frames" && <Btn onClick={merge}>Keep one, remove {others.length}</Btn>}</section>;
}
export function Duplicates() {
  const g = useMedia((s) => s.groups), n = useMedia((s) => s.checked), job = useApp((s) => s.status?.tasks.some((t) => t.kind === "duplicates" && t.state === "running"));
  return <div className="mscroll"><p className="mute pad">Compares file contents for exact copies, and pictures and frames for ones that look alike. You decide what to remove.</p><div className="chips pad"><Btn kind={g ? "" : "main"} disabled={job} onClick={() => task("media_duplicates")}>{job ? "Looking…" : g ? "Look again" : "Find duplicates"}</Btn></div>{g && !g.length && <Empty title="No duplicates">{many(n)} compared.</Empty>}{g?.map((x) => <One key={x.media.map((m) => m.id).join()} g={x} />)}</div>;
}
