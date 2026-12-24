# The Missile: its stats, its lock, its guidance and its flight

**Binary:** `pulse-psp` `BOOT.BIN`, image base `0x08804000`.

**Status:** read end to end. The Missile is the first weapon in this project
whose *whole* behaviour is recovered rather than partly invented - the two lock
distances are authored, and the lock rule, the guidance law, the speed ramp and
the flight model are all read at instruction level. What is left invented is
listed under [What is still ours](#what-is-still-ours), and it is short.

Ported in `crates/weapons/src/projectile/missile.rs` and
`crates/weapons/src/projectile.rs`.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x0880c31c` | `WeaponStats_ParseMissile` | 90 |
| `0x088685cc` | `Weapon_FireMissile` | 90 |
| `0x088685bc` | `WeaponPickup_ArmMissile` | 80 |
| `0x0885a160` | `Missile_Init` | 90 |
| `0x0885a918` | `Missile_Update` | 92 |
| `0x0885a038` | `Missile_SpeedNow` | 90 |
| `0x08862d9c` | `Weapon_RequestFire` | 92 |
| `0x08844784` | `Ship_AcquireLock` | 88 |
| `0x08844ae8` | `Ship_FireHeldWeapon` | 85 |
| `0x08861d20` | `WeaponPickup_Grant` | 80 |
| `0x0886e0f8` | `WeaponPickup_ArmRocket` | 80 |
| `0x08869588` | `MissilePool_Update` - **renamed**, see below | 88 |
| `0x08868d50` | `Missile_SpawnExplosion` | 85 |
| `0x08868ea4` | `Missile_ApplyBlastForce` | 88 |
| `0x088690fc` | `MissilePool_TestCraftHits` | 85 |
| `0x088687c0` | `MissilePool_SpawnRemote` | 78 |
| `0x08868a10` | `MissilePool_DestroyRemote` | 78 |
| `0x0886de60` | `RocketPool_Update` | 82 |

**`0x08869588` was `Projectiles_Update_q` at 75** on
[weapon-fire.md](weapon-fire.md), where it was read as the projectile pool in
general. It is the **Missile's** pool specifically, and three things say so
rather than one: it calls `Missile_Update` on every slot, its teardown calls
`Missile_SpawnExplosion`, and the Rocket has a pool of its own at `+0x124` whose
update (`RocketPool_Update`) calls `Rocket_Update` instead. The `_q` comes off
with the rename.

**Read [weapon-fire.md](weapon-fire.md) first** for the fire-request word and the
Rocket; this page is the Missile's half and it corrects one claim on that page -
see [A correction](#a-correction-craft0x1bc-is-not-a-target).

**The addresses on this page are real, not image-relative.** Ghidra renders this
program's operands and `jal` targets as `real - 0x08804000`, which is why
`get_xrefs_to` returns nothing for most of them; `search_instructions` on the
relative value is what works. That trap is documented at length on
[weapon-fire.md](weapon-fire.md#read-this-first-the-disassemblys-addresses-are-image-base-relative).

## The `<Stats>` block

`WeaponStats_ParseMissile` (`0x0880c31c`) is the same shape as the Rocket's
parser - match an attribute name, `swc1` the float at a fixed offset - and its
twelve stores land in the per-speed-class stats struct immediately after the
Rocket's eleven. Confidence **90**: the store offsets are unambiguous and the
attribute strings sit in one contiguous run.

| Offset | Attribute | | Offset | Attribute |
| --- | --- | --- | --- | --- |
| `+0x30` | `damage` | | `+0x48` | `blastradius` |
| `+0x34` | `venomspeed` | | `+0x4c` | `blastforce` |
| `+0x38` | `flashspeed` | | **`+0x50`** | **`lock_min_dist`** |
| `+0x3c` | `rapierspeed` | | **`+0x54`** | **`lock_max_dist`** |
| `+0x40` | `phantomspeed` | | `+0x58` | `absorb` |
| `+0x44` | `launchspeed` | | `+0x5c` | `slowdown_time` |

The stats struct for the live speed class is
`*(&DAT_08b32420 + DAT_08b32428 * 4)` throughout. **`DAT_08b32428` is measured**:
`0` in a Single Race and `1` in Eliminator, both at Venom, so it selects the stats
*file* - `WeaponStats_Race.xml` against `WeaponStats_Elimination.xml` - and not the
speed class. The speed class is the separate `DAT_08b31040`, and the *race mode* is
a third global, `DAT_08b31048`, which reads `3` in a Single Race and `8` in
Eliminator. Three globals it is easy to conflate; see
[weapon-ai.md](weapon-ai.md), which spends the third.

**2026-09-05: the writer is found, statically, and it is not `$gp`-relative.** This
program never uses `$gp`-relative addressing at all (`search_instructions` for the
substring `(gp)` returns zero matches across its entire 521,965-instruction body, and
`SceModuleInfo.gp_value` reads `0`); the access is a naive/unrelocated `lui`/`addiu`
pair Ghidra's decompiler shows as a small, wrong-looking constant instead of the real
address, the same trap as [anim-transform.md](anim-transform.md#the-second-relocation-base-is-found-it-is-per-segment-not-per-image)'s
correction below. `DAT_08b32428` is written in
exactly two places, both per-race-mode constructor case blocks reached from
`Race_CreateModeObject`'s (`0x08821038`) mode-dispatch jump table:

- **Single Race (mode 3), `0x0882c41c`:** `sw zero,0x8(a1)` (`a1` built by
  `lui a1,0x6 ; addiu a1,a1,-0x7378`; the `sw` is the preceding branch's delay slot at
  `0x0882c418`, so it always executes) - writes `DAT_08b32428 = 0`.
- **Eliminator (mode 8), `0x0882cc6c`:** `sw a1,0x8(a2)` (`a2` built the same way by
  `addiu a2,a2,-0x7378` at `0x0882cc5c`, `a1` loaded with `1`) - writes
  `DAT_08b32428 = 1`.

Both match the live-measured values above exactly. Confidence **88**: instruction-level
read, the naive base is independently triple-confirmed elsewhere to be
`DAT_08b32420`/`DAT_08b32428`, and the write executes unconditionally. Not higher only
because the two enclosing functions do much more than this one field (RTTI
registration, a per-craft init loop) that was not read closely enough to name them.

**Addresses corrected 2026-09-05.** This section previously cited `0x0882c2e8` and
`0x0882cb38`, and gave the base immediate as `-0x7030`. Both addresses are
`0x134` low and the immediate is `0x348` low; the instructions described are simply
not at the cited addresses, in this binary or in Ghidra's own bytes for it. The
*findings* are unaffected - the two sites above hold exactly the instructions
described, in exactly the delay slots described, writing exactly `0` and `1` - and
they were located with `scripts/psp-relocate.py member 0x08b32420 0x8`, which lists
all 11 writers and 62 readers of a global that has no relocation record of its own.
The same `0x348` slip is what produced the retracted "third relocation base"; see
[anim-transform.md](anim-transform.md) and [workflow.md](../../workflow.md).

**LeachBeam's lock distances are at `+0x114`/`+0x118`** in the same struct, read
by the same function as the Missile's - see the lock below. It is the only other
weapon that locks.

## A press puts exactly one missile in the air

`Weapons_DispatchFire` (`0x08861814`) dispatches sixteen bits of `craft+0x1b8`.
**Bit `0x40` is the Missile**, calling `FUN_088685cc(world+0x4c, craft, index)`.

That handler makes **one** spawn call through `Missile_Init` - no fan, no burst,
unlike the Rocket's three literal calls. It also clears its own bit and empties
the craft's held-weapon slot:

```c
world->flags     |= 2;
craft->held       = -1;          // craft + 0x1bc
craft->fire_flags &= ~0x40;      // craft + 0x1b8
if (world->live < 0x2e) {
    // one spawn, from the vector the press stored when it is long enough and
    // from a pose row when it is not
    dir = craft->velocity;                          // record + 0x10, see below
    if (vdot_t(dir, dir) < 0.1) dir = craft->pose.row2;
    Missile_Init(slot, &craft->pose, &dir, craft_index,
                 craft->target,                     // craft + 0x160
                 ...);
}
```

**`craft` here is the weapon record** (the one whose `+0x1b8` and `+0x1bc` the
handler clears), so `+0x10` is not a body field. `Weapon_RequestFire`
(`0x08862d9c`) ends by copying its second argument there, and
`Ship_FireHeldWeapon` passes `*(entity+0x794)+0x140`, which reads as the craft's
velocity (see [A real press](#a-real-press-the-launch-and-the-first-wall)). It also
sets `record+4`, the pose the handler hands `Missile_Init`, to `record+0x20`. A fire
bit written by hand skips both: the vector is zero, so the `< 0.1` fallback runs,
the pose is whatever `+4` last held, and the shot is not the one a player gets. Confidence **90**
(decompile, and the two runs of that section).

**The target is passed through unchecked**, and that settles a question this
page used to leave open. `craft+0x160` is whatever `Ship_FireHeldWeapon` put
there, `Missile_Init` takes it as it comes, and nothing between the two tests it.

**Three independent things say bit `0x40` is the Missile**, which is why this is
at 90 rather than at a shrug:

1. `Missile_Init` builds **two** `Trail_InitPreset(_, 0)` trails. That is the
   twin-trail signature already recorded on [exhaust.md](exhaust.md), where the
   racing craft's single trail was settled by noting that only the missile
   constructor makes two.
2. It plays `WO_MISSILE_HEAD` at two anchors (see
   [The two flare anchors orbit the missile's own flight line](#the-two-flare-anchors-orbit-the-missiles-own-flight-line)
   for what "anchor" turns out to mean here) and the sound cues `MISSILE` and
   `_MISSILETVL`.
3. `Weapon_RequestFire`'s case for this weapon is one of exactly **two** that
   take a target argument, and the two weapons that author `lock_max_dist` /
   `lock_min_dist` are the Missile and the LeachBeam.

## `Weapon_RequestFire`, and the weapon-id to bit map

`Weapon_RequestFire` (`0x08862d9c`) switches on the held weapon id at
`craft+0x1bc` and sets the matching bit of `craft+0x1b8`. A thirteen-case switch
is not open to much interpretation; confidence **92**.

| id | bit | id | bit | id | bit |
| --- | --- | --- | --- | --- | --- |
| 0 Rocket | `0x80` | 5 | `0x20` | 10 LeachBeam | `0x8000` |
| **1 Missile** | **`0x40`** | 6 Autopilot | `0x1000` | 11 | `0x10000` |
| 2 Quake | `0x8` | 7 | `0x4` | 12 | `0x20000` |
| 3 | `0x2000` | 8 | `0x2` | | |
| 4 | `0x400` | 9 | `0x100` | | |

Ids 0, 2 and 6 are named from their own sound cues in `Ship_FireHeldWeapon`
(`0x08844ae8`): `ROCKET`, `QUAKELAUNCH`, and `~AUTOPILOT` plus `autopilot_eng`.
Id 10 is named from its lock distances. The rest are left as numbers.
**Confirmed by a direct decompile of `Ship_FireHeldWeapon` itself, 2026-09-25**
- see [`autopilot.md`'s own "`Ship_FireHeldWeapon` opens both
cues"](autopilot.md#ship_fireheldweapon-opens-both-cues) for the switch body
and the cross-checks; this page's own claim here used to be the only place
that read it, and [`autopilot.md`](autopilot.md) independently claimed the
opposite until that pass.

**Only ids 1 and 10 take a target**, stored to `craft+0x160`/`+0x164` and
`craft+0x168`/`+0x16c` respectively.

**The whole id space is settled as of 2026-08-17, from a second direction**:
`WeaponAiStats_Load` (`0x08851d88`) dispatches thirteen named XML elements to the
same ids, giving `3 Turbo`, `4 Shield`, `5 Cannon`, `8 Bomb`, `9 Mines` for the
five left as numbers above. See
[ai-stats.md](ai-stats.md#it-confirms-the-weapon-id-space-from-a-second-direction),
which also records that this **disagrees** with
`oag_tables::weapons::Weapon::ALL`'s order at three positions - that enum follows
the string-pool layout, not the ids.

**And it opens a conflict rather than closing one.** Id 8 being the Bomb puts bit
`0x2` on the Bomb, and [weapon-fire.md](weapon-fire.md) reads that bit's handler
as the **Cannon** at confidence 72 because `rounds`/`rate` are the Cannon's
`<Stats>` alone. Both readings are left standing; three loose ends in the switch
(bit `0x2000` dispatched by nothing, three cases making no `FUN_08871ddc` call,
and that call's argument being a second id space that remaps 3/8/9) say the
id-to-bit relation is not the identity it looks like.

## The lock

`Ship_AcquireLock` (`0x08844784`) walks the entity table and writes the target
index to `entity+0x85c`, mirroring it to `weapon_record+0x1b4`.
`Ship_FireHeldWeapon` then passes `entity_table[+0x85c] + 0x794` as the target,
gated on `entity+0x860 & 1`. Confidence **88**.

```c
self->target = -1;  best = 999999.0;
for (i = 0; i < ship_count; i++) {
    other = entity_table[i];                        // &DAT_08b31788
    if (other == self || other == 0) continue;
    if (Ship_State(other) != 1) continue;           // must be racing
    if (other->weapon_record[0x12c] > 0.0) continue;    // pending hits, see below

    to_them = other->pose.position - origin;
    along   = dot(to_them, self_forward);            // LONGITUDINAL, not range

    held = self->weapon_record[0x1bc];
    if      (held == 1)  { min = stats[0x50];  max = stats[0x54];  }   // Missile
    else if (held == 10) { min = stats[0x114]; max = stats[0x118]; }   // LeachBeam
    else                 { min = 0; max = 0; }

    if (along < max && min < along
        && dot(normalize(to_them), self_forward) > 0.9      // code literal
        && along < best) {
        range = length(other.pos - origin);
        if (fabs(track_gap(self, other)) / range < 1.4)     // code literal
            { self->target = i; best = along; }
    }
}
```

Three things in there are worth stating plainly, because each is easy to get
wrong from the authored data alone:

- **`lock_min_dist` and `lock_max_dist` bound the *longitudinal* distance**,
  `dot(target - origin, forward)`, not the straight-line range. A craft directly
  alongside is near zero on that axis however close it is, and is excluded by the
  near bound rather than by the cone.
- **The cone is a code literal `0.9`**, about 26 degrees, and is not authored
  anywhere.
- **The winner is the nearest by longitudinal distance**, not by range and not by
  bearing.

### The along-track screen

The last test calls `FUN_0883dbf4(self, other, 0)`, which reads each craft's
along-track distance from `entity+0x91c`, subtracts them, and wraps the
difference around the lap:

```c
fVar6 = *(float *)(param_1 + 0x91c);      // self
fVar5 = *(float *)(param_2 + 0x91c);      // other
...
uVar1 = FUN_0883d3c0(fVar5 - fVar6, *puVar3);   // wrap by the course length
```

So the rule is **along-track gap over straight-line range must be under 1.4**.
Confidence 90 on the arithmetic. The *purpose* is a reading at 80: it rejects a
craft that is close in space and far away along the road, which is the hairpin
case - the craft coming the other way is thirty units from the nose and three
hundred units of tarmac away, and a missile locked to it flies into the barrier.

### The one condition not ported

`weapon_record+0x12c` must be `<= 0.0`. It is **a count of hits landed on a craft
but not yet resolved**, not a timer: the missile's own impact bookkeeping
(`Missile_HitCraft`, `0x08869054`) increments it by `1.0` while adding the weapon's `damage` into
`+0x120` and its `slowdown_time` into `+0x130`, and setting `+0x138`/`+0x13c`.
So the original refuses to lock a craft that is already taking a hit this frame.

This engine applies a blast the moment it lands, so it has no deferred-damage
queue for such a count to count. The condition is recorded and deliberately not
ported; `oag_weapons::projectile::missile::lock` says so at its definition.

**That function is also the consumer `<Global slowdown_limit>` has been missing.**
`docs/gameplay/pickups.md` records the slowdown mechanic as having none;
`+0x130` is where `slowdown_time` accumulates. **Chased to the end on
2026-09-06** - `+0x130` is drained once a tick into a timer at `craft+0x2e0`,
clamped there to `slowdown_limit`, and that timer costs the victim its thrust,
its throttle and its lateral grip. See [engine.md](engine.md).

## The guidance law

`Missile_Update` (`0x0885a918`), called per tick from the missile pool's own
update (`FUN_08869588`). Confidence **95** on the arithmetic.

```text
to_target = target.pos - self.pos          // self.pos is start-of-tick
d    = normalize(to_target)
v    = normalize(self.velocity)
err  = d - v
step = normalize(err) * (dt * 4.0)         // the only steering constant
move = if |step|^2 <= |err|^2 { step } else { err }
dir  = v + move                            // NOT renormalised
self.velocity = dir * speed_kmh * 0x3e8e38e4
```

Five properties that a port gets wrong by default:

1. **No trigonometry at all.** Nothing in the guidance path calls `vsin_s`,
   `vcos_s` or `vcst_s(5)` - it is a chord-clamped move-towards on the unit
   direction. Convenient here for a reason the original never cared about:
   [determinism.md](../../../architecture/determinism.md) forbids platform
   transcendentals in simulation code.
2. **The clamp is on a chord, not an angle.** A missile nearly lined up takes the
   whole error in one tick (the `else` arm); one pointing away turns at a
   constant rate.
3. **`dir` is not renormalised, so a turning missile flies *slower* than its
   pinned speed.** `normalize(d - v)` has a dot product of `-sin(θ/2)` with `v`,
   so the correction always points partly backwards: `|dir|` is `0.954` at a
   right-angle turn and `0.933` at a reversal, returning to one as it lines up.
   **An earlier reading of this function recorded the opposite** - that a turning
   missile was about 0.2 % *faster* - and the arithmetic says otherwise;
   `a_turning_missile_flies_slower_than_its_pinned_speed` is that correction as a
   test.
4. **It is applied one tick late.** The block runs after the candidate position is
   already committed and writes only the velocity.
5. **It is skipped entirely on the tick the missile bounces.**

`0x3e8e38e4` is the correctly-rounded `f32` for `1.0 / 3.6`. An earlier reading
claimed it was not - that the nearest float was `0x3e8e3924` - and that is simply
wrong; `0x3e8e3924` is a *different, less accurate* value. What is genuinely two
things is the **operation**: the guidance path multiplies by the reciprocal and
the surface-contact path divides by `3.6`, and `x * (1/3.6)` and `x / 3.6` are
not the same `f32` function.

### The target is fixed at launch

`Missile_Init` copies the target pointer into `self+0xe0`. `Missile_Update` reads
it twice and **writes it never**: there is no re-targeting, no per-tick range
re-check, and no give-up when the target gets away. A zero pointer simply skips
the whole block and the missile flies ballistically.

## The speed ramp

`Missile_SpeedNow` (`0x0885a038`) returns the speed in **km/h**:

```text
age < 1.0  ->  launch_kmh * (1 - age) + class_kmh * age
age >= 1.0 ->  class_kmh
```

The `1.0` is a **code literal**, not the authored `slowdown_time` - the two both
read `1.0` on the shipped disc, which is a coincidence worth naming so nobody
wires them together.

`launch_kmh` is set once by `Missile_Init`:

```c
*(float *)(self + 0x48) = vsqrt_s(vdot_t(dir, dir)) * 3.6 + stats[+0x44];
```

that is, **the firing craft's own speed in km/h plus `launchSpeed`** on a real
press ([below](#a-real-press-the-launch-and-the-first-wall)), with a
`vmax_s(_, 14.4)` floor applied to the value that becomes the initial velocity
but *not* to the stored ramp base.

**This is the consumer `launchSpeed` was missing.**
`crates/weapons/src/projectile.rs` records, of the Rocket, that "what
`launchSpeed` *is* for has not been found". For the Missile it is an additive
muzzle velocity over the launcher, and the class speed is where the ramp *ends*.
**Not propagated to the Rocket**, which has its own `Rocket_Init` and has not been
re-read.

**The speed is pinned every tick, never integrated.** Both velocity writes
normalise and rescale to this, which has a consequence that looks like a bug: the
`dt * 50.0` fall term contributes only a direction change, never a magnitude one.

## The flight model: the Rocket's, with one literal changed

Same probe, same ride height, same fall - and a **12.0** probe length where
`Rocket_Update` uses `6.0` (`0x41400000`). Confidence **92**.

The difference that matters is what happens at a wall. `Missile_Update` keeps a
counter at `self+0x6c`:

```c
if (code == 0) {                              // a wall
    if (++self->bounces < 5) {
        impulse = normal * (-2.0 * dot(velocity, normal));
        velocity += impulse;                  // perfect mirror, no restitution loss
        position  = hit_point + normal * 0.1;
        // homing suppressed this tick
    } else {
        self->flags |= 0x14;                  // give up
    }
} else if (code == 4) {
    self->flags |= 0x14;                      // detonate
}
```

So **a missile glances off four walls and detonates on the fifth, where a rocket detonates on
its first** (the count is raised before the test; run on PPSSPP, "The endings, run" below), and the bounce fires `WO_MISSILE_BOUNCE` with the `MISSILEEXPWALL` cue.
The mirror is lossless and the push-off is `0.1` (`0x3dcccccd`).

Collision code `4` comes from a second, separate query (`FUN_08831948`) rather
than from the surface's own material code; reading it as "hit a craft" fits every
site but is **inference at 55**, and Ghidra types that helper as returning `void`
while its caller consumes a value, so the code-4 path itself is only at 80.

## A press with no lock still fires

**Recovered, confidence 90**, and this page previously implied the opposite -
`crates/raceplay/src/weapons.rs` declined the shot and kept the pickup, which
was ours.

`Ship_FireHeldWeapon` (`0x08844ae8`) branches on the lock and calls
`Weapon_RequestFire` on **both** arms:

```c
if ((self->target == -1) || ((self->lock_flags & 1) == 0)) {   // +0x85c, +0x860
    Weapon_RequestFire(craft, pose, 0, 0xffffffff);            // null target, index -1
} else {
    Weapon_RequestFire(craft, pose, entity_table[self->target] + 0x794);
}
```

`Weapon_FireMissile` then clears `craft+0x1bc` **before** its `live < 0x2e`
bounds check, so the pickup is spent even when the pool is full, and hands
`craft+0x160` to `Missile_Init` without testing it. `Missile_Update` skips its
whole guidance block on `self+0xe0 == 0` - already recorded under
[The target is fixed at launch](#the-target-is-fixed-at-launch) - so the missile
rides the floor, glances off four walls, and otherwise flies
ballistically.

**`entity+0x85c` has exactly three consumers in the whole executable**, by
exhaustive operand search: `Craft_Construct_q` sets it to `-1`,
`Ship_AcquireLock` writes it, `Ship_FireHeldWeapon` reads it. So nothing else in
the game reads the lock - whatever draws the sight reads the mirror at
`weapon_record+0x1b4` instead, and that has not been chased.

## And it ends itself after three seconds

**Recovered, confidence 90.** `MissilePool_Update` (`0x08869588`) runs a second
pass over every live slot after updating it:

```c
if ((3.0 < missile->age) && ((missile->flags & 1) != 0)) {
    missile->flags |= 4;                    // the destroy bit
    ...                                     // trail released, a cue played
}
if ((missile->flags & 4) != 0) {
    Missile_SpawnExplosion(pool, &missile->position);   // FUN_08868d50, fourcc MIEX
    ...                                     // slot swapped out of the live range
}
```

`missile+0x50` is **the same field `Missile_SpeedNow` ramps on** - that function
reads `+0x50` and nothing else for its `age < 1.0` blend, and `Missile_Update`
accumulates it by `dt` at the top of its own body. One field, two consumers, so
the ramp's age and the timeout's age cannot drift apart. That is what puts this
at 90 rather than at "a float compared against 3.0".

Bit `4` is shared: the wall and craft paths reach the same teardown through
`flags |= 0x14` and `|= 0x24`. So the expiry is a **detonation**, not a reap.

The `flags & 1` half is *locally simulated*, not *alive*:
`MissilePool_SpawnRemote_q` (`0x088687c0`) initialises the same word to `2`
instead and then fast-forwards the missile by the message's latency, so a remote
craft's missile is ended by its owner rather than by this timer.

**The Rocket has the same shape with different numbers.** `RocketPool_Update`
(`0x0886de60`) tests `5.0 < rocket+0x48` and takes its destroy branch - but that
branch reaches the trail release and **no** explosion spawner, so a stale rocket
vanishes where a stale missile goes off.

## The blast, and what does not reach it

**Confidence 88, and the method matters more than the reading**: both halves of a
missile's damage have exactly two callers each, by exhaustive operand search over
all 524,719 instructions rather than by following the decompiler.

| Function | What it does | Called from |
| --- | --- | --- |
| `Missile_HitCraft` (`0x08869054`) | damage bookkeeping - `weapon_record+0x120`, the `+0x12c` pending count, `slowdown_time` into `+0x130` | `MissilePool_TestCraftHits`, `MissilePool_DestroyRemote_q` |
| `Missile_ApplyBlastForce` (`0x08868ea4`) | the impulse, below | the same two |
| `Missile_SpawnExplosion` (`0x08868d50`) | the `MIEX` explosion object at a position | `MissilePool_Update`, `MissilePool_DestroyRemote_q` |

So **`MissilePool_Update`'s teardown reaches the explosion and neither the damage
nor the force**. A missile that runs out of time, or that gives up on its fifth
wall, *looks* like it went off and hurts nobody.

The force itself, which corrects a live claim in
[pickups.md](../../../gameplay/pickups.md):

```c
for (i = 0; i < ship_count; i++) {
    if (i == firer) continue;                        // param_3, round+0x40
    d = craft[i].position - point;
    if (length(d) < stats[+0x48]) {                  // blastradius
        craft[i].impulse += normalize(d)
                          * (1.0 - length(d)/stats[+0x48]) * stats[+0x4c];  // blastforce
    }
}
```

**Linear falloff to nothing at the radius**, and the *damage* does not go through
it at all.

### Who a hit damages, and who it pushes

2026-12-24 (`missile-damage` lane), decompiles re-read. **This corrects the page:** it had the
force loop skipping the craft that was struck. It skips the **firer**.

- `MissilePool_TestCraftHits` (`0x088690fc`) leaves the firer (`round+0x40`) out of its hit test,
  and on a hit calls `Missile_HitCraft` for that craft, then `Missile_ApplyBlastForce` with
  `*(round+0x40)` as its third argument. `MissilePool_DestroyRemote` (`0x08868a10`) passes the
  message's firer, `round+0x4c`. The third argument is the one index the loop leaves out.
- `Missile_HitCraft` (`0x08869054`, 90) writes one slot, the struck craft's: `damage` into
  `+0x120`, `1` into `+0x12c`, `slowdown_time` into `+0x130`, kind 1 into `+0x138` and the firer
  into `+0x13c`. No distance is tested.

So the struck craft pays the damage alone and is pushed too, everybody else in `blastradius` is
pushed, and the firer neither pays nor moves (90, static).

**The Bomb differs in its push.** `Bomb_ApplyBlast` (`0x088643d0`, 88) damages the craft that
tripped it alone and pushes every craft in `blastradius`, **the one that laid it included**: no
index is left out. Its two callers are the trip (`Bomb_UpdateTrigger`, `0x08863d7c`) and the
network's (`0x08863ccc`), so a Bomb whose fuse runs out only shows its explosion. The Mine
touches its tripper alone (`Weapon_PostBlastImpulse`, [mine.md](mine.md)). Every title and
weapon side by side: [weapon-lineage.md](../../../gameplay/weapon-lineage.md#who-a-hit-damages-and-who-it-pushes).

**Wired** on every title. Ours differs in two ways: one update of the original can strike several
craft, each with its own damage and push, where ours takes the nearest; and its push is
centred on the update's sweep, ours on the point of contact.

### One thing that disagrees, left standing

`MissilePool_DestroyRemote_q` (`0x08868a10`) handles the "somebody else's missile
died" message. Its `message+8 == -1` branch - died on nothing, no craft struck -
**does** call `Missile_ApplyBlastForce`, where the local expiry does not. Either
the network path is compensating for something the local path does elsewhere, or
one of the two is a bug in the original. Nothing here decides it, and the local
path is what is ported.

### By-catch: a cue that reads wrong

The expiry branch plays the cue at `_DAT_00278950`, and that pointer resolves to
**`"SHURIKENEXPL"`** - checked twice against a wider read of `0x08a79b90`, where
the neighbouring pointers resolve correctly to `"MISSILEEXPWALL"` and
`"MISSILEEXPSHIP"`. Confidence 60 that this is a copy-paste in the original
rather than a misread. Not load-bearing: nothing here plays a cue on that path.

**2026-09-23: `MISSILE`, `~MISSILETVL` and `MISSILEEXPWALL` wired.**
`Cue::Missile`, `Cue::MissileTravel` and `Cue::MissileHitWall` are in
`crates/sound/src/sfx/cue.rs`. `Cue::Missile` fires from
`RaceSim::fire_missile`, the one call site both the player's press and an
opponent's own shot reach, on a **chosen** emitter - this section's own
`Missile_Init` reading names the two cues but not either call's emitter
argument. `Cue::MissileHitWall` fires on **every bounce**, the same edge
`WO_MISSILE_BOUNCE` already plays on above, and since 2026-12-16 on the last wall and
the cage too ("The endings, run" below).
`MISSILEEXPSHIP` also stays unwired: no call site was found. `~MISSILETVL`'s
own radius is not stated here, so `Cue::MissileTravel` chooses `600.0`,
reusing the Rocket's own measured figure rather than
`oag_audio::Emitter::CRAFT_RADIUS` - see `rocket-visuals.md`'s "Audio, in
passing".

## The two flare anchors orbit the missile's own flight line

**Recovered 2026-08-26, confidence 80, and it corrects a wrong framing this
page itself carried until then.** "`WO_MISSILE_HEAD` at two anchors" read as
two fixed points on a missile model - hull locators, the way `Ship Collision
Fx` and `Engine Flare` are locators on the ship. `Missile_Init`'s two
`Psys_Spawn_q` calls (`0x08915484`, already named in this project's own
database - see [mine.md](mine.md#mine_spawnexplosion-plays-wo_mine_explo)
for the same function read from the Mine's side) are at entity offsets
`+0xf0` and `+0x130`, each seeded at
launch from a copy of the firing craft's own pose matrix - but `Missile_Update`
(`0x0885a918`) overwrites both, **every tick**, with a computed pair of points
that orbit the missile's own flight line.

The mechanism, read at instruction level:

```c
// Rebuilt once a tick, only skipped when the velocity is within about eight
// degrees of the previous tick's own up axis (a Gram-Schmidt orthonormalise
// with a `-0.99 < dot < 0.99` guard; what happens on the skipped tick is not
// chased past the guard itself).
back  = normalize(-velocity);                              // entity+0xb0
up    = normalize(world_up - back * dot(world_up, back));  // entity+0x80
right = cross(up, back);                                   // entity+0x70

theta    = age * 15.0;                    // entity+0x50, unclamped seconds since launch
lateral  = 1.5;
vertical = min(age * 6.0, 3.0);

anchor_a = position + right * lateral * sin(theta) + up * vertical * cos(theta);  // entity+0x120
anchor_b = position + right * lateral * (1 - sin(theta)) + up * vertical * (1 - cos(theta));  // entity+0x160
```

`sin` and `cos` of the **same** angle is a rotation, not a crossfade: the two
points orbit the missile's flight line at a constant `15 rad/s` (about
`2.4 Hz`), growing from a single point at launch into a fixed `1.5` x `3.0`
unit ellipse over the first half second, and keep orbiting for the whole
flight - `entity+0x50` is added to unconditionally every tick with no
`min()` anywhere in `Missile_Update` (confirmed at the accumulation site),
so the angle is not a launch transient that settles.

`world_up` is a hardcoded `(0, 1, 0)`; `back`/`+0xb0` is the same velocity
`Missile_Update`'s own guidance and surface-ride logic already reads and
writes, already ported as `Projectile::velocity`. Nothing here needs a
missile model, a locator, or any state this project does not already carry
per projectile - `age`, `position` and `velocity` are all it takes. Ported as
[`oag_raceplay::weapon_poses::missile_flare_anchors`](../../../../crates/raceplay/src/weapon_poses.rs),
which `RaceView::advance_projectile_flares` rides both instances off.

**Independently consistent with a description from play**,
asked before any of this was decompiled: the missile rotates with two
trails. That the two independent readings - instruction-level and from-play
- describe the same "rotating pair" rather than "two static points" or "a
flicker" is why this is at 80 rather than lower despite the residual gaps
below.

**What is not settled:**

- **The handedness of `right = cross(up, back)`.** Only cosmetic - it swaps
  which of the two visually-interchangeable anchors leads - but unread
  against a capture, so this project's own sign could be either way round
  from the original's.
- **What happens on a skipped-rebuild tick.** The `-0.99 < dot < 0.99` guard
  around the basis rebuild means the original reuses the *previous* tick's
  basis when the velocity direction is nearly parallel to it; this project's
  port recomputes fresh every tick (it carries no basis between them), which
  differs only in the rare case a missile's direction changes by more than
  ~8 degrees between two consecutive ticks relative to its own up axis.
- **No visual capture exists.** `race_ground_truth.rs` already records that
  no rendered frame has contained even a *rocket*; the Missile is in the same
  position. This reading is instruction-level plus a from-play description,
  not a frame-to-frame comparison.

## A real press: the launch and the first wall

PPSSPP v1.20.4, software renderer, USA disc, `time-trial-talons-venom-grid.ppst`, Talon's
Junction, Venom, Assegai. `scripts/psp-weapon-pair.py --press --probe missile missile` (the held
id written, `square` pressed 120 frames after GO, craft speed 106.21), twice, and the same without
`--press` (the fire bit set by hand), twice. A record is the state at an update's entry.

| | real press (2 runs) | fire bit set by hand (2 runs) |
| --- | ---: | ---: |
| `self+0x48`, km/h | 586.85, 586.85 | 202.70, 202.70 |
| first update's speed, u/s (`0.75 x launch / 3.6`) | 122.26 | 42.23 |
| first record with `+0x6c = 1` (update, age) | 71, 1.185 | 98, 1.635 |

Ours (`oag_weapons::projectile`, `weapon-after-go-matched.inputs`) bounces on the same wall during
the tick at age 1.200, from `(363.8, -33.9, -163.0)` against the original's `(361.4, -34.2,
-164.3)` at its first record after: one tick, about the distance our craft is behind at the press.
So the launch law above is what a player's shot does. A comparison that set the fire bit by hand
saw the original's burst some 25 updates late. Confidence **90** for the table (two boots-worth of
restarts of one state, one track, one craft). Not measured: an opponent's shot.

The first update flies at `0.75` of the launch velocity (the pose's rows carry the craft's display
scale); ours leaves unscaled for that one update, 0.7 unit. Not wired. The first update's position
read `4.87` ahead of the body's: that is the `record+0x20` anchor the press installs (a hand-set
bit started at the body's own position). Ours spawns at the hull's nose, about `4.7`.

## The bounce burst's frame

`Missile_Update`'s bounce arm hands `Psys_Spawn_q` a matrix built from the wall normal, not the
identity. With `n` the reflection impulse's direction (the wall normal on the side the missile came
from) and `Z` world `+Z`:

```text
if -0.99 < n.Z < 0.99:                 # branches at 0x0885af30 and 0x0885af48
    Zp = normalize(Z - n * (n.Z))
    rows = (n x Zp, n, Zp)             # X, Y, Z
    FUN_08a6b6b4(pi/3, rows, rows)     # 0x0885b020, 0x3f860a92: a turn about X
else:
    rows = (1,0,0), n, (0,0,1)
row 3 = the position after the push-off
```

So the burst's `+Y` is `n * cos(pi/3) - Zp * sin(pi/3)`. Read at `Psys_Spawn_q` on two restarts
(fire bit set by hand), rows `(-0.3804, 0.9248, 0)`, `(-0.9215, -0.3790, -0.0852)`,
`(-0.0788, -0.0324, 0.9964)`: rows 1 and 2 put `n` at `(-0.5289, -0.2175, 0.8203)`, the direction
of the velocity change across the bounce record. A real press gave `+Y = (-0.880, -0.474, -0.041)`
at its own wall point, the same law. Confidence **95** for the frame.

Wired (`oag_raceplay`, `missile_bounce_up`; `Projectile::bounce_normal` carries `n` in the unhashed
`orientation`, so `World` does not grow). Only `+Y` is passed on: the stage derives its own `X`. Before, the burst
played on world up and its capped streaks rose into the sky (topmost lit pixel row 3 of 272 at
press + 86 and + 90, against none above row 72 after; ours against ours, same pose). The Shuriken's
burst frame is unread.

**Cross-title:** Pure's `Missile_Update` turns its basis by `0x3f85f92d` (1.0467 rad) under the
same kind of guard ([weapon-effects.md](../psp-pure-usa/weapon-effects.md), 70, static): applies,
wired by the same code, not paired. HD (from Pulse PSP), 2048 and Omega (from HD): spawn matrices unread; the same
code leans their bursts, **inherited and unpaired**.

## The lock-on sight, and the lock flag's writer

By-catch of the same pass, chased to the end on its own page:
[lock-sight.md](lock-sight.md). In short - `BOOT.BIN` holds one contiguous run of
sight **widget** names at `0x08a79cd4`, nine of them over **three** models
(`missile_sight_1` ... `_4` all instance `missile_sight_outer.vex`), and
`HudSight_Update` (`0x0881dbcc`) both places them and **writes
`entity+0x860 & 1`** - the flag `Ship_FireHeldWeapon` gates the lock on. So the
lock is not instant: it needs `0.8` seconds of holding a target on screen.

The tone is `~ROCKLOCK`, one voice started once and switched between a seeking
and a locked variant by a parameter (`HudSight_UpdateTone`, `0x0881b34c`).

## A correction: `craft+0x1bc` is not a target

[weapon-fire.md](weapon-fire.md) reads `craft+0x1bc = -1` in `Weapon_FireRocket`
as `craft->target = -1`. **It is the held-weapon slot being emptied**, and `-1`
means "carrying nothing".

The evidence is two two-instruction functions that arm a pickup, writing a weapon
*id* to the same offset at the same base:

```text
0886e0f8: sw zero,0x1bc(a1)    ; WeaponPickup_ArmRocket  - id 0
0886e100: _sw zero,0x1c0(a1)

088685bc: li a0,0x1
088685c0: sw a0,0x1bc(a1)      ; WeaponPickup_ArmMissile - id 1
088685c8: _sw a0,0x1c0(a1)
```

and `Weapon_RequestFire` switching on `craft+0x1bc` to pick which bit to set.
`FUN_088629f8`, which resets a whole weapon record, sets both `+0x1bc` and
`+0x1c0` to `-1`.

**So the Missile's lock is not on the craft** at that offset - it is at
`entity+0x85c`, written by `Ship_AcquireLock`, and passed to the missile via
`craft+0x160`.

`+0x1c0` holds the same id and is *not* cleared on firing; the AI's grant path
reads it as "the last weapon this craft was given" to avoid handing out the same
one twice running. Note this is a **different base** from the `craft+0x1c0` flag
word [engine.md](engine.md) documents with eleven bits in use - a whole-word store
of `1` would clobber those - and the two must not be conflated.

## By-catch: the pickup grant, and it is `<Pickupodds>`

`WeaponPickup_Grant` (`0x08861d20`) is called from `Weapons_DispatchFire` on the
branch guarded by `craft+0x1c4`, right after a `WEAPONPICKUP` sound. It is the
call site [pickups.md](../../../gameplay/pickups.md) has recorded across three
passes as not existing.

**It walks `<Pickupodds>`, and that is measured rather than inferred.**
Confidence **92**. Two independent things say so:

1. `WeaponStats_ParsePickupOdds` (`0x0880e93c`) - the `<Pickupodds>` sub-parser,
   reached from `WeaponStats_Parse` after it matches the `Pickupodds` element and
   stores the class index to `+0x728` - writes every weight to
   `base + class*4 + weapon_base + attribute_offset`, and its thirteen
   `weapon_base` values are **exactly** the offsets the grant walks.
2. `WeaponStats_Parse`'s own tail sums those same thirteen offsets into `+0x4b8`,
   which is **the total the grant divides by**, and does it for four columns and
   four classes.

### The layout

Each weapon owns `0x40` bytes: four attributes `0x10` apart, each a four-float
array indexed by speed class. So a weight is
`stats + weapon_base + attribute*0x10 + class*4`.

| Attribute | Offset | | Weapon | Base | | Weapon | Base |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `ai` | `+0x00` | | Bomb | `0x178` | | Quake | `0x2b8` |
| `human` | `+0x10` | | Rocket | `0x1b8` | | Turbo | `0x2f8` |
| `front` | `+0x20` | | Cannon | `0x1f8` | | Shield | `0x338` |
| `back` | `+0x30` | | Mine | `0x238` | | Plasma | `0x378` |
| | | | Missile | `0x278` | | Autopilot | `0x3b8` |
| | | | LeachBeam | `0x3f8` | | Repulser | `0x438` |
| | | | Shuriken | `0x478` | | *totals* | `0x4b8` |

The four precomputed totals sit at `0x4b8`, `0x4c8`, `0x4d8`, `0x4e8` - one per
attribute column, each again a four-float array by class. `DAT_08b31040` is the
live speed class throughout this subsystem, the same global `Missile_SpeedNow`
indexes its four class speeds with.

### The draw, and which branch is whose

```c
roll = rand() % total;
// then a cumulative walk, first weight over the roll wins
```

`craft+0x23c` selects between two paths, and **the naming matters because the
obvious reading is backwards**. One path reads the `ai` column flat; the other
reads `human` and adds a race-position blend:

```c
t = (place - 1) / ship_count;
weight = human + back * t + front * (1 - t);
```

So the path that consults `front`/`back` is the **human's**, not the AI's - the
column it starts from is `human`. `t` is `0` for the leader, who therefore gets
`front` added, and approaches `1` for the tail, who gets `back`. The shipped
Venom table makes the intent plain: Shield authors `front="2" back="0"` and Turbo
`back="2" front="0"`, so a player in front is likelier to draw a Shield and a
player at the back likelier to draw a Turbo. **The pickup draw rubber-bands, and
it rubber-bands the player rather than the field.**

Confidence 92 on the arithmetic, 85 on `craft+0x23c != 0` meaning "human" - that
rests on the column names rather than on a read of the writer.

Both paths also refuse to hand out the same weapon twice running, comparing
against the last one at `craft+0x230` (which is `weapon_record+0x1c0`, the
second copy of the held id described above) and looping until they draw
something else.

### What this retires

Three rows of [pickups.md](../../../gameplay/pickups.md)'s recovered-versus-ours
table were **ours** on the grounds that no grant existed to read:

- that a pad crossing grants anything at all;
- the weighted draw;
- the inventory being one slot.

All three are recovered now. **The implementation in `oag_weapons::pickup` was
not changed in the same pass** - matching the original means adding the
front/back blend, the no-repeat rule and the `ai`-versus-`human` split, and that
moves the world hash for a reason that has nothing to do with the Missile.

## What is still ours

Short, and each is labelled where it lives:

- **The launch offset.** The spawn point is pushed out to the nose by the hull's
  own extent; the original spawns at the craft's pose.
- **A slot index where the original keeps a pointer**, so the target survives
  being inside a `Copy` world snapshot.
- **The slot's lifetime.** `MAX_FLIGHT_SECONDS` is a safety net no Missile reaches: its
  own 3.0 s ends it first.
- **Wall versus floor as a geometric test.** Inherited from the Rocket's model;
  this engine's raycaster returns no collision code, so `WALL_FACING` and
  `RIDEABLE_COS` stand in for one. See `crates/weapons/src/projectile.rs`.
- **Not firing at all when nothing locks.** The original's behaviour on an
  unlocked press has not been read.
- **The pending-hit condition of the lock**, dropped for the reason above.

## 2026-09-30: `MISSILEEXPSHIP` and the fuse cue are both triggered (pulse-weapon-audio lane)

`MissilePool_Update` (`0x08869588`) read whole, confidence 88. Its teardown
(destroy bit `4` set) plays exactly one cue off the round's flags on the round's
own emitter (`+0x64`), its radius (`+0x38`) written to `0x44160000` = **600.0**
first: `MISSILEEXPWALL` when bit `0x10` is set, **`MISSILEEXPSHIP` when bit
`0x20` is** (pointer cell `0x08a7c93c`, the `lw` at `0x08869af8`); neither on a
round that ended with neither bit. So `MISSILEEXPSHIP` fires on a craft hit and
nowhere else; the earlier "no call site found" was a search that did not follow
the pointer cell.

**The fuse ending plays a cue too, and it is not silent.** The pool's second
pass tests `3.0 < age` on a live round and, before setting the destroy bit,
plays the cue at pointer cell `0x08a7c950` on the round's emitter (radius 600.0)
- and that cell holds **`SHURIKENEXPL`** (string `0x08a7c940`), a real cue in
`weapons.bnk` (cue 32). The by-catch above was right that this is a copy-paste in
the original; it was wrong to leave it unwired, since what plays is the disc's
own data. Wired as `Cue::MissileExpire`; that it is an authors' slip is inference,
not scored. Both endings are pinned by
`race::tests::cue_endings`.

## 2026-11-11: the Missile on an 85 degree bank (weapon-bank-follow)

Captured with `scripts/psp-projectile-sweeps.py` on Moa Therma White's banked helix (spline sample
1416, the original's Autopilot flying the craft at 139 units/s, no target in a Time Trial), 180
updates to its own fuse; a second shot from a parked craft on Talon's Junction. The account of the
whole lane is on [rocket-visuals.md](rocket-visuals.md#2026-11-11-code-4-is-the-collision-cage-and-what-a-bank-does-to-every-flyer-weapon-bank-follow).

- **Code `4` is the collision cage, not a craft test.** This page's "the second query's craft
  reading" (55) is withdrawn: `FUN_08831948` is `Cage_QuerySweepEnd`, the cage test on the segment's
  end. The Missile's probe treats `4` as it treats `0`: nothing, no ride and no fall (live at
  updates 122 and 170, each followed by a mesh-wall bounce on the sweep). Its travel sweep takes
  `4` as the end: `flags |= 0x14` with **no bounce and no count** (`Missile_Update`, the first
  arm of the sweep's switch), where `0` bounces while `++self+0x6c < 5`. That cell is decompile
  only, confidence **84**: no capture's sweep returned `4`.
- **The fall is world `-Y`**: `*(self + 0xb4) -= dt * 50.0`, the velocity's own `y`, read on the
  probe's `0x7f` arm and seen live: over the first two updates the velocity's `y` goes 1.979,
  1.13, 0.311 (steps of `50 dt`) with `x` and `z` unchanged. Confidence **92**. It was "not
  separately read" on `projectile-floor.md`.
- **Those first two misses are the craft's own box.** Each probe's mesh raycast hit a box
  (kind `3`, collider 149) 1.3 below its start, which `Collision_SweepSegment` reports as
  nothing. From the parked craft the first three probes did the same (collider 196), from starts
  0.71, 1.42 and 2.13 ahead of the body, and the fourth, from 2.84, found the floor.
- **The probe's floor arm is the Rocket's steer, not a parallel turn.** `surface = normal; next =
  hit + surface * g_ride_height; velocity = (next - prev) / dt`, normalised, scaled to the ramp
  speed, `next = prev + velocity * dt`: the same lines as `Rocket_Update`'s. This engine turns a
  Missile's velocity parallel to the floor and sits it on the ride point. One update of ours from
  each of the original's states is off by 0.05 to 0.5 unit (mean 0.08 over updates 3 to 60, 0.10
  over 63 to 179, where the speed is the class's 222.22 on both sides, so it is not only the ramp's
  one-update age offset); the wall bounce at update 67 agrees to 0.000. Confidence **84** for the
  read; the error was not split between the arm and the unguided steer.
- `self+0x50` is the age the ramp reads and `self+0x48` the launch km/h (202.70 on this shot,
  which is `0.75 * 3.6 + 200`: the zero-vector fallback, as a hand-set fire bit or a parked craft
  gives; see [A real press](#a-real-press-the-launch-and-the-first-wall)).
- The carried normal at launch is the track's up at the craft's located point (within 0.04 degrees
  of the nearest spline sample's `-down`), not the craft's up (0.22 degrees off here, 5.24 on
  Outpost 7's ramp for the Rocket).

**Wired 2026-11-12** (`pulse-floor-arms`, Pulse and Pure): the probe's floor arm steers to the ride
point (`projectile/flight.rs`, `FloorArms::SteerToRidePoint`); unit-tested on a flat floor, not against
the per-update states (not kept). The sweep floor arm only moves, as before.

**Cross-title:** as the linked section (Pure and HD run no cage; the Missile's own arms are I:Pulse).

## 2026-12-16: the endings, run

On PPSSPP, the USA disc, Talon's Junction, Venom, a Time Trial, a real press of the fire button. A breakpoint at
`0x08869898` (`MissilePool_Update`'s teardown pass) read the round each update. A round's fields: flags `+0x3c`
(`0x1` local, `0x4` ending, `0x8` set on every live round here, `0x10` wall, `0x20` craft), age `+0x50`, wall count
`+0x6c`, this update's end `+0xa0`, velocity `+0xb0`, start `+0xc0`, target `+0xe0`.

**Walls (95), five runs.** The velocity was turned across the track at launch, so the round ran between the two barriers:

| Wall | Count `+0x6c` | Flags | |
| --- | ---: | --- | --- |
| 1 to 4 | 1, 2, 3, 4 | `0x9` | flies on |
| 5 | 5 | `0x1d` | `0x14` raised, at age 0.97 to 0.98 s |

The teardown then plays `MISSILEEXPWALL` (cell `0x08a7c928`, return address `0x08869ab0`). It spends nothing (90): the
damage `0x08869054` and the push `0x08868ea4` are called from `MissilePool_TestCraftHits` and
`MissilePool_DestroyRemote_q` alone. The player's pending damage and push stayed 0 in every run, which is weak by itself:
the craft was far off.

**Laid charges (93).** `MissilePool_TestLaidCharges` (`0x08869bd0`) walks every live Mine and then every live Bomb, whoever
laid them, with that weapon's `trigger_radius` (the Mine's `stats+0x100`, 3.0; the Bomb's `stats+0xe0`, 6.0). A charge was
moved to a chosen place before the test:

| Charge | Placed | The charge | The Missile | Cue | Runs | Stores |
| --- | --- | --- | --- | --- | ---: | --- |
| Mine, reached | 2.90 from the end | goes off | ends, flags `0xd` | `MINEEXPL` | 2 | `0x08869d68` |
| Mine, passed | 3.03 and 3.07 from the end, under 3.0 off the line | goes off | ends | `MINEEXPL` | 2 | `0x08869f5c`, `0x08869f80` |
| Bomb, reached | 5.90 from the end | goes off | ends, flags `0xd` | `BOMBEXPL` | 2 | `0x0886a110`, `0x0886a14c` |
| Bomb, passed | 6.03 from the end, under 6.0 off the line | goes off | **flies on**, flags `0x9` | `BOMBEXPL` | 1 | `0x0886a350`, `0x0886a37c` |

The Missile plays no cue of its own in any of them: its flags hold neither `0x10` nor `0x20`. **The charge spends no blast
(88)**: its teardown in `MinePool_Update` calls only `Mine_SpawnExplosion`, and `Bomb_Detonate` only its visual and
`BOMBEXPL`. A Mine's and a Bomb's blast live in their craft triggers, `Mine_SweepCraftTrigger` and `Bomb_UpdateTrigger`.
With the craft 5 to 8 units from the charge, its pending damage and push read 0 at the charge's cue.

The PSP EU executable holds the same instructions at `0x0885a7a4` (`Missile_Update`), `0x088693e4` (the pool) and
`0x08869a2c` (the laid charges).

**Wired** as `oag_title::weapons::MissileEndings::PULSE`; the PS2 runs the same title data. The collision cage raises the
same `0x14` without a count, so it plays `MISSILEEXPWALL` too (decompile only, 80: no capture has produced a Missile's
code `4`).

**Not modelled:** the test also runs for a round that a wall or a craft ended in the same update, so a charge beside that
wall goes off as well (80, read). Here a round that has ended sweeps nothing. The same holds for HD, 2048 and Omega.
