#!/usr/bin/env python3
"""The hand-drawn examples of the right bar, written to ui/public/help as SVG. White pen, one blue accent, dark paper."""
import math, os, random
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../ui/public/help"); W, B, G = "#f1f1f1", "#4a8ef8", "#8d9099"
def p(d, c=W, w=5, fill="none", extra=""): return f'<path d="{d}" stroke="{c}" stroke-width="{w}" fill="{fill}" {extra}/>'
def box(x, y, w, h, c=W, r=12, fill="none", sw=5): return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" stroke="{c}" stroke-width="{sw}" fill="{fill}"/>'
def dot(x, y, r=6, c=W): return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{c}" stroke="none"/>'
def arrow(x1, y1, x2, y2, bend=0, c=W):
    mx, my = (x1 + x2) / 2, (y1 + y2) / 2 + bend; a = math.atan2(y2 - my, x2 - mx); q = [(x2 - 18 * math.cos(a + s), y2 - 18 * math.sin(a + s)) for s in (.55, -.55)]
    return p(f"M{x1} {y1}Q{mx} {my} {x2} {y2}", c) + p(f"M{q[0][0]:.0f} {q[0][1]:.0f}L{x2} {y2}L{q[1][0]:.0f} {q[1][1]:.0f}", c)
def wave(x, y, n, hs, step=13, c=W, w=6): return "".join(p(f"M{x + i * step} {y - h}V{y + h}", c, w) for i, h in enumerate(hs[:n]))
def spark(x, y, r=13, c=B): return p(f"M{x} {y - r}V{y + r}M{x - r} {y}H{x + r}M{x - r * .55:.0f} {y - r * .55:.0f}L{x + r * .55:.0f} {y + r * .55:.0f}M{x + r * .55:.0f} {y - r * .55:.0f}L{x - r * .55:.0f} {y + r * .55:.0f}", c, 3.5)
def cursor(x, y, s=1.0): return f'<g transform="translate({x} {y}) scale({s})">' + p("M0 0L4 44L15 34L25 55L35 50L25 30L40 28Z", "#26272b", 9, W) + p("M0 0L4 44L15 34L25 55L35 50L25 30L40 28Z", W, 2, W) + "</g>"
def scissors(x, y, s=1.0, c=B): return f'<g transform="translate({x} {y}) scale({s})">' + p("M-8 -46L10 18M8 -46L-10 18", c) + f'<circle cx="-17" cy="30" r="13" stroke="{c}" stroke-width="5" fill="none"/><circle cx="17" cy="30" r="13" stroke="{c}" stroke-width="5" fill="none"/></g>'
def bubble(x, y, w, h, c=W): return p(f"M{x + 16} {y}H{x + w - 16}Q{x + w} {y} {x + w} {y + 16}V{y + h - 16}Q{x + w} {y + h} {x + w - 16} {y + h}H{x + 52}L{x + 26} {y + h + 24}L{x + 28} {y + h}H{x + 16}Q{x} {y + h} {x} {y + h - 16}V{y + 16}Q{x} {y} {x + 16} {y}Z", c)
def note(x, y, c=W): return p(f"M{x} {y}V{y - 50}L{x + 34} {y - 60}V{y - 10}", c) + f'<ellipse cx="{x - 9}" cy="{y}" rx="11" ry="8" fill="{c}"/><ellipse cx="{x + 25}" cy="{y - 10}" rx="11" ry="8" fill="{c}"/>'
def lines(x, y, l, gap=26, c=W, w=6): return "".join(p(f"M{x} {y + i * gap}H{x + n}", c, w) for i, n in enumerate(l))
def diamond(x, y, r=13, c=B): return p(f"M{x} {y - r}L{x + r} {y}L{x} {y + r}L{x - r} {y}Z", W, 3, c)
def frame(x, y, w, h, c=W): return box(x, y, w, h, c, 8) + p(f"M{x + 8} {y + h - 12}L{x + w * .36:.0f} {y + h * .45:.0f}L{x + w * .58:.0f} {y + h * .75:.0f}L{x + w * .74:.0f} {y + h * .55:.0f}L{x + w - 8} {y + h - 12}", c, 4) + dot(x + w * .74, y + h * .26, h * .09, c)
V = [10, 24, 40, 28, 46, 30, 14, 34, 50, 30, 18, 8]
D = {}
D["select"] = box(96, 78, 448, 56, G) + box(96, 152, 178, 56, G) + box(290, 152, 150, 56, B, 12, "#4a8ef833", 6) + box(456, 152, 88, 56, G) + wave(116, 106, 32, [6, 12, 18, 10, 16, 8, 14, 20] * 4, 13, G, 4) + cursor(392, 176, 1.25) + spark(520, 52) + p("M180 40V230", W, 4) + p("M168 30H192L180 46Z", W, 4, W)
D["separate"] = wave(56, 140, 12, [18, 36, 52, 30, 58, 44, 24, 48, 60, 36, 28, 14], 13, G, 6) + arrow(222, 126, 300, 76, -14) + arrow(222, 154, 300, 206, 14) + bubble(330, 34, 74, 56, B) + wave(428, 66, 12, V, 14, B) + note(356, 226) + p("M428 206Q446 176 464 206T500 206T536 206T572 206T596 206", W, 6)
r = random.Random(4)
D["voice"] = p("M44 140" + "".join(f"L{44 + i * 7} {140 + r.choice((-1, 1)) * r.randint(12, 52)}" for i in range(1, 27)), G, 4) + arrow(258, 140, 350, 140, -18) + wave(384, 140, 12, V, 17, B, 7) + spark(576, 62) + spark(372, 60, 9, W)
D["transcript"] = wave(48, 140, 10, V[1:], 15, B, 6) + arrow(214, 140, 292, 140, -16) + box(322, 40, 250, 200, W, 14) + lines(350, 82, [190, 150], 34) + p("M350 150H420", W, 6) + p("M438 150H518", "#f0665f", 6) + p("M432 162L524 138", "#f0665f", 4) + lines(350, 184, [170], 34) + scissors(556, 158, .8)
D["connect"] = bubble(62, 72, 176, 106) + spark(150, 125, 24) + p("M262 128C300 90 330 166 372 128", B, 6) + p("M362 112H392V144H362ZM392 120H406M392 136H406", B, 5) + box(414, 60, 176, 136, W, 14) + p("M414 92H590", W, 4) + dot(434, 76, 5) + dot(452, 76, 5) + box(434, 110, 66, 26, B, 6, "#4a8ef833", 4) + box(508, 110, 60, 26, W, 6, "none", 4) + box(434, 150, 134, 26, W, 6, "none", 4)
D["search"] = "".join(frame(60 + i * 132, 82, 112, 92, B if i == 2 else G) for i in range(4)) + p("M64 60H556M64 196H556", G, 4, extra='stroke-dasharray="14 14"') + f'<circle cx="376" cy="126" r="66" stroke="{W}" stroke-width="7" fill="#ffffff14"/>' + p("M424 174L478 230", W, 12)
D["keyframes"] = p("M80 214C200 214 190 70 320 70S450 180 566 96", W, 5, extra='stroke-dasharray="3 15"') + box(58, 192, 44, 44, G, 8) + box(284, 34, 72, 72, B, 10, "#4a8ef833") + box(540, 70, 52, 52, G, 8) + diamond(80, 254) + diamond(320, 254) + diamond(566, 254) + p("M104 254H296M344 254H542", G, 4)
D["cuts"] = "".join(frame(x, 84, 128, 88, c) for x, c in ((50, W), (254, W), (458, W))) + p("M216 60V200M420 60V200", B, 5, extra='stroke-dasharray="12 12"') + scissors(216, 220, .8) + scissors(420, 220, .8)
D["assistant"] = bubble(56, 66, 214, 114) + lines(86, 104, [150, 104], 34) + arrow(292, 130, 364, 130, -14, B) + box(390, 66, 104, 44, B, 9, "#4a8ef833") + box(504, 66, 84, 44, W, 9) + box(390, 122, 60, 44, W, 9) + box(460, 122, 128, 44, B, 9, "#4a8ef833") + box(390, 178, 198, 32, G, 9) + spark(280, 58)
D["voiceover"] = box(70, 54, 180, 172, W, 14) + lines(100, 96, [120, 120, 84], 34) + arrow(272, 140, 344, 140, -16) + p("M382 116H408L446 82V198L408 164H382Z", B, 6, "#4a8ef833") + p("M472 112Q494 140 472 168M500 92Q536 140 500 188M530 74Q576 140 530 206", B)
D["picture"] = bubble(52, 74, 190, 104) + lines(82, 110, [126, 86], 32) + arrow(268, 134, 346, 134, -16) + frame(382, 50, 200, 172, B) + spark(368, 44) + spark(604, 236, 10, W)
D["drop"] = box(214, 96, 212, 128, B, 16, "#4a8ef81f") + p("M320 128V186M296 162L320 186L344 162", B, 7) + f'<g transform="rotate(-9 130 92)">' + frame(76, 52, 108, 80) + "</g>" + f'<g transform="rotate(10 500 84)">' + box(446, 44, 112, 76, W, 10) + p("M492 64V100L522 82Z", W, 4, W) + "</g>" + note(128, 214, G) + arrow(180, 128, 214, 150, -12, G) + arrow(452, 124, 428, 146, -10, G)
D["loud"] = wave(48, 140, 7, [10, 18, 12, 20, 14, 18, 8], 17, G, 7) + wave(196, 140, 7, [44, 78, 58, 84, 66, 74, 40], 17, G, 7) + arrow(334, 140, 396, 140, -14) + wave(424, 140, 11, [32, 46, 38, 48, 36, 46, 40, 48, 36, 44, 30], 17, B, 7) + p("M412 84H606M412 196H606", W, 4, extra='stroke-dasharray="10 11"')
D["sync"] = box(60, 44, 380, 74, W) + p("M78 62V100L108 81Z", W, 4, W) + wave(140, 81, 20, [6, 10, 26, 8, 14, 22, 6, 10, 20, 8, 12, 6, 24, 10, 8, 16, 6, 12, 8, 10], 14, W, 5) + box(172, 160, 400, 74, B, 12, "#4a8ef833") + wave(200, 197, 25, [6, 10, 6, 26, 8, 14, 22, 6, 10, 20, 8, 12, 6, 24, 10, 8, 16, 6, 12, 8, 10, 6, 14, 8, 6], 14, B, 5) + p("M168 30V250", W, 4, extra='stroke-dasharray="9 11"') + arrow(116, 197, 158, 197, 0)
for k, v in D.items():
    open(f"{OUT}/{k}.svg", "w").write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 280" width="640" height="280"><defs><filter id="h" x="-5%" y="-5%" width="110%" height="110%"><feTurbulence type="fractalNoise" baseFrequency=".018" numOctaves="2" seed="7"/><feDisplacementMap in="SourceGraphic" scale="7"/></filter></defs><rect width="640" height="280" fill="#26272b"/><g fill="none" stroke-linecap="round" stroke-linejoin="round" filter="url(#h)">{v}</g></svg>')
print(len(D), "drawn")
