#!/usr/bin/env python3
"""Writes licences/THIRD-PARTY.txt: the licences of everything that is inside the packaged app.
With --check, only says whether the file is up to date."""
import glob, json, os, subprocess, sys

os.chdir(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT = "licences/THIRD-PARTY.txt"

names = set()
for target in ["aarch64-apple-darwin", "x86_64-apple-darwin"]:
    tree = subprocess.run(["cargo", "tree", "--locked", "-e", "normal", "--target", target, "--prefix", "none",
                           "-f", "{p}"], check=True, capture_output=True, text=True).stdout
    names |= {tuple(line.split()[:2]) for line in tree.splitlines() if line}
packages = json.loads(subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1"], check=True,
                                     capture_output=True, text=True).stdout)["packages"]

texts, listed = {}, []
for package in sorted(packages, key=lambda p: (p["name"], p["version"])):
    if package["name"] == "tunnelhand" or (package["name"], "v" + package["version"]) not in names:
        continue
    listed.append(f"{package['name']} {package['version']} ({package['license'] or 'see its files'})"
                  + (f", {package['repository']}" if package["repository"] else ""))
    folder = os.path.dirname(package["manifest_path"])
    for path in sorted(glob.glob(f"{glob.escape(folder)}/*")):
        if os.path.isfile(path) and os.path.basename(path).upper().startswith(
                ("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT")):
            text = open(path, errors="replace").read().strip()
            texts.setdefault(text, []).append(f"{package['name']} {package['version']}")

for name, path in [("Lucide icons", "src/icons/LICENSE"), ("Inter", "src/fonts/Inter-LICENSE.txt"),
                   ("Geist", "src/fonts/Geist-LICENSE.txt")]:
    texts.setdefault(open(path).read().strip(), []).append(name)

line = "\n\n" + "-" * 80 + "\n\n"
whole = ("Tunnelhand is built from the work of others. Each part and its licence:\n\n"
         "Lucide icons (ISC), https://lucide.dev\nInter (OFL-1.1), https://rsms.me/inter\n"
         "Geist (OFL-1.1), https://vercel.com/font\n" + "\n".join(listed) + line
         + line.join(f"{', '.join(who)}:\n\n{text}" for text, who in texts.items()) + "\n")
if "--check" in sys.argv:
    if not os.path.exists(OUT) or open(OUT).read() != whole:
        sys.exit(f"{OUT} is out of date: run scripts/licences.py")
else:
    open(OUT, "w").write(whole)
    print(f"{OUT}: {len(listed)} crates, {len(texts)} texts")
