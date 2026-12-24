---
status: ready-to-wire
titles: [pulse, pure]
updated: 2026-12-25
summary: "Run PpssppImportSymFile against a live Ghidra project and re-run apply-names; 395 harvest addresses unexamined"
difficulty: medium (30)
---

# PPSSPP symbol bridge: export and harvest land, the Ghidra import direction does not

Export (`scripts/export-ppsspp-sym.py`) and harvest (`scripts/harvest-ppsspp-symbols.py`) work;
[ppsspp-symbol-bridge.md](../../docs/reverse-engineering/ppsspp-symbol-bridge.md) is the record,
with the offset (`0`), the names the import overwrites and the before and after table. The live
rename calls and a crash (`hle.func.remove` then `hle.func.add` at one address) are in
[ppsspp-debugger.md](../../docs/reverse-engineering/ppsspp-debugger.md), "Naming a function live".

## Open

- `PpssppImportSymFile` has never been run against a Ghidra project.
- The PPSSPP-detected addresses with no `names.tsv` row are unexamined (libc and math, plus
  `expensive_wipeout_pulse` at `0x08833edc`); `hle.func.scan` was never exercised.

## Next Steps

1. `scripts/export-ppsspp-sym.py <binary>`, run `PpssppImportSymFile` with offset `0`, then
   `just apply-names` to repair the overwritten names and `scripts/audit-ghidra-names.py`.
