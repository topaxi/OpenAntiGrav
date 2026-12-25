---
status: parked
titles: [2048]
updated: 2026-12-25
summary: "2048 races; unread fields remain in rcsmodel section B, the WO Track point tail and the collision tree"
---

# 2048's track and model containers: the fields still unread

`WO Track`, `track_col.col` and `.rcsmodel` are read and 2048 races textured
([track.md](../../docs/formats/track.md), [2048-collision.md](../../docs/formats/2048-collision.md),
[2048-rcsmodel.md](../../docs/formats/2048-rcsmodel.md)). Nothing here blocks a picture known today.

## Open

- `.rcsmodel`: the function that consumes the vertex declaration is unlocated (it would confirm the
  `normal`, `tangent` and `Uv1` type codes); the rest of section B, the high word of the 64-bit hash
  and the words at `-0x20`, `-0x10`, `-0x08` beside the material index are unread
  (2048-rcsmodel.md, "What is not decoded").
- `WO Track` point bytes `0x58`, `0x59`, `0x5e`, `0x5f` are unplaced, and `cathedral` has a section
  id of 9 against 6 `section` nodes. The point reader in the executable is unlocated.
- Collision: the k-d node's `+0x12` half-word is one value per file; surface bytes 10, 11, 12 are
  placed as drivable floor on measurement, and no `.vex` class produces them.

## Next Steps

1. Only when a picture or a handling difference points at one of these fields.
