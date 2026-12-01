---
status: re-first
titles: [hd, 2048, omega, pulse]
updated: 2026-12-01
summary: "Quake ride wired on HD, 2048, Omega; per-chunk lift choice, 2048 camera rig and HD hull-hide are unread"
difficulty: medium (40)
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
4. **HD's ride is wired** (2026-12-01,
   [quake.md](../../docs/ghidra/functions/ps3-hdfury-eu/quake.md), "The lift's law"). Left over:
   why the original stops drawing the hull at the top of the lift (ours keeps it drawn); our road
   wave may still trail the original's (the start distance is now the measured 28.1, which closes
   about 13 of the 3 to 19 units that were left; not re-read against the registers); the internal
   view was never watched live; ours measures the rise by course distance with no road-width test.
   **The firer's own lift is matched** (2026-12-01, `quake-own-lift`): the original lifts its own
   firer by at most 0.73 units from the grid and the wave starts 28.1 units ahead of it, where ours
   used 15 (peak 4.1); `QuakeHit::WaveRise::lead` carries it. Still unread: why `Quake_Init`'s
   `15.0` becomes about 28, Pulse's own start distance (ours 15, the Pulse firer's `h` is 0 in ours
   and, static, in the original: not read on PPSSPP, 30 minutes with `scripts/psp-fire-weapon.py`),
   the chase eye's rise in the first ticks at the original (the camera pick failed on those
   frames; the ring dump per tick of `--shots` is the way), and a driving capture at 60 Hz (the
   emulator stepped two frames a tick while the craft moved, so the lift's frame-rate dependence is
   read from the law, not measured).
7. **Which chunks 2048 and Omega draw as `StaticQuake`** is unread (their ride is wired
   2026-12-01, [quake.md](../../docs/ghidra/functions/ps3-hdfury-eu/quake.md), "2048 and Omega").
   Ours lifts road shapes by name (chosen); scenery beside the road stays still where HD leans
   it. Also unread there: the program's arithmetic (HD's runs), 2048's camera rig update (taken
   from Omega's), and the quake fire's extents (`WO_QUAKE`) on both.
   Leads for the per-draw gate (unread whether it is the wave's amplitude or position, a material
   parameter, or the engine's class choice per chunk): on 2048, `0x81032b92` fills a block per
   wave slot at `0x816a4e00` (stride `0x58`) and `0x81032b7e` sets an active byte at `+0x50`
   (`0x816a4e50`); who reads that byte is the next step (a lead, not shown to be the gate). The
   class hash slot `0x818ade28` has no direct reader, only the registration at `0x812020d8`. HD
   differs: only materials that ship a `StaticQuake` row can draw with it (381 of 1,632), and its
   per-chunk choice is unread too; on 2048 every circuit material ships the program, so the
   material restricts nothing. The vertex program's code is undecoded on 2048 and Omega.
5. ~~**Pure** camera lift~~ - closed 2026-10-26: held level, **chosen**. Pure's own camera path is
   still unread; if it is ever read and rises, flip `crates/pure`'s `quake_hit` back to
   `WaveHeight` with the measured origin.
8. **A taller road wave on QUAKE LIFTS SHIPS (`graphics.quake_fx`, Pulse and Pure)** is not
   possible yet (maintainer, 2026-12-01: closer to the original is wanted, no taller ride alone).
   The chase eye already clears the lifted road by about one unit at HD's own height
   (`quake_orientation_ground_truth`); a uniform 1.2x on road and ride put the Pulse PS2 Far eye
   0.21 under the road (1.18: -0.09, 1.15: +0.09; clearance falls about 6 units per 1.0 of
   scale). The chase eye must be lifted by the extra road amplitude first: about an hour.
6. **`QuakeStats::radius`** is copied by the original into the firing record's `+0x190` at
   fire time and that copy's reader is unidentified (recipe on the evidence page). Nothing in
   ours reads it now.

## Next Steps

1. Item 7: find where 2048 (`wo.VBE.StaticQuake`, registered at `0x812020d8`) or HD picks the
   vertex class per chunk.
2. Item 1 waits on a rear-view camera existing at all.
