#!/usr/bin/env python3
"""Inspect a PS3 BD-ROM image (redump-style .iso).

Reads the region table and the plain files of an image; it does not decrypt
anything (`docs/overview/legal.md`). An encrypted image's encrypted regions
stay encrypted: `extract` writes only the files wholly in plain regions, or
every file of an image that was already decrypted by other means. See
docs/formats/ps3-disc.md.

  ps3iso.py map     <iso>            region table + which file lands where
  ps3iso.py extract <iso> <outdir>   pull the readable files out

The region table survives decryption unchanged, so an already-decrypted image
is told apart from an encrypted one by checking that files starting inside an
encrypted region read as their format's magic, not by the table.
"""

import argparse
import os
import struct
import sys

SECTOR = 2048
# Magic bytes expected at the head of a file, keyed by extension. Used to tell
# an already-decrypted image from an encrypted one.
MAGIC_BY_EXT = {
    ".PSARC": b"PSAR",
    ".PNG": b"\x89PNG",
    ".SPRX": b"SCE\x00",
    ".BIN": b"SCE\x00",
    ".PUP": b"SCEUF",
}


def read_regions(f):
    """Region table in sector 0. Returns [(first_lba, last_lba, encrypted)]."""
    f.seek(0)
    head = f.read(SECTOR)
    n_plain = struct.unpack(">I", head[0:4])[0]
    n_bounds = n_plain * 2
    bounds = list(struct.unpack(">%dI" % n_bounds, head[8 : 8 + 4 * n_bounds]))
    # bounds alternate: plain0_start, plain0_end, plain1_start, plain1_end, ...
    total = os.path.getsize(f.name) // SECTOR
    assert bounds == sorted(bounds) and len(set(bounds)) == len(bounds), (
        "region bounds not strictly increasing: %s" % [hex(b) for b in bounds]
    )
    assert bounds[0] == 0, "first plain region does not start at sector 0"
    assert bounds[-1] == total - 1, (
        "last region ends at %s but the image holds %s sectors - the bound count "
        "read from sector 0 is wrong for this image" % (hex(bounds[-1]), hex(total))
    )
    plains = [(bounds[i], bounds[i + 1]) for i in range(0, len(bounds), 2)]
    regions = []
    lba = 0
    for start, end in plains:
        if lba < start:
            regions.append((lba, start - 1, True))
        regions.append((start, end, False))
        lba = end + 1
    return regions


def region_of(regions, lba):
    for start, end, enc in regions:
        if start <= lba <= end:
            return (start, end, enc)
    return None


def walk_iso9660(f):
    """Yield (path, lba, size) for every file, straight off the PVD root."""
    f.seek(16 * SECTOR)
    pvd = f.read(SECTOR)
    assert pvd[1:6] == b"CD001", "no ISO 9660 primary volume descriptor"
    root = pvd[156 : 156 + 34]
    stack = [("", struct.unpack("<I", root[2:6])[0], struct.unpack("<I", root[10:14])[0])]
    while stack:
        path, lba, size = stack.pop()
        f.seek(lba * SECTOR)
        blob = f.read(size)
        off = 0
        while off < len(blob):
            rec_len = blob[off]
            if rec_len == 0:
                off = (off // SECTOR + 1) * SECTOR
                continue
            rec = blob[off : off + rec_len]
            child_lba = struct.unpack("<I", rec[2:6])[0]
            child_size = struct.unpack("<I", rec[10:14])[0]
            flags = rec[25]
            name_len = rec[32]
            name = rec[33 : 33 + name_len]
            off += rec_len
            if name in (b"\x00", b"\x01"):
                continue
            name = name.split(b";")[0].decode("ascii")
            full = path + "/" + name if path else name
            if flags & 0x02:
                stack.append((full, child_lba, child_size))
            else:
                yield (full, child_lba, child_size)


def cmd_map(iso):
    with open(iso, "rb") as f:
        size = os.path.getsize(iso)
        regions = read_regions(f)
        print("image %s  %d bytes  %d sectors" % (iso, size, size // SECTOR))
        f.seek(SECTOR)
        sfb = f.read(64)
        print("disc id: %s" % sfb[0x10:0x1E].decode("ascii", "replace"))
        print()
        print("%-9s %-9s %-12s %-12s %s" % ("lba_start", "lba_end", "off_start", "bytes", "state"))
        for start, end, enc in regions:
            print(
                "%-9s %-9s %-12s %-12d %s"
                % (
                    hex(start),
                    hex(end),
                    hex(start * SECTOR),
                    (end - start + 1) * SECTOR,
                    "ENCRYPTED" if enc else "plain",
                )
            )
        print()
        if already_decrypted(f, regions):
            print("NOTE: this image is already decrypted - the table above still")
            print("      describes which spans *were* encrypted on the disc.")
            print()
        print("%-38s %-9s %-12s %s" % ("file", "lba", "size", "state"))
        for path, lba, fsize in sorted(walk_iso9660(f), key=lambda t: t[1]):
            last = lba + max(0, (fsize - 1)) // SECTOR
            r0, r1 = region_of(regions, lba), region_of(regions, last)
            if r0 == r1:
                state = "ENCRYPTED" if r0[2] else "plain"
            else:
                state = "SPLIT %s..%s" % (
                    "enc" if r0[2] else "plain",
                    "enc" if r1[2] else "plain",
                )
            print("%-38s %-9s %-12d %s" % (path, hex(lba), fsize, state))


def already_decrypted(f, regions):
    """True if the encrypted regions read as plaintext already.

    A decrypted image keeps sector 0's region table verbatim - it still says
    which spans *were* encrypted - so the table alone cannot tell the two apart.
    The oracle can: if the known-magic sectors already read correctly, the
    ciphertext is gone.

    All-or-nothing on purpose. A half-decrypted or truncated image fails here and
    is treated as encrypted, so `extract` writes only its plain regions rather
    than a mix of real files and noise.
    """
    targets = oracle_targets(f, regions)
    if not targets:
        return False
    for path, lba, expect in targets:
        f.seek(lba * SECTOR)
        if f.read(SECTOR)[: len(expect)] != expect:
            return False
    return True


def cmd_extract(iso, outdir):
    with open(iso, "rb") as f:
        regions = read_regions(f)
        plain_image = already_decrypted(f, regions)
        if plain_image:
            print("image already decrypted (oracle passes on raw sectors)")
        for path, lba, fsize in walk_iso9660(f):
            last = lba + max(0, (fsize - 1)) // SECTOR
            if not plain_image and (
                region_of(regions, lba)[2] or region_of(regions, last)[2]
            ):
                print("skip  %-34s (encrypted)" % path)
                continue
            dest = os.path.join(outdir, path)
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            f.seek(lba * SECTOR)
            with open(dest, "wb") as out:
                left = fsize
                while left:
                    chunk = f.read(min(left, 1 << 22))
                    out.write(chunk)
                    left -= len(chunk)
            print("write %-34s %d bytes" % (path, fsize))


def oracle_targets(f, regions):
    """Files starting in an encrypted region whose first bytes we can predict.

    Two sources of expected plaintext, strongest first: this disc ships three
    files twice - once in PS3_GAME (plain region) and once in PS3_GAME/USRDIR
    (encrypted region) - so the plain twin gives a full 2048-byte crib. Anything
    else falls back to its format's magic.

    The twin crib assumes same-name same-size copies are byte-identical.
    """
    files = list(walk_iso9660(f))
    plain_by_name = {}
    for path, lba, fsize in files:
        if not region_of(regions, lba)[2]:
            plain_by_name.setdefault((os.path.basename(path).upper(), fsize), lba)

    out = []
    for path, lba, fsize in files:
        if not region_of(regions, lba)[2]:
            continue
        twin = plain_by_name.get((os.path.basename(path).upper(), fsize))
        if twin is not None:
            f.seek(twin * SECTOR)
            out.append((path + " (twin crib)", lba, f.read(SECTOR)))
            continue
        ext = os.path.splitext(path.upper())[1]
        if ext in MAGIC_BY_EXT:
            out.append((path, lba, MAGIC_BY_EXT[ext]))
    return out


def main(argv):
    parser = argparse.ArgumentParser(
        prog="ps3iso.py",
        description=__doc__.split("\n\n")[0],
    )
    commands = parser.add_subparsers(dest="cmd", required=True, metavar="command")
    for name, handler, arguments, help_text in (
        ("map", cmd_map, ["iso"], "print the region table and which file lands where"),
        ("extract", cmd_extract, ["iso", "outdir"], "pull the readable files out"),
    ):
        sub = commands.add_parser(name, help=help_text, description=help_text)
        for argument in arguments:
            sub.add_argument(argument)
        sub.set_defaults(handler=handler, arguments=arguments)
    args = parser.parse_args(argv[1:])
    return args.handler(*[getattr(args, a) for a in args.arguments])


if __name__ == "__main__":
    sys.exit(main(sys.argv) or 0)
