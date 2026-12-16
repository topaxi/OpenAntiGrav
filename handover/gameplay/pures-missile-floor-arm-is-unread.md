---
status: re-first
titles: [pure]
updated: 2026-12-16
summary: "Pure's Missile flies Pulse's arms; its own sweeps first and glances off a wall its probe finds. A launch mid-turn is unmeasured"
---

# Pure's Missile floor arm is unread

2026-11-25, lane `psp-floor-law`. Pure's Rocket and Plasma ride their launch normal
(`FloorArms::LaunchNormal`, `docs/ghidra/functions/psp-pure-usa/floor-follow.md`); every other
Pure flyer keeps Pulse's arms through `FloorArms::for_other_weapons`.

## Open

- **The probe's wall arm is read and not wired** (2026-12-16, 85): Pure's `Missile_Update` (`0x0885cf30`)
  sweeps its travel first, then probes `12.0` from the new position. A wall there becomes the carried
  normal (the `+0xd0` store at `0x0885d410`), counts as a glance (`0x0885d414`), mirrors the velocity and pushes off
  `0.1` with no burst or cue; the fifth ends the round (`missile-endings.md`, "Pure"). It needs Pure's
  order, sweep before probe, so it lands with the floor arm below.
- Its floor arm is unread: whether the carried normal moves on a floor too. Read its two raycasts and floor arms the way `floor-follow.md` reads
  the Rocket's; one live PPSSPP flight settles it (weapon id 2 with `scripts/psp-pure-projectile-log.py` after adding its offsets).
- A Pure volley fired at Vineta K's first corner never hit the floor (`v0 = 0` on every probe, the
  rockets fell to y -532). The craft had stopped against the corner's wall; whether the volley left
  the floor ahead or the probe misses there for another reason is not separated.
- Pure's launch normal is the launch matrix's up row, 0.75 long: a scaled display matrix, which may
  carry the craft's visual lean. All shots were on straights, where it equals the body's up that ours
  seeds; a fire mid-turn is unmeasured (compare `+0xd0` with the body rows and our lean).
- Pure's steepest bank is not censused: `oag-trace track` refuses a Pure image. The 15 degree floor
  on Sebenco Climb is the steepest a shot met.

## Next Steps

1. Read the floor arm of Pure `Missile_Update` in Ghidra (`/pure/BOOT-psp-pure-usa.BIN`), compare with Pulse's
   `Missile_Update` (`0x0885a918`); about 30 minutes.
2. Fire one Missile on Sebenco Climb's restart state and log `+0xd0` per update; about 20 minutes
   with the method on `floor-follow.md`.
3. If it differs, give the Missile its arm in `oag_weapons::projectile::launch_normal` and a chained
   row in `crates/raceplay/tests/projectile_bank_ground_truth.rs`.
