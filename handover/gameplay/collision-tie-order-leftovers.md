---
status: re-first
titles: [pulse, hd, 2048, omega]
updated: 2026-12-22
summary: "Left of the tie order: Pulse picks the highest triangle of a mesh, ours the lowest; 2048's own tie order; whether 2048 uses .vex or .col."
size: S (50)
difficulty: medium (40)
---

# What the collision tie order left open

Evidence: [collision.md](../../docs/formats/collision.md#a-floor-under-a-magstrip).

## Open

- **Triangle ties on Pulse.** The original reports the highest-numbered triangle
  of a mesh at equal distance, ours the lowest
  ([evidence](../../docs/ghidra/functions/psp-pulse-usa/collision.md#equal-distances)).
  HD's is the lowest, as ours. Changing it can move every Pulse race's state
  hash, so it needs its own lane and a physics comparison.
- **2048's and Omega's own order is unread.** Both inherit HD's. It shows only on
  Modesto Heights reversed (48 triangles). 2048 queries a k-d tree, not a
  broadphase list, so HD's order may not carry over.
- **Which file 2048's physics uses** where its `.vex` and `.col` differ (Zone 1
  and 2 walls, Talon's forward) rests on a confidence-75 load path
  ([2048-collision.md](../../docs/formats/2048-collision.md#against-hds-own-copy)).

## Next Steps

1. Read the k-d leaf walk's accept test in the Vita executable: strict or not,
   and which way a leaf's run is walked.
2. Put a triangle order beside `oag_physics::collide::Tie` and count how many
   Pulse circuits hash differently under it before deciding to wire it.
