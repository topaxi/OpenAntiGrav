---
status: ready-to-wire
titles: [pulse]
updated: 2026-12-26
summary: "Pulse PS2 draws no weather mist in ours: the disc ships Mist.pct and the loader asks only for Mist.mip"
categories: [rendering]
---

# Pulse PS2: the weather's mist overlay is not drawn

## Open

- A race on PS2 `07`, `11` or `14` reports `mist: Data\Tex\ScreenFX\Mist.mip: not in the archive set ... not drawn`.
  The disc has `Data\Tex\ScreenFX\Mist.pct` (hash `58b509b8` in `54748/WADS2.WAD`), the rewrite
  `Texture_FindOrLoad` makes (`docs/formats/ps2-texture.md`). Checked by rendering one view with the mist at
  opacity `0` and `0.3`: identical pixels.
- The original's veil is faint there (about 0.5 of 255 in flat areas), so a player would hardly see the difference.
- The original's two layers read as never stepped in every savestate
  (`docs/ghidra/functions/psp-pulse-usa/weather.md`, "Where PS2 keeps it in memory"). Whether the PS2 mist moves
  is not read.

## Next Steps

1. Let the weather loader try the `.pct` name as `crates/raceplay/src/load/caustic.rs` does, with a PS2 ground truth.
2. Read the PS2 mist's step before giving it the PSP's motion, then take the PS2 weather-on pairs again
   (`scripts/pcsx2-tour.py --rebuild --weather read`) and drop the caveat `scripts/ps2_weather.py` records.
