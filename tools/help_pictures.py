#!/usr/bin/env python3
"""Join the engine's results into the examples of the right bar: help_pictures.py <folder made by the pictures example>. Needs Pillow."""
import os, sys
from PIL import Image, ImageDraw, ImageEnhance
SRC, OUT = sys.argv[1], os.path.join(os.path.dirname(os.path.abspath(__file__)), "../ui/public/help")
os.makedirs(OUT, exist_ok=True)
W, H, B = 640, 280, (47, 124, 246)
def pic(n): return Image.open(f"{SRC}/{n}.jpg").convert("RGB")
def fit(m, w, h, x=.5, y=.35):
    k = max(w / m.width, h / m.height); m = m.resize((round(m.width * k), round(m.height * k)), Image.LANCZOS)
    a, b = round((m.width - w) * x), round((m.height - h) * y); return m.crop((a, b, a + w, b + h))
def save(n, m): m.save(f"{OUT}/{n}.webp", quality=80, method=6)
FACE = .595  # how far to the right the face is
def parts(*l):
    """Side by side with a thin gap, so before and after are seen at once."""
    n = len(l); w = (W - 4 * (n - 1)) // n; o = Image.new("RGB", (W, H), (30, 31, 34))
    k = H / l[0].height * l[0].width
    for i, m in enumerate(l): o.paste(fit(m, w, H, min(1, max(0, (k * FACE - w / 2) / (k - w))), .3), (i * (w + 4), 0))
    return o
def checks(m):
    """The part that was taken away, shown the way transparent is always shown."""
    key = pic("removed").convert("L").point(lambda v: 255 if v > 10 else 0)
    b = Image.new("RGB", m.size); d = ImageDraw.Draw(b)
    for y in range(0, m.height, 40):
        for x in range(0, m.width, 40): d.rectangle([x, y, x + 40, y + 40], fill=(70, 71, 75) if (x + y) // 40 % 2 else (52, 53, 56))
    from PIL import ImageFilter
    b.paste(m, (0, 0), key.filter(ImageFilter.MedianFilter(9)).filter(ImageFilter.GaussianBlur(1))); return b
def big(m, f):
    m = m.resize((W * 2, W * 2 * m.height // m.width), Image.LANCZOS); f(ImageDraw.Draw(m), m); return m
p = pic("plain")
save("background", parts(p, checks(pic("removed")), pic("blurred")))
save("improve", parts(pic("dim"), pic("bright")))
save("behind", parts(pic("title"), pic("behind")))
save("captions", fit(pic("caption"), W, H, .5, 1))
save("translate", fit(pic("caption2"), W, H, .5, 1))
save("space", fit(pic("space"), W, H, .75, .5))
save("chroma", parts(pic("green"), pic("blurred")))
def handles(d, m):
    q = [(152 + 160, 60), (0, 0)]
    c = [(311, 185), (1096, 90), (1150, 536), (365, 630)]
    d.line(c + c[:1], fill=B, width=5)
    for x, y in c: d.rectangle([x - 9, y - 9, x + 9, y + 9], fill="white", outline=B, width=4)
save("transform", fit(big(pic("moved"), handles), W, H, .7, .55))
def corners(d, box, c="white", l=46, w=7):
    a, b, x, y = box
    for u, v, s, t in [(a, b, 1, 1), (x, b, -1, 1), (a, y, 1, -1), (x, y, -1, -1)]: d.line([(u + s * l, v), (u, v), (u, v + t * l)], fill=c, width=w)
dark = ImageEnhance.Brightness(p).enhance(.38)
def window(box):
    m = dark.copy(); m.paste(p.crop(box), box[:2]); return m
save("crop", fit(big(window((470, 60, 1110, 562)), lambda d, m: corners(d, (470, 60, 1110, 562))), W, H, .5, .35))
save("follow", fit(big(window((585, 40, 945, 680)), lambda d, m: corners(d, (585, 40, 945, 680))), W, H, .5, .1))
def face(d, m): corners(d, (655, 130, 865, 375), B, 50, 8)
save("track", fit(big(p, face), W, H, .5, .15))
f = p.copy(); box = (665, 140, 855, 365); s = f.crop(box).resize((9, 11), Image.BILINEAR).resize((box[2] - box[0], box[3] - box[1]), Image.NEAREST); f.paste(s, box[:2]); save("face", parts(p, f))
save("cutout", fit(checks(pic("removed")), 320, 180, .5, .2)); save("blur", fit(pic("blurred"), 320, 180, .5, .2))
save("photo", fit(p, 320, 180, .5, .2))
