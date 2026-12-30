#!/usr/bin/env python3
"""Put the moving previews in one file for the app: pack_previews.py <folder made by the previews example> <out.pack>. Needs Pillow.
Layout: KPV1, count, then per picture its number (the same as in the app's cache), place and length, then the pictures."""
import glob, io, os, struct, sys
from concurrent.futures import ThreadPoolExecutor
from PIL import Image
src, out = sys.argv[1:3]
files = sorted(glob.glob(f"{src}/**/library/*.img", recursive=True))
def small(f):
    b = io.BytesIO(); Image.open(f).convert("RGB").save(b, "WEBP", quality=74, method=5); return b.getvalue()
with ThreadPoolExecutor() as p: data = list(p.map(small, files))
at, head = 8 + 16 * len(files), b"KPV1" + struct.pack("<I", len(files))
for f, d in zip(files, data): head += struct.pack("<QII", int(os.path.basename(f).split(".")[0].split("_")[-1], 16), at, len(d)); at += len(d)
os.makedirs(os.path.dirname(out) or ".", exist_ok=True)
with open(out + ".part", "wb") as o: o.write(head); [o.write(d) for d in data]
os.replace(out + ".part", out); print(f"{len(files)} previews, {at / 1e6:.1f} MB")
