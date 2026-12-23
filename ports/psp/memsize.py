# Adds `MEMSIZE=1` (the large memory, on a PSP-2000 and later) to a PARAM.SFO; cargo-psp's
# `mksfo` does not know the key.
import struct, sys

path = sys.argv[1]
data = open(path, "rb").read()
magic, version, keys, values, count = struct.unpack_from("<4sIIII", data)
assert magic == b"\0PSF"
entries = {}
for i in range(count):
    key, kind, length, space, value = struct.unpack_from("<HHIII", data, 20 + 16 * i)
    name = data[keys + key : data.index(b"\0", keys + key)]
    entries[name] = (kind, length, space, data[values + value : values + value + space])
entries[b"MEMSIZE"] = (0x0404, 4, 4, struct.pack("<I", 1))
index, names, table = b"", b"", b""
for name, (kind, length, space, value) in sorted(entries.items()):
    index += struct.pack("<HHIII", len(names), kind, length, space, len(table))
    names += name + b"\0"
    table += value.ljust(space, b"\0")
names += b"\0" * (-len(names) % 4)
keys = 20 + len(index)
header = struct.pack("<4sIIII", magic, version, keys, keys + len(names), len(entries))
open(path, "wb").write(header + index + names + table)
