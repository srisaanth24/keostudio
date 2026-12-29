#!/usr/bin/env python3
"""Draw background.png, the installer window's picture: make_background.py

A looping arrow and a border of small pen drawings on plain KEO blue. The places of the two icons and the words stay clear.
The blue is a middle tone because Finder writes the icon names in black or in white, depending on the Mac's setting.
Needs Pillow; only run this when the picture changes."""
import os, sys
from PIL import ImageDraw, ImageFont
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.join(HERE, ".."))
from doodles import *
W, H, K = 660, 440, 2
s = Sheet(W, H, K, (47, 116, 240))
# The arrow: from the app, once around, and into Applications.
s.draw([curve([(256, 214), (284, 190), (318, 184), (346, 200), (346, 226), (326, 234), (313, 216), (328, 190), (364, 182), (402, 200)]), curve([(385, 199), (394, 201), (403, 201)]), curve([(400, 183), (403, 192), (403, 201)])], WHITE, 3.4)
for what, x, y, size, turn in ((clapper(), 58, 62, 1.1, -4), (note(), 132, 50, .8, 8), (film(), 214, 58, 1, -7), (bubble(), 300, 56, .95, 4), (curveline(), 386, 60, 1, 0), (camera(), 474, 62, 1, 5), (scissors(), 545, 54, .85, 24), (picture(), 608, 66, 1, 7),
                              (mic(), 48, 150, .95, -8), (phones(), 52, 236, 1, 6), (letter(), 48, 318, .85, -6), (wand(), 612, 158, .95, 0), (heart(), 612, 240, .95, 10), (wave(), 600, 316, .72, 0),
                              (play(), 58, 390, 1, 0), (loop(), 134, 398, 1, 0), (wave(), 214, 402, .75, 0), (star(), 288, 402, 1, 12), (scissors(), 356, 402, .75, -90), (film(), 440, 400, .85, 6), (note(), 520, 398, .8, -8), (clapper(), 602, 392, 1, 6)):
    s.put(what, x, y, size, turn, strength=.8)
for x, y, r in ((262, 104, 11), (560, 112, 9), (104, 102, 8), (424, 118, 7), (96, 350, 8), (566, 352, 10), (330, 292, 7)): s.put(spark(r), x, y, color=YELLOW, strength=1)
s.put(heart(), 96, 196, .42, -12, YELLOW, strength=1); s.put(star(), 566, 200, .62, 10, YELLOW, strength=1)
ImageDraw.Draw(s.im).text((W * K / 2, 344 * K), "Drag KEO Studio into Applications", font=ImageFont.truetype("/System/Library/Fonts/Noteworthy.ttc", 21 * K, index=1), anchor="mm", fill="#ffffff")
s.im.save(os.path.join(HERE, "background.png"), optimize=True)
