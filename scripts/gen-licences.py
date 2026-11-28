#!/usr/bin/env python3
"""Writes `assets/ui/licences.toml`: what the shipped `oag-game` links or carries, and under
which licence. The LICENCES screen reads that file. `docs/tools/licences.md` is the page.

    scripts/gen-licences.py            rewrite the file
    scripts/gen-licences.py --check    fail when the file is not what this would write
    scripts/gen-licences.py --counts   print the crates per target and write nothing

The crates come from `cargo tree` per target with the features that target's package build
turns on, normal edges only and no proc-macro crates: `cargo metadata`'s own resolve is the
whole workspace's, dev features included, so it names crates the game never links. Licence,
authors and repository come from `cargo metadata`; copyright lines from each crate's own
`LICENSE*`, `COPYING*`, `COPYRIGHT*` and `NOTICE*` files.

The licence texts are `licences/<SPDX id>.txt`. What is linked or carried but is no cargo
dependency (a font, a data set, a ported shader) is `BUNDLED` below, and every other file in
`licences/` has to be named there.
"""

import argparse
import json
import os
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "assets/ui/licences.toml"
TEXTS = ROOT / "licences"
SCHEMA_HEADER = (
    'toml-schema = { location = "https://oag.topaxi.com/mods/schemas/v1/licences.tosd", '
    'version = "1.0.0" }'
)
PROJECT_LICENSE = "MIT OR Apache-2.0"

# Target label -> (the triples its packages build for, the features their build passes with
# `--no-default-features`). `docs/tools/packaging.md`, `scripts/build-apk.sh`,
# `scripts/build-web.sh` and `.github/workflows/release.yml` are what these mirror.
TARGETS = {
    "linux": (["x86_64-unknown-linux-gnu"], "extensions"),
    "windows": (["x86_64-pc-windows-msvc"], "extensions"),
    "macos": (["aarch64-apple-darwin"], "extensions"),
    "android": (["aarch64-linux-android", "x86_64-linux-android"], "android,extensions"),
    "ios": (["aarch64-apple-ios"], ""),
    "web": (["wasm32-unknown-unknown"], "web"),
}

# SPDX id -> the file in `licences/` holding its text, where it is not `<id>.txt`.
TEXT_FILES = {
    "LGPL-2.1-only": "LGPL-2.1",
    "LGPL-2.1-or-later": "LGPL-2.1",
    "LGPL-2.1+": "LGPL-2.1",
    "LLVM-exception": "LLVM-exception",
}
# Texts kept though nothing linked today needs them, so that a dependency under one adds no
# file: the ATRAC3+ decoder is LGPL.
KEPT_TEXTS = {"LGPL-2.1"}

# Crates whose own licence files say more than the SPDX id: their files are shown whole.
VERBATIM = {"ring"}

# What is linked into or carried by the binary that `cargo` does not know about. `notice` is a
# file under the repository root shown whole; `texts` are ids with a file in `licences/`;
# `with` is a crate whose targets it ships on, `only` narrows those.
BUNDLED = [
    {
        "name": "PromptFont",
        "license": "OFL-1.1",
        "copyright": ["Shinmera (Yukari Hafner), https://codeberg.org/shinmera/promptfont"],
        "notice": "licences/PromptFont-OFL.txt",
        "texts": [],
        "with": "oag-ui",
    },
    {
        "name": "SADIE II head-related impulse responses",
        "license": "Apache-2.0",
        "copyright": ["Kearney and Doyle, University of York (Zenodo record 12092466)"],
        "notice": "assets/audio/hrtf/README.md",
        "texts": ["Apache-2.0"],
        "with": "oag-audio",
    },
    {
        "name": "AMD FidelityFX Super Resolution 1 shaders (ported)",
        "license": "MIT",
        "copyright": ["Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved."],
        "notice": "licences/AMD-FidelityFX-MIT.txt",
        "texts": [],
        "with": "oag-post",
    },
    {
        "name": "AMD FidelityFX Super Resolution 3.1 shaders (ported)",
        "license": "MIT",
        "copyright": ["Copyright (C) 2024 Advanced Micro Devices, Inc."],
        "notice": "licences/AMD-FidelityFX-SDK-MIT.txt",
        "texts": [],
        "with": "oag-post",
    },
    {
        "name": "SMAA shaders and lookup textures (ported)",
        "license": "MIT",
        "copyright": [
            "Copyright (C) 2013 Jorge Jimenez, Jose I. Echevarria, Belen Masia, "
            "Fernando Navarro, Diego Gutierrez"
        ],
        "notice": "licences/SMAA-MIT.txt",
        "texts": [],
        "with": "oag-post",
    },
    {
        "name": "PowerVR texture decompressor (ported, PVRTC-II by the Vita3K team)",
        "license": "MIT",
        "copyright": ["Copyright (c) Imagination Technologies Ltd."],
        "notice": "licences/PowerVR-MIT.txt",
        "texts": [],
        "with": "oag-texture",
    },
    {
        "name": "LibAtrac9 (ported into atrac9dec)",
        "license": "MIT",
        "copyright": ["Copyright (c) 2018 Alex Barney"],
        "notice": "licences/LibAtrac9-MIT.txt",
        "texts": [],
        "with": "atrac9dec",
    },
    {
        "name": "SDL_GameControllerDB (carried by gilrs)",
        "license": "Zlib",
        "copyright": ["Copyright (C) 1997-2025 Sam Lantinga <slouken@libsdl.org>"],
        "texts": ["Zlib"],
        "with": "gilrs",
    },
    {
        "name": "Rust standard library",
        "license": "MIT OR Apache-2.0",
        "copyright": ["The Rust Project contributors"],
        "texts": ["MIT", "Apache-2.0"],
        "with": "oag-game",
    },
    {
        "name": "libc++ (shared C++ runtime in the APK)",
        "license": "Apache-2.0 WITH LLVM-exception",
        "copyright": ["The LLVM Project contributors"],
        "texts": ["Apache-2.0", "LLVM-exception"],
        "with": "ctt-astcenc",
        "only": ["android"],
    },
]

LICENSE_FILE = re.compile(r"(?i)^(licen[cs]e|copying|copyright|notice|unlicense)")
# A line that names who holds the copyright: `Copyright` followed by a mark, a year or a name,
# or `©`/`(c)` with a year. The licence texts' own `(c) You must retain` and `COPYRIGHT AND
# PERMISSION NOTICE` are none of these.
COPYRIGHT_LINE = re.compile(
    r"^(?:(?i:copyright)\s*(?:\([cC]\)|©|(?:19|20)\d\d|\[(?:19|20)\d\d\])"
    r"|Copyright\s+(?!and\b|AND\b|Holder|Owner|License|Notice|Law|Statement)[A-Z]"
    r"|(?:©|\([cC]\))\s*(?:(?i:copyright\s+))?(?:19|20)\d\d"
    r"|©\s*[A-Z])"
)
# Placeholders of the licence texts' appendices, which name no one.
BOILERPLATE = re.compile(r"(?i)\[yyyy\]|<year>|\[year\]|name of copyright owner|\{year\}|yyyy")


def run(args):
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True)


def cargo(args):
    """`cargo <args>` offline, fetching the locked crates once if one is missing."""
    command = ["cargo", *args, "--locked", "--offline"]
    done = run(command)
    if done.returncode != 0:
        fetched = run(["cargo", "fetch", "--locked"])
        if fetched.returncode != 0:
            sys.exit(f"cargo fetch --locked failed:\n{fetched.stderr}")
        done = run(command)
    if done.returncode != 0:
        sys.exit(f"{' '.join(command)} failed:\n{done.stderr}")
    return done.stdout


def linked(triple, features):
    """The `(name, version)` of every package `oag-game` links on `triple`."""
    args = [
        "tree",
        "-p",
        "oag-game",
        "--target",
        triple,
        "-e",
        "normal,no-proc-macro",
        "--no-default-features",
        "--prefix",
        "none",
        "--format",
        "{p}",
    ]
    if features:
        args += ["--features", features]
    found = set()
    for line in cargo(args).splitlines():
        parts = line.split()
        if len(parts) >= 2:
            found.add((parts[0], parts[1].lstrip("v")))
    return found


def per_target():
    out = {}
    for label, (triples, features) in TARGETS.items():
        out[label] = set()
        for triple in triples:
            out[label] |= linked(triple, features)
    return out


def metadata():
    packages = json.loads(cargo(["metadata", "--format-version", "1"]))["packages"]
    return {(p["name"], p["version"]): p for p in packages}


def is_ours(package):
    """A workspace crate: this project's own code, listed once as the project."""
    if package["source"] is not None:
        return False
    return not pathlib.Path(package["manifest_path"]).resolve().is_relative_to(ROOT / "vendor")


def licence_files(package):
    directory = pathlib.Path(package["manifest_path"]).parent
    names = {n for n in os.listdir(directory) if LICENSE_FILE.match(n)}
    if package.get("license_file"):
        names.add(package["license_file"])
    return sorted((directory / n for n in names if (directory / n).is_file()), key=lambda p: p.name)


def read(path):
    text = path.read_text(encoding="utf-8", errors="replace")
    return text.replace("\r\n", "\n").replace("\r", "\n").lstrip("\ufeff")


def copyright_lines(files):
    lines = []
    for path in files:
        for raw in read(path).splitlines():
            line = raw.strip().lstrip("#*/;> ").strip()
            if not COPYRIGHT_LINE.match(line) or BOILERPLATE.search(line):
                continue
            line = " ".join(line.split())
            if line not in lines:
                lines.append(line)
    return lines


def ids_of(expression):
    """Every SPDX id an expression names, an exception counted as one."""
    out = []
    for token in re.split(r"\s+(?:OR|AND|WITH)\s+|\s*/\s*|[()]", expression):
        token = token.strip()
        if token and token not in out:
            out.append(token)
    return out


def text_file(spdx):
    return TEXTS / f"{TEXT_FILES.get(spdx, spdx)}.txt"


def crate_component(key, package, targets):
    name, version = key
    expression = package.get("license")
    files = licence_files(package)
    notice = [f for f in files if f.name.upper().startswith("NOTICE") or name in VERBATIM]
    if not expression:
        if not files:
            sys.exit(f"{name} {version} declares no licence and carries no licence file")
        expression = "See the licence file"
        notice = files
        texts = []
    else:
        texts = ids_of(expression)
    holders = copyright_lines(files)
    if not holders:
        authors = package.get("authors") or []
        if authors:
            holders = ["Authors: " + ", ".join(authors)]
    source = (
        package.get("repository")
        or package.get("homepage")
        or f"https://crates.io/crates/{name}/{version}"
    )
    if not holders:
        holders = ["Repository: " + source]
    component = {
        "name": name,
        "version": version,
        "license": expression,
        "copyright": holders,
        "source": source,
        "texts": texts,
        "targets": targets,
    }
    if notice:
        component["notice"] = "\n\n".join(f"{f.name}\n\n{read(f).strip()}" for f in notice)
    return component


def bundled_component(entry, targets_of):
    shipped = targets_of.get(entry["with"], [])
    targets = [t for t in shipped if t in entry.get("only", shipped)]
    if not targets:
        sys.exit(f"BUNDLED {entry['name']!r}: no target links {entry['with']!r}")
    component = {
        "name": entry["name"],
        "version": "",
        "license": entry["license"],
        "copyright": entry["copyright"],
        "source": "",
        "texts": entry["texts"],
        "targets": targets,
    }
    if "notice" in entry:
        path = ROOT / entry["notice"]
        if not path.is_file():
            sys.exit(f"BUNDLED {entry['name']!r}: {entry['notice']} is missing")
        component["notice"] = read(path).strip()
    return component


def check_listed():
    """Every file in `licences/` is a text `BUNDLED` shows or one named by an SPDX id."""
    shown = {e["notice"] for e in BUNDLED if "notice" in e}
    ids = set()
    for entry in BUNDLED:
        ids.update(entry["texts"])
    for path in sorted(TEXTS.iterdir()):
        relative = path.relative_to(ROOT).as_posix()
        if relative in shown or path.stem in KEPT_TEXTS or path.stem in KNOWN_IDS or path.stem in ids:
            continue
        sys.exit(f"{relative} is neither a BUNDLED notice nor an SPDX text: list it in {__file__}")


# The ids a `licences/<id>.txt` may be named by.
KNOWN_IDS = {
    "0BSD",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "BSL-1.0",
    "CC0-1.0",
    "CDLA-Permissive-2.0",
    "ISC",
    "LLVM-exception",
    "MIT",
    "MIT-0",
    "MPL-2.0",
    "Unicode-3.0",
    "Unlicense",
    "Zlib",
}


def toml_string(value):
    return json.dumps(value, ensure_ascii=False).replace("\x7f", "\\u007f")


def toml_block(value):
    """A multi-line literal string; a basic one where the text holds `'''`."""
    value = value.strip("\n") + "\n"
    bad = [c for c in value if (ord(c) < 32 and c not in "\n\t") or ord(c) == 127]
    value = "".join(c for c in value if c not in bad)
    if "'''" not in value:
        return "'''\n" + value + "'''"
    escaped = value.replace("\\", "\\\\").replace('"""', '""\\"')
    return '"""\n' + escaped + '"""'


def toml_array(values):
    return "[" + ", ".join(toml_string(v) for v in values) + "]"


def project_copyright():
    return copyright_lines([ROOT / "LICENSE-MIT"])


def render():
    check_listed()
    sets = per_target()
    packages = metadata()
    everything = set().union(*sets.values())
    targets_of = {
        name: [t for t in TARGETS if any(k[0] == name for k in sets[t])]
        for name in {k[0] for k in everything}
    }

    components = []
    for key in sorted(everything, key=lambda k: (k[0].lower(), k[1])):
        package = packages.get(key)
        if package is None:
            sys.exit(f"cargo metadata has no package {key}")
        if is_ours(package):
            continue
        components.append(crate_component(key, package, [t for t in TARGETS if key in sets[t]]))
    components += [bundled_component(entry, targets_of) for entry in BUNDLED]

    needed = ids_of(PROJECT_LICENSE)
    for component in components:
        needed += [i for i in component["texts"] if i not in needed]
    missing = sorted({f"licences/{text_file(i).name}" for i in needed if not text_file(i).is_file()})
    if missing:
        sys.exit("add the licence text(s): " + ", ".join(missing))

    out = [
        "# Written by scripts/gen-licences.py (just gen-licences); do not edit.",
        "# What the shipped oag-game links or carries, read by the LICENCES screen.",
        "",
        SCHEMA_HEADER,
        "",
        f"targets = {toml_array(list(TARGETS))}",
        "",
        "[project]",
        'name = "OpenAntiGrav"',
        f"license = {toml_string(PROJECT_LICENSE)}",
        f"copyright = {toml_array(project_copyright())}",
        'source = "https://github.com/topaxi/OpenAntiGrav"',
        f"texts = {toml_array(ids_of(PROJECT_LICENSE))}",
    ]
    for component in components:
        out += ["", "[[component]]"]
        out.append(f"name = {toml_string(component['name'])}")
        out.append(f"version = {toml_string(component['version'])}")
        out.append(f"license = {toml_string(component['license'])}")
        out.append(f"copyright = {toml_array(component['copyright'])}")
        out.append(f"source = {toml_string(component['source'])}")
        out.append(f"texts = {toml_array(component['texts'])}")
        out.append(f"targets = {toml_array(component['targets'])}")
        if "notice" in component:
            out.append(f"notice = {toml_block(component['notice'])}")
    out += ["", "[text]"]
    for spdx in sorted(set(needed)):
        out.append(f"{toml_string(spdx)} = {toml_block(read(text_file(spdx)))}")
    return "\n".join(out) + "\n", sets, packages, components


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--counts", action="store_true")
    args = parser.parse_args()
    rendered, sets, packages, components = render()
    if args.counts:
        for label, found in sets.items():
            third = [k for k in found if not is_ours(packages[k])]
            print(f"{label}: {len(third)} third-party crates")
        crates = [c for c in components if c["version"]]
        authors = sum(1 for c in crates if c["copyright"][0].startswith("Authors: "))
        repository = sum(1 for c in crates if c["copyright"][0].startswith("Repository: "))
        print(f"{len(components)} components, {authors + repository} crates without a copyright "
              f"line of their own ({authors} fall back to authors, {repository} to the "
              "repository)")
        return
    if args.check:
        current = OUTPUT.read_text(encoding="utf-8") if OUTPUT.is_file() else ""
        if current != rendered:
            sys.exit(f"{OUTPUT.relative_to(ROOT)} is out of date: run `just gen-licences`")
        print(f"check-licences: {len(components)} components, up to date")
        return
    OUTPUT.write_text(rendered, encoding="utf-8")
    print(f"wrote {OUTPUT.relative_to(ROOT)}: {len(components)} components")


if __name__ == "__main__":
    main()
