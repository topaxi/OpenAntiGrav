---
status: re-first
titles: [2048, omega]
updated: 2026-12-25
summary: "GXP: ldst and sop2m are refused, eight header words are unnamed, and no program is bound to its shader name"
---

# 2048's GXP programs: what the reader does not say

The containers and the USSE instruction stream are read
([gxp.md](../../docs/formats/gxp.md), `scripts/vita-gxp.py`, `scripts/vita-usse.py disasm`,
`oag_rcs::gxp`).

## Open

- `ldst` (288 words) and `sop2m` (28) are refused by name, in 100 programs; `tst`'s sign and zero
  fields and `branch`'s offset unit are raw.
- Header words `+0x2c`, `+0x30`, `+0x38`, `+0x5c`, `+0x64`, `+0x68`, `+0x98`, `+0xa8` vary and have
  no meaning. `+0x64` correlates with a value in the container records on three programs.
- Which of an executable's programs is which name (confidence 40, nothing named). The base eboot
  embeds 111 containers against 67 names; the v1.04 patch's counts agree but the order stops matching
  around the twentieth.

- `track_proximity_shadow_fp` was never read from its listing
  ([shadows.md](../../docs/rendering/shadows.md) knows only that it binds no parameter named
  "shadow"). The road's shadow law is measured without it, so this is curiosity, not a picture.

## Next Steps

1. To bind names, parse the SCE relocation segment (third program header, `LOOS+0xfffff01` at file
   offset `0x540ae0`, `0x3e13` bytes) or read the `MOVW`/`MOVT` pairs in the registration code. The
   Ghidra side has the same need
   ([2048s-vita-eboots-are-imported-re-not-started.md](2048s-vita-eboots-are-imported-re-not-started.md)).
