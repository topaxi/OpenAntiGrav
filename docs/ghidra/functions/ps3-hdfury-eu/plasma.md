# The Plasma, per tick: `PlasmaManager_Update` and what it calls

2026-09-16. Functions in `EBOOT.elf` (WipEout HD / Fury, PS3, `BCES-00664`,
EU). Picks up where [`weapons.md`](weapons.md) left `PlasmaManager_Construct`
(`0x001457b8`) and the `Plasma.cpp` constructor pair: the manager's vtable
(`PTR_DAT_008aadd4` -> `0x00864698`, slot 3 -> OPD `0x00877360` ->
`0x00146e68`) is the per-tick walker, and the walker holds the state
machine. This page was read **second**, against
[`ps4-omega-eu/plasma.md`](../ps4-omega-eu/plasma.md), whose x86 decompile
is the cleaner of the two; every number below is the PPC's own, resolved
through this function family's TOC (`0x008ad4d8`, `exact` per
`scripts/ps3-toc.py`, so the `DAT_` addresses Ghidra shows are the right
ones here - see [memory.md](memory.md) for why that has to be said).

**The names here are applied**, from [names.tsv](names.tsv).

| Address | Name | Confidence | What it is |
| --- | --- | ---: | --- |
| `0x00146e68` | `PlasmaManager_Update` | 88 | two passes over the 16-slot pool at `+0x84`, live count `+0xc4` |
| `0x0011fc88` | `Plasma_Update` | 85 | `(dt, plasma)`: the floor follower, a separate function here |
| `0x00120fe8` | `Plasma_Init` | 88 | arms the held bolt, 1.0 s charge, `WO_PLASMA_HEAD`/`_CHARGING` |
| `0x0011f810` | `Plasma_Launch` | 82 | `(plasma, node_matrix, craft_velocity)`; called at charge expiry |
| `0x00146838` | `Plasma_CheckShipHit` | 85 | `(manager, slot)`: the +-6.0 corridor test, damage, blast |
| `0x00121878` | `Plasma_PostUpdate` | 80 | the 10.0 s reap, the charge-glow ease, the visual |
| `0x0011f6c0` | `Plasma_Detonate` | 85 | `(plasma, &position)`: releases the psys, starts the explosion per viewport |
| `0x00127cd0` | `WeaponExplosions_Start` | 88 | `WO_PLASMA_LIGHTNING_EXPAND`, track fit, shows the models |
| `0x00127948` | `WeaponExplosions_Update` | 88 | vtable slot 3 of `0x00863ef8`: `age += dt`, done at 3.5 s |
| `0x00127770` | `WeaponExplosions_Collapse` | 85 | once at 1.3 s: `WO_PLASMA_LIGHTNING_COLLAPSE`, hides the models |
| `0x00126dc0` | `WeaponExplosions_Reset` | 88 | zeroes age, seeds the three ramps |
| `0x001270b8` | `WeaponExplosions_Draw` | 85 | advances the ramps, scales the three models, `UV_offset` |
| `0x0002ca00` | `WeaponStats_ParsePlasma` | 90 | the `Plasma` `<Stats>` reader - the same name `psp-pulse-usa`'s `0x0880cc2c` carries |

Unnamed: `0x00126d80` (a static initialiser that only writes the second and
third model lifetimes, `1.3`, into `0x008c18ac`/`0x008c18b0` - confidence
below 70 for a name), `0x00146470` (the blast-radius impulse loop, called
from the ship hit, not decompiled), `0x00145ef8` (the mine/bomb clearance
pass, not decompiled), `0x0011eba0`/`0x0011ebb0` (the pass-two "may I
recycle" query and the teardown, not decompiled).

## `PlasmaManager_Update` (`0x00146e68`)

Confidence **88**. `dt` arrives in `f1`. Slot layout differs from the PS4
but the shape is the same: flags `+0x40` (`8` live, `1` armed, `2` net-held,
`4` destroyed), charging `+0x50`, charge `+0x54`, age `+0x58`, destroy
pending `+0x12c`.

```c
for each live slot p:
    if (p->charging == 0) {
        Plasma_Update(dt, p);                              // 0x0011fc88
        if (p->flags & 1) {
            Plasma_CheckShipHit(mgr, i);                   // 0x00146838
            FUN_00145ef8(mgr, i);                          // mines/bombs in the path
        }
    } else {
        p->charge -= dt;
        if (p->charge <= 0.0f && !(p->flags & 2)) {        // 0.0 at TOC-0x26b8 = 0x008aae20
            node = p->craft->+0x5f34; orthonormalise node->matrix (+0x38);
            Plasma_Launch(p, matrix, ship_entry + 0xe0);   // 0x0011f810
            if (g_GameState.mode >= 0x10) net message 0x40 (PlasmaNetFire), 0x50 bytes
        }
    }
    Plasma_PostUpdate(p);                                  // 0x00121878
    if (p->destroy) Plasma_Detonate(p, &p->position);      // 0x0011f6c0, + 0xa0
pass two: for each slot with flags & 4, if FUN_0011eba0(p): swap-remove, FUN_0011ebb0(p), flags = 0
```

`Plasma_PostUpdate` (`0x00121878`) holds the reap:

```c
if (10.0f <= p->age || (p->flags & 4)) p->destroy = 1;    // DAT_008aa010 = 0x41200000
else {
    if (p->charging) p->glow += (p->glow_target - p->glow) * p->glow_rate;   // + 0x190 <- (+0x194, +0x198)
    ...visual placement (0x00121418) unless the craft is hidden
}
```

**Hardcoded 10.0 s, no authored `timetodie`** - and the Plasma `<Stats>`
block on this binary has no such attribute to read (below). Same as Pulse,
same as Omega.

## `Plasma_Init` (`0x00120fe8`): the wind-up is 1.0 s, hardcoded

Confidence **88**. `*(param_1 + 0x54) = DAT_008a9f44._4_4_` - that is the
word at `0x008a9f48` = `0x3f800000` = **1.0** - with `+0x50 = 1`
(charging), `+0x58 = 0` (age), `+0x40 |= 8`, `+0x110 = -(craft + 0x7850)`
(the carried normal starts as minus the located track sample's down, that is the
track's up, not the craft's: [projectile-launch-normal.md](projectile-launch-normal.md)), and `+0x124 =
*(0x008c1868 + 4)` = `0xbf99999a` = **-1.2**, the same seed Omega's
`Plasma_Init` writes as a literal. Two particle systems are attached at
`p + 0xb0`: `'PLHE'` (`WO_PLASMA_HEAD`) and `'PLCG'` (`WO_PLASMA_CHARGING`),
both owned by the race-wide `RaceManager` instance as
[weapons.md](weapons.md) already noted for the explosions. A camera shake,
not controller rumble ([rumble.md](rumble.md#not-this-library)),
`FUN_000a3528(0.07, 1.0, ...)` (`0x008aa000 = 0x3d8f5c29`, `0x008a9f48`)
if the craft is local, and two shockwave rings are raised on
`p + 0x1a0` (`Shockwave_Add`, blocks at `*0x008a9f40 + 4` and `+ 0x74`; 2026-12-23 section).

**`charge_time` is authored and unread, third binary.**
`WeaponStats_ParsePlasma` (`0x0002ca00`) stores it at stats `+0xbc`. A
program-wide `search_instructions` for `lfs` with operand `0xbc(r` returns
68 hits and **none in any function attributed to `Plasma.cpp` or
`PlasmaManager.cpp`** (`0x0011eba0`..`0x00121878`, `0x00145ef8`..
`0x00147020`); the same search scoped to `Plasma_CheckShipHit` for
`0xc0(r` finds the `damage` read at `0x00146d6c`, which is the
calibration. Pulse's authored `3` and this binary's own value are both
three times a wind-up that is compiled in.

## `Plasma_Update` (`0x0011fc88`): the floor follower

Confidence **85**. The PPC decompile is a wall of Altivec permutes, so the
constants were read out of the TOC rather than the pseudocode:

| Role | Where | Value |
| --- | --- | ---: |
| probe length along the carried normal | `0x008a9fc0` | **6.0** (Omega 6.0, Pulse 12.0) |
| fall, world Y, per second | `0x008a9fe4` | **-50.0** |
| ride height above the hit point | `0x008a9fd8` | **4.0** (Omega 4.0) |
| km/h -> m/s | `0x008a9fdc` | **`0x3e8e2eb2` = 0.2777**, the same odd literal as Omega's walker |
| launch-ramp window | `0x008a9f48` | 1.0 s |
| `+0x124` ramp: `min(0, x + dt * rate)` | `0x008a9fe8`, `0x008a9f20` | rate 3.0, ceiling 0.0 |

Control flow, read off the branch structure:

```c
p->age += dt;  p->prev = p->position;  next = p->position + p->velocity * dt;
kind = Collide(track, next, next - p->surface * 6.0f, &out);      // 0x0007be58
if (kind < 6 && kind in {0, 4, 5})  p->destroy = 1;                // a wall
else if (kind == 0x7f)               fall: velocity.y -= dt * 50.0f     // open air (Pulse's code, Pulse's role)
else                                 ride: surface = out.normal; next = hit + normal * 4.0f; renormalise
speed = class speed (g_GameState + 0xd4 selects stats +0xcc..+0xd8 - FOUR classes, no SuperPhantom)
if (p->age < 1.0f) speed = (1.0f - p->age) * p->launch_kmh + p->age * speed;   // + 0x4c
p->velocity = dir * (speed * 0.2777f);
kind = Collide(track, p->prev, next, &out);                        // the travel segment
if (kind < 6 && ((1 << kind) & 0x31))  p->destroy = 1;             // kinds 0, 4, 5 again
if (p->destroy) Event_Push(0x33, next);                            // FUN_00677048
p->ramp = min(0.0f, p->ramp + dt * 3.0f);                          // + 0x124
```

The wall/open-air enumeration is **Pulse's** (`0`/`4` wall, `0x7f` none -
[psp-pulse-usa/plasma.md](../psp-pulse-usa/plasma.md)) with `5` added;
Omega renumbered it (`4, 5, 6, 8` wall, `0xe` none). The gravity axis is
world-vertical on both HD ports and along the carried normal on the PSP.

`Plasma_Launch` (`0x0011f810`, confidence 82 - read from its constant loads
and its call site rather than a full decompile): `lfs` from the TOC pulls
`3.6` (`0x008a9fb8`), `1.0`, `0.0`, the launch light's `24.0` radius and
`(2.2, 1.6)` colour (`0x008a9fbc`, `0x008a9fac`, `0x008a9fb0`) and the
`0.06`/`0.3` rumble pair (`0x008a9fa4`, `0x008a9f80`) - the same five
things Omega's `Plasma_Launch` does with the same numbers.

## `Plasma_CheckShipHit` (`0x00146838`): the corridor and the damage

Confidence **85**. For every craft except the firer (`p + 0x44`), the craft
position is projected onto the segment `prev -> position`; a hit needs the
projection inside the segment and the perpendicular distance strictly
between `0x008aae24 = -6.0` and `0x008aae28 = 6.0`. Then:

```c
p->destroy = 1;
stop the travel emitter; Sound_Play(1.0f, emitter, ..., "PLASMAHITSHIP");   // 0x007852e8 - Pulse's cue name, not Omega's NGP_
if (victim is remote) Event_Push(0x33, hit);
online-stat bump for modes 0x10/0x11/0x14 (a counter at +0x8c of 0x0004d7e0's object)
if (g_GameState.mode < 0x10) {                                     // local play
    if (firer == local player) victim->hit_by_local = 1;           // + 0x124
    victim->last_attacker = firer;  victim->last_weapon = 2;       // + 0x13c, + 0x138
    victim->hits         += 1.0f;                                  // + 0x12c, 0x008aad8c
    victim->damage_taken += stats->damage;                         // + 0x120 += stats + 0xc0
    victim->slowdown     += stats->slowdown_time;                  // + 0x130 += stats + 0xe4
    FUN_00146470(mgr, hit, firer);                                 // the blast-radius impulse, unread
}
else net message 0x18 to the victim's owner
```

**No `weapon_damage_multiplier` here.** Omega multiplies `stats->damage` by
the firer's handling `+0x4c4`; this binary adds `stats->damage` raw. Whether
HD's handling XML has the attribute at all was not checked - the PS4 code
is the only place it was seen read.

`WeaponStats_ParsePlasma`'s block, in `strcasecmp` order, each name
resolved through the function's TOC:

| Attribute | stats offset |
| --- | ---: |
| `charge_time` | `+0xbc` (unread) |
| `damage` | `+0xc0` |
| `blastradius` | `+0xc4` |
| `blastforce` | `+0xc8` |
| `slowdown_time` | `+0xe4` |
| `venomspeed` / `flashspeed` / `rapierspeed` / `phantomspeed` | `+0xcc` / `+0xd0` / `+0xd4` / `+0xd8` |
| `launchspeed` | `+0xdc` |
| `absorb` | `+0xe0` |

Eleven attributes against Omega's fourteen: no `superphantomspeed`, no
`screen_shake_amount`/`_time`. The four-way class switch in `Plasma_Update`
matches.

## `Plasma_Detonate` (`0x0011f6c0`) and the explosion

Confidence **85**. Releases the head and charging psys (`+0x5c`, `+0x60`),
sets flags `(& ~8) | 4`, calls the teardown `FUN_0011ebb0`, then for each
viewport (`g_GameState + 0xe4` of them) the first that passes
`FUN_002d64d0(-1, pos, pos, v)` gets `WeaponExplosions_Start(p->explosion,
pos)` (`+0x140`) and the loop stops. A bolt no viewport can see never
starts its explosion, and pass two recycles the slot as soon as
`FUN_0011eba0` says so.

`WeaponExplosions_Start` (`0x00127cd0`): `+0x191 = 1` (active), spawns
`'PLED'` (`WO_PLASMA_LIGHTNING_EXPAND`) at the position, fits a basis to the
track under it (`FUN_000a97f0`) into `+0x90..+0xc0` and per viewport into
`+0xd0 + v * 0x40`, shows the three models (`+0x54`, `+0x58`, `+0x5c`:
`HD_plasma_ring`, `HD_plasma_sphere`, `HD_plasma_halo` in that order - the
`.vex` names resolved from `WeaponExplosions_Construct`'s TOC slots
`-0x31ec`, `-0x31e8`, `-0x31e4`), calls `WeaponExplosions_Collapse` once
(a no-op at age 0), raises **two** shockwave rings (blocks `+0x30` and
`+0xa0` of the block `WeaponExplosions_Construct` fills at `*0x008aa260`),
and sets `+0x34 |= 6`.

`HD_plasma_ball` is not among them: on this binary as on the PS4 it is the
bolt's own head, not part of the explosion.

What animates the three models:

| | ring | sphere | halo |
| --- | ---: | ---: | ---: |
| ramp `(cur, target, rate)` at | `+0x60` | `+0x6c` | `+0x78` |
| seeded from | `*0x00994070 + 0`, `0x008c18b4`, `0x008aa264` | `+4`, `0x008c18b8`, `0x008aa268` | `+8`, `0x008c18bc`, `0x008aa26c` |
| target | **100.0** | **7.1** | **7.0** |
| rate | 0.01 | 0.3 | 0.2 |
| advanced while `age <=` | 1.7 s (`0x008c18a8`) | 1.3 s (`0x008c18ac`, written by `0x00126d80`) | 1.3 s (`0x008c18b0`, same) |
| basis | per-viewport | shared (`+0x90`) | per-viewport |

`cur += (target - cur) * rate` per `WeaponExplosions_Draw` call, the model's
basis scaled by `cur`, then `FUN_002c1b30(age, model)` - the `UV_offset`
constant `WeaponExplosions_Construct` looks up by CRC on each model.
`WeaponExplosions_Update` adds `dt` to `+0x50` and retires the object when
`age >= 0x008aa2b4 = 0x40600000 = 3.5 s`; `WeaponExplosions_Collapse` fires
once at `0x008aa25c = 1.3 s`, spawning `'PLCE'` and hiding all three.

**One hedge on the second and third windows.** On disk `0x008c18ac` and
`0x008c18b0` hold `0.0`; the `1.3` is written at runtime by `0x00126d80`,
and that function is gated (`if (param_1 != 1) return; if (param_2 !=
0xffff) return;`) on two arguments whose meaning was not read. If the gate
never fires, the sphere and halo never scale at all. The reading stands on
corroboration rather than on the gate: Omega's `0x01372600` is a plain
`void (void)` static initialiser that writes the identical `1.7, 1.3, 1.3`
triple unconditionally, and two independently-compiled binaries agreeing on
the triple is what makes `1.3` the right number here.

The rates and lifetimes are Omega's exactly; the targets are not (Omega
50 / 2.0 / 3.0). Given that both titles ship the same three `.vex` names,
the likeliest reading is that the PS4's `rcsmodel` re-exports carry a
different base scale - unverified, and the reason this row is in the
comparison table rather than a claim about the models.

## What is not verified

- `Plasma_Launch`'s body beyond its constants and call site.
- The blast-radius loop `FUN_00146470` (Omega's, read in full, applies a
  `blastradius`/`blastforce` falloff impulse to every craft; this one was
  not opened).
- What `FUN_0011eba0` checks before a slot is recycled (Omega: the
  explosion's `active` byte).
- Whether the HD handling XML carries `weapon_damage_multiplier` at all.
- What `0x00126d80`'s `(1, 0xffff)` gate means, i.e. when the two `1.3 s`
  windows actually get written (see the hedge above).

## 2026-09-17: implementation pass - the Collapse/Draw split, and both `.pob` internal names confirmed

Landing the bolt and the explosion in `oag-game` (`crates/raceplay/src/blast_models.rs`,
`crates/title/src/weapons.rs`) forced two checks past what this page's
`WeaponExplosions_Start`/`_Collapse`/`_Draw` section already established.

**`WeaponExplosions_Collapse` (`0x00127770`) and `WeaponExplosions_Draw`
(`0x001270b8`) were re-decompiled to settle an apparent contradiction**: this
page's own table says the ring is "advanced while `age <= 1.7 s`" but
Collapse "hides all three" at `1.3 s`. Both are true and answer different
questions. Collapse's own body clears bit `0x4` at offset `+0x34` on all
three model nodes (`&= 0xfffffffb`) - a node-visibility flag, distinct from
anything `Draw` reads: `Draw`'s three blocks are gated purely on `age`
against each model's own window (`PTR_DAT_008aa258[0/1/2]` = 1.7/1.3/1.3 s)
and never touch `+0x34` at all, and the transform-write helper `Draw` calls
(`_opd_FUN_00327500`) touches a different bit range (`0x0f000000`, a "dirty"
nibble) on the same offset. So the ring's own ease keeps computing between
1.3 s and 1.7 s, and nothing shows it: Collapse's node-hide fires first and
`Draw`'s per-model window is not what draws or hides anything on screen.
**Implemented as**: all three models draw with the recovered ease from `0 s`
and go invisible (`hd_ease` forced to `[0.0; 3]` for the draw alone, object
state unaffected) from `1.3 s` to the `3.5 s` object reap - i.e. HD's own
node-hide, not the per-model window. Confidence 85 stands, now corroborated
rather than merely read.

**`WO_PLASMA_LIGHTNING_EXPAND`/`_COLLAPSE`, confirmed against the disc's own
`.pob` internal name field, not just the fourcc.** `scripts/psarc.py cat` on
`DATA02`'s `wo_plasma_lightning_expand.pob`/`_collapse.pob` and a raw `xxd`
of the header shows the ASCII name field reading `WO_PLASMA_LIGHTNING_EXPAND`
and `WO_PLASMA_LIGHTNING_COLLAPSE` byte for byte - both load and resolve
their emitters live (`oag-game`'s own loader report: 1 emitter each).

**`0x00121418` (`Plasma_PostUpdate`'s visual-placement call, "not
decompiled" in the table above) was opened but not resolved to a name.**
Confidence stays below 70 by this project's own rubric, so it is not
renamed. It branches on a byte at `param_1+0x50`: when clear, a bare
placement (`_opd_FUN_00327500(node, param_1+0x150, 0)`); when set, a full
Gram-Schmidt basis build off two vectors read from `param_1+0x160`/`+0x170`
(normalize, cross, cross again - the same shape `Race::projectile_model_matrices`
already builds off velocity and a reference), consistent with a
velocity-plus-carried-normal basis but not enough to say which field is
which without more work. **The engine implementation uses velocity alone**
(`Race::plasma_ball_model_matrices`, reusing the Rocket's own helper) -
chosen, not measured, and said so in that function's own doc comment.

**Observed, not yet explained: the picture is oversized.** `HD_plasma_ring`'s
own target scale (100.0) produces a sphere that fills most of the frame at
normal chase-camera distance - screenshot at
`/home/topaxi/.cache/oag/drive/reports/hd-weapon-models-screenshots/t200-detonation.png`
(kept alongside this thread's report). The number itself is read at
confidence 88 and re-confirmed this session; the loader report shows every
one of the three models resolving a real material through the lit race pass
(not the "no material" flat-shading gap the shield shell has), so the size
is not a missing-material artifact. The likeliest explanation is still the
one already on this page - a base-scale mismatch between what this session
assumed (`cur` as a literal uniform-scale multiplier on the model's own
authored unit) and what the original composes it against - but nothing this
session did settles which. Left as an open finding rather than a silent
correction, per `CLAUDE.md`'s rule against inventing a fix with no evidence
behind it.

**Gated off the same day, before merge.** At `t200`/`t400` the chase camera
sits *inside* the 100-scale sphere for a real span of its 3.5 s life, which
reads as the whole frame going solid grey then tinted purple - worse than
the billboard fallback it replaces, and a regression by CLAUDE.md's own
"draw nothing and say so" rule. `blast_models::HD_BLAST_MODELS_DRAWN`
(`false`) now gates the ring/sphere/halo trio's *draw* off while every other
Plasma line here keeps running unaffected: the bolt's own head, both
`WO_PLASMA_LIGHTNING_EXPAND`/`_COLLAPSE` triggers, and this trio's own
age/ease tracking (`RaceView::advance_plasma_blast_models`) - so the next reader
only has to flip the constant once the scale composition above is
understood. The load report now says so explicitly on an HD source: "HD
plasma explosion models loaded, not drawn: the recovered scale ease
produces a screen-filling sphere - see plasma.md's 2026-09-17 'the picture
is oversized' section."

## 2026-09-23: the scale reading holds; the three models are simply that big

The open question above - "a base-scale mismatch between `cur` as a literal
uniform scale and what the original composes it against" - was put to the
models and to `WeaponExplosions_Draw` directly. **Nothing composes against
`cur`: it is a uniform scale on an orthonormal basis, onto a model whose
authored radius is several metres.** Read on the `ps3-hdfury-eu` database
the bridge serves as `/hdfury/EBOOT-ps3-hdfury-eu.elf` (language
`PowerPC:BE:64:A2ALT-32addr`, 26,100 functions - the pre-`lvlx` import, so
every vector sequence below was checked against `llvm-objdump
--triple=powerpc64` rather than taken from the decompile).

### The models' own extents

Measured by `crates/render/examples/hd_weapon_extents.rs`, which builds each
`.vex`/`.rcsmodel` pair through `mesh::rcs::build` - the exact path
`oag_game`'s weapon loader takes - and walks the `.vex` node tree with
`oag_vex::vex::world_transforms_at` at eight times from 0 to 3 s:

| model | shape | model-space radius | node transforms | material, authored blend | texture |
| --- | --- | ---: | --- | --- | --- |
| `HD_plasma_ring` | flat disc in XY, `z = 0.0156` | 8.82 | identity at every sampled time | `hd_plasmaring_glow`, `SrcAlpha, One` (additive) | `plasma_ring.gtf` 256x256, mean RGB 8.9 of 255 |
| `HD_plasma_sphere` | sphere | 4.06 | identity at every sampled time | `plasmasphere_glow`, `SrcAlpha, OneMinusSrcAlpha`, second sampler `noise.gtf` | `plasma_1024x1024.gtf` |
| `HD_plasma_halo` | flat disc in XY | 8.98 | identity at every sampled time | `hd_plasmahalo_glow`, `SrcAlpha, One` (additive) | `plasma_halo.gtf` 256x512, mean RGB 25.6 |

**The ring is not ~14x smaller than the other two**, which is what a
composition error behind the `100.0` would have needed; its radius is the
halo's to within 2%. And no node in any of the three carries a scale, static
or keyed, so there is no authored factor for `cur` to multiply against
either. Confidence **95** on the extents (a direct parse, the same builder
the race draws with).

### What `cur` feeds: a uniform scale, by the select mask

`WeaponExplosions_Draw` (`0x001270b8`), per model: splat `cur` to all four
lanes, `vmaddfp` it into the basis' three rows, then `vsel` each scaled row
against the unscaled one under the 16-byte mask `*PTR_DAT_008aa280` =
`*0x00769cd0` = `{0, 0, 0, 0xffffffff}` - so X, Y and Z of every row take the
scaled value and only W keeps the original. The translation row (`+0x30`) is
copied unscaled. The result goes to `_opd_FUN_00327500(node, &matrix, 0)`,
which is a plain 64-byte copy into `node + 0x80` plus a dirty-bit update on
`node + 0x34` and its children - no normalisation, no second factor. Then
`_opd_FUN_002c1b30(age, node)`, which walks the node tree calling a virtual
(slot `+0x40`) on the three `Anim Transform`-family classes
(`PTR_PTR_008b3984`/`88`/`8c`) - an anim-time set, which the static identity
transforms above make a no-op for the geometry. **Confidence 90** that the
world scale of each model is exactly `cur` times its authored geometry.

`cur` starts at `0`: `WeaponExplosions_Reset` (`0x00126dc0`) seeds it from
`0x00994070`, which is `.bss` and has no static writer (its only other
reference, from `0x00433090`, is a read).

### The basis: a billboard for the two discs, the track for the sphere

`WeaponExplosions_Start` (`0x00127cd0`), past the `FUN_000a97f0` call the
decompiler cuts off at (Ghidra marks it non-returning; the disassembly from
`0x00128028` on continues): per viewport it copies the track-fitted basis
into `+0xd0 + v * 0x40`, then **replaces its third row with the negated,
normalised per-viewport vector** it pulled out of that viewport's camera
matrix (`PTR_DAT_008aa2bc + v * 0x40`) at the top of the function, removes
that direction from the second row and renormalises it (Gram-Schmidt), and
rebuilds the first as their cross product (`0x001280a0`..`0x001281ec`). So
the ring and halo, which `Draw` places with the per-viewport basis, lie in
the plane facing that viewport's camera, "up" kept as close to the track's
up as that allows. The sphere uses the shared, unmodified track basis at
`+0x90`. Confidence **80** on the camera vector being the view direction
rather than the eye-to-blast direction: which column of the camera matrix
the first loop extracts was not traced element by element.

### What that composes to, on screen

`1` world unit is one metre (`oag_raceplay::spline`'s own note, from the
HUD's `speed * 3.6` km/h factor). At a 60 Hz `Draw` rate - **assumed, not
read**: `Draw` is called from `0x00127468`, which is slot 5 of the
explosion's vtable `0x00863ef8`, and what schedules slot 5 was not followed -
`cur = target * (1 - (1 - rate)^n)` gives:

| age | ring radius | sphere radius | halo radius |
| ---: | ---: | ---: | ---: |
| 0.1 s | 52 m | 25 m | 46 m |
| 0.5 s | 230 m | 29 m | 63 m |
| 1.3 s (hidden) | 479 m | 29 m | 63 m |

These are large, and they are what the disc authors: the sphere is a
29-metre bubble the chase camera can easily be inside, and both discs are
screen-facing additive layers (the ring's texture nearly black, so it adds
little) whose size mostly decides how far across the screen their texture
is spread. **The same disc authors the Missile's
explosion at a comparable size with no code involved** -
`HD_missile_explosion.vex`'s `Anim Transform` keys scale its three main mesh
nodes from 1 to 18 over its first second (radius 6.4 -> 116 m), and its
fourth, pre-scaled `0.0977`, to 44 - so a 100-metre-class detonation is the
title's own authoring convention, not an arithmetic slip in one reading.

**So the 2026-09-17 "oversized" picture is not a scale error**, and the
reading that `cur` might compose against a base scale is retired. What the
engine was drawing differently is below.

### What the engine drew differently: the back faces and the basis

`Material_ApplyRenderState` (`0x005d8f68`, see
[material-state.md](material-state.md)) writes `state >> 4 & 1` to RSX
method `0x183c`, which RPCS3's own `rpcs3/Emu/RSX/gcm_enums.h` names
`NV4097_SET_CULL_FACE_ENABLE` (and `0xa74`, the other register that page
left unidentified, `NV4097_SET_DEPTH_TEST_ENABLE`). The cull face is
`GL_BACK` outside the ship-shadow pass
([ship-sun-occlusion.md](ship-sun-occlusion.md)). All three explosion
materials are state `0x39`: blended, **culled**. Confidence **90** - a
decompiled register write, named from the emulator's own header.

And the geometry is built for culling, measured by `hd_weapon_extents` (each
triangle's `(b - a) x (c - a)` against its vertices' authored normals, all
agreeing, and against the direction from the model's origin):

| model | shells |
| --- | --- |
| `HD_plasma_sphere` | two meshes of 760 triangles, one wound outward and one inward |
| `HD_plasma_ring` | two discs of 256 triangles, one facing `+Z`, one `-Z` |
| `HD_plasma_halo` | **one** disc of 320 triangles, every normal `-Z` |

This engine drew every HD `.rcsmodel` draw unculled (`mesh::rcs` sets
`DrawCall::culled = false` throughout), so the sphere drew all four layers
along any line of sight instead of two, and from inside it both shells
instead of the inner one. `oag_raceplay::load::weapon_models::cull_as_authored`
now culls the three explosion models as authored.

**This is the authored state, not a demonstrated cure for the 2026-09-17
frame.** That solid-grey frame was not reproduced on this tree, culled or
not: a matched pair under continuous fire (a new bolt every charge, several
blasts overlapping - `rapid-fire/unculled/` against `rapid-fire/culled/`,
same ticks) differs only in detail, and both fill the frame with purple. That
is several 29-metre blasts on top of one another, which a player holding one
pickup does not see. The 09-17 frame was taken with the reflected basis below
and before this pass, and what it was is left there.

**The halo settles the discs' orientation.** A single-sided `-Z` disc under
a culling material can only ever be seen with `-Z` towards the viewer, so
the basis's `Z` must point away from the camera - which is what `Start`'s
`vsubfp` from zero reads as, if the camera vector it negates is the view
direction. That corroborates the confidence-80 reading above from the data
side. `oag_game`'s shared `billboard_matrix` points `Z` at the camera **and
is a reflection** (`right = forward x up`, `up = right x forward`, determinant
`-1`), which under culling would hide exactly the faces the original draws;
HD's discs now take `weapon_fx::plasma::facing_away`, a right-handed basis with
`X = Y x Z` like `Start`'s own cross at `0x001281b4`..`0x001281cc`.

**Checked by pixels, not by eye.** With the ring and sphere forced to scale 0
(a temporary edit, reverted), the halo alone changes 125,422 pixels at tick
190 and 93,471 at 215 against all three at 0 - and **exactly** the same
pixels, to the same summed difference, culled and unculled. So under this
basis every halo triangle the engine rasterises is a front face: the `-Z`
sign and the engine's counter-clockwise front face agree with the original's
data. Had either been wrong the culled halo would have vanished.

Screenshots of the result, several frames across one blast's life from the
chase camera: a single shot from the grid, detonating 45 m ahead, and a single
shot at speed that the craft flies through at about 0.17 s. Kept (not in the
tree) under `~/.cache/oag/drive/reports/hd-weapon-detonations/`
(`final-grid/`, `final-flythrough/`, `rapid-fire/`, `halo-check/`, a
`contact.png` in each). A purple, translucent dome round a white core that
grows and goes at 1.3 s; flying through it tints the upper frame for a few
frames and no more. To regenerate them, write two input scripts (the
`scripts/input_script.py` format):

```text
# grid.inputs - one shot from the grid
100 none
2 square
1000 none

# one-shot.inputs - one shot at speed
400 none
2 square
1000 none
```

and for each tick `T` of interest (`170 180 190 200 215 230 245 260` for the
first, `462 466 470 474 480 490 510 534` for the second):

```sh
./target/debug/oag-game data/images/hdfury-ps3-eu-dec.iso --race \
    --mode single_race --autopilot --give plasma \
    --input-script grid.inputs --ticks T --screenshot out/tT.png
```

Deterministic, so one run per frame. The continuous-fire pair used a script
of `1 square` / `1 none` repeated, at `330 360 ... 540`.

**Still not played, and each a visible difference from the original:**

1. `UV_offset`. `WeaponExplosions_Construct` (`0x00128ab0`) looks up the
   shader constant named `UV_offset` (string at `0x00783d00`, through the TOC
   slot `0x008aa304`) on each of the three models and binds it
   (`FUN_00677018`) to `_opd_FUN_002c11c8(model) = node + 0xc0` of the
   model's first node of class `PTR_PTR_008b3988`; `Draw` then sets anim time
   `age` on the tree (`_opd_FUN_002c1b30`, a walk calling slot `+0x40` on the
   three anim node classes). What `node + 0xc0` holds on that class was not
   read. None of the three materials carries an Edge curve of its own
   (`mesh::rcs::curve_track`'s sweep found `weapons/reticule_missile` alone
   among weapons), so the scroll, if it is one, is the node's.
2. The sphere's second sampler (`noise.gtf`), which `mesh::rcs` loads and
   does not draw ("role unread").
3. The sphere's basis: the original gives it the track fit `FUN_000a97f0`
   returns, this engine the camera-facing one. Round, so only its texture
   seam moves.

### How to falsify this

A live `Z0` breakpoint (interpreter only, see
[rpcs3-debugger.md](../../../reverse-engineering/rpcs3-debugger.md)) on
`Draw`'s three `bl 0x327500` sites - `0x0012722c`, `0x00127310`,
`0x001273f4` - reading `+0x50` (age), `+0x60`/`+0x6c`/`+0x78` (`cur`) and the
row lengths of the matrix at `r4`. The prediction is row length = `cur` =
`target * (1 - (1 - rate)^n)` with `n` the number of `Draw` calls since
`Start`; a live row length that differs from `cur`, or a `cur` that grows at
half this rate (a 30 Hz slot 5), would overturn the table above.

## 2026-09-25: `UV_offset`'s binding mechanism, and the sphere basis's found/not-found branch

Reading the two items this page's 2026-09-23 section left open for the
Plasma explosion's `UV_offset` and the sphere's track-fitted basis. Read on
the bridge (`program=EBOOT.elf`, read-only, `analysis_status` idle first),
decompile cross-checked against the raw disassembly at every point the
decompiler produced Altivec noise - the same caution this page's earlier
sections already took. **Not run this pass**: the live RPCS3 `Z0` check the
previous section proposed; both findings below stand on static reads alone.

### `UV_offset`: bound by pointer, not by value, to a generic Anim Transform node's own live output

`WeaponExplosions_Construct` (`0x00128ab0`) calls two small helpers to make
the binding, and both are now named from [names.tsv](names.tsv):

| Address | Name | Confidence | What it is |
| --- | --- | ---: | --- |
| `0x002c11c8` | `AnimNode_FindTransformValueField` | 80 | `(model)`: if the model's *own* node isn't already class `PTR_PTR_008b3988`, walks its children (`_opd_FUN_006b2108` matches by class) for the first one that is; returns **that node's address plus `0xc0`**, unconditionally - even the "not found" path returns `0 + 0xc0`, i.e. `0xc0`, which the caller never checks for validity |
| `0x002c1b30` | `AnimNode_UpdateTransformTree` | 82 | `(age, node)`: if `node`'s vtable is one of the three Anim Transform classes (`PTR_PTR_008b3984`/`88`/`8c`), calls **virtual slot `+0x40`** on it with no visible extra args beyond the implicit `this`/`age` pair already in registers; then recurses every child via a *different* walker, `_opd_FUN_002c1778` |
| `0x00677018` | `Material_BindInstanceParamPointer` | 85 | two-line thunk: sets up its own TOC then tail-calls the already-named `Material_SetInstanceParamPointer` - confirms the bind is **by pointer**, not a value copy |

`Construct`'s own body (decompiled and matched against `WeaponExplosions_cpp`
string context) does, per model, in order: resolve the model's `UV_offset`
constant slot via `FUN_00677008` (name-hash lookup, `~FUN_00676ff8(name)`
already established on this page for the psys tag), and if that lookup
succeeds, call `AnimNode_FindTransformValueField(model)` then
`Material_BindInstanceParamPointer(..., ~name_hash, field_ptr)` - i.e. the
shader constant named `UV_offset` is pointed **directly** at `node + 0xc0` of
the model's first Anim-Transform-class node, read fresh by the RSX every
draw, never copied into the material's own storage.

**Confirmed to be the same mechanism, not merely similar, by a second,
independent call site.** `MissileManager_Construct` (`0x00154cf0`) makes the
identical two calls **twice** against the **same** node
(`param_1[0x61]`, `HD_missile_explosion`'s own model): once with
`~FUN_00676ff8("UV_offset")`, once with `~FUN_00676ff8("Shockwave_scalar")` -
both binding to the *same* `node + 0xc0` pointer. Two shader parameters with
different names aliasing the identical four bytes only makes sense if that
field is a single generic "current value" the node's own Anim Transform
class produces each tick, read by whichever material asks for it under
whichever name its own `.cgfx` program uses - not a UV-specific field at all.
This raises confidence in the *general* reading (0-80 for what the field
literally is) beyond what either call site alone would support.

**What `node + 0xc0` holds and what law drives it was not resolved to
specific numbers this pass.** `AnimNode_UpdateTransformTree`'s virtual slot
`+0x40` resolves (checked via the class's own vtable at `0x008b3988` -> OPD
`0x00875268` -> `0x001047b8`) to a keyframe evaluator: a loop bounded at 19
iterations (`0x13`), reading a frame index that wraps at 112 (`0x70`) out of
the node's own `+0x310`/`+0x314` fields and calling a per-key blend
(`_opd_FUN_0010c958`) - the same shape this page's own 2026-09-23 section
already described for `HD_missile_explosion`'s 1x-to-18x keyed scale ramp,
generalised to whatever property a given node instance carries. **None of
that function's own field offsets (`+0x30`, `+0x40`, `+0x50`, `+0x70`,
`+0x80`..`+0x88`) is `0xc0`**, so it evaluates into a shared/global scratch
object (`PTR_DAT_008a9758`) rather than into the node directly by this read;
how the evaluated value reaches the node's own `+0xc0` field - and therefore
what its authored keys and units are for each of the ring/sphere/halo models
- needs the **data** side: the Anim Transform track's own keyframes in each
`.vex`, the same way `HD_missile_explosion`'s scale keys were read directly
off the file rather than off the code. `hd_weapon_extents`'s own measurement
(`identity at every sampled time`) was checking the models' *geometry*
transform nodes, not this Anim-Transform-class node, so it says nothing
about whether this field moves. **Confidence on "what the value is used for
by the shader" stays at the 80 above; confidence on "what its law is" is
below 50 and nothing is guessed here** - CLAUDE.md's line against
hand-transcribing a table applies exactly here: the next step is parsing the
node's own keys, not authoring a plausible scroll rate.

`Shockwave_scalar` (the thread's other open name) is now placed: it is
Missile's own second binding to the same mechanism, not a Plasma parameter
at all - none of the three Plasma explosion models' own name-hash lookups in
`WeaponExplosions_Construct` resolve a second name; only `UV_offset` does,
per model, once.

### The sphere's basis: a found/not-found branch on the same track query, not a separate function

`WeaponExplosions_Start` (`0x00127cd0`) seeds the shared basis at
`param_1 + 0x90 .. + 0xc0` (four 16-byte rows: `+0x90/+0xa0/+0xb0` from a
constant at `0x008aa29c`, which **is** a plain 4x4 identity matrix - read
directly at the address the TOC slot points to, `0x00769d70`:
`[1,0,0,0][0,1,0,0][0,0,1,0][0,0,0,1]`, confidence 95 - and `+0xc0`
overwritten with the detonation position from `param_1 + 0x40`) **before**
calling `FUN_000a97f0`, then branches on that
call's own boolean return (`r3`, masked to a byte, `bne` on nonzero at
`0x00128030`-`0x00128034`):

- **Not found (`r3 == 0`, the fallthrough at `0x00128038`)**: the function
  goes straight into the per-viewport loop this page's 2026-09-23 section
  already described (`+0xd0 + v * 0x40`, camera vector negated and
  Gram-Schmidt'd against the seeded rows) - `+0x90/+0xa0/+0xb0` are never
  touched again and keep the seeded constant.
- **Found (`r3 != 0`, the branch to `0x001282b8`)**: before joining the
  *same* per-viewport loop (it falls into it via an unconditional `b
  0x00128038` at the end, `0x001283fc`), the code does **one extra
  Gram-Schmidt-shaped construction** - normalise, cross, cross again, the
  identical instruction pattern the per-viewport loop itself uses - seeded
  from a 16-byte vector at the caller's own stack (`r1 + 0x140`, negated
  from zero first) rather than from a camera matrix, and writes the result
  into `param_1 + 0xa0` and `+0xb0` only (`+0x90` is read, not rewritten).

That difference is exactly what "the sphere takes the track fit, the ring
and halo take the camera-facing override" (this page's 2026-09-23 section)
predicts: the *shared* rows are camera-independent only when the track query
found a point, and get an extra orthogonalisation pass keyed off whatever
`r1 + 0x140` is when it did.

**What feeds `r1 + 0x140` was not pinned down, and the confidence on this
whole branch reading is 60, below this project's rename threshold - nothing
above gets a new name for `FUN_000a97f0` itself.** The call site passes
`r3 = *(RaceManager + 0xbc)` (a pointer, read from the singleton, not a
per-call position) and `r4 = r1 + 0x120`, with `r8 = 0` (`in_r8` in the
decompile, meaning `FUN_000a97f0`'s own "seed/write-back through r8" path is
dead code at this call site - it always starts from zero and never copies
its find back out through that argument). Both `_opd_FUN_000a8b20` and
`_opd_FUN_000a8198`, which it calls in sequence, disassemble as a
node-indexed tree walk (child pointers at `+8`/`+0xc` of 0x20/0x18-byte
records, squared-distance comparisons via `vmaddfp`/`vrsqrtefp` against a
vector in a hidden vector-register argument) consistent with a nearest-point
search over some spatial structure hung off `RaceManager + 0xbc` - plausibly
the track collision mesh the way `Plasma_Update`'s own `Collide` calls read
it, but that identification is a hypothesis, not a read: nothing here
confirms `RaceManager + 0xbc` is the track rather than, say, a per-race
weapon-explosion pool with its own spatial index. **Where `r1 + 0x140` gets
its sixteen bytes from was not traced further** - it sits outside the 16-byte
buffer at `r1 + 0x120` that is the only address actually passed into
`FUN_000a97f0`'s own frame, so the two are not obviously the same value, and
resolving that needs either a slower instruction-by-instruction trace of
`FUN_000a97f0`'s own prologue (its `param_2`/`in_r8` handling suggests the
buffer might be threaded through a call this pass didn't follow into
`_opd_FUN_000a8198`) or the live `Z0` check the 2026-09-23 section already
proposed, on this call site instead. **Left exactly as it was**: this
engine's sphere keeps the camera-facing basis, chosen not measured, and nothing
above changes that gate.

## 2026-09-25: the sphere's `noise.gtf` is read, and it rides `UV_offset`

`plasmasphere_glow.rcsmaterial` (`HD_plasma_sphere`'s own), the lit race
pass's variant `@0x2690` (`scripts/ps3-microcode.py fp-file`), declares three
samplers: `Texture1` (`0x3bdc0403`, `plasma_1024x1024.gtf`) on unit 1,
`0x4bb6f08c` (`noise.gtf`) on **unit 2**, and `paraboloidReflectionTex`
(`0x9edd3243`, engine-bound, no `.gtf` in the model) on unit 0. Its seven
parameters are the sun's direction and colour, `fogColour`,
`globalAlphaScaler`, `constantAmbientColour`, `0x7480de6d` (a `float4`, no
preimage, not authored by the model) and **`UV_offset`** - `0x8f2fe704` is
`~crc32("UV_offset")`, and the model authors `0.52704` for it, which the
engine then overwrites by pointer (the 2026-09-25 section above).

The noise tap, instruction by instruction:

```text
@0x0e  MOV R1.z, TC0.w                      u
@0x11  MOV R0.z, TC1.w                      v
@0x16  MOV R2.x, {UV_offset}
@0x30  MUL R1.w, R0.z, 15                   15 v
@0x34  MAD R1.zw, R2.x, 10, R1              (u + 10 UV_offset, 15 v + 10 UV_offset)
@0x36  TEX H3.xyz, R1.zwzz unit2            noise.rgb
@0x5d  MUL R3.w, R1.x, R3                   a sun term: pow(N.H-like, 32) * saturate(N.L)
@0x5f  MUL H6.xyz, R3.w, {sunColour}
@0x65  MUL H3.xyz, H3, H6
@0x66  MUL H2.xyz, H3, 20                   20 * noise * sun * spec
@0x6c  MAD H1.xyz, H1, (1.93, 1.2, 8), H2   added into the colour, then the fog lerp
```

So the noise is sampled at a coordinate that **is** `UV_offset` scrolled
across a 1 x 15 tiling, and it modulates a specular sun highlight twenty-fold
before that is added to the sphere's colour; the same `UV_offset` also shifts
the unit-1 plasma texture's first tap (`@0x1a`, `v + 0.01 UV_offset`) and
scales the alpha (`@0x68`). Confidence 85 for the listing.

**Left unwired, on purpose.** Even with `UV_offset` fed from the node's own
Anim Transform track at `age`, the program still needs the sun's direction
and colour, the constant ambient, `0x7480de6d` (which nothing in the model
authors and whose engine source is unread) and a paraboloid reflection probe
this renderer does not have - it is a lit, reflective program, not an unlit
one, so the path `docs/rendering/hd-unlit-programs.md` added does not cover it
and drawing the noise alone would be an invention of its combine.

## 2026-10-05: `UV_offset` is the blast's age, not a keyed track, and it is played on the ring and halo

**`hd-weapons`.** The 2026-09-25 section above left `UV_offset`'s law "a data
read: parse the Anim Transform track at that node". Parsed, and it is not one.
Corrects that section's "keyframe evaluator" reading, which followed the wrong
vtable (the correction [gantry-clock.md](gantry-clock.md) already recorded).

**The data side, negative.** `crates/render/examples/hd_weapon_anim_keys.rs`
dumps every `0x3c0` node of the trio (`keys.txt` has
the run). Each of `HD_plasma_ring`, `_sphere` and `_halo` authors exactly one
`Anim Transform` node, `Root`, with a single scale key `(256, 256, 256)` (1.0)
and a single translation key at frame 36000 with a `1.8e-43` quantum, no
rotation. Nothing in those keys moves, so no scroll can come from them.
(`HD_missile_explosion`'s `sphere`/`bloom`/`rays`/`shockwave` nodes do carry
scale keys: 25 keys 1 -> 18 over 60 frames, the shockwave 25 -> 11264 /256.)

**The code side, which settles it.** `AnimNode_GetTime` (`0x002c0d78`) returns
`*(float *)(node + 0xc0)` of the first node whose type is `*0x008b3988`, and
`AnimNode_FindTransformValueField` (`0x002c11c8`) returns the address of that
same field - [gantry-clock.md](gantry-clock.md) reads the class as
`MeshImporter`, whose slot `+0x40` is `MeshImporter_SetTime` (`stfs f1,
0xc0(r3)`), and `AnimNode_UpdateTransformTree` (`0x002c1b30`) calls that slot
on the tree. `WeaponExplosions_Draw` calls it with the blast's `age`. So the
`UV_offset` every one of the three materials is bound to **is the blast's age
in seconds**, set each draw, unbounded (no `fmod`). `Shockwave_scalar` on the
Missile's own explosion is the same field, i.e. that object's age too.
Confidence 80: every link is read, no live watchpoint, and the age passed by
`Draw` is read off the decompile rather than a breakpoint.

**Which programs read it, and how.** `hd_plasmaring_glow` (race block
`@0x1900`) and `hd_plasmahalo_glow` (`@0x1960`) declare `UV_offset`; the
sphere's `plasmasphere_glow` does too, but through the lit program above.
`scripts/ps3-microcode.py fp-file`, `t = UV_offset`, `(u, v) = TC3.xy`:

```text
ring   n  = tex(u, v + 0.01 t).a
       uv = (u, v) + 0.15 n + 0.1 t            (both axes, each term)
       rgb = tex(uv).rgb * TC0 ;  alpha = TC3.z * (r + g + b)  (then fog, globalAlphaScaler)
halo   n  = tex(u, v + 0.4 t).a
       uv = (2u + 0.1 t, v + 0.04 t + 0.1 n + 0.1 t)
       rgb = tex(uv).rgb * TC0 ;  alpha = (r + g + b) * globalAlphaScaler.y / 3 + .x
```

(The halo's `ADD R0.xy, R1, R0.zwzz` adds `R0.z = u` to `u`, so its first
coordinate doubles; read from the listing, not a typo.)

**Played.** Two slot bits (`slots::CLOCK_SCROLL_RING`, `_HALO`, matched by
`mesh::rcs::rim_glow`'s fingerprint) and a per-drawable `model_clock` in the
mesh uniform (a pad, as `sun_occlusion_layer` was) that `mesh.wgsl` reads in
place of the scene's `time` where those bits are set; the blast writes its age
into it. **Only where the colour tap samples** moves; the programs' own colour
and alpha combine is not reproduced, the engine's path stands in for it.

**The sphere stays unwired, and says so.** Its `noise.gtf` tap only reaches
the colour through the sun's specular term (`20 * noise * sun * spec`), and the
sun direction and colour, the ambient, `0x7480de6d` and the reflection probe
are all unwired. Its `UV_offset` therefore has nothing to move: the sphere
draws exactly as before, a lit plain-textured ball without the noise highlight.
(Its plasma tap's `v + 0.01 UV_offset` and alpha scale are not played alone:
the alpha operand is unread.)

**What a player sees.** The dome is the ring and halo; their texture now
flows. `--give plasma` grid shot, ticks 185/200/215/230 (HD, chase camera):
the streak pattern in the purple dome shifts frame to frame instead of sitting
fixed on the shell (537,340 pixels differ at tick 185, 41,672 at 200, 152,234
at 215, 58,312 at 230; 0 at 175, before the blast). Subtle by construction:
0.1 per second over a 1.3 s window is 0.13 of the texture. Pulse's frame of
the same shot is pixel-identical before and after (ticks 200 and 230).

## 2026-11-03: the 2026-10-05 reading rechecked, and the Omega/2048 cross-check

A lane briefed to play `UV_offset` from keys parsed out of the explosion `.vex`
found the work already done: the trio's `Anim Transform` track has a single
scale key and a single translation key (static), and `UV_offset` is the
blast's age, played on the ring and halo (`slots::CLOCK_SCROLL_RING`/`_HALO`,
`model_clock`). No reader or test was added; there is no curve to decode.

Cross-check: Omega loads the same trio (`oag_omega::weapons::WEAPON_MODELS`,
`docs/formats/omega-status.md` "Weapon bodies") through `mesh::rcs::psp2`, so
the same age-driven slots apply to it as **checked, applies, not measured on
PS4** (the PS4 program's `UV_offset` use was not read; the draw is HD's
inherited). 2048 ships `Data/Weapons2048` bodies under a different root and
mode, unwired: **checked, applies, not wired**.

## 2026-11-15: the wind-up, the release, the muzzle, the ball's frame and the blast's programs, paired

Lanes `hd-plasma` and `hd-plasma-2`. Every phase of one shot (charge, release, flight, blast) was
filmed on RPCS3 and on this engine with the same ship, track and pose, and the differences are fixed
where the law is read, listed below where it is not.

**The instrument.** RPCS3 on the EU Fury disc, Racebox Single Race, Talon's Junction, Venom, Feisar,
the craft at rest on its grid slot, pickup state 7 fired. A scratch poller found the live bolt through
the `PlasmaManager` instance (vtable `0x00864698`, list `+0x84`, count `+0xc4`) and read it out of
`/proc/<pid>/mem` at every game tick, pausing the emulator on a charge, age or explosion-age condition
for a frame. Three shots: one down the grid (frames at charge 0.15, 0.5, 0.9 s and flight 0.03, 0.12,
0.3, 0.6 s), one with the craft yawed ten degrees so the bolt meets the left wall at age 0.95 s 132
units out (frames at blast age 0.03, 0.17, 0.4, 0.82, 1.2, 1.5 s), and a first straight shot through
the whole life. Ours: `oag-game --screenshot` with `--pose-hold-ticks` (a resting craft held on its
pose every tick, as the original's rests) through `scripts/hd-weapon-pair.py`.

### Measured live

Confidence 85 to 95 each, two or three shots.

- **The charge is 1.0 s of game time, 60 ticks**, as `Plasma_Init` reads.
- **Launch speed** is the craft's speed x 3.6 + `launchSpeed` (200), and the bolt flies the ramp
  `(1 - age) * launch + age * class` (850 on Venom) **from its first tick, with no lower hold**: the
  first four flying ticks of the straight shot read 212.9, 211.2, 221.6 and 229.5 km/h (each step's
  length over its own `dt`, which runs 0.016 to 0.0173 s), where Pulse's bolt leaves at 0.75 x its
  release speed until its first floor ride. HD's caller orthonormalises the node matrix before
  `Plasma_Launch` (`0x0011f810`) reads its forward, so nothing carries the display scale into the
  speed. The steps lag the ramp at their own age by about a tick, as this engine's do.
- **The floor follower** `v' = normalize(v - (v.n')n') * speed` holds exactly per tick (error 0 over
  133 ticks).
- **The flown distance** from the charge point at age 0.0997, 0.2945, 0.5994 and 0.9924 s: 6.38, 23.84,
  64.91, 142.61. The yawed shot's bolt meets the wall at `(1.4376, -50.3203, -207.0496)`, age 0.95 s.
- **A wall hit starts the explosion** (flags `9` to `5`), which lives 3.5 s. Its three scale ramps step
  `cur += (target - cur) * rate` once per draw (ring 1.0, sphere 2.13, halo 1.4 after one draw); the
  ring stops at 1.7 s. This settles the "How to falsify this" check of the 2026-09-23 section and the
  hedge on `0x00126d80`.
- **The bolt object.** Matrix `+0x70..+0xa0`; effect frame `+0xb0` (rows: side, minus forward, up; unit
  length; constant from the press to the end); velocity `+0xf0`, previous position `+0x100`, ridden
  normal `+0x110`; visual matrix `+0x150`; charge glow `+0x190`, easing to 0.8 at rate 0.05.
- **The charge point** is 4.62 ahead of the body and 0.27 under it on Feisar: the hull's `Ship Muzzle`
  node through the 0.75 hull scale (next section). Original charge points, straight and yawed:
  `(-127.6546, -49.8659, -175.5523)`, `(-127.7169, -49.8071, -176.3296)`.

Wired as `Weapons::plasma_release_at_display_scale` (`false` on HD, measured; `true` on Pulse,
measured, and Pure, inherited) and `oag_weapons::projectile::PlasmaRelease`; HD's probe window skips the
probe, not the ramp. `crates/raceplay/tests/hd_plasma_flight_ground_truth.rs` asserts the charge point,
the sixty charging ticks, the four first-tick speeds (red at 150 km/h with Pulse's hold), the flown
distances within 2.5 and the wall point within 15.

### The muzzle

HD's hull files author no `Ship Muzzle`; the team's `Locators.vex` beside the hull does: node
`ship_muzzle`, class `0x3e2`, `(0, -0.316, 6.215)` on Feisar. `ShipMuzzle_AttachToShip`
(`0x002dae70`, 80, [cannon.md](cannon.md)) stores it at `ship+0x5f34`. Through the craft's 0.75 rows
that is the measured charge point above. `crates/raceplay/src/load/muzzle.rs` reads the locator file
when the hull authors none, so HD no longer falls back to Pulse's 2.23 hold point.

### The effects and their triggers

Read statically (the executable disassembled at the call sites, TOC-resolved strings), confidence 85
to 88:

| effect | spawned by | call | on |
| --- | --- | --- | --- |
| `WO_PLASMA_HEAD` (`'PLHE'`) | `Plasma_Init` `0x00120fe8` | `0x001211b8` | the bolt's `+0xb0` frame |
| `WO_PLASMA_CHARGING` (`'PLCG'`) | `Plasma_Init` | `0x00121264` | the same frame |
| `WO_PLASMA_LAUNCH` | `Plasma_Launch` `0x0011f810` | `0x0011fc08` | the craft's `Ship Muzzle` node matrix, when `craft+0x5f42 == 0` |
| `WO_PLASMA_LIGHTNING_EXPAND` / `_COLLAPSE` | `Plasma_Detonate` | (2026-09-17 section) | the blast |

`Plasma_Init` also raises two shockwave rings (`0x993e50 + 4`, `+ 0x74`); `Plasma_Launch` adds a
light candidate at `0x0011fae8` (`SpuLight_AddCandidate`, radius 24, weight 1, colour `(2.2, 1.6,
2.2)`, position the bolt's own, confidence 80), submitted once: wired as a light that lasts the
release tick (`plasma_launch_record`). **`WO_PLASMA_FLASH` is named nowhere in the executable** (five effect names, the five above):
the disc's `wo_plasma_flash.pob` is unplayed on HD, so `oag_hd::effects` answers no `PlasmaBlast`.

Wired: `Trigger::PlasmaCharging` and `Trigger::PlasmaLaunch` (`oag_hd::effects`,
`crates/raceplay/src/plasma_launch.rs`): the wind-up plays beside the head on the bolt, the release
rides the firing craft's muzzle node while it emits. Their class-6 particles draw as HD's view-space bar
(`FAR_BARS`); the head's, the wind-up's and the release's sprite templates play (`TEMPLATES`), the
blast's `START_FLASH` does not ("The blast's white flash", 2026-12-23).

### The bolt's two frames

The bolt carries two frames, both constant for its whole life. The **effect frame** `+0xb0` has unit
rows, its `+Y` the firing craft's backward axis: the head and the wind-up emit about it, where Pulse's
head keeps world up. The **visual matrix** `+0x150` that draws `HD_plasma_ball` has model `X` down the
carried up, `Y` across and `Z` along the firing direction, rows 0.5625, 0.5625 and 0.4219 long
(`0.75^2`, `0.75^2`, `0.75^3`), charging and flying alike: the short axis is along the heading. The
release effect rides the muzzle node's own matrix instead (`+Y` the craft's up, rows `0.75^2`).

### The blast's three programs

Read off the cooked programs (`ps3-microcode`), `t` the blast's age (`UV_offset`, the 2026-10-05
section):

- **Ring**, `hd_plasmaring_glow` `@0x1900`, and **halo**, `hd_plasmahalo_glow` `@0x1960`: unlit; the
  tap times the vertex colour, alpha the tap's channel sum. The ring's colour tap reads raw (unit 0
  nibble 0), the halo's decoded (`docs/rendering/hd-unlit-programs.md`).
- **Sphere**, `plasmasphere_glow` `@0x2690`, three samplers: alpha `2 rim^(2t) sum(c) (1 - 0.585 t)`;
  colour `f c light (1.93, 1.2, 8) + 20 noise spec sun + probe * iblScalePower`, the noise at
  `(5u + 10t, 15v + 10t)`.
- The ring's and the sphere's first tap is `(u, 4 (v + 0.01 t))`: an `x4` output scale on the texture
  coordinate. The Bomb's and Missile's shockwave code reads the same field without it (out of this
  lane; recorded here).

The full arithmetic is beside the code (`crates/mesh-render/shaders/shade.wesl`, "The Plasma blast's three
programs"). Carried as `slots::CLOCK_SCROLL_RING`, `_HALO` and `PLASMA_SPHERE`.
`crates/game/tests/hd_weapon_scene_ground_truth.rs` holds the routing.

### The pairs

A box mean absolute RGB difference around the bolt (floor about 12 on the straight shot, 7 to 19 on
the yawed one), the pose held on both sides, before and after this work:

| frame | before | after |
| --- | ---: | ---: |
| charge 0.15 s | 22.23 | 22.36 |
| charge 0.5 s | 27.16 | 24.18 |
| charge 0.9 s | 19.94 | 17.13 |
| launch 0.03 s | 17.49 | 12.87 |
| launch 0.12 s | 25.45 | 29.34 (worse: the burst too wide and violet) |
| flight 0.3 s | 12.34 | 11.53 |
| flight 0.6 s | 11.92 | 11.59 |
| blast 0.03 s | 6.91 | 8.11 |
| blast 0.17 s | 29.49 | 25.99 |
| blast 0.40 s | 29.23 | 26.06 |
| blast 0.82 s | 30.38 | 33.11 (worse: the original keeps a bright haze) |
| blast 1.2 s | 29.99 | 31.11 |
| blast 1.5 s | 18.90 | 18.60 |

**These pairs do not say what colour the bolt is at the nose.** The disc test once cited this section for a
violet core there; no frame here was described so. The earliest is at 0.15 s of the charge, and its picture
was not kept. In the later 12-frame set the original's nose is violet streaks with white behind at 0.05 s, and
a white core at 0.35, 0.62 and 0.75 s ("The charge's white core is the head").

The blast's lightning effects fill the blast (`EXTENTS`) instead of bunching at its centre; with the
bar the launch's and the blast's white blobs read as lightning.

### Lineage

- **Omega: checked, applies, not wired.** Its `Plasma_Init` (`0x0135cad0`) spawns `'PLHE'` and
  `'PLCG'` and its `Plasma_Launch` (`0x0135d5d0`) spawns `'PLLH'` at the weapon node
  ([ps4-omega-eu/plasma.md](../ps4-omega-eu/plasma.md)); `oag_omega`'s effect table answers neither trigger yet. Its release
  takes `node_matrix.forward` as HD's does; whether its walker orthonormalises the node is unread, so
  `plasma_release_at_display_scale` is **inherited from HD**. The three blast programs are recooked
  GCN, not read (the models are HD's, 2026-11-03 section).
- **2048: checked, applies, not wired.** Its `Plasma_Init` (`0x811fcb40`) spawns `'PLHE'`/`'PLCG'`
  with HD's `1.0` charge ([projectile-launch-normal.md](projectile-launch-normal.md), "2048"); its launch is unread, the release law
  **inherited from HD** through Omega. Its blast bodies are unwired (2026-11-03 section).
- **The `+0x87c` template sprite field** holds on HD 38/38, 2048 36/36 and Omega 55/55 template
  records (`docs/formats/pob.md`): checked, applies; read on all three.

### Open

In the order a player notices them; each with what is known of its cause.

1. ~~**The flying bolt.**~~ Closed 2026-12-23: a white core in a violet halo with no trail, "The head plays at
   its own size and rides the bolt".
2. **The charge glow at 0.9 s.** The original's is a large white-blue glow (`WO_PLASMA_CHARGING`'s
   `GLOW` template near its peak); ours is faint. Unread: the template's scale curve as played.
3. **The release.** Ours' lightning burst is wider and more violet. ~~The `FLASH` and `START_FLASH`
   templates are muted because they white the frame out~~ Closed 2026-12-23: the original draws both.
   `FLASH` is the white road and plays ("The white road at the release"); `START_FLASH` waits on the
   blast's tick ("The blast's white flash").
4. **The blast after 0.5 s.** The original keeps a bright haze and a lit scene to 1.2 s (halo, and the
   two shockwave rings at `*0x008aa260 + 0x30` and `+ 0xa0`, unwired); ours fades to wisps.
5. **The sphere's colour** is paler: `iblScalePower` and the probe are the scenery glass's measured
   value, not read on the sphere's draw. Two RSX dump attempts never caught the draw
   (`scripts/rpcs3-hd-whiteout.py --fire-state 7 --behind --delay 1.25 --want-mats DIR
   --want-name plasmasphere_glow`).
6. ~~**The flight past one second.**~~ Closed 2026-11-25 by the parallel turn ("On Moa Therma's
   bank"): the straight bolt now ends at age 2.20 s against the original's 2.24 (the steer gave
   2.58), and the yawed shot meets the wall 0.5 from the original's point at 0.95 s (the steer: 11
   short).
7. **The Plasma's rings and light**: the wind-up's two shockwave rings, the release light and
   the bolt's steady light ("A third light rides the bolt") and the blast's two rings
   are wired; the Bomb's two are not.

## 2026-11-25: On Moa Therma's bank

Lane `floor-followers`. Play showed our HD Plasma fall off the Moa Therma (horizontal)
looping, into the water. The "loop" is HD Moa Therma's (`/data/environments/03_track`) long
banked helix. In spline samples 533 to 1565 the track's up is below `y = 0.5`, and it reaches
`y = 0.031` (88 degrees) at sample 928. No sample is inverted.

### The shot

The craft is posed on the racing line of sample 493, 3 units up:
`(-173.336, 22.446, -321.501)`, forward `(0.91059, 0.05145, 0.41009)`, up
`(0.24577, 0.73033, -0.63736)`, 140 units/s. It is re-placed every frame until the shot flies,
then fired with player input. Ours and the original use the same pose.

The original: RPCS3 on the EU disc, a cold boot walked into Racebox Single Race (weapons On,
Venom, Moa Therma, Feisar). The pose is written into the rigid body each frame
(`scripts/rpcs3_place.py`'s `write_pose`), the pickup state is written into the craft's slot,
and triangle fires. The game is stepped one frame at a time off the lap clock (1/30 s frames on
this host). Every projectile object is read each frame.

### The objects, read live

| Weapon (state) | Objects | Position | Velocity | Previous |
| --- | --- | --- | --- | --- |
| Plasma (7) | the manager's 16 slots at `+0x84` (manager vtable `0x00864698`) | `+0xa0` | `+0xf0` | `+0x100` |
| Rocket (0) | 48 objects, vtable `0x00863e38` (TOC `0x008ad4d8 - 0xcef*4`, `Rocket_Construct`) | `+0xd0` | `+0xe0` | `+0xf0` |
| Missile (1) | 16 objects at the `MissileManager`'s `+0x84` (vtable `0x00863d18`; manager vtable `0x00864530`) | `+0xa0` | `+0xb0` | `+0xc0` |

Also on the Plasma: `+0x4c` holds the release km/h (691.84 on a craft written at 140 units/s
plus `launchSpeed`), and `+0x110` holds the carried normal.

### What each one does

- **Plasma: rides the whole bank.** It leaves at age 0 from `(-165.3, 23.2, -318.1)` with the
  carried normal `(0.25, 0.71, -0.66)`; ours charges at the same normal. It then rides 3.92 to
  4.06 above the floor on every frame: our collision finds the floor 3.9997 to 4.0113 under it
  along the spline's up. It drifts right across the bank, from lateral -1.1 to +29.2. It ends at
  age 1.86 s at `(227.3, 87.8, -315.7)`, sample 774, at the right edge. **Its velocity is
  perpendicular to the carried normal on every frame after the first** (`v . n` reads `0.00`
  at 194 to 236 units/s), and each frame's step lies along the stored velocity (cosine 0.9983
  to 1.0000). Its heading turns only as the floor turns. Confidence **92** (with the Talon's Junction capture below) for "HD's Plasma
  floor arm turns the velocity parallel to the floor": two runtime captures (46 frames here, 133
  ticks on Talon's Junction), one binary.
- **Rocket: rides it too.** All three ride 3.00 above the floor in our collision, with the
  velocity perpendicular to the floor normal (`v . n / |v|` = 0.000 on every frame). They hold
  222.2 units/s from the first frame, which is Venom's class speed with no 0.75 launch hold.
  The straight one ends near sample 766, at lateral 34.6 on the right edge; the right-hand one
  reaches `(257.7, 72.9, -336.6)`. All three pass sample 668. Confidence **88** for the same
  law on the Rocket.
- **Missile: rides it, then bounces between the walls past sample 790,** as ours does. Ours
  already used the parallel turn for it.
- **Shuriken: not checkable in this race.** No object has the vtable at TOC
  `0x008ad4d8 - 0x833*4` (`0x00864bf8`, read off `Shuriken.cpp`'s constructor `0x00158d18`),
  and pickup states 3, 6 and 10 create none.

### Ours before the change

Ours steered the Plasma and the Rocket at the ride point on every title,
`velocity = normalize(ride point - start) * speed`, which is Pulse's law. On the bank that
turned the heading downhill. The first ride lifted the bolt from 2.4 to 4.0 in one 1/60 s tick,
a 26 degree kick toward the normal, and the bolt then slid left across the bank:

- From the pose above, it was at lateral -14.9 by sample 543. It crossed the left edge
  (lateral -43.8 against a 25 half-width) at sample 587, where there is no wall, and fell for
  300 ticks to `y = -600`: the fall into the water that was reported.
- The rockets hit the bank's lower wall by sample 558.
- Fired along the craft's own flight on the autopilot, 92 of 97 bolts ended on the bank's
  lower wall.

The floor arms of the travel sweep made no difference: steer and parallel arms gave the same
path to the tick.

### The law, wired

Under `FloorArms::ParallelToFloor` (HD measured; 2048 and Omega inherit it), the probe's floor
arm turns the Rocket's and the Plasma's velocity parallel to the floor, as it already did the
Missile's. Pulse keeps its steer.

The Plasma's speed ramp is then read at `age + dt`. The bolt moves this tick on the velocity the
last tick wrote, and HD's `Plasma_Update` adds `dt` to the age before reading the speed (the
pseudocode above). Read at `age`, the bolt flew 139.70 units by age 0.992 s on Talon's
Junction against the original's 142.61. Read at `age + dt`, it flies 6.44, 23.90, 64.97 and
142.69 at the four recorded ages, against 6.38, 23.84, 64.91 and 142.61
(`crates/raceplay/tests/hd_plasma_flight_ground_truth.rs`).

From the bank pose, ours now ends the bolt at `(230.8, 88.3, -317.6)`, lateral 29.3, 113 ticks
after release (original: `(227.3, 87.8, -315.7)`, lateral 29.2, age 1.86 s). Every rocket now
passes sample 668. Pinned by `crates/raceplay/tests/hd_bank_floor_ground_truth.rs`.

### Static read, and what is open

- **`Rocket_Update` and `Plasma_Update`'s arms are read** from the disassembly
  ([projectile-floor-arms.md](projectile-floor-arms.md)): `dir` in the pseudocode above is the
  forward row after its component along the carried normal is removed, the parallel turn the
  captures measured.
- **A second capture agrees.** The Talon's Junction shots above already read the floor follower as
  `v' = normalize(v - (v.n')n') * speed`, exact over 133 ticks ("Measured live"); this engine had
  not wired it. With it, the straight shot ends at age 2.20 s (original 2.24) and the yawed shot
  0.5 from the original's wall point (`hd_plasma_flight_ground_truth.rs`). With both captures the
  Plasma law is confidence **92**.
- **Not measured:** the sweep arm; the 2048 and Omega flights (no memory readout on Omega;
  2048 not run). The first probe is measured since: it rides from the release, with no window
  ([own-craft-box.md](own-craft-box.md), "Measured live").

**Lineage.** 2048 and Omega: **checked, applies, wired by inheritance**. Both titles set
`floor_arms_steer_to_ride_point` to `false`, inherited from HD. Omega's `Plasma_Update` is the
same `Plasma.cpp` family (see [`ps4-omega-eu/plasma.md`](../ps4-omega-eu/plasma.md)), but its
flight was not measured live.

Reproduce ours with `crates/raceplay/tests/loop_floor_trace.rs`
(`OAG_LOOP_TRACE=hd:/data/environments/03_track/track.vex:plasma`), and the original with
`scripts/rpcs3-hd-bank-shot.py` (its docstring has the three commands) on a race walked with
`OAG_WEAPONS_ON=1 scripts/emu-hd-race-walk.sh <lane> 2` with the GDB stub kept on (circuit index 2 is
Moa Therma). Two traps on the way:

- The two Moa Therma Time Trial save states do not load on RPCS3 build 20574 ("savestate not
  compatible"), so the run starts from a cold boot.
- A GDB port whose stub (`port + 1000`) is reset by another client 0.85 s after it opens kills the
  serve. Pick another port.

## The Rocket's launch scale

HD's Rocket leaves at its class speed, with no 0.75 hold. Pulse's and Pure's `Rocket_Init` take
the craft's display matrix with `0.75` in it
([rocket-visuals.md](../psp-pulse-usa/rocket-visuals.md),
[floor-follow.md](../psp-pure-usa/floor-follow.md)); HD's does not. Confidence **90**: the code
below and the live records agree.

**Static** (`EBOOT.elf`, disassembled with `llvm-objdump --mattr=+altivec`; neither function
decompiles cleanly):

- The local fire path starting at `0x0014b188` copies the launch matrix it is handed, normalizes
  row 0, takes row 0's component out of row 1 and normalizes it, and rebuilds row 2 as their cross
  product (`vperm` pair at `0x0014b360`..`0x0014b364`). Its `vsel` takes only the `w` lane from the
  old row 2 (the mask at `0x00769cd0`). The position row is copied. It then calls `Rocket_Init`
  (`bl` at `0x0014b374`).
- `Rocket_Init` (`0x00124d90`) writes the velocity `+0xe0 = row2 * speed * k`, `speed` the class
  speed and `k` the float at `0x008aa184`, `1 / 3.6`.

So the velocity is a unit vector times the class speed from the spawn.

**Live** (the capture of "On Moa Therma's bank"): all three rockets read `|v|` = 222.16 on their
first record, and the first recorded step (`previous` to position, one 0.0333 s update) is 7.46,
7.43 and 7.04 units. A rocket held at 0.75 would step 5.6, if it moved at the velocity it was born
with (`Rocket_Update` is unread).

**Wired** as `Weapons::rocket_launch_at_display_scale` (HD measured `false`, Pulse and Pure
measured `true`). Ours moved each rocket 2.78 units on its first 1/60 s tick and now moves it
3.70 (`crates/raceplay/tests/hd_bank_floor_ground_truth.rs`). A rocket that finds no floor to
ride also keeps the class speed, where it flew at 0.75 until it met one.

**The whole flights cannot rank the two.** Ours against the original's recorded positions on the
bank, mean distance from each original rocket's points to our path, in capture slot order:

| Ours | Rocket 0 | Rocket 1 | Rocket 2 |
| --- | --- | --- | --- |
| with the hold | 1.67 | 0.45 | 3.41 |
| at the class speed | 3.71 | 1.29 | 4.04 |
| at the class speed, launch point shifted -2 to +6 units along the heading (eight runs) | 1.69 to 4.12 | 0.49 to 1.47 | 2.96 to 4.40 |

The fix reads further at the unshifted pose, inside the spread a shift of the launch point gives.
The original's launch point is not known to better than that: the capture writes the pose at
`(-173.34, 22.45, -321.50)`, runs one frame and then reads, and the craft reads back at
`(-168.84, 23.40, -320.25)`, one 1/30 s frame at 140 units/s (4.7 units) further on, so the shot
left from somewhere in that frame of travel.

The three first records also do not step back to one point: `(-164.39, 23.72, -318.20)`,
`(-169.95, 21.78, -321.34)` and `(-170.95, 23.78, -319.44)`. The first sits about 6.5 units further
along the heading than the other two. Whether HD launches that rocket from another point or had
updated it once more before the first record is **unread**; ours launches all three from the
craft's position (measured on Pulse only).

**Lineage.** 2048 and Omega: inherited from HD, set `false`. Neither title's fire path was read,
and neither was run (no memory readout on Omega; 2048 not run).

**2048's Bridge race.** With the inherited value, `vita_2048_original_ai_ground_truth`'s Bridge
event (`2048 - Event 2-1`, the field firing, the player parked) missed its 300 s limit
unperturbed. Over the nine `perturb::BOUND_OFFSETS` times the five `perturb::GATE` scales it
misses in 5 of 45 runs at the class speed and 2 of 45 with 2048 flipped back to the hold, every
miss a field still on lap 3 at 300 s, and a finished race ends at 270 to 280 s. The two rates are
too close to tell apart on 45 runs. The test is judged as Tower's is: two of the five `GATE`
scales must finish.


## 2026-12-23: the charge dome and the blast are shockwave rings

Lane `hd-weapon-effects`. The two "light descriptors" `Plasma_Init` and `WeaponExplosions_Start`
register (sections above) are **not lights**. They are shockwave rings (measured: call sites, pool
and blocks below), the system
[2048 draws](../vita-2048-eu-v104/bomb-and-hit-effects.md#the-shockwave-ring), and HD's chain now
draws them too ("Drawn" below).

### The functions

| Address | Name | Confidence | Basis |
| --- | --- | ---: | --- |
| `0x003f5940` | `Shockwave_Add` | 85 | takes a free slot of 24 (`0x60` bytes, `*0x008b819c`), stores the block pointer, the delay, the life and **the position pointer** (the ring rides it). Reached through the thunk `0x00677c78` |
| `0x003f5878` | `Shockwave_AddAt` | 80 | the same pool, the position by value. Reached through the thunk `0x00677a88` and directly from the Zone craft end |
| `0x003f5a18` | `Shockwave_Update` | 88 | counts delay then life down; `t^(1/e)` with `e` at least 0.01 on radii (`+0x5c`), dist (`+0x60`) and colour (`+0x64`); fade-out tested first. 32 segments by 4 circles. The same law as 2048's `Shockwave_Update` |
| `0x003f5e28` | `Shockwave_Init` | 80 | finds `Shockwave_vp`, builds the 32-segment index list and 24 vertex buffers |
| `0x003f6770` | `Shockwave_Draw` | 75 | one draw per live slot, blend `SRC_ALPHA, ONE_MINUS_SRC_ALPHA` (`0x302, 0x303`) on colour and alpha, depth write off, a viewport halved on one axis in a split. Called once, at `0x003b7974`, inside `FunkLayer_RunBloomChain` ("The program and where it draws" below) |

### The blocks, read live

Read out of RPCS3 (EU disc, Talon's Junction, a Racebox race) at the addresses the call sites load.
The layout is 2048's `0x70`-byte block. Confidence 90 for the numbers.

| Block | Raised by | `dist` | Radii | Colour | Life | Fades | Alpha | Exponents (radii, dist, colour) | Bias |
| --- | --- | --- | --- | --- | ---: | --- | ---: | --- | ---: |
| `0x00993e54` | `Plasma_Init` `0x00121368` | 0, -1 to 1, -2.5 | 0, 4, 4, 5 to 0, 1, 1, 5 | 1, 1, 1 to 1, 0.8, 1 | 1.2 | 0.3, 0.3 | 1 | 0.7, 0.4, 0.7 | 0.1 |
| `0x00993ec4` | `Plasma_Init` `0x0012137c` | as above | 0, 0.5, 0.5, 1.5 to 0, 1, 1, 1.5 | as above | 1.2 | 0.3, 0.3 | 1 | 0.7, 0.4, 0.7 | 0.1 |
| `0x009940a0` | `WeaponExplosions_Start` `0x00128240` | 0, 0 to -20, -20 | 0, 25, 25, 30 to 0, 1, 1, 30 | 1, 0.7, 1 | 1.5 | 1.3, 0.1 | 1 | 1, 0.07, 2 | **0.2** |
| `0x00994110` | `WeaponExplosions_Start` `0x00128254` | 0, 20 to 0, 0 | 0 to 25, 50, 50, 80 | 1, 0.9, 1 to white | 1.3 | 0.2, 0.3 | 1 | 5, 0.9, 2 | **0.4** |
| `0x0099455c` | `NormalBombBlast_Start` `0x001518d4` | 0, 4 | 0 to 16.66, 33.33, 33.33, 53.33 | 1, 0.9, 1 to white | 1.3 | 0.1, 0.3 | 1 | 5, 0.9, 2 | 0 |
| `0x009945cc` | `NormalBombBlast_Start` `0x001518e8` | 0, 3 to 0, 0 | 0, 1, 2, 3 to 63.33, 64, 65.33, 66.66 | white | 1.3 | 0, 1 | 1 | 1.5, 0.9, 2 | 0 |

No delay on any of them. The blast's two biases read 0 here until they were read again the same day
(`+0x68` of each block, 0.2 and 0.4 live, 95); the other four are as listed. Other callers of the two thunks, blocks not read: `0x00155b48`,
`0x00155b5c`, `0x00155b70`, `0x002d1d34`, `0x002d88e4` (`Shockwave_Add`) and the Zone craft end
`0x000e2d98` ([zone-destroy.md](zone-destroy.md), Z10).

### Against 2048

- The charge pair is **identical** to 2048's `plasma_launch`, number for number, outside and inside.
  Both show one of the two by the camera: `0x001215ec`..`0x00121610` and `0x00121770` write the
  blocks' alphas (`+0x5c`, `+0xcc` from the pool base) as 1 and 0 when the byte `craft + 0x5f42`
  is zero (the outer ring) and as 0 and 1 otherwise (confidence 80).
- The Bomb pair is identical to 2048's `bomb`, at alpha 1 (2048 uses 1 below mode `0x17`).
- The blast **differs**: HD raises two rings where 2048 raises one `plasma_hit` (delay 0.05, life
  0.65).

**Omega: checked, applies, not wired.** Its executable raises rings by 2048's law and numbers
([bomb-and-hit-effects.md](../vita-2048-eu-v104/bomb-and-hit-effects.md)) and its `Title` names none;
HD's six blocks were not looked for in it.

### Drawn

`oag_post::hd_rings` is the pass, `Chain::attach_rings` and `set_rings` put it in HD's chain where
the original's order has it, and `oag_raceplay` places the rings per view, so a split screen and
both eyes of a 3D picture get their own. The pool (`oag_hd::shockwave`) raises the charge pair;
the Plasma blast's pair with it, the Bomb's is held back ("What `Shockwave_Draw` hands a blast slot"), and the
Quake's, Absorb's and craft end's blocks are unread. A frame with no live ring is unchanged, pixel
for pixel. The pass samples a copy of the scene (below). Pinned by
`a_charging_plasmas_shockwave_ring_lights_the_road_at_the_nose` and `oag_post::hd_rings`'s tests.

### What the rings sample

`Shockwave_Draw`'s `texture` sampler is bound to `FunkLayer + 0x78 + 4 * [+0x80]` and
`depth_texture` to the renderer's depth at `RenderGlobals + 0x18c` (names read from
`Shockwave_Init`'s lookups, confidence 85). `FUN_003af980` makes `+0x78` and `+0x7c` as the texture
views of the quarter-resolution surfaces `+0x84` and `+0x88` (`0x003b0df4`..`0x003b0e80`), the pair
[funklayer-zoom.md](funklayer-zoom.md) names, and `+0x80` is the toggle the history draw flips
(`0x003b67c4`). So the rings sample the **history pair** (confidence 85), which without a boost or a
hit holds the quarter-res scene at the scene's own scale (that page, "the history draw is a zooming
feedback"). The pass here samples the full-size scene copy instead. Sampling a quarter-size copy
(a 4x4 mean, bilinear) was tried: the blast frames stayed as bright, the mean difference to the
original within 1 of the full copy's in every box. A smaller sample is therefore **not** why the
original's rings brighten less; the decode is ("The rings add light").

### The blast's rings are held back

`WeaponExplosions_Start`'s two rings (`0x009940a0`, `0x00994110`) are read and not raised
(`oag_hd::shockwave` leaves `plasma_hit` empty). Raised, they lit the road round the blast where
the original does not. Mean absolute difference to the original over the far box (520, 220 to
780, 330 of 1280x720), before any ring / with the blast's rings / without them, at blast frames 08,
09 and 10: 11.2 / 17.3 / 11.3, 11.0 / 26.9 / 11.1, 38.5 / 44.9 / 38.5. The buffer is not the cause
(above). ~~What remains unread is what the draw does with these two blocks.~~ Read the same day:
those figures were taken with a depth bias of 0, and the blocks hold 0.2 and 0.4 ("What
`Shockwave_Draw` hands a blast slot").

**Raised since, with the biases and "The rings add light".**

The Bomb's two (`NormalBombBlast_Start`, `0x0099455c` and `0x009945cc`) are held back.
Raised, they threw long streaks over the sky and the walls at 0.9 s after the trip, where the
original's frame is clear. The mean difference moved both ways (frame 03 90.0 to 74.6, frame 04
77.7 to 79.1), but the fireball stands on the other side of the frame in that pair, so the pair does
not settle their level.

### Paired again, 2026-12-23

`scripts/hd-weapon-pair.py --team feisar_c1 --fire-clock 5.88` over frames from
`rpcs3-hd-weapon.py --state 7 --shot-at 0.05,0.35,0.62,0.75,0.85,1.05,1.5,2.95,3.1,3.35,3.8,4.3`
(state `hd-racebox-talons-venom-weapons-grid-rpcs3-20683`, craft at rest on the grid). Ranked by
what a player sees, with the rings (the blast's two included), the release light and an unscaled head that did not ride the bolt: the charge now has
the original's ring streaks but not its saturated white core; at the release the original lights
the road white with hard panel edges where ours draws a dome around the nose; the flying bolt is a
compact white-violet ball in the original and in ours a small ring with a violet cloud trailing
from the nose (with the unscaled head), which no original frame shows; in the charge's last two frames the original is a
smooth dome where ours has sharp streaks. From 0.5 s the blast is close **only without its own two
rings** ("The blast's rings are held back"). The causes of all of these are in the sections from "The white
road at the release" on.

With the head back on the charge law, the flight's cloud is a thin violet trail (frames 05 and 06
differ from the original as they did before this work, 10.2 and 8.6); the large cloud came with the
unscaled head.

Ruled out for the trail: `WO_PLASMA_CHARGING` riding the bolt after the release. Stopping it
there leaves frames 05 and 06 as they are. The original does not release it at `Plasma_Launch`
(`0x0011f810`), and the live instance table holds no charging instance in three flight frames
(`WO_PLASMA_HEAD` and `plasma_spikes` only, `WO_PLASMA_LAUNCH` in the first).

### The head's scale block reads 1.0

Confidence 90. `ParticleInstance_SetScaleBlock` (`0x002846d0`, the particle code's instance scale
setter) has no caller in `Plasma.cpp` or `PlasmaManager.cpp` (`0x0011eba0`..`0x00121878`,
`0x00145ef8`..`0x00147020`), and the head's frame `+0xb0` has unit rows. Read live on RPCS3
(2026-12-23, Talon's Junction): the scale block (instance `+0x30`, eight floats) of the
`WO_PLASMA_HEAD` instance is all `1.0` in the charge and at three moments of the flight. The
instance table is `*(manager + 0x468c)` (`manager` at `*0x00ad5fd8`): entry base at `+0`, count at
`+8`, entries of 12 bytes `(instance, handle, _)`; the record at `instance + 0x28` names the asset.

**Wired**: "The head plays at its own size and rides the bolt" below.

### The program and where it draws

Read off the executable, 2026-12-23. `Shockwave_vp` is the block at `0x0092e200` (it names `origin`,
`depthBias`, `aspectRatio`) and `Shockwave_fp` the block at `0x0092af80` (confidence 85: the sampler
pair, the two displaced coordinates and the depth input match the vertex program's outputs):

```text
k    = clamp(max(unpack(depth(uv0)) - z', 0) * 1e7, 0, 1)
rgb  = min((tex(uv1) + tex(uv2)) * colour.rgb, 1)      alpha = colour.a * k
```

The vertex program is 2048's: `near = 1 - ndc.z`, `dir.x` times `aspectRatio`, `z' = ndc.z +
depthBias * near`. Against 2048 it differs in the depth factor (`1e7`, not `10000`) and in the blend:
HD's colour is clamped before the alpha scales it, and the destination's alpha is written
(`a*a + (1 - a)*dst`).

**Order** (static, the chain's code flow; seen in a frame dump, "The rings add light", confidence 92):
`FunkLayer_RunBloomChain` draws the ladder and the history, then the rings (`0x003b794c`, taken at
`0x003b6738` when a ring is live), then the zoom ring, then the exposure resolve. So the rings land
in the scene after the bloom ladder has read it (they do not bloom, as 2048's do not) and before the
resolve and the HUD. The buffer the draw samples is above ("What the rings sample"); it is not the
scene it draws into.

### The white road at the release

**It is a sprite, not a light: `WO_PLASMA_LAUNCH`'s template `FLASH`.** Confidence 92. RPCS3, EU disc,
Talon's Junction, a Racebox race, the craft at rest on the grid, 2026-12-23; the emulator paused on the
release and the frame read back.

| Changed in guest memory | The road at the release |
| --- | --- |
| nothing | white, with hard panel edges |
| both Plasma light colours (`0x00993f40`, `0x00993f60`) set to 0 | still white |
| `FLASH`'s size (`+0x20`, and the baked range at `+0xec`) from 6.5 to 0 | dark; the violet bolts stay |
| `FLASH` back to 6.5, twice | white again |
| `RINGS`' size from 20 to 0.3 | no visible change |

The release light is real and is not what whitens the road: `Plasma_Launch` submits it at `0x0011fae8`
(colour 2.2, 1.6, 2.2; range 24; weight 1; the bolt's position at `+0xa0`), and it was in the live
candidate list (`0x00f4b300 + 0x20a0`) on one clock value.

`FLASH` as authored: size 6.5 falling to 0.02 of it over a 5-tick life, stretch 3 (four times as wide
as tall), alpha to 200, white, additive, sprite `glow_cleanedges.tga`. The width makes the flat ellipse,
and the depth test against the road's raised pieces makes the hard panel edges.

**Wired**: `oag_hd::effects`' `TEMPLATES` lists the effect. The 12-frame pair, whole frame: the release
frame's mean absolute difference goes from 0.0850 to 0.0593 (of 1), the box at the nose from 47.9 to
19.9 (of 255), and the other eleven frames are pixel-identical. Pinned by
`hds_craft_blast_plays_the_screen_wash_templates` (it reads the release off the same load) and
`hd_2048_and_omega_list_their_streak_effects_for_the_bar_draws`.

**Omega: checked, applies, not wired.** Its `Data/particles/WO_PLASMA_LAUNCH.pob` authors the same
`FLASH`, size 6.5 and stretch 3. **2048: ported.** `particles2048` (on 2048 and on Omega)
authors a `RING` of 3.2 and a `FLASH` of 15 there
([pob.md](../../../formats/pob.md), "The Plasma's charging and launch on 2048 and Omega"); 2048 draws both,
Omega neither.

### A third light rides the bolt

Confidence 92. The bolt's draw function `0x00121418` submits a light at `0x001216cc` on every drawn
frame of the charge and the flight: colour (0.6, 0.3, 0.6) (seeded at `0x00993f60`, flag `0x00993f50`),
range 15 (`0x008aa008`), weight 1, at the effect frame's position `+0xe0`; `0x001217d0` queues it. Seen
in the candidate and the visible list through the whole charge.

**Wired**: `weapon_light::plasma_ball_record`, on the craft's muzzle while the bolt charges and on the
bolt after. The 12-frame pair, whole-frame mean absolute difference: 00 to 06 fall (14.15 to 13.75,
16.17 to 15.89, 10.74 to 10.25, 11.26 to 10.81, 14.84 to 14.37, 10.34 to 10.31, 5.94 to 5.94), 07 to 11
are unchanged; the box at the nose moves by 0.02 or less in the charge. Pinned by
`a_plasma_ball_is_lit_on_the_muzzle_while_it_charges_and_on_the_bolt_after`.

**Omega and 2048: ported already.** Both submit the same light, value for value, and play it from their
own tables ([Omega](../ps4-omega-eu/plasma.md), [2048](../vita-2048-eu-v104/weapon-lights.md)).

### The charge's white core is the head

Confidence 80. Three consecutive frames per row from 0.60 s to 0.67 s of the charge, sizes zeroed in the
loaded records:

| Zeroed | The white disc at the nose |
| --- | --- |
| nothing | there, pulsing from frame to frame |
| `WO_PLASMA_CHARGING`'s `GLOW` | still there |
| `WO_PLASMA_HEAD`'s two glow templates and its `HEAD` emitter | gone |
| those and `GLOW` | gone |

With both shockwave rings' radii at 0 the disc is still there at 0.6 s and 0.9 s, so the rings only
brighten what is inside them late in the charge, and `GLOW` adds to it near the end. No light is
involved.

Ours lacked the disc because it played the head at the charge fraction times 0.75. **Wired**, next section.

### The head plays at its own size and rides the bolt

Confidence 90. Three reads, each on the executable or the live process:

- the instance's scale block is all 1.0, from the press to the flight ("The head's scale block reads 1.0");
- the head's frame `bolt + 0xb0` has unit rows, where Pulse's weapon node has rows of 0.75;
- `Plasma_Init` spawns it with `r6 = bolt + 0xb0` and `li r7,1` (`0x001211b0`, the call at `0x001211b8` to
  `0x002c9108`): the matrix is handed over **by pointer**, so the emitters that carry the file's flag `0x2`
  (local space, `docs/formats/pob.md`) are drawn through the bolt's live matrix. Both of the head's are.
  `WO_PLASMA_CHARGING` is spawned the same way (`0x0012125c`, `0x00121264`), all three emitters local.

**Why this is HD's head and not a rule for every effect with the flag.** The flag alone does not decide:
an effect rides only when its spawn passes the matrix by pointer, and that is a property of each call
site. Emitters that carry `0x2`, over every `.pob` each disc ships (2026-12-23, `oag_pob`'s reader):

| Title | Systems | with a `0x2` emitter | Emitters | with `0x2` |
| --- | ---: | ---: | ---: | ---: |
| Pulse PSP (USA) | 35 | 15 | 76 | 25 |
| Pulse PS2 (EU) | 41 | 17 | 90 | 29 |
| HD / Fury | 83 | 44 | 239 | 67 |
| 2048 (base package) | 151 | 62 | 483 | 94 |
| Omega (base package) | 213 | 89 | 622 | 124 |

On HD they include the damage plumes, the Missile's and the Rocket's heads, the LeachBeam's eleven, the
Shuriken's two, `WO_TRAIL_HITSHIP` and `WO_WEAPON_ABSORB`. What rides here today is what had its spawn read:
Pulse's Plasma head, the Repulser's blast, the Bomb's glow, the EMP's two, the Plasma release and now HD's
head. **Open:** the other call sites, one by one, `WO_PLASMA_CHARGING` first (its spawn is read; a craft at
rest does not show it, so it needs a pair at speed).

**Wired** as `oag_title::Effects::plasma_head_unscaled`, HD alone: scale 1.0, ride scale 1.0,
`set_rides_frame`. Pinned by `oag_raceplay`'s `hd_plasma_head` tests and, on the disc, by
`the_plasma_ball_has_a_dark_core_that_its_head_covers_in_white`. Tried without the ride, frames 05 and 06 get
worse (13.4, 10.3): that was the violet cloud behind the bolt.

The 12-frame pair, mean absolute difference (of 255) to the original at the nose box, the head alone and
then with "The rings add light":

| Frame | before | head | head and rings |
| --- | ---: | ---: | ---: |
| 00 (0.05 s) | 29.3 | 29.9 | 25.0 |
| 01 (0.35 s) | 32.2 | 33.7 | 26.8 |
| 02 (0.62 s) | 25.5 | 26.7 | 21.0 |
| 03 (0.75 s) | 25.8 | 28.1 | 22.1 |
| 04 (0.85 s) | 19.9 | 20.3 | 19.3 |
| 05 (1.05 s) | 10.0 | 9.5 | 9.5 |
| 06 (1.5 s) | 8.5 | 7.6 | 7.6 |

The charge frames that got worse with the head alone were the rings' stored-value sum on top of a brighter
core; with the ring's own law they are better than before the head. In flight, frame 05's far box alone gets
worse (12.4 to 13.3): the bolt is in that box and is brighter than it was. The nose box and the whole frame
improve there.

- **2048: checked, applies, not wired.** `Plasma_Init` (`0x811fcb40`) spawns both effects with the matrix
  `p + 0xb0` and the flag `1` (`FUN_8128c3d2`, names `'PLHE'` and `'PLCG'`), and writes no scale. Its
  `particles2048` head carries `0x2` on 3 of 3 emitters. The scale block and the matrix's rows were not read
  live, and there is no pair.
- **Omega: checked, applies, not wired.** The same spawn at `0x0138ab50` (v1.07): `FUN_0175ea50(...,
  p + 0xf0, 1, 0)`, no scale write.

### The rings add light

Confidence 92. One whole frame's command stream, dumped on RPCS3 0.9 s after the press (729 draws). The two
charge rings are draws 668 and 669 (384 indices, both of `Shockwave_Init`'s 32 segments), after the bloom
ladder's draws and before the composite at 670, which also **shows the order** that was read statically:

| Word | Value | Meaning |
| --- | --- | --- |
| unit 0 address (`0x1a08`) | `0x60730303` | gamma nibble 7: RGB is sRGB-decoded on fetch |
| unit 0 offset, rect | `0x03280000`, 480x270 | the history buffer, a quarter of the frame |
| unit 1 address, offset | `0x60030303`, `0x021a0000` | the depth, raw |
| `SET_SHADER_PACKER` (`0x1fec`) | `1` | the output is sRGB-encoded **before** the blend unit |
| blend | `0x03020302` / `0x03030303`, add | source alpha, one minus source alpha |
| target | `0x01920000`, 1920x1080, format `0x148` | the 8-bit scene |

So the program's `min((a + b) * colour, 1)` adds **light**, and the result is encoded and then blended with
the stored scene by the alpha. This pass added the stored values. A scene of 154 (of 255) came out at 255
where the original's law gives 210, and the original's frame shows about 220 there. This is the term that
made the charge's streaks and the blast rings' insides too white.

**Wired**: `fs_ring_hd` decodes both samples, adds, clamps and encodes; a scene that stores linear light
takes `fs_ring_hd_linear`. Pinned by `a_ring_adds_its_samples_as_light_and_blends_them_as_stored`. With it
the Plasma blast's two rings are raised ("What `Shockwave_Draw` hands a blast slot").

**Open: the charge at 0.62 and 0.75 s (frames 02 and 03) is better, not matched.** The original has a solid
white core at the nose there. Ours is white at the nose's sides only, and shows a displaced copy of the hull
and streaks of the far wall inside the ring, which the original does not. The core is under the ring, so what
the ring samples decides it. The first thing to try is the history buffer itself: this pass samples the
finished scene, hull included, and a quarter-size copy of it was tried under the old law only.

- **2048: checked, differs.** Its rings go through their own program into the composite's `alphaTex`, with
  another blend ([bomb-and-hit-effects.md](../vita-2048-eu-v104/bomb-and-hit-effects.md)). Whether its
  sampler decodes is unread.
- **Omega: checked, rings unread, not wired.** Its `Plasma_Init` calls `FUN_01632ff0(p + 0x1f0, block)` twice,
  with `0x01a88710` and `0x01a886b0`, exactly where 2048's calls `Shockwave_Add` twice, so Omega raises the
  charge pair too (confidence 65; [its page](../ps4-omega-eu/plasma.md) had called it a light). The blocks
  are not read.

### The blast's white flash

Confidence 92. The original does flash white at the blast. Stepped frame by frame, two frames at 0.083 s
and 0.100 s after `WeaponExplosions_Start`'s rings go live are white behind the start gantry and in the
sky over it, and the gantry itself stays dark. With `WO_PLASMA_LIGHTNING_EXPAND`'s template
`START_FLASH` (size 100, stretch 0) at size 0, six frames from 0 to 0.098 s show no white.

**Not wired, ready.** Listing `PLASMA_LIGHTNING_EXPAND_EFFECT` in `TEMPLATES` draws the same picture in
this engine: white behind the gantry and in the sky, three ticks or more. It is held back because this
engine's bolt goes off before the original's in the pair: at frame 07 (2.95 s) the original's still
flies and ours has gone off, so the flash takes that frame's far box from 12.9 to 24.3. Four ticks
earlier, with our bolt still flying, the same box reads 9.4. The blast's tick is the term to settle.

**Omega: checked, applies, not wired** (`Data/particles` authors `START_FLASH` at 100). **2048: checked,
differs** (`particles2048` authors it at 40).

### What `Shockwave_Draw` hands a blast slot

Read in full, and the slots read live through a charge and a blast. Confidence 90.

- **Per slot, only two uniforms**: `origin` (the position behind the pointer at slot `+0x50`, or the
  slot's own at `+0x40` when that is null, which is the blast's case) and `depthBias`, the block's
  `+0x68` (`0x003f6f9c`). The colour, alpha, radii and distances are in the slot's vertex buffer
  (`+0x04`), built by `Shockwave_Update`. Blend, depth write and the rest are set once for all slots.
- **A slot draws** while its delay (`+0x08`) is not above 0 and its life (`+0x0c`) is not below 0.
- **The blast's two are live for all of 1.5 s and 1.3 s** at one fixed position, with colour, alpha
  and radii on the law of "The blocks, read live" (at 0.37 s: alpha 0.26 and 1.0, radii to 30 and 61).
- **They show.** At 0.46 s the original has a smooth pale arch in the sky over the gantry; with both
  alphas (`0x009940f8`, `0x00994168`) at 0 the arch is gone. The road in front is untouched either way.
  Setting both biases to 0 in the original changes little from this camera.

Raised here with the right biases, the far box at frames 08, 09 and 10 reads 10.8, 11.6 and 37.8, where
a bias of 0 gave 17.3, 26.9 and 44.9 and no ring gives 11.2, 11.0 and 38.5; the arch is there. Frame 11
goes from 15.0 to 15.9. Those figures added stored values. **Raised since**, with "The rings add
light": frames 08, 09 and 10 read 10.6, 10.6 and 37.3, better than with no ring (11.0, 10.9, 38.5), and
the whole frame improves on all three. Frame 11 goes from 15.0 to 15.2: our blast goes off before
the original's ("The blast's white flash"), which is the likely cause and not shown.

**The Bomb's two blocks stay held back.** Their biases are 0. Re-paired under the new law, the mean difference
falls at three of seven frames (44.9 to 43.2, 87.6 to 76.6, 79.4 to 73.6) and is unchanged at the others, but
the craft and the fireball stand in different places in that pair, so the numbers say nothing. What the eye
sees at 0.9 s is still ring streaks over a sky the original leaves clear. It needs a pair with the
fireball in the same place.
