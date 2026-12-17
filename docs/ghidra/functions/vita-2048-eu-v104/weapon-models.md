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
| `0x811fbb8c` | `HD_plasma_ball.vex`, `.rcsmodel` |
| `0x811f6e82` | `HD_missile_explosion.vex`, `.rcsmodel` |
| `0x811f547e` | `HD_missile_ball_bloomring.vex`, `.rcsmodel` |
| `0x811ebe80`, `0x811ec30e` | `hd_leachbeam_ball_bloomring.vex` |
| `0x811d8fa2` | `HD_bomb_sphere.vex`, `HD_bomb_sphere_white.vex`, `hd_bomb_sphere_bloomring.vex`, `hd_bomb_shockwaves.rcsmodel` |
| `0x81200da2` | `detonator_cannonbolt`, `hd_muzzleflash_detonator`, the two Cannon textures |
| `0x811e1b24`, `0x811e3b4e` | the Detonator bomb's parts and blast |
| `0x811e5e74` | `mine_rita_football`, `mine_rita_spikes`, `Electric_Visualiser` |
| `0x811f01e0` | `lightbarrier_new`, `lightbarrier_new_shockwave` |
| `0x81208244` | `vr_shield_cockpit.vex` (`ShipShield_Construct`) |

## The bodies only an HD-lineage mode builds

Read 2026-12-17. Each constructor asks `GameMode_IsHdLineage` and builds its glowing bodies only for
a mode below `0x17`. 2048's own events run at `0x17` or more (measured live for the magstrip,
[ships-effects.md](ships-effects.md)), so none of these is in them, though `Data/Weapons2048` ships
every file. Confidence 90 for each gate, static.

| Body | Gate | In 2048's own events |
| --- | --- | --- |
| Plasma bolt's head, `HD_plasma_ball` | `Plasma_Construct`, `0x811fbb8c` | nothing in its place read |
| Plasma explosion's ring, sphere, halo | `WeaponExplosions_Construct`, `0x8120a79c`, called by the one above only | `WO_PLASMA_LIGHTNING_EXPAND` alone |
| Bomb's fireball, core, bloom disc, rings | `0x811d8fa2` and the Bomb's constructor `0x811fabf4`, from `0x811db0c4` | its effects, at the blast and on the laid Bomb ([bomb-and-hit-effects.md](bomb-and-hit-effects.md)) |
| LeachBeam's ball | `0x811ebe80`, `0x811ebda8`, `0x811ec158` | `WO_LEACHBEAM_BALL` ([leach-balls.md](leach-balls.md)) |
| Missile's two heads | `Missile_Construct`, `0x811f547e` | nothing ([weapon-ribbons.md](weapon-ribbons.md)) |

### The Plasma's detonation

`WeaponExplosions_Start` (`0x8120af60`, 88) raises `WO_PLASMA_LIGHTNING_EXPAND` in every mode. The
collapse burst `WO_PLASMA_LIGHTNING_COLLAPSE`, here and 1.3 s later in `WeaponExplosions_Update`
(`0x8120ada0`, 88; it ends at 3.5 s), stands behind `GameMode_IsHdLineage` at both sites. In the
other modes `0x8120af60` ends by putting the point and a template (`0x818aea18`, filled by the shells'
constructor) into a free slot of a 24-entry timed pool (`0x81031a74`, `0x816a4478`, stride `0x50`).
**What draws that pool is unread**, so nothing is drawn for it. The executable holds no
`WO_PLASMA_FLASH` string.

### Their programs, read and not drawn

The race program of each material in `Data/Weapons2048` (GXP, `vita-usse.py disasm`), confidence 85.
`c` is a raw tap, `n` the noise tap's alpha, `rim = sat(1 - N.V)`; fog follows. They are kept for a
mode that would build the bodies; none does here.

| Material | Colour, alpha |
| --- | --- |
| `plasmasphere_subtractive_glow` | `1000 rim^5 c^2`; noise at `(u, 4 (v + 0.0001 t))` |
| `hd_leachbeam_ball_glow` | `a c^4`, `a = sat(0.9 - 0.9 rim^5)^5` |
| `hd_bombfire_glow` | `(b^2 + 100 h (1, 1, 0)) c^2 ColourAnim`; burn `(0.5 b.a + 0.5 - A) / (1 - A)` |
| `hd_bombfire_shockwaves_glow` | Omega's, on raw taps |
| `hd_bombfire_bloomring`, `hd_leachbeam_bloomring` | the ramp squared |

Squaring a raw tap is this platform's decode, where Omega's unit decodes sRGB. The fireball also
multiplies by `ColourAnim`, which Omega's does not.

**Omega: ported**, off its own programs
([hd-unlit-programs.md](../../../rendering/hd-unlit-programs.md#the-weapon-glows-on-omega)).

## Wired

`oag_2048::weapons::WEAPON_MODELS` names the Rocket, Mine, Bomb and muzzle flash under
`Data\Weapons2048`, with the two Cannon textures
(`vita_2048_eliminator_ground_truth.rs` loads them and pins each copy's triangle count). The
Cannon's numbers and every placement law are HD's, inherited. Both folders ship all eight names with
different bytes; the two textures are byte-identical (`oag-psarc-diff` over `data.psarc`,
`data1.psarc` and `data2.psarc`: neither patch archive carries any of these files).

**Omega check: ported.** Omega's `Rocket_Construct` (`0x01368610`) switches the same two folders on
the same threshold ([weapons.md](../ps4-omega-eu/weapons.md)), and `oag_omega::weapons` already draws
the same names from `Data\Weapons`, its own modes' root.

## Names

| Address | Name | Confidence |
| --- | --- | --- |
| `0x811fbb8c` | `Plasma_Construct` | 85 |
| `0x8120a79c` | `WeaponExplosions_Construct` | 85 |
| `0x8120af60` | `WeaponExplosions_Start` | 88 |
| `0x8120ada0` | `WeaponExplosions_Update` | 88 |

## Open

- **Detonator** is mode `0xe` ([detonator-hull.md](detonator-hull.md), 75), below `0x17`, so its `detonator_cannonbolt`, mine and bomb load from
  `Data/Weapons`. That is the folder `oag_2048::race::DETONATOR_OBJECTS` names.
- The cockpit sphere is `Data\Weapons2048\vr_shield_cockpit` on 2048, wired
  (`WeaponModels::cockpit_shield`).
- **The Missile's heads and explosion model are built only below mode `0x17`**
  ([weapon-ribbons.md](weapon-ribbons.md)), so `Data/Weapons2048`'s copies of
  `HD_missile_ball_bloomring` and `HD_missile_explosion` are never loaded in 2048's own events.
  `oag_2048` names neither.
- **Muzzle flash placement.** Every `cannon_flash` locator of the eight craft a Venom race
  loads sits below the hull origin (`y` `-0.09` to `-1.16`, the nozzles at `+0.07` to
  `+0.30`), `x` `+-2.1` to `+-3.0`, so a flash drawn at them is under the wing by the
  asset's own placement. Not compared against the original.
