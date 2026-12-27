#!/usr/bin/env python3
"""A shader names the program it asks for, and the name has the number Rust gives it.

`mesh_render::encode::programs` numbers the programs (`PROGRAM_OMEGA_SHIP_PAINT`), a row of the
emissive table carries the number, and the shaders compare it. A number written out in a shader is
another program's after a renumbering and still compiles, so:

1. `shaders/modes.wesl` holds a `MODE_` constant for each `PROGRAM_` constant the shaders ask for,
   with the same name and number.
2. No other shader passes `program_in` a number, only those names, and none defines one. `0u` is a
   row with no program and no name of a program.

    scripts/check-program-numbers.py              the check
    scripts/check-program-numbers.py --write      writes `modes.wesl` for the names the shaders use
    scripts/check-program-numbers.py --self-check the check finds what it is for
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROGRAMS = ROOT / "crates/mesh-render/src/mesh_render/encode/programs.rs"
SHADERS = ROOT / "crates/mesh-render/shaders"
MODES = "modes.wesl"

NUMBERED = re.compile(r"\bconst PROGRAM_([A-Z0-9_]+): f32 = (\d+)\.0;")
DEFINED = re.compile(r"^const MODE_([A-Z0-9_]+): u32 = (\d+)u;", re.M)
NAME = re.compile(r"\bMODE_([A-Z0-9_]+)\b")
CALL = re.compile(r"\bprogram_in\(")

HEADER = """\
// The programs a row of the emissive table names (`scale.z`), as `mesh_render::encode` numbers them.
// Written by `scripts/check-program-numbers.py --write`; `just check-program-numbers` holds the two
// together.

"""


def arguments(text, start):
    """The arguments of the call whose opening bracket ends at `start`."""
    depth, begin, found = 1, start, []
    for at in range(start, len(text)):
        depth += {"(": 1, ")": -1}.get(text[at], 0)
        if depth == 0 or (depth == 1 and text[at] == ","):
            found.append(text[begin:at].strip())
            begin = at + 1
        if depth == 0:
            break
    return found


def without_comments(text):
    return re.sub(r"//[^\n]*", "", text)


def problems(programs, shaders):
    """What is wrong, a line each. `shaders` maps a file name to its text."""
    numbers = {name: int(number) for name, number in NUMBERED.findall(programs)}
    modes = {name: int(number) for name, number in DEFINED.findall(shaders.get(MODES, ""))}
    for name, number in modes.items():
        if name not in numbers:
            yield f"{MODES}: MODE_{name} is no program of programs.rs"
        elif numbers[name] != number:
            yield f"{MODES}: MODE_{name} is {number}, programs.rs says {numbers[name]}"
    used = set()
    for file, text in shaders.items():
        if file == MODES:
            continue
        code = without_comments(text)
        used.update(NAME.findall(code))
        if DEFINED.search(code):
            yield f"{file}: defines a MODE_ constant, {MODES} is their place"
        for call in CALL.finditer(code):
            if code[: call.start()].rstrip().endswith("fn"):
                continue
            line = code.count("\n", 0, call.start()) + 1
            for bound in arguments(code, call.end())[1:]:
                if not re.fullmatch(r"MODE_[A-Z0-9_]+|0u", bound):
                    yield f"{file}:{line}: program_in asks for `{bound}`, not for a MODE_ name"
    for name in sorted(used - modes.keys()):
        yield f"MODE_{name} is used and {MODES} has no such name"
    for name in sorted(modes.keys() - used):
        yield f"{MODES}: MODE_{name} is used by no shader"


def read_shaders():
    return {path.name: path.read_text() for path in sorted(SHADERS.glob("*.wesl"))}


def write():
    numbers = {name: int(number) for name, number in NUMBERED.findall(PROGRAMS.read_text())}
    used = set()
    for file, text in read_shaders().items():
        if file != MODES:
            used.update(NAME.findall(without_comments(text)))
    unknown = sorted(used - numbers.keys())
    if unknown:
        sys.exit(f"no program of programs.rs: {', '.join(unknown)}")
    names = sorted(used, key=numbers.get)
    lines = [f"const MODE_{name}: u32 = {numbers[name]}u;\n" for name in names]
    (SHADERS / MODES).write_text(HEADER + "".join(lines))


def self_check():
    programs = "const PROGRAM_PAINT: f32 = 70.0;\nconst PROGRAM_RAMP: f32 = 58.0;\n"
    good = {
        MODES: "const MODE_PAINT: u32 = 70u;\n",
        "a.wesl": "fn f() { if program_in(emissive_scale(e).z, MODE_PAINT, MODE_PAINT) {} }",
    }
    assert not list(problems(programs, good))
    broken = {
        "a number": {"a.wesl": good["a.wesl"].replace("MODE_PAINT)", "58u)")},
        "a stale number in the module": {MODES: "const MODE_PAINT: u32 = 58u;\n"},
        "a name with no program": {MODES: good[MODES] + "const MODE_GONE: u32 = 3u;\n"},
        "a name nobody uses": {MODES: good[MODES] + "const MODE_RAMP: u32 = 58u;\n"},
        "a name the module lacks": {MODES: ""},
        "a name of its own": {"b.wesl": "const MODE_PAINT: u32 = 70u;\n"},
    }
    for what, change in broken.items():
        assert list(problems(programs, good | change)), f"{what} was not found"
    commented = good | {"b.wesl": "// program_in(row.z, 58u, 58u)\n"}
    assert not list(problems(programs, commented)), "a comment was read as code"
    print("check-program-numbers: the self-check found every fault it plants")


def main():
    if "--self-check" in sys.argv:
        return self_check()
    if "--write" in sys.argv:
        write()
    found = list(problems(PROGRAMS.read_text(), read_shaders()))
    if found:
        print("\n".join(found))
        sys.exit(f"check-program-numbers: {len(found)} disagreement(s) between the shaders and programs.rs")
    count = len(DEFINED.findall((SHADERS / MODES).read_text()))
    print(f"OK: the shaders name {count} programs, each with its number in programs.rs")
    return None


if __name__ == "__main__":
    main()
