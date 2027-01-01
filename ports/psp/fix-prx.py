# `cargo psp`'s `prxgen` makes one load segment of the linker's several and assumes that they
# were laid out in the file as in memory. With the real `std` one is not: each section goes
# back to where the one segment will load it from.
import struct, sys

path = sys.argv[1]
old = open(path, "rb").read()
new = bytearray(old)
phoff, shoff = struct.unpack_from("<II", old, 28)
shentsize, shnum, shstr = struct.unpack_from("<HHH", old, 46)
kind, start, vaddr = struct.unpack_from("<III", old, phoff)
assert kind == 1 and vaddr == 0
names = struct.unpack_from("<10I", old, shoff + shstr * shentsize)[4]
moved = 0
for i in range(shnum):
    at = shoff + i * shentsize
    name, sh_type, flags, address, offset, size = struct.unpack_from("<6I", old, at)
    if not flags & 2 or sh_type == 8:
        continue
    wanted = start + address
    if wanted != offset:
        assert wanted < offset
        new[wanted : wanted + size] = old[offset : offset + size]
        struct.pack_into("<I", new, at + 16, wanted)
        moved += 1
    if old[names + name :].startswith(b".rodata.sceModuleInfo\0"):
        struct.pack_into("<I", new, phoff + 12, wanted)
print("sections moved:", moved)
open(path, "wb").write(new)
