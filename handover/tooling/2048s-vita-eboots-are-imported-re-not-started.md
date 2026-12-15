---
status: ready-to-wire
titles: [2048]
updated: 2026-11-14
summary: "Confirm auto-analysis on the two USA 2048 programs (eu-base is done)"
difficulty: easy (30)
---

# 2048's four Vita eboots are decrypted and imported; loose ends from getting there

2026-08-26. All four of WipEout 2048's `eboot.elf` (base + patch v1.04, USA +
EU) are genuinely plaintext ARM ELF32 and open in Ghidra via VitaLoaderRedux:
`ARM:LE:32:v7`, base address `0x81000000`, named `.text`/`.data`/`VarImport`
blocks, real function counts after auto-analysis (five figures on the patch
build). Program paths: `/vita-2048-eu-v104/eboot.elf` (target of record - EU
over USA and patch over base are both explicit policy here, the same
`psp-pulse-eu`-is-corroboration-only precedent extended to two axes instead
of one), `/vita-2048-usa-v104/eboot.elf`,
`/vita-2048-eu-base/eboot.elf`, `/vita-2048-usa-base/eboot.elf`
(corroboration-only).

**Update, same day**: `docs/ghidra/functions/vita-2048-eu-v104/` and its
`BINARY_PROGRAMS` entries now exist - the first RE pass named `Game_Main` and
`GameRoot_Construct`. See
[game-boot.md](../../docs/ghidra/functions/vita-2048-eu-v104/game-boot.md) for
the boot allocator and manager/root constructors that thread went on to name,
and [vita-2048-eu-v104/README.md](../../docs/ghidra/functions/vita-2048-eu-v104/README.md#the-lineage-question-is-answered-confirmed)
for the codebase-lineage question it raised, now confirmed. What's left here
is loose ends unrelated to either.

**`FixupVLRImportThunks.java` is resolved, 2026-09-04**: checked directly
against `eu-v104` (already fully auto-analyzed) rather than left open -
VitaLoaderRedux's loader and NID Analyzer already assign systematic
`Library_NID` names to import thunks and their call sites without it, so the
script's fallback case doesn't apply here. Evidence in
[toolchain.md#vita](../../docs/reverse-engineering/toolchain.md#vita).

## Open

Nothing beyond the steps below.

## Next Steps

- `eu-base` is analysed (12,281 functions, open in Ghidra, 2026-11-14). The
  two USA programs (`/2048/eboot-vita-2048-usa-v104.elf`, `usa-base`) are not
  open and their project version is 3, the import's own, so analysis is
  unconfirmed for both: open each, read `get_function_count` (expect about
  12,4xx, the import alone gives 1,197), run `run_analysis` if low, then
  `save_program`. Corroboration only, not urgent.
