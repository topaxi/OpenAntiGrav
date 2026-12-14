# 2048: which folder a weapon model loads from

Functions in `eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image base `0x81000000`.

## `Weapons_FormatModelPath` (`0x8120c3b4`), confidence 88

One helper formats every weapon model's path:

```text
if GameMode_IsHdLineage(mode, -1) != 0:   "Data/Weapons/%s"       (mode < 0x17)
else:                                      "Data/Weapons2048/%s"
```

`GameMode_IsHdLineage` is `0x81000930` ([shield.md](shield.md), [particle-paths.md](particle-paths.md)).
The two format strings are at `0x814a6590` and `0x814a65a0`, loaded at `0x8120c3cc` and `0x8120c3ee`
with a `movw`/`movt` pair each, and the result is left in a static buffer at `0x818aecd0`.

**Evidence:** one static read of the disassembly (`llvm-objdump --triple=thumbv7`), 2026-12-13.
Its 83 direct `bl` callers were listed with the `r0` string each passes. No live read of which root
a running race takes. 2048's own events carry a mode of `0x17` or more, measured live for the
magstrip effect ([ships-effects.md](ships-effects.md)), so `Data/Weapons2048` is the root they take;
that last step is an inference from the helper and that measurement, not a watch on the path.

## What passes through it

The constructor is the function holding the call. Names are the strings as the executable spells
them; the folder in front is the helper's.

| Constructor | Files |
| --- | --- |
| `0x81203ca8` | `hd_Rocket.vex`, `.rcsmodel` |
| `0x811f2e2c` | `HD_Mine.vex`, `HD_Mine_halo.vex` and their `.rcsmodel` |
| `0x811fabf4` | `HD_Bomb.vex`, `HD_bomb_halo.vex` and their `.rcsmodel` |
| `0x811de7f8` | `hd_muzzleflash.vex`, `.rcsmodel`, `Textures/Cannon_bolt.gxt`, `Textures/Super_Cannon_bolt.gxt`, `Textures/Cannon_muzzle_flash.gxt` |
| `0x8120a79c` | `HD_plasma_ring.vex`, `HD_plasma_sphere.vex`, `HD_plasma_halo.vex` and their `.rcsmodel` |
| `0x811fbb90` | `HD_plasma_ball.vex`, `.rcsmodel` |
| `0x811f6e82` | `HD_missile_explosion.vex`, `.rcsmodel` |
| `0x811f547e` | `HD_missile_ball_bloomring.vex`, `.rcsmodel` |
| `0x811ebe80`, `0x811ec30e` | `hd_leachbeam_ball_bloomring.vex` |
| `0x811d8fa2` | `HD_bomb_sphere.vex`, `HD_bomb_sphere_white.vex`, `hd_bomb_sphere_bloomring.vex`, `hd_bomb_shockwaves.rcsmodel` |
| `0x81200da2` | `detonator_cannonbolt`, `hd_muzzleflash_detonator`, the two Cannon textures |
| `0x811e1b24`, `0x811e3b4e` | the Detonator bomb's parts and blast |
| `0x811e5e74` | `mine_rita_football`, `mine_rita_spikes`, `Electric_Visualiser` |
| `0x811f01e0` | `lightbarrier_new`, `lightbarrier_new_shockwave` |
| `0x81208244` | `vr_shield_cockpit.vex` (`ShipShield_Construct`) |

The Plasma's detonation effects are named in the same unit: `WO_PLASMA_LIGHTNING_EXPAND`
(`0x814a5600`) and `WO_PLASMA_LIGHTNING_COLLAPSE` (`0x814a55e0`) are loaded by `0x8120ada0` and
`0x8120af64`, beside the ring's constructor, and the executable holds no `WO_PLASMA_FLASH` string.
Which call plays which and when
is not read here: inherited from HD.

## Wired

`oag_2048::weapons::WEAPON_MODELS` names the Rocket, Mine, Bomb, muzzle flash, plasma ring, sphere
and halo and the Missile explosion under `Data\Weapons2048`, with the two Cannon textures
(`vita_2048_eliminator_ground_truth.rs` loads them and pins each copy's triangle count). The
Cannon's numbers and every placement law are HD's, inherited. Both folders ship all eight names with
different bytes; the two textures are byte-identical (`oag-psarc-diff` over `data.psarc`,
`data1.psarc` and `data2.psarc`: neither patch archive carries any of these files).

**Omega check: ported.** Omega's `Rocket_Construct` (`0x01368610`) switches the same two folders on
the same threshold ([weapons.md](../ps4-omega-eu/weapons.md)), and `oag_omega::weapons` already draws
the same names from `Data\Weapons`, its own modes' root.

## Open

- **Detonator** is mode `0xe` ([detonator-hull.md](detonator-hull.md), 75), below `0x17`, so its `detonator_cannonbolt`, mine and bomb load from
  `Data/Weapons`. That is the folder `oag_2048::race::DETONATOR_OBJECTS` names.
- The cockpit sphere is `Data\Weapons2048\vr_shield_cockpit` on 2048, wired
  (`WeaponModels::cockpit_shield`).
- **The Missile's heads and explosion model are built only below mode `0x17`**
  ([weapon-ribbons.md](weapon-ribbons.md)), so `Data/Weapons2048`'s copies of
  `HD_missile_ball_bloomring` and `HD_missile_explosion` are never loaded in 2048's own events.
  `oag_2048` still draws `HD_missile_explosion` there; whether to drop it is open.
- **Muzzle flash placement.** Every `cannon_flash` locator of the eight craft a Venom race
  loads sits below the hull origin (`y` `-0.09` to `-1.16`, the nozzles at `+0.07` to
  `+0.30`), `x` `+-2.1` to `+-3.0`, so a flash drawn at them is under the wing by the
  asset's own placement. Not compared against the original.
