import { addKey, applyMove, layoutMenu, motionPath, openGraph } from "./actions";
import { mac } from "./api";
import { app, openSettings, put } from "./hooks";
import { importFiles } from "./modules/media/services";
import { go } from "./modules/media/store";
import { openCaptions } from "./panels/Text";
import { openRecord } from "./Record";
import type { Tab } from "./store";
import { TABS } from "./tabs";
import { BAR, TOOLS } from "./timeline/tools";

/** What the helper knows: what a thing is, where it is, and how to use it. `at` is the button to point at. */
export type Topic = { name: string; words: string; what: string; steps?: string[]; at?: string; show?: () => void };
const tab = (t: Tab) => () => put({ tab: t, leftOpen: true, modal: null }), prop = (clipTab: string) => () => put({ right: "props", rightOpen: true, clipTab, modal: null }), rail = (t: string) => `[data-help="tab:${t}"]`, tool = (t: string) => `[data-help="tool:${t}"]`, bar = (t: string) => `[data-help="bar:${t}"]`;
const PANELS: Record<string, [string, string, string[]]> = {
  media: ["Your videos, pictures and sound.", "import footage file photo video clip browse folder library", ["Press Import, or drop files anywhere on the window.", "Click a file to watch it in the small media monitor.", "Drag it to the timeline, or press Add."]],
  audio: ["Music, sound effects, voice recording and sound tools.", "music song sound sfx effect noise voice mp3 beat ambience", ["Listen with the round button.", "Drag a sound to the timeline, or click it to add it at the playhead."]],
  text: ["Titles, automatic captions and the caption list.", "title words caption subtitle font typography lower third", ["Click a style to add it at the playhead.", "Change the words and font on the right."]],
  elements: ["Shapes, arrows, frames and other drawn things.", "sticker shape arrow circle line frame graphic", ["Click one to add it at the playhead, then drag it in the player."]],
  effects: ["Moving looks such as shakes, lights, glitches and weather.", "shake light glitch vhs zoom blur effect fx rain snow", ["Choose Selected clip or Whole picture at the top.", "Point at a picture to see it move, then click to add it."]],
  filters: ["Colour looks for the whole picture.", "filter look lut colour tone vintage film black white", ["Select a clip and click a filter.", "Set how strong it is on the right."]],
  transitions: ["What happens where two clips meet.", "transition cut between swipe fade dissolve", ["Click the small block between two clips.", "Click a transition. Right-click the block to use it on every cut."]],
  colour: ["Colour wheels, curves and light for the picture.", "grade wheel exposure contrast saturation white balance bright dark", ["Select a clip.", "Drag the wheel towards a colour, or use Adjust for light."]],
  layers: ["Everything at the playhead, front first, with masks and split screen.", "overlay layer mask split screen picture in picture pip order front back blend", ["Use the arrows to bring a layer forward or back.", "Place puts it in a part of the frame."]],
  motion: ["Ready animations, camera movement and tracking.", "animation animate track follow stabilise camera", ["Select a clip and click an animation.", "In plays at the start, Out at the end, Combo all the time."]],
  keyframes: ["Every keyframe in one place, with graphs, curves and moves.", "keyframe animate graph curve ease bezier move preset diamond", ["Press K to store a value at the playhead.", "Move the playhead, change the clip, and a second keyframe is made.", "Shape it with Curves, or use a ready one from Moves."]],
  templates: ["Finished styles that build an edit from your media, and Auto Edit.", "template auto edit reel style quick", ["Choose a style and fill it with your files."]],
  ai: ["Lets Claude or another AI app on this computer use KEO Studio.", "mcp claude ai connect assistant automation chatgpt", ["Turn on the switch.", "Copy the command and run it once in a terminal."]],
};
const TOPICS: Topic[] = [
  ...TABS.map(([id, name]): Topic => ({ name: `${name} panel`, words: PANELS[id][1], what: PANELS[id][0], steps: PANELS[id][2], at: rail(id), show: tab(id) })),
  { name: "Split a clip", words: "cut divide slice separate blade razor", what: "Cuts a clip in two at the playhead.", steps: ["Move the playhead to the place.", "Press S, or the scissors.", "Press Delete to remove a part."], at: tool("split") },
  { name: "Trim a clip", words: "shorten length cut start end edge", what: "Makes a clip shorter or longer.", steps: ["Drag its left or right edge.", "Q and W trim to the playhead."], at: tool("trim_start") },
  { name: "Duplicate a clip", words: "copy repeat overlay double above after", what: "Copies a clip. The copy can follow it, or lie over it.", steps: ["Select the clip.", "Press ⌘D to place the copy after it.", "Press ⇧⌘D to place it above, as an overlay."], at: tool("duplicate") },
  { name: "Overlay a video or picture", words: "overlay layer above pip picture in picture on top adjustment", what: "Shows one thing over another.", steps: ["Drag a file to a track above the main video.", "Drag its corners in the player to resize it.", "Use Up and Down above the timeline to change what is in front."], at: '[data-help="add-layer"]' },
  { name: "Adjustment layer", words: "adjustment layer effect all clips below colour everything", what: "Its effects and colour change everything below it.", steps: ["Press Layer above the timeline and choose Adjustment layer.", "Add effects or colour to it."], at: '[data-help="add-layer"]' },
  { name: "Markers", words: "marker flag label note beat name colour", what: "Named flags on the timeline.", steps: ["Press M at the playhead and type a name.", "Pick one of eight colours.", "Drag a flag to move it. Double-click to rename it."], at: tool("marker") },
  { name: "Add a keyframe", words: "keyframe animate diamond movement position over time", what: "Stores a value at one moment, so it can change over time.", steps: ["Select a clip and press K.", "Move the playhead and move the clip.", "Drag the diamonds on the clip to change the timing."], at: tool("key"), show: tab("keyframes") },
  { name: "Graph editor and curves", words: "graph curve ease speed bezier smooth bounce elastic", what: "Decides how a movement speeds up and slows down.", steps: ["Select a clip that has keyframes and press G.", "Click a keyframe and pick a curve, or drag the round handles.", "Save your own curve under Keyframes, Curves."], at: tool("graph"), show: () => app().dock || openGraph() },
  { name: "Pen: draw a movement", words: "pen path draw motion position line curve travel", what: "The clip follows a line you draw.", steps: ["Select a clip and choose the pen under Motion path.", "Draw in one stroke, or click points and double-click to finish.", "Drag the points in the player to change the line."], show: () => { put({ tab: "keyframes", leftOpen: true }); if (app().sel.length) motionPath("draw"); } },
  { name: "Ready-made movements", words: "preset move zoom push pan punch float swing", what: "Twenty movements made of ordinary keyframes.", steps: ["Select a clip.", "Open Keyframes, then Moves, and click one."], at: rail("keyframes"), show: tab("keyframes") },
  { name: "Zoom in slowly", words: "zoom ken burns push camera slow scale", what: "A slow push in over the whole clip.", steps: ["Select a clip.", "Show me adds it. Undo with ⌘Z."], at: rail("keyframes"), show: () => { tab("keyframes")(); if (app().sel.length) applyMove("push_in"); else void addKey(); } },
  { name: "Automatic captions", words: "caption subtitle auto speech transcribe words", what: "Writes captions from the speech, on this computer.", steps: ["Open Text, then Captions.", "Choose the spoken language and press the button.", "Correct any line under Edit lines."], show: () => openCaptions() },
  { name: "Translate captions", words: "translate language tamil hindi telugu malayalam kannada english regional subtitle", what: "Makes the captions again in another language, with the same timing.", steps: ["Make captions first.", "Open Text, then Translate, and choose a language.", "Use your AI provider, or ask Claude through KEO MCP."], show: () => openCaptions("translate") },
  { name: "Safe zones", words: "safe area zone tiktok reels shorts instagram buttons covered aspect", what: "Shows which parts apps cover with their buttons.", steps: ["Press Safe zones above the player.", "Pick the app. Keep faces and words inside the lines."], at: '[data-help="safe"]' },
  { name: "Export", words: "export save render video mp4 youtube instagram share finish download", what: "Makes the finished video file.", steps: ["Press Export at the top right.", "Pick where it is for, check the name, and press Export."], at: '[data-help="export"]', show: () => put({ modal: { kind: "export" } }) },
  { name: "Frame shape", words: "aspect ratio vertical 9:16 16:9 square size shape", what: "The shape of the video.", steps: ["Choose it below the player, for example 9:16 for phones."], at: '[data-help="player"] .shape' },
  { name: "Speed and slow motion", words: "speed slow motion fast ramp velocity reverse", what: "Plays a clip faster, slower or in waves.", steps: ["Select a video and press Speed above the timeline.", "Use a ramp for speed that changes inside the clip."], at: bar("speed"), show: prop("speed") },
  { name: "Remove a background", words: "background remove cutout green person", what: "Cuts out a person, on this computer.", steps: ["Select the clip.", "Press Cut out above the timeline."], at: bar("cutout") },
  { name: "Masks", words: "mask shape hide part circle heart", what: "Shows only a part of a clip.", steps: ["Select a clip and open Layers.", "Choose a shape and drag it in the player."], at: rail("layers"), show: tab("layers") },
  { name: "Crop", words: "crop cut edges frame resize", what: "Cuts away the edges of a picture or video.", steps: ["Select the clip and press Crop."], at: bar("crop") },
  { name: "Volume and fades", words: "volume loud quiet sound fade mute duck music", what: "How loud a clip is, and how it starts and ends.", steps: ["Select a clip with sound and press Volume.", "Ducking under Audio, Tools lowers music under speech."], at: bar("volume"), show: prop("audio") },
  { name: "Record voice or screen", words: "record microphone voice over screen", what: "Records you, or your screen, into the project.", steps: ["Press R for your voice.", "Screen recording is under Tools, Record."], at: tool("record"), show: () => openRecord("voice") },
  { name: "Media monitor", words: "monitor preview media source watch small player new in out", what: "The small player for files from Media. The big one always shows the timeline.", steps: ["Click a file in Media.", "Press In and Out to choose a part, then Add.", "The arrow on it decides where it is shown."], at: '[data-help="monitor"]', show: tab("media") },
  { name: "Customise the workspace", words: "customise customize layout move panel resize reorder buttons hide workspace arrange", what: "Changes the order, size and place of panels and buttons.", steps: ["Press Customise at the top right.", "Drag rows to reorder them, or switch them off.", "Save the result as your own layout."], at: '[data-help="customise"]', show: () => put({ custom: true, helper: false }) },
  { name: "Select one clip or many", words: "select single individual group linked multiple", what: "A click selects just that clip.", steps: ["Shift-click to select more, or drag a box around clips.", "Grouped and linked clips still move together. The button beside the magnet switches that off."], at: tool("linked") },
  { name: "Import files", words: "import add open footage bring files", what: "Brings files into the project without changing them.", steps: ["Press Import in Media, or drop files on the window."], at: rail("media"), show: () => { tab("media")(); importFiles(); } },
  { name: "Slow playback", words: "slow lag stutter performance smooth proxy hang fast", what: "Ways to make playback lighter.", steps: ["Choose Half or Quarter quality above the player.", "Make proxies in Media. Exports still use the originals.", "In Settings, set previews to move only when you point at them."], show: () => { tab("media")(); go("proxies"); } },
  { name: "Undo a mistake", words: "undo mistake back redo wrong", what: "Every edit can be undone.", steps: ["Press ⌘Z. ⇧⌘Z brings it back.", "Older saves are under the project name, Version history."], at: tool("undo") },
  { name: "Missing files", words: "missing offline relink lost moved", what: "A file was moved or renamed outside KEO Studio.", steps: ["Open Media storage and choose Relink."], show: () => { tab("media")(); go("storage"); } },
  { name: "Updates", words: "update new version upgrade latest github", what: "Gets the newest KEO Studio from GitHub. You choose when to download and install it.", at: '[title="Settings"]', show: () => openSettings("general") },
  { name: "Settings", words: "settings preferences colour theme keyboard api key provider", what: "Everything about the app. It has its own search box.", at: '[title="Settings"]', show: () => openSettings() },
  { name: "Keyboard shortcuts", words: "keyboard shortcut keys hotkey", what: "A list of every key.", show: () => put({ modal: { kind: "keys" } }) },
];
const same: Record<string, string> = { insta: "instagram", reel: "reels", subtitles: "caption", subtitle: "caption", captions: "caption", song: "music", photo: "picture", image: "picture", clips: "clip", videos: "video", colours: "colour", color: "colour", colors: "colour", customize: "customise", stabilize: "stabilise", delete: "delete", remove: "remove", pip: "overlay", overlays: "overlay", cutting: "split", cut: "split", trimming: "trim", animate: "animation", moving: "movement", save: "export", render: "export", hang: "slow", lag: "slow" };
const SKIP = new Set("a an the i to in on of my me is it how do does can what where want need with and for add make use using this that get put be you your".split(" "));
const bits = (s: string) => s.toLowerCase().replace(/[^a-z0-9:\u0080-\uffff ]+/g, " ").split(/\s+/).filter((w) => w && !SKIP.has(w));
/** Finds answers by the words in a question. It runs here and sends nothing anywhere. */
export function answer(q: string): Topic[] {
  const w = bits(q).flatMap((x) => (same[x] && same[x] !== x ? [x, same[x]] : [x])); if (!w.length) return [];
  const near = (a: string, b: string) => (a === b ? 1 : a.length > 2 && b.startsWith(a) ? 0.8 : b.length > 3 && a.startsWith(b) ? 0.7 : 0);
  const best = (x: string, l: string[]) => Math.max(0, ...l.map((y) => near(x, y)));
  const score = (t: Topic) => w.reduce((n, x) => n + best(x, bits(t.name)) * 3 + best(x, bits(t.words)) * 2 + best(x, bits(t.what + " " + (t.steps ?? []).join(" "))) * 0.7, 0);
  const l = TOPICS.map((t) => ({ t, s: score(t) })).sort((a, b) => b.s - a.s); return l.filter((x) => x.s >= 1.3 && x.s > l[0].s * 0.45).slice(0, 5).map((x) => x.t);
}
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
export const STARTERS = ["How do I put a video over another?", "How do I animate a clip?", "How do I translate captions?", "Where are the safe zones?", "How do I make it play smoother?"];
export { layoutMenu, mac };
