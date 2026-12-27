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
| 11 | Rocket craft hit +0.2 s (`rocket-hit`) | 111487 | 94 / 91 | 36 | 4061 | the original's bright fireball and dark smoke; ours a dim puff, with a faint yellow card with hard edges around it (the original's too, see "The yellow card") |
| 12 | Turbo 0.3 s (`turbo`) | 120294 | 106 / 105 | 33 | 3965 | nearly the same |
| 13 | Quake travelling 0.45 s (`quake-travel`) | 80798 | 93 / 62 | 46 | 3719 | the original's crest glows orange; ours lifts the road with black patches on it |
| 14 | Plasma charge 0.9 s (`plasma-charge`) | 100723 | 94 / 90 | 32 | 3251 | the original's blue ring is a faint pink one in ours |
| 15 | Shield up 2 s (`shield`) | 74413 | 108 / 111 | 29 | 2173 | ours' cyan lattice is heavier and more regular; fixed since ([shield.md](../ghidra/functions/vita-2048-eu-v104/shield.md#the-shells-look)), and the row's score predates it |
| 16 | Plasma in flight 1.4 s (`plasma-flight`) | 74873 | 91 / 74 | 27 | 2040 | the original shows a blue ring travelling away; ours shows no shot |
| 17 | Missile in flight 0.4 s (`missile-flight`) | 51836 | 84 / 78 | 32 | 1639 | close |
| 18 | Cannon firing 0.85 s (`cannon-fire`) | 40962 | 116 / 96 | 38 | 1575 | casings and smoke wired since ([cannon-casings.md](../ghidra/functions/vita-2048-eu-v104/cannon-casings.md)); the row's score predates them |
| 19 | Rocket craft hit +0.75 s (`rocket-hit-late`) | 58220 | 84 / 79 | 24 | 1407 | grey smoke against a brown ball |
| 20 | Rocket in flight 0.6 s (`rocket-flight`) | 47316 | 105 / 102 | 29 | 1393 | the original's rocket carries a white glow; ours is a smoke puff |
| 21 | Mine laid, at rest (`mine-rest`) | 9350 | 73 / 72 | 19 | 177 | close |
| 22 | Bomb laid, at rest (`bomb-rest`) | 9975 | 68 / 66 | 17 | 166 | the original draws a thin ring round the bomb; ours draws none |

A small score does not mean a small defect: the Cannon's casings (row 18) and
the Plasma shot (row 16) cover few pixels and a player sees both.

## Causes

Read from code and docs, not tested by changing ours. A "lead" is where to look.

### Rows 1 to 3: 2048's own vertex lights, wired

2048 has its own vertex light, `VertexLight_AddCandidate` (`0x8103731c`,
[`engine-light.md`](../ghidra/functions/vita-2048-eu-v104/engine-light.md), 88), and every weapon's
position, range, colour and time law is on
[`weapon-lights.md`](../ghidra/functions/vita-2048-eu-v104/weapon-lights.md). The table above was
measured before they were wired; ours then raised **no** Bomb light on 2048 at all (its title ships
no HD blast set), and HD's numbers for the Rocket and Missile.

With them wired, on each pair's own region (built from the frames above), same flags and pose:

| pair | mean abs diff before | after | grey original / before / after |
| --- | --- | --- | --- |
| `bomb-blast` | 111.9 | 50.2 | 171 / 90 / 155 |
| `rocket-wall` | 112.9 | 28.0 | 184 / 75 / 171 |
| `quake-launch` | 106.4 | 85.9 | 172 / 69 / 98 |
| `missile-launch` | 40.6 | 26.5 | 108 / 84 / 107 |
| `missile-hit-late` | 50.3 | 34.1 | 88 / 95 / 74 |
| `missile-hit` | 70.3 | 75.9 | 170 / 125 / 120 |

The other pairs move by under 4. `missile-hit` is worse by 5.6: ours' blast sits 60 units ahead
where the original's target sat at 25, and the range there is `80 f` where HD's was `150 f`.
Still different by eye:

- **The craft is still not washed white in the Bomb blast.** 2048 lays the Bomb on the rear
  anchor, `4.875` back, and ours now does
  ([`quake-wave.md`](../ghidra/functions/vita-2048-eu-v104/quake-wave.md), "Where the Mine and Bomb
  are laid"). The hull's box goes from grey `159`, `133`, `115` to `184`, `152`, `142` at `0.75`,
  `1.0` and `1.25` s after the fire, against the original's `249`, `240`, `214`. The road ahead is
  darker for it (`212` to `189` at the flash, original `198` to `222`). The hull's own program is
  the remaining candidate, unread.
- **The Quake's travelling crest does not glow.** The original's road program lights the lifted
  vertex too, so a crest above the light is dark there as well; whether the two crests differ is
  unmeasured.
- **The Quake's launch looked dimmer** than the original's flood (grey 98 against 172). That was
  phase: the original's frame is within `0.06` s of the press and ours was `0.2` s after. Matched by
  tick the road is grey `182` against `191`.
- **The Quake's own speed and lead** move the matched frames little: at the press tick the road box
  is grey `187` against `191` (`182` before), and `0.16` s later `70` against `63` (`74` before).
  The whole frame differs by under 2 either way.
- **The balloon left of the track was lit red** by the Quake; node-bound draws take no vertex light
  and it no longer is (`weapon-lights.md`, "Which draws take them").

### Per row

| rows | what ours lacks | lead |
| --- | --- | --- |
| 1 Bomb blast | its lights (wired); the sparks | the two Bomb rows of [`weapon-lights.md`](../ghidra/functions/vita-2048-eu-v104/weapon-lights.md); `WO_BOMB_RAYS` and the two rings are wired ([`bomb-and-hit-effects.md`](../ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md)). Another machine may be changing this |
| 2 Quake launch, 13 travel | the crest's glow (the lights are wired) | the two Quake lights on [`weapon-lights.md`](../ghidra/functions/vita-2048-eu-v104/weapon-lights.md): (30, 6, 0.1) over 100 units and (700, 50, 0) over 23. Black patches: no cause read |
| 3 Rocket wall flash | the sparks (the light is wired) | (50, 20, 5), range 60 (1 - t / 0.4)^2; `WeaponExplosions_Start`; `WO_ROCKET_EXPLO_TRACK` (2048's file differs from HD's, [`pob.md`](../formats/pob.md#the-2048-and-omega-check)) |
| 6, 10 Rocket wall smoke | wired 2026-12-23: the flipbook walk ("The smoke flipbook" below) | 2048's sheet holds on grey cell 31 ([`particle-flipbooks.md`](../ghidra/functions/vita-2048-eu-v104/particle-flipbooks.md), 90) |
| 4, 9 Missile hit | the orange ring (the light is wired) | (50, 20, 5), range 80 (1 - t / 0.5)^2; ten streaks and no model ([`weapon-ribbons.md`](../ghidra/functions/vita-2048-eu-v104/weapon-ribbons.md), "The mode gates") |
| 5 Mine blast | smoke extent and colour | `WO_MINE_EXPLO`; no light site named after a Mine function. Late phase only |
| 7 Plasma release, 16 flight | the blue flash, the ring travelling (`WO_PLASMA_CHARGING` and `_LAUNCH` are now wired: release 55.3 -> 52.2, still no blue) | no flash particle (`WO_PLASMA_FLASH` is never authored), no head or shells ([`weapon-models.md`](../ghidra/functions/vita-2048-eu-v104/weapon-models.md#the-bodies-only-an-hd-lineage-mode-builds)); so the Plasma lights and the two launch rings (`crates/2048/src/shockwave.rs`, ours reads faint) |
| 8 Missile launch | nothing read: the two head lights are wired | |

- **Missile hit reach.** With the blast placed 25 units ahead, where the
  original's target sat, ours takes 9 % off the firer's own shield; the
  original's firer lost none. The pair is drawn with the blast 60 units ahead.
  The cause is read: the original damages the struck craft alone and pushes all
  but the firer (`0x811f9492`, `0x811f937e`). Ours does the same since 2026-12-24;
  the pair was drawn before.
- **Cannon casings and smoke**: the cause was a missing trigger, wired on 2048
  ([cannon-casings.md](../ghidra/functions/vita-2048-eu-v104/cannon-casings.md)). The flash size
  is a random draw in both, so the still frame's difference is not one.

## The smoke flipbook (2026-12-23)

2048 walks a particle's atlas as HD does
([`particle-flipbooks.md`](../ghidra/functions/vita-2048-eu-v104/particle-flipbooks.md)); ours
kept a random cell for each particle's whole life, so the wall burst's `BIG_BANGS` turned into
an opaque white cloud. Same method and regions as above, mean absolute difference before and
after:

| pair | before | after |
| --- | --- | --- |
| `rocket-wall` | 28.3 | 25.8 |
| `rocket-wall-mid` | 54.6 | 46.1 |
| `rocket-wall-late` | 58.7 | 31.9 |
| `rocket-hit` | 37.1 | 39.1 |
| `rocket-hit-late` | 24.7 | 24.3 |
| `mine-blast` | 37.5 | 38.0 |

- By eye the wall burst now runs white flash, fireball, thinning grey smoke. At 0.85 s ours is
  darker than the original (mean grey 65 against 80).
- `rocket-hit` scored worse with the flipbook alone. The missing dark core was the colour walk:
  emitters index their table forward
  ([particle-colour.md](../ghidra/functions/vita-2048-eu-v104/particle-colour.md)), which puts
  `WO_ROCKET_EXPLO`'s black entries early in its life. The pair's error went from 39.1 to 36.4;
  the other seven weapon pairs measured with it did not move.
- `mine-blast` is not a flipbook fault. Muting one effect at a time: the red ring and red glow
  are `WO_MINE_HALO`, still open. The orange cloud is `WO_MINE_EXPLO`'s root at an earlier age
  than the original's frame: its authored table runs yellow, orange, then grey-white, and with
  the halo muted ours is grey smoke at 35 ticks after the blast, thinning to nothing by 70, as
  the original's two late frames do. The pair's moment (20 ticks) is what is off.
- Every other 2048 flipbook moves too; the Missile, Plasma, Quake and Bomb pairs change by 0.7
  or less.

## The yellow card on the Rocket hit (2026-12-23)

Muting one emitter at a time: the card is the sprite template `BANG_GLOW` of `WO_ROCKET_EXPLO`
(128k pixels change; the three emitters change 4k to 6k each). Its straight lower edge is the
road's depth cutting a very large view-facing quad. **The original draws the same card**: its
first hit frame (race clock 00.17) has the same flat edge over the road, and it has nearly faded
by the pair's frame (00.36). The added light over the road, above the edge, in RGB:

| frame | original | ours |
| --- | --- | --- |
| first hit frame, ours 6 ticks after | 36, 16, 13 | 54, 45, 15 |
| 0.19 s later, ours 11 ticks after | 13, 6, 4 | 32, 26, 10 |

So the edge is faithful and ours is left as it is. Ours is brighter and yellower at the same
stated age; the two clocks are not aligned tick for tick (ours reads 5, 4, 2 at 18 ticks), and
no colour or alpha was changed. The template's near cap is now the record's own `1.0`
([particle-near-law.md](../ghidra/functions/vita-2048-eu-v104/particle-near-law.md), "Sprite
templates"), which binds only within about 30 units and leaves the pairs as they were.
A hit posed 8 units ahead shows it: 6 ticks in, the frame's mean colour goes from 116, 94, 61 to
95, 75, 55.

**The white fire is the blast's own root**, and where it stands is a random draw per shot
([particle-bars.md](../ghidra/functions/vita-2048-eu-v104/particle-bars.md), "What is spawned at a hit").

## The Plasma and the Mine again (2026-12-24)

Rows 7, 14 and 16 and `mine-blast` above were measured on older builds. The stored pairs keep no
pose, input or baseline for ours, so these renders use a pose fitted to the originals' scenery
(`--pose 752.765,252.732,462.984,6`, gradient correlation 0.61): the numbers compare two builds
against one original, not this table's rows. For release and flight the craft is held on a
heading at yaw 0 until tick 668, because at the fitted yaw ours' bolt strikes the left wall about
as it leaves, where the original's flies on (open, not looked into).

| Pair, region | before | after | original |
| --- | --- | --- | --- |
| `plasma-charge` (54 ticks), nose box `380,170..580,320`: abs / grey / R-B | 35.6 / 92.5 / 35 | 36.0 / 97.9 / 10 | grey 99, R-B 23 |
| `plasma-release` (69), same box | 118.5 / 70.2 / 5 | 116.0 / 72.5 / -1 | grey 176, R-B -69 |
| `plasma-flight` (84), box `440,170..580,260` | 61.8 / 49.0 / 22 | 60.3 / 50.7 / 19 | grey 94, R-B -54 |
| `mine-blast`, whole frame, 32 ticks after the first of three blasts, 20 after the last: abs / grey / R-B | 32.0 / 85 / 48 | 29.0 / 71 / 41 | grey 75, R-B 29 |
| `mine-blast`, the same, 47 and 35 ticks after | 34.3 / 91 / 21 | 35.9 / 83 / 21 | |

- **Charge**: the disc and ring at the nose were missing because the head was scaled by the
  charge (Pulse's law) and its templates, the wind-up's and the release's were muted. Both show
  now. Ours' ring is wider and bluer than the original's tight dark disc.
- **Release** (closed the same day, "The Plasma's release flash" below): the original's large
  blue-white flash was not there. Ours drew a small
  blue glow. `Plasma_Launch` (`0x811fcda6`) spawns `WO_PLASMA_LAUNCH`, a `VertexLight` and nothing
  else for it.
- **Flight**: a blue ring now travels away, much fainter and smaller than the original's.
- **Mine**: the halos no longer outlive their mines. Ours' sequence is three mines expiring 6
  ticks apart and the original is one hit at an unknown age, so the two frames do not match it:
  the earlier is warmer than the original (R-B 41 against 29), the later cooler (21) and its
  whole-frame error a little larger than before. The orange in the earlier one is
  `WO_MINE_EXPLO`'s root by the section above, not measured again here.
- **Omega**: the head's law is wired there too. With the three Plasma templates listed it laid a
  grey wash over the road, with no Omega frame to judge it, so they stay muted
  ([pob.md](../formats/pob.md), "An HD template names its sprite at `+0x87c`").

## The Plasma's release flash (2026-12-24)

**The flash is `WO_PLASMA_LAUNCH`'s `FLASH` template, and ours draws it now.** The reader took the wrong
word for the link between two templates and stopped at `RING`
([pob.md](../formats/pob.md), "The next-template link moves with the title").

Nose box `360,150..640,330` of `plasma-release`, craft held at `--pose 752.765,252.732,462.984,0`, Plasma
pressed at tick 600; ours releases at 660:

| Frame | grey | R-B | pixels over 240 | mean abs. to the original |
| --- | ---: | ---: | ---: | ---: |
| original | 152.2 | -56.2 | 2661 | |
| before, 661 | 83.2 | -3.9 | 36 | 74.9 |
| after, 660 | 170.5 | -8.8 | 2088 | 39.5 |
| after, 661 | 164.2 | -15.0 | 1954 | 34.9 |
| after, 662 | 167.6 | -23.6 | 2911 | 35.1 |
| after, 663 | 155.3 | -23.6 | 1875 | 32.3 |
| after, 664 | 132.2 | -16.2 | 645 | 37.9 |
| after, 666 | 84.5 | 0.6 | 92 | 73.8 |

Looked at: a white core at the nose with a wide pale glow over the road and the buildings, gone six
ticks later, in the original's place and size. **Its edge is paler than the original's saturated
blue.** The original does not read this template's colour from the file: it draws in whatever colour
the pool slot held, `(51, 8, 229)` on one filmed shot and `(255, 174, 0)` on another
([particle-colour.md](../ghidra/functions/vita-2048-eu-v104/particle-colour.md), "Templates of mode
2"). Ours plays the file's own blue-white.

HD's Plasma (Talon's Junction, ticks 630, 660, 664, 680): 0 changed pixels. The travelling ring
and the charge ring are not changed by this.

## The mode 3 colour gain (2026-12-24)

Emitters of colour mode 3 draw at twice their table's colour
([particle-colour.md](../ghidra/functions/vita-2048-eu-v104/particle-colour.md), "The colour gain of
mode 3 emitters"; `BIG_BANGS` of the wall burst is one). Box means, original / before / after:

| pair | original | before | after |
| --- | --- | --- | --- |
| `rocket-wall` | 152, 137, 127 | 139, 121, 98 | 140, 123, 101 |
| `rocket-wall-mid` | 123, 105, 89 | 107, 89, 71 | 122, 106, 89 |
| `rocket-wall-late` | 77, 64, 57 | 65, 53, 46 | 76, 65, 58 |
| `rocket-hit-late` | 70, 57, 49 | 62, 51, 42 | 70, 59, 51 |
| `rocket-hit` | 164, 155, 143 | 90, 78, 43 | 93, 81, 47 |

**Superseded on 2026-12-25** by "The hits on a craft": the originals here are from Vita3K 4095, which draws
mode 3 at up to twice the light the hardware's clamp allows, and the law lacked that clamp and the colour's
linear step.

## The hits on a craft (2026-12-25)

Both hits again, on Vita3K 4285, whose vertex colour is clamped as the hardware's is
([particle-colour.md](../ghidra/functions/vita-2048-eu-v104/particle-colour.md), "The program on a running
draw"). Same pose, the rival held 25 units ahead. Mean absolute difference over a fixed box round the
effect, and the box's mean colour; "shots" is how many original shots each row averages.

| pair | shots | original | before | after | difference before / after |
| --- | --- | --- | --- | --- | --- |
| `rocket-flight` | 3 | 58, 54, 51 | 105, 101, 98 | 66, 62, 59 | 47.9 / 17.2 |
| `rocket-wall` | 3 | 196, 181, 174 | 193, 182, 164 | 188, 173, 147 | 42.0 / 35.2 |
| `rocket-wall-mid` | 3 | 145, 130, 108 | 173, 158, 136 | 126, 106, 78 | 57.0 / 45.1 |
| `rocket-wall-late` | 3 | 46, 40, 38 | 67, 61, 61 | 56, 46, 42 | 24.9 / 15.8 |
| `rocket-hit` | 4 | 119, 90, 86 | 128, 102, 63 | 152, 130, 86 | 48.0 / 60.1 |
| `rocket-hit-late` | 4 | 80, 59, 48 | 84, 65, 53 | 74, 58, 47 | 19.1 / 17.2 |
| `missile-hit` | 2 | 154, 133, 106 | 158, 137, 96 | 138, 117, 82 | 48.6 / 40.1 |
| `missile-hit-late` | 1 | 129, 97, 70 | 78, 59, 47 | 129, 97, 67 | 44.5 / 37.3 |

The laws are on [particle-bars.md](../ghidra/functions/vita-2048-eu-v104/particle-bars.md): the half rate,
the life, the size step, the Missile's quarter frame, and the colour. By eye, at 0.05 s the starburst is
gone and the Missile's hit is short upright yellow lines; at 0.46 s the craft still glows; the Rocket's
hit has a white fire and large soft yellow streaks.

**The Rocket at 0.2 s scores worse and is not further off by kind.** Its fire is six particles thrown at
random, and the original differs from itself by 46.6 between four shots. Over eight seeds of ours the
difference goes from 50.8 to 54.8. What is really wrong there is the smoke: the original has dark smoke
(8 % of the box under 30), ours has none, because the yellow `BANG_GLOW` is drawn over it
(particle-colour.md, "Open: the olive smoke").

**The Rocket originals stored in the comparison repository (rows 3, 6, 10, 11, 19 and 20) are from
4095** and too bright wherever a mode 3 emitter draws. They want recapturing on 4285 before they rank
anything.

**Still different by eye, causes unread.** The original's Missile hit at 0.05 s has a thin white ring round
the craft, about its own length out, that ours does not show. Ours' Rocket leaves a column of white launch
smoke over the nose at 0.6 s, before and after, where the original's nose is clear.

## The charge ring's width (2026-12-24)

**The wide blue circle round ours is the launch shockwave ring's displaced copy of the nose, not a
particle.** At 56 ticks, zeroing the two `plasma_launch` rings leaves the tight dark disc of the
original; muting any one `WO_PLASMA_CHARGING` emitter, or all three, keeps the circle (all three muted,
it is smaller). The original's eight charge frames (100 ms apart) smear the buildings round the nose but
show no crisp circle.

Ruled out: the parameter block (the values match
[bomb-and-hit-effects.md](../ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md), "The blocks"),
the per-view alpha, the trigger (charge start), the near plane (ours bends slightly less, not more), and
the draw order (`Game_Main` renders the scene before `Shockwave_Draw`, so the original's ring samples it
too). Open: what the original's ring samples. The charge's emitters are all mode 2, whose colour there
is a pool leftover, and a darker source would give a fainter copy. Not measured.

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
whether the original Omega shows the same. On our side Omega has its own light table
([`weapon-lights.md`](../ghidra/functions/vita-2048-eu-v104/weapon-lights.md), "Wired"); its frames
show the Bomb, Quake and Missile lights and nothing broken, with no original to set beside them. The Plasma
rows do not carry over as they stand: Omega's crate draws HD's `Data\Weapons`
bodies ([`weapons.md`](../ghidra/functions/ps4-omega-eu/weapons.md)).
