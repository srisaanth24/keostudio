#!/usr/bin/env python3
"""Collects the licences of every library inside KEO Studio into src-tauri/licenses/Libraries.txt (and the Windows copy)."""
import collections, glob, json, os, re, subprocess
R = os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."); os.chdir(R)
libs = {}
for t in ("aarch64-apple-darwin", "x86_64-pc-windows-gnullvm"):
    m = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", t])); by = {p["id"]: p for p in m["packages"]}; nodes = {n["id"]: n for n in m["resolve"]["nodes"]}
    todo, seen = [p["id"] for p in m["packages"] if p["name"] in ("keo-studio", "keo-studio-app", "keo-desktop") or "src-tauri" in p["manifest_path"]], set()
    while todo:
        i = todo.pop()
        if i in seen: continue
        seen.add(i); todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    for i in seen:
        p = by[i]
        if p["source"] or "third_party" in p["manifest_path"]: libs[f'{p["name"]} {p["version"]}'] = (p["license"] or "see below", os.path.dirname(p["manifest_path"]), p["authors"])
for n in json.load(open("ui/package.json"))["dependencies"]:
    d = f"ui/node_modules/{n}"; p = json.load(open(d + "/package.json")); libs[f'{n} {p["version"]}'] = (p.get("license", "see below"), d, [])
texts = collections.defaultdict(list)
for k, (_, d, _) in sorted(libs.items()):
    for f in sorted(glob.glob(d + "/*")):
        if re.match(r"(licen[sc]e|copying|notice|copyright|unlicense)", os.path.basename(f), re.I) and os.path.isfile(f):
            t = re.sub(r"[ \t]+\n", "\n", open(f, errors="replace").read().replace("\r", "")).strip()
            if t: texts[t].append(k)
out = ["Open-source libraries inside KEO Studio. Each belongs to its makers and is used under its own licence.", "usvg is included with one correction of our own: letters with vowel signs keep their full width.", ""]
out += [f"{k}  ({l}){'  ' + ', '.join(re.sub(r' *<.*?>', '', a) for a in au[:4]) if au else ''}" for k, (l, _, au) in sorted(libs.items(), key=lambda x: x[0].lower())]
for t, ks in sorted(texts.items(), key=lambda x: (-len(x[1]), x[1][0])): out += ["", "=" * 72, "For: " + ", ".join(ks), "=" * 72, "", t]
for f in ("src-tauri/licenses/Libraries.txt", "src-tauri/licenses-windows/Libraries.txt"): open(f, "w").write("\n".join(out) + "\n")
print(len(libs), "libraries,", len(texts), "texts,", os.path.getsize("src-tauri/licenses/Libraries.txt") // 1024, "KB")
