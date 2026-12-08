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
   1. Light range or gain (capture, about 2 hours). With the sun at 0 ours' road is darker than the original (41/39/38 against 96/65/57); with the lights on ours is +10.5 red brighter, a sign flip that points at the light's gain or falloff. Recipe: in Vita3K zero one grid car's light colour (record `+0x0c` in the `0x816aea60` list, via `/proc/<pid>/mem`) and compare the drop in `road_right` with ours' per-slot drop on `engine-light.md`; a ratio other than 1 is the gain error.
   2. Receiver combine (read, about 1 hour, Ghidra or `vita-usse.py disasm`): the vertex light's weight in fragment `#22` word 20-21, where it joins the sum before `* D^2`; confirm ours multiplies by `D^2` the same way.
   3. Per-vertex falloff (read plus scratch, about 2 hours): the original evaluates `max(0, 1 - d/range)` per vertex and interpolates; compare per-vertex against per-pixel falloff on `fc16` #996/#997, where large road quads undersample it.
