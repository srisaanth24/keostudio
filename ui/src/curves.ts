import type { Easing } from "./types";

/** How a value travels from one keyframe to the next. The first eight are the ones most edits need. */
export type Curve = { id: string; name: string; ease: Easing; about: string };
const b = (id: string, name: string, x: [number, number, number, number], about: string): Curve => ({ id, name, ease: { bezier: x }, about });
const n = (id: Easing & string, name: string, about: string): Curve => ({ id, name, ease: id, about });
export const CURVES: Curve[] = [
  n("linear", "Linear", "The same speed all the way"), n("ease_in", "Ease in", "Starts slowly"), n("ease_out", "Ease out", "Ends slowly"), n("ease_in_out", "Ease in and out", "Slow at both ends"),
  b("snappy", "Snappy", [0.16, 1, 0.3, 1], "Arrives fast, then settles"), b("overshoot", "Back", [0.34, 1.56, 0.64, 1], "Goes a little too far and returns"), n("bounce", "Bounce", "Lands like a ball"), n("elastic", "Elastic", "Springs around the end"),
  b("smooth", "Smooth", [0.65, 0, 0.35, 1], "A soft glide"), b("glide", "Glide", [0.22, 1, 0.36, 1], "A long, gentle stop"), b("rocket", "Rocket", [0.7, 0, 0.84, 0], "Holds back, then shoots off"), b("brake", "Hard brake", [0, 0.55, 0.45, 1], "Fast first, then brakes"),
  b("whip", "Whip", [0.87, 0, 0.13, 1], "Still, a quick flick, still"), b("ramp", "Speed ramp", [0.9, 0.05, 0.1, 0.95], "All the speed is in the middle"), b("anticipate", "Wind up", [0.36, 0, 0.66, -0.56], "Pulls back before it goes"), b("wind_both", "Wind up and back", [0.68, -0.6, 0.32, 1.6], "Pulls back, then goes too far"),
  b("pop", "Pop", [0.18, 1.9, 0.4, 1], "A lively jump past the end"), b("float", "Float", [0.3, 0.2, 0.7, 0.8], "Almost even, with soft ends"), b("drift", "Slow middle", [0.1, 0.8, 0.9, 0.2], "Fast, slow, fast"), n("hold", "Hold", "Waits, then jumps"),
];
const round = (l: readonly number[]) => l.map((x) => Math.round(x * 100) / 100).join();
export const curveOf = (e: Easing | undefined): Curve | undefined => CURVES.find((c) => (typeof e === "object" ? typeof c.ease === "object" && round(c.ease.bezier) === round(e.bezier) : c.ease === (e ?? "linear")));

/** Ready-made movements. Times are shares of the clip; x and y are shares of the frame, the rest are added to or multiplied with what the clip has now. */
export type Move = { id: string; name: string; group: "In" | "Out" | "Camera" | "Loop"; keys: Partial<Record<"x" | "y" | "scale" | "rotation" | "opacity", [number, number, string?][]>>; seconds?: number; at?: "start" | "end" | "all" };
const IN = 0.7;
export const MOVES: Move[] = [
  { id: "fade_in", name: "Fade in", group: "In", at: "start", seconds: IN, keys: { opacity: [[0, 0, "ease_out"], [1, 1]] } },
  { id: "rise", name: "Rise in", group: "In", at: "start", seconds: IN, keys: { y: [[0, 0.18, "glide"], [1, 0]], opacity: [[0, 0, "ease_out"], [0.6, 1]] } },
  { id: "slide_left", name: "Slide from left", group: "In", at: "start", seconds: IN, keys: { x: [[0, -1.1, "snappy"], [1, 0]] } },
  { id: "slide_right", name: "Slide from right", group: "In", at: "start", seconds: IN, keys: { x: [[0, 1.1, "snappy"], [1, 0]] } },
  { id: "pop_in", name: "Pop in", group: "In", at: "start", seconds: 0.55, keys: { scale: [[0, 0.02, "overshoot"], [1, 1]] } },
  { id: "drop", name: "Drop and bounce", group: "In", at: "start", seconds: 1, keys: { y: [[0, -1.1, "bounce"], [1, 0]] } },
  { id: "spin_in", name: "Spin in", group: "In", at: "start", seconds: 0.8, keys: { rotation: [[0, -180, "glide"], [1, 0]], scale: [[0, 0.05, "glide"], [1, 1]] } },
  { id: "drop_tilt", name: "Drop and settle", group: "In", at: "start", seconds: 0.9, keys: { y: [[0, -1.1, "overshoot"], [1, 0]], rotation: [[0, -16, "overshoot"], [1, 0]] } },
  { id: "zoom_land", name: "Zoom and land", group: "In", at: "start", seconds: 0.6, keys: { scale: [[0, 2.4, "glide"], [1, 1]], opacity: [[0, 0, "ease_out"], [0.4, 1]] } },
  { id: "stretch_in", name: "Elastic in", group: "In", at: "start", seconds: 1.1, keys: { scale: [[0, 0.02, "elastic"], [1, 1]] } },
  { id: "fade_out", name: "Fade out", group: "Out", at: "end", seconds: IN, keys: { opacity: [[0, 1, "ease_in"], [1, 0]] } },
  { id: "sink", name: "Sink away", group: "Out", at: "end", seconds: IN, keys: { y: [[0, 0, "rocket"], [1, 0.25]], opacity: [[0.3, 1, "ease_in"], [1, 0]] } },
  { id: "shrink", name: "Shrink away", group: "Out", at: "end", seconds: 0.5, keys: { scale: [[0, 1, "anticipate"], [1, 0.02]] } },
  { id: "fly_up", name: "Fly up", group: "Out", at: "end", seconds: 0.6, keys: { y: [[0, 0, "rocket"], [1, -1.2]] } },
  { id: "slide_out", name: "Slide away", group: "Out", at: "end", seconds: 0.6, keys: { x: [[0, 0, "rocket"], [1, 1.2]] } },
  { id: "spin_out", name: "Spin away", group: "Out", at: "end", seconds: 0.7, keys: { rotation: [[0, 0, "rocket"], [1, 180]], scale: [[0, 1, "rocket"], [1, 0.02]] } },
  { id: "push_in", name: "Slow push in", group: "Camera", at: "all", keys: { scale: [[0, 1, "linear"], [1, 1.18]] } },
  { id: "pull_out", name: "Slow pull out", group: "Camera", at: "all", keys: { scale: [[0, 1.18, "linear"], [1, 1]] } },
  { id: "pan_left", name: "Pan left", group: "Camera", at: "all", keys: { scale: [[0, 1.16, "linear"], [1, 1.16]], x: [[0, 0.07, "smooth"], [1, -0.07]] } },
  { id: "pan_right", name: "Pan right", group: "Camera", at: "all", keys: { scale: [[0, 1.16, "linear"], [1, 1.16]], x: [[0, -0.07, "smooth"], [1, 0.07]] } },
  { id: "punch", name: "Punch zoom", group: "Camera", at: "start", seconds: 0.9, keys: { scale: [[0, 1, "whip"], [0.35, 1.28, "glide"], [1, 1]] } },
  { id: "tilt", name: "Slow tilt", group: "Camera", at: "all", keys: { rotation: [[0, -2.5, "smooth"], [1, 2.5]], scale: [[0, 1.12, "linear"], [1, 1.12]] } },
  { id: "pan_up", name: "Pan up", group: "Camera", at: "all", keys: { scale: [[0, 1.16, "linear"], [1, 1.16]], y: [[0, -0.07, "smooth"], [1, 0.07]] } },
  { id: "pan_down", name: "Pan down", group: "Camera", at: "all", keys: { scale: [[0, 1.16, "linear"], [1, 1.16]], y: [[0, 0.07, "smooth"], [1, -0.07]] } },
  { id: "recoil", name: "Recoil", group: "Camera", at: "start", seconds: 0.8, keys: { y: [[0, 0, "ease_out"], [0.1, 0.06, "elastic"], [1, 0]], scale: [[0, 1.12, "linear"], [0.1, 1.24, "elastic"], [1, 1.12]] } },
  { id: "steps_in", name: "Closer in steps", group: "Camera", at: "all", keys: { scale: [[0, 1, "hold"], [0.25, 1.12, "hold"], [0.5, 1.25, "hold"], [0.75, 1.4, "hold"], [1, 1.4]] } },
  { id: "float_loop", name: "Float", group: "Loop", at: "all", seconds: 3, keys: { y: [[0, 0, "ease_in_out"], [0.25, -0.02, "ease_in_out"], [0.75, 0.02, "ease_in_out"], [1, 0]] } },
  { id: "beat", name: "Heartbeat", group: "Loop", at: "all", seconds: 1, keys: { scale: [[0, 1, "ease_out"], [0.14, 1.09, "ease_in_out"], [0.3, 1, "ease_out"], [0.42, 1.05, "ease_in_out"], [0.6, 1]] } },
  { id: "swing", name: "Swing", group: "Loop", at: "all", seconds: 2, keys: { rotation: [[0, 0, "ease_out"], [0.25, 6, "ease_in_out"], [0.75, -6, "ease_in"], [1, 0]] } },
  { id: "breathe", name: "Breathe", group: "Loop", at: "all", seconds: 4, keys: { scale: [[0, 1, "ease_in_out"], [0.5, 1.06, "ease_in_out"], [1, 1]] } },
  { id: "hop", name: "Hop", group: "Loop", at: "all", seconds: 0.7, keys: { y: [[0, 0, "ease_out"], [0.3, -0.07, "ease_in"], [0.6, 0, "linear"], [1, 0]] } },
  { id: "wobble", name: "Wobble", group: "Loop", at: "all", seconds: 0.5, keys: { rotation: [[0, 0, "ease_out"], [0.25, 2.4, "ease_in_out"], [0.75, -2.4, "ease_in"], [1, 0]], x: [[0, 0, "ease_out"], [0.25, 0.006, "ease_in_out"], [0.75, -0.006, "ease_in"], [1, 0]] } },
  { id: "blink", name: "Blink", group: "Loop", at: "all", seconds: 0.8, keys: { opacity: [[0, 1, "hold"], [0.5, 0.15, "hold"], [1, 1]] } },
];
