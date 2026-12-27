#!/usr/bin/env python3
"""Writes `assets/ui/licences.toml`: what the shipped `oag-game` links or carries, and under
which licence. The LICENCES screen reads that file. `docs/tools/licences.md` is the page.

    scripts/gen-licences.py            rewrite the file
    scripts/gen-licences.py --check    fail when the file is not what this would write
    scripts/gen-licences.py --counts   print the crates per target and write nothing

The crates come from `cargo tree` per target with the features that target's package build
turns on, normal edges only and no proc-macro crates: `cargo metadata`'s own resolve is the
whole workspace's, dev features included, so it names crates the game never links. Licence,
authors and repository come from `cargo metadata`. Every licence, copyright, notice and
third-party file a crate ships, those beside the code it vendors included, is reproduced as
it is (`own_files`): a BSD, ISC or MIT licence asks for its own words and holders, not a
standard text's.

`licences/<SPDX id>.txt` stands in where a crate ships no file with that licence. What is linked or carried but is no cargo
dependency (a font, a data set, a ported shader) is `BUNDLED` below, and every other file in
`licences/` has to be named there.
"""

import argparse
import hashlib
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
    'toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/licences.tosd", '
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
}
# A text kept though nothing linked today needs it, so that a dependency under it adds no
# file.
KEPT_TEXTS = {"LGPL-2.1"}

# Licences that ask the recipient be told where the exact source is: their source address is
# the version's own page.
SOURCE_OFFERED = ("MPL", "LGPL", "EPL", "CDDL")

# What is linked into or carried by the binary that `cargo` does not know about. `notice` is a
# file under the repository root shown whole; `texts` are ids with a file in `licences/`;
# `with` is a crate whose targets it ships on, `only` narrows those.
BUNDLED = [
    {
        "name": "FFmpeg 9.1 (libavcodec, libavutil)",
        "license": "LGPL-2.1-or-later",
        "copyright": ["Copyright (c) the FFmpeg developers, https://ffmpeg.org"],
        "notice": "licences/FFmpeg-NOTICE.txt",
        "texts": ["LGPL-2.1-or-later"],
        # Linked from the tarball `oag-avcodec`'s build script pins; the targets
        # that depend on it are the ones that link it.
        "with": "oag-avcodec",
    },
    {
        "name": "PromptFont",
        "license": "OFL-1.1",
        "copyright": ["Shinmera (Yukari Hafner), https://codeberg.org/shinmera/promptfont"],
        "notice": "licences/PromptFont-OFL.txt",
        "texts": [],
        "with": "oag-ui",
    },
    {
        "name": "SADIE II HRTF",
        "license": "Apache-2.0",
        "copyright": ["Kearney and Doyle, University of York (Zenodo record 12092466)"],
        "notice": "assets/audio/hrtf/README.md",
        "texts": ["Apache-2.0"],
        "with": "oag-audio",
    },
    {
        "name": "Unbounded",
        "license": "OFL-1.1",
        "copyright": ["The Unbounded Project Authors, https://github.com/googlefonts/unbounded"],
        "notice": "licences/Unbounded-OFL.txt",
        "texts": [],
        "with": "oag-game",
    },
    {
        "name": "FSR 1 (AMD, ported)",
        "license": "MIT",
        "copyright": ["Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved."],
        "notice": "licences/AMD-FidelityFX-MIT.txt",
        "texts": [],
        "with": "oag-post",
    },
    {
        "name": "FSR 3.1 (AMD)",
        "license": "MIT",
        "copyright": ["Copyright (C) 2024 Advanced Micro Devices, Inc."],
        "notice": "licences/AMD-FidelityFX-SDK-MIT.txt",
        "texts": [],
        "with": "oag-post",
    },
    {
        "name": "SMAA (ported)",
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
        "name": "LibAtrac9",
        "license": "MIT",
        "copyright": ["Copyright (c) 2018 Alex Barney"],
        "notice": "licences/LibAtrac9-MIT.txt",
        "texts": [],
        "with": "atrac9dec",
    },
    {
        # In the AppImage, for a system without it (`scripts/build-appimage.sh`).
        "name": "PipeWire client library",
        "license": "MIT",
        "copyright": ["Copyright (c) 2018 Wim Taymans"],
        "notice": "licences/PipeWire-MIT.txt",
        "texts": [],
        "with": "oag-game",
        "only": ["linux"],
    },
    {
        # In the AppImage beside it, likewise.
        "name": "X11 and keyboard client libraries",
        "license": "MIT",
        "copyright": ["The X.Org, XCB and xkbcommon authors named in the notice"],
        "notice": "licences/X11-client-libraries-NOTICE.txt",
        "texts": [],
        "with": "oag-game",
        "only": ["linux"],
    },
    {
        "name": "SDL controller DB",
        "license": "Zlib",
        "copyright": ["Copyright (C) 1997-2025 Sam Lantinga <slouken@libsdl.org>"],
        "texts": ["Zlib"],
        "with": "gilrs",
    },
    {
        "name": "Rust std library",
        "license": "MIT OR Apache-2.0",
        "copyright": ["The Rust Project contributors"],
        "texts": ["MIT", "Apache-2.0"],
        "with": "oag-game",
    },
    {
        "name": "wasi-libc (web)",
        "license": "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT",
        "copyright": ["The wasi-libc contributors, https://github.com/WebAssembly/wasi-libc"],
        "notice": "licences/wasi-libc-NOTICE.txt",
        "texts": ["Apache-2.0", "LLVM-exception"],
        # Linked into the web's `oag_av.wasm` (`scripts/build-web-avcodec.sh`).
        "with": "oag-avcodec",
        "only": ["web"],
    },
    {
        "name": "compiler-rt builtins (web)",
        "license": "Apache-2.0 WITH LLVM-exception",
        "copyright": ["The LLVM Project contributors"],
        "texts": ["Apache-2.0", "LLVM-exception"],
        "with": "oag-avcodec",
        "only": ["web"],
    },
    {
        "name": "libc++",
        "license": "Apache-2.0 WITH LLVM-exception",
        "copyright": ["The LLVM Project contributors"],
        "texts": ["Apache-2.0", "LLVM-exception"],
        "with": "ctt-astcenc",
        "only": ["android"],
    },
]

LICENSE_FILE = re.compile(r"(?i)^(licen[cs]e|copying|copyright|notice|unlicense|third.?party|patents)")
# Directories of a package whose files are not compiled into anything.
NOT_SHIPPED = {"assets", "autotests", "benches", "examples", "target", "tests"}
# `(package, file)`: the other side of an either-or licence, not the one taken.
NOT_TAKEN = {
    ("zstd-sys", "zstd/COPYING"),  # zstd is offered under BSD or GPL-2.0: taken under BSD.
}
# Copyleft terms a package's own metadata does not name but a file compiled into it does:
# `wayland-protocols-plasma` says MIT and generates its bindings from KDE's protocol files.
COPYLEFT = re.compile(r"SPDX-License-Identifier:\s*((?:LGPL|GPL|AGPL|MPL)[-.0-9A-Za-z+]*)")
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


def protocol_notices(package):
    """The `<copyright>` blocks of the protocol XML a package generates code from, joined, and
    the copyleft ids they name."""
    directory = pathlib.Path(package["manifest_path"]).parent
    blocks, copyleft = [], []
    for path in sorted(directory.rglob("*.xml")):
        if NOT_SHIPPED.intersection(path.relative_to(directory).parts[:-1]):
            continue
        for block in re.findall(r"(?s)<copyright>(.*?)</copyright>", read(path)):
            block = block.replace("<![CDATA[", "").replace("]]>", "")
            block = "\n".join(line.strip() for line in block.strip().splitlines())
            if block not in blocks:
                blocks.append(block)
            copyleft += [i for i in COPYLEFT.findall(block) if i not in copyleft]
    return "\n\n".join(blocks), copyleft


def own_files(package):
    """Every licence file of a package as `(path inside it, path)`: its own, and those beside
    code it vendors."""
    directory = pathlib.Path(package["manifest_path"]).parent
    found = {}
    for path in directory.rglob("*"):
        relative = path.relative_to(directory)
        if (
            path.is_file()
            and (LICENSE_FILE.match(path.name) or path.parent.name == "LICENSES")
            and (package["name"], relative.as_posix()) not in NOT_TAKEN
            and path.suffix not in (".rs", ".py", ".json", ".toml", ".sh")
            and not NOT_SHIPPED.intersection(relative.parts[:-1])
        ):
            found[relative.as_posix()] = path
    if package.get("license_file"):
        named = directory / package["license_file"]
        if named.is_file():
            found[package["license_file"]] = named
    return sorted(found.items())


def read(path):
    text = path.read_text(encoding="utf-8", errors="replace")
    return text.replace("\r\n", "\n").replace("\r", "\n").lstrip("\ufeff")


def letters(text):
    """A text's letters and digits without its copyright lines, to compare two licences by."""
    kept = [
        line
        for line in text.splitlines()
        if not re.match(r"(?i)\s*(copyright\b|\(c\)\s|©|all rights reserved)", line)
    ]
    return re.sub(r"[^a-z0-9]+", "", "".join(kept).lower())


def says(text, spdx):
    """Whether `text` holds the licence `spdx` names, by a stretch from its middle."""
    path = text_file(spdx)
    if not path.is_file():
        return False
    standard = letters(read(path))
    start = len(standard) // 5
    return standard[start : start + 200] in letters(text)


def is_plain_apache(text):
    """The Apache 2.0 licence and nothing more, whatever its appendix names: shown once as the
    standard text, with the holder in the component's copyright lines."""

    def body(value):
        terms = re.split(r"(?i)appendix:\s*how to apply", value)[0]
        return re.sub(r"[^a-z0-9]+", "", terms.lower()).removesuffix("endoftermsandconditions")

    return body(text) == body(read(text_file("Apache-2.0")))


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


def crate_component(key, package, targets, files_shown):
    name, version = key
    expression = package.get("license")
    files = own_files(package)
    if not expression:
        if not files:
            sys.exit(f"{name} {version} declares no licence and carries no licence file")
        expression = "See the licence file"
    protocols, copyleft = protocol_notices(package)
    if copyleft:
        # Parentheses only where the manifest's own expression offers a choice.
        offered = f"({expression})" if " OR " in expression or "/" in expression else expression
        expression = " AND ".join([offered, *copyleft])
    ids = [] if expression == "See the licence file" else ids_of(expression)

    texts = []
    contents = []
    for relative, path in files:
        content = read(path).strip()
        contents.append(content)
        if is_plain_apache(content):
            shown = "Apache-2.0"
        else:
            digest = hashlib.sha1(" ".join(content.split()).encode()).hexdigest()[:10]
            shown = files_shown.setdefault(digest, (f"{relative}#{digest}", content))[0]
        if shown not in texts:
            texts.append(shown)
    if protocols:
        digest = hashlib.sha1(" ".join(protocols.split()).encode()).hexdigest()[:10]
        notices = (f"protocol copyright notices#{digest}", protocols)
        texts.append(files_shown.setdefault(digest, notices)[0])
    # A licence the crate ships no file of: every one of an `AND` expression, and one of the
    # alternatives otherwise.
    covered = [i for i in ids if i in texts or any(says(c, i) for c in contents)]
    if " AND " in expression or not covered:
        texts += [i for i in ids if i not in covered and i not in texts]

    holders = copyright_lines([path for _, path in files])
    if not holders:
        authors = package.get("authors") or []
        if authors:
            holders = ["Authors: " + ", ".join(authors)]
    source = (
        package.get("repository")
        or package.get("homepage")
        or f"https://crates.io/crates/{name}/{version}"
    )
    if any(family in expression for family in SOURCE_OFFERED):
        source = f"https://crates.io/crates/{name}/{version}"
    if not holders:
        holders = ["Repository: " + source]
    return {
        "name": name,
        "version": version,
        "license": expression,
        "copyright": holders,
        "source": source,
        "texts": texts,
        "targets": targets,
    }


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


def check_listed(named):
    """Every file in `licences/` is a `BUNDLED` notice, the text of an id some component's
    licence names, or one of `KEPT_TEXTS`."""
    shown = {e["notice"] for e in BUNDLED if "notice" in e}
    texts = {text_file(spdx).name for spdx in named}
    texts |= {f"{kept}.txt" for kept in KEPT_TEXTS}
    for path in sorted(TEXTS.iterdir()):
        if path.relative_to(ROOT).as_posix() not in shown and path.name not in texts:
            sys.exit(
                f"licences/{path.name} is neither a BUNDLED notice nor the text of a listed "
                "licence: remove it or list it"
            )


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
    sets = per_target()
    packages = metadata()
    everything = set().union(*sets.values())
    targets_of = {
        name: [t for t in TARGETS if any(k[0] == name for k in sets[t])]
        for name in {k[0] for k in everything}
    }

    components = []
    # The digest of a crate's own licence file -> its key in `[text]` and its content.
    files_shown = {}
    for key in sorted(everything, key=lambda k: (k[0].lower(), k[1])):
        package = packages.get(key)
        if package is None:
            sys.exit(f"cargo metadata has no package {key}")
        if is_ours(package):
            continue
        targets = [t for t in TARGETS if key in sets[t]]
        components.append(crate_component(key, package, targets, files_shown))
    components += [bundled_component(entry, targets_of) for entry in BUNDLED]

    needed = ids_of(PROJECT_LICENSE)
    for component in components:
        needed += [i for i in component["texts"] if "#" not in i and i not in needed]
    missing = sorted({f"licences/{text_file(i).name}" for i in needed if not text_file(i).is_file()})
    if missing:
        sys.exit("add the licence text(s): " + ", ".join(missing))
    named = list(needed)
    for component in components:
        named += ids_of(component["license"])
    check_listed(named)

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
    for key, content in sorted(files_shown.values()):
        out.append(f"{toml_string(key)} = {toml_block(content)}")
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
