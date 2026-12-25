#!/usr/bin/env python3
"""Make the Mac installer: make_dmg.py "KEO Studio.app" out.dmg

The window's picture and icon places are written straight into the disk image, so Finder does not have to be controlled
and the result is the same on every Mac and on a build server."""
import base64, os, plistlib, shutil, struct, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
NAME, W, H = "KEO Studio", 660, 420

def run(*a): return subprocess.run(a, check=True, capture_output=True, text=True).stdout

def background(out):
    svg = os.path.join(HERE, "background.svg")
    run(sys.executable, os.path.join(HERE, "make_background.py"), svg)
    with tempfile.TemporaryDirectory() as d:
        two, one = os.path.join(d, "b@2x.png"), os.path.join(d, "b.png")
        big = os.path.join(d, "b.svg")
        open(big, "w").write(open(svg).read().replace(f'width="{W}" height="{H}" viewBox', f'width="{W * 2}" height="{H * 2}" viewBox', 1))
        run("sips", "-s", "format", "png", big, "--out", two)
        run("sips", "--resampleWidth", str(W), two, "--out", one)
        run("sips", "-s", "dpiWidth", "144", "-s", "dpiHeight", "144", two); run("sips", "-s", "dpiWidth", "72", "-s", "dpiHeight", "72", one)
        run("tiffutil", "-cathidpicheck", one, two, "-out", out)

def alias(path):
    import ctypes
    cs = ctypes.CDLL("/System/Library/Frameworks/CoreServices.framework/CoreServices")
    h, is_dir = ctypes.c_void_p(), ctypes.c_ubyte()
    if cs.FSNewAliasFromPath(None, path.encode(), 0, ctypes.byref(h), ctypes.byref(is_dir)): raise SystemExit("could not make an alias to the background")
    cs.GetHandleSize.restype, cs.GetHandleSize.argtypes = ctypes.c_long, [ctypes.c_void_p]
    return ctypes.string_at(ctypes.cast(h, ctypes.POINTER(ctypes.c_void_p))[0], cs.GetHandleSize(h))

def bookmark(path):
    js = "ObjC.import('Foundation');function run(a){return $.NSURL.fileURLWithPath(a[0]).bookmarkDataWithOptionsIncludingResourceValuesForKeysRelativeToURLError(0,$(),$(),null).base64EncodedStringWithOptions(0).js}"
    return base64.b64decode(run("osascript", "-l", "JavaScript", "-e", js, path))

def ds_store(records):
    """Finder's .DS_Store: one B-tree leaf inside a buddy-allocated file."""
    out = b""
    for name, code, kind, v in sorted(records, key=lambda r: (r[0].lower(), r[1])):
        out += struct.pack(">I", len(name)) + name.encode("utf-16-be") + code + kind
        out += struct.pack(">I", len(v)) + v if kind == b"blob" else v
    leaf = struct.pack(">II", 0, len(records)) + out
    size = 13 if len(leaf) > 4096 else 12
    assert len(leaf) <= 1 << size
    at = 1 << size
    tree = struct.pack(">IIIII", 2, 0, len(records), 1, 0x1000)
    blocks = [0x800 | 11, 0x20 | 5, at | size]
    root = struct.pack(">II", len(blocks), 0) + b"".join(struct.pack(">I", b) for b in blocks + [0] * (256 - len(blocks)))
    root += struct.pack(">I", 1) + b"\x04DSDB" + struct.pack(">I", 1)
    # Free space, as a list of offsets for every power of two.
    free = {n: [1 << n] for n in range(6, 31) if n not in (11, size)}
    if size == 13: free[12] = [0x1000]
    for n in range(32): f = free.get(n, []); root += struct.pack(">I", len(f)) + b"".join(struct.pack(">I", x) for x in f)
    assert len(root) <= 0x800
    d = bytearray(at + (1 << size))
    d[0:32] = b"Bud1" + struct.pack(">III", 0x800, 0x800, 0x800) + b"\0\0\x10\x0c\0\0\0\x87\0\0\x20\x0b\0\0\0\0"
    d[0x20:0x20 + len(tree)] = tree; d[0x800:0x800 + len(root)] = root; d[at:at + len(leaf)] = leaf
    return b"\0\0\0\1" + bytes(d)

def layout(vol):
    pic = f"{vol}/.background/background.tiff"
    b = lambda x: plistlib.dumps(x, fmt=plistlib.FMT_BINARY)
    window = {"WindowBounds": f"{{{{240, 160}}, {{{W}, {H + 28}}}}}", "ShowSidebar": False, "ShowStatusBar": False, "ShowPathbar": False, "ShowTabView": False, "ShowToolbar": False, "ContainerShowSidebar": False, "PreviewPaneVisibility": False, "SidebarWidth": 0}
    icons = {"viewOptionsVersion": 1, "backgroundType": 2, "backgroundColorRed": .05, "backgroundColorGreen": .03, "backgroundColorBlue": .1, "gridOffsetX": 0.0, "gridOffsetY": 0.0, "gridSpacing": 100.0, "arrangeBy": "none", "showIconPreview": False, "showItemInfo": False, "labelOnBottom": True, "textSize": 13.0, "iconSize": 112.0, "scrollPositionX": 0.0, "scrollPositionY": 0.0, "backgroundImageAlias": alias(pic)}
    spot = lambda x, y: struct.pack(">IIII", x, y, 0xFFFFFFFF, 0xFFFF0000)
    return ds_store([(".", b"bwsp", b"blob", b(window)), (".", b"icvp", b"blob", b(icons)), (".", b"icvl", b"type", b"icnv"), (".", b"pBBk", b"blob", bookmark(pic)), (".", b"vSrn", b"long", struct.pack(">I", 1)),
        (f"{NAME}.app", b"Iloc", b"blob", spot(165, 205)), ("Applications", b"Iloc", b"blob", spot(495, 205)), (".background", b"Iloc", b"blob", spot(165, 900)), (".VolumeIcon.icns", b"Iloc", b"blob", spot(495, 900)), (".DS_Store", b"Iloc", b"blob", spot(330, 900)), (".fseventsd", b"Iloc", b"blob", spot(660, 900))])

def main(app, out):
    if os.path.exists(f"/Volumes/{NAME}"): raise SystemExit(f"Eject the disk called {NAME} first")
    with tempfile.TemporaryDirectory() as d:
        src, rw = os.path.join(d, "src"), os.path.join(d, "rw.dmg")
        os.makedirs(f"{src}/.background"); background(f"{src}/.background/background.tiff")
        run("ditto", app, f"{src}/{NAME}.app"); os.symlink("/Applications", f"{src}/Applications")
        shutil.copy(os.path.join(HERE, "../../src-tauri/icons/icon.icns"), f"{src}/.VolumeIcon.icns")
        mb = int(run("du", "-sm", src).split()[0]) + 40
        run("hdiutil", "create", "-volname", NAME, "-srcfolder", src, "-fs", "HFS+", "-format", "UDRW", "-size", f"{mb}m", rw)
        vol = f"/Volumes/{NAME}"
        run("hdiutil", "attach", rw, "-nobrowse", "-noautoopen", "-mountpoint", vol)
        try:
            open(f"{vol}/.DS_Store", "wb").write(layout(vol))
            if shutil.which("SetFile"): run("SetFile", "-a", "C", vol)
            run("codesign", "--verify", "--deep", "--strict", f"{vol}/{NAME}.app")
            run("sync")
        finally: run("hdiutil", "detach", vol)
        if os.path.exists(out): os.remove(out)
        run("hdiutil", "convert", rw, "-format", "ULFO", "-o", out)
    run("hdiutil", "verify", out); print(out)
if __name__ == "__main__": main(sys.argv[1], sys.argv[2])
