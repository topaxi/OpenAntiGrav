---
status: ready-to-wire
titles: [2048]
updated: 2026-12-08
summary: "2048 vertex lights: keep the first six overlapping a draw's submesh box, grid order; mall pair 21.10 to 19.65, Empire Climb unchanged"
size: M (60)
difficulty: medium (55)
---

# 2048's vertex light takes the first six overlapping a draw's box

`docs/ghidra/functions/vita-2048-eu-v104/engine-light.md`, "The per-draw selection measured in a scratch build" has the numbers: `mall` whole-frame bias +2.92 to +0.24, `road_left` +9.5 to +4.8,
`road_bottom_l` +19.1 to +10.4, `road_right` +5.5 to +0.6; `empire-climb` is unchanged (14.00, `road_right` +7.40).

## Open

- Wire it properly. The scratch build baked a per-vertex mask into `GpuVertex::quake` in the circuit's `psp2` build and skipped masked lights in `spu_light_sum`; production wants a real per-draw
  light mask (a vertex lane or a per-draw uniform), recomputed from the frame's lights each tick (the bounds are static for a static submesh; the lights move after the start).
- Bounds: the loader's vertex box of a static submesh equals the original's authored `0x20`-byte bound record where checked (`fc16` #996/#997); a node-bound submesh (moving) needs its bound at the
  pose, left unmasked in the scratch.
- Order: the live candidate list is the grid order `[1..7, 0]` on Empire Climb (read); `mall`'s is inherited. After the start the list spreads out along the track: unread, matters only once a
  race is past the countdown. Read it from Vita3K (`0x816aeee0` count, `0x816aea60` records) before wiring the in-race frames.
- Omega's selector: one Ghidra pass (`eboot.bin`, the producers' inlined append and the draw loops); Omega re-ships 2048's circuits.
- Gate: the pair `mall` must go from 21.10 to about 19.65 and `empire-climb` stay 14.00; a test that fails if the cap is dropped (a submesh box overlapping 8 lights draws 6).

## Next Steps

1. `oag-wire` on opus or sonnet: per-draw mask, tests, quote the gate. About half a day.
2. Then the Empire Climb `road_right` +7.4 residual (+10.5/+6.4/+4.3 RGB, ours too bright and red) is not the selection. Candidates, ranked, unmeasured:
   1. Light range or gain (capture, about 2 hours). With the sun at 0 ours' road is darker than the original (41/39/38 against 96/65/57); with the lights on ours is +10.5 red brighter, a sign flip that points at the light's gain or falloff. Recipe: in Vita3K zero one grid car's light colour (record `+0x0c` in the `0x816aea60` list, via `/proc/<pid>/mem`) and compare the drop in `road_right` with ours' per-slot drop on `engine-light.md`; a ratio other than 1 is the gain error.
   2. Receiver combine (read, about 1 hour, Ghidra or `vita-usse.py disasm`): the vertex light's weight in fragment `#22` word 20-21, where it joins the sum before `* D^2`; confirm ours multiplies by `D^2` the same way.
   3. Per-vertex falloff (read plus scratch, about 2 hours): the original evaluates `max(0, 1 - d/range)` per vertex and interpolates; compare per-vertex against per-pixel falloff on `fc16` #996/#997, where large road quads undersample it.
