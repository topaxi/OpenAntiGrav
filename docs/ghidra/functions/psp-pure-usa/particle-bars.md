# Pure's emitter pool draw: class 6 is Pulse's bar

**Binary:** `pure-psp` `BOOT.BIN` (USA, UCUS-98612), image base `0x08804000`.
**Status:** static read of the disassembly (`/pure/BOOT-psp-pure-usa.BIN`, the VFPU words read as VFPU). No live hit on PPSSPP: Pulse's
twin was hit live every frame on `WO_REPULSER` ([`particle-system.md`](../psp-pulse-usa/particle-system.md), "`ParticleSystem_DrawPoolBars`");
Pure's was not breakpointed. No rename and no `names.tsv` row (the addresses stay `FUN_`, as in [`hull-overlay.md`](hull-overlay.md)).

Pure's `Data\Psys\WO_*.POB` files are Pulse's format, and the draw of an emitter's own particles is the same pool dispatcher.

## The dispatcher, `FUN_088756bc` (Pulse's `ParticleSystem_DrawEmitterPool`, `0x08918bf8`)

Confidence **85** (every step below has its Pulse twin; the jump targets are read off the table).

- Pushes the matrix stack, binds the sprite and applies the blend class (`res+0xc0`, `jal 0x0886ec38`, Pulse's `ParticleSystem_ApplyBlendClass`).
- Dispatches only when the atlas grid is at most 16 cells (`lhu 0xa0 * lhu 0xa2 < 0x11` at `0x08875ab4..0x08875abc`); a larger grid
  draws nothing, as on Pulse.
- Switches on `res+0xb8` (`lw a2, 0xb8(a0)`, bound `< 7` at `0x08875ad0`), jump table at `0x08a498f0` (stored unrelocated, `+ 0x08804000`):

| Index | Table word | Target | Pulse's twin |
| --- | --- | --- | --- |
| 0, 1 | `0x00071b78` | `0x08875b78` calls `0x08875e88` (`jal 0x00071e88` at `0x08875c0c`) | `ParticleSystem_DrawPoolSquares` ("Near the eye" below) |
| 2 | `0x00071c1c` | `0x08875c1c` calls `0x088742b0` | `ParticleSystem_DrawRolledQuads` (a `sin`/`cos` roll and a quad of `size * aspect` by `size`) |
| 3, 4 | `0x00071e00` | `0x08875e00` | nothing is drawn |
| 5 | `0x00071cc0` | `0x08875cc0` calls **`0x088746c8`** | `ParticleSystem_DrawPoolBars` |
| 6 | `0x00071d64` | `0x08875d64` calls `0x08874bc4` | `FUN_08918160`, the capped bar (not read here) |

Index 5 is class 6 and 6 is class 7, the same indices as Pulse's page.

## The bar, `FUN_088746c8` (Pulse's `ParticleSystem_DrawPoolBars`, `0x08917c7c`)

Read against Pulse's five steps (confidence **85**: the arithmetic is the same, the output format differs):

1. `A = M * (particle + 0x40)`, `B = M * (particle + 0x50)` (`vtfm4.q` at `0x08874888..0x08874890`). Skipped when either `z > -1.0`
   (`lui a3, 0xbf80`, `c.le.s` at `0x088748a0..0x088748bc`); no near fade.
2. `B` becomes the particle's `+0x60` (the last drawn frame's `A`, seeded with this frame's on first draw, bit `4` of `+0x81`) when
   `res+0x20 & 0x3000000 == 0` and the byte at `0x08ab0628` (`lbu t0, -0x7c04(0x29)`) is 0: the same test and the same global address as
   Pulse's.
3. `zm = (A.z + B.z) / 2` (`vadd.s`, `vpfxs [1/2]`), both ends scaled by `zm / z` (`vrcp.s`, `vscl.q`): the same screen points on one
   depth, the **mean**, not the farther depth HD's bar and the template wedge take.
4. `d = normalize(B.xy - A.xy)`, `(0, 1)` at zero length (`vcmp.s EZ`, `vcmovt`); `n = (d.y, -d.x) * size` (`+0x70`, `S700`),
   `a = d * size * aspect` (`res+0x4c8`, `S701`, `vscl.p ... S701` at `0x088749c0`).
5. Four corners `A - a - n`, `A - a + n`, `B + a - n`, `B + a + n` (`vadd.q C430, C400, C410` and the `vsub.q` variant, `C400 = (-a, a)`,
   `C410 = (-n, n)`, `C420 = (A, B)`), colour `+0x74`, the UV words from the atlas table at `+0x10..+0x1c` of the cell
   (`lv.q C720/C730`, `0x0887493c`).

**Where it differs from Pulse: the output.** Pure writes six floating-point vertices of `0x20` bytes per particle (`0xc0`, the buffer is
`0x140 * 0xc0`) and submits `GU_TRIANGLE_STRIP` with vertex type `0x1fe` and `6n - 2` indices (`li a1, 0x1fe`, `0x08874b98`); Pulse packs `s16`
positions at `x8` as type `0x11e` and undoes the scale with a `0.125` matrix. The geometry is the same strip law; only its
encoding differs, and the floats carry no `x8` quantisation (Pulse's grid is `1/8` of a view unit).

## What Pure authors for this draw

`Data\Psys\WO_WEAPON_ABSORB.POB` (27,872 bytes) parses to **three** emitters, not one:

| Emitter | Role | Read |
| --- | --- | --- |
| `WO_WEAPON_ABSORB` | the streak: class 6, life 7 ticks, `20` ticks of `3` per tick, colour mode over-life (the table is purple `(109, 22, 167)` to magenta `(181, 14, 147)`), `res+0x4c8` aspect **2.0**, size keyframed to `0.16128`, resource flag `0x2000000` (the streak's far end stays at the spawn), spawn probability `0.1`, 64x64 sprite | drawn on Pure as the bar of this page |
| `ring1` | a **template** (`template: true`), render mode 2 = **class 3**, additive, 64x64 sprite, size `0.96..1.152`, alpha `0..100`, life 50 ticks, stretch `+0xf0` constant, roll keyframed | muted on Pure (held off, see "What is still open") |
| `glow` | a template, class 3, additive, 64x64 sprite, life 30 ticks, stretch keyframed, roll keyframed | muted the same way |

So the earlier reading "one emitter, no `rings` emitter" (this page's predecessors, [`hull-overlay.md`](hull-overlay.md), "Pure's POB",
and `weapon-absorb-pairs.md`) counted the streak alone: the file does author a ring and a glow, and the draw that plays them is Pulse's (next section).

## The template draw is Pulse's (static, `/pure/BOOT-psp-pure-usa.BIN`)

Four functions, each read against its Pulse twin (`/pulse/BOOT-psp-pulse-usa.BIN`). Confidence **85** for the set; the addresses stay `FUN_`
(no rename, no `names.tsv` row), like the rest of this page. Not hit live on PPSSPP.

| Pure | Pulse's twin | What matches |
| --- | --- | --- |
| `FUN_088741d4` | `ParticleSystem_DrawInstanceTree` `0x089177e4` | the child chain at `+0x1ac`/`+0x18`, the `res+0x20 & 0x400000` order flag picking pool-then-templates or templates-then-pool, the template list at `+0x1b0` linked by `+0x78`, the death and sibling instances at `+0x1a4`, `+0x1a8` |
| `FUN_08875138` | `ParticleSystem_DrawParticle` `0x089186bc` | the matrix push and identity, blend class `res+0x878` (`FUN_08872c38`, Pulse's `ParticleSystem_ApplyBlendClass`), the **template's own sprite** bound from the record at `res+0x890` (`FUN_0887edf0`, Pulse's `Texture_BindEmbedded`), the atlas `TexScale`/`TexOffset`, and the dispatch on `0x2b033c[res+0x874] & 0xf0000000`: class 7 capped streak, class 6 streak, class 3 rotated sprite, classes 1 and 2 the inline quad. Class 3 draws only at view `z <= -1.0` (`DAT_08a88500` is `-1.0` on Pulse; Pure compares the literal). The table at `0x08ab433c` reads `0x10000000, 0x20000001, 0x3000001f, 0x4000001d`: class is index + 1, as Pulse's |
| `FUN_08872e50` | `ParticleSystem_DrawRotatedSprite` `0x08916610` | read in full against Pulse's disassembly: half-width `aspect * size`, half-height `size`, the same two trig calls in the same order, the same four corner expressions (`B*w - h*A`, `-h*B - w*A`, ...), the same UV constants and `Gu_DrawArray(4, 0x19f, 4, 0, ...)`; arguments are roll `+0x5c`, size `+0x30`, aspect `+0x64`, colour `+0x34`, position `+0x00` |
| `FUN_0893fc34` | `ParticleSystem_UpdateParticleFields` `0x088f7e64` | size channel (`res+0x10`) times the instance severity (`instance + 0x34` through the handle lookup), colour table `res+0x470` at `age * 255.999` unless `res+0x870 == 2`, alpha (`res+0x1d0`), atlas accumulator (`res+0x2b0`), the roll law (`res+0x390`: mode 3 accumulates the spawn rate, flag `0x20` absolute, the coin bit flips the sign), the aspect channel (`res+0xf0`: `v > 0` stores `1 + v`, else the size is multiplied by `1 - v` and `1 / (1 - v)` is stored), the age step, the class 6 and 7 end copy, and the follow of the owner node `+0x120` |
| `FUN_0893f808` | `ParticleSystem_InitParticleFields` `0x088f79b4` | the same field order, the `16.0` seed of the atlas accumulator, `0x10` in `+0x38`, a final `dt = 0` sample |
| `FUN_0893d848` | `ParticleSystem_InitInstance` `0x088f58a4` | the same gate (`res+0x9a4 != 0`, list head `res+0x9a8`, next record `+0x8cc`), one `0x80`-byte particle per template pushed on `instance+0x1b0`, the `+0x94c` child recursion |

`ring1` and `glow` are both render mode 2, so class 3: the branch that is the same routine on both executables, not the inline quad of classes 1 and 2
(`FUN_08872d18`, unread here). `oag_fx::psys::template` already plays that law (`DrawRotatedSprite` quad, roll, stretch, sprite of its own), so enabling
it for Pure is data, not code (`oag_title::Effects::templates`); **no title lists one yet**, because Pure's absorb burst with them on was
far too bright at 0.75 s (`docs/rendering/weapon-absorb-pairs.md`) and the reason is unread.

**Not read: the global byte at `0x08a8f604`.** `FUN_08875138` calls `FUN_08874090(res+0x878)` before and `FUN_08874114` after the draw when it is
non-zero. [`quake.md`](quake.md) names the byte as the VR-build gate for `WO_QUAKE_VR`; the effect node's draw (`FUN_08872690`) saves it and clears it for a
node whose flag `+0x140 & 8` is set. The writers are `FUN_08847a54` and `FUN_08848bf8` (the craft code). A normal race is taken to run with it clear;
this was not watched live, and the two helpers (they change depth and blend state) are unread.

**The burst's stagger is a node delay, not a late spawn (static, confidence 80).** `FUN_08925e20` (the absorb burst, `rocket-and-collision-fx.md`) loops
eight times, writing `i * 0.1` into the global `0x08a8f5c0` and calling `ShipCollisionFx_Trigger`. The spawn `FUN_08872894` makes the instance
(`FUN_0893af74` then `FUN_0893d848`, so the templates exist) **at once** for every node and stores the global in the node's `+0x198`. The node's update
`FUN_08872400` counts `+0x198` down by `dt` and returns before it moves the node or calls the instance update (`FUN_0893db48`, `ParticleSystem_Update`'s twin) while it
is above zero; the node's submit `FUN_0887206c` draws nothing while it is above zero. So node `i` ages and draws from `i * 0.1` s, which is how ours schedules it
(`oag_title::Burst::Sequential`): the stagger is **not** the cause of the 0.75 s excess. Pulse's burst is the same shape.

**What is still open (below 50).** Why the original shows one faint glow at 0.75 s where ours, with the templates on, shows two saturated wingtip glows
(+17.0 craft-box luma against +3.1). Candidates not settled: the severity the templates are sampled at (`instance + 0x34`, read through the handle),
what draws the original's ground ellipse, and the global byte at `0x08a8f604`. And the ground ring: the original's ring is a flat
ellipse on the road around the craft; `ring1` is a camera-facing class-3 quad, so it cannot be that ellipse by itself, and ours shows no ring.

**Live attempts that did not read it (do not repeat as written).** On PPSSPP 1.20.4 every execution breakpoint armed after the ship-update
loop (`FUN_08875138`, `FUN_088756bc`, `FUN_088746c8`, `FUN_0893d848`, `FUN_0893f808`, `FUN_08925e20`) delivered its first stop 1.7 to 20 craft-clock
units late, so "no hit in the first second" says nothing about the burst; and the craft clock at `+0x960` is not seconds. The handle table at
`*(manager + 0x4694)` (`FUN_0893892c`: records of `0xc` bytes, `ptr, id, generation`; capacity `0x200`) read empty at every stop of an absorb, and a heap scan for
the burst's resource found no instance pointing at it, so the instance is not reachable that way. A passive recipe that should work: at each
`Ship_UpdateWeapons` stop (the one breakpoint that fires reliably, `0x0892935c`, frames counted by hit index) screenshot the window, and scan RAM for
`0x80`-byte template particles whose `+0x44` is the template record of `ring1` or `glow` and whose `+0x50` is `50` or `30`.

## Wired

`oag_title::Effects::pool_bars` lists the effects whose class-6 emitters keep the bar on a source that does not take Pulse's PSP
laws as a whole, and `capped_bars` those whose class-7 emitters keep the capped bar. Pure lists (`oag_pure::effects::EFFECTS`):

| Effect | `pool_bars` | `capped_bars` | Decided by |
| --- | --- | --- | --- |
| `WO_WEAPON_ABSORB` | yes | no | `weapon-absorb-pairs.md` (the burst pair) |
| `WO_SHIP_COLL_SPARK_DAMAGE` (c6 2, c7 1) | yes | yes | "The collision spark pair" below |
| `WO_SHIP_COLL_SPARK_NODAMAGE` (c6 2) | yes | no | the same |
| `WO_PLASMA_HEAD` (c6 1) | yes | no | the picture, see "Not wired" (wired 2026-12-03 on the lead's reading of the pair) |

Pulse's PSP is unchanged (it takes every law), HD, 2048 and Omega list none (their class-6 draw is HD's render-mode 5 far bar, `far_bars`).
`oag_title::Effects::templates` lists the effects whose sprite templates play on a source that is not Pulse's PSP (`oag_fx::psys::streak::Kept`); **no
title lists one**: Pure's absorb burst was too bright at 0.75 s with `WO_WEAPON_ABSORB` listed, and the reason is unread. Tests:
`crates/raceplay/src/tests/pure_absorb_bar.rs` (`pure_loads_its_absorb_burst_as_the_pool_bar_and_can_play_its_templates`: the table's load keeps them
muted, `Kept { templates: true }` plays them with roll, stretch and sprite; `pure_loads_its_collision_spark_streaks_as_the_pool_and_capped_bars`: the
spark's two class-6 emitters load as the bar and the `bits` emitter as the capped bar, the no-damage file's two as the bar; emptying either list turns
that test, the list test and `streak_census` red).

## The class 7 bar, `FUN_08874bc4` (2026-12-03, static, confidence 85)

Index 6 of the same dispatch is Pulse's `FUN_08918160`, the capped bar and not the plain bar: mean depth of the two ends
(`vadd.s` of the two `z`, `vpfxs [1/2]`), both ends scaled to it, `d = normalize(B.xy - A.xy)` with `(0, 1)` at zero length, `n = (d.y, -d.x) * size`
(`+0x70`) and `a = d * size * aspect` (`res+0x4c8`), the same near test as class 6 (both `z <= -1.0`). It writes **ten vertices of `0x20` bytes a
particle** (`0x140`, the buffer is `n * 0x140`): `A - a - n` twice (a degenerate join), `A - a + n`, `A - n`, `A + n`, `B - n`, `B + n`, `B + a - n`,
`B + a + n` twice, so a head cap `a` long beyond one end, the body, and a tail cap beyond the other, and submits `GU_TRIANGLE_STRIP`, vertex type
`0x1fe`, **`10n - 2`** vertices (the decompile's `FUN_088ee51c(4, 0x1fe, (iVar28 / 0x140) * 10 - 2, 0, ...)`; the disassembly of this routine's tail was
not read). Pulse's `FUN_08918160` writes the same ten-vertex, `10n - 2` strip through
`Gu_DrawArray`; the atlas rows come from the cell record (`+0x10..+0x24`) where Pulse's template routine (`0x08916d00`) has the constants `0`, `0.5`, `0.5`, `1`, the same on a one-cell
sprite (not checked on a flipbook). `oag_fx::psys::StreakDraw::Capped { aspect }` is that law.

Class 6 (`FUN_088746c8`), read here in full again: `n = bytes / 0xc0`, `a2 = 6n - 2` (`addiu a2, a2, -2` at `0x08874b90`), vertex type `0x1fe`, strip.

## Live: what the original's GE list holds (2026-12-03, PPSSPP 1.20.4 software renderer, `gpu.record.dump`, `psp-ge-dump.py census`)

A class-6 emitter's pool is one strip draw of **`6n - 2`** vertices (type `0x1fe`, `prim` 4), a class-7 pool one of **`10n - 2`**; a draw of **`6n`**
vertices is another class (squares and glows, six a particle). Each emitter binds its own sprite, so a draw is told apart by its texture address and
its count over the frames, and an effect by what appears after its trigger and is not in a dump taken before it
(`scripts/psp-pure-contact-frames.py --dump-at=-1,...`, `scripts/psp-pure-weapon-fire.py --dump-at=-1,...`, control `-1`). The shared sprite `0xdbc600`
is used by several emitters at once (ambient ones too), so a count on it alone says nothing; a count that grows on a **new** texture says a lot.

| Trigger (Vineta K, Feisar, Time Trial) | New strip draws after it | Reading |
| --- | --- | --- |
| wall scrape, no-damage spark forced (`a2 = 0`) | two `6n - 2` draws on `0xdbc600`: 10 and 16, then 22 and 52, then 22 and 108 (n = 2, 3, 4, 9, ...) at the frames the spark lives; none in the control dump | the file's two class-6 emitters, drawn as the pool bar (confidence 90) |
| wall scrape, damage spark | the same two, plus a `10n - 2` draw on `0xdbc600` (178 = 18 particles at update 4, 78 at 9) | the `bits` class-7 emitter as the capped bar; the control for this run was not dumped, and the shared sprite makes the attribution **75** |
| Plasma charging (weapon 8, fired by the fire byte) | one `6n - 2` draw on its own texture `0xe17aa0`: 88, 100, 124 (n = 15, 17, 21) | `WO_PLASMA_HEAD`'s one class-6 emitter is drawn as the bar |
| Quake (weapon 3) | two `6n - 2` draws on their own textures `0xe1f590` (364, then 574) and `0xe20510` (40, 112, 148), and a `6n` draw on `0xe21e90` | `WO_QUAKE`'s two class-6 emitters are drawn as the bar; the `6n` draw is a square emitter |
| Missile (weapon 2) into a wall | a `10n - 2` draw on its own texture `0xdfadf0` (278, 168, 318, 38, 178, 58: n = 28, 17, 32, 4, 18, 6), a `6n` draw on `0xdfd0f0` | `WO_MISSILE_EXPLO`'s class-7 emitter as the capped bar (80); `WO_MISSILE_BOUNCE`'s is not told apart from the other `10n - 2` draws on `0xe11e50` |
| wreck, `Ship_SetState(entity, 5)` (`psp-pure-wreck-blast.py --from-injection`) | six `10n - 2` draws, one a node, all the same count (68, then 128, then 138 to 158) on `0xdc2df0`, and six `6n` draws on `0xdd9f70` | `WO_SHIP_DEATH_SPARKS`'s class-7 emitter at the six wreck nodes as the capped bar (confidence 85) |

## The collision spark pair (2026-12-03)

Pairs are the original's body pose and ours posed there (`psp-pure-contact-ours.py`: `--pose-from`, `--field-from`/`--field-warmup`, the spark
thrown by `--pose-spark SLOT:NODE:AGE:SEVERITY[:nodamage]`), frame k being the stop of update `contact + k` and the picture two updates older
(the burst pair's lag), the game loop 30 Hz. The contact is a real scrape (cross held, left stick pushed into the wall); the call is the
original's own, `f12` read at the first `ShipCollisionFx_Trigger` stop (`0x0888e340`, `a1` kind, `a2` damaged): `0.63` on the frontal scrape, severity
`0.63 * 2 + 0.4 = 1.66`, the node `1` chosen where the original's spark sits on the nose. Measure: warm-bright pixels (HSV V >= 0.75, S >= 0.45, hue
10 to 65) in x 120..370, y 112..215 of the 480x272 frame, with the pre-spark frame (original) or the same scene without a spark (ours) as the
control (`scripts/streak-box-metrics.py`).

**Damage spark, frames 5 to 10 pooled**: mean hue original **29.4**, ours with the bar **33.6** (+ capped `bits` 32.8), ours white **47.3**; mean saturation
0.60, 0.72 (0.70), 0.61; warm pixels 571, 409 (463), 418. The stated band (hue within 12 degrees, saturation within 0.15, count within 0.5x to 2x of the
original) holds for the bar on the pooled numbers and fails for white on hue; the same four metrics frame by frame (count 0.19x at k 8, longest
component 123 px against 15 at k 6) do not hold, because the original's frame at k 8 holds the glow of another emitter and a handful of random
particles, so a single frame's count and extent move by a factor of three between two sparks of the same effect. The pictures read: ours white draws
long pale-yellow rays, ours with the bar draws short orange streaks and embers like the original's (k 6).

**No-damage spark** (the original's `a2` forced to `0` at the first call, so a probe write, not a contact seen; ours `nodamage`): the trigger applies
`intensity * 2 + 0.4` **only on the damaged branch** (`ShipCollisionFx_Trigger`'s decompile: `ParticleSystem_SetScaleParams` after the `0x44415053` spawn
alone), so the no-damage spark runs at the file's own scale and ours is thrown at severity `1.0`. Frames 6 and 8: hue original 34.1 and 37.3, bar 35.2 and 33.9,
white 47.9 and 40.4; saturation 0.74 and 0.69, 0.73 and 0.70, 0.63 and 0.64; count 165 and 48 against bar 310 and 154 and white 447 and 256 (the bar nearer
at both); longest component 34 against bar 41.6 and white 43.8 at k 6. The bar is nearer the original than white on every metric with a non-empty
original frame. (At severity `1.66`, as the damage branch scales, ours' bar was three times the original's size: the scale is a trigger detail.)

**Not decided: the counts at k 8 differ by a factor of three in both directions** (damage spark: ours with the bar 28 warm pixels against the original's 149,
0.19x, the original's frame holding the glow of another emitter; no-damage: ours 154 against 48, 3.2x). Whether ours' streaks live longer or the age
lag is one update off is untested; the spark's glow and smoke are other emitters (the original's big flash at k 4 is not the streak).

**Not wired (each decided against its own frame; a first set of weapon pairs of 2026-12-03 pressed circle, which is the absorb, and is withdrawn)**.
Fire is square (`input-bindings.md`, `OPT_CTRL_FIRE`); the original fires by writing the held id and the fire byte (`psp-pure-weapon-fire.py`), ours by
`--give <weapon>` and square at tick 520 on the original's pose (`psp-pure-contact-ours.py --weapon` presses circle and is **not** the recipe: use
`--input-script` with `square`):

- `WO_QUAKE` (c6 2): ours now draws the wave and the original's wash at the held pose (k 12, 24, 36) and white and bar differ. Warm-bright pixels
  right of x 230 with the pre-fire frame as control: original 2856, 1213, 28; white 5260, 3059, 251; bar 4550, 2086, 121 (pooled 4097, 8570, 6757: white
  2.09x, bar 1.65x); mean hue 24.1, 23.9, 24.2; saturation 0.56, 0.53, 0.55. The bar is nearer on count and extent at two of three frames and level on
  hue (white nearer by 0.01 degrees), which is **not** "nearer on hue and count"; and both draw tall pink and yellow streak columns at k 36 that the
  original's debris-and-glow frame does not hold, so ours' Quake streaks are too strong by a cause that is not the draw law. Left unwired; wiring it
  is `engine_effects::QUAKE_EFFECT` in `POOL_BARS`.
- `WO_PLASMA_HEAD` (c6 1) - **wired on the picture**: a valid pair (square, charge 0.4 to 1.0 s): ours white draws two long straight white-blue beams about 200 px
  across the nose where the original draws thin jagged violet arcs about 100 px; ours with the bar draws thin jagged blue-white arcs. **The pre-stated
  arc-length metric did not separate them** (longest bright-thin component 164 px original, 56 white, 58 bar: the original's arcs touch its glow and merge
  into one component), and the box counts are dominated by the dark disc and violet glow (3100 to 8900 pixels against ours' 130 to 630); the picture decided.
  The GE list agrees (one new `6n - 2` draw on its own texture). Ours lacks the original's large purple charge disc around the head (see the handover thread).
- `WO_MISSILE_EXPLO`, `WO_MISSILE_BOUNCE` (c7 1 each): from the held pose ours' missile has not exploded by tick 700 (byte-identical white and capped frames
  at ticks 556 to 700). A frame needs a natural flight into a wall.
- `WO_SHIP_DEATH_SPARKS` (c7 1): `--force-wreck 40:7` shows the rival's wreck from tick about 70, a small fireball far down the road; white and
  capped differ by 0.2 px at tick 76. (An earlier comparison at tick 166, 2.1 s after the edge, was past the 1.5 s blast and is withdrawn.)

For all four the original's GE list above shows the law; wiring one is adding its name to `POOL_BARS` or `CAPPED_BARS` in `crates/pure/src/effects.rs`
and a pair that shows ours drawing it.

**A held-out scrape could not be scored.** Four further scrapes (the same state, cross held, stick pushed) gave `f12 = 0.0016`, `0.0226`, `0.0077`,
`0.0020` (a near-stationary craft at the wall), whose first trigger call is gated and the spark appears at k 8 to 10, and one aligned on the effect
spawn (`--spawn`) whose spark sat at the craft's left front where none of ours' four locators (nodes 0 to 3; 4 and 5 do not exist on the Feisar hull)
reproduces it with ours' own chase camera. So the wiring of the collision sparks rests on the first scrape, the forced no-damage scrape, and the GE
census, not on a second scored pair.


2048 and Omega: **checked, differs** - their templates are HD's lineage (`ps3-hdfury-eu` `PartRender`), not this PSP routine, and are left muted. HD: not this engine.

## Near the eye (2026-11-26)

Pure's pool routines carry Pulse's near tests, read statically (confidence **85**, no live hit;
the Pulse laws are in
[particle-system.md](../psp-pulse-usa/particle-system.md#2026-11-26-near-the-eye-what-the-psp-does-with-an-emitted-particle)):

| Pure | Routine | Near test |
| --- | --- | --- |
| `FUN_08875e88` | squares, classes 1 and 2 | none at view `z > -1.0`; for `-2.0 < z` alpha times `(z + 1.0) *` the float at `0x08a8f61c` (zero in the file, written at run time; Pulse's twin holds `-1.0`, inherited) |
| `FUN_088742b0` | rolled quads, class 3 | none (no float compare anywhere in the listing) |
| `FUN_088746c8` | bars, class 6 | none if either end has `z > -1.0` (above) |

The class 7 routine (`FUN_08874bc4`) is read above ("The class 7 bar"): the capped bar, the same near test as class 6.
The GE's screen-range drop was measured on Pulse alone and is inherited. Played through
`oag_title::Looks::psp_particle_clip`.
