#!/usr/bin/env python3
"""Applies documented symbol names to a Ghidra database through the MCP bridge.

The Ghidra project is not committed, so a fresh import starts at
`FUN_08940d0c` again. This script re-applies every name the documentation has
evidence for, which makes the database reproducible from the repository.

Two rules from [ADR-0005](../docs/architecture/adr/0005-ghidra-conventions.md)
are enforced here rather than trusted:

1. **No name without evidence.** Every row names the page that carries its
   evidence, and the row's address and name must both still appear on that page.
   A rename whose page has drifted is refused, not applied.
2. **Confidence is encoded in the name.** 70 and above is applied as written,
   50 to 69 gains a `_q` suffix, below 50 is skipped.

The bridge must be running with every target program open; see
docs/reverse-engineering/toolchain.md.

Note that the bridge's own `dry_run` parameter is **not** honoured by the rename
endpoints: it reports what it would do and then does it anyway. So `--dry-run`
here is implemented locally and sends nothing.

**Each binary owns its own `names.tsv` and its own Ghidra program.** A default
run (no positional args) walks every `docs/ghidra/functions/<binary>/names.tsv`
that exists and applies it to that binary's own program - `psp-pulse-eu` and
`psp-pulse-usa` alike, not just whichever one used to be hardcoded here. An
explicit input path is mapped to its program the same way, from the file's own
location (`program_for_path`) - `docs/ghidra/functions/ps3-hdfury-eu/names.tsv`
resolves to `/hdfury/EBOOT-ps3-hdfury-eu.elf` with no flag needed, and paths
targeting different binaries in one invocation are grouped and applied
separately. `--program` overrides that mapping - use it for a one-off run
against a binary with no `names.tsv` of its own yet (`program_for_path` has
nothing to map), or to replay a subset against a different program on
purpose. Before this, `--program` silently defaulted to
`/pulse/BOOT-psp-pulse-eu.BIN` for any explicit path with no flag, which
applied ps3-hdfury-eu's addresses to the PSP program and reported
false-positive successes there.

Usage:
    scripts/apply-ghidra-names.py                       # every binary's own names.tsv
    scripts/apply-ghidra-names.py --dry-run
    scripts/apply-ghidra-names.py docs/ghidra/functions/ps3-hdfury-eu/names.tsv
    scripts/apply-ghidra-names.py path/to/names.tsv --program /some/Binary
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FUNCTIONS_DIR = ROOT / "docs" / "ghidra" / "functions"

# Directory name under docs/ghidra/functions/ -> Ghidra project program path.
# Project folders are grouped by title (`/pulse`, `/pure`, `/hdfury`, `/omega`,
# `/2048`); each file's own name now carries the platform/region suffix that
# used to be its one-file-per-folder's folder name instead. The bridge resolves
# the program by that full path on every request, so two binaries that share a
# display name (`BOOT.BIN`) no longer collide. Add a line here when a names.tsv
# appears for a binary not yet listed - the default run silently skips any
# names.tsv it can't map, printing which one and why, rather than guessing a
# program path.
BINARY_PROGRAMS = {
    "psp-pulse-usa": "/pulse/BOOT-psp-pulse-usa.BIN",
    "psp-pulse-eu": "/pulse/BOOT-psp-pulse-eu.BIN",
    "psp-pure-usa": "/pure/BOOT-psp-pure-usa.BIN",
    "psp-pure-eu": "/pure/BOOT-psp-pure-eu.BIN",
    # The PS2 build's main executable is `SCES_547.48` - Sony's disc product
    # code, not a `name.extension` pair - so the rename that gave every other
    # entry here a `-<binary>` suffix before its extension has nothing to
    # insert before; the suffix goes on the end instead. It was never part of
    # the basename collision (always the only program named `SCES_547.48`),
    # so this is cosmetic, not a fix.
    "ps2-pulse-eu": "/pulse/SCES_547.48-ps2-pulse-eu",
    "ps4-omega-eu": "/omega/eboot-ps4-omega-eu.bin",
    # The only entry naming a file that does not exist on its disc: a PS3
    # `EBOOT.BIN` is an encrypted SELF, and what gets imported is its
    # decrypted ELF. See
    # docs/reverse-engineering/toolchain.md#ps3.
    "ps3-hdfury-eu": "/hdfury/EBOOT-ps3-hdfury-eu.elf",
    # Vita `eboot.elf` is likewise the plain ELF, not the SELF that ships. Target of
    # record; the other three are corroboration-only. See
    # docs/reverse-engineering/toolchain.md#vita.
    "vita-2048-eu-v104": "/2048/eboot-vita-2048-eu-v104.elf",
    "vita-2048-usa-v104": "/2048/eboot-vita-2048-usa-v104.elf",
    "vita-2048-eu-base": "/2048/eboot-vita-2048-eu-base.elf",
    "vita-2048-usa-base": "/2048/eboot-vita-2048-usa-base.elf",
}

# The two resolve-imports outputs are matched by filename rather than by
# parent directory, since they live under gitignored data/ghidra/ rather than
# under a docs/ghidra/functions/<binary>/ directory of their own.
IMPORTS_TABLE_PROGRAMS = {
    "psp-imports.tsv": BINARY_PROGRAMS["psp-pulse-usa"],
    "psp-imports-eu.tsv": BINARY_PROGRAMS["psp-pulse-eu"],
}


def program_for_path(path: Path) -> str | None:
    """The Ghidra program an input path belongs to, from its location alone.

    Used for both the default run and an explicit-path one, so a path always
    maps to its own binary's program unless `--program` overrides it - an
    explicit `docs/ghidra/functions/ps3-hdfury-eu/names.tsv` used to silently
    fall back to `/psp-pulse-eu/BOOT.BIN` (ADR-0048's default) whenever
    `--program` was left off, applying one binary's addresses to another's
    program and reporting false-positive successes where the two happened to
    share a function name.
    """
    if path.name in IMPORTS_TABLE_PROGRAMS:
        return IMPORTS_TABLE_PROGRAMS[path.name]
    return BINARY_PROGRAMS.get(path.parent.name)


# (names.tsv, program) pairs used when no positional inputs are given. The
# per-binary files are discovered from BINARY_PROGRAMS so a new binary's
# names.tsv is picked up the moment it's added there; psp-imports.tsv is
# resolve-imports' own output and has always been USA-specific (see its
# `boot` default in the justfile), so it stays pinned to that one program
# rather than joining the generic per-binary loop.
#
# psp-imports-eu.tsv is the same idea for the EU binary - ADR-0048 made
# psp-pulse-eu the Ghidra target of record, but `just resolve-imports`'s own
# default still reads the USA-only `data/extracted/psp` path (see
# docs/reverse-engineering/methodology.md), so an EU imports table does not
# exist yet anywhere on a fresh checkout. It is paired here, additively,
# against the day someone runs `just resolve-imports boot=<eu boot.bin>
# out=data/ghidra/psp-imports-eu.tsv` - both files live under gitignored
# `data/`, so `present`'s `path.is_file()` filter below silently drops
# whichever one a given checkout does not have, the same as every other
# binary's names.tsv already does.
def default_inputs() -> list[tuple[Path, str]]:
    pairs = [
        (FUNCTIONS_DIR / binary / "names.tsv", program)
        for binary, program in BINARY_PROGRAMS.items()
    ]
    pairs.append((ROOT / "data" / "ghidra" / "psp-imports.tsv", BINARY_PROGRAMS["psp-pulse-usa"]))
    pairs.append((ROOT / "data" / "ghidra" / "psp-imports-eu.tsv", BINARY_PROGRAMS["psp-pulse-eu"]))
    return pairs


QUALIFIED_MIN = 50
CONFIDENT_MIN = 70


class Bridge:
    """The bridge calls this script makes, all against one program.

    ghidra-mcp 7 resolves `program` per request, but only from the **query
    string**, on GET and POST alike: a `program` in a POST body is ignored.
    Every call here therefore carries it in the query, and no call relies on
    which program the bridge considers current (`docs/ghidra/workflow.md`,
    "Bridge quirks").
    """

    def __init__(self, url: str, program: str) -> None:
        self.url = url.rstrip("/")
        self.program = program

    def _query(self, params: dict[str, str]) -> str:
        return urllib.parse.urlencode({"program": self.program, **params})

    def get(self, endpoint: str, **params: str) -> str:
        with urllib.request.urlopen(f"{self.url}/{endpoint}?{self._query(params)}", timeout=30) as r:
            return r.read().decode("utf-8", "replace")

    def post(self, endpoint: str, **body: object) -> str:
        req = urllib.request.Request(
            f"{self.url}/{endpoint}?{self._query({})}",
            data=json.dumps(body).encode(),
            headers={"Content-Type": "application/json"},
        )
        with urllib.request.urlopen(req, timeout=60) as r:
            return r.read().decode("utf-8", "replace")

    def get_json(self, endpoint: str, **params: str) -> dict:
        try:
            parsed = json.loads(self.get(endpoint, **params))
        except json.JSONDecodeError:
            return {"error": "reply is not JSON"}
        return parsed if isinstance(parsed, dict) else {"error": "reply is not an object"}

    def is_open(self) -> bool:
        """Whether this exact program path is open in the bridge.

        Matched on the path in `list_open_programs`, not on a display name
        (the Pulse and Pure binaries are all called `BOOT.BIN`), and then
        confirmed by `get_metadata` answering for it with an executable path.
        An unknown program answers `{"error": ...}` with HTTP 200, so the
        reply body is read, never the status code.
        """
        try:
            with urllib.request.urlopen(f"{self.url}/list_open_programs", timeout=30) as r:
                listing = json.loads(r.read().decode("utf-8", "replace"))
        except (json.JSONDecodeError, urllib.error.URLError):
            return False
        paths = {p.get("path") for p in listing.get("programs", []) if isinstance(p, dict)}
        if self.program not in paths:
            return False
        return bool(self.get_json("get_metadata").get("executable_path"))

    def wait_until_open(self, timeout: float) -> bool:
        """Poll until this program shows up in the bridge, or `timeout` elapses.

        A program that was just imported, or a Ghidra instance that was just
        reopened after an import, can take several seconds before it shows
        up, so do that waiting here instead of making it manual.
        """
        deadline = time.monotonic() + timeout
        announced = False
        while True:
            if self.is_open():
                return True
            if time.monotonic() >= deadline:
                return False
            if not announced:
                print(f"  waiting for {self.program} to appear (up to {timeout:.0f}s)...")
                announced = True
            time.sleep(2)

    def function_at(self, address: str) -> str | None:
        """The entry address of the function that contains `address`.

        `get_functions` resolves an address to the function that contains it,
        so a row aimed at the middle of one would rename that function.
        `None` is a real absence: the bridge answers a JSON error naming
        "Function not found".
        """
        reply = self.get_json("get_functions", function=address, fields="signature")
        if "error" in reply:
            if "not found" in str(reply["error"]).lower():
                return None
            raise RuntimeError(f"get_functions {address}: {reply['error']}")
        resolved = reply.get("resolved_function", {}).get("address")
        if not resolved:
            raise RuntimeError(f"get_functions {address}: no resolved_function in {reply!r:.200}")
        return str(resolved)

    def name_function(self, address: str, symbol: str) -> str:
        """Name a function, creating it first if Ghidra never found one.

        Auto-analysis leaves some import stubs undisassembled, so there is
        nothing to rename at a couple of dozen of them. The stub is eight bytes
        of known shape, so creating the function is safe rather than a guess.

        An address inside another function is refused rather than renamed:
        `rename_function` would rename the containing function.
        """
        entry = self.function_at(address)
        if entry is None:
            return self.post("create_function", address=address, name=symbol)
        if int(entry, 16) != int(address, 16):
            return json.dumps(
                {"error": f"{address} is inside the function at {entry}, not a function entry"}
            )
        return self.post("rename_function", old_name=address, new_name=symbol)

    def name_data(self, address: str, symbol: str) -> str:
        """Label a data address.

        `create_label` rather than `rename_symbol`: the bridge insists that
        globals carry a Hungarian type prefix, which is not this project's
        convention (see docs/ghidra/naming-conventions.md), and it rejects the
        rename outright. Labels are not policed.
        """
        return self.post("create_label", address=address, name=symbol)

    def save(self) -> str:
        return self.get("save_program")


def reply_applied(reply: str) -> bool:
    """Whether a write reply means the name is now in the database.

    The bridge answers JSON: `{"status": "success", ...}` or
    `{"success": true, ...}`, with `warnings` for its advisory name-quality
    rules (which never refuse), and `{"error": ...}` for a refusal. An error
    saying the label `already exists` counts as applied, because a second run
    of the same names must work. The body is parsed rather than searched for
    the word "error": one of the names applied here contains it.
    """
    try:
        parsed = json.loads(reply)
    except json.JSONDecodeError:
        return False
    if not isinstance(parsed, dict):
        return False
    if "error" in parsed:
        return "already exists" in str(parsed["error"])
    return parsed.get("status") == "success" or parsed.get("success") is True


class Row:
    __slots__ = ("address", "kind", "name", "confidence", "evidence", "source", "base_dir")

    def __init__(self, address, kind, name, confidence, evidence, source, base_dir):
        self.address = address
        self.kind = kind
        self.name = name
        self.confidence = confidence
        self.evidence = evidence
        self.source = source
        self.base_dir = base_dir

    @property
    def symbol(self) -> str:
        """The name as it should appear in Ghidra, `_q` included."""
        return self.name if self.confidence >= CONFIDENT_MIN else f"{self.name}_q"


def read_rows(path: Path) -> list[Row]:
    rows = []
    for lineno, line in enumerate(path.read_text().splitlines(), 1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        fields = line.split("\t")
        if len(fields) != 5:
            raise SystemExit(f"{path}:{lineno}: expected 5 tab-separated fields, got {len(fields)}")
        address, kind, name, confidence, evidence = (f.strip() for f in fields)
        if kind not in ("function", "data"):
            raise SystemExit(f"{path}:{lineno}: kind must be `function` or `data`, got `{kind}`")
        if not confidence.isdigit():
            raise SystemExit(f"{path}:{lineno}: confidence must be a number, got `{confidence}`")
        rows.append(
            Row(
                address,
                kind,
                name,
                int(confidence),
                evidence,
                f"{path.name}:{lineno}",
                path.parent,
            )
        )
    return rows


def check_evidence(rows: list[Row]) -> list[str]:
    """Refuse any row whose evidence page no longer mentions it.

    The pages are the record of truth, so a disagreement means the row is stale,
    not that the page is.

    Evidence paths are relative to the TSV that carries the row, not to one
    fixed directory: psp-pulse-usa and ps2-pulse-eu each own their own names.tsv.
    """
    complaints = []
    cache: dict[Path, str] = {}
    for row in rows:
        if row.evidence == "-":
            continue
        page = (row.base_dir / row.evidence).resolve()
        if page not in cache:
            if not page.is_file():
                complaints.append(f"{row.source}: evidence page {row.evidence} not found")
                cache[page] = ""
                continue
            cache[page] = page.read_text()
        text = cache[page]
        if not text:
            continue
        if row.address not in text:
            complaints.append(f"{row.source}: {row.address} does not appear in {row.evidence}")
        # Word-boundary rather than substring, and either spelling counts.
        #
        # `names.tsv` stores the **bare** name; `Row.symbol` derives the `_q`
        # from the confidence column, so a page documenting a sub-70 name writes
        # `Craft_Construct_q` while its row says `Craft_Construct`. Both have to
        # satisfy this check, which is why the accepted set is `name|name_q`.
        #
        # The bare `in` test this replaces was too lenient in the other
        # direction: `Sap_Insert` is satisfied by a page that only mentions
        # `Sap_InsertPair`, so a row could keep pointing at evidence for a
        # neighbouring function after a rename. The boundaries close that
        # without breaking the suffix.
        if not re.search(rf"\b{re.escape(row.name)}(_q)?\b", text):
            complaints.append(f"{row.source}: name `{row.name}` does not appear in {row.evidence}")
    return complaints


def apply_group(paths: list[Path], program: str, args) -> int:
    """Apply every row from `paths` to one Ghidra `program`. Returns an exit code."""
    print(f"\n== {program} ==")
    rows: list[Row] = []
    for path in paths:
        if not path.is_file():
            print(f"{path}: not found", file=sys.stderr)
            return 1
        found = read_rows(path)
        rows.extend(found)
        print(f"{path}: {len(found)} rows")

    seen: dict[str, Row] = {}
    for row in rows:
        if row.address in seen:
            print(
                f"{row.source}: duplicate address {row.address}, "
                f"first seen at {seen[row.address].source}",
                file=sys.stderr,
            )
            return 1
        seen[row.address] = row

    complaints = check_evidence(rows)
    if complaints:
        print("\nevidence check failed:", file=sys.stderr)
        for c in complaints:
            print(f"  {c}", file=sys.stderr)
        print(
            "\nThe pages are the record of truth (ADR-0005). Fix the row, or add "
            "the evidence to the page.",
            file=sys.stderr,
        )
        return 1

    bridge = Bridge(args.url, program)
    if not args.dry_run:
        try:
            if not bridge.wait_until_open(args.wait):
                print(
                    f"{program} never appeared at {args.url} within {args.wait:.0f}s - "
                    "is it open in the Ghidra the bridge serves, under exactly that "
                    "project path (`list_open_programs`)?",
                    file=sys.stderr,
                )
                return 1
        except (urllib.error.URLError, OSError) as e:
            print(f"cannot reach the bridge at {args.url} for {program}: {e}", file=sys.stderr)
            return 1

    applied = skipped = failed = 0
    for row in sorted(rows, key=lambda r: r.address):
        if row.confidence < QUALIFIED_MIN:
            print(f"  skip  {row.address} {row.name} (confidence {row.confidence})")
            skipped += 1
            continue
        if args.dry_run:
            print(f"  would {row.kind:<8} {row.address} -> {row.symbol}")
            applied += 1
            continue
        try:
            if row.kind == "function":
                reply = bridge.name_function(row.address, row.symbol)
            else:
                reply = bridge.name_data(row.address, row.symbol)
        except (urllib.error.URLError, OSError, RuntimeError) as e:
            print(f"  FAIL  {row.address} {row.symbol}: {e}")
            failed += 1
            continue
        if reply_applied(reply):
            applied += 1
        else:
            print(f"  FAIL  {row.address} {row.symbol}: {reply[:200]}")
            failed += 1

    print(f"{applied} applied, {skipped} skipped, {failed} failed")
    if failed:
        return 1
    if not args.dry_run and not args.no_save:
        print(bridge.save().strip()[:160])
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument(
        "inputs", nargs="*", type=Path, help="names TSVs (default: every binary's own)"
    )
    ap.add_argument("--url", default="http://127.0.0.1:8089", help="GhidraMCP bridge URL")
    ap.add_argument(
        "--program",
        default=None,
        help="program path in the Ghidra project - overrides the mapping program_for_path() "
        "derives from each input's own location; only needed for a binary with no "
        "names.tsv of its own yet, or to replay a subset against a different program "
        "on purpose",
    )
    ap.add_argument(
        "--wait",
        type=float,
        default=60.0,
        help="seconds to wait for each target program to appear in the bridge before "
        "giving up, since a program just imported or a Ghidra instance just reopened "
        "can take a few seconds to show up (default 60; 0 disables waiting)",
    )
    ap.add_argument("--dry-run", action="store_true", help="print what would change, send nothing")
    ap.add_argument("--no-save", action="store_true", help="leave the program unsaved")
    args = ap.parse_args()

    if args.inputs:
        present = []
        for path in args.inputs:
            program = args.program or program_for_path(path)
            if program is None:
                print(
                    f"{path}: no known Ghidra program for {path.parent.name!r} - "
                    "add it to BINARY_PROGRAMS or pass --program explicitly",
                    file=sys.stderr,
                )
                return 1
            present.append((path, program))
    else:
        present = [(path, program) for path, program in default_inputs() if path.is_file()]
        if not present:
            print("nothing to apply. Run `just resolve-imports` first?", file=sys.stderr)
            return 1

        skipped_dirs = sorted(set(BINARY_PROGRAMS) - {p.parent.name for p, _ in present})
        for binary in skipped_dirs:
            print(f"skip  {binary}: no names.tsv yet")

    # Merge files that target the same program (psp-pulse-usa's own names.tsv
    # and psp-imports.tsv both do) so the duplicate-address check still sees
    # them together, not just within one file.
    by_program: dict[str, list[Path]] = {}
    for path, program in present:
        by_program.setdefault(program, []).append(path)

    worst = 0
    for program, paths in by_program.items():
        worst = max(worst, apply_group(paths, program, args))
    return worst


if __name__ == "__main__":
    sys.exit(main())
