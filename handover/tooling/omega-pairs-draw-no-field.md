---
status: re-first
titles: [omega]
updated: 2026-12-10
summary: "Omega pairs draw no rivals: wipeout-pc-omega-pair.py needs a --field like 2048's; racer table known, craft offsets not"
---

# Omega compare pairs draw no field

2048's `vita-2048-pair.py --field` now draws the original's rivals and HUD numbers in ours
(`docs/ghidra/functions/vita-2048-eu-v104/race-field.md`). Omega's pairs
(`scripts/wipeout-pc-omega-pair.py`, the `wipeout_pc` native port) still pose the player alone.

## Open

- Omega's racer table is known (`0x01a07390`, stride `0x9b0`, 8 rows, `+0x00` the craft;
  `docs/ghidra/functions/ps4-omega-eu/patch-v107-addresses.md`), and row 0's pose is read live.
- Not traced on Omega: each row's pose for the other seven, the place, the race clock, the
  craft's team (`modellocation`) and the presented-frame lag under `SIGSTOP`.

## Next Steps

1. In the port, read rows 1..7 at the offsets row 0 uses and check them against the picture.
2. Find the place and clock words by the HUD's POS and TOTAL at two stops (the 2048 page's method).
3. Give `wipeout-pc-omega-pair.py` a `--field` writing `field.csv` with `compare_env.write_field_csv`.
