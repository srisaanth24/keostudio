#!/usr/bin/env python3
"""Draw background.png, the installer window's picture: make_background.py

A few thin pen lines on plain KEO blue: one looping arrow, a clapperboard, a play button and two sparks.
The blue is a middle tone because Finder writes the icon names in black or in white, depending on the Mac's setting.
Needs Pillow; only run this when the picture changes."""
import math, os, random
from PIL import Image, ImageDraw, ImageFont
HERE = os.path.dirname(os.path.abspath(__file__))
W, H, K = 660, 440, 2
Z = K * 3  # drawn large and scaled down, so every edge is smooth
im = Image.new("RGB", (W * K, H * K), (47, 116, 240))
pen = random.Random(7)

def curve(pts, closed=False, n=18):
    """A smooth line through the points, like one move of the hand."""
    p = [pts[-1], *pts, pts[0], pts[1]] if closed else [pts[0], *pts, pts[-1]]
    out = []
    for a, b, c, d in zip(p, p[1:], p[2:], p[3:]):
        for i in range(n):
            t = i / n
            out.append(tuple(0.5 * (2 * b[j] + (c[j] - a[j]) * t + (2 * a[j] - 5 * b[j] + 4 * c[j] - d[j]) * t * t + (3 * b[j] - a[j] - 3 * c[j] + d[j]) * t ** 3) for j in (0, 1)))
    return out + [pts[0] if closed else pts[-1]]

def hand(pts, by=0.7):
    """Straight sides get a slight bow, so they look drawn and not ruled."""
    out = []
    for a, b in zip(pts, pts[1:]):
        m = ((a[0] + b[0]) / 2 + pen.uniform(-by, by), (a[1] + b[1]) / 2 + pen.uniform(-by, by))
        out += curve([a, m, b])
    return out

def draw(lines, color, width, strength=1.0):
    big = Image.new("L", (W * Z, H * Z)); d = ImageDraw.Draw(big); r = width * Z / 2
    for l in lines:
        q = [(x * Z, y * Z) for x, y in l]
        d.line(q, fill=255, width=round(width * Z), joint="curve")
        for x, y in q: d.ellipse([x - r, y - r, x + r, y + r], fill=255)
    m = big.resize(im.size, Image.LANCZOS)
    im.paste(color, (0, 0), m if strength == 1 else m.point(lambda v: int(v * strength)))

WHITE, YELLOW = (255, 255, 255), (255, 212, 71)
# The arrow: from the app, once around, and into Applications.
draw([curve([(256, 214), (284, 190), (318, 184), (346, 200), (346, 226), (326, 234), (313, 216), (328, 190), (364, 182), (402, 200)]),
      curve([(385, 199), (394, 201), (403, 201)]), curve([(400, 183), (403, 192), (403, 201)])], WHITE, 3.4)
# Clapperboard, top left
x, y = 44, 46
draw([hand([(x, y + 14), (x + 44, y + 14), (x + 44, y + 42), (x, y + 42), (x, y + 14)]), hand([(x, y + 11), (x + 42, y), (x + 40, y - 7), (x - 2, y + 4), (x, y + 11)]),
      hand([(x + 11, y + 1), (x + 15, y + 7)]), hand([(x + 25, y - 3), (x + 29, y + 3)])], WHITE, 2.2, 0.85)
# Play button, bottom right
x, y = 594, 372
draw([curve([(x + 21 * math.cos(a) + pen.uniform(-.6, .6), y + 21 * math.sin(a) + pen.uniform(-.6, .6)) for a in [i * math.tau / 10 for i in range(10)]], closed=True),
      hand([(x - 5, y - 9), (x + 10, y), (x - 5, y + 9), (x - 5, y - 9)], 0.4)], WHITE, 2.2, 0.85)
# Two sparks
def spark(x, y, s):
    p = []
    for i in range(4):
        a = i * math.pi / 2 - math.pi / 2; b = a + math.pi / 4
        p += [(x + s * math.cos(a), y + s * math.sin(a)), (x + s * .3 * math.cos(b), y + s * .3 * math.sin(b))]
    return hand(p + p[:1], 0.3)
draw([spark(606, 58, 13), spark(56, 378, 9)], YELLOW, 2.2)
f = ImageFont.truetype("/System/Library/Fonts/Noteworthy.ttc", 21 * K, index=1)
ImageDraw.Draw(im).text((W * K / 2, 344 * K), "Drag KEO Studio into Applications", font=f, anchor="mm", fill="#ffffff")
im.save(os.path.join(HERE, "background.png"), optimize=True)
