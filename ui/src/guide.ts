import { layoutMenu } from "./actions";
import { mac } from "./api";
import { BOOK, TOPICS, type Topic } from "./book";
import { app } from "./hooks";
import { hint, SHORTCUTS } from "./shortcuts";
import { TABS } from "./tabs";
import { BAR, TOOLS } from "./timeline/tools";
export type { Topic };

const same: Record<string, string> = { insta: "instagram", reel: "reels", subtitles: "caption", subtitle: "caption", captions: "caption", song: "music", photo: "picture", image: "picture", clips: "clip", videos: "video", colours: "colour", color: "colour", colors: "colour", customize: "customise", stabilize: "stabilise", pip: "overlay", overlays: "overlay", cutting: "split", cut: "split", trimming: "trim", moving: "movement", save: "export", render: "export", hang: "slow",  louder: "volume", quieter: "volume", lag: "slow", bg: "background", vocals: "voice", vocal: "voice", detach: "separation", isolate: "separation", separate: "separation", isolation: "separation", keys: "shortcut", hotkey: "shortcut", "3-d": "3d", script: "transcript" };
/** Common words in Tamil and Hindi, in their own letters and in English letters. Endings may follow them, as in வெட்டுவது. */
const tongue: [string, string][] = Object.entries({
  vettu: "split", vetta: "split", kural: "voice", satham: "sound", saththam: "sound", paattu: "music", pattu: "music", isai: "music", pinnani: "background", niram: "colour", vegam: "speed", mozhi: "language", ezhuthu: "text", padam: "picture", neekku: "remove", neekka: "remove", edukka: "remove", tamizh: "tamil", vasanam: "caption", medhuva: "slow", vegama: "fast", asaivu: "animation",
  "வெட்டு": "split", "வெட்ட": "split", "குரல்": "voice", "சத்தம்": "sound", "ஒலி": "sound", "பாட்டு": "music", "இசை": "music", "பின்னணி": "background", "நிறம்": "colour", "வேகம்": "speed", "மொழி": "language", "எழுத்து": "text", "படம்": "picture", "நீக்கு": "remove", "நீக்க": "remove", "தமிழ்": "tamil", "வசனம்": "caption", "மெதுவாக": "slow",
  kaato: "split", kaatna: "split", katna: "split", kaatein: "split", awaaz: "voice", aawaz: "voice", awaz: "voice", gaana: "music", gana: "music", sangeet: "music", rang: "colour", raftaar: "speed", kam: "lower", dheere: "slow", tez: "fast", bhasha: "language", likhna: "text", tasveer: "picture", hatao: "remove", hatana: "remove", hataye: "remove", alag: "separation",
  "काटो": "split", "काटना": "split", "काटें": "split", "आवाज़": "voice", "आवाज": "voice", "गाना": "music", "संगीत": "music", "रंग": "colour", "गति": "speed", "धीमा": "slow", "भाषा": "language", "टेक्स्ट": "text", "तस्वीर": "picture", "हटाना": "remove", "हटाओ": "remove", "हटाएं": "remove", "अलग": "separation", "बैकग्राउंड": "background", "हिंदी": "hindi", "कैप्शन": "caption", "पृष्ठभूमि": "background", "काट": "split", "हटा": "remove", "जोड़": "import", "வீடியோ": "video", "ஆடியோ": "audio", "கேப்ஷன்": "caption", "அனிமேஷன்": "animation", "वीडियो": "video", "ऑडियो": "audio", kaat: "split" } as Record<string, string>).sort((a, b) => b[0].length - a[0].length);
const foreign = (x: string) => tongue.find(([k]) => x === k || (x.startsWith(k) && k.length >= (/^[a-z]/.test(k) ? 4 : 3)))?.[1];
const SKIP = new Set("a an no not the makes does adds gives thing i to in on of my me is it its how do does can what where want need with and for add make use using this that get put be you your please tell show find there here which way epdi eppadi enga engu irukku iruku panna pannanum panrathu pandrathu seiya seivathu oru la le ah enna எப்படி எங்கே எங்கு செய்வது இருக்கிறது ஒரு என்ன kaise kahan kaha hai karna karu karun karein kare ko ka ki ke se mein me mera kya कैसे कहाँ कहां है करना करें करूं को का की के से में मेरा क्या".split(" "));
const bits = (s: string) => s.toLowerCase().normalize("NFC").replace(/[^a-z0-9:\u0080-\uffff\- ]+/g, " ").split(/\s+/).filter((w) => w && !SKIP.has(w));
/** One letter wrong, missing or too many. */
const typo = (a: string, b: string) => { if (a.length < 5 || Math.abs(a.length - b.length) > 1) return false; let i = 0; while (i < a.length && a[i] === b[i]) i++; const [x, y] = [a.slice(i), b.slice(i)]; return x.slice(1) === y.slice(1) || x.slice(1) === y || x === y.slice(1) || (x[0] === y[1] && x[1] === y[0] && x.slice(2) === y.slice(2)); };
const near = (a: string, b: string) => (a === b ? 1 : a + "s" === b || b + "s" === a ? 0.95 : a.length > 2 && b.startsWith(a) ? 0.8 : b.length > 3 && a.startsWith(b) ? 0.7 : typo(a, b) ? 0.6 : 0);
const best = (x: string, l: string[]) => Math.max(0, ...l.map((y) => near(x, y)));
/** The words of a question, each with the others that mean the same. */
const SILENT = /\b(no|missing|lost( the)?|(can ?no?t|can'?t|don'?t|not) hear(ing)?( any(thing)?)?)\s*(sound|audio|voice)?\b(?! clip)|\b(sound|audio|voice) (is )?(not|isn'?t|doesn'?t|gone|missing)\b/i;
/** "No" says nothing by itself, but "no sound" is a question about silence. */
const quiet = (q: string) => (SILENT.test(q) && /sound|audio|voice|hear/i.test(q) ? q + " silent muted" : q);
const meant = (q: string) => bits(q).map((x) => [...new Set([x, foreign(x), same[x], same[foreign(x) ?? ""]].filter((y): y is string => !!y))]);
/** Finds answers by the words in a question. It runs here and sends nothing anywhere. */
/** How telling each word is: one that is in few topics says more than one that is in many. */
let rare: Map<string, number> | null = null;
const COMMON = new Set(["video", "clip", "clips", "videos", "app", "remove", "change", "move"]);
const weight = (l: string[]) => { if (COMMON.has(l[0])) return 0.45; if (!rare) { rare = new Map(); for (const t of TOPICS) for (const x of new Set([...bits(t.name), ...bits(t.words)])) rare.set(x, (rare.get(x) ?? 0) + 1); } const n = Math.min(...l.map((x) => rare!.get(x) ?? (rare!.size ? 3 : 1))); return 0.55 + 1.1 / Math.sqrt(n); };
export function answer(q: string): Topic[] {
  const w = meant(quiet(q)); if (!w.length) return [];
  const exact = TOPICS.find((t) => t.name.toLowerCase() === q.trim().toLowerCase()), any = (l: string[], y: string[]) => Math.max(...l.map((x, i) => best(x, y) * (i ? 0.9 : 1))), panel = /\bpanel\b|\btab\b/i.test(q), h = w.map(weight);
  const score = (t: Topic) => {
    const n = bits(t.name), k = bits(t.words), r = bits(t.what + " " + (t.steps ?? []).join(" ")); let s = 0, met = 0, named = 0;
    w.forEach((x, i) => { const a = any(x, n), v = Math.max(a * 3.2, any(x, k) * 2.4, any(x, r) * 0.8); if (v >= 1.4) met++; if (a > 0.6) named++; s += v * h[i]; });
    // An answer that covers the whole question, and a name that is about nothing else, come first.
    return s * (0.55 + 0.45 * (met / w.length)) * (1 + 0.25 * (named / Math.max(1, n.length))) * (/ panel$/.test(t.name) && !panel ? 0.72 : 1);
  };
  const l = TOPICS.map((t) => ({ t, s: t === exact ? 1e3 : score(t) })).sort((a, b) => b.s - a.s); return l.filter((x) => x.s >= 1.3 && (x.s > l[0].s * 0.45 || l[0].t === exact)).slice(0, 5).map((x) => x.t);
}
export const topic = (name: string) => TOPICS.find((t) => t.name === name);
/** What people usually want to know after an answer: what it names itself, then its neighbours in the guide book. */
export function related(t: Topic): Topic[] {
  const own = (t.next ?? []).map(topic).filter((x): x is Topic => !!x), c = BOOK.find((c) => c.topics.includes(t)), i = c?.topics.indexOf(t) ?? 0, near = own.length < 3 ? [...(c?.topics ?? [])].filter((x) => x !== t && !/ panel$/.test(x.name)).sort((a, b) => Math.abs(c!.topics.indexOf(a) - i) - Math.abs(c!.topics.indexOf(b) - i)) : [];
  return [...new Set([...own, ...near])].slice(0, 4);
}
/** The same sentence in plain English words: Tamil and Hindi words are turned, and politeness goes. */
export const plainly = (q: string) => q.toLowerCase().normalize("NFC").replace(/["“”'’!,;?]|\.(?!\d)/g, " ").split(/\s+/).map((x) => (/^[\d.:%x]+$/.test(x) ? x : foreign(x) ?? x)).filter((x) => x && !FILL.has(x)).join(" ");
const FILL = new Set("please kindly now just the a an my me for keo hey can you could pannu pannunga panna pannidu panniru podu seiyu konga konjam indha intha idha idhu this's karo kardo kar do karna dijiye is ko ka ki ye yeh isko zara பண்ணு பண்ணுங்க செய் இந்த இதை करो कर दो इस को".split(" "));
/** Puts the user's own keys into a text. A command without a key is named instead. */
export const say = (s: string) => s.replace(/ ?\(\{(\w+)\}\)/g, (_, id) => (hint(id) ? ` (${hint(id)})` : "")).replace(/\{(\w+)\}/g, (_, id) => hint(id) ?? `“${SHORTCUTS.find((x) => x.id === id)?.name ?? id}” in the shortcut list`);
/** Where on the screen a thing is, in words. */
export function where(t: Topic): string | null {
  const m = /data-help="(\w[\w-]*)(?::([\w-]+))?"/.exec(t.at ?? ""); if (!m) return null; const [, kind, id] = m;
  if (kind === "tab") return `On the left, under ${TABS.find((x) => x[0] === id)?.[1]}.`;
  if (kind === "tool") return `In the row of small buttons above the timeline: ${TOOLS.find((x) => x.id === id)?.name}.`;
  if (kind === "bar") return `Select a clip. The button ${BAR.find((x) => x.id === id)?.name} appears above the timeline.`;
  return ({ "add-layer": "The blue Layer button above the timeline.", sizer: "Above the player, when a clip is selected.", guide: "At the top.", safe: "Above the player, on the right.", export: "At the top right.", player: "Below the player, on the right.", monitor: "In the Media panel on the left.", customise: "At the top right." } as Record<string, string>)[kind] ?? null;
}
export type Found = { kind: "effect" | "transition" | "graphic" | "element" | "text" | "sound"; id: string; name: string; place: string };
/** Moods and kinds people ask for, beside the name of a sound. */
const MOODS: Record<string, string> = { music_cinematic: "movie film", music_piano: "sad slow calm love romantic", music_epic: "action trailer big", music_ambient: "calm relax relaxing soft peaceful quiet", music_upbeat: "happy travel fun vlog", music_lofi: "lofi chill study", music_synthwave: "synthwave car eighties", music_tension: "suspense scary thriller", music_trap: "trap bass hiphop hip-hop", music_corporate: "corporate business clean", music_house: "dance party house", music_waltz: "winter", music_dark: "dark scary horror", music_arcade: "game gaming arcade", music_retro: "retro vintage funk" };
const SOUNDS = new Set(["music", "sound", "sounds", "sfx", "tune", "audio", "background", "some"]);
/** Whether the words ask for something to hear. "A music icon" is still a picture. */
export const hears = (q: string) => bits(q).some((x) => ["music", "sound", "sfx", "tune"].includes(foreign(x) ?? same[x] ?? x) || x === "songs" || x === "sounds") && !/\b(icon|emoji|sticker|symbol|element|shape|text|title)s?\b/i.test(q);
/** Things in the library whose names are in the question, such as "glitch" or "name tag". */
export function inLibrary(q: string, strict = false): Found[] {
  const l = app().lib, ear = hears(q), w = meant(q).filter((x) => !(ear && x.some((y) => SOUNDS.has(y))) && !["effect", "effects", "filter", "filters", "transition", "transitions", "animation", "text", "clip", "video", "title", "layer"].includes(x[0])); if (!l || !w.length) return [];
  const all: Found[] = [...l.graphics.map((x) => ({ kind: "graphic" as const, id: x.id, name: x.name, place: "Elements" })), ...l.effects.map((x) => ({ kind: "effect" as const, id: x.id, name: x.name, place: x.group === "filter" ? "Filters" : "Effects" })), ...l.transitions.map((x) => ({ kind: "transition" as const, id: x.id, name: x.name, place: "Transitions" })), ...l.texts.map((x) => ({ kind: "text" as const, id: x.id, name: x.name, place: "Text" })), ...l.elements.map((x) => ({ kind: "element" as const, id: x.id, name: x.name, place: "Elements" })), ...l.sounds.map((x) => ({ kind: "sound" as const, id: x.id, name: x.name, place: "Audio" }))];
  const only = ear ? "Audio" : /transition/i.test(q) ? "Transitions" : /filter/i.test(q) ? "Filters" : /effect/i.test(q) ? "Effects" : null;
  return all.filter((x) => !only || x.place === only).map((x) => ({ x, s: w.reduce((n, y) => n + Math.max(...y.map((z) => { const v = best(z, [...bits(x.name), ...(x.kind === "sound" && MOODS[x.id] ? bits(MOODS[x.id]) : [])]); return v >= 0.7 ? v : 0; })), 0) * (x.kind === "sound" && !ear ? 0.85 : 1) })).filter((x) => (strict ? x.s >= w.length * 0.75 : x.s > 0)).sort((a, b) => b.s - a.s || a.x.name.length - b.x.name.length).slice(0, 4).map((x) => x.x);
}
/** The commands a question about keys is after. */
export function keysFor(q: string): { name: string; key?: string }[] {
  if (!/shortcut|hotkey|keyboard|\bkeys?\b/i.test(q)) return [];
  const w = meant(q).filter((x) => !["shortcut", "shortcuts", "keyboard", "hotkey", "key", "keys", "press"].includes(x[0])); if (!w.length) return [];
  return SHORTCUTS.map((s) => ({ s, n: w.reduce((n, x) => n + Math.max(...x.map((y) => best(y, bits(s.name)))), 0) })).filter((x) => x.n >= 0.55 * w.length).sort((a, b) => b.n - a.n).slice(0, 4).map(({ s }) => ({ name: s.name, key: hint(s.id) }));
}
/** Whether a message only points back at the last answer, such as "show me" or "where is it?". */
export const again = (q: string) => !bits(q).filter((x) => !["open", "ok", "yes", "seri", "haan", "do", "point"].includes(x)).length;
/** What is under the pointer, for "What is this?". */
export function about(el: HTMLElement | null): { el: HTMLElement; topic: Topic } | null {
  const b = el?.closest<HTMLElement>("[data-help],button,[role=slider],[role=switch],select,input,.clip,.flag,.playhead,.ruler"); if (!b || b.closest(".helper")) return null;
  const id = b.dataset.help ?? "", t = TOPICS.find((t) => t.at === `[data-help="${id}"]`); if (t) return { el: b, topic: t };
  const [kind, k] = id.split(":"), x = kind === "tool" ? TOOLS.find((t) => t.id === k) : kind === "bar" ? BAR.find((t) => t.id === k) : undefined, title = (b.getAttribute("title") || b.getAttribute("aria-label") || b.textContent || "").trim().slice(0, 160);
  if (b.matches(".clip")) return { el: b, topic: { name: "A clip", words: "", what: "Click to select it, drag it to move it, and drag its edges to trim it.", steps: ["Right-click it for everything it can do.", "White diamonds on it are keyframes. They can be dragged."] } };
  if (b.matches(".ruler")) return { el: b, topic: { name: "Time ruler", words: "", what: "Click or drag here to move the playhead." } };
  if (!title) return null; const [a, ...rest] = title.split("\n"), found = answer(a)[0];
  return { el: b, topic: { name: x?.name ?? a, words: "", what: (x?.label ? x.label({ sel: [], undo: null, redo: null, tool: "", s: app().settings, dock: false, tab: null }) : rest.join(" ")) || found?.what || "Click it to use it.", steps: found && found.name.toLowerCase().includes((x?.name ?? a).split(" ")[0].toLowerCase()) ? found.steps : undefined } };
}
export const STARTERS = ["Split here", "How do I make Tamil captions?", "Make it 50% smaller", "Background epdi remove panrathu?"];
export { layoutMenu, mac };
