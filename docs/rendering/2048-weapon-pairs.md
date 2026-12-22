# 2048's weapons against the original, pair by pair

What differs on screen between 2048's weapons in Vita3K and in this engine,
ranked by area times error. Measured 2026-12-23. Every original frame is from
**one boot** (Vita3K r4095, 960x544), so each row is a thing seen once:
confidence 60 that it is there, lower for any stated cause.

## Method

- Circuit Queens Mall, craft Feisar, event "2048 - Event 2" (C class), both
  sides. The original's craft is held at one pose by writing its body every
  4 ms; ours takes the same numbers through `--pose-from --no-camera
  --pose-hold-ticks`. No coordinate transform is needed: ours draws the same
  scenery from the original's body position.
- The original's weapon is granted and fired as
  [`vita3k-capture.md`](../reverse-engineering/vita3k-capture.md), "Granting and
  firing a weapon", records. Ours is `--give <weapon> --give-once` with
  Square in an input script.
- Phase is matched by time since the press, read off the original's HUD clock
  (about +-0.1 s). Wall and craft hits are matched on the first flash frame
  instead. Ours' hits use `--force-rocket-hit-at`, `--force-shot-at` and
  `--force-missile-hit`, because a rival placed with `--field-from` drives away
  before the shot.
- The pairs are in `data/reference/2048-weapon-pairs/<id>/` (`original.png`,
  `ours.png`, `pair.json`), the private comparison repository of
  [ADR-0085](../architecture/adr/0085-comparison-originals-live-in-a-private-repository.md).
- **Region**: pixels where either side's frame differs from its own
  no-weapon frame by more than 25 grey levels, with the HUD corners, the
  music banner and two animated billboards masked. The two rest rows use a
  hand-drawn box. **Error**: mean absolute grey difference inside the region.
  **Score**: pixels times error, in thousands. Scores below about 4000 are at
  the level of the scenery's own animation and rank nothing.

## Ranked

| # | weapon, phase (pair id) | region px | grey original / ours | mean abs diff | score (k) | what differs |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Bomb blast +0.25 s (`bomb-blast`) | 344027 | 171 / 90 | 112 | 38506 | the original whites out the lower screen for more than 0.5 s and throws sparks; ours shows orange glows |
| 2 | Quake launch 0.2 s (`quake-launch`) | 267390 | 172 / 69 | 106 | 28448 | the original floods the track yellow-orange; ours adds no light or colour |
| 3 | Rocket wall hit +0.06 s (`rocket-wall`) | 216646 | 184 / 75 | 113 | 24460 | the original's flash lights the road and rails and throws sparks; ours is a small white cloud |
| 4 | Missile craft hit +0.05 s (`missile-hit`) | 278432 | 170 / 125 | 70 | 19578 | both light the road; ours differs in reach, and the placement differs (below) |
| 5 | Mine blast, late phase (`mine-blast`) | 237438 | 81 / 91 | 42 | 10002 | the original is a grey-white smoke over half the frame; ours is a smaller red-orange glow |
| 6 | Rocket wall hit +0.85 s (`rocket-wall-late`) | 147396 | 80 / 106 | 59 | 8734 | the original has thinned to grey smoke; ours is an opaque white cloud that has grown |
| 7 | Plasma release 1.15 s (`plasma-release`) | 120500 | 116 / 71 | 55 | 6668 | the original has a blue-white flash at the nose; ours draws nothing there |
| 8 | Missile launch 0.15 s (`missile-launch`) | 163472 | 108 / 84 | 41 | 6630 | the original tints the road and rail orange; ours draws the rings only |
| 9 | Missile craft hit +0.45 s (`missile-hit-late`) | 130706 | 88 / 95 | 50 | 6574 | ours still lights the road where the original has faded |
| 10 | Rocket wall hit +0.3 s (`rocket-wall-mid`) | 88097 | 120 / 86 | 55 | 4817 | orange fireball, sparks and grey smoke against a white and black crescent |
| 11 | Rocket craft hit +0.2 s (`rocket-hit`) | 111487 | 94 / 91 | 36 | 4061 | the original's bright fireball and dark smoke; ours a dim puff, with a faint yellow card with hard edges around it |
| 12 | Turbo 0.3 s (`turbo`) | 120294 | 106 / 105 | 33 | 3965 | nearly the same |
| 13 | Quake travelling 0.45 s (`quake-travel`) | 80798 | 93 / 62 | 46 | 3719 | the original's crest glows orange; ours lifts the road with black patches on it |
| 14 | Plasma charge 0.9 s (`plasma-charge`) | 100723 | 94 / 90 | 32 | 3251 | the original's blue ring is a faint pink one in ours |
| 15 | Shield up 2 s (`shield`) | 74413 | 108 / 111 | 29 | 2173 | ours' cyan lattice is heavier and more regular |
| 16 | Plasma in flight 1.4 s (`plasma-flight`) | 74873 | 91 / 74 | 27 | 2040 | the original shows a blue ring travelling away; ours shows no shot |
| 17 | Missile in flight 0.4 s (`missile-flight`) | 51836 | 84 / 78 | 32 | 1639 | close |
| 18 | Cannon firing 0.85 s (`cannon-fire`) | 40962 | 116 / 96 | 38 | 1575 | ours has no shell casings and no smoke, and a smaller muzzle flash |
| 19 | Rocket craft hit +0.75 s (`rocket-hit-late`) | 58220 | 84 / 79 | 24 | 1407 | grey smoke against a brown ball |
| 20 | Rocket in flight 0.6 s (`rocket-flight`) | 47316 | 105 / 102 | 29 | 1393 | the original's rocket carries a white glow; ours is a smoke puff |
| 21 | Mine laid, at rest (`mine-rest`) | 9350 | 73 / 72 | 19 | 177 | close |
| 22 | Bomb laid, at rest (`bomb-rest`) | 9975 | 68 / 66 | 17 | 166 | the original draws a thin ring round the bomb; ours draws none |

A small score does not mean a small defect: the Cannon's casings (row 18) and
the Plasma shot (row 16) cover few pixels and a player sees both.

## Causes

Read from code and docs, not tested by changing ours. A "lead" is where to look.

### Rows 1 to 3 are one kind of work

2048 has its own vertex light, `VertexLight_AddCandidate` (`0x8103731c`,
[`engine-light.md`](../ghidra/functions/vita-2048-eu-v104/engine-light.md), 88).
A scan of the v1.04 `eboot.elf` for branches to it (2026-12-23) finds the call
sites below. A site's owner is judged only from the code around its address, so
every attribution is a lead (confidence 50), and no call's range or colour is
read:

| owner, by neighbouring code | call sites |
| --- | --- |
| Bomb (`NormalBombBlast`) | `0x811da902`, `0x811da934`, `0x811dd2dc`, `0x811dd31a` |
| Quake: after the function that names `WO_QUAKE` and `~QUAKETRAVEL` (`0x812929f4`), before its wave height (`0x812934f2`, [`quake.md`](../ghidra/functions/ps3-hdfury-eu/quake.md#2048-and-omega-2026-12-01)) | `0x81293354`, `0x812933dc` |
| Rocket | `0x81204b14`, `0x81205256`, `0x81205368`, `0x81206a6e` |
| Plasma | `0x811fc4f2`, `0x811fd086` |
| Missile | `0x811f593a`, `0x811f5976`, `0x811f75ee`, `0x811f7a8a` |
| `WeaponExplosions_Start` | `0x8120b6b0` |
| LeachBeam, EMP, Shield shell | `0x811eceae`, `0x811e869c`, `0x811e86ea`, `0x812089d6` |
| the engine flare, and a craft's red light ([`engine-light.md`](../ghidra/functions/vita-2048-eu-v104/engine-light.md)) | `0x812728ae`, `0x811c6536` |
| unattributed | `0x811a9364`, `0x811e4ea8`, `0x8120022c`, `0x81200280`, `0x812003f6` |

`Race::hd_weapon_lights` (`crates/raceplay/src/weapon_light.rs`) is the whole of
ours: a flying Rocket, a Missile blast and a Bomb blast, all with **HD's**
numbers. So rows 1 to 3 share one path, which ours already has, and each needs
its own 2048 producer read. Whether the original's whole-frame brightening is
only these vertex lights is **not measured**.

### Per row

| rows | what ours lacks | lead |
| --- | --- | --- |
| 1 Bomb blast | 2048's own light values and count; ours plays HD's bomb records | the four `NormalBombBlast` sites above; `WO_BOMB_RAYS` and the two rings are wired ([`bomb-and-hit-effects.md`](../ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md)). Another machine may be changing this |
| 2 Quake launch, 13 travel | the orange colour on the track and crest | the two light sites above (`0x81293354`, `0x812933dc`): read their range and colour and whether they are the flood. If they are not, read the road's GXP colour inputs or a screen effect. Black patches: no cause read |
| 3 Rocket wall flash | the light and the sparks | the `Rocket_Update` sites; `WeaponExplosions_Start`; `WO_ROCKET_EXPLO_TRACK` (2048's file differs from HD's, [`pob.md`](../formats/pob.md#the-2048-and-omega-check)) |
| 6, 10 Rocket wall smoke | grey smoke: ours turns white and opaque | the flipbook walk. HD's smoke sheet ends in white cells and HD holds a frame short of them ([`particle-triggers.md`](../ghidra/functions/ps3-hdfury-eu/particle-triggers.md), "The Rocket's wall burst"); 2048's hold and sheet are unread (confidence 40) |
| 4, 9 Missile hit | 2048's light values and decay; the orange ring | ours uses HD's missile record (range 150 x f, colour (500, 200, 50), 1 s); sites `0x811f75ee`, `0x811f7a8a`; ten streaks and no model ([`weapon-ribbons.md`](../ghidra/functions/vita-2048-eu-v104/weapon-ribbons.md), "The mode gates") |
| 5 Mine blast | smoke extent and colour | `WO_MINE_EXPLO`; no light site named after a Mine function. Late phase only |
| 7 Plasma release, 16 flight | the blue flash, the ring travelling | no flash particle (`WO_PLASMA_FLASH` is never authored), no head or shells ([`weapon-models.md`](../ghidra/functions/vita-2048-eu-v104/weapon-models.md#the-bodies-only-an-hd-lineage-mode-builds)); so the Plasma light sites above and the two launch rings (`crates/2048/src/shockwave.rs`, ours reads faint) |
| 8 Missile launch | the orange tint | sites `0x811f593a`, `0x811f5976`; ours lights no flying missile |

- **Missile hit reach.** With the blast placed 25 units ahead, where the
  original's target sat, ours takes 9 % off the firer's own shield; the
  original's firer lost none. The pair is drawn with the blast 60 units ahead.
  A lead for the blast radius or the hit point, not a measurement of either.
- **Cannon casings and smoke**: no cause read.

## Not produced

- **LeachBeam**: no frame of it. The event's offensive-only draw never awards
  it (14 draws), and held id 10 written directly, with a rival held 25 units and
  then 10 units ahead, emptied the slot and drew no beam. Recipe for next time:
  an event whose draw includes it, granted through the slot's award flag.
- **Plasma craft hit in ours**: the original's is captured; ours has no forced
  Plasma hit and the placed rival is gone by the release, so no pair was made.
- **Mine blast peak**: the original's first grab is already smoke.

## 2048 finding checked against Omega

No Omega frame was captured, so for every row it is **not checkable** from here
whether the original Omega shows the same. On our side the light set of
`hd_weapon_lights` is one code path for HD, 2048 and Omega, so a light added
there applies to all three and needs each title's own value read. The Plasma
rows do not carry over as they stand: Omega's crate draws HD's `Data\Weapons`
bodies ([`weapons.md`](../ghidra/functions/ps4-omega-eu/weapons.md)).
