#!/usr/bin/env python3
"""Write releases/latest.json, the file KEO Studio reads on GitHub to learn about a new version.

Run it after `release.sh mac` and `release.sh windows`. A computer whose update file is missing is left out."""
import datetime, json, os, re, sys
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
conf = json.load(open("src-tauri/tauri.conf.json")); v = conf["version"]
base = conf["plugins"]["updater"]["endpoints"][0].split("/releases/")[0] + f"/releases/download/v{v}/"
notes = re.search(rf"^## {re.escape(v)}\n(.*?)(?=^## |\Z)", open("CHANGELOG.md").read(), re.M | re.S)
if not notes: raise SystemExit(f"CHANGELOG.md has nothing about {v}")
files = {"darwin-aarch64": f"KEO-Studio-{v}-Mac-update.tar.gz", "windows-x86_64": f"KEO-Studio-{v}-Windows-Setup.exe"}
out = {}
for k, f in files.items():
    if os.path.exists(f"releases/{f}") and os.path.exists(f"releases/{f}.sig"): out[k] = {"url": base + f, "signature": open(f"releases/{f}.sig").read().strip()}
    else: print(f"left out {k}: no signed {f}", file=sys.stderr)
if not out: raise SystemExit("nothing to announce")
json.dump({"version": v, "notes": notes[1].strip(), "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"), "platforms": out}, open("releases/latest.json", "w"), indent=1)
print("releases/latest.json", v, *out)
