#!/usr/bin/env python3
"""Translate every AGSL file of paf-themes on its own (with the prelude as known) and report what fails."""
import sys, glob, os, re
sys.path.insert(0, os.path.dirname(__file__))
import agsl2rs as T
ROOT = os.path.expanduser("~/Projects/paf-themes/core/ui-components/porsche-design-system/global/src/main/resources/agsl")
pre = open(f"{ROOT}/shader/agsl_prelude.agsl").read()
def resolve(text):
    return re.sub(r"\{\{([A-Za-z0-9_.]+)\}\}", lambda m: "1.0" if "AGSL" not in m.group(1) else "", text)
ok = bad = 0
errs = {}
for f in sorted(glob.glob(f"{ROOT}/*/*.agsl")):
    name = os.path.relpath(f, ROOT)
    if name.startswith("shader/agsl_prelude"): continue
    try:
        text = resolve(open(f).read())
        unit, items, consts = T.translate_program([("prelude", pre), (name, text)])
        T.emit_funcs(unit, items, {name: "main_x"})
        ok += 1
    except T.Err as e:
        bad += 1
        errs[name] = str(e)
    except Exception as e:
        bad += 1
        errs[name] = f"{type(e).__name__}: {e}"
print(ok, "ok", bad, "failed")
for n, e in errs.items():
    print(" ", n, "->", e[:150])
