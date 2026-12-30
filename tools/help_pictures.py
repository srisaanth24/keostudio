#!/usr/bin/env python3
"""Join the engine's results into the examples of the right bar: help_pictures.py <folder made by the pictures example>. Needs Pillow."""
import os, sys
from PIL import Image, ImageDraw, ImageEnhance
SRC, OUT = sys.argv[1], os.path.join(os.path.dirname(os.path.abspath(__file__)), "../ui/public/help")
os.makedirs(OUT, exist_ok=True)
W, H, B = 640, 280, (47, 124, 246)
def pic(n): return Image.open(f"{SRC}/{n}.jpg").convert("RGB")
def photo(n): return Image.open(os.path.join(os.path.dirname(os.path.abspath(__file__)), f"../crates/keo-studio-engine/assets/{n}.jpg")).convert("RGB").resize((1280, 720), Image.LANCZOS)
def fit(m, w, h, x=.5, y=.35):
    k = max(w / m.width, h / m.height); m = m.resize((round(m.width * k), round(m.height * k)), Image.LANCZOS)
    a, b = round((m.width - w) * x), round((m.height - h) * y); return m.crop((a, b, a + w, b + h))
def save(n, m): m.save(f"{OUT}/{n}.webp", quality=80, method=6)
FACE = .595  # how far to the right the face is
def parts(*l, at=FACE):
    """Side by side with a thin gap, so before and after are seen at once."""
    n = len(l); w = (W - 4 * (n - 1)) // n; o = Image.new("RGB", (W, H), (30, 31, 34))
    k = H / l[0].height * l[0].width
    for i, m in enumerate(l): o.paste(fit(m, w, H, min(1, max(0, (k * at - w / 2) / (k - w))), .3), (i * (w + 4), 0))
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
save("improve", parts(pic("dim"), pic("bright"), at=.25))
save("behind", parts(pic("title"), pic("behind"), at=.53))
save("captions", fit(pic("caption"), W, H, .5, .55))
save("translate", fit(pic("caption2"), W, H, .5, 1))
save("space", fit(pic("space"), W, H, .5, .5))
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
def window(p, box):
    m = ImageEnhance.Brightness(p).enhance(.38); m.paste(p.crop(box), box[:2]); return m
save("crop", fit(big(window(photo("van"), (330, 250, 800, 650)), lambda d, m: corners(d, (330, 250, 800, 650))), W, H, .5, .85))
save("follow", fit(big(window(photo("leap"), (380, 14, 985, 622)), lambda d, m: corners(d, (380, 14, 985, 622))), W, H, .5, .12))
def car(d, m): corners(d, (635, 268, 990, 515), B, 50, 8)
save("track", fit(big(photo("taxi"), car), W, H, .5, .6))
m = photo("portrait"); f = m.copy(); box = (835, 55, 1090, 370); s = f.crop(box).resize((11, 10), Image.BILINEAR).resize((box[2] - box[0], box[3] - box[1]), Image.NEAREST); f.paste(s, box[:2]); save("face", parts(m, f, at=.75))
save("cutout", fit(checks(pic("removed")), 320, 180, .5, .2)); save("blur", fit(pic("blurred"), 320, 180, .5, .2))
save("photo", fit(p, 320, 180, .5, .2)); save("place", fit(photo("van"), 320, 180, .5, .5))
# Four cameras with the one that is seen framed in red.
m = Image.new("RGB", (W * 2, H * 2), "#101114"); w, h = W - 9, H - 9
for i, n in enumerate(["portrait", "curls", "scarf", "camera"]): m.paste(fit(photo(n), w, h, .6, .3), (6 + i % 2 * (w + 6), 6 + i // 2 * (h + 6)))
d = ImageDraw.Draw(m); d.rectangle([w + 12, 6, 2 * w + 12, 6 + h], outline="#ff4d4d", width=9); save("cameras", m.resize((W, H), Image.LANCZOS))
# The recorded pictures, and the new ones between them.
m = photo("leap"); m = fit(m, W * 2, H * 2, .5, .3); n = 7; o = Image.new("RGB", m.size, "#101114"); c = (W * 2 - 6 * (n - 1)) // n
for i in range(n):
    new = i % 3; q = fit(photo("leap"), int(H * 2 * 1.6), H * 2, .5, .25); x = (q.width - c) // 2 + (i - 3) * 26; q = q.crop((x, 0, x + c, H * 2))
    if new: q = Image.blend(q, Image.new("RGB", q.size, B), .3)
    o.paste(q, (i * (c + 6), 0))
save("slow", o.resize((W, H), Image.LANCZOS))
