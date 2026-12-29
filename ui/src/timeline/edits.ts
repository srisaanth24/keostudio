import { together } from "../actions";
import { allClips, app, edit, findClip, project, put, toast } from "../hooks";
import { removeKeys } from "./Keys";

export const splitAt = (ids: string[], f: number) => { const p = project(); const v = ids.length ? together(ids, p) : allClips(p).map((c) => c.id); const under = v.map((i) => findClip(p, i)).filter((x) => x && f > x.clip.start && f < x.clip.start + x.clip.duration), c = under.filter((x) => !x!.track.locked); if (!c.length) return toast(under.length ? `Track ${under[0]!.track.name} is locked. Open its lock first.` : ids.length ? "Move the playhead over the selected clip to split it" : "Move the playhead over a clip to split it"); return edit(c.map((x) => ({ operation: "split_clip", clip_id: x!.clip.id, frame: f })), "Split"); };
/** Chosen keyframes are deleted first; the clip they belong to stays. */
export const removeSel = (ripple = false) => { const s = app().sel; if (app().keysel && !ripple) return removeKeys(); if (s.length) edit([{ operation: "remove_clips", clip_ids: s, ripple }], ripple ? "Ripple delete" : "Delete").then((r) => r && put({ sel: [] })); };
