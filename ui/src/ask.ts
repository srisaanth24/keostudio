import { cutTo } from "./panels/Cameras";
import { act, allClips, app, edit, findClip, length, mediaOf, now, place, project, put, rate, seek, seqOf, task } from "./hooks";
import { applyMove, backdrop, background, resizeTo, selectSide, setAspect, turn } from "./actions";
import { hears, plainly, inLibrary, type Found } from "./guide";
import { importFiles } from "./modules/media/services";
import { openCaptions } from "./panels/Text";
import { touch } from "./Preview";
import { runShortcut } from "./shortcuts";
import { removeSel } from "./timeline/edits";
import { at as valueAt, type Clip, type Param } from "./types";

/** Something Ask KEO can do by itself. `undo` says whether one undo takes it back. */
export type Job = { name: string; undo: boolean; run: () => unknown; miss?: string };
type Need = "clip" | "sound" | "video" | "text" | "any" | "none";
/** The clip a command is about: the selected one, or what is at the playhead. The main picture counts before titles over it. */
function aim(need: Need): { c: Clip | null; miss?: string } {
  const p = project(); if (!p) return { c: null, miss: "Open a project first." };
  const ok = (c: Clip, kind: string) => need === "text" ? c.source.type === "text" : need === "sound" ? kind === "audio" || c.source.type === "sequence" || !!mediaOf(p, c)?.has_audio : need === "video" ? mediaOf(p, c)?.kind === "video" : need === "clip" ? kind === "video" && !c.camera : true;
  const chosen = app().sel.map((i) => findClip(p, i)).find((f) => f && ok(f.clip, f.track.kind)); if (chosen) return { c: chosen.clip };
  const f = now(), l = seqOf(p).tracks.filter((t) => !t.locked).flatMap((t) => t.clips.filter((c) => c.start <= f && c.start + c.duration > f && ok(c, t.kind)).map((c) => c)), c = l.find((c) => c.source.type === "media") ?? l[0];
  return c ? { c } : { c: null, miss: need === "text" ? "Select a title first." : need === "sound" ? "Select a clip with sound first." : need === "video" ? "Select a video first, or move the playhead onto one." : "Select a clip first, or move the playhead onto one." };
}
const pct = (s: string) => { const m = /(\d+(?:\.\d+)?)\s*(?:%|percent)/.exec(s); return m ? +m[1] / 100 : null; }, num = (s: string) => { const m = /(-?\d+(?:\.\d+)?)/.exec(s); return m ? +m[1] : null; };
/** "1:20", "80 seconds", "2 minutes 5 seconds" as seconds. */
export function spoken(s: string): number | null {
  const c = /(\d+):(\d{1,2})(?::(\d{1,2}))?/.exec(s); if (c) return c[3] ? +c[1] * 3600 + +c[2] * 60 + +c[3] : +c[1] * 60 + +c[2];
  const m = /(\d+(?:\.\d+)?)\s*(?:minutes?|mins?|m\b|nimisham)/.exec(s), x = /(\d+(?:\.\d+)?)\s*(?:seconds?|secs?|s\b|vinadi)/.exec(s); if (m || x) return (m ? +m[1] * 60 : 0) + (x ? +x[1] : 0);
  return null;
}
const SHAPE: [RegExp, string][] = [[/9\s*[:x]\s*16|vertical|upright|portrait|reel|shorts|tiktok/, "9:16"], [/16\s*[:x]\s*9|landscape|horizontal|widescreen|youtube/, "16:9"], [/1\s*[:x]\s*1\b|square/, "1:1"], [/4\s*[:x]\s*5/, "4:5"]];
type Rule = [RegExp, (s: string, raw: string) => Job | null];
const key = (id: string, name: string, undo = true): Rule[1] => () => ({ name, undo, run: () => runShortcut(id) });
/** A job for one clip: it is selected first, so what happens can be seen. */
const on = (need: Need, name: string | ((s: string, c: Clip) => string), run: (c: Clip, s: string) => unknown, undo = true): Rule[1] => (s) => { const { c, miss } = aim(need); if (!c) return { name: typeof name === "string" ? name : "That", undo, run: () => {}, miss }; return { name: typeof name === "string" ? name : name(s, c), undo, run: () => { if (!app().sel.includes(c.id)) put({ sel: [c.id] }); return run(c, s); } }; };
const setProp = (c: Clip, property: string, value: number, label: string) => { const p = (property.startsWith("audio.") ? c.audio : c.transform) as any, k = p[property.split(".")[1]], f = Math.max(0, Math.min(c.duration - 1, now() - c.start)); return edit([{ operation: "set_property", clip_id: c.id, property, value, frame: k?.keyframes?.length ? f : undefined }], label); };
const audio = (c: Clip, audio: object, label: string) => edit([{ operation: "set_audio", clip_id: c.id, audio }], label);
/** The value at the playhead, also when it is animated. */
const at = (c: Clip, v: Param) => valueAt(v, Math.max(0, Math.min(c.duration - 1, now() - c.start)));
const speed = (s: string): number | null => { const m = /(\d+(?:\.\d+)?)\s*(?:x\b|times)/.exec(s) ?? /x\s*(\d+(?:\.\d+)?)/.exec(s); if (m) return /slow/.test(s) && +m[1] > 1 ? 1 / +m[1] : +m[1]; const p = pct(s); if (p) return p; return /half/.test(s) ? 0.5 : /double|twice/.test(s) ? 2 : /normal|usual|original/.test(s) ? 1 : /slow/.test(s) ? 0.5 : /fast/.test(s) ? 2 : null; };
const RULES: Rule[] = [
  [/^undo\b|take (it|that) back/, key("undo", "Undo", false)], [/^redo\b/, key("redo", "Redo", false)],
  [/^(play|start playing|preview)\b(?!.*(back|reverse))/, key("play", "Play", false)], [/^(pause|stop)\b/, key("play", "Pause", false)],
  [/^(save)\b(?!.*(gif|sound|picture|frame|video|audio|as))/, key("save", "Save the project", false)],
  [/^(go|jump|move|playhead|seek)\b.*\b(start|begin)/, key("start", "Go to the start", false)], [/^(go|jump|move|playhead|seek)\b.*\bend\b/, key("end", "Go to the end", false)],
  [/^(go|jump|move|playhead|seek)\b.*\d/, (s) => { const t = spoken(s) ?? (/\bto \d+$/.test(s) ? num(s) : null); return t === null ? null : { name: `Go to ${Math.floor(t / 60)}:${String(Math.floor(t % 60)).padStart(2, "0")}`, undo: false, run: () => { touch(); seek(t * rate()); } }; }],
  [/\b(fit|whole|all)\b.*timeline|timeline.*\b(fit|whole)\b/, key("fit", "Fit the timeline", false)], [/zoom.*timeline.*in\b|zoom in.*timeline/, key("zoom_in", "Zoom the timeline in", false)], [/zoom.*timeline.*out|zoom out.*timeline/, key("zoom_out", "Zoom the timeline out", false)],
  [/full ?screen|full preview/, key("full", "Full preview", false)],
  [/^(import|bring in)\b|^add (a |some )?(new )?(video|file|footage|media|photo|picture)s?$/, () => ({ name: "Import files", undo: false, run: () => importFiles() })],
  [/^(export|save|make).*\bgif\b/, () => ({ name: "Open Export for a GIF", undo: false, run: () => put({ modal: { kind: "export", what: "gif" } }) })], [/^(export|save).*(only |just )?.*(sound|audio)\b/, () => ({ name: "Open Export for the sound", undo: false, run: () => put({ modal: { kind: "export", what: "sound" } }) })],
  [/^export\b(?!.*(gif|sound|audio|picture|frame))/, () => ({ name: "Open Export", undo: false, run: () => put({ modal: { kind: "export" } }) })],
  [/^(make|change|set|turn|switch).*(9\s*[:x]\s*16|16\s*[:x]\s*9|1\s*[:x]\s*1\b|4\s*[:x]\s*5|vertical|portrait|landscape|horizontal|widescreen|square)|^(9\s*[:x]\s*16|16\s*[:x]\s*9)$/, (s) => { const v = SHAPE.find(([r]) => r.test(s)); return v ? { name: `Make the project ${v[1]}`, undo: true, run: () => setAspect(v[1]) } : null; }],
  [/remove.*(silence|pause|gaps?)|cut.*(silence|pauses)/, on("sound", "Remove silence", () => put({ modal: { kind: "silence" } }), false)],
  [/(remove|cut out|delete).*background(?! (noise|sound|music|voice))|^cut ?out\b/, on("clip", "Remove the background", () => background("remove_background"))],
  [/blur.*(background|sides|bars)|background.*blur/, on("clip", (s) => (/bars|sides|behind the clip|copy/.test(s) ? "Blurred copy behind the clip" : "Blur the background"), (_, s) => (/bars|sides|behind the clip|copy/.test(s) ? backdrop("blur") : background("background_blur")))],
  [/(blur|hide|pixelate|censor).*face/, on("video", "Hide the face", (c) => task("hide_face", { clip: c.id, effect: "pixelate" }))],
  [/(smooth|fluid|butter).*(slow|slomo|slow ?mo)|(slow|slomo|slow ?mo).*smooth|optical flow|interpolat/, on("video", "Make the slow motion smooth", (c) => task("smooth_slow", { clip: c.id }))],
  [/^(cut|switch|change|go|show)\b.*\b(camera|cam|angle) ?(\d|one|two|three|four)\b/, (s) => { const m = /(camera|cam|angle) ?(\d|one|two|three|four)/.exec(s)![2], n = +m || ["one", "two", "three", "four"].indexOf(m) + 1; return { name: `Cut to camera ${n}`, undo: true, run: () => cutTo(n) }; }],
  [/multi ?cam|(switch|change|line up|sync).*(cameras|angles)|^cameras$/, () => ({ name: "Open Cameras", undo: false, run: () => put({ tab: "cameras", leftOpen: true }) })],
  [/^(open |show )?(the )?(sound |audio )?mixer$/, () => ({ name: "Open the mixer", undo: false, run: () => put({ tab: "mixer", leftOpen: true }) })],
  [/only.*(left|right).*(side|ear|channel|speaker)|sound.*(one|single) (side|ear)|one ear|to mono/, on("sound", (s) => (/one (side|ear)|single|mono/.test(s) ? "Sound on both sides" : `Use only the ${/left/.test(s) ? "left" : "right"} side`), (c, s) => audio(c, { channels: /one (side|ear)|single|mono/.test(s) ? "both" : /left/.test(s) ? "left" : "right" }, "Sides of the sound"))],
  [/steady|stabilise|stabilize|(remove|fix|stop|reduce).*(shake|shaky|shaking)/, on("video", "Steady the video", (c) => task("steady", { clip: c.id, strength: 0.5 }))],
  [/(clean|remove|reduce|less).*(noise|hiss|hum)|clean.*(voice|sound|audio)/, on("sound", "Clean up the voice", (c) => audio(c, { noise_reduction: 0.7, is_voice: true }, "Clean up voice"))],
  [/(split|separate).*(voice|music).*(and|from)|(voice|music).*(separate|separation)/, key("separate", "Put voice and background on two tracks")],
  [/(detach|separate|separation|take).*(sound|audio)|(sound|audio).*(separate|separation|off the video)/, on("video", "Put the sound on its own track", () => runShortcut("detach"))],
  [/^(split|slice|blade)\b/, key("split", "Split at the playhead")], [/^trim.*(start|begin)/, key("trim_start", "Trim the start to the playhead")], [/^trim.*end/, key("trim_end", "Trim the end to the playhead")],
  [/^(duplicate|copy this)\b/, on("any", "Duplicate the clip", () => runShortcut("duplicate"))], [/^(delete|remove)( (this|the|it))?( (clip|selected|selection|title|text))?$/, () => ({ name: "Delete the selected clip", undo: true, run: () => removeSel(), miss: app().sel.length ? undefined : "Select what should go first." })], [/^cut( here| it| this)?$/, key("split", "Split at the playhead")],
  [/^select (all|everything)$/, key("select_all", "Select everything", false)], [/^select.*(after|from here|forward|right)/, () => ({ name: "Select everything from the playhead on", undo: false, run: () => selectSide(true) })], [/^select.*(before|up to|backward|left)/, () => ({ name: "Select everything up to the playhead", undo: false, run: () => selectSide(false) })],
  [/^unmute\b/, on("sound", "Turn the sound on", (c) => audio(c, { muted: false }, "Unmute"))], [/^mute\b|^(turn|switch) off.*(sound|audio)|no sound (on|in) (this|the) clip/, on("sound", "Mute the clip", (c) => audio(c, { muted: true }, "Mute"))],
  [/fade.*(in and out|both)|fade in.*fade out/, on("sound", "Fade the sound in and out", (c, s) => { const f = Math.round((spoken(s) ?? 1) * rate()); return audio(c, { fade_in: f, fade_out: f }, "Fade in and out"); })],
  [/fade out.*(sound|music|audio)|(sound|music|audio).*fade out/, on("sound", "Fade the sound out", (c, s) => audio(c, { fade_out: Math.round((spoken(s) ?? 1.5) * rate()) }, "Fade out"))], [/fade in.*(sound|music|audio)|(sound|music|audio).*fade in/, on("sound", "Fade the sound in", (c, s) => audio(c, { fade_in: Math.round((spoken(s) ?? 1.5) * rate()) }, "Fade in"))],
  [/(volume|sound|music|louder|quieter|loud|quiet|softer)\b.*/, (s, r) => { if (!/(louder|quieter|softer|up\b|down\b|raise|lower|increase|decrease|reduce|%|percent|less|more)/.test(s) || /(match|equal|same)/.test(s)) return null; const p = pct(s), up = /louder|up\b|raise|increase|more/.test(s); return on("sound", p !== null ? `Set the volume to ${Math.round(p * 100)} %` : up ? "Make it louder" : "Make it quieter", (c) => setProp(c, "audio.volume_db", p !== null ? (p <= 0 ? -60 : Math.max(-60, Math.min(20, Math.round(200 * Math.log10(p)) / 10))) : Math.max(-60, Math.min(20, at(c, c.audio.volume_db) + (up ? 4 : -4))), "Volume"))(s, r); }],
  [/^(reverse|play (it |this )?backwards?)\b/, on("video", "Play it backwards", (c) => edit([{ operation: "set_clip", clip_id: c.id, options: { reverse: !c.reverse } }], "Reverse"))],
  [/\bspeed\b|slow ?motion|slow (it |this )?down|speed (it|this) up|\bfaster\b|\bslower\b|\d\s*x\b/, (s, r) => { const v = speed(s); return v === null ? null : on("video", `Speed ${Math.round(v * 100) / 100}×`, (c) => edit([{ operation: "set_speed", clip_id: c.id, speed: Math.max(0.05, Math.min(20, v)), ripple: true }], "Change speed"))(s, r); }],
  [/opacity|transparent|see[- ]through/, (s, r) => { const v = pct(s) ?? (/opacity/.test(s) && num(s) !== null ? Math.min(100, num(s)!) / 100 : /half/.test(s) ? 0.5 : null); return v === null ? null : on("clip", `Opacity ${Math.round(v * 100)} %`, (c) => setProp(c, "transform.opacity", Math.max(0, Math.min(1, v)), "Opacity"))(s, r); }],
  [/^(rotate|turn)\b(?!.*(off|on\b))/, (s, r) => { const v = (num(s) ?? 90) * (/left|anti|counter/.test(s) ? -1 : 1); return on("clip", `Turn ${Math.abs(v)}° ${v < 0 ? "left" : "right"}`, (c) => (Math.abs(v) === 90 ? turn(v as 90) : setProp(c, "transform.rotation", at(c, c.transform.rotation) + v, "Turn")))(s, r); }],
  [/^(flip|mirror)\b/, on("clip", (s) => (/vertical|upside/.test(s) ? "Flip upside down" : "Mirror it"), (c, s) => { const k = /vertical|upside/.test(s) ? "flip_v" : "flip_h"; return edit([{ operation: "set_clip", clip_id: c.id, options: { [k]: !c.transform[k] } }], "Flip"); })],
  [/^(fill)\b.*(frame|screen)?|(remove|no) black bars/, on("clip", "Fill the frame", () => resizeTo("fill"))], [/^fit\b.*(frame|screen|inside)?/, on("clip", "Fit in the frame", () => resizeTo("fit"))],
  [/^(centre|center)\b|(put|move|place).*(middle|centre|center)/, on("clip", "Put it in the middle", () => runShortcut("centre"))],
  [/^(make|resize|scale|zoom|shrink|enlarge|minimi[sz]e|size)\b.*(small|big|large|size|scale|%|percent|minimi|shrink|enlarge|clip|video|picture|it|this)/, (s, r) => { if (/file/.test(s)) return null; const p = pct(s), less = /small|shrink|minimi|less/.test(s), more = /big|large|enlarge|more/.test(s); if (p === null && !less && !more) return null; const f = (c: Clip) => (p === null ? at(c, c.transform.scale) * (less ? 0.7 : 1.35) : less ? at(c, c.transform.scale) * Math.max(0.05, 1 - p) : more ? at(c, c.transform.scale) * (1 + p) : p); return on("clip", p !== null && !less && !more ? `Size ${Math.round(p * 100)} %` : `Make it ${p !== null ? `${Math.round(p * 100)} % ` : ""}${less ? "smaller" : "bigger"}`, (c) => setProp(c, "transform.scale", Math.round(Math.max(0.02, Math.min(20, f(c))) * 1000) / 1000, "Size"))(s, r); }],
  [/zoom in slow|slow.*zoom|ken burns/, on("clip", "Zoom in slowly", () => applyMove("push_in"))],
  [/^(auto|fix|improve|correct).*(colou?rs?|light|look|picture)/, on("clip", "Balance the colours", () => task("auto_color", { clips: app().sel }))],
  [/translate.*caption|caption.*translate/, () => ({ name: "Open Translate", undo: false, run: () => openCaptions("translate") })],
  [/^(make|add|create|write|generate|auto)\b.*caption/, () => ({ name: "Open automatic captions", undo: false, run: () => openCaptions() })],
  [/^(freeze)\b/, on("video", "Freeze this moment", (c) => act("freeze", { clip: c.id, frame: now(), seconds: 2 }))],
  [/^(add|put|set|drop)( a)? marker/, key("marker", "Add a marker")], [/^(record)\b/, key("record", "Record your voice", false)],
];
/** Words for a title, in the letters they were written in. */
const words = (raw: string) => /^(?:please\s+)?(?:add|write|put|type|create|insert)\s+(?:a\s+|the\s+|some\s+)?(?:plain\s+)?(?:text|title|heading|words?)\s*(?:saying|that says|called|:|-)?\s*["“']?(.+?)["”']?\s*$/i.exec(raw)?.[1];
const ASKS = /^(how|where|what|which|why|who|when|can|could|does|do|is|are|should|tell|explain|show|epdi|eppadi|enga|enna|yen|kaise|kahan|kya|kyon|எப்படி|எங்கே|என்ன|कैसे|कहाँ|क्या)\b|\?\s*$|\b(epdi|eppadi|enga|kaise|kahan)\b|எப்படி|எங்கே|कैसे|कहाँ/i;
/** Whether a sentence asks something, rather than telling KEO Studio to do it. */
export const asks = (q: string) => ASKS.test(plainAsk(q));
const plainAsk = (q: string) => q.trim().replace(/^(?:(?:hey |ok )?keo[, ]+|please |kindly |(?:can|could|will|would) you (?:please )?|i want to |i want you to |i need to )+/i, "");
/** One word may be a search as well as an order, so these ask before they act. */
export const bare = (q: string) => plainAsk(q).split(/\s+/).length < 2 && !/^(undo|redo|play|pause|save)$/i.test(plainAsk(q));
/** Music goes under the whole video, from its start. Any other sound goes to the playhead. */
const hear = (id: string, name: string): Job => { const music = app().lib?.sounds.find((x) => x.id === id)?.category === "music"; return { name: music ? `Add music: ${name}` : `Add the sound ${name}`, undo: true, run: async () => {
  const end = length(project()), s = app().lib!.sounds.find((x) => x.id === id)!, r = await act("add_sound", { id, start: music ? 0 : now(), ...(music && end ? { duration: Math.min(end, Math.floor(s.seconds * rate())) } : {}) }); if (r?.created) put({ sel: r.created.slice(-1) }); } }; };
const USUAL = "music_lofi";
/** "Add music", "put some sad music", "add a whoosh sound". A song KEO Studio does not have opens the Audio panel. */
function sound(s: string, sure = true): Job | null {
  const m = /^(?:add|put|insert|use|give)\b\s*(.+)$/.exec(s); if (!m || !hears(m[1]) || /\b(fade|volume|beats?|markers?|sync|duck|caption|louder|quieter|effects? to|voice|left|right|sides?|mono|only|lower|higher|own track)\b/.test(m[1])) return null;
  const l = app().lib?.sounds ?? [], f = inLibrary(m[1], true)[0], x = f && l.find((y) => y.id === f.id); if (x) return hear(x.id, x.name);
  const open = { name: "Open Audio", undo: false, run: () => put({ tab: "audio", leftOpen: true }) };
  const rest = m[1].replace(/\b(music|songs?|tune|track|background|some|good|nice|free|any|to|in|under|for|on|from|library|this|whole|video|clip|timeline|project|here|it|of|and|with|more|another|put|add)\b/g, "").trim();
  return !rest && /\b(music|songs?|tune)\b/.test(m[1]) && l.some((y) => y.id === USUAL) ? hear(USUAL, l.find((y) => y.id === USUAL)!.name) : sure ? null : open;
}
const add = (f: Found): Job => f.kind === "sound" ? hear(f.id, f.name) : ({ name: `Add ${f.name}`, undo: true, run: () => { if (f.kind === "effect" && !app().sel.length) { const { c } = aim("clip"); if (c) put({ sel: [c.id] }); } return place({ kind: f.kind, id: f.id, label: f.name }); } });
/** Tamil and Hindi put the verb last: "background remove pannu", "idha split karo". */
const verbFirst = (s: string) => { const w = s.split(" "), v = /^(remove|split|add|blur|cut|delete|mute|unmute|make|save|export|import|duplicate|freeze|reverse|flip|rotate|select|play|undo)$/, i = w.findIndex((x) => v.test(x)); return i > 0 ? [w[i], ...w.slice(0, i), ...w.slice(i + 1)].join(" ") : s; };
/** What a sentence tells KEO Studio to do, if it knows how. */
export function job(raw: string): Job | null {
  if (!project()) return null;
  raw = plainAsk(raw); const t = words(raw); if (t && !/^(animation|effect|style|behind|follow)/i.test(t)) return { name: `Add the text “${t.slice(0, 40)}”`, undo: true, run: async () => { const had = app().lib?.texts.find((x) => x.id === "plain"), v = await edit([{ operation: "add_text", start: now(), duration: Math.max(1, Math.round(rate() * (app().settings.title_seconds ?? 4))), text: { ...(had?.text ?? {}), content: t } }], "Add text"); const id = v?.created?.at(-1); if (id) put({ sel: [id], right: "props", rightOpen: true, clipTab: "text" }); } };
  const s = plainly(raw), turned = verbFirst(s), ear = sound(s) ?? sound(turned) ?? (/^(music|sound)$/.test(s) && s !== raw.toLowerCase() ? sound("add " + s) : null); if (ear) return ear;
  for (const x of s === turned ? [s] : [s, turned]) for (const [r, f] of RULES) if (r.test(x)) { const j = f(x, raw); if (j) return j; }
  if (/^(?:make|turn|convert|change)\b.*\bblack\s*(?:and|&|n)?\s*white\b/i.test(raw)) { const l = inLibrary("black & white").filter((x) => x.kind === "effect" && /black.*white/i.test(x.name)); if (l.length) return add(l[0]); }
  // "Add glitch", "put a snow effect on it": a thing of the library, when the name fits.
  const shelf = sound(s, false); if (shelf) return shelf;
  const m = /^(?:add|put|apply|use|give)\b\s*(.+)$/.exec(s); if (m) { const l = inLibrary(m[1], true); if (l.length) return add(l[0]); }
  return null;
}
const ABOUT: [RegExp, string][] = [[/smaller|bigger|^Size|frame$/i, "Make a clip smaller or bigger"], [/^Split|^Trim/, "Split a clip"], [/^Go to|^Play$|^Pause/, "Move around in the timeline"], [/timeline/, "Zoom the timeline"], [/^Speed/, "Speed and slow motion"], [/backwards/, "Play a clip backwards"], [/louder|quieter|volume|Mute|Fade|sound on/i, "Volume and fades"], [/^Turn|Flip|Mirror/, "Rotate or flip a clip"], [/middle/, "Put a clip in the middle or at a side"], [/Opacity/, "Blend modes and opacity"], [/^Delete/, "Delete a clip and close the gap"], [/^Select/, "Select one clip or many"], [/^Add (music|the sound)|^Open Audio/, "Add music"], [/text “/, "Add plain text"], [/project \d/, "Frame shape"], [/Undo|Redo/, "Undo a mistake"], [/^Save/, "Save and open projects"], [/Clean/, "Clean up a voice"], [/colours/, "Change the colours of a clip"], [/^Remove the background/, "Remove a background"], [/Import/, "Import files"], [/Open Export$/, "Export the video"], [/copy behind/, "Behind a clip that does not fill the frame"], [/^Add /, "Add an effect"]];
/** The page of the guide book a job belongs to. */
export const aboutJob = (j: Job) => ABOUT.find(([r]) => r.test(j.name))?.[1];
/** What is worth doing next, judged by the open project and what is selected. */
export function ideas(): string[] {
  const p = project(); if (!p) return ["Make your first video", "Import files"];
  const l = allClips(p), f = app().sel.length === 1 ? findClip(p, app().sel[0]) : null, c = f?.clip, m = c ? mediaOf(p, c) : null, out: string[] = [];
  if (c?.source.type === "text") out.push("Outline around text", "Shadow, glow and highlight", "Text animation", "Make some words stand out");
  else if (c?.source.type === "shape") out.push("Shapes and objects", "Clip animations", "Point at something with an arrow");
  else if (f?.track.kind === "audio") out.push("Volume and fades", "Voice effects", "Lower the music while someone talks");
  else if (m?.kind === "video") out.push("Make a clip smaller or bigger", "Steady a shaky video", ...(m.has_audio ? ["Clean up a voice"] : []), "Speed and slow motion");
  else if (m) out.push("Zoom in slowly", "Behind a clip that does not fill the frame");
  if (!p.media.length && !l.length) return ["Import files", "Make your first video", "Record voice or screen", "Colour backgrounds"];
  if (!l.length) return ["Use only a part of a video", "Move around in the timeline", "Frame shape", "Media monitor"];
  const words = l.filter((x) => x.source.type === "text").length, speech = l.some((x) => mediaOf(p, x)?.has_audio), music = seqOf(p).tracks.some((t) => t.kind === "audio" && t.clips.length);
  if (p.media.some((x) => x.offline)) out.unshift("Missing files");
  if (l.length === 1) out.push("Split a clip"); if (!words) out.push(speech ? "Automatic captions" : "Add plain text"); if (!music) out.push("Add music"); if (l.length > 2) out.push("Add a transition"); if (length(p) > rate() * 20) out.push("Export the video");
  return [...new Set([...out, "Export the video", "Mouse and trackpad"])].slice(0, 5);
}
