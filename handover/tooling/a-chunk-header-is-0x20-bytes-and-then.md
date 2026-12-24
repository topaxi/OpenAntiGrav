---
status: parked
titles: [hd]
updated: 2026-12-25
summary: "HD chunk load-arm opcodes 0x12, 0x16, 0x03 unidentified; the draw submit's kind sort key is not modelled"
---

# HD chunk header: the leftover opcodes and the submit's sort key

The surface table and the world or node-local byte are read and drawn:
[rcsmodel.md](../../docs/formats/rcsmodel.md),
[visibility.md](../../docs/ghidra/functions/ps3-hdfury-eu/visibility.md).

## Open

- Opcodes `0x12`, `0x16` and `0x03` in the draw submit's load arms are unidentified
  (visibility.md, around arm 1 at `0x003eff2c`).
- The submit folds the chunk kind into a sort key and keeps kind 2 chunks out of two of five draw
  buckets. We model neither.

## Next Steps

1. Read the two switch arms' consumers, only if an HD draw-order difference points here.
