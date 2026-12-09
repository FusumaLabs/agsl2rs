#!/usr/bin/env python3
"""Find, for every AGSL file that has a `main`, the helper files it needs (by trying and adding the provider)."""
import sys, glob, os, re
sys.path.insert(0, os.path.dirname(__file__))
import agsl2rs as T
ROOT = os.path.expanduser("~/Projects/paf-themes/core/ui-components/porsche-design-system/global/src/main/resources/agsl")
VALUES = {"EXPEDITION_SURGE_PERIOD": "9.0", "EXPEDITION_SURGE_LENGTH": "3.2", "LUNAR_SURGE_PERIOD": "9.0",
          "LUNAR_SURGE_LENGTH": "3.2", "JEDI_WAVE_PERIOD": "10.0", "JEDI_HOLO_STAGGER": "0.5", "JEDI_HOLO_SECONDS": "2.0",
          "BLADE_SURGE_START": "5.6", "BLADE_SURGE_PERIOD": "7.0", "BLADE_SURGE_LENGTH": "1.3",
          "DUNE_STORM_PERIOD": "10.0", "DUNE_STORM_LENGTH": "6.5", "CYBERPUNK_SURGE_PERIOD": "5.0",
          "CYBERPUNK_SURGE_START": "3.7", "TurboTransformTiming.CYCLE": "30.0", "TurboTransformTiming.TO_ROBOT": "6.0",
          "TurboTransformTiming.TO_CAR": "20.0", "TurboTransformTiming.CHANGE": "3.0", "TurboTransformTiming.ROBOT": "0.0",
          "MissionSScreenTiming.BURN_FROM": "10.0", "MissionSScreenTiming.REDRAW_FROM": "16.0",
          "MissionSScreenTiming.LAP": "1.3", "MissionSScreenTiming.STAGGER": "0.9", "MissionSScreenTiming.GHOST": "0.3",
          "MissionSRegions.MAX": "12", "TurboTransformRegions.MAX": "12"}

INLINE = {"SYNTHWAVE_WAVE_AGSL": "synthwave/synthwave_wave.agsl"}
def read(path):
    t = open(f"{ROOT}/{path}").read()
    for k, f in INLINE.items():
        t = t.replace("{{" + k + "}}", open(f"{ROOT}/{f}").read())
    t = re.sub(r"^\{\{[A-Z_]+_AGSL\}\}\s*$", "", t, flags=re.M)
    return re.sub(r"\{\{([A-Za-z0-9_.]+)\}\}", lambda m: VALUES[m.group(1)], t)

FILES = sorted(os.path.relpath(f, ROOT) for f in glob.glob(f"{ROOT}/*/*.agsl"))
TEXT = {f: read(f) for f in FILES}
MAINS = [f for f in FILES if re.search(r"\bmain\s*\(\s*float2", TEXT[f]) and f != "synthwave/synthwave_wave.agsl"]
DEFS = {}
for f in FILES:
    for m in re.finditer(r"^(?:const\s+)?(?:float|half|int|bool|void|float[234]|half[234]|float[234]x[234])\s+(\w+)\s*(?:\(|=)", TEXT[f], re.M):
        DEFS.setdefault(m.group(1), []).append(f)

def provider(name, main):
    cands = [f for f in DEFS.get(name, []) if f != main and f not in MAINS]
    d = os.path.dirname(main)
    for pref in (lambda f: os.path.dirname(f) == d, lambda f: f.startswith("weather"), lambda f: f.startswith("shader")):
        c = [f for f in cands if pref(f)]
        if c:
            return c[0]
    return cands[0] if cands else None

EXTRA = {"cyberpunk/cyberpunk_backdrop.agsl": "const float STREET = 0.44;\n", "cyberpunk/skyline_bake.agsl": "const float STREET = 0.44;\n"}
DEFINES = {"expedition/gommage_body.agsl": {"BACKDROP_R": "0.05", "BACKDROP_G": "0.04", "BACKDROP_B": "0.04"}, "lunar/lunar_gommage.agsl": {"BACKDROP_R": "0.05", "BACKDROP_G": "0.04", "BACKDROP_B": "0.04"}, "supermario/pixel.agsl": {"LAYER_VALUE": "2.0"}, "minecraft/minecraft.agsl": {"LAYER_VALUE": "2.0"}}
PRE = open(f"{ROOT}/shader/agsl_prelude.agsl").read()
def text_of(f, main):
    t = TEXT[f]
    for k, v in DEFINES.get(main, {}).items():
        t = re.sub(r"\b%s\b" % k, v, t)
    return t

def compose(main, defines=None):
    have = [main]
    for _ in range(40):
        try:
            extra = [("extra", EXTRA[main])] if main in EXTRA else []
            unit, items, consts = T.translate_program([("prelude", PRE)] + extra + [(f, text_of(f, main)) for f in have])
            T.emit_funcs(unit, items, {})
            return have, None
        except T.Err as e:
            m = re.search(r"unknown (?:function|name) (\w+)", str(e))
            if not m:
                return have, str(e)
            p = provider(m.group(1), main)
            if not p or p in have:
                return have, str(e)
            have.insert(0, p)
    return have, "too deep"

if __name__ == "__main__":
    good = 0
    for m in MAINS:
        have, err = compose(m)
        if err:
            print("FAIL", m, [os.path.basename(h) for h in have], err[:130])
        else:
            good += 1
            print("ok  ", m, [os.path.basename(h) for h in have if h != m])
    print(good, "of", len(MAINS))
