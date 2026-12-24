---
status: re-first
titles: [hd, 2048, omega, pulse]
updated: 2026-12-24
summary: "Quake ride wired on HD, 2048, Omega; HD's per-chunk lift choice and hull-hide are unread"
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

1. **Look-back.** Ours poses every title with Pulse's rig, lift on world `y`. The HD family lifts along
   the craft's up: the thread is `handover/rendering/hd-family-backward-camera-rig.md`.
3. **One-frame lag.** The original's rigs read last frame's `h`; ours reads the value after the
   tick, one tick later. (2048 and Omega have no such lag: their rigs read the same tick's.) Chosen, not measured, and invisible at 60 Hz; reproduce it only if a
   matched capture shows a difference.
4. **HD's ride is wired** (2026-12-01,
   [quake.md](../../docs/ghidra/functions/ps3-hdfury-eu/quake.md), "The lift's law"). Left over:
   why the original stops drawing the hull at the top of the lift (ours keeps it drawn); the internal view was never watched live; the original's frame is washed
   orange around the wave and ours is not. The wave's place is **closed** (2026-12-24, "Where the wave
   stands": within 0.41 units of the registers from 0.58 to 4.07 s).
   **The firer's own lift is matched** (2026-12-01, `quake-own-lift`): the original lifts its own
   firer by at most 0.73 units from the grid, ours by 0.77. Still unread: Pulse's own start distance (ours 15, the Pulse firer's `h` is 0 in ours
   and, static, in the original: not read on PPSSPP, 30 minutes with `scripts/psp-fire-weapon.py`),
   the chase eye's rise in the first ticks at the original (the camera pick failed on those
   frames; the ring dump per tick of `--shots` is the way), and a driving capture at 60 Hz (the
   emulator stepped two frames a tick while the craft moved, so the lift's frame-rate dependence is
   read from the law, not measured).
9. **A laid Bomb trips on a passing Quake** in HD (`0x0012ea74` asks `Quake_SpanIntensityAt`) and in 2048
   (one of two weapon bodies above `0.1`); ours trips the Mine alone. Read the Bomb's threshold and what the
   trip does, then wire it beside `advance_quake`. Pulse's Bomb: not checked.
7. **Which chunks HD draws as `StaticQuake`** is unread. 2048 and Omega are settled and wired (a static
   shape named `wohdtrack`, [quake.md](../../docs/ghidra/functions/ps3-hdfury-eu/quake.md), "Which
   chunks lift"), and so is 2048's camera. HD has no `wohdtrack` string; Omega compares the letters
   inline, so look for that in HD's environment load before anything else. Only materials that ship a
   `StaticQuake` row can draw with it there (381 of 1,632). Left on 2048 and Omega: the vertex
   program's arithmetic (HD's runs) and the quake fire's extents (`WO_QUAKE`).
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

1. Item 7: find where HD picks the vertex class per chunk. 2048's counterpart is `TrackPass_FilterSubmesh`.
2. Item 1 is `handover/rendering/hd-family-backward-camera-rig.md` for the HD family.
