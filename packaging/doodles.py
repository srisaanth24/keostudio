"""One pen and a set of small drawings for the installer pictures. Every drawing is a list of lines around 0,0, about 50 wide."""
import math, random
from PIL import Image, ImageDraw
WHITE, YELLOW = (255, 255, 255), (255, 212, 71)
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
        out += curve([a, ((a[0] + b[0]) / 2 + pen.uniform(-by, by), (a[1] + b[1]) / 2 + pen.uniform(-by, by)), b])
    return out
def ring(x, y, r, ry=None, a0=0, a1=math.tau):
    full = a1 - a0 >= math.tau - .01; n = max(4, round(10 * (a1 - a0) / math.tau)); p = [(x + r * math.cos(a0 + (a1 - a0) * i / n) + pen.uniform(-.4, .4), y + (ry or r) * math.sin(a0 + (a1 - a0) * i / n) + pen.uniform(-.4, .4)) for i in range(n + (not full))]
    return curve(p, closed=full)
def box(x, y, w, h): return hand([(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)])

def clapper(): return [box(-22, -8, 44, 29), hand([(-22, -11), (20, -22), (18, -29), (-24, -18), (-22, -11)]), hand([(-11, -21), (-7, -15)]), hand([(3, -25), (7, -19)])]
def play(): return [ring(0, 0, 21), hand([(-5, -9), (10, 0), (-5, 9), (-5, -9)], .4)]
def spark(s=11):
    p = []
    for i in range(4):
        a = i * math.pi / 2 - math.pi / 2; b = a + math.pi / 4
        p += [(s * math.cos(a), s * math.sin(a)), (s * .3 * math.cos(b), s * .3 * math.sin(b))]
    return [hand(p + p[:1], .3)]
def star(s=13): p = [((s if i % 2 == 0 else s * .45) * math.cos(i * math.pi / 5 - math.pi / 2), (s if i % 2 == 0 else s * .45) * math.sin(i * math.pi / 5 - math.pi / 2)) for i in range(10)]; return [hand(p + p[:1], .4)]
def note(): return [ring(-9, 14, 6, 4.5), ring(11, 10, 6, 4.5), hand([(-3, 13), (-3, -14), (17, -18), (17, 9)]), hand([(-3, -8), (17, -12)])]
def scissors(): return [hand([(-5, -20), (8, 9)]), hand([(5, -20), (-8, 9)]), ring(-10, 15, 6), ring(10, 15, 6)]
def camera(): return [box(-24, -11, 34, 25), hand([(10, -3), (23, -10), (23, 13), (10, 6)]), ring(-15, -18, 6), ring(1, -18, 6)]
def film(): return [box(-30, -15, 60, 30), *[hand([(x, -15), (x, 15)]) for x in (-10, 10)], *[hand([(x, y), (x + 3, y)], .2) for x in range(-26, 28, 8) for y in (-10, 10)]]
def bubble(): return [curve([(-22, -4), (-16, -16), (4, -19), (21, -12), (22, 2), (12, 11), (-6, 12), (-14, 20), (-13, 10), (-21, 4)], closed=True), hand([(-11, -7), (11, -8)]), hand([(-11, 1), (4, 0)])]
def wave(): return [hand([(x, -h), (x, h)], .3) for x, h in zip(range(-28, 32, 7), (4, 10, 17, 8, 20, 13, 18, 8, 4))]
def mic(): return [curve([(-8, 0), (-8, -14), (0, -22), (8, -14), (8, 0), (0, 7)], closed=True), curve([(-14, -2), (-11, 9), (0, 14), (11, 9), (14, -2)]), hand([(0, 14), (0, 22)]), hand([(-8, 22), (8, 22)])]
def heart(): return [curve([(0, 14), (-13, 3), (-14, -8), (-7, -13), (0, -6), (7, -13), (14, -8), (13, 3)], closed=True)]
def picture(): return [box(-22, -16, 44, 32), hand([(-18, 12), (-6, -3), (3, 7), (9, 0), (18, 12)]), ring(10, -7, 3.5)]
def curveline(): return [curve([(-34, 14), (-18, 12), (-6, -10), (8, -14), (20, 2), (34, -4)]), *[hand([(x, y - 5), (x + 5, y), (x, y + 5), (x - 5, y), (x, y - 5)], .2) for x, y in ((-34, 14), (4, -14), (34, -4))]]
def wand(): return [hand([(-18, 18), (8, -8)]), hand([(-14, 22), (12, -4)]), hand([(-18, 18), (-14, 22)]), hand([(8, -8), (12, -4)]), *[hand([(x * .6 + 14, y * .6 - 12), (x + 14, y - 12)], .2) for x, y in ((0, -12), (12, 0), (9, -9), (-9, -9), (9, 9))]]
def phones(): return [ring(0, 2, 19, 19, math.pi, math.tau), box(-23, 1, 8, 15), box(15, 1, 8, 15)]
def letter(): return [hand([(-15, -13), (-15, -18), (15, -18), (15, -13)]), hand([(0, -18), (0, 16)]), hand([(-6, 16), (6, 16)])]
def loop(): return [curve([(-22, 6), (-12, -8), (2, -8), (6, 3), (-3, 8), (-6, -2), (6, -11), (22, -6)])]

class Sheet:
    def __init__(self, w, h, k, color): self.w, self.h, self.k, self.im = w, h, k, Image.new("RGB", (w * k, h * k), color)
    def draw(self, lines, color, width, strength=1.0):
        z = self.k * 3; big = Image.new("L", (self.w * z, self.h * z)); d = ImageDraw.Draw(big); r = width * z / 2  # drawn large and scaled down, so every edge is smooth
        for l in lines:
            q = [(x * z, y * z) for x, y in l]; d.line(q, fill=255, width=round(width * z), joint="curve")
            for x, y in q: d.ellipse([x - r, y - r, x + r, y + r], fill=255)
        m = big.resize(self.im.size, Image.LANCZOS); self.im.paste(color, (0, 0), m if strength == 1 else m.point(lambda v: int(v * strength)))
    def put(self, what, x, y, size=1.0, turn=0, color=WHITE, width=2.1, strength=.85):
        a = math.radians(turn); c, s = math.cos(a) * size, math.sin(a) * size
        self.draw([[(x + px * c - py * s, y + px * s + py * c) for px, py in l] for l in what], color, width, strength)
