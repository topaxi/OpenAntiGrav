"""Places the race's hot functions in the processor's instruction cache.

`order.py <elf> <places> <folder>` reads a linked program and writes the linker's order of
functions into `folder`, printing the file's path; `order.py --check <elf> <places>` says how
many of a program's functions stand where `places` wants them.

The cache has 128 sets of two lines of 64 bytes. A line of `places` is a set and a function:
the set its first byte is to fall in, so that functions that run after one another do not push
each other out. Between two of them the order has functions that no picture runs, chosen by
their sizes to fill the gap to the byte.
"""

import hashlib
import pathlib
import random
import re
import struct
import sys
from collections import Counter, defaultdict

LINE, CACHE = 64, 128 * 64
# A crate's hash in a name changes with its version, and the number the linker gives a function
# that several parts of the program hold changes with any code; the rest of the name stays.
HASH = re.compile(r"Cs[0-9A-Za-z]*_")
COPY = re.compile(r"\.[0-9]+$")


def plain(name):
    return COPY.sub("", HASH.sub("Cs_", name))


def functions(path):
    """(start, size, name) of every function, one name for each start."""
    data = pathlib.Path(path).read_bytes()
    (at,) = struct.unpack_from("<I", data, 32)
    size, count = struct.unpack_from("<HH", data, 46)
    sections = [struct.unpack_from("<10I", data, at + i * size) for i in range(count)]
    table = next(s for s in sections if s[1] == 2)
    strings = sections[table[6]][4]
    found = {}
    for i in range(table[4], table[4] + table[5], 16):
        name, value, length, info, _, section = struct.unpack_from("<IIIBBH", data, i)
        if info & 15 == 2 and length and section == 1:
            end = data.index(b"\0", strings + name)
            found.setdefault(value, (length, data[strings + name : end].decode()))
    return [(start, *found[start]) for start in sorted(found)]


def wanted(places, names):
    """The set of each named function that is in the program, by its full name, and the names
    the program does not hold. Nothing says which copy of a function runs, so all of them stand
    in its set."""
    copies, sets = defaultdict(list), defaultdict(list)
    for name in names:
        copies[plain(name)].append(name)
    for line in pathlib.Path(places).read_text().splitlines():
        if line and not line.startswith("#"):
            at, name = line.split()
            sets[name].append(int(at))
    out = {
        copy: at[i % len(at)] for name, at in sets.items() for i, copy in enumerate(copies[name])
    }
    return out, [name for name in sets if not copies[name]]


def fill(gap, sizes, rng):
    """Sizes, as many of each as `sizes` has, that come to `gap`; `None` if none are found."""
    for _ in range(40):
        left, taken = gap, Counter()
        while left:
            fits = [s for s in sizes if s <= left and sizes[s] > taken[s]]
            if not fits:
                break
            # Large ones first, or the small ones, which close a gap, are soon used up.
            size = left if left in fits else rng.choice(sorted(fits)[-24:])
            taken[size] += 1
            left -= size
        if not left:
            return taken
    return None


def order(elf, places):
    known = functions(elf)
    names = Counter(name for _, _, name in known)
    # Where the next one starts, with what the linker leaves between two.
    room = {a[2]: b[0] - a[0] for a, b in zip(known, known[1:])}
    targets, _ = wanted(places, names)
    cold = defaultdict(list)
    for start, size, name in known:
        # Only the compiler's own, which stand on any word.
        if name not in targets and name.startswith("_R") and names[name] == 1:
            if room.get(name) == size and size % 4 == 0:
                cold[size].append(name)
    rng = random.Random(1)
    # The ordered functions open the section, which starts at 0.
    out, at, left = [], 0, dict(targets)
    while left:
        near = sorted(left, key=lambda n: ((left[n] * LINE - at) % CACHE, n))
        for name in near:
            gap = (left[name] * LINE - at) % CACHE
            filler = fill(gap, {s: len(n) for s, n in cold.items() if n}, rng)
            if filler is not None:
                break
        else:
            break
        for size in sorted(filler.elements(), reverse=True):
            out.append(cold[size].pop())
        out.append(name)
        at += gap + room[name]
        del left[name]
    return out


def main():
    if sys.argv[1] == "--check":
        elf, places = sys.argv[2:]
        starts = {name: start for start, _, name in functions(elf)}
        targets, missing = wanted(places, starts)
        good = sum(starts[n] % CACHE == at * LINE for n, at in targets.items())
        count = len(targets) + len(missing)
        print(f"{good} of {count} hot functions in place, {len(missing)} not found")
        for name in missing:
            print(f"  not found: {name}")
        if missing:
            print("  search places.txt again (tools/README.md) once these are many or often run")
        return
    elf, places, folder = sys.argv[1:]
    text = "\n".join(order(elf, places)) + "\n"
    path = pathlib.Path(folder) / f"order-{hashlib.sha256(text.encode()).hexdigest()[:16]}.txt"
    path.write_text(text)
    print(path.resolve())


main()
