---
status: measure
titles: [2048]
updated: 2026-12-08
summary: "Per-draw light selection is wired (2048 mall 21.10 to 19.65); open: the in-race list order, authored bounds, Empire Climb road_right +7.4"
size: M (60)
difficulty: medium (55)
---

# 2048's per-draw light selection: what is left after the wire

`docs/ghidra/functions/vita-2048-eu-v104/engine-light.md`, "The per-draw selection measured in a scratch build" has the numbers: `mall` whole-frame bias +2.92 to +0.24, `road_left` +9.5 to +4.8,
`road_bottom_l` +19.1 to +10.4, `road_right` +5.5 to +0.6; `empire-climb` is unchanged (14.00, `road_right` +7.40).

## Open

- Landed: the per-draw selection on 2048 and Omega (`engine-light.md`, "The per-draw selection, wired"): `mall` 21.10 to 19.65, `empire-climb` 14.00 unchanged; Omega `empire-climb-2048` 35.99 to 35.96,
  `queens-mall-2048` 42.22 to 42.60.
- Order after the start is unread: the grid order is kept (`Race::engine_light_cap_order`), chosen. Read it from Vita3K (`0x816aeee0` count, `0x816aea60` records) on a frame past the countdown.
- The bound is the loader's vertex box, not the authored `0x20`-byte record (equal where checked); a node-bound (moving) submesh keeps every light.
- Omega's `queens-mall-2048` moves 0.38 the wrong way: read it after the order above is known.

## Next Steps

1. Read the in-race candidate order from Vita3K (about 1 hour, capture).
2. The Empire Climb `road_right` +7.4 residual (+10.5/+6.4/+4.3 RGB, ours too bright and red) is not the selection. Candidates, ranked, unmeasured:
   1. ~~Light range or gain~~ measured 2026-12-08 (`engine-light.md`, "The light's gain against the original, measured"): ours' eight lights add about 15 to 20 % too much to the road (all-lights contribution original / ours 0.76 to 0.93 linear, equal in R, G, B; unlit road agrees to 0.9 to 2.6 grey), the lights are 76 % of `road_right`'s residual and about half of `road_left`'s and `road_bottom_l`'s. Each single light is low by about the same (slot 7 0.79 to 0.90, the player 0.81 to 1.04), so gain and falloff are not separated. Confidence 65.
   2. ~~Receiver combine~~ read 2026-12-08 (`engine-light.md`, "The receiver combine read against ours"): vertex program #21 and fragment #22 agree with ours; no factor there. Now first: the engine's upload of `DiffuseVertexLight0diffuse` / `DiffuseVertexLight0position.w` (read plus one live memory read, about 2 hours): a scale on the colour or a different `1/range` there is the remaining uniform-weight candidate.
   3. Per-vertex falloff (read plus scratch, about 2 hours; only if 2 leaves a gap or the cells above get a third boot that shows the far light higher than the near one): evaluate `max(0, 1 - d/range)` per vertex of `fc16` #996/#997 and interpolate, against ours per pixel; the targets are `road_right` -23.3 (original) against -25.8 (ours) grey for slot 7.
