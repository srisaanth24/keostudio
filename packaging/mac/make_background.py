#!/usr/bin/env python3
"""Rebuild background.png, the installer window's picture, from doodle.png: make_background.py

doodle.png is four small corner doodles on plain KEO blue, made in Canva. Needs Pillow; only run this when the picture changes."""
import os
from PIL import Image, ImageDraw, ImageFont
HERE = os.path.dirname(os.path.abspath(__file__))
W, H, K = 660, 440, 2
art = Image.open(os.path.join(HERE, "doodle.png")).convert("RGB")
blue = (47, 116, 240)
im = Image.new("RGB", (W * K, H * K), blue)
# Each corner is lifted off its own background so the middle is one flat colour, and set in from the edge.
own = art.getpixel((480, 320))
s, gap = W * K / art.width, 24 * K
for (l, t, r, b), right, low in [((8, 8, 86, 66), 0, 0), ((893, 8, 950, 66), 1, 0), ((8, 538, 70, 630), 0, 1), ((880, 550, 952, 630), 1, 1)]:
    c = art.crop((l, t, r, b)); c = c.resize((round(c.width * s), round(c.height * s)), Image.LANCZOS)
    m = Image.new("L", c.size); m.putdata([min(255, max(0, (sum(abs(x - y) for x, y in zip(p, own)) - 24) * 4)) for p in c.getdata()])
    im.paste(c, (W * K - gap - c.width if right else gap, H * K - gap - c.height if low else gap), m)
# A plain arrow between the two icons, drawn large and scaled down so its edges are smooth.
big = Image.new("L", (W * K * 2, H * K * 2)); d = ImageDraw.Draw(big); z = K * 2
def stroke(points, w):
    d.line([(x * z, y * z) for x, y in points], fill=255, width=w * z, joint="curve")
    for x, y in points: d.ellipse([(x - w / 2) * z, (y - w / 2) * z, (x + w / 2) * z, (y + w / 2) * z], fill=255)
stroke([(294, 205), (364, 205)], 4); stroke([(348, 189), (364, 205), (348, 221)], 4)
im.paste((255, 255, 255), (0, 0), big.resize(im.size, Image.LANCZOS))
f = ImageFont.truetype("/System/Library/Fonts/HelveticaNeue.ttc", 17 * K, index=10)
ImageDraw.Draw(im).text((W * K / 2, 338 * K), "Drag KEO Studio into Applications", font=f, anchor="mm", fill="#ffffff")
im.save(os.path.join(HERE, "background.png"), optimize=True)
