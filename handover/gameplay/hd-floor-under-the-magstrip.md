---
status: re-first
titles: [hd, 2048, omega]
updated: 2026-12-22
summary: "Our raycast picks Floor over the coincident MagFloor on two reversed layouts, so the strip may not hold; the original's tie is unread."
size: S (50)
difficulty: medium (40)
---

# A floor under a magstrip

Evidence: [collision.md](../../docs/formats/collision.md#a-floor-under-a-magstrip).

## Open

- HD Chenghou Project reversed (785 triangles) and Modesto Heights reversed (48)
  author `Floor` on the corners of `MagFloor`; 2048 and Omega repeat Modesto's.
  Our equal-distance rule picks `Floor`, so the maglock probe would miss. No race
  was driven there to see it.
- Which surface the original's raycast returns for two hits at one distance, on
  PS3, Vita and PSP, is unread. Nothing is changed until it is.
- Where 2048's `.vex` and `.col` differ (Zone 1 and 2 walls, Talon's forward),
  which one its physics uses rests on a confidence-75 load path
  ([2048-collision.md](../../docs/formats/2048-collision.md#against-hds-own-copy)).

## Next Steps

1. Drive Chenghou Project reversed in ours and watch `mag_lock_blend` over the
   strip, against 2048's copy of it, where only `MagFloor` is authored.
2. Read the tie in the original's collision query (HD EBOOT or the Vita one),
   then change the collider order only if it says `MagFloor` wins.
