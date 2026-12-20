#!/usr/bin/env python3
"""A ratchet on wgpu coupling: which crates depend on it, and how often each names it.

The engine is to get its own render interface. Until it does, this stops the
amount of code that would have to move behind it from growing
(docs/architecture/workspace-layout.md, "Dependency rules").

Two rules, both keyed on `BASELINE`, a frozen count per crate:

- **Dependency.** Only a crate with a row may declare a dependency on wgpu (or a
  `wgpu-*` crate) in any table of its manifest, and never under another name.
- **Count.** A crate's references to wgpu may not exceed its row, and a crate
  with no row has a ceiling of zero. A count below its row fails too: lower the
  row, or the slack is new coupling nobody sees. A row is never raised.

What counts, in every `.rs` file of a workspace crate (src, tests, examples,
build.rs alike; a test left on wgpu has to move with the code), with comments
and string literals dropped:

- each `wgpu::` path outside a `use` statement;
- each name a `use` statement takes from wgpu (`{A, B}` is two, so merging or
  splitting imports does not change the count);
- each later bare mention of such a name in the same file, so importing a type
  does not hide its uses.

- **Zero paths.** The scene-construction half of `oag-mesh` (`ZERO_PATHS`) names wgpu
  nowhere, whatever its crate's ceiling leaves over: a reference there is plain data
  reaching for the GPU (ADR-0123, decision 1), and `mesh_render/` lowers it instead.

Refused outright, since each would let code name wgpu uncounted: a glob import
from wgpu, renaming or importing the crate itself (`use wgpu as x`,
`extern crate`, `use other_crate::wgpu`) and any `pub use` of wgpu.

It is a proxy, not a type check: a method call on a wgpu value, or a local
`type` alias of a wgpu type, adds nothing.

Run: `just check-wgpu-reach` (no build). `--table` prints the measured counts,
`--selftest` breaks each rule on made-up input.
"""

from __future__ import annotations

import importlib.util
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

BASELINE: dict[str, int] = {
    "oag-post": 2747,
    "oag-mesh": 2479,
    "oag-game": 1785,
    "oag-fx": 1261,
    "oag-render": 855,
    "oag-raceplay": 819,
    "oag-gpu": 577,
    "oag-present": 241,
    "oag-view": 155,
}


# Paths (relative to the repository root, a directory with a trailing slash) that hold no
# wgpu reference at all, whatever their crate's ceiling leaves over.
ZERO_PATHS: tuple[str, ...] = ("crates/mesh/src/mesh/", "crates/mesh/src/mesh.rs")


def _token_pattern() -> re.Pattern[str]:
    """`affected.py`'s Rust line-comment, string and char literal pattern."""
    spec = importlib.util.spec_from_file_location("oag_affected", ROOT / "scripts" / "affected.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module.TOKEN


TOKEN = _token_pattern()
LITERAL_OR_COMMENT = re.compile(TOKEN.pattern + r"|/\*", TOKEN.flags)
BLOCK_EDGE = re.compile(r"/\*|\*/")

USE = re.compile(r"(\bpub\b(?:\s*\([^)]*\))?\s*)?\buse\b([^;]*);")
PATH = re.compile(r"\bwgpu\s*::")
EXTERN = re.compile(r"\bextern\s+crate\s+wgpu\b")
# A wgpu path inside a `use` tree, up to its end or its brace group.
IMPORT = re.compile(r"\bwgpu\b(?:\s*::\s*(?:r#)?\w+)*(\s*::\s*(?=[{*]))?")
LEAF = re.compile(r"(\*|\b\w+)(?:\s+as\s+(\w+))?(?!\w)(?!\s*::)")


def code_only(source: str) -> str:
    """Rust source with comments and string and char literals blanked."""
    out: list[str] = []
    at = 0
    while found := LITERAL_OR_COMMENT.search(source, at):
        out.append(source[at : found.start()])
        out.append(" ")
        at = found.end()
        if found.group(0) == "/*":
            depth = 1
            while depth and (edge := BLOCK_EDGE.search(source, at)):
                depth += 1 if edge.group(0) == "/*" else -1
                at = edge.end()
            if depth:
                at = len(source)
    out.append(source[at:])
    return "".join(out)


def braced(text: str, start: int) -> str:
    """The inside of the brace group opening at `text[start]`."""
    depth = 0
    for i in range(start, len(text)):
        depth += {"{": 1, "}": -1}.get(text[i], 0)
        if depth == 0:
            return text[start + 1 : i]
    return text[start + 1 :]


def imports(tree: str) -> tuple[int, set[str], list[str]]:
    """(names taken from wgpu, the bindings they make, refusals) for one `use` tree."""
    count = 0
    bound: set[str] = set()
    refused: list[str] = []
    for found in IMPORT.finditer(tree):
        rest = tree[found.end() :].lstrip()
        if found.group(1) is not None:
            if rest.startswith("*"):
                leaves = [("*", "")]
            else:
                leaves = LEAF.findall(braced(rest, 0))
        else:
            path = re.sub(r"\s", "", found.group(0))
            alias = re.match(r"as\s+(\w+)", rest)
            last = path.split("::")[-1]
            leaves = [(last, alias.group(1) if alias else "")]
        owner = re.sub(r"\s", "", found.group(0)).rstrip(":").split("::")[-1]
        for name, alias in leaves:
            count += 1
            if name == "*":
                refused.append("glob import from wgpu")
                continue
            if name == "self":
                name = owner
            if name == "wgpu":
                refused.append("imports or renames the wgpu crate itself")
                continue
            if alias != "_":
                bound.add(alias or name)
    return count, bound, refused


def measure(source: str) -> tuple[int, list[str]]:
    """(wgpu references, refusals) in one file."""
    code = code_only(source)
    if "wgpu" not in code:
        return 0, []
    count = 0
    bound: set[str] = set()
    refused: list[str] = []
    for found in USE.finditer(code):
        taken, names, why = imports(found.group(2))
        count += taken
        bound |= names
        refused += why
        if found.group(1) and re.search(r"\bwgpu\b", found.group(2)):
            refused.append("`pub use` of wgpu")
    body = USE.sub(" ", code)
    if EXTERN.search(body):
        refused.append("`extern crate wgpu`")
    count += len(PATH.findall(body))
    for name in bound:
        count += len(re.findall(rf"(?<![\w.])(?<!::){re.escape(name)}\b", body))
    return count, refused


def dependency_problems(packages: list[dict], allowed: set[str]) -> list[str]:
    problems: list[str] = []
    for package in packages:
        for dependency in package["dependencies"]:
            name = dependency["name"]
            if name != "wgpu" and not name.startswith("wgpu-"):
                continue
            if package["name"] not in allowed:
                problems.append(
                    f"{package['name']} depends on {name}; only crates with a BASELINE "
                    "row may. Use what oag-gpu or oag-render already expose."
                )
            if dependency.get("rename"):
                problems.append(f"{package['name']} renames {name} to {dependency['rename']}")
    return problems


def count_problems(measured: dict[str, int], baseline: dict[str, int]) -> list[str]:
    problems: list[str] = []
    for name in sorted(measured.keys() | baseline.keys()):
        count, row = measured.get(name), baseline.get(name)
        if count is None:
            problems.append(f"{name}: has a BASELINE row but is no workspace crate; delete it.")
        elif count > (row or 0):
            problems.append(
                f"{name}: {count} wgpu references, the ceiling is {row or 0}. A ceiling is "
                "never raised: reach wgpu through an existing helper, or remove as many "
                "references elsewhere in the crate."
            )
        elif row is not None and count < row:
            problems.append(f"{name}: down to {count}; lower its BASELINE row from {row}.")
    return problems


def zero_problems(relative: str, count: int) -> list[str]:
    """The refusal for a file under a `ZERO_PATHS` entry that names wgpu."""
    if count and any(relative.startswith(zero) for zero in ZERO_PATHS):
        return [
            f"{relative}: {count} wgpu reference(s) in a path held at zero "
            "(the scene-construction data half); lower them in mesh_render/ instead."
        ]
    return []


def workspace_packages() -> list[dict]:
    result = subprocess.run(
        ["cargo", "metadata", "--format-version=1", "--no-deps"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(result.stdout)["packages"]


def selftest() -> None:
    silent = [
        "// wgpu::Device\n/// wgpu::Queue\nfn f() {}",
        "/* a /* wgpu::Device */ wgpu::Queue */ fn f() {}",
        'const A: &str = "wgpu::Device";',
        'const B: &str = r#"say "wgpu::Device""#;',
        "struct S { wgpu: u8 }",
    ]
    for source in silent:
        assert measure(source) == (0, []), source
    assert measure("fn f(c: char) { c == '\"'; wgpu::Limits::default(); }") == (1, [])
    assert measure("/* wgpu */ fn f<'a>(d: &'a wgpu :: Device) {}") == (1, [])
    split = "use wgpu::Device;\nuse wgpu::Queue;\nfn f(d: Device, q: Queue) {}"
    merged = "use wgpu::{\n    Device,\n    Queue,\n};\nfn f(d: Device, q: Queue) {}"
    spelled = "fn f(d: wgpu::Device, q: wgpu::Queue) {}"
    assert measure(split) == measure(merged) == (4, []), (measure(split), measure(merged))
    assert measure(spelled) == (2, [])
    assert measure("use wgpu::util::DeviceExt as _;") == (1, [])
    assert measure("use {std::fmt, wgpu::TextureFormat as F};\nfn f(x: F, y: fmt::Error) {}") == (2, [])
    assert measure("use wgpu::PresentMode::{self, Fifo};\nfn f() -> PresentMode { Fifo }") == (4, [])
    for source in (
        "use wgpu::*;",
        "use wgpu::{util::*, Device};",
        "use wgpu as gpu;",
        "use wgpu;",
        "use wgpu::{self as gpu};",
        "use oag_gpu::wgpu;",
        "extern crate wgpu as gpu;",
        "pub use wgpu::Device;",
        "pub(crate) use wgpu::Device;",
    ):
        assert measure(source)[1], source
    packages = [
        {"name": "oag-hud", "dependencies": [{"name": "wgpu", "rename": None}]},
        {"name": "oag-gpu", "dependencies": [{"name": "wgpu", "rename": "gfx"}]},
        {"name": "oag-ui", "dependencies": [{"name": "wgpu-types", "rename": None}]},
    ]
    assert len(dependency_problems(packages, {"oag-gpu"})) == 3
    assert not dependency_problems(packages[:1], {"oag-hud"})
    assert zero_problems("crates/mesh/src/mesh/rcs.rs", 1)
    assert zero_problems("crates/mesh/src/mesh.rs", 1)
    assert not zero_problems("crates/mesh/src/mesh/rcs.rs", 0)
    assert not zero_problems("crates/mesh/src/mesh_render/texture.rs", 5)
    assert not zero_problems("crates/mesh/src/mesh_render.rs", 5)
    assert not count_problems({"a": 2, "b": 0}, {"a": 2})
    assert len(count_problems({"a": 3, "b": 1, "c": 1}, {"a": 2, "c": 2, "gone": 1})) == 4
    print("check-wgpu-reach: selftest ok")


def main() -> int:
    if "--selftest" in sys.argv[1:]:
        selftest()
        return 0
    packages = workspace_packages()
    measured: dict[str, int] = {}
    problems: list[str] = []
    for package in packages:
        directory = Path(package["manifest_path"]).parent
        total = 0
        for path in sorted(directory.rglob("*.rs")):
            if "target" in path.relative_to(directory).parts:
                continue
            count, refused = measure(path.read_text(encoding="utf-8"))
            total += count
            problems += zero_problems(str(path.relative_to(ROOT)), count)
            problems += [f"{path.relative_to(ROOT)}: {why}" for why in refused]
        measured[package["name"]] = total

    if "--table" in sys.argv[1:]:
        for name, count in sorted(measured.items(), key=lambda row: -row[1]):
            if count:
                print(f'    "{name}": {count},')
        return 0

    problems += dependency_problems(packages, set(BASELINE))
    problems += count_problems(measured, BASELINE)
    if problems:
        print("check-wgpu-reach: wgpu coupling may only shrink\n", file=sys.stderr)
        print("\n".join(f"  {line}" for line in problems), file=sys.stderr)
        return 1
    print(f"OK: {sum(measured.values())} wgpu reference(s) in {len(BASELINE)} crate(s), none grown")
    return 0


if __name__ == "__main__":
    sys.exit(main())
