import { useEffect, useRef, type RefObject } from "react";

/** Pinching on a trackpad. Mac apps get their own gesture events for it, Windows sends it as a wheel turn with Ctrl held.
 *  The same function is told about ⌘, Ctrl or Alt with the wheel, so a mouse can do whatever a trackpad can. */
export function usePinch(el: RefObject<HTMLElement | null>, zoom: (by: number, x: number, y: number, done: boolean) => void, wheel?: (e: WheelEvent) => void) {
  // Kept outside the effect: the page is drawn again many times during one pinch.
  const keep = useRef({ last: 1, still: 0 });
  useEffect(() => {
    const t = el.current, q = keep.current; if (!t) return;
    const turn = (e: WheelEvent) => {
      if (!(e.ctrlKey || e.metaKey || e.altKey)) return wheel?.(e);
      e.preventDefault(); const d = (Math.abs(e.deltaY) > Math.abs(e.deltaX) ? e.deltaY : e.deltaX) * (e.deltaMode === 1 ? 30 : 1);
      // A pinch arrives in small steps, a notched wheel in big ones. Neither may jump.
      zoom(Math.exp(-Math.max(-60, Math.min(60, d)) * (Math.abs(d) < 40 && e.ctrlKey && !e.metaKey ? 0.012 : 0.004)), e.clientX, e.clientY, false);
      clearTimeout(q.still); q.still = window.setTimeout(() => zoom(1, e.clientX, e.clientY, true), 260);
    };
    const start = (e: any) => { e.preventDefault(); q.last = 1; }, change = (e: any) => { e.preventDefault(); if (e.scale > 0) { zoom(e.scale / q.last, e.clientX, e.clientY, false); q.last = e.scale; } }, end = (e: any) => { e.preventDefault(); zoom(1, e.clientX, e.clientY, true); };
    t.addEventListener("wheel", turn, { passive: false }); t.addEventListener("gesturestart", start); t.addEventListener("gesturechange", change); t.addEventListener("gestureend", end);
    return () => { t.removeEventListener("wheel", turn); t.removeEventListener("gesturestart", start); t.removeEventListener("gesturechange", change); t.removeEventListener("gestureend", end); };
  });
}
/** Keeps scrolling while something is held at the edge of an area, faster the further out it is. `again` runs after every step. */
export function edgeScroll(s: HTMLElement, inset: { left?: number; top?: number }, again: (x: number, y: number) => void, up = false) {
  let x = 0, y = 0, id = 0, on = false;
  const push = (v: number, a: number, b: number) => (v > b - 36 ? Math.min(1, (v - b + 36) / 90) : v < a + 24 ? -Math.min(1, (a + 24 - v) / 90) : 0);
  const step = () => { const b = s.getBoundingClientRect(), dx = push(x, b.left + (inset.left ?? 0), b.right), dy = up ? push(y, b.top + (inset.top ?? 0) - 12, b.bottom + 18) : 0, l = s.scrollLeft, t = s.scrollTop; if (dx) s.scrollLeft += Math.sign(dx) * (3 + dx * dx * 46); if (dy) s.scrollTop += dy * 14; if (s.scrollLeft !== l || s.scrollTop !== t) again(x, y); if (on) id = requestAnimationFrame(step); };
  return { at(q: { clientX: number; clientY: number }) { x = q.clientX; y = q.clientY; if (!on) { on = true; id = requestAnimationFrame(step); } }, stop() { on = false; cancelAnimationFrame(id); } };
}
/** Browsers zoom the whole page on a pinch or Ctrl and wheel. In an editor that is never what is meant. */
/** A button that was clicked with the mouse lets go of the keyboard, so Space plays the video instead of pressing the button again. */
export function freeKeys() {
  addEventListener("click", (e) => { if (!e.detail) return; const b = (e.target as HTMLElement).closest?.<HTMLElement>("button,[role=slider]"); if (b && document.activeElement === b && !b.closest("[role=dialog]")) b.blur(); });
  addEventListener("change", (e) => { const t = e.target as HTMLElement; if (t.matches?.("select") && !t.closest("[role=dialog]")) t.blur(); });
}
export function calm() {
  addEventListener("wheel", (e) => { if (e.ctrlKey) e.preventDefault(); }, { passive: false });
  for (const k of ["gesturestart", "gesturechange"]) addEventListener(k, (e) => e.preventDefault(), { passive: false } as any);
}
