#!/usr/bin/env python3
"""Census of the clocked 2048 material families read off the USSE listing.

    python3 scripts/vita-material-clock-census.py <data.psarc> [...]

Counts, per source, the programs that carry each law (docs/formats/2048-material-params.md,
"The scanline sheet" and "The flipbook"):

- `fc02_effects_uscroll_scanlines_emissive`: vertex programs declaring `TimeScaler` that add
  `-time * TimeScaler` to the first pair's v, in the secondary form (mov, mad, add) or the inline
  form of the vertex-lit lightmapped permutations.
- `fc07_lambert_alpha_uvanim_5x5colume`: fragment programs declaring `frameRate` whose secondary
  program is `frc`-based stepping, listed by shape.
- **The vertex clocks** ("The vertex clocks"): every vertex program of the families in `CLOCKED`
  that declares `time` is run symbolically, and the terms of its outputs that carry `time` are
  counted per family. The even output word of a pair is `u`, the odd one `v`. `CLOCKED` is every
  family read; the two `speed_multipliaer` ones are wired by `glow::scroll_of`.

A source is a `.psarc`; pass the base package and both DLC packages for the whole corpus.
"""

import importlib.util
import os
import re
import struct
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


LANES = "xyzw"
CLOCKED = (
    "fc01_effects_vscroll_emissive_alpha", "fc01_effects_vscroll_emissive_alpha_glow",
    "cf_startbeam_glow", "fc01_emissive_simple_uscroll", "mr_uvanim_em_alpha",
    "mr_uvanim_em_glow", "jd_uvanim_emissivealphamultiply", "mr_uvanimdiffusealphaemissive",
    "animating_traffic_cheaper", "outerstripeseffect", "scanlinetext", "aimi_text",
    "dc_hologramsigns", "dc_hologramstars", "fc02_effects_vscroll_emissive_alpha_vertexcol",
    "fc02_effects_vscroll_colour_emissive_alpha",
    "fc02_effects_uscroll_vscroll_colour_emissive_alpha",
    "fc01_effects_vscroll_emissive", "fc06_effects_vscroll_emissive_alpha",
    "cf_laserrail_cap", "cf_blimplights_anim", "jd_landinglights", "cf_offset_animated_lights",
    "animlights", "cf_chenghou_sign", "cf_chenghou_sign_2uv", "sign_emissive_glow2uv",
    "nr_twinblend", "mr_2nduvanimdiffuseemissive", "mr_waterfall", "2uv_offset_lights",
)


def plus(a, b):
    out = dict(a)
    for k, v in b.items():
        out[k] = out.get(k, 0) + v
    return {k: v for k, v in out.items() if v}


def times(a, b):
    out = {}
    for k, v in a.items():
        for j, w in b.items():
            m = tuple(sorted(k + j))
            out[m] = out.get(m, 0) + v * w
    return {k: v for k, v in out.items() if v}


def atom(name):
    return {(name,): 1}


def const(c):
    return {(): c} if c else {}


def operand(text, mem, lane):
    """The value lane `lane` of a source operand reads; `.-x` is x placed in lane 1."""
    neg = text.startswith("-")
    text = text[1:] if neg else text
    m = re.match(r"^([a-z]+)(\d+)(?:\.([-xyzw01]+))?$", text)
    if text.startswith("#"):
        value = const(int(text[1:], 16))
    elif not m:
        value = atom(f"{text}@{lane}")
    else:
        bank, n, swizzle = m.group(1), int(m.group(2)), m.group(3)
        c = LANES[lane] if swizzle is None else swizzle[lane if lane < len(swizzle) else 0]
        if c in "01":
            value = const(float(c))
        elif c == "-":
            value = atom("?")
        else:
            word = n + LANES.index(c)
            value = mem.get((bank, word), atom(f"{bank}{word}"))
    return times(value, const(-1)) if neg else value


def step(text, mem):
    """Runs one listed instruction over `mem`, a map of register word to a polynomial."""
    text = text.split(";")[0].strip()
    parts = text.split(None, 1)
    if len(parts) < 2 or parts[0] in ("phase", "nop", "spec", "kill"):
        return
    op, operands = parts[0], [o.strip() for o in parts[1].split(",")]
    d = re.match(r"^([a-z]+)(\d+)(?:\.([-xyzw]+))?$", operands[0])
    if not d:
        return
    bank, n, mask = d.group(1), int(d.group(2)), d.group(3)
    lanes = [(0, 0)] if mask is None else [
        (i, LANES.index(c)) for i, c in enumerate(mask) if c != "-"
    ]
    out = {}
    base = op.split(".")[0]
    half = ".f16" in op[len(base):][:4]
    for lane, comp in lanes:
        src = [operand(x, mem, lane) for x in operands[1:]]
        ty = op[len(base) + 1:]
        if base == "mul" and ty == "f32":
            value = times(src[0], src[1])
        elif base == "add" and ty == "f32":
            value = plus(src[0], src[1])
        elif base == "mad" and ty == "f32":
            value = plus(times(src[0], src[1]), src[2])
        elif base == "mov":
            value = src[-1]
        elif op == "pck.f32.f32":
            first = lane < len(operands[1].split(".")[-1])
            value = operand(operands[1 if first else 2], mem, lane)
        elif base == "or" and src[1] == {}:
            value = src[0]
        else:
            value = atom(f"{op}@{operands[0]}.{comp}")
        # An f16 destination packs two components to a word.
        out[(bank, n + (comp // 2 if half else comp))] = (
            atom(f"{op}@{operands[0]}.{comp}") if half else value
        )
    mem.update(out)


def clock_terms(program):
    """The `(axis, term)` pairs of a vertex program's outputs that carry `time`."""
    mem = {}
    for q in program.parameters:
        bank = {"attribute": "pa", "uniform": "sa"}.get(q.kind())
        for i in range(max(q.components, 1)) if bank else ():
            name = q.name if q.components <= 1 else f"{q.name}.{LANES[i]}"
            mem[(bank, q.resource + i)] = atom(name)
    # A literal record names a word of the default buffer, which starts where container 19 says
    # (docs/formats/gxp.md, "The literal record resolved").
    base = 0
    for i in range(program.container_count):
        index, start = struct.unpack_from("<HxxH", program.raw, program.container_offset + 8 * i)
        if index == 19:
            base = start
    for i in range(program.literal_count):
        word, bits = struct.unpack_from("<II", program.raw, program.literal_offset + 8 * i)
        value = struct.unpack("<f", struct.pack("<I", bits))[0]
        mem[("sa", base + word)] = const(value) if abs(value) < 1e9 else atom(f"lit{word}")
    for block in ("secondary", "primary"):
        for text in listing(program, block):
            step(text or "nop", mem)
    terms = set()
    for (bank, n), value in mem.items():
        if bank != "o":
            continue
        for key, factor in value.items():
            if "time" in key or "time1" in key:
                term = "*".join(key) if factor == 1 else f"{factor:g}*{'*'.join(key)}"
                terms.add(("u" if n % 2 == 0 else "v", term))
    return tuple(sorted(terms))


def vertex_clocks(sources):
    counts = Counter()
    for source in sources:
        for family in CLOCKED:
            for _label, program, _at in vg.walk(f"{source}:/{family}.rcsmaterial"):
                if isinstance(program, vg.Broken) or program.fragment:
                    continue
                # `time1` is authored, not written by the engine: a fixed offset.
                if not {"time", "time1"} & {p.name for p in program.parameters}:
                    continue
                counts[(family, clock_terms(program))] += 1
    for (family, terms), n in sorted(counts.items()):
        print(f"{family}: {terms or 'no time in any output'}: {n}")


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
    vertex_clocks(sources)


if __name__ == "__main__":
    main(sys.argv[1:])
