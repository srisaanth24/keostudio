#!/usr/bin/env python3
"""Draw the pictures of the Windows setup program: side.bmp (welcome and finish pages) and head.bmp (the pages between).
Needs Pillow; only run this when the pictures change."""
import os, sys
from PIL import Image, ImageDraw, ImageFont
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.join(HERE, ".."))
from doodles import *
BLUE = (47, 116, 240); logo = Image.open(os.path.join(HERE, "../../ui/public/logo.png")).convert("RGBA")
s = Sheet(164, 314, 4, BLUE)
for what, x, y, size, turn in ((clapper(), 34, 38, .85, -4), (note(), 84, 30, .7, 8), (camera(), 130, 40, .8, 5), (mic(), 26, 100, .7, -8), (scissors(), 140, 98, .7, 24), (heart(), 24, 158, .7, -8), (picture(), 136, 156, .68, 6), (film(), 38, 262, .75, -6), (wave(), 126, 262, .66, 0), (play(), 82, 278, .7, 0), (bubble(), 34, 214, .68, 0), (curveline(), 128, 212, .62, 0)): s.put(what, x, y, size, turn, width=1.7, strength=.85)
for x, y, r in ((58, 66, 6), (108, 70, 5), (82, 246, 5), (60, 296, 4), (108, 294, 5)): s.put(spark(r), x, y, color=YELLOW, width=1.5, strength=1)
l = logo.resize((62 * 4, 62 * 4), Image.LANCZOS); s.im.paste(l, (51 * 4, 92 * 4), l)
d = ImageDraw.Draw(s.im); f = lambda n: ImageFont.truetype("/System/Library/Fonts/Noteworthy.ttc", n * 4, index=1)
d.text((82 * 4, 172 * 4), "KEO Studio", font=f(15), anchor="mm", fill="#ffffff"); d.text((82 * 4, 190 * 4), "by KEO Library", font=f(9), anchor="mm", fill="#ffffff")
s.im.resize((164, 314), Image.LANCZOS).save(os.path.join(HERE, "side.bmp"))
h = Sheet(150, 57, 4, (255, 255, 255))
for what, x, size, turn in ((clapper(), 24, .68, -4), (scissors(), 60, .7, 24), (note(), 88, .62, 8)): h.put(what, x, 30, size, turn, BLUE, 1.7, 1)
h.put(spark(5), 40, 12, color=(240, 180, 41), width=1.5, strength=1); l = logo.resize((40 * 4, 40 * 4), Image.LANCZOS); h.im.paste(l, (106 * 4, 8 * 4), l)
h.im.resize((150, 57), Image.LANCZOS).save(os.path.join(HERE, "head.bmp"))
