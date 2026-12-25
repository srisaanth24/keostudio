#!/usr/bin/env python3
"""Rebuild background.png, the installer window's picture, from doodle.png: make_background.py

doodle.png is the KEO Studio doodle made in Canva from the app's logo. Needs Pillow; only run this when the picture changes."""
import os
from PIL import Image, ImageDraw, ImageFont
HERE = os.path.dirname(os.path.abspath(__file__))
W, H, K = 660, 440, 2
im = Image.open(os.path.join(HERE, "doodle.png")).convert("RGB").resize((W * K, H * K), Image.LANCZOS)
d = ImageDraw.Draw(im)
def line(text, y, size, fill):
    f = ImageFont.truetype("/System/Library/Fonts/MarkerFelt.ttc", size * K, index=1)
    d.text((W * K / 2, y * K), text, font=f, anchor="mm", fill=fill, stroke_width=3 * K, stroke_fill="#0b0b0f")
line("Drag KEO Studio", 96, 27, "#ffffff")
line("into Applications", 126, 21, "#ffd31a")
im.save(os.path.join(HERE, "background.png"), optimize=True)
