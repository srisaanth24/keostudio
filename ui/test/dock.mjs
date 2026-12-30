// Moves sections about at random and checks that none is lost, doubled, or drawn over another. Run: npm test
import assert from "node:assert";
import * as d from "../src/dock.ts";
let seed = 7; const rnd = (n) => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return seed % n; };
const names = ["left", "player", "right", "timeline", "graph", "tab:effects"], sides = ["left", "right", "top", "bottom"];
let tree = null; const base = { x: 66, y: 48, w: 1340, h: 780 }; for (const n of names) tree = d.insert(tree, n, "right", null, base, () => true);
for (let i = 0; i < 6000; i++) {
  const box = { x: 66, y: 48, w: 900 + rnd(1700), h: 560 + rnd(900) }, off = new Set(names.filter((n) => n !== "player" && !rnd(4))), seen = (p) => !off.has(p), a = names[rnd(6)];
  let b = names[rnd(6)]; if (b === a) b = null;
  const op = rnd(4); if (op === 0) { tree = d.insert(d.without(tree, a), a, sides[rnd(4)], b, box, seen); } else if (op === 1) tree = d.insert(tree, a, sides[rnd(4)], b, box, seen); else if (op === 2 && b) tree = d.swap(tree, a, b); else { const g = d.solve(tree, box, seen).grips; if (g.length) tree = d.pull(tree, g[rnd(g.length)], rnd(500) - 250, box, seen); }
  assert.deepEqual([...d.leaves(tree)].sort(), [...names].sort()); assert(d.sound(JSON.parse(JSON.stringify(tree))));
  const { at } = d.solve(tree, box, seen), l = Object.entries(at); assert.equal(l.length, names.length - off.size);
  let area = 0; for (const [n, r] of l) { area += r.w * r.h; assert(r.w >= 0 && r.h >= 0 && r.x >= box.x - 1 && r.y >= box.y - 1 && r.x + r.w <= box.x + box.w + 1 && r.y + r.h <= box.y + box.h + 1, `${n} leaves the window`); for (const [m, q] of l) if (m !== n) assert(r.x + r.w <= q.x || q.x + q.w <= r.x || r.y + r.h <= q.y || q.y + q.h <= r.y, `${n} covers ${m}`); }
  assert(area > box.w * box.h * 0.94, "the window is not filled");
}
// Coming back to the same window size gives the same places.
const big = d.solve(tree, base, () => true).at; d.solve(tree, { ...base, w: 700 }, () => true); assert.deepEqual(d.solve(tree, base, () => true).at, big);
assert.equal(d.aim(70, 400, base, {}, "left").side, "left"); assert(!d.sound({ dir: "row", s: 1, kids: [{ p: "a", s: 1 }, { p: "a", s: 1 }] }));
console.log("6000 moves, nothing lost");
