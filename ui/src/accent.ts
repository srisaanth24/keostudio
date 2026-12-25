/** The accent colour is only for buttons, options and what is selected. The workspace itself stays neutral grey, whatever is chosen here. */
export const ACCENTS: [string, string][] = [["Blue", "#2f7cf6"], ["Teal", "#12a594"], ["Green", "#30a46c"], ["Yellow", "#e5b51f"], ["Orange", "#f1740f"], ["Red", "#e5484d"], ["Pink", "#e0459b"], ["Purple", "#8e4ec6"], ["Grey", "#8b8d98"]];
type C = [number, number, number];
const rgb = (h: string): C => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as C;
const hex = (c: C) => "#" + c.map((v) => Math.round(Math.min(255, Math.max(0, v))).toString(16).padStart(2, "0")).join("");
const mix = (a: C, b: C, k: number): C => a.map((v, i) => v + (b[i] - v) * k) as C;
const light = (c: C) => { const [r, g, b] = c.map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
const contrast = (a: C, b: C) => { const [x, y] = [light(a), light(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
export function paint(v?: string) {
  const main = rgb(/^#[0-9a-f]{6}/i.test(v ?? "") ? v! : ACCENTS[0][1]), white: C = [255, 255, 255], panel: C = [31, 31, 31], dark: C = [20, 20, 20];
  // Text and thin icons in the accent need to stay readable on grey, so they are lightened as far as that takes.
  let link = main; for (let k = 0; contrast(link, panel) < 5.5 && k < 20; k++) link = mix(link, white, 0.1);
  const ink = contrast(main, white) >= 3 ? white : dark, o = { "--main": hex(main), "--main-hi": hex(mix(main, white, 0.14)), "--main2": hex(mix(main, panel, 0.7)), "--link": hex(link), "--wash": hex(main) + "2b", "--ink": hex(ink) };
  for (const [k, x] of Object.entries(o)) document.documentElement.style.setProperty(k, x);
}
