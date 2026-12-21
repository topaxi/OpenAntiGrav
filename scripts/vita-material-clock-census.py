#!/usr/bin/env python3
"""Census of the two clocked 2048 material families read off the USSE listing.

    python3 scripts/vita-material-clock-census.py <data.psarc> [...]

Counts, per source, the programs that carry each law (docs/formats/2048-material-params.md,
"The scanline sheet" and "The flipbook"):

- `fc02_effects_uscroll_scanlines_emissive`: vertex programs declaring `TimeScaler` that add
  `-time * TimeScaler` to the first pair's v, in the secondary form (mov, mad, add) or the inline
  form of the vertex-lit lightmapped permutations.
- `fc07_lambert_alpha_uvanim_5x5colume`: fragment programs declaring `frameRate` whose secondary
  program is `frc`-based stepping, listed by shape.
"""

import importlib.util
import os
import re
import sys
from collections import Counter

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


vg = load("vita_gxp", "vita-gxp.py")
vu = load("vita_usse", "vita-usse.py")


def listing(program, block):
    return [vu.decode(w, block == "secondary").text or "" for w in program.words(block)]


def uscroll(program):
    secondary, primary = listing(program, "secondary"), listing(program, "primary")
    mad = [re.match(r"mad\.f32 sa(\d+)\.-y, i0\.-y, -sa(\d+)\.-x, i0\.-0", t) for t in secondary]
    mad = [m for m in mad if m]
    add = [re.match(r"add\.f32 pa(\d+)\.-y, pa\1\.-y, sa(\d+)\.-y", t) for t in primary]
    add = [m for m in add if m]
    if len(mad) == 1 and len(add) == 1 and mad[0].group(1) == add[0].group(2):
        return "secondary form"
    ors = [re.match(r"or\.u32 pa0, sa(\d+), #0x0", t) for t in primary]
    ors = [m for m in ors if m]
    inline = [re.match(r"mad\.f32 pa(\d+)\.-y, pa0\.-x, -sa(\d+)\.-x, pa\1\.-y", t) for t in primary]
    inline = [m for m in inline if m]
    if len(ors) == 1 and len(inline) == 1 and int(ors[0].group(1)) == int(inline[0].group(2)) + 1:
        return "inline form"
    return "NOT THE LAW"


def flipbook(program):
    secondary = listing(program, "secondary")
    frc = sum(t.startswith("frc.f32") for t in secondary)
    return "frc stepping" if frc == 1 and len(secondary) == 8 else "NOT THE LAW"


def main(sources):
    counts = Counter()
    for source in sources:
        for family, stage_fragment, name, law in (
            ("fc02_Effects_UScroll_Scanlines", False, "TimeScaler", uscroll),
            ("fc07_Lambert_Alpha_UVAnim", True, "frameRate", flipbook),
        ):
            for _label, program, _at in vg.walk(f"{source}:{family}"):
                if isinstance(program, vg.Broken) or program.fragment != stage_fragment:
                    continue
                if name not in [p.name for p in program.parameters]:
                    continue
                counts[(family, law(program))] += 1
    for (family, verdict), n in sorted(counts.items()):
        print(f"{family}: {verdict}: {n}")


if __name__ == "__main__":
    main(sys.argv[1:])
