---
status: re-first
titles: [pulse, hd, 2048, omega]
updated: 2026-12-22
summary: "Pulse and HD rank ray hits by plane distance, ours along the ray; 2048's own tie order; whether 2048 uses .vex or .col."
size: S (50)
difficulty: medium (40)
---

# What the collision tie order left open

Evidence: [collision.md](../../docs/formats/collision.md#a-floor-under-a-magstrip).

## Open

- **Pulse ranks hits by plane distance, ours by distance along the ray.** The original keeps the
  triangle whose plane is nearest the ray's start and never reports a back face; read live, 95
  ([evidence](../../docs/ghidra/functions/psp-pulse-usa/collision.md#equal-distances)). "The highest
  triangle wins" holds only for distances equal to the bit. The whole law moves `07_Track` both ways
  and no other race, and no recorded trace. HD (static, 80) and PS2 Pulse (static, 84) rank the same.
- **2048's and Omega's own order is unread.** Both inherit HD's. It shows only on
  Modesto Heights reversed (48 triangles). 2048 queries a k-d tree, not a
  broadphase list, so HD's order may not carry over.
- **Which file 2048's physics uses** where its `.vex` and `.col` differ (Zone 1
  and 2 walls, Talon's forward) rests on a confidence-75 load path
  ([2048-collision.md](../../docs/formats/2048-collision.md#against-hds-own-copy)).

## Next Steps

1. Read the k-d leaf walk's accept test in the Vita executable: strict or not,
   and which way a leaf's run is walked.
2. Leave the plane-distance ranking unwired on Pulse unless a circuit shows a difference (decided
   2026-12-22): the only race it moves is `07_Track`, almost only through our own speed planner, no
   recorded trace moves, and the ray query is hot (its search prunes by distance along the ray, which the
   plane ranking does not allow). Before wiring it, measure that cost and keep the planner on our own rule.
