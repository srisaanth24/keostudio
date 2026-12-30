#!/usr/bin/env python3
"""Make every icon of KEO Studio from packaging/logo.png (1024 px, see-through corners). Needs Pillow; the Mac icon needs iconutil.
Only run this when the logo changes."""
import os, re, shutil, subprocess, tempfile
from PIL import Image
HERE = os.path.dirname(os.path.abspath(__file__)); ICONS = os.path.join(HERE, "../src-tauri/icons"); logo = Image.open(os.path.join(HERE, "logo.png")).convert("RGBA")
def at(n, fill=.93):
    k = max(1, round(n * fill)); o = Image.new("RGBA", (n, n)); o.alpha_composite(logo.resize((k, k), Image.LANCZOS), ((n - k) // 2, (n - k) // 2)); return o
for f in os.listdir(ICONS):
    if f.endswith(".png"): p = os.path.join(ICONS, f); n = Image.open(p).width; at(n, 1 if n < 40 else .93).save(p, optimize=True)
at(256, 1).save(os.path.join(ICONS, "icon.ico"), sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
at(256, .95).save(os.path.join(HERE, "../ui/public/logo.png"), optimize=True)
at(640, 1).save(os.path.join(HERE, "../ui/public/logo-large.webp"), quality=90)
if shutil.which("iconutil"):
    with tempfile.TemporaryDirectory() as t:
        d = os.path.join(t, "icon.iconset"); os.mkdir(d)
        for n in (16, 32, 128, 256, 512): at(n).save(f"{d}/icon_{n}x{n}.png"); at(n * 2).save(f"{d}/icon_{n}x{n}@2x.png")
        subprocess.run(["iconutil", "-c", "icns", d, "-o", os.path.join(ICONS, "icon.icns")], check=True)
