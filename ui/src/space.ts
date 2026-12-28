import { at, type Clip, type Project } from "./types";

/** The same 3D view as crates/keo-render/src/space.rs, for drawing outlines in the player. */
type V = [number, number, number]; type M = [V, V, V];
const mul = (a: M, b: M) => a.map((r) => [0, 1, 2].map((j) => r[0] * b[0][j] + r[1] * b[1][j] + r[2] * b[2][j])) as M;
const turnOf = (x: number, y: number, z: number): M => { const R = Math.PI / 180, [sx, cx, sy, cy, sz, cz] = [Math.sin(x * R), Math.cos(x * R), Math.sin(y * R), Math.cos(y * R), Math.sin(z * R), Math.cos(z * R)]; return mul(mul([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]], [[1, 0, 0], [0, cx, -sx], [0, sx, cx]]), [[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]]); };
export const cameraDistance = (p: Project) => (Math.max(p.settings.width, p.settings.height) * 50) / 36;
const seqNow = (p: Project) => p.sequences.find((s) => s.id === p.active_sequence)!;
export function cameraAt(p: Project, f: number): Clip | undefined { for (const t of [...seqNow(p).tracks].reverse()) if (t.kind === "video" && !t.hidden) { const c = t.clips.find((c) => c.camera && c.enabled && f >= c.start && f < c.start + c.duration); if (c) return c; } }
export const isDeep = (c: Clip) => [c.transform.z, c.transform.rotation_x, c.transform.rotation_y].some((q) => q.value !== 0 || !!q.keyframes?.length);
/** Where the four corners of a layer are on the canvas, from its centre, or null when it is an ordinary flat layer. */
export function corners(p: Project, c: Clip, w: number, h: number, frame: number, over?: { x: number; y: number }): [number, number][] | null {
  const cam = c.three_d ? cameraAt(p, frame) : undefined; if (!cam && !isDeep(c)) return null;
  const far = cameraDistance(p), t = c.transform, l = frame - c.start, r = turnOf(at(t.rotation_x, l), at(t.rotation_y, l), at(t.rotation, l)), sx = at(t.scale, l) * at(t.scale_x, l), sy = at(t.scale, l) * at(t.scale_y, l), pos: V = [over?.x ?? at(t.x, l), over?.y ?? at(t.y, l), at(t.z, l)];
  let eye: V = [0, 0, -far], view = turnOf(0, 0, 0), lens = far;
  if (cam) { const q = cam.transform, f = frame - cam.start; view = turnOf(-at(q.rotation_x, f), at(q.rotation_y, f), at(q.rotation, f)); const back = Math.max(1, far - at(q.z, f)); eye = [at(q.x, f) - view[0][2] * back, at(q.y, f) - view[1][2] * back, -view[2][2] * back]; lens = (far * Math.min(400, Math.max(8, at(cam.camera!.lens, f)))) / 50; }
  const out: [number, number][] = [];
  for (const [i, j] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
    const a = ((i * w) / 2 - at(t.anchor_x, l)) * sx, b = ((j * h) / 2 - at(t.anchor_y, l)) * sy, d = [0, 1, 2].map((k) => pos[k] + r[k][0] * a + r[k][1] * b - eye[k]), s = [0, 1, 2].map((k) => view[0][k] * d[0] + view[1][k] * d[1] + view[2][k] * d[2]);
    if (s[2] < 1) return []; out.push([(s[0] / s[2]) * lens, (s[1] / s[2]) * lens]);
  }
  return out;
}
export const within = (q: [number, number][], x: number, y: number) => { let on = false; for (let i = 0, j = q.length - 1; i < q.length; j = i++) if (q[i][1] > y !== q[j][1] > y && x < ((q[j][0] - q[i][0]) * (y - q[i][1])) / (q[j][1] - q[i][1]) + q[i][0]) on = !on; return on; };
