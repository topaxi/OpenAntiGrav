# The Missile's explosion object: lifetime, the sixteen streaks, the bloom boost

Read 2026-11-08 (`hd-missile-explo-re`) with capstone (PPC64 big-endian) over
the raw bytes of the decrypted `EBOOT.elf` (`ps3-hdfury-eu`, TOC
`r2 = 0x008ad4d8`), because Ghidra truncates these functions at AltiVec.
Static only; the live numbers quoted as corroboration are the 2026-10-07
`hd-weapon-fx` polls ([weapons.md](weapons.md), "the Missile's explosion pool,
read statically and live").

This page supersedes three claims of the 2026-10-07/08 sections of
[weapons.md](weapons.md); see "Corrections" at the end.

## The class

Sixteen objects per `MissileManager` (pointers at `manager + 0xcc + 4 i`,
count `+0x10c`), vtable `0x00864b38`. The vtable's own slots are generic
except slot 5 (`MissileExplosion_Draw`, `0x00155420`) and the two destructors
(slots 12 and 13, `0x00155d00`/`0x00155c10`); **the per-frame update is not a
virtual**: the manager calls it directly.

| Offset | Field | Written by |
| --- | --- | --- |
| `+0xe0` | byte, alive | `Start` `= 1` (`0x001558f4`), `Reset` `= 0` (`0x001548f8`) |
| `+0xf0 + 0x40 v` | the placement matrix per viewport `v` (`v < GameState + 0xe4`, two at most) | `Start` |
| `+0x170` | age, seconds | `Update` (`0x00154aec`), `Reset` `= 0` |
| `+0x174` | the saved `Bloom adaption boost`, or `-1.0` when this entry does not own it | `Start`, `Reset`, constructor |
| `+0x178` | the boost's value when the object was built | constructor (`0x00154ec4`) |
| `+0x17c` | `(1 - p)^2`, the point light's term | `Update` (`0x00154b38`), `Reset` `= 1.0` |
| `+0x180` | `2 (1 - p)`, the streak jitter's amplitude | `Update` (`0x00154b34`), `Reset` `= 2.0` |
| `+0x184` | the model (`HD_missile_explosion`) | constructor |
| `+0x190 + 0x50 i`, `i < 16` | the streak entries (below) | `Start`, `Update` |
| `+0x690` | the environment settings block (`EnvSettings_GetOrCreate`, `0x003a9520`) | constructor (`0x00154ee4`) |

The tuning block is `0x008c1b54` (through `TOC[-0x2270]`): `K0 = 2.0`,
`K1 = 1.0` (the lifetime, seconds), `K2 = 6.0` (the boost during a blast).

## 1. Lifetime: what retires an entry

**`MissileExplosion_Update` (`0x00154a78`, `this`, `f1 = dt`), confidence 85.**
Its only caller is the manager's update `0x00143580`, at `0x00143650`, in the
pool loop `0x00143638..0x00143678`:

```text
for i in 0..count:                       (count = manager + 0x10c)
    Update(pool[i], dt)
    if pool[i].alive == 0:               (lbz +0xe0, 0x00143660)
        count -= 1                       (stw r11, 0x10c(r26) at 0x00143610)
        swap pool[i] with pool[count]; i -= 1
```

`Update`, in order:

```text
if !alive: return 1
age += dt                                (0x00154adc, stored 0x00154aec)
if age > K1 (1.0): Reset(this); return   (fcmpu ... bgt 0x00154ce4 -> bl 0x00154858)
p = age / K1
SetTime(model, p)                        (AnimNode_UpdateTransformTree 0x002c1b30)
+0x180 = (1 - p) * K0                    (2 (1 - p))
+0x17c = (1 - p)^2
for each of the 16 streaks: see 2
if +0x174 != -1: env.bloom_adaption_boost = K2 + p * (+0x174 - K2)   (see 4)
```

`Reset` (`MissileExplosion_Reset`, `0x00154858`, confidence 85): age `= 0`,
both viewport matrices to identity, alive `= 0`, `+0x180 = K0`,
`+0x17c = 1.0`, `SetTime(model, 0)` and the model's draw bit cleared, and if
`+0x174 > -1` the boost is put back to `+0x178` and `+0x174 = -1`.

So an entry lives while `age <= 1.0` s, by the frame `dt`, and is freed on
the first update after its age passes one second. The live polls agree: the
pool count fell 0.98 s and 0.96 s after it rose on two boots, `+0x170` ran
linear at 1/s, `+0x17c = (1 - p)^2` and `+0x180 = 2 (1 - p)` at all 25
samples.

**The model's clock is this age.** `SetTime(model, p)` writes the
`MeshImporter` node's `+0xc0` ([plasma.md](plasma.md), "The code side"), which
the object's constructor `0x00154cf0` binds by pointer to both `UV_offset` and
`Shockwave_scalar` (`0x00154e18..0x00154e84`). With `K1 = 1.0` the normalised
time and the age in seconds are the same number.

## 2. The sixteen entries at `+0x190`: one `FatLine` streak each

**Confidence 80** for the law (one function read end to end, and the
streak's own element class already read in
[missile-ribbon.md](missile-ribbon.md)); not seen on a frame.

### The entry

| Entry offset | Field | Start |
| --- | --- | --- |
| `+0x00..+0x3f` | a 4 x 4 matrix: rows 0, 1, 2 the basis, row 3 the position | `Start`'s argument matrix, then rotated |
| `+0x40` | a `FatLine` from `RibbonEffects` pool `+0x5c`, or `0` | acquired in `Start` |
| `+0x44` | speed, `U(7, 8)` | `0x0015567c` |
| `+0x48` | node-life scale, `U(0.5, 1)` | `0x00155690` |

`U(a, b)` is `Random_RangeFloat` (`0x0028c660`, `a + (b - a) * next / scale`,
confidence 80). `Start` (`0x00155640..0x00155710`) copies its argument matrix
into each entry, draws the two numbers above, then three angles
`U(-2 pi, 2 pi)` (`TOC[-0x2220]`/`[-0x221c]` = `-6.28319`/`6.28319`) and
rotates the entry's basis by them, about its row 1, then row 0, then row 2
(`0x00677688` -> `0x006ca6b0`: builds a rotation about the given axis and
multiplies the three basis rows, the position untouched; confidence 75).
So the sixteen streaks start at the blast's centre with uniformly random
directions.

**The streak element.** `Start` (`0x00155a88..0x00155b1c`) reads
`RaceManager + 0x2dcc` (`RibbonEffects`), takes pool `+0x5c` (count `+0x5c`,
elements `+0x60`, flags `+0x64`, stride `0x60`), and for each entry takes the
first free flag, writes `3` and stores the element at `+0x40`; with no free
flag it stores `0`. Pool `+0x5c` has **20** elements
([rocket-trail.md](rocket-trail.md), "The manager"), so a second blast inside
the first one's streak life gets at most four.

### Per update

`Update` (`0x00154b40..0x00154c68`), per entry, with `a` the age:

```text
s = sin(15 a), c = cos(15 a)             (0x00676fe8 -> 0x0042fbf0 with r4 = 0 / 1;
                                          15.0 = TOC[-0x224c])
if entry.fatline: FatLine_PushChains(entry.fatline, entry.matrix, f1 = entry.scale)
pos += row1 * entry.speed
pos += row0 * (s + 2 (1 - p) * U(-1, 1))
pos += row2 * (c + 2 (1 - p) * U(-1, 1))
```

`0x0042fbf0` is the library `sinf`/`cosf` pair (a `2/pi` quadrant split,
`0.63662` and `-pi/2` at `0x008b99b4`/`0x008b99bc`, the second argument
offsetting the quadrant), confidence 85.

**The step is per update call, not scaled by `dt`.** At one update per 60 Hz
frame that is 420 to 480 units/s along the entry's row 1, with a unit-radius
`sin`/`cos` swirl in the other two axes (the same phase for all sixteen, each
in its own basis) and a random jitter shrinking from 2 to 0 over the life. The
60 Hz is assumed (the manager's update rate was not measured).

### How a streak is drawn

Not by `MissileExplosion_Draw`. The element is a `FatLine`
([missile-ribbon.md](missile-ribbon.md)); `RibbonEffects_UpdatePools` ticks it
and `RibbonEffects_Render` draws it with the other pool-1 lines under
`blend(SRC_ALPHA, ONE)`. Pool `+0x5c`'s config, read from the ELF at
`0x00921050` (confidence 90):

| Config | Value | Effect |
| --- | ---: | --- |
| `+0x10` width at `t = 1` | 0.0 | `width = 2 (1 - t)` |
| `+0x14` width at `t = 0` | 2.0 | |
| `+0x18` lifetime | 1.2 s | `node.life = entry.scale * 1.2` (0.6 to 1.2 s), but `t = life / 1.2` (the config's, not the node's) |
| `+0x1c` | 0.2 | the texture's `u` per world unit |
| `+0x20` texture | `Data/Tex/ThickLine_bighalo.gtf` (`0x0079c258`) | |
| `+0x24` chains | 1 | |
| `+0x28` node capacity | 350 | |
| `+0x2c` phase step | 0.06 | |
| `+0x30` helix radius | 0.6 | |
| `+0x34` opacity ramp | off | `alpha = 1 - t` |

**A node is born at `t = scale`, not at 1.** `FatLine_Update` divides by
the config's lifetime (its reciprocal at element `+0x0c`, missile-ribbon.md),
while `FatLine_PushChains` gives the node `f1 * lifetime`, and this caller
passes `f1 = scale` in `U(0.5, 1)`. So a streak's node is born at width
`2 (1 - scale)` (0 to 1) and alpha `1 - scale` (0 to 0.5) and grows to width 2
and alpha 1 as it dies (the oldest and newest node of a chain have their
alpha cleared). The Missile's own ribbons pass `f1 = 1.0`; `oag_fx::fat_line::Ribbon::push` takes
the scale as its fourth argument (the ribbons pass 1.0, the streaks their
`U(0.5, 1)`), and `advance` keeps dividing by `spec.lifetime`, which is the right
denominator.

One node is laid per update at the entry's position plus `row1 * 0.6` turned
about `row2` by the element's running phase, and stays where it was laid. The
streaks therefore outlive the entry: the last nodes are laid just before the
one-second retirement and live up to 1.2 s more, so the burst's lines fade by
about 2.2 s. The entry's retirement does not free the element; the pool frees
it when its last node dies.

### Wired (2026-11-08, `hd-missile-blast-wire`)

`oag_raceplay::missile_blast` and its `streaks` module play sections 1 and 2;
`oag_title::weapons::MissileTrail::blast_streak` carries the pool's config for HD
(`crates/hd/src/race.rs`, `0x00921050`, texture `Data/Tex/ThickLine_bighalo.gtf`,
4 x 64 on the disc, 20 elements). What is read and what is chosen:

- **Read, played as read:** retirement on the first update with `age > 1.0`
  (strict; the retiring update lays no node and does not move the entries);
  sixteen entries per blast, `speed U(7, 8)`, `scale U(0.5, 1)`, three turns of
  `U(-2 pi, 2 pi)` about row 1, then row 0, then row 2 (each about the row as the
  previous turn left it); per update one node at the entry's place with the node
  life `1.2 scale` and the basis rows 2 and 1 as `axis` and `reference`, then the
  step `row1 * speed + row0 * (sin 15a + 2 (1 - a) U(-1, 1)) + row2 * (cos 15a +
  2 (1 - a) U(-1, 1))` **per update call** (the tick is the original's 60 Hz
  frame, assumed); a first free element per entry, none when the pool is empty;
  the pool ageing after the entries push, freeing an element when its last node
  dies; width `2 (1 - t)` and alpha `1 - t` (`width: [0.0, 2.0]`, no ramp);
  drawn after the Missile's ribbons and before the Rocket's smoke (pools 0, 2, 1).
- **Chosen, not measured:** the basis is the struck craft's own, as the model's is
  (`Start`'s source matrix is unresolved, section "The pieces together"); the
  sense of each spawn turn (a uniform angle, so no sense can bias the burst); the
  generator (a view-side `Rng`, `0x5_9a_2b_06`, not the original's); the strip's
  vertex tint and side order are the Missile ribbons' own choices
  (`oag_fx::fat_line`).
- **Pinned by:** `oag-raceplay`'s `missile_blast::tests` (strict retirement, 16 then
  4 then 0 elements, the streaks outliving the blast by their node life, the step
  along row 1 equal to the speed and not scaled by `dt`), `oag-fx`'s `fat_line`
  tests (a node born at `t = scale` has width `2 (1 - scale)` and alpha
  `1 - scale`) and `hd_missile_blast_ground_truth::the_explosions_streaks_*` (three tests, one frame each)
  (frames from a camera 130 units to the side and 60 above the blast: near-white
  pixels 13,658 with the streaks and 3,635 without at tick 335, 9,524 against 2,548
  at tick 365 after the blast retired, 2,567 at tick 410 once every node is dead).
- **Seen:** from a camera 130 units to the side and 60 above the blast the sixteen
  streaks read as thin white lines radiating from the centre, curling slightly (the
  swirl and the jitter), thicker near their origin and thinner at the heads, and fading
  out within about 1.2 s of the blast's retirement. **From the player's own camera
  (the `--force-missile-hit` scenario, eye 19 to 22 units from the centre) they
  prolong the white-out**: whole-frame mean luma, the metric of this page's film
  numbers, against 97.8 before the hit, is 229/233/228/189/141/103 at ticks
  296/302/310/325/345/355 (ages 0.1, 0.2, 0.33, 0.58, 0.92 and 1.08 s) with the streaks
  and 226/229/220/169/94/95 without them. So the model alone is back at its pre-hit
  level by 0.92 s and the streaks hold it 44 above until about 1.0 s. **The conflict this
  raised (the lost film `m5` back within 15 of its pre-hit 135 by about 0.6 s) is resolved
  by the kept film of 2026-11-09 ("Film", below):** the conflict was a parked eye (ours,
  19 to 22 units from the centre throughout) against a flying one (`m5`'s player passed
  through the blast at 100+ units/s). An original held at a parked eye also stays white to
  about 0.75 s and clears by 0.95 s. What the film leaves open is the streaks' strength
  late in the life, not the clearing time.

### Film (2026-11-09, `hd-missile-capture`): the original's Missile hit, frame by frame, kept

**Question.** Ours clears to its pre-hit luma at about 0.92 s (model alone) or 1.0 s
(with the streaks) from the player's own camera; the lost film `m5` was within 15 of
its pre-hit luma by about 0.6 s. Which is right, and which candidate explains the gap?
**Falsification, written before the first capture:** with `e = (L - L_pre) / (L_peak - L_pre)`
(ours, model alone, at 0.58 s: 0.54; with the streaks 0.67), the conflict is confirmed if the
original's `e(0.6 s)` is under 0.2 on two or more hits, and resolved (`m5` wrong or not
comparable) if it is 0.4 or more on both. It could have gone either way.

**Method.** `scripts/rpcs3-hd-missile-film.py` (new) on RPCS3, Talon's Junction, Racebox Single
Race, Venom, Feisar, **Weapons On** (`hd-racebox-talons-venom-weapons-grid`, rebuilt by
`scripts/emu-hd-race-walk.sh` with `OAG_WEAPONS_ON=1`). It gives the player a Missile
(`*(ship + 0x5edc) + 0x204`, state 1), holds the player 12 units behind the nearest rival
ahead along the rival's velocity (re-placed before every game frame), holds TRIANGLE until the
explosion pool at `MissileManager + 0x10c` rises, then steps one game frame at a time (the lap
clock, `ship + 0x7014`). At each requested age it waits 2 s for the RSX to present the frame it
was handed, takes the screenshot and, in the same pause, the pushbuffer camera
(`ps3_pose.pick_camera`), the blast centre (`pool[0] + 0xd0`), the pool age (`pool[0] + 0x170`,
the authority for "age") and every craft's pose. After the entry retires (the field resets) the
age is the lap clock since the hit. Two modes: **fly-through** (the player flies on freely, as
`m5` did: it passes through the blast at 104 to 110 units/s) and `--hold-after-hit` (the player is
re-placed at its pose at the hit with zero velocity before every frame, so the eye stays near the
blast the way ours' parked scenario's does). Metric: whole-frame mean luma (Rec. 601) of the
screenshot, `scripts/hd-missile-film-table.py`. **Every frame is kept** under
`data/reference/hd-capture/missile-hit/` (gitignored): `hit0`, `hit1`, `hit2` (fly-through),
`hold0`, `hold1` (held), each with `pre.png`, `aNNNN.png` (NNNN the requested age in ms),
`aNNNN.json` (camera, pool age, centre, poses) and `steps.json`; ours' renders in `ours-*`.

**A trap: the `hd-race-talons-venom-pack` state has Weapons Off.** `emu-hd-race-walk.sh` presses
the WEAPONS row to Off (its own header says so). The Missile pickup state written there is
never consumed, whatever the pad does (3.5 game seconds of TRIANGLE held, the Autopilot flag
cleared, no fire): the first attempt wasted 900 frames on it. Its HUD shows `Absorb` regardless.
Fire needs a Weapons-On race.

**1. The film, fly-through, three hits (three fresh restores).** Pre-hit luma 100.0 to 102.5,
the peak 231 to 244 at pool age 0.20 to 0.25 s. `e` at pool age:

| hit | pre L | peak L | 0.1 | 0.2 | 0.33 | 0.5 | 0.58 | 0.6 | 0.75 | 0.92 | 1.08 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `hit0` | 102.2 | 234.7 | 0.78 | 0.98 | 0.74 | 0.21 | 0.15 | 0.13 | 0.03 | 0.01 | - |
| `hit1` | 100.0 | 231.4 | 0.82 | 1.00 | 0.81 | 0.17 | 0.11 | 0.09 | 0.09 | 0.09 | - |
| `hit2` | 102.5 | 244.2 | 0.78 | 1.00 | 0.70 | 0.17 | 0.15 | 0.12 | 0.07 | 0.01 | 0.07 |

(`L = pre L + e (peak L - pre L)`.)

The falsification line comes out **confirmed for `m5`'s regime**: `e(0.6 s)` is 0.13, 0.09, 0.12
(`m5` by its own numbers, 150 at 0.6 s against 135 before and a peak of 246: 0.14). The eye
leaves the blast fast: `hit2`'s pushbuffer eye is 21.5, 16.3, 12.8, 4.1 (inside the core), 11.6,
22.6, 37.7, 49.9, 55.3, 62.5 and 74.1 units from the centre at ages 0.08, 0.13, 0.15, 0.25, 0.33,
0.42, 0.6, 0.68, 0.8, 0.85 and 0.93 s (`hit0`: 28.4, 19.7, 4.6, 14.2, 19.0, 30.7, 41.1, 46.3, 58.9,
64.4 at 0.03, 0.15, 0.33, 0.45, 0.5, 0.6, 0.68, 0.77, 0.88, 0.93 s).

**2. The film, held eye, two boots.** The eye sits 26.7 (`hold0`) and 24.9 (`hold1`) units from
the centre for the whole second (ours' parked scenario: 19 to 22):

| film | pre L | peak L | 0.1 | 0.2 | 0.33 | 0.5 | 0.58 | 0.6 | 0.7 | 0.75 | 0.83 | 0.92 | 1.08 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `hold0` `e` | 101.4 | 229.9 | 0.68 | 0.96 | 1.00 | 0.94 | 0.80 | 0.76 | 0.53 | 0.35 | 0.23 | 0.08 | 0.01 |
| `hold1` `e` | 103.8 | 229.8 | 0.86 | 0.94 | 1.00 | 0.93 | 0.81 | 0.78 | 0.49 | 0.42 | 0.19 | 0.03 | -0.03 |

So with the eye parked the original **also** stays white to about 0.6 s (`e` 0.76 to 0.78),
fades through 0.75, and is back at its pre-hit luma by 0.92 to 0.95 s. The two boots agree to
0.05 at every age but 0.1.

**3. Ours, paired by the eye's place relative to the blast** (`scripts/hd-missile-film-pair.py`,
Talon's Junction, `--force-missile-hit 289:1`, age `a` is tick `290 + round(60 a)`, the blast at
`(-121.987, -50.615, -175.324)`; the camera is the film's pushbuffer eye, forward, up and field of
view with the eye moved to the same offset from ours' blast; a frame with no pushbuffer camera
borrows the nearest frame's, moved by the player's displacement; the fly-through offsets are
turned about the vertical onto ours' road direction, +x there; ours renders with motion blur
off). Excess luma over ours' own backdrop (the same camera at tick 289) and over the film's
`pre.png`, so the two backdrops do not enter:

| age (s) | 0.1 | 0.2 | 0.33 | 0.5 | 0.58 | 0.6 | 0.7 | 0.75 | 0.83 | 0.92 | 1.08 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| film `hold0` | 88 | 124 | 128 | 121 | 103 | 98 | 68 | 45 | 30 | 10 | 2 |
| film `hold1` | 109 | 118 | 126 | 117 | 102 | 98 | 62 | 52 | 24 | 4 | -4 |
| ours as wired (streaks) | 110 | 128 | 134 | 110 | 93 | 87 | 62 | 53 | 45 | 42 | 20 |
| ours without the streaks | 108 | 125 | 130 | 103 | 83 | 75 | 37 | 23 | 5 | 1 | -2 |
| ours, streak width halved | | | | | | | | 42 | 28 | 21 | 10 |
| ours, streaks born wide and bright | | | | | | | | 29 | 9 | 3 | -2 |

and fly-through, `hit0` and `hit2` against ours at each film's own eye path (the streaks add no
pixel from 0.33 s, so with and without are equal there; `hit0`'s 0.1 s is the one frame, 113 against
the film's 103):

| age (s) | 0.1 | 0.2 | 0.33 | 0.5 | 0.58 | 0.6 | 0.7 | 0.83 | 0.92 | 1.08 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| film `hit0` | 103 | 130 | 98 | 28 | 20 | 17 | 7 | 2 | 1 | - |
| ours at `hit0`'s path | 113 | 128 | 102 | 8 | 2 | 0 | 0 | 1 | 1 | - |
| film `hit2` | 111 | 142 | 100 | 24 | 21 | 17 | 10 | 5 | 2 | 10 |
| ours at `hit2`'s path | 114 | 135 | 113 | 5 | 3 | 2 | 0 | 0 | 1 | 1 |

**What the film says.** *The film says the original clears to within 0.15 of its pre-hit luma (in `e`) by 0.58 s when
the player flies through the blast, and by 0.95 s when the eye is held 25 to 27 units away.
Ours differs by +0.4 to +0.5 in `e` at 0.58 s in its parked scenario (eye 19 to 22 units, against
a flying original); at the film's own eye path it differs by -15 to -20 luma (ours clears sooner)
at 0.5 to 0.6 s in flight, and with the streaks by up to +35 luma late (0.83 to 1.08 s) at a held
eye. The eye's distance explains the first; the streak strip's width explains part of the
second.*

**Candidates.**

- **Eye distance: ruled in** as the cause of the conflict (confidence 78, "probable": paired on two
  fly-through films and one held film, each ours render a placed camera over a different
  backdrop; the original's side is measured, three and two boots at 90). Ours at the film's eye
  path clears at 0.5 s (excess 5 and 8 against the film's 24 and 28); the film at a held eye stays
  white as ours does. The earlier comparison set a parked ours against a flying original.
- **The update rate, 60 Hz: ruled in, not as a rate but as the age's quantum** (90 that the age
  moves in whole 1/60 s, a runtime observation of 270 steps; 75 that `dt` per `Update` is 1/60 s). Each of 270
  age steps over the five films (one game frame asked for) is a whole multiple of 1/60 s, 0 to 4 of
  them, 77 of exactly 1/60 s, so `dt` per `Update` is 1/60 s, not the frame's own variable time. Whether the
  manager runs `Update` once per 1/60 s frame (rather than twice with 1/120) is not
  distinguishable from the age alone; the lap clock and the age advance 1 s per second.
- **The width read as a half-width: ruled in as a contributor, not sufficient** (55, "plausible": ours paired on one held film; the experiments are local
  switches, not the original's own numbers). At a
  parked eye, ours as wired is +5, +18, +35 and +21 luma over the mean of the two films at 0.75,
  0.83, 0.92 and 1.08 s; halving the half-width leaves -7, +1, +14 and +11. In the film's late
  frames the lines are thin; in ours the strip is a wide white sheet that crosses the frame
  (`pair_hold0_orig_with_without.png`, middle column). The same experiment with the node's width
  and alpha running the other way (wide and bright when born, thin and clear at death) matches
  0.92 s on (3 against 4 to 10) and 1.08 s, and undershoots 0.75 and 0.83 s by 20 and 18. Neither
  is the answer; the film sits between them.
- **The strip's `v` side order: not tested.** It changes which edge of the texture each side
  samples, a thin-line texture's own shape; mean luma cannot see it.
- **The model alone is too short at a parked eye** (ours without the streaks is 22 to 28 luma
  under the film's mean at 0.7 to 0.83 s): the film's tail there needs something the model does not
  give. The streaks are right to exist; their late strength is what is wrong.

**Seen, not measured.** The film's late frames (0.7 to 0.95 s, held) show orange and red
concentric shockwave rings round the whole frame, stronger than ours', which are pale yellow;
ours' camera there is also rolled against the film's (the track bank at ours' blast differs).
Not pursued.

**Caveats.** (1) With the game paused and 2 s given, the
screenshot is the last frame the game handed over, but its drawn age may be one or two
`Update`s behind the pool age (the onset reads 109 at pool age 0.033 to 0.05 and 213 at 0.083 to
0.117 in all five films, while ours at tick 292 is already 179): the film's luma at an age is a
frame one or two ticks (0.017 to 0.033 s) older. (2) The pushbuffer gave no camera for about a
third of the frames (the white-out frames, mostly: "no frame-unique value loaded into both
register 256 and 260"); the borrowed camera is marked in `luma.json` (`camera_source`). (3) Each
original frame carries RPCS3's "Press and hold the START button to resume" pause overlay, top
left, the same in every frame. (4) Ours' blast orientation is the struck craft's own (chosen) and
the track around ours' blast is not the original's: the backdrop is removed by the excess
metric, not matched. (5) Held-eye: two boots, one geometry (the player's own hit pose); the
fly-through three boots. Each original number was seen on 2 to 3 boots; ours is deterministic.

**Reproduce.** Restore the state, then `scripts/rpcs3-hd-missile-film.py [--hold-after-hit]
--out data/reference/hd-capture/missile-hit/<name>`; `scripts/hd-missile-film-pair.py --film
<dir> --out <ours dir>`; `scripts/hd-missile-film-table.py <dirs>`. The *without*, *half* and
*wide-when-born* columns come from a local, uncommitted build with these switches (the committed
engine has none):

```rust
// crates/raceplay/src/missile_blast.rs, spawn_hd_missile_blast: start no streaks
if let Some(pool) = self.view.hd_missile_streaks.as_mut()
    && std::env::var_os("OAG_SCRATCH_NO_STREAKS").is_none() { pool.start(slot, position, orientation); }
// crates/fx/src/fat_line.rs, Ribbon::advance, after `node.fade = 1.0 - t;`
if self.spec.width == [0.0, 2.0] {
    match std::env::var("OAG_SCRATCH_STREAK_MODE").as_deref() {
        Ok("natural") => { node.half_width = t * (death - birth) + birth; node.fade = t; }
        Ok("half") => node.half_width *= 0.5,
        _ => {}
    }
}
```

**2048 / Omega.** Not checkable: the measurement needs the pool age and the blast centre read
from live memory, and no readout was used for 2048 (Vita) or Omega (shadPS4, which has no
memory readout). The streaks are wired for HD alone, so nothing here moves them.

**Next.** Not tuned: the law stays as read (confidence 80), and the width and the
alpha direction stay as the config reads them until a node-level read (`FatLine_PushChains`'s
`f1` use, `FatLine_Update`'s `t`) explains why the film's lines are thinner than `2 (1 - t)`
half-widths. Captures that would settle the rest: a held eye in front of the blast (so the streaks
cross the frame) at ages 0.4 to 1.2 s, and the draw's own `c[464].x` age per frame to remove the
one-or-two tick caveat.

## 3. Which node draws which material

**Confidence 90**: read off the files, and three of the four chunks matched
to the original's own draws.

`HD_missile_explosion.vex` (`DATA02`) is `world / Root` with four keyed
`Anim Transform` children, each holding one `Mesh` node whose payload `+0x30`
names a chunk of `HD_missile_explosion.rcsmodel`. The chunk's `+0x20` picks
the material (`oag_rcs::rcsmodel::Mesh::material`). Read with a throwaway
`oag-rcs` test over `vex::nodes` and `rcsmodel::Model::parse` (not kept):

| Node | Mesh node | Chunk (hash) | Indices | Material |
| --- | --- | --- | ---: | --- |
| `sphere` | `sphereShape` | 0 (`532d1720`) | 4,320 | `hd_missile_explosion_core_glow` |
| `bloom` | `bloomShape` | 1 (`37dbf9be`) | 10,080 | `hd_missile_explosion_lightrays_glow` |
| `rays` | `raysShape` | 2 (`2cbe4fd5`) | 2,700 | `hd_missile_explosion_lightrays_glow` |
| `shockwave` | `shockwaveShape` | 3 (`fdfed0de`) | 3,072 | `hd_missile_explosion_shockwaves_glow` |

Four nodes, three materials: **`bloom` draws the rays' Fresnel-shell program,
not the core's.** The earlier wording "core: the sphere and bloom"
(`weapons.md`, `hd-missile-blast`, and `oag_mesh`'s `MISSILE_CORE` doc) is
wrong about `bloom`; the engine's draws are right anyway, because the slot
bits are earned per chunk from the chunk's own material.

**The live match.** `hd-whiteout`'s `run1 hit0` frame (`weapons.md`,
"`hd-whiteout`", point 3) listed three draws carrying the age in `c[464].x`,
with index counts 224, 96 and 140. Those dumps kept only the last 256-index
batch of each `0x1824` method (corrected the same day,
`docs/reverse-engineering/rpcs3-capture.md`, "Index batches"), and
`4320 mod 256 = 224`, `10080 mod 256 = 96`, `2700 mod 256 = 140`. So those
three were `sphere`, `bloom` and `rays`; `shockwave`'s `3072` is a whole
number of batches and would have read 256.

**Blend, state and parameters**, each already read and cited here only:

- Blend: HD authors `SRC_ALPHA, ONE` on all three materials
  (`oag_rcs::rcsmodel::psp2::lineage_blend`, re-derived from the disc by
  `hd_lineage_blend_ground_truth.rs`).
- State on the original's frame: additive `SrcAlpha/One`, depth test `LEQUAL`,
  depth mask off, culling off, alpha test off (`weapons.md`, `hd-whiteout`
  point 3, confidence 75).
- Programs (`weapons.md`, `hd-missile-blast`, confidence 70):
  `core_glow` `rgb = tex(u, v + 0.5 U).rgb * colour.rgb`, `a = tex.a * colour.a`;
  `lightrays_glow` `rim = sat(1 - N.V)`, `f = sat(0.9 - 0.9 rim^5)^5`,
  `out = (f tex(u, U).rgb, tex.a)`; `shockwaves_glow` the Bomb ring's program
  with `c = 0.45 S - (v + 0.05 n)` and `a = colour2.a * sum(tex(c, c).rgb) * (1 - S)`.
- `U` (`UV_offset`) and `S` (`Shockwave_scalar`) are the same four bytes,
  the `MeshImporter` node's time, which `Update` sets to `p` every frame
  (section 1; `MissileExplosion_Construct` binds both by pointer).
- Node scales: the `Anim Transform` keys ([plasma.md](plasma.md)), **front-loaded, not
  a line** (next section).

### The scale keys: most of the growth is in the first quarter second

Read 2026-12-27 off the file with a throwaway dump (`seconds_per_key` `1/60`, frames are
60 Hz, the scale a signed 8.8 fixed point): Omega's `Data/Weapons2048/HD_missile_explosion.vex`
(byte-identical to 2048's own copy), confidence 90 for the keys, which are data.

| Frame (age, s) | `sphere`, `bloom`, `rays` | `shockwave` |
| ---: | ---: | ---: |
| 0 (before the first key, held) | 1.00 | 0.098 |
| 1 (0.017) | 1.00 | 0.098 |
| 2 (0.033) | 3.04 | 0.398 (blend) |
| 3 (0.050) | 4.88 | |
| 4 (0.067) | 6.53 | 1.00 |
| 5 (0.083) | 7.99 | |
| 10 (0.167) | 12.93 | 5.61 (blend) |
| 15 (0.25) | 15.00 | 9.45 (blend) |
| 30 (0.5) | 17.22 (blend) | 20.96 (blend) |
| 60 (1.0) | 18.00 | 44.00 |

The three glow meshes author 25 keys (frames 1 to 15, then 17, 20, 23, 26, 29, 33, 37, 43, 49
and 60): a burst at 72 % of its final scale by 0.167 s and 83 % by a quarter second, the rest
creeping to 18. The earlier "1 to 18 over 60 frames" read as a line and is not one.

**What the scale multiplies** (Omega's `.rcsmodel`, the mesh objects' bounding spheres in
their own space, `oag_rcs::rcsmodel::psp2::nodes::MeshObject::sphere`): `sphere` 0.98,
`bloom` 2.26, `rays` 6.45, `shockwave` 2.05. So at the first key the core is a ball a metre in
radius, 3 m a tick later, 6.4 m at 0.067 s, 12.7 m at 0.167 s and 17.7 m at the end; `bloom`
ends at 41 m, `rays` at 116 m (the "radius 6.4 -> 116 m" of [plasma.md](plasma.md) is the rays
mesh, not the core) and `shockwave` at 90 m. Confidence 90 for the keys and the radii (both
data), 70 for the picture they make (not yet drawn against the original's frames).

**The bind pose is the end of the animation, not the start.** The container's bind matrices
(read off the file, `+0x28` on the PS4 layout) put `sphere`, `bloom` and `rays` at scale `18.0`
and `shockwave` at `300.0` (its keys end at 44). A build that bakes by bind and plays no keys
draws the blast frozen at its largest from the first tick: a 17.7 m core, a 41 m bloom shell and
a 614 m ring. Omega's loader did exactly that for every weapon `.rcsmodel` (it passed no motion
to `psp2::build`) until the model was built on its `.vex`'s keys when the file authors any
(`oag_raceplay::load::weapon_models::load`). The same freeze held the HD Bomb's `core1`,
`shell1` and `shell2` and the 2048 Bomb's `joint1` and `Mine02a`/`Mine02b` at their export pose.
`oag_raceplay`'s `omega_weapon_bodies_ground_truth::the_missile_blast_scales_on_the_keys_its_file_authors`
samples the model's node table at the authored frames, and fails on a model built on its bind.
**HD's own PS3 file**: only the end keys (1 and 18, 0.0977 and 44) were read before; whether its
25 keys are these is **checked, applies, not read** (the file is big-endian; the dump reads
little-endian). HD's loader plays the `.vex` and never had the freeze.

## 4. The bloom boost: a blast raises `Bloom adaption boost` to 6 and lets it back

**Confidence 80** for the law (three functions agree: `Start`, `Update`,
`Reset`; the live `+0x174 = 5.0` while alive and `-1.0` when free matches the
owning branch on Talon's Junction, which authors 5). **Its effect on a frame
is not measured.**

`+0x690` is the environment-settings singleton (`0x006772e8` ->
`EnvSettings_GetOrCreate` `0x003a9520`), and its `+0x53c` is
`HDR and Bloom.Bloom adaption boost` (the registrar's key at `TOC[-0x6340]`
-> `0x007b0770`, stored at `0x003a9d08`; engine default 15.0 at
`0x003a9880`, the circuit's file overrides it).

```text
construct:  +0x178 = env.boost;  +0x174 = -1                         (0x00154ec4, 0x00154e94)
Start:      +0x174 = env.boost
            if env.boost == +0x178: env.boost = K2 (6.0)              (0x0015590c..0x0015592c)
            else:                   +0x174 = -1   (another blast owns it)
Update:     if +0x174 != -1: env.boost = 6 + p (+0x174 - 6)           (0x00154c6c..0x00154c88)
Reset:      if +0x174 > -1:  env.boost = +0x178; +0x174 = -1          (0x00154930..0x0015494c)
```

**It is live.** The post chain reads the field every frame at `0x003b6230`
(`EnvSettings_GetOrCreate` then `lfs f13, 0x53c(r3)`), multiplies by `0.25`
(`0x008b743c`) and the adapted luminance, clamps at 1 (`fsel`) and writes
`(1 - min(adapted * boost * 0.25, 1)) * contribution` into the gate's
constant ([renderer.md](renderer.md), the gate's `contribution.y`). So on a
circuit that authors 5, a blast at age 0 drops the fade
`1 - min(0.25 a b, 1)` by `0.25 a` in absolute terms (`a` the adapted
luminance; 20 % of it at `a = 0.4`, 60 % at `a = 0.6`), and clamps it to 0
from `a >= 2/3` where 5 would still leave some; on a circuit that authors
more than 6 (Sol 2 authors 15) it raises the fade instead.

**Conflict, open.** `hd-whiteout` reported the gate and composite programs'
patched constants identical in its `base`, `hit0` and `hit1` dumps. With
this law the gate's fade should differ at `hit0` (boost 5.92) unless
`adapted * boost * 0.25 >= 1` in both frames or the constant compared was not
the fade. Not resolved; the next read is the gate program's patched
`contribution.y` in a base and a hit dump of the same boot.

**The Bomb does the same, and the guard is shared.** `NormalBombBlast` code
reads the same field at `0x001518f8` against its own saved copy (`+0x2d8`,
`+0x2d4`) and loads `0x40c00000` (6.0) beside it; not read further here. Each
guard compares the live value with its own object's saved default, so
whichever blast, Missile or Bomb, moved it first owns it until it retires.

## The pieces together

What one Missile detonation is, for wiring:

1. An entry is taken per viewport the hit point is visible in, while the
   pool holds fewer than 16.
2. For 1.0 s (retired on the first update with `age > 1`): the model at the
   hit, its four nodes at `p = age`; the point light `(500, 200, 50)`,
   range `150 (1 - p)^2`, exponent `7 (1 - p)^2 + 1.5`
   ([weapons.md](weapons.md), "Weapon point lights"); the bloom boost at
   `6 + p (authored - 6)`.
3. Sixteen `ThickLine_bighalo` streaks from the centre in random directions,
   one node per frame for that second, each node living `1.2 U(0.5, 1)` s,
   born at `t = scale` and widening to 2, additive; all from the shared
   20-element pool.

## 2048 and Omega

Census, the code not read on either. **The streaks are wired for HD alone**
(2026-11-08): the path is gated on the title's `missile_trail`, whose ribbon
elements are unread on 2048 and Omega, and the pool's config block
(`0x00921050`) was read from HD's ELF only, so wiring either would be a guess at
the numbers, not a free reuse of the code path. The census below stands.

- **2048** (`PCSF00007` v1.04 `eboot.elf`): carries `HD_missile_explosion.vex`
  / `.rcsmodel`, `Shockwave_scalar` (three times, as HD) and
  `data/Tex/ThickLine_bighalo.gxt`. **Checked, applies, not wired** for
  sections 1 to 3: the same model, the same parameter name and the same streak
  texture; whether its `Update` keeps `K` = `(2, 1, 6)` was not read. Section 4
  **checked, differs**: 2048 has no `Bloom adaption boost` key (its bloom
  vocabulary is `Bloom.Bloom Factor`, `Bloom.Bloom Gate`,
  `Bloom.Luminance Factor`), so the override cannot be the same field.
- **Omega** (`omega-eu` and `omega-eu-patch` `eboot.bin`): carries
  `HD_missile_explosion.vex`/`.rcsmodel` and `data/Tex/ThickLine_bighalo.gnf`,
  and its `MissileManager_Construct` (`0x013574d0`) builds a pool with an
  explosion object ([../ps4-omega-eu/weapons.md](../ps4-omega-eu/weapons.md)).
  **Checked, applies, not wired** for sections 1 to 3 on the same terms. No
  `Shockwave_scalar` string (its programs bind by another route, unread).
  Section 4 **checked, differs**: no `Bloom adaption boost` key either (its
  vocabulary is `Bloom.Bloom Gate`, `Bloom.Bright-pass *`, `BloomHDR.*`).

## Corrections to earlier sections

Of [weapons.md](weapons.md)'s 2026-10-07 (`hd-weapon-fx`) and 2026-10-08
(`hd-missile-blast`) entries, left as written there:

- "Which function advances `p` and frees the entry was not found ... it runs
  through a computed store": it is `MissileExplosion_Update`
  (`0x00154a78`), called directly from `0x00143650`; the count's decrement is
  the plain `stw r11, 0x10c(r26)` at `0x00143610`, a swap-with-last.
- "There is no age clock in the object ... the node clock runs on the render
  tree's own tick": the age is `+0x170`, and `Update` sets the node clock to it.
- "`+0x17c` ... never stored by this class's own functions": stored at
  `0x00154908` (`Reset`) and `0x00154b38` (`Update`).
- "The 16 entries ... read by nothing ... confidence 45": read by `Update`
  every frame; they are the streaks (section 2).
- "core: the sphere and bloom": `bloom` is a `lightrays_glow` chunk (section 3).
- [plasma.md](plasma.md) calls `0x00154cf0` `MissileManager_Construct`; it is
  the explosion object's constructor, called in a 16-iteration loop
  (`0x00141d2c`, `cmpwi r24, 0x3c`) of `MissileManager_Construct`'s twin
  `0x00141a88` and at `0x00142114` in `MissileManager_Construct`
  (`0x00141e70`) itself.

## Named here

| Address | Name | Confidence |
| --- | --- | ---: |
| `0x00154a78` | `MissileExplosion_Update` | 85 |
| `0x00154858` | `MissileExplosion_Reset` | 85 |
| `0x00155568` | `MissileExplosion_Start` | 80 |
| `0x00154cf0` | `MissileExplosion_Construct` | 80 |
| `0x00143580` | `MissileManager_Update` | 75 |
| `0x0028c660` | `Random_RangeFloat` | 80 |

No Ghidra rename was applied in this lane; `just apply-names` replays these
rows, and this page is authoritative (ADR-0005).
