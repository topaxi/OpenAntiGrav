#!/usr/bin/env python3
"""Writes `assets/ui/licences.toml`: what the shipped `oag-game` links or carries, and under
which licence; and one file for each console port (`CONSOLES`). The LICENCES screen reads the
file of the build it is in. `docs/tools/licences.md` is the page.

    scripts/gen-licences.py            rewrite the files
    scripts/gen-licences.py --check    fail when a file is not what this would write; a port
                                       whose dependencies are not fetched is skipped, said so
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
import tomllib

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


# The console ports, each a cargo workspace of its own that nothing in the main build reaches.
# `exclude` is what the port's build script patches out of the crates `cargo tree` still names.
CONSOLES = {
    "psp": {
        "directory": "ports/psp",
        "package": "psp-race",
        "triple": "mipsel-sony-psp",
        "output": ROOT / "assets/ui/licences-psp.toml",
        # `ports/psp/build-race.sh` builds `zip` without its zstd codec.
        "exclude": {"zstd", "zstd-safe", "zstd-sys"},
    },
    "3ds": {
        "directory": "ports/n3ds",
        "package": "n3ds-app",
        "triple": "armv6k-nintendo-3ds",
        "output": ROOT / "assets/ui/licences-3ds.toml",
        "exclude": set(),
    },
}

# What cargo does not know about in a console port's binary. The keys are `BUNDLED`'s; `with`
# names a crate the port links.
CONSOLE_BUNDLED = {
    "psp": [
        {
            "name": "libunwind (LLVM)",
            "license": "Apache-2.0 WITH LLVM-exception",
            "copyright": ["The LLVM Project contributors"],
            "texts": ["Apache-2.0", "LLVM-exception"],
            "with": "psp",
        },
    ],
    "3ds": [
        {
            "name": "libctru",
            "license": "Zlib",
            "copyright": ["The libctru contributors, https://github.com/devkitPro/libctru"],
            "notice": "licences/libctru-NOTICE.txt",
            "texts": [],
            "with": "ctru-sys",
        },
        {
            "name": "citro3d",
            "license": "Zlib",
            "copyright": ["Copyright (C) 2014-2018 fincs"],
            "notice": "licences/citro3d-NOTICE.txt",
            "texts": [],
            "with": "citro3d-sys",
        },
        {
            "name": "newlib",
            "license": "See the licence file",
            "copyright": ["The newlib contributors, https://github.com/devkitPro/newlib"],
            "notice": "licences/newlib-COPYING.txt",
            "texts": [],
            "with": "ctru-sys",
        },
        {
            "name": "devkitARM start-up code (crtls)",
            "license": "MPL-2.0",
            "copyright": ["https://github.com/devkitPro/devkitarm-crtls"],
            "texts": ["MPL-2.0"],
            "with": "ctru-sys",
        },
        {
            "name": "GCC runtime (libgcc and start files)",
            "license": "GPL-3.0-or-later WITH GCC-exception-3.1",
            "copyright": ["The Free Software Foundation, Inc., https://gcc.gnu.org"],
            "texts": ["GPL-3.0-or-later", "GCC-exception-3.1"],
            "with": "ctru-sys",
        },
    ],
}
# What a console port's own build of `std` links that `cargo tree` does not name, from the
# toolchain's `rust-src`. Both ports link `core`.
for port, carrier in (("psp", "psp"), ("3ds", "ctru-sys")):
    CONSOLE_BUNDLED[port] += [
        {
            "name": "compiler_builtins",
            "license": "MIT AND Apache-2.0 WITH LLVM-exception AND (MIT OR Apache-2.0)",
            "copyright": ["The compiler-builtins contributors, https://github.com/rust-lang/compiler-builtins"],
            "notice": "licences/compiler-builtins-LICENSE.txt",
            "texts": [],
            "with": carrier,
        },
        {
            "name": "rustc-demangle",
            "license": "MIT OR Apache-2.0",
            "copyright": ["Copyright (c) 2014 Alex Crichton"],
            "notice": "licences/rustc-demangle-MIT.txt",
            "texts": ["Apache-2.0"],
            "with": carrier,
        },
    ]
# The desktop `BUNDLED` entries a console port carries too, where the named crate is linked.
CONSOLE_SHARES = ["PromptFont", "Rust std library"]
# Unbounded is the launcher's lettering, so a port carries it where its program draws one.
LAUNCHER = "shell::launcher"
# What a port's `Rust std library` and `Unbounded` entries hang from, in place of `oag-game`.
CONSOLE_CARRIER = {"oag-game": "oag-ui-screens"}

# What `cargo` says when a dependency of a port is not on this machine.
UNFETCHED = ("--offline", "offline mode", "failed to download", "failed to get", "no matching package")


class Unfetched(Exception):
    pass


def run(args, cwd=ROOT):
    return subprocess.run(args, cwd=cwd, capture_output=True, text=True)


def port_cargo(directory, args):
    """`cargo <args>` offline in a port's workspace, leaving its `Cargo.lock` as it was."""
    lock = ROOT / directory / "Cargo.lock"
    before = lock.read_bytes()
    try:
        done = run(["cargo", *args, "--offline"], cwd=ROOT / directory)
    finally:
        if lock.read_bytes() != before:
            lock.write_bytes(before)
    if done.returncode != 0:
        if any(said in done.stderr for said in UNFETCHED):
            raise Unfetched(next((l for l in done.stderr.splitlines() if l.strip()), "not fetched"))
        sys.exit(f"cargo {' '.join(args)} in {directory} failed:\n{done.stderr}")
    return done.stdout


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


TREE = ["-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}"]


def packages_named(tree):
    found = set()
    for line in tree.splitlines():
        parts = line.split()
        if len(parts) >= 2:
            found.add((parts[0], parts[1].lstrip("v")))
    return found


def linked(triple, features):
    """The `(name, version)` of every package `oag-game` links on `triple`."""
    args = ["tree", "-p", "oag-game", "--target", triple, "--no-default-features", *TREE]
    if features:
        args += ["--features", features]
    return packages_named(cargo(args))


def per_target():
    out = {}
    for label, (triples, features) in TARGETS.items():
        out[label] = set()
        for triple in triples:
            out[label] |= linked(triple, features)
    return out


def shared_with(label):
    """The `BUNDLED` names the port `label` carries too."""
    sources = (ROOT / CONSOLES[label]["directory"]).glob("*/src/**/*.rs")
    draws_a_launcher = any(LAUNCHER in read(path) for path in sources)
    return CONSOLE_SHARES + (["Unbounded"] if draws_a_launcher else [])


def console_linked(label):
    """The `(name, version)` of every package the port `label` links."""
    port = CONSOLES[label]
    tree = port_cargo(
        port["directory"], ["tree", "-p", port["package"], "--target", port["triple"], *TREE]
    )
    return {key for key in packages_named(tree) if key[0] not in port["exclude"]}


def metadata(port=None):
    args = ["metadata", "--format-version", "1"]
    out = cargo(args) if port is None else port_cargo(port["directory"], args)
    packages = json.loads(out)["packages"]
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


def bundled_component(entry, targets_of, carrier=None):
    with_ = (carrier or {}).get(entry["with"], entry["with"])
    shipped = targets_of.get(with_, [])
    targets = [t for t in shipped if t in entry.get("only", shipped)]
    if not targets:
        sys.exit(f"BUNDLED {entry['name']!r}: no target links {with_!r}")
    component = {
        "name": entry["name"],
        "version": "",
        "license": entry["license"],
        "copyright": entry["copyright"],
        "source": entry.get("source", ""),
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
    """Every file in `licences/` is a bundled notice, the text of an id some component's
    licence names, or one of `KEPT_TEXTS`."""
    every = BUNDLED + [e for entries in CONSOLE_BUNDLED.values() for e in entries]
    shown = {e["notice"] for e in every if "notice" in e}
    # A port's entries are named here whether or not its dependencies are fetched.
    named = named + [
        i for e in every for i in e["texts"] + ids_of(e["license"]) if e not in BUNDLED
    ]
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


def render(label=None):
    """The list of the desktop builds, or of the console port `label`."""
    if label is None:
        labels = list(TARGETS)
        sets = per_target()
        packages = metadata()
        bundled, carrier = BUNDLED, None
        header = "# What the shipped oag-game links or carries, read by the LICENCES screen."
    else:
        labels = [label]
        sets = {label: console_linked(label)}
        packages = metadata(CONSOLES[label])
        shared = shared_with(label)
        shares = [e for e in BUNDLED if e["name"] in shared]
        bundled, carrier = shares + CONSOLE_BUNDLED[label], CONSOLE_CARRIER
        header = f"# What the {label} port links or carries, read by its LICENCES screen."
    everything = set().union(*sets.values())
    targets_of = {
        name: [t for t in labels if any(k[0] == name for k in sets[t])]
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
        targets = [t for t in labels if key in sets[t]]
        components.append(crate_component(key, package, targets, files_shown))
    components += [bundled_component(entry, targets_of, carrier) for entry in bundled]

    needed = ids_of(PROJECT_LICENSE)
    for component in components:
        needed += [i for i in component["texts"] if "#" not in i and i not in needed]
    missing = sorted({f"licences/{text_file(i).name}" for i in needed if not text_file(i).is_file()})
    if missing:
        sys.exit("add the licence text(s): " + ", ".join(missing))
    named = list(needed)
    for component in components:
        named += ids_of(component["license"])
    # A port's own list names no file of the desktop's alone, so only the desktop's is held to
    # every file in `licences/`.
    if label is None:
        check_listed(named)

    out = [
        "# Written by scripts/gen-licences.py (just gen-licences); do not edit.",
        header,
        "",
        SCHEMA_HEADER,
        "",
        f"targets = {toml_array(labels)}",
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


def counts(sets, packages, components):
    for label, found in sets.items():
        third = [k for k in found if not is_ours(packages[k])]
        print(f"{label}: {len(third)} third-party crates")
    crates = [c for c in components if c["version"]]
    authors = sum(1 for c in crates if c["copyright"][0].startswith("Authors: "))
    repository = sum(1 for c in crates if c["copyright"][0].startswith("Repository: "))
    print(f"{len(components)} components, {authors + repository} crates without a copyright "
          f"line of their own ({authors} fall back to authors, {repository} to the "
          "repository)")


def handout(label, data):
    """The `LICENCES.txt` a release of the port `label` carries beside its program."""
    out = [f"Licences of what the {label} build of OpenAntiGrav links or carries.", ""]
    for component in [data["project"], *data["component"]]:
        name = " ".join(filter(None, [component["name"], component.get("version")]))
        out += ["=" * 72, name, f"Licence: {component['license']}"]
        out += component.get("copyright", [])
        out.append(f"Source: {component['source']}")
        if component.get("texts"):
            out.append(f"Licence texts (below): {', '.join(component['texts'])}")
        if component.get("notice"):
            out += ["", component["notice"].strip("\n")]
        out.append("")
    for key, text in data["text"].items():
        out += ["=" * 72, f"Licence text: {key}", "", text.strip("\n"), ""]
    return "\n".join(out)


def write_handouts(directory):
    for label, port in CONSOLES.items():
        with port["output"].open("rb") as file:
            data = tomllib.load(file)
        path = directory / label / "LICENCES.txt"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(handout(label, data), encoding="utf-8")
        print(f"wrote {path}")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--counts", action="store_true")
    mode.add_argument(
        "--files",
        type=pathlib.Path,
        nargs="?",
        const=ROOT / "target/licences",
        metavar="DIR",
        help="write each console's LICENCES.txt for a release archive (default: target/licences)",
    )
    args = parser.parse_args()
    if args.files:
        write_handouts(args.files)
        return
    for label in [None, *CONSOLES]:
        output = OUTPUT if label is None else CONSOLES[label]["output"]
        name = output.relative_to(ROOT)
        try:
            rendered, sets, packages, components = render(label)
        except Unfetched as why:
            if args.check:
                print(f"check-licences: {name} skipped: {why}")
                continue
            sys.exit(f"{name}: {why}\nfetch the port's dependencies: `cargo fetch` in "
                     f"{CONSOLES[label]['directory']}")
        if args.counts:
            counts(sets, packages, components)
        elif args.check:
            current = output.read_text(encoding="utf-8") if output.is_file() else ""
            if current != rendered:
                sys.exit(f"{name} is out of date: run `just gen-licences`")
            print(f"check-licences: {name}: {len(components)} components, up to date")
        else:
            output.write_text(rendered, encoding="utf-8")
            print(f"wrote {name}: {len(components)} components")


if __name__ == "__main__":
    main()
