#!/usr/bin/env python3
"""The PSP's memory ratchet: a figure may get better freely and may not get worse.

The limits are in `memory-limits.tsv` beside this script. `ports/psp/README.md`, "The memory
ratchet", says what is measured and how to make the race files.

    check-memory.py --program <EBOOT.PBP or ELF>      what `build-race.sh` runs
    check-memory.py --program <PBP> <result-menu.txt>...   the races as well
"""

import argparse
import re
import struct
import sys
from pathlib import Path

LIMITS = Path(__file__).with_name("memory-limits.tsv")
# What a game gets on a PSP-1000: 24 MiB.
SMALL_MODEL = 24 * 1024 * 1024
# A figure better than its row by more than this is worth a new row.
CLEARLY = 64 * 1024

# The two figures of a race, and the line of `result-menu.txt` each is read from.
RACE_LINES = {
    "race": "lowest free in the race",
    "load": "lowest free loading the race",
}
CIRCUIT = re.compile(r"^\S+ Data\\Environments\\([^\\]+)\\")


def loaded_size(path):
    """The bytes a program takes in memory: its loadable segments, `.bss` included."""
    data = Path(path).read_bytes()
    if data[:4] == b"\0PBP":
        data = data[struct.unpack_from("<I", data, 0x20)[0] :]
    if data[:4] != b"\x7fELF":
        raise SystemExit(f"{path}: neither an ELF nor a PBP with one inside")
    table = struct.unpack_from("<I", data, 0x1C)[0]
    entry, count = struct.unpack_from("<HH", data, 0x2A)
    size = 0
    for at in range(table, table + entry * count, entry):
        kind, memory = struct.unpack_from("<I16xI", data, at)
        if kind == 1:
            size += memory
    return size


def races(text):
    """`{(kind, circuit): bytes}` of one `result-menu.txt`, the least where a circuit repeats."""
    found = {}
    circuit = None
    for line in text.splitlines():
        head = CIRCUIT.match(line)
        if head:
            circuit = head.group(1)
            continue
        for kind, words in RACE_LINES.items():
            if circuit and line.startswith(words + ": "):
                value = int(line.split(": ")[1].split()[0])
                key = (kind, circuit)
                found[key] = min(value, found.get(key, value))
    return found


def free_at_start(result_menu):
    """What was free before the program allocated, from `result.txt` beside the races."""
    path = Path(result_menu).with_name("result.txt")
    if not path.is_file():
        return None
    found = re.search(r"^free at start: largest \d+ total (\d+) B", path.read_text(), re.M)
    return int(found.group(1)) if found else None


def limits(text):
    """`{figure: (limit, slack)}` of the table."""
    rows = {}
    for line in text.splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        name, limit, slack = line.split("\t")
        rows[name] = (int(limit), int(slack))
    return rows


def judge(figure, value, limit, slack):
    """One figure against its row: `(passed, line)`. The program's size is better smaller,
    the free memory of a race better larger."""
    worse_by = value - limit if figure == "program" else limit - value
    if worse_by > slack:
        return False, (
            f"FAIL {figure}: {value:,} B, limit {limit:,} B, worse by {worse_by:,} B "
            f"(slack {slack:,} B). A deliberate rise in memory use changes this row of "
            f"{LIMITS.name} in the same commit, with the reason in the commit message."
        )
    if -worse_by > max(slack, CLEARLY):
        return True, (
            f"ok   {figure}: {value:,} B, {-worse_by:,} B better than the row: "
            f"set the row in {LIMITS.name} to {value}."
        )
    return True, f"ok   {figure}: {value:,} B (limit {limit:,} B)"


def small_model(program, start, found):
    """How far each circuit's race, with the program, is from a PSP-1000's memory."""
    parts = []
    for (kind, circuit), lowest in sorted(found.items()):
        if kind != "race":
            continue
        over = program + start - lowest - SMALL_MODEL
        parts.append(f"{circuit} {abs(over):,} B {'over' if over > 0 else 'spare'}")
    return f"PSP-1000 ({SMALL_MODEL:,} B): " + ", ".join(parts)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--program", help="the built EBOOT.PBP or ELF")
    parser.add_argument("results", nargs="*", help="result-menu.txt files of test races")
    args = parser.parse_args(argv)
    if not args.program and not args.results:
        parser.error("nothing to check: give --program or a result-menu.txt")
    table = limits(LIMITS.read_text())
    values = {}
    program = loaded_size(args.program) if args.program else None
    if program is not None:
        values["program"] = program
    found, start = {}, None
    for path in args.results:
        for key, value in races(Path(path).read_text(errors="replace")).items():
            found[key] = min(value, found.get(key, value))
        start = start or free_at_start(path)
    passed = True
    for figure, (limit, slack) in table.items():
        if figure == "program":
            if program is None:
                continue
        elif not args.results:
            continue
        else:
            kind, circuit = figure.split(" ", 1)
            if (kind, circuit) not in found:
                print(f"FAIL {figure}: not in the result files given")
                passed = False
                continue
            values[figure] = found[(kind, circuit)]
        ok, line = judge(figure, values[figure], limit, slack)
        print(line)
        passed &= ok
    if found and program is not None and start is not None:
        print(small_model(program, start, found))
    elif found:
        print("PSP-1000: not worked out, it needs --program and result.txt beside the races")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
