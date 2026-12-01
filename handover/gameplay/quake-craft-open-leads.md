---
status: ready-to-wire
titles: [hd, pulse]
updated: 2026-12-01
summary: "Quake: HD lifts the chase eye and hull and ours does not (camera goes under the road); read the writer of ship+0x6a24, then wire"
difficulty: medium (30)
---

# What a Quake does to the craft it reaches: open leads

**Status: wired 2026-10-26 (`quake-wire`), leads left.** Evidence:
[cannon-quake-leachbeam.md](../../docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md),
section "2026-10-26: what a Quake does to the craft it reaches".

Landed: each craft carries `Ship::quake_lift` (`h += (raw - h) * 8 * dt`, every tick, kept
decaying after the wave expires); the hit lands on the rising edge of `h > 0.1` in place of the
flat `radius` test; a laid mine trips on the raw height `> 0.1`; the cockpit eye rises by `h`
along the ship's up (`oag_render::camera::internal::eye`). Per title as
`oag_title::weapons::Weapons::quake_hit` (`QuakeHit::WaveHeight`, Pulse measured, the rest
inherited, see the "Checked axes" row in `docs/gameplay/weapon-lineage.md`). No kick and no
body ride: the original does neither. **Pure holds the eye level** (2026-10-26,
`pure-no-quake-lift`; `QuakeHit::WaveHeightEyeLevel`, the maintainer's rule "in Pure this does
not exist", chosen) over the same inherited gate.

## Open

1. **No rear-view camera exists in ours** (`<BackwardCamera>`), so its lift is not applicable
   until one does. When it lands it adds `h` to the eye's world `y` and builds the aim from the
   lifted eye (`Ship_UpdateBackwardCamera`, `0x0883f7b8`).
3. **One-frame lag.** The original's rigs read last frame's `h`; ours reads the value after the
   tick, one tick later. Chosen, not measured, and invisible at 60 Hz; reproduce it only if a
   matched capture shows a difference.
4. **HD lifts the chase eye and the drawn hull, ours does not** (measured 2026-12-01,
   [quake.md](../../docs/ghidra/functions/ps3-hdfury-eu/quake.md), "The camera and the drawn hull
   ride the wave"): ours puts the chase eye up to 4 units under the drawn road, which is the
   "camera sees through the track" report from play. HD's lift is a per-craft float at
   `ship + 0x6a24` that reaches the amplitude in about 3 ticks, holds, and falls 30 units/s: not
   Pulse's law that HD inherits today. Its **writer is unread** (find the stores with displacement
   `0x6a24`). Also unmeasured: the internal view and a rival's hit on HD, and why the original does
   not draw the hull at the top of the lift. Ours also trails the original's road wave by 18 to 34
   units at the same age (15 of it the launch lead).
5. ~~**Pure** camera lift~~ - closed 2026-10-26: held level, **chosen**. Pure's own camera path is
   still unread; if it is ever read and rises, flip `crates/pure`'s `quake_hit` back to
   `WaveHeight` with the measured origin.
6. **`QuakeStats::radius`** is copied by the original into the firing record's `+0x190` at
   fire time and that copy's reader is unidentified (recipe on the evidence page). Nothing in
   ours reads it now.

## Next Steps

1. Item 4: read the writer of `ship + 0x6a24`, then wire HD's own lift (chase eye and hull).
2. Item 1 waits on a rear-view camera existing at all.
