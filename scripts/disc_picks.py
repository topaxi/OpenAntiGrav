#!/usr/bin/env python3
"""`just test-data-picks`: the few disc tests that match a branch most directly.

A member runs these before reporting; the lead's `test-data` still runs
everything. The candidates are the disc test files inside what
`scripts/affected.py` selects. Each is scored by what it shares with the diff,
and the best are taken while the estimated run stays under a budget of about
three minutes. How often this finds a real miss, and what it cannot find, is in
`docs/architecture/disc-picks.md`.

    python3 scripts/disc_picks.py              # print the picks, the filter and the estimate
    python3 scripts/disc_picks.py --run        # and run them, under the gate lock
    python3 scripts/disc_picks.py selftest     # offline

`--run` takes the gate lock itself (`scripts/gate-run.sh`): never wrap it in
`flock` or call it from inside a gate. `--budget S` changes the budget, `--base REF` the branch point (`OAG_AFFECTED_BASE`,
else `main`). Times come from the newest `target/test-data*.log` of any
worktree of this repository; a test in none of them counts as `UNKNOWN_SECONDS`.
"""

from __future__ import annotations

import argparse
import io
import math
import os
import re
import subprocess
import sys
from collections import Counter
from contextlib import redirect_stderr, redirect_stdout
from dataclasses import dataclass, field
from pathlib import Path
from unittest import mock

import affected
import gpu_vram_cap

BUDGET_SECONDS = 180.0
# `--run` with nothing to run.
NOTHING_RAN = 3
UNKNOWN_SECONDS = 20.0
# Tests outside the `gpu-vram` group that run beside each other, for the
# estimate: well under the thread count, as the log's times are under load.
PARALLEL = 8

TITLES = {
    "pulse": r"pulse",
    "pure": r"\bpure|pure_|Pure",
    "hd": r"\bhd\b|hd_|_hd|Hd|fury|Fury|ps3|Ps3",
    "2048": r"2048|vita|Vita|psp2|Psp2",
    "omega": r"omega|Omega|ps4|Ps4|gnf|wwise|Wwise",
}
# Titles that share assets, so a change for one is checked against the others.
LINEAGE = {"hd", "2048", "omega"}

# Sources whose change moves what a model build hands the renderer, and the call a test
# that pins those bytes makes.
DRAW_SOURCES = ("crates/mesh/src/", "crates/mesh-render/src/")
SHADER_SUFFIXES = (".wesl", ".wgsl")
DIGEST_CALL = "model_digest::"

STOP_WORDS = set(
    "crates src lib mod tests test rs oag main load ground truth the and for with from "
    "that this into none some self true false pub use let mut new str string vec option "
    "result usize f32 u32 u16 u8 i32 bool path file name data value mode race game".split()
)

LINE = re.compile(r"^\s+PASS \[\s*([\d.]+)s\]\s+(?:\([ \d/]+\)\s+)?([\w-]+)(?:::([\w-]+))? (\S+)")
STRING = re.compile(r'"((?:\\.|[^"\\\n])*)"')
IDENT = re.compile(r"\b[A-Za-z_]\w{3,}\b")


def words(text: str) -> set[str]:
    """The lower-case words of identifiers and paths, split at `_`, `-`, `/` and case."""
    parts = re.findall(r"[A-Z]?[a-z]+|[A-Z]+(?![a-z])|2048", text)
    return {p.lower() for p in parts if len(p) > 2 and p.lower() not in STOP_WORDS}


def titles_of(text: str) -> set[str]:
    return {title for title, pattern in TITLES.items() if re.search(pattern, text)}


@dataclass
class Diff:
    files: list[str]
    identifiers: set[str] = field(default_factory=set)
    words: set[str] = field(default_factory=set)
    titles: set[str] = field(default_factory=set)
    # Fragments of the format strings beside the changed sources.
    formats: set[str] = field(default_factory=set)


@dataclass
class Unit:
    """One test file: what one `test(/^module::/)` or one binary selects."""

    package: str
    binary: str
    module: str  # empty for a binary of its own
    path: str
    text: str
    in_group: bool = False
    seconds: float = 0.0
    tests: int = 0
    unknown: int = 0
    score: float = 0.0
    # Taken whatever the budget says.
    required: bool = False
    why: list[str] = field(default_factory=list)

    @property
    def label(self) -> str:
        return f"{self.package} {self.module or self.binary}"


def is_code(path: str) -> bool:
    return path.startswith(("crates/", "assets/")) and "/tests/" not in path


def moves_digests(path: str) -> bool:
    return is_code(path) and (path.startswith(DRAW_SOURCES) or path.endswith(SHADER_SUFFIXES))


def fragments(source: str) -> set[str]:
    """The literal runs of a source's strings, between their `{}` holes."""
    out = set()
    for literal in STRING.findall(source):
        for run in re.split(r"\{[^{}]*\}", literal):
            if len(run.strip()) >= 12 and " " in run.strip():
                out.add(run.strip())
    return out


def read_diff(root: Path, files: list[str], patch: str) -> Diff:
    diff = Diff(files)
    code = False
    for line in patch.splitlines():
        if line.startswith("+++ ") or line.startswith("--- "):
            name = line[6:]
            if name != "ev/null":
                code = is_code(name)
            continue
        if not code or not line.startswith(("+", "-", "@@")):
            continue
        body = line.split("@@")[-1] if line.startswith("@@") else line[1:]
        if body.lstrip().startswith("//"):
            continue
        diff.identifiers |= set(IDENT.findall(body))
    changed = [f for f in files if is_code(f)]
    for path in changed:
        diff.words |= words(path)
        diff.titles |= titles_of(path)
        folder = (root / path).parent
        if path.endswith(".rs") and folder.is_dir() and not str(folder).endswith("/src"):
            for sibling in folder.glob("*.rs"):
                diff.formats |= fragments(sibling.read_text(errors="replace"))
        elif (root / path).is_file():
            diff.formats |= fragments((root / path).read_text(errors="replace"))
    diff.identifiers = {i for i in diff.identifiers if i.lower() not in STOP_WORDS}
    for identifier in diff.identifiers:
        diff.words |= words(identifier)
    diff.titles |= titles_of(" ".join(diff.identifiers))
    return diff


def module_files(root: Path, ws: affected.Workspace, target) -> dict[str, list[str]]:
    """A test binary's modules and their files.

    `affected` leaves a root with a `#[path]` redirect as one unit; its plain
    `mod x;` lines still name files, and those are what is listed here.
    """
    if target.modules:
        return target.modules
    directory = Path(target.root).parent
    found = {}
    for name in affected.MOD_DECL.findall(ws.text(target.root)):
        files = [
            f
            for f in (
                (directory / f"{name}.rs").as_posix(),
                *ws.files((directory / name).as_posix()),
            )
            if (root / f).is_file()
        ]
        if files:
            found[name] = files
    return found


def disc_units(root: Path, ws: affected.Workspace, selection, full: bool) -> list[Unit]:
    units: dict[str, Unit] = {}
    for name, package in ws.packages.items():
        if not full and name not in selection.packages:
            continue
        tests = root / package.directory / "tests"
        for target in package.targets:
            modules = module_files(root, ws, target)
            files = [(m, f) for m, fs in modules.items() for f in fs] or [("", target.root)]
            for top, path in files:
                if not full and not selection.matches(name, "test", target.name, f"{top}::x"):
                    continue
                text = ws.text(path)
                if "#[test]" not in text or not ("#[ignore" in text or "ground_truth" in path):
                    continue
                if top:
                    relative = Path(path).relative_to(tests.relative_to(root)).with_suffix("")
                    parts = [p for p in relative.parts if p != "mod"]
                    module = "::".join(parts)
                else:
                    module = ""
                units[path] = Unit(name, target.name, module, path, text)
    return list(units.values())


def read_times(logs: list[Path]) -> dict[tuple[str, str], float]:
    """`(package, test)` to seconds, the newest log winning.

    A test is named `module::test` whichever binary held it: a binary of its own
    lends its name as the module, so a file keeps its times when it moves between
    the two layouts. Unit tests of a library are left out.
    """
    times: dict[tuple[str, str], float] = {}
    for log in sorted(logs, key=lambda p: p.stat().st_mtime):
        for line in log.read_text(errors="replace").splitlines():
            if found := LINE.match(line):
                seconds, package, binary, test = found.groups()
                if binary:
                    name = test if re.fullmatch(r"it(_\w+)?", binary) else f"{binary}::{test}"
                    times[(package, name)] = float(seconds)
    return times


def find_logs(root: Path) -> list[Path]:
    shown = subprocess.run(
        ["git", "worktree", "list", "--porcelain"], cwd=root, capture_output=True, text=True
    ).stdout
    trees = [Path(l[9:]) for l in shown.splitlines() if l.startswith("worktree ")]
    return [f for tree in trees for f in tree.glob("target/test-data*.log")]


def children(unit: Unit, units: list[Unit]) -> list[str]:
    """The modules below `unit` that are units with a file of their own."""
    if not unit.module:
        return []
    return sorted(
        u.module
        for u in units
        if (u.package, u.binary) == (unit.package, unit.binary)
        and u.module.startswith(f"{unit.module}::")
    )


def add_times(units: list[Unit], times: dict[tuple[str, str], float]) -> None:
    by_package: dict[str, list[tuple[str, float]]] = {}
    for (package, test), seconds in times.items():
        by_package.setdefault(package, []).append((test, seconds))
    for unit in units:
        inner = tuple(f"{m}::" for m in children(unit, units))
        prefix = f"{unit.module or unit.binary}::"
        rows = [
            s
            for t, s in by_package.get(unit.package, [])
            if t.startswith(prefix) and not (inner and t.startswith(inner))
        ]
        unit.tests = len(rows)
        unit.seconds = sum(rows)
        if not rows:
            unit.tests = unit.text.count("#[test]")
            unit.unknown = unit.tests
            unit.seconds = unit.tests * UNKNOWN_SECONDS


def score(units: list[Unit], diff: Diff) -> None:
    """What each unit shares with the diff; a rarer shared thing counts more."""
    texts = {u.path: set(IDENT.findall(u.text)) for u in units}
    names = {u.path: words(f"{u.package[4:]}/{u.module or u.binary}") for u in units}
    in_texts = Counter(i for found in texts.values() for i in found)
    in_names = Counter(w for found in names.values() for w in found)
    total = len(units) + 1

    def rarity(count: int) -> float:
        return math.log(total / (count + 1))

    for unit in units:
        shared = sorted(diff.identifiers & texts[unit.path], key=lambda i: (in_texts[i], i))
        named = sorted(diff.words & names[unit.path], key=lambda w: (in_names[w], w))
        literals = [l for l in STRING.findall(unit.text) if len(l) >= 12]
        printed = [f for f in diff.formats if any(f in l for l in literals)]
        value = 0.0
        if shared:
            value += sum(rarity(in_texts[i]) for i in shared[:12]) / 2
            unit.why.append("uses " + ", ".join(shared[:3]))
        if named:
            value += sum(rarity(in_names[w]) for w in named[:4]) * 2
            unit.why.append("named " + ", ".join(named[:3]))
        if printed:
            value += 12 + min(len(printed), 3) * 2
            unit.why.append(f"pins a line printed there ({max(printed, key=len)[:30]!r})")
        titles = titles_of(unit.module or unit.binary) | titles_of(unit.package)
        if titles and diff.titles:
            if titles & diff.titles:
                value *= 1.4
            elif titles & LINEAGE and diff.titles & LINEAGE:
                value *= 1.15
            else:
                value *= 0.5
        if value and re.search(r"assert_eq!\([^;]*?,\s*\d{2,}|\d+ of \d+|\.tsv\b", unit.text):
            value *= 1.25
            unit.why.append("pins a count")
        if DIGEST_CALL in unit.text and any(moves_digests(f) for f in diff.files):
            unit.required = True
            value += 2000
            unit.why.insert(0, "pins the model digests")
        if unit.path in diff.files:
            value += 1000
            unit.why.insert(0, "changed by this branch")
        unit.score = value


def estimate(units: list[Unit], cap: int) -> float:
    grouped = sum(u.seconds for u in units if u.in_group)
    other = sum(u.seconds for u in units if not u.in_group)
    longest = max((u.seconds / max(u.tests, 1) for u in units), default=0.0)
    return max(longest, grouped / cap + other / PARALLEL)


def pick(units: list[Unit], cap: int, budget: float) -> tuple[list[Unit], list[Unit]]:
    """The best-scoring units within the budget, and those that matched but did not fit."""
    taken: list[Unit] = []
    left: list[Unit] = []
    for unit in sorted(units, key=lambda u: (-u.score, u.seconds, u.path)):
        if unit.score <= 0:
            break
        fits = unit.required or estimate([*taken, unit], cap) <= budget
        (taken if fits else left).append(unit)
    return taken, left


def filterset(taken: list[Unit], units: list[Unit]) -> str:
    """The nextest filter for `taken`, leaving out the units below them that are not."""
    chosen = {(u.package, u.binary, u.module) for u in taken}
    out = []
    for unit in sorted(taken, key=lambda u: (u.package, u.binary, u.module)):
        clause = f"package(={unit.package}) & binary(={unit.binary})"
        if unit.module:
            clause += f" & test(/^{unit.module}::/)"
            left = [
                m for m in children(unit, units) if (unit.package, unit.binary, m) not in chosen
            ]
            if left:
                clause += f" - test(/^({'|'.join(left)})::/)"
        out.append(f"({clause})")
    return " | ".join(out)


def group_filter(root: Path) -> list[tuple[str, re.Pattern]]:
    """`(package, test name pattern)` of each `gpu-vram` override."""
    text = (root / ".config/nextest.toml")
    if not text.is_file():
        return []
    found = re.findall(
        r"^filter = 'package\(([\w-]+)\) & test\(/(.*?)/\)'\ntest-group = 'gpu-vram'",
        text.read_text(),
        re.M,
    )
    return [(package, re.compile(pattern)) for package, pattern in found]


def choose(root: Path, base: str, times: dict, cap: int, budget: float):
    affected.ROOT = root
    merge_base, files = affected.changed_files(base)
    ws = affected.Workspace()
    verdict, selection, _, _ = affected.classify(files, merge_base, None, ws)
    patch = affected.git("diff", "--no-ext-diff", "-U0", merge_base, "--")
    diff = read_diff(root, files, patch)
    units = disc_units(root, ws, selection, verdict == "full")
    groups = group_filter(root)
    for unit in units:
        sample = f"{unit.module}::x"
        unit.in_group = any(p == unit.package and r.search(sample) for p, r in groups)
    add_times(units, times)
    score(units, diff)
    return (*pick(units, cap, budget), units)


def report(taken: list[Unit], left: list[Unit], units: list[Unit], cap: int) -> None:
    if not taken:
        print("disc-picks: no disc test matches this diff")
        return
    for unit in taken:
        print(f"  {unit.score:6.1f} {unit.seconds:6.0f}s {unit.label}: {'; '.join(unit.why)}")
    unknown = sum(u.unknown for u in taken)
    print(
        f"disc-picks: {len(taken)} test file(s), {sum(u.tests for u in taken)} tests, "
        f"about {estimate(taken, cap):.0f} s to run at gpu-vram {cap}, after the build"
        + (f" ({unknown} test(s) with no logged time)" if unknown else "")
    )
    if left:
        shown = ", ".join(u.label for u in left[:8])
        print(f"disc-picks: {len(left)} more matched and did not fit, best first: {shown}")
    print(f"disc-picks: filter: {filterset(taken, units)}")


def nothing_reason(base: str) -> str:
    _, files = affected.changed_files(base)
    if not files:
        return f"nothing differs from {base}; pass --base (or OAG_AFFECTED_BASE) with the branch point"
    return f"no disc test matches the {len(files)} file(s) changed since {base}"


def nextest_command(taken: list[Unit], units: list[Unit]) -> list[str]:
    command = ["cargo", "nextest", "run", "--run-ignored", "all"]
    for package in sorted({u.package for u in taken}):
        command += ["-p", package]
    return [*command, "-E", filterset(taken, units)]


def build_then_lock(
    root: Path, taken: list[Unit], units: list[Unit], options: list[str]
) -> int:
    """Builds the picks, then runs them under the shared gate lock.

    A second set of games beside a disc run is what the `gpu-vram` cap cannot
    see, so the tests wait for the lock; the build does not.
    """
    # `gate-run.sh` fixes both, and a build under other values would be redone
    # while the lock is held.
    env = dict(os.environ)
    env.setdefault("OAG_GIT_HASH", "test-data")
    env.setdefault("OAG_BUILD_DATE", "")
    built = subprocess.run([*nextest_command(taken, units), "--no-run"], cwd=root, env=env)
    if built.returncode:
        return built.returncode
    locked = ["scripts/gate-run.sh", "test-data-picks", "--run-locked", *options]
    return subprocess.run(locked, cwd=root, env=env).returncode


def run_locked(root: Path, taken: list[Unit], units: list[Unit]) -> int:
    command = [*nextest_command(taken, units), "--no-fail-fast", *gpu_vram_cap.nextest_args()]
    env = dict(os.environ, OAG_REQUIRE_GAME_DATA="1")
    # At the default thread count the picks outgrow a 20 GiB memory scope.
    env.setdefault("NEXTEST_TEST_THREADS", str(PARALLEL))
    return subprocess.run(command, cwd=root, env=env).returncode


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("command", nargs="?", choices=["selftest"])
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--run-locked", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--budget", type=float, default=BUDGET_SECONDS)
    parser.add_argument("--base", default=os.environ.get("OAG_AFFECTED_BASE", "main"))
    args = parser.parse_args(argv)
    if args.command == "selftest":
        return selftest()
    root = Path(os.environ.get("OAG_PICKS_ROOT", affected.ROOT)).resolve()
    cap = gpu_vram_cap.cap_for(
        gpu_vram_cap.dedicated_cards(Path("/sys/class/drm"), "nvidia-smi")
    )
    times = read_times(find_logs(root))
    taken, left, units = choose(root, args.base, times, cap, args.budget)
    report(taken, left, units, cap)
    if not taken:
        if not (args.run or args.run_locked):
            return 0
        print(f"disc-picks: ran no test: {nothing_reason(args.base)}", file=sys.stderr)
        return NOTHING_RAN
    if args.run_locked:
        return run_locked(root, taken, units)
    options = [f"--base={args.base}", f"--budget={args.budget}"]
    return build_then_lock(root, taken, units, options) if args.run else 0


def selftest() -> int:
    failures: list[str] = []

    def expect(name: str, got: object, want: object) -> None:
        if got != want:
            failures.append(f"{name}: got {got!r}, want {want!r}")

    def unit(path: str, text: str, seconds: float = 10.0, in_group: bool = False) -> Unit:
        module = Path(path).stem
        package = "oag-" + path.split("/")[1]
        return Unit(package, "it", module, path, text, in_group, seconds, 1)

    patch = (
        "--- a/crates/sound/src/sfx/streamed.rs\n+++ b/crates/sound/src/sfx/streamed.rs\n"
        "@@ -1 +1 @@ fn load_perfect_lap\n+    let PerfectLap = 1;\n"
        "--- a/docs/x.md\n+++ b/docs/x.md\n+    let Unrelated_Word = 1;\n"
    )
    diff = read_diff(Path("/nowhere"), ["crates/sound/src/sfx/streamed.rs"], patch)
    diff.formats = {"race cues play their Wwise event"}
    expect("identifiers of code only", "Unrelated_Word" in diff.identifiers, False)
    expect("a hunk header counts", "load_perfect_lap" in diff.identifiers, True)

    pinned = unit(
        "crates/raceplay/tests/omega_countdown_ground_truth.rs",
        '#[test] l.starts_with("sfx: 34 of 45 race cues play their Wwise event")',
    )
    other = unit("crates/raceplay/tests/pure_skybox_ground_truth.rs", "#[test] fn a() {}")
    named = unit("crates/sound/tests/perfect_lap_ground_truth.rs", "#[test] PerfectLap")
    score([pinned, other, named], diff)
    expect("a pinned report line matches", pinned.score > 10, True)
    expect("a name and an identifier match", named.score > 0, True)
    expect("nothing shared scores nothing", other.score, 0.0)

    changed = unit(other.path, "#[test]")
    score([changed], Diff([other.path]))
    expect("a changed test file is first", changed.score >= 1000, True)

    slow = unit("crates/a/tests/slow_ground_truth.rs", "", 1000.0)
    quick = unit("crates/a/tests/quick_ground_truth.rs", "", 40.0, in_group=True)
    slow.score, quick.score = 5.0, 1.0
    taken, left = pick([slow, quick, other], cap=2, budget=100.0)
    expect("the budget leaves the slow one out", [u.module for u in left], [slow.module])
    expect("and takes the next", [u.module for u in taken], [quick.module])
    expect("the group runs at its cap", estimate([quick], 2), 40.0)
    only = "(package(=oag-a) & binary(=it) & test(/^quick_ground_truth::/))"
    expect("a filter", filterset([quick], [quick, slow]), only)

    times = {("oag-a", "m::one"): 2.0, ("oag-a", "m::sub::two"): 3.0, ("oag-a", "old::a"): 4.0}
    top = Unit("oag-a", "it", "m", "m.rs", "")
    sub = Unit("oag-a", "it", "m::sub", "m/sub.rs", "")
    new = Unit("oag-a", "it", "n", "n.rs", "#[test]\n#[test]\n")
    alone = Unit("oag-a", "old", "", "old.rs", "")
    add_times([top, sub, new, alone], times)
    expect("a submodule keeps its own time", (top.seconds, sub.seconds), (2.0, 3.0))
    expect("an unlogged test", (new.unknown, new.seconds), (2, 2 * UNKNOWN_SECONDS))
    expect("a binary of its own lends its name", alone.seconds, 4.0)
    expect(
        "a taken module leaves out the one below it that was not",
        filterset([top], [top, sub]),
        "(package(=oag-a) & binary(=it) & test(/^m::/) - test(/^(m::sub)::/))",
    )
    expect("and keeps it when it was", " - " in filterset([top, sub], [top, sub]), False)
    line = "        PASS [  12.345s] (  7/100) oag-a::it m::one"
    expect("a log line", LINE.match(line).groups(), ("12.345", "oag-a", "it", "m::one"))

    mesh = "crates/mesh/src/mesh/material.rs"
    shader = "crates/mesh-render/src/mesh_render/shaders/road.wesl"
    expect("mesh, shader, other", [moves_digests(f) for f in (mesh, shader, "crates/ai/src/a.rs")], [True, True, False])
    digests = unit("crates/mesh-render/tests/hd_water_ground_truth.rs", "#[test] crate::model_digest::check", 1000.0)
    score([digests], Diff([shader]))
    taken, _ = pick([digests], cap=4, budget=100.0)
    expect("a digest walk is taken over budget", [u.module for u in taken], [digests.module])
    calm = unit(digests.path, digests.text)
    score([calm], Diff(["crates/ai/src/a.rs"]))
    expect("and not for a change that draws nothing", calm.required, False)

    expect("running nothing is no success", run_with_nothing(["--run"]), NOTHING_RAN)
    expect("listing nothing still is", run_with_nothing([]), 0)
    expect("the picks run at a capped thread count", run_locked_threads({}), str(PARALLEL))
    expect("and an explicit count wins", run_locked_threads({"NEXTEST_TEST_THREADS": "2"}), "2")

    for line in failures:
        print(f"disc-picks selftest: {line}", file=sys.stderr)
    if not failures:
        print("disc-picks selftest: ok")
    return 1 if failures else 0


def run_with_nothing(argv: list[str]) -> int:
    """`main(argv)` where no disc test matches the diff, its messages discarded."""
    with mock.patch(f"{__name__}.choose", return_value=([], [], [])), mock.patch(
        f"{__name__}.nothing_reason", return_value="nothing"
    ), redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO()):
        return main(argv)


def run_locked_threads(environ: dict[str, str]) -> str | None:
    """The `NEXTEST_TEST_THREADS` `run_locked` hands nextest from `environ`."""
    with mock.patch.dict(os.environ, environ, clear=True), mock.patch.object(
        subprocess, "run"
    ) as run, mock.patch.object(gpu_vram_cap, "nextest_args", return_value=[]):
        run_locked(Path("."), [], [])
        return run.call_args.kwargs["env"].get("NEXTEST_TEST_THREADS")


if __name__ == "__main__":
    sys.exit(main())
