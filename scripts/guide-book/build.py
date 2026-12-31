#!/usr/bin/env python3
"""Makes the guide book from what the app knows: docs/guide-book.md, docs/shortcuts.md and one PDF each for Mac and Windows, in docs/ and in releases/.

  build.py data.json          data.json is what data.js returns inside a running KEO Studio page.
Pictures come from docs/pictures/book/<chapter id>.jpg."""
import json, re, subprocess, sys, html, pathlib
root = pathlib.Path(__file__).resolve().parents[2]; here = pathlib.Path(__file__).parent
d = json.load(open(sys.argv[1])); version = re.search(r'^version = "([^"]+)"', (root / "Cargo.toml").read_text(), re.M).group(1)
pics = root / "docs/pictures/book"; keys = {k["id"]: k for k in d["keys"]}
CAPTIONS = {"start": "The opening screen: start a project, import one from another device, use a template or open a recent one.", "timeline": "The timeline, with a transition between two clips and the playhead above them.", "place": "Under Layers: ready places for a layer, and ready split screens.", "text": "Ready styles on the left, everything about the letters on the right.", "captions": "Automatic captions, in the language's own letters or in English letters.", "sound": "Music, sound effects and ambience, four in a row. The round button plays one.", "look": "Effects are four in a row and move when you point at them.", "move": "Camera moves show what they do before you use them.", "people": "Everything about the picture itself is under AI on the right, free and on your computer.", "export": "Export a video, a GIF or only the sound, or switch to Project to go on on another device.", "app": "The timeline beside the player, for a vertical video.", "connect": "KEO MCP: turn it on, choose your AI app and follow its steps.", "help": "Ask KEO looks at your project and says what is wrong.", "keys": "Click any key in this window to change it."}
def say(s, on):
    def key(i): k = keys.get(i); return k[on][0] if k and k[on] else (f"“{k['name']}”" if k else i)
    s = re.sub(r"\{(\w+)\}", lambda m: key(m.group(1)), s)
    if on == "windows":
        s = s.replace("⌃⌘Space on a Mac or Win and .", "the Windows key and .").replace(" on Windows.", ".") if "⌃⌘Space" in s else s
        s = s.replace("⌘ and turn", "Ctrl and turn").replace("⌘", "Ctrl").replace("⇧ ", "Shift ").replace("⇧", "Shift+").replace("⌥ ", "Alt ").replace("⌥", "Alt").replace("↩", "Enter")
    return s
panel = lambda t: t["name"].endswith(" panel")
def markdown():
    o = ["# KEO Studio guide book", "", f"For version {version}. This is the same guide as under Help in the app, and what Ask KEO answers from. Keys are written for the Mac; on Windows use Ctrl for ⌘, Shift for ⇧ and Alt for ⌥. As a PDF: [Mac](KEO-Studio-Guide-Book-Mac.pdf), [Windows](KEO-Studio-Guide-Book-Windows.pdf).", ""]
    slug = lambda s: re.sub(r"[^a-z0-9 -]", "", s.lower()).replace(" ", "-")
    for i, c in enumerate(d["chapters"], 1): o.append(f"{i}. [{c['title']}](#{slug(str(i) + ' ' + c['title'])})")
    n = len(d["chapters"]) + 1; o += [f"{n}. [Mouse, trackpad and keys](#{n}-mouse-trackpad-and-keys)", ""]
    for i, c in enumerate(d["chapters"], 1):
        o += [f"## {i} {c['title']}", "", c["about"], ""]
        if (pics / f"{c['id']}.jpg").exists(): o += [f"![{CAPTIONS.get(c['id'], c['title'])}](pictures/book/{c['id']}.jpg)", ""]
        for t in c["topics"]:
            o += [f"### {t['name']}", "", say(t["what"], "mac"), ""]
            if t["where"]: o += [f"*{t['where']}*", ""]
            if t["steps"]: o += [f"{j}. {say(s, 'mac')}" for j, s in enumerate(t["steps"], 1)] + [""]
    o += [f"## {n} Mouse, trackpad and keys", ""]
    for name, rows in d["places"]: o += [f"### {name}", "", "| | |", "|---|---|"] + [f"| **{a}** | {b} |" for a, b in rows] + [""]
    o += ["All keys: [Keyboard shortcuts](shortcuts.md)", ""]
    (root / "docs/guide-book.md").write_text("\n".join(o))
def shortcuts():
    o = ["# Keyboard shortcuts", "", 'Every one of these can be changed: press the keyboard button at the top right of KEO Studio, click a key, and press the new combination. "Reset all" brings these back.', ""]
    for g in dict.fromkeys(k["group"] for k in d["keys"]):
        o += [f"## {g}", "", "| Command | Mac | Windows |", "|---|---|---|"] + [f"| {k['name']} | {' or '.join('`' + x + '`' for x in k['mac']) or '–'} | {' or '.join('`' + x + '`' for x in k['windows']) or '–'} |" for k in d["keys"] if k["group"] == g] + [""]
    for name, rows in d["places"]: o += [f"## {name}", "", "| | |", "|---|---|"] + [f"| **{a}** | {b} |" for a, b in rows] + [""]
    (root / "docs/shortcuts.md").write_text("\n".join(o))
def pdf(on, tmp):
    pics = tmp / "pictures"; pics.mkdir(exist_ok=True)
    for f in (root / "docs/pictures/book").glob("*.jpg"): subprocess.run(["sips", "--resampleWidth", "1200", str(f), "--out", str(pics / f.name)], capture_output=True, check=True)
    e = html.escape; name = "Mac" if on == "mac" else "Windows"
    chapters = []
    for i, c in enumerate(d["chapters"], 1):
        chapters.append({"n": i, "id": c["id"], "title": c["title"], "about": c["about"], "pic": f"file://{pics}/{c['id']}.jpg" if (pics / f"{c['id']}.jpg").exists() else None, "cap": say(CAPTIONS.get(c["id"], ""), on),
            "blocks": [{"name": t["name"], "html": f"<h3>{e(t['name'])}</h3><p>{e(say(t['what'], on))}</p>" + (f"<p class=where>{e(t['where'])}</p>" if t["where"] else "") + ("<ol>" + "".join(f"<li>{e(say(s, on))}</li>" for s in t["steps"]) + "</ol>" if t["steps"] else "")} for t in c["topics"]]})
    rows = lambda l: "<table>" + "".join(f"<tr><th>{a}</th><td>{b}</td></tr>" for a, b in l) + "</table>"
    blocks = [{"name": n, "html": f"<h3>{e(n)}</h3>" + rows([(e(say(a, on)), e(say(b, on))) for a, b in r])} for n, r in d["places"]]
    for g in dict.fromkeys(k["group"] for k in d["keys"]):
        l = [k for k in d["keys"] if k["group"] == g and k[on]]
        for part in range(0, len(l), 16): blocks.append({"name": None if part else g, "html": f"<h3>{e(g)}{' (continued)' if part else ''}</h3>" + rows([(" ".join(f"<kbd>{e(x)}</kbd>" for x in k[on][:2]), e(k["name"])) for k in l[part:part + 16]])})
    chapters.append({"n": len(chapters) + 1, "id": "keys", "title": "Mouse, trackpad and keys", "about": "Every key can be changed: press the keyboard button at the top right.", "pic": f"file://{pics}/keys.jpg" if (pics / "keys.jpg").exists() else None, "cap": CAPTIONS["keys"], "blocks": blocks})
    t = (here / "page.html").read_text().replace("/*DATA*/", json.dumps({"chapters": chapters, "version": version, "system": name, "logo": f"file://{root}/ui/public/logo.png", "cover": f"file://{pics}/cover.jpg", "peak": f"file://{here}/peak.jpg"}, ensure_ascii=False))
    f = tmp / f"book-{on}.html"; f.write_text(t); (root / "releases").mkdir(exist_ok=True); out = root / f"releases/KEO-Studio-Guide-Book-{name}.pdf"
    print(name, subprocess.run([str(tmp / "pdf"), str(f), str(out)], capture_output=True, text=True, timeout=170).stdout.strip())
markdown(); shortcuts()
import tempfile
tmp = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else pathlib.Path(tempfile.mkdtemp()); tmp.mkdir(exist_ok=True)
subprocess.run(["swiftc", "-O", str(here / "pdf.swift"), "-o", str(tmp / "pdf")], check=True)
pdf("mac", tmp); pdf("windows", tmp)
import shutil
for f in (root / "releases").glob("KEO-Studio-Guide-Book-*.pdf"): shutil.copy(f, root / "docs" / f.name)
