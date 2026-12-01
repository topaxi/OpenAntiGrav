---
status: measure
titles: [pulse, hd, omega, 2048]
updated: 2026-11-30
summary: "Open: travel sweep own-box meeting, HD Missile 0.75 first update, uncaptured cage and opponent-box cases, blast drains"
size: S (50)
difficulty: medium (55)
---

# Projectiles leave the track on a bank or a ramp; the original ends them at the collision cage

2026-11-11, lane `weapon-bank-follow` (a measurement, nothing wired, stopped by the maintainer
before a wire lane was drawn). Maintainer report: "on tilted track our weapons (plasma and others)
fall off the track along gravity, instead of following the track as in the originals." **True.**
Evidence, numbers, the law and the starting states for tests:
[rocket-visuals.md](../../docs/ghidra/functions/psp-pulse-usa/rocket-visuals.md#2026-11-11-code-4-is-the-collision-cage-and-what-a-bank-does-to-every-flyer-weapon-bank-follow)
(read that section first), with the per-weapon parts on `plasma.md`, `missile.md`, `shuriken.md`,
`cannon-quake-leachbeam.md` and `collision-cage.md` (each has a 2026-11-11 section), and the player
summary on [projectile-floor.md](../../docs/gameplay/projectile-floor.md).

What is settled:

- The ride laws agree. From the original's own states (PPSSPP, Moa Therma White's 85 degree bank),
  one update of ours lands on the original's next position to 0.000 unit: Rocket 48 of 48, Cannon
  24 of 24, Shuriken 57 of 57; Plasma within 0.012 once it rides.
- The fault is a missing law: `Collision_SweepSegment`'s second query (`Cage_TestSweepEnd`,
  `0x08832134`) tests the segment's end against the collision cage and returns code `4`. Our own
  ported cage reproduces all 1,187 recorded calls (17 of them `4`, boundary points to 0.000).
  Confidence 94.
- Capture tool: `scripts/psp-projectile-sweeps.py` (usage in its docstring; needs a private
  PPSSPP from `scripts/ppsspp-start.sh` and a grid save state from `data/saves/pulse-psp/`).

## Open

- The Cannon's muzzle speed has one reading from the original: `psp-projectile-sweeps.py --player-fire-frame 120
  cannon` from a parked craft should read 375.0 units/s.
- The Disruptor's advance is unread (it and the Cannon keep the craft's up).
- HD's floor arms and Plasma fall are static reads: no capture puts a floor across an HD sweep.
- The Missile's per-update floor-arm states and the Rocket's ramp-face exit were never recorded, so those Pulse arms
  have unit tests only (record with `psp-projectile-sweeps.py` on Outpost 7's ramp and a Missile on Moa Therma).
Ranked by what a player sees. Item 3 is a recovered law with a smaller effect; 7 is what
was not measured.

1. ~~The cage test in the probe and the travel sweep (the report itself).~~ **Wired 2026-11-11**
   (lane `projectile-cage-wire`, see Done). What stays open from it: the Missile's MAX_BOUNCES
   wall end carries `blast: true` while its cage end spends none (the `0x14` teardown reaches the
   explosion and no damage); no capture has produced a Missile's sweep `4`; `CageEffect_Spawn` on a
   projectile's cage hit is not drawn.
3. ~~The first probes of a projectile miss on the firing craft's box collider.~~ **Wired 2026-11-13**
   (lane `pulse-own-craft-box`, see Done). Open from it: the travel sweep's own box meeting (65: same
   function, no reading of its own), an opponent's box wired 2026-11-30 but never captured (75 on
   Pulse, static on HD and Pure), HD's box wired, and the 2,302-probe replay as a Rust test: it cannot be ported until someone re-captures the 56 files
   (the originals were scratch and are gone; `scripts/psp-projectile-sweeps.py --box ... --out FILE`,
   checked by `scripts/psp-craft-box-replay.py`). Keep them where a reap does not delete them, e.g.
   `data/traces/pulse-own-craft-box/` in the main checkout (the replay script's docstring names it).
   Until then the test is the page's seven records (`projectile/tests/craft_box.rs`).
8. ~~**Pulse's blast drain may push sideways, not forward**~~ **Landed 2026-11-26
   (`pulse-blast-push-axis`)**: measured live, 11 drains on two PPSSPP boots, every velocity
   change on the left row with the pending vector's full length (92,
   [contact-response.md](../../docs/ghidra/functions/psp-pulse-usa/contact-response.md#the-drain-pushes-along-the-side-row-measured-2026-11-26));
   `Laws::PULSE` sets `pending_impulse_on_side`, Pure inherits. `scripts/psp-pending-drain.py`
   reproduces the capture. Also open from the HD push: whether HD's slot `+0x50` is the nose (60), and
   Omega's and 2048's own drains: HD's law inherited reddens `omega_event_xp_ground_truth` and
   `sol_ground_truth::a_field_of_seven_laps_2048_sol_at_ace`, so both keep the immediate push
   (chosen) until their drains are read (Omega `Rocket_HitCraft` `0x0139a6b0` posts into
   `+0x120`, 2048 `FUN_8120680e` into `+0x110`; find each reader).
7. **Not measured or not read.**
   - HD's Missile leaves its first update at `0.75` times its launch speed (`42.2275` at the probe,
     [open-air-arms.md](../../docs/ghidra/functions/ps3-hdfury-eu/open-air-arms.md#the-speed-step));
     the write that holds it was not read. To read it: `Missile_Init` on
     `/hdfury/EBOOT-ps3-hdfury-eu.elf` (fired from `WeaponManager_DispatchFire` `0x0012b2c0`), the
     writes to the velocity `+0xb0`. Ours is on the ramp from the first update, so one tick
     differs. Omega and 2048: not checked.
   - Another craft's box in a probe: capture on Pulse (two craft, a rocket passing the other) to
     lift the 75.
   - The Missile's travel sweep on code `4` (`flags |= 0x14`, no bounce): decompile only, no capture
     produced it. Fire a Missile across a jump lip (Outpost 7 sample 186) to see it.
   - `CageEffect_Spawn` on a projectile's cage hit (every weapon passes `flags == 0`): read, not
     watched; no breakpoint on `0x08832b0c` during a capture.
   - A second Cannon speed (parked craft: the law predicts 375.0 units/s).
   - Pulse PS2 (inherits PSP; unread). HD's own code `4` in its projectile switch (HD runs no cage
     off the track header; its sweep function is unnamed). The Disruptor's own `advance`
     (`projectile/disruptor.rs`) was not looked at.

## Next Steps

1. The travel sweep's own box meeting (65): a reading of its own, or a capture that separates a hit
   from a stale hit-kind slot.
2. The items under "Not measured or not read".
