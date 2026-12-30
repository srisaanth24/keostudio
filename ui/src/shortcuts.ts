import { mac } from "./api";
import { app, setting } from "./store";

/** Everything that has, or can be given, a key. What each one does is attached with `bind`, so this list can be used anywhere. */
export type Shortcut = { id: string; name: string; group: string; keys: string[] };
const G = (group: string, l: [string, string, ...string[]][]): Shortcut[] => l.map(([id, name, ...keys]) => ({ id, name, group, keys }));
export const SHORTCUTS: Shortcut[] = [
  ...G("Play and move", [["play", "Play or pause", "space"], ["back", "One frame back", "arrowleft"], ["forward", "One frame forward", "arrowright"], ["back_second", "One second back", "shift+arrowleft"], ["forward_second", "One second forward", "shift+arrowright"], ["prev_cut", "Previous cut", "arrowup"], ["next_cut", "Next cut", "arrowdown"], ["start", "Go to the start", "home", "mod+arrowleft"], ["end", "Go to the end", "end", "mod+arrowright"], ["page_back", "One screen back", "pageup"], ["page_forward", "One screen forward", "pagedown"], ["full", "Full preview", "f"]]),
  ...G("Cut and trim", [["split", "Split at the playhead", "s", "mod+b"], ["trim_start", "Trim the start to the playhead", "q"], ["trim_end", "Trim the end to the playhead", "w"], ["blade", "Blade tool", "b"], ["select", "Select tool", "v"], ["delete", "Delete", "backspace", "delete"], ["delete_gap", "Delete and close the gap", "shift+backspace", "shift+delete"], ["nudge_back", "Move the clip one frame back", ","], ["nudge_forward", "Move the clip one frame forward", "."], ["snap", "Snapping on or off", "n"]]),
  ...G("Copy and duplicate", [["duplicate", "Duplicate after the clip", "mod+d"], ["overlay", "Duplicate above it, as an overlay", "mod+shift+d"], ["duplicate_ask", "Duplicate and ask where", "alt+d"], ["copy", "Copy", "mod+c"], ["cut", "Cut", "mod+x"], ["paste", "Paste at the playhead", "mod+v"], ["paste_look", "Paste the look", "mod+alt+v"], ["group", "Group", "mod+g"], ["ungroup", "Ungroup", "mod+shift+g"], ["link", "Link or unlink picture and sound", "mod+l"], ["raise", "Move to the track above", "alt+arrowup"], ["lower", "Move to the track below", "alt+arrowdown"], ["select_all", "Select everything", "mod+a"], ["select_after", "Select everything from the playhead on", "a"], ["select_before", "Select everything up to the playhead", "shift+a"]]),
  ...G("Text, size and place", [["add_text", "Add plain text", "t"], ["smaller", "Make the clip smaller", "["], ["bigger", "Make the clip bigger", "]"], ["fit_clip", "Fit the clip in the frame", "shift+f"], ["fill_clip", "Fill the frame with the clip", "alt+f"], ["usual_size", "Clip back to 100 %", "alt+0"], ["centre", "Put the clip in the middle", "alt+m"], ["turn_right", "Turn the clip 90° to the right", "alt+q"]]),
  ...G("Keyframes", [["key", "Add or remove a keyframe here", "k"], ["key_remove", "Remove the keyframes here", "shift+k"], ["key_clear", "Remove every keyframe of the clip", "alt+shift+k"], ["key_position", "Position keyframe", "alt+p"], ["key_scale", "Size keyframe", "alt+s"], ["key_rotation", "Rotation keyframe", "alt+r"], ["key_opacity", "Opacity keyframe", "alt+t"], ["key_volume", "Volume keyframe", "alt+v"], ["key_camera", "3D camera keyframe", "alt+c"], ["key_prev", "Previous keyframe", "j"], ["key_next", "Next keyframe", "l"], ["key_left", "Move the chosen keyframes back", "alt+arrowleft"], ["key_right", "Move the chosen keyframes forward", "alt+arrowright"], ["key_copy", "Copy keyframes", "alt+shift+c"], ["key_paste", "Paste keyframes", "alt+shift+v"], ["key_reverse", "Reverse the keyframes", "alt+shift+r"], ["key_auto", "Automatic keyframes on or off", "alt+k"], ["graph", "Graph editor", "g"]]),
  ...G("Sound, words and AI", [["detach", "Sound off the video", "mod+u"], ["separate", "Voice and background on two tracks", "mod+shift+u"], ["mute", "Mute or unmute the clip", "u"], ["record", "Record your voice", "r"], ["captions", "Auto captions", "shift+c"], ["transcript", "Transcript", "shift+t"], ["cutout", "Remove the background", "shift+b"], ["assistant", "Ask KEO: edit with AI", "mod+k"]]),
  ...G("Marks and view", [["marker", "Add a marker", "m"], ["range_start", "Start the range here", "i"], ["range_end", "End the range here", "o"], ["fit", "Fit the timeline", "shift+z"], ["zoom_in", "Zoom the timeline in", "+", "=", "mod+=", "mod++"], ["zoom_out", "Zoom the timeline out", "-", "mod+-"], ["left_panel", "Show or hide the left panel", "shift+1"], ["right_panel", "Show or hide the right panel", "shift+2"]]),
  ...G("Cameras", Array.from({ length: 9 }, (_, i) => [`camera_${i + 1}`, `Cut to camera ${i + 1}`, `alt+${i + 1}`] as [string, string, string])),
  ...G("Panels", [["panel_1", "First panel on the left", "1"], ["panel_2", "Second panel", "2"], ["panel_3", "Third panel", "3"], ["panel_4", "Fourth panel", "4"], ["panel_5", "Fifth panel", "5"], ["panel_6", "Sixth panel", "6"], ["panel_7", "Seventh panel", "7"], ["panel_8", "Eighth panel", "8"], ["panel_9", "Ninth panel", "9"], ["panel_10", "Tenth panel", "0"]]),
  ...G("Project and help", [["new", "New project", "mod+n"], ["open", "Open a project", "mod+o"], ["save", "Save", "mod+s"], ["save_as", "Save as", "mod+shift+s"], ["close", "Close the project", "mod+w"], ["import", "Import media", "mod+i"], ["export", "Export the video", "mod+e"], ["undo", "Undo", "mod+z"], ["redo", "Redo", "mod+shift+z", "mod+y"], ["ask", "Ask KEO", "mod+f"], ["keys", "Keyboard shortcuts", "?"], ["escape", "Step back or select nothing", "escape"]]),
];
const names: Record<string, string> = mac ? { mod: "⌘", shift: "⇧", alt: "⌥", ctrl: "⌃", space: "Space", arrowleft: "←", arrowright: "→", arrowup: "↑", arrowdown: "↓", backspace: "⌫", delete: "⌦", escape: "Esc", enter: "↩", home: "Home", end: "End", pageup: "Page Up", pagedown: "Page Down", tab: "Tab" } : { mod: "Ctrl", shift: "Shift", alt: "Alt", ctrl: "Win", space: "Space", arrowleft: "←", arrowright: "→", arrowup: "↑", arrowdown: "↓", backspace: "Backspace", delete: "Delete", escape: "Esc", enter: "Enter", home: "Home", end: "End", pageup: "Page Up", pagedown: "Page Down", tab: "Tab" };
const order = mac ? ["ctrl", "alt", "shift", "mod"] : ["mod", "ctrl", "alt", "shift"];
/** Splits "mod+shift++" into its parts, where the last part may itself be a plus. */
const parts = (c: string) => { const p = c.split("+"); return c.endsWith("+") ? [...p.slice(0, -2).filter(Boolean), "+"] : p; };
/** The way a key is written on the user's keyboard. */
export const pretty = (c: string) => { const p = parts(c), k = p.pop()!; return [...order.filter((m) => p.includes(m)), k].map((x) => names[x] ?? (x.length === 1 ? x.toUpperCase() : x[0].toUpperCase() + x.slice(1))).join(mac ? "" : "+"); };
const own = (): Record<string, string[]> => app().settings.keys ?? {};
export const keysOf = (id: string): string[] => own()[id] ?? SHORTCUTS.find((s) => s.id === id)?.keys ?? [];
export const hint = (id: string) => { const k = keysOf(id)[0]; return k ? pretty(k) : undefined; };
export const changed = (id: string) => !!own()[id];
/** The combination of a key press. Letters and digits are read from their place, because Option turns them into other characters on a Mac. */
export function comboOf(e: { key: string; code: string; shiftKey: boolean; altKey: boolean; metaKey: boolean; ctrlKey: boolean }): string | null {
  let k = e.key.toLowerCase();
  if (["shift", "alt", "meta", "control", "capslock", "dead", "process", "unidentified"].includes(k) && !(k === "dead" && e.altKey)) return null;
  const letter = /^Key([A-Z])$/.exec(e.code)?.[1], digit = /^Digit(\d)$/.exec(e.code)?.[1];
  if (e.altKey && letter) k = letter.toLowerCase(); else if (digit && (e.altKey || e.shiftKey) && (e.altKey || /^\W$|^\d$/.test(k)) && k !== "?" && k !== "+" && k !== "=") k = digit;
  if (k === " ") k = "space";
  // Signs already carry their Shift: "?" is "?", not Shift and "?".
  const sign = k.length === 1 && !/[a-z0-9]/.test(k) && k.toLowerCase() === k.toUpperCase() && !(e.altKey && letter), mod = mac ? e.metaKey : e.ctrlKey, ctrl = mac ? e.ctrlKey : e.metaKey;
  return [mod && "mod", ctrl && "ctrl", e.altKey && "alt", e.shiftKey && !sign && "shift", k].filter(Boolean).join("+");
}
let table: { of: unknown; map: Map<string, string> } = { of: null, map: new Map() };
export function find(combo: string): string | undefined {
  const o = app().settings.keys ?? null;
  if (table.of !== o || !table.map.size) { const map = new Map<string, string>(); for (const s of SHORTCUTS) for (const k of keysOf(s.id)) if (!map.has(k)) map.set(k, s.id); table = { of: o, map }; }
  return table.map.get(combo);
}
/** Gives a command a key. Whatever had it before loses it, so a key never means two things. */
export function assign(id: string, combo: string | null) {
  const o = { ...own() }, base = SHORTCUTS.find((s) => s.id === id)!.keys;
  if (combo) for (const s of SHORTCUTS) if (s.id !== id && keysOf(s.id).includes(combo)) o[s.id] = keysOf(s.id).filter((k) => k !== combo);
  o[id] = combo ? [combo] : [];
  if (JSON.stringify(o[id]) === JSON.stringify(base)) delete o[id];
  return setting("keys", o);
}
/** Back to the keys it came with, taking them from whatever has them now. */
export function original(id?: string) {
  if (!id) return setting("keys", {});
  const o = { ...own() }, base = SHORTCUTS.find((s) => s.id === id)!.keys; delete o[id];
  for (const s of SHORTCUTS) if (s.id !== id && o[s.id]?.some((k) => base.includes(k))) o[s.id] = o[s.id].filter((k) => !base.includes(k));
  return setting("keys", o);
}
export const FIXED = new Set(["escape"]);
/** Keys the system or the app keeps for itself. */
export const RESERVED = new Set(["escape", "enter", "tab", "mod+q", "mod+h", "mod+m", "mod+tab", "alt+f4"]);
const runs = new Map<string, () => void>();
export const bind = (o: Record<string, () => unknown>) => { for (const [k, f] of Object.entries(o)) runs.set(k, f); };
export const runShortcut = (id: string) => runs.get(id)?.();
export const bound = (id: string) => runs.has(id);
