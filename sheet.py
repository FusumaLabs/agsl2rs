#!/usr/bin/env python3
"""sheet.py THEME [TIME] [COLS] [SRC]: render every effect of a theme on the CPU into /private/tmp/sheet_THEME.png."""
import os, subprocess, sys
sys.path.insert(0, os.path.dirname(__file__))
import spec as S
theme = sys.argv[1]
time = sys.argv[2] if len(sys.argv) > 2 else "3.0"
cols = sys.argv[3] if len(sys.argv) > 3 else "3"
src = sys.argv[4] if len(sys.argv) > 4 else "neon_city"
chains = []
for p in [q for q in S.THEMES[theme]["programs"] if q["kind"] != "lib"]:
    for v in p.get("variants") or [None]:
        i = (v or {}).get("id", p["id"])
        chains.append(i if p["kind"] == "gen" else f"{src}|{i}")
root = os.environ.get("PIXSHADE_DIR", os.path.expanduser("~/Projects/pixshade-themes"))
ppm = f"/tmp/sheet_{theme}.ppm"
r = subprocess.run(["cargo", "run", "-q", "--release", "--example", "sheet", "--", ppm, cols, "400", "225", time] + chains, cwd=root)
if r.returncode == 0:
    subprocess.run([sys.executable, os.path.join(os.path.dirname(__file__), "ppm2png.py"), ppm, f"/private/tmp/sheet_{theme}.png"])
    print(chains)
