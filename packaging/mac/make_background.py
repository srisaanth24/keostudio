#!/usr/bin/env python3
"""Draws the picture behind the Mac installer window: the app is a clip, and the way to Applications is its motion path."""
import math, sys
W, H = 660, 420
A, B = (165, 205), (495, 205)
def bez(t):
    p = [(A[0] + 78, 205), (A[0] + 125, 132), (B[0] - 125, 132), (B[0] - 84, 196)]
    u = 1 - t
    return tuple(u**3 * p[0][i] + 3*u*u*t * p[1][i] + 3*u*t*t * p[2][i] + t**3 * p[3][i] for i in (0, 1))
o = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">']
o.append('''<defs>
<linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#140a2c"/><stop offset=".5" stop-color="#0b0717"/><stop offset="1" stop-color="#070510"/></linearGradient>
<radialGradient id="g1" cx=".25" cy=".48" r=".42"><stop offset="0" stop-color="#8b3df5" stop-opacity=".5"/><stop offset="1" stop-color="#8b3df5" stop-opacity="0"/></radialGradient>
<radialGradient id="g2" cx=".75" cy=".48" r=".4"><stop offset="0" stop-color="#3d6bf5" stop-opacity=".34"/><stop offset="1" stop-color="#3d6bf5" stop-opacity="0"/></radialGradient>
<linearGradient id="path" x1="0" x2="1"><stop offset="0" stop-color="#c084fc"/><stop offset="1" stop-color="#7aa2ff"/></linearGradient>
<linearGradient id="v" x1="0" x2="1"><stop offset="0" stop-color="#7c3aed"/><stop offset="1" stop-color="#a855f7"/></linearGradient>
<linearGradient id="fade" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0b0717" stop-opacity="0"/><stop offset="1" stop-color="#0b0717" stop-opacity=".55"/></linearGradient>
</defs>''')
o += [f'<rect width="{W}" height="{H}" fill="url(#bg)"/>', f'<rect width="{W}" height="{H}" fill="url(#g1)"/>', f'<rect width="{W}" height="{H}" fill="url(#g2)"/>']
# frame guides around both icons, like a selected clip in the player
for cx, cy, c in [(*A, "#c084fc"), (*B, "#7aa2ff")]:
    x, y, s, k = cx - 72, cy - 72, 144, 16
    o.append(f'<rect x="{x}" y="{y}" width="{s}" height="{s - 16}" rx="22" fill="#ffffff" fill-opacity=".045"/>')
    for dx, dy in [(0, 0), (1, 0), (0, 1), (1, 1)]:
        px, py, sx, sy = x + dx * s, y + dy * (s - 16), (1 - 2 * dx) * k, (1 - 2 * dy) * k
        o.append(f'<path d="M{px + sx} {py}H{px}V{py + sy}" fill="none" stroke="{c}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>')
    # Finder writes names in black or white depending on the Mac's appearance; this tone suits both
    o.append(f'<rect x="{cx - 62}" y="{cy + 63}" width="124" height="24" rx="12" fill="#9a66f5"/>')
# motion path with keyframes
pts = [bez(i / 60) for i in range(61)]
d = "M" + " L".join(f"{x:.1f} {y:.1f}" for x, y in pts)
o.append(f'<path d="{d}" fill="none" stroke="url(#path)" stroke-width="9" stroke-opacity=".16" stroke-linecap="round"/>')
o.append(f'<path d="{d}" fill="none" stroke="url(#path)" stroke-width="2.5" stroke-dasharray="7 6" stroke-linecap="round"/>')
for t in (0, .27, .5, .73):
    x, y = bez(t); r = 6
    o.append(f'<path d="M{x:.1f} {y - r:.1f}L{x + r:.1f} {y:.1f}L{x:.1f} {y + r:.1f}L{x - r:.1f} {y:.1f}Z" fill="#fff" stroke="#8b3df5" stroke-width="1.6"/>')
(x1, y1), (x0, y0) = bez(1), bez(.95); a = math.atan2(y1 - y0, x1 - x0)
q = [(x1 + 11 * math.cos(a), y1 + 11 * math.sin(a))] + [(x1 + 11 * math.cos(a + s * 2.35), y1 + 11 * math.sin(a + s * 2.35)) for s in (1, -1)]
o.append('<path d="M' + "L".join(f"{x:.1f} {y:.1f}" for x, y in q) + 'Z" fill="#7aa2ff" stroke="#7aa2ff" stroke-width="2" stroke-linejoin="round"/>')
f = 'font-family="Helvetica Neue, Helvetica, Arial" text-anchor="middle"'
o.append(f'<text x="{W / 2}" y="52" {f} font-size="25" font-weight="700" fill="#fff">KEO Studio</text>')
o.append(f'<text x="{W / 2}" y="77" {f} font-size="13" fill="#c9bfe6">Drag KEO Studio along the path into Applications</text>')
# a small timeline along the bottom
y = 336
for i in range(0, 67): o.append(f'<path d="M{i * 10} {y}v{7 if i % 5 == 0 else 4}" stroke="#a78bda" stroke-opacity="{.6 if i % 5 == 0 else .3}"/>')
for x, w, c in [(-10, 176, "url(#v)"), (170, 118, "#5b2bb5"), (292, 150, "url(#v)"), (446, 230, "#4a2596")]: o.append(f'<rect x="{x}" y="{y + 15}" width="{w}" height="25" rx="5" fill="{c}"/>')
for x, w, c, h in [(-10, 330, "#1f7a48", "#7be3a6"), (324, 350, "#1f4f8f", "#8fc0ff")]:
    o.append(f'<rect x="{x}" y="{y + 44}" width="{w}" height="25" rx="5" fill="{c}"/>')
    n = int(w / 4); o.append('<path d="' + "".join(f"M{x + 4 + i * 4} {y + 56.5 - (2 + 7 * abs(math.sin(i * .37) * math.cos(i * .11 + 1))):.1f}V{y + 56.5 + (2 + 7 * abs(math.sin(i * .37) * math.cos(i * .11 + 1))):.1f}" for i in range(n - 1)) + f'" stroke="{h}" stroke-width="1.6" stroke-opacity=".75"/>')
o.append(f'<path d="M330 {y - 4}V{H}" stroke="#fff" stroke-width="1.6"/><path d="M324 {y - 10}h12v6l-6 6l-6-6Z" fill="#fff"/>')
o.append(f'<rect y="{y}" width="{W}" height="{H - y}" fill="url(#fade)"/></svg>')
open(sys.argv[1], "w").write("\n".join(o))
