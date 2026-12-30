#!/usr/bin/env python3
"""Fails when a console program links something its licence list does not name.

    check-link-licences.py psp|3ds PROGRAM.elf PROGRAM.map

Rust is linked as one object after link-time optimisation, so the Rust half is read from the
crate names in the program's symbols. The C half is read from the objects and archives the
link map names. A crate whose code was all inlined leaves no symbol, which is why
`gen-licences.py` lists what `cargo tree` reaches and this only checks what arrived
(`docs/tools/licences.md`, "On the consoles").
"""

import pathlib
import re
import shutil
import subprocess
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent

# What `Rust std library` covers: the crates of its own source tree.
STANDARD = {"core", "alloc", "std", "std_detect", "panic_abort", "panic_unwind", "unwind", "__rustc"}
# A crate whose library is not named as its package is.
LIBRARIES = {"ctru": "ctru-rs"}
# A C++ namespace in the symbols, and what carries it.
NAMESPACES = {"libunwind": "libunwind (LLVM)", "MemPool": "libctru", "MemBlock": "libctru"}
# An archive or object of the link, by file name, and the component it is part of.
FILES = {
    r"lib(c|m|sysbase)\.a": "newlib",
    r"libgcc\.a": "GCC runtime (libgcc and start files)",
    r"crt(begin|end|i|n)\.o": "GCC runtime (libgcc and start files)",
    r"3dsx_crt0\.o": "devkitARM start-up code (crtls)",
    r"libctru\.a": "libctru",
    r"libcitro3d\.a": "citro3d",
}


def nm():
    found = shutil.which("llvm-nm") or shutil.which("arm-none-eabi-nm")
    if found:
        return found
    sysroot = subprocess.run(["rustc", "--print", "sysroot"], capture_output=True, text=True).stdout
    for path in pathlib.Path(sysroot.strip()).glob("lib/rustlib/*/bin/llvm-nm"):
        return str(path)
    sys.exit("check-link-licences: no llvm-nm (rustup component add llvm-tools)")


def ours():
    """The crate names of this repository's own packages."""
    names = set()
    for manifest in [*ROOT.glob("crates/*/Cargo.toml"), *ROOT.glob("ports/**/Cargo.toml")]:
        if "target" in manifest.relative_to(ROOT).parts:
            continue
        package = tomllib.loads(manifest.read_text(encoding="utf-8")).get("package")
        if package:
            programs = tomllib.loads(manifest.read_text(encoding="utf-8")).get("bin", [])
            for named in [package, *programs]:
                names.add(named["name"].replace("-", "_"))
    return names


# A module no program may link: the `psp` crate's debug print carries a font whose origin
# nothing states, which no list entry can cover (`docs/tools/licences.md`).
REFUSED = {"3psp5debug": "psp::debug, and with it the MSX font"}


def crates(symbols):
    """The crate roots and C++ namespaces named by a symbol table."""
    found = {}
    for line in symbols.splitlines():
        name = line.split(None, 2)[-1]
        if name.startswith("_R"):
            for match in re.finditer(r"Cs[0-9A-Za-z]+_(\d+)_?", name):
                crate = name[match.end() : match.end() + int(match.group(1))]
                if re.fullmatch(r"[A-Za-z_]\w*", crate):
                    found.setdefault(crate, name)
        elif match := re.match(r"_ZN(\d+)", name):
            space = name[match.end() : match.end() + int(match.group(1))]
            if space in NAMESPACES:
                found.setdefault(space, name)
    return found


def linked_files(text):
    """The file names of every archive and object a link map takes code or data from."""
    # GNU ld lists what it threw away first.
    text = text.split("Linker script and memory map")[-1]
    found = set()
    for match in re.finditer(r"(/[^\s:()]+\.(?:a|rlib|o))(?![\w.])", text):
        found.add(match.group(1).rsplit("/", 1)[-1])
    return found


def missing(listed, symbols, map_text):
    """One line per thing linked that `listed` does not name."""
    own = ours()
    out = []

    def need(component, why):
        if component not in listed:
            out.append(f"{component}: not listed ({why})")

    def crate(name, why):
        if name in own:
            return
        if name in STANDARD or name.startswith("rustc_std_workspace_"):
            need("Rust std library", why)
        elif name in NAMESPACES:
            need(NAMESPACES[name], why)
        else:
            package = LIBRARIES.get(name, name)
            need(next((n for n in listed if n.replace("-", "_") == package), package), why)

    for mangled, what in REFUSED.items():
        if mangled in symbols:
            out.append(f"{what}: linked, print with the port's own screen")
    for name, symbol in sorted(crates(symbols).items()):
        crate(name, f"symbol {symbol[:120]}")
    for file in sorted(linked_files(map_text)):
        if file.endswith(".rlib"):
            crate(re.sub(r"^lib(\w+?)-[0-9a-f]+\.rlib$", r"\1", file), f"{file} in the map")
        elif component := next((c for p, c in FILES.items() if re.fullmatch(p, file)), None):
            need(component, f"{file} in the map")
        elif not file.endswith(".rcgu.o"):
            out.append(f"{file}: in the map, and nothing says whose it is")
    return out


def main():
    if len(sys.argv) != 4 or sys.argv[1] not in ("psp", "3ds"):
        sys.exit(__doc__)
    port, elf, map_path = sys.argv[1:]
    data = tomllib.loads((ROOT / f"assets/ui/licences-{port}.toml").read_text(encoding="utf-8"))
    listed = {component["name"] for component in data["component"]}
    symbols = subprocess.run(
        [nm(), "--defined-only", elf], capture_output=True, text=True, check=True
    ).stdout
    if not symbols:
        sys.exit(f"check-link-licences: {elf} has no symbols")
    out = missing(listed, symbols, pathlib.Path(map_path).read_text(errors="replace"))
    if out:
        print(f"check-link-licences: {elf} links what licences-{port}.toml does not name:")
        print("\n".join(out))
        sys.exit(1)
    print(f"check-link-licences: {port}: {pathlib.Path(elf).name} links nothing unlisted")


if __name__ == "__main__":
    main()
