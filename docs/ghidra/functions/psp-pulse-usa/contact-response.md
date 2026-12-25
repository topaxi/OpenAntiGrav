# The contact response: where the friction coefficient comes from

Functions in `PSP_GAME/SYSDIR/BOOT.BIN` (Pulse PSP, UCUS-98712), image base
`0x08804000`. **The names here are applied**, from [names.tsv](names.tsv).

[rigid-body.md](rigid-body.md#the-contact-response-and-the-friction-law-the-force-balance-was-missing)
reads `Body_ResolveContact` (`0x0884e968`) and establishes the *shape* of the
response: a normal impulse plus a tangential impulse `-contact->friction * vt`
which, because `invMass == 1`, is a flat multiplicative loss on the tangential
velocity every frame a contact exists. It leaves one question open, and calls it
the critical one:

> What a reimplementation needs, in order: the writer of `contact+0x34` [...]

**That writer is `Collision_AddContact` (`0x08816864`), and the coefficient it
produces for a craft against a wall is `0.035`.** Both inputs are literals in the
binary, so the number is a *prediction*, not a fit - and
[force-balance-ground-truth.md](../../../physics/force-balance-ground-truth.md)'s
capture confirms it one-sidedly.

## `Collision_AddContact` fills `contact+0x34` by averaging the two colliders

The tail of the function, at `0x08816a14`-`0x08816a70`:

```text
08816a14  lw    a0,0x60(s2)      ; colliderA->ownerId  -> contact+0x24
08816a20  lw    a0,0x60(s3)      ; colliderB->ownerId  -> contact+0x2c
08816a28  lwc1  f13,0x64(s2)     ; colliderA->friction
08816a2c  c.lt.s f13,f12         ; f12 == 0.0
08816a34  bc1t  0x08816a54       ; A negative -> result 0.0
08816a3c  lwc1  f12,0x64(s3)     ; colliderB->friction
08816a44  c.lt.s f12,f13         ; f13 == 0.0 here
08816a4c  bc1fl 0x08816a5c       ; B not negative -> average the two
08816a54  b     0x08816a70       ; (either negative)
08816a58  _mtc1 zero,f12         ;   result 0.0
08816a5c  lwc1  f13,0x64(s3)
08816a60  lui   a0,0x3f00        ; 0.5
08816a64  add.s f12,f12,f13
08816a6c  mul.s f12,f12,f14      ; (fA + fB) * 0.5
08816a70  swc1  f12,0x34(s0)     ; -> contact+0x34
```

So `contact->friction = (A + B) * 0.5`, **forced to zero if either side is
negative**. Confidence **90**: nine instructions, no VFPU, no branch not shown.

`s2` is the mesh collider (the one carrying the sweep-and-prune index, the
vertices and the triangle indices) and `s3` is the box collider - the ship. Both
contribute.

**This is the rule [collision.md](collision.md) already records, and it was
recorded against the wrong field.** That page calls `collider+0x64` *restitution*
and describes exactly this averaging-with-a-negative-sentinel combination. The
combination rule is right; the field's identity was not. `Body_ResolveContact`
takes its restitution from `body+0x388` and uses the combined `collider+0x64`
**only** to scale the tangential relative velocity. The `-1.0` is still a
sentinel, and it still means "the response ignores this surface" - it just means
frictionless rather than non-bouncing.

## The two literals

| Collider | `+0x64` | Written by | Literal |
| --- | ---: | --- | --- |
| `Wall Collision` | `0.05` | `CollisionNode_ParseChunks` `0x08934c48` | `0x3d4ccccd` in `f22` |
| `Floor`, `Mag Floor`, `Reset` | `-1.0` | `CollisionNode_ParseChunks` `0x08934c04`/`0x08934c84` | `0xbf800000` in `f20`, set at `0x08934ad8` |
| the craft's box | `0.02` | `Ship_SetColliderFriction` `0x0884da7c`, from the ship-entity constructor `0x08840c74` | `0x3ca3d70a`, loaded at `0x088414e4` |

`Ship_SetColliderFriction` is eleven instructions: it writes `entity+0x390` and
then the same float into `collider+0x64` of whichever of the entity's two
colliders (`+0x3ac` or `+0x3bc`) the mode word at `+0x3a0` selects. Confidence
**85**; the name carries `Ship_` because the ship-entity constructor is its only
caller.

The constructor has a second branch that passes `0.0` instead
(`0x08841500`), taken when a global byte at `0x08ab07e3` is clear **and** the
entity's class word at `*(sp+0x1ac) + 0xb8` reads `6`. Which class that is has not
been read, so the `0.0` branch is recorded and not modelled. Confidence **80**
on the branch structure, **50** on it never applying to a racing craft - the
trace is what says a racing craft takes the `0.02` branch.

**So a craft against a wall gets `contact->friction = (0.05 + 0.02) / 2 = 0.035`,
and against a floor, a magstrip or a reset volume it gets `0.0`.** The zero is
why the standing start reads `speed / |velocity| == 1.0000` for its first
sixty-one ticks while sitting on the track: the only surface with friction is a
wall.

## `contact+0x10` is a unit normal, and `contact+0x30` is the penetration depth

Both matter, because the resolver's `j`, its denominator and its tangential split
all assume `|n| == 1`, and none of that is tested by the speed measurement below.

`Collision_AddContact` builds a contact only when the box sample point is
**behind** the triangle plane by less than `2.0`:

```text
088168e4  vdot.t S220,C200,C210   ; d = dot(normal, samplePoint - v0)
08816918  c.lt.s f22,f13          ; f13 == 0.0
08816920  bc1f  0x08816a7c        ;   d >= 0  -> no contact
08816930  c.le.s f22,f12          ; f12 == -2.0
08816938  bc1t  0x08816a7c        ;   d <= -2 -> no contact
```

and then `contact+0x30 = -d`, the depth, at `0x08816a08` (the `f20` alternative
in that `bc1fl` needs `d < -5.0` and is therefore dead). The resolver's
`Body_Translate(body, n * contact+0x30)` pushes the body toward the plane's front
face, which is the side the normal points at and the side the ship is not on.

The normal itself is the third out-parameter of `Collision_SegmentTriangle`
(`0x08818bdc`), and that function normalises it before storing:

```text
08818c68  vdot.t S001,C330,C330
08818c6c  vrsq.s S000,S001        ; 1 / |N|
08818c8c  vscl.t C330,C330,S000   ; N /= |N|
08818d48  sv.q   C330,0x0(t3)     ; third out-param
```

Confidence **90**. The other two out-parameters are the intersection point
(`t2`) and the normalised plane distance of the segment start (`t1`).

## `Body_RecordContact` (`0x0884dbf4`) is a record, not physics

The third call `Body_ResolveContact` makes, which
[rigid-body.md](rigid-body.md) leaves unread, appends to a per-body ring of eight
`0x40`-byte slots: the impulse at `body + 0x190 + n*0x40`, the contact point at
`+0x180`, the friction at `+0x1a0`, `contact+0x20` at `+0x1a4`, zero at `+0x170`,
with the count at `body+0x370` and a hard `n < 8` reject. `Body_StepWorld`
(`0x0884f70c`) zeroes `body+0x370` once per frame at `0x0884ff54`, before the
per-body update callback runs.

**The consumer is the ship entity, not the physics step.** `FUN_088418e0` loads
`body+0x370` at `0x088423ac` as a loop bound and walks `body + 0x170 + n*0x40`
from `0x0884242c`, taking `vdot.t S220,C200,C200` on the impulse slot at `+0x20`
of each record - a squared-magnitude test against literals `0.7`, `0.0125` and
`10000.0`. That is the gameplay reaction to a hit (which is where
`Ship_ApplyCollisionImpulse`'s pending vector at `entity->0x4c + 0x110` comes
from, and what the damage and audio paths need), and **nothing in the loop writes
a velocity back**.

So the ring is an **observation buffer**, and the friction impulse is applied
exactly once - inline, in `Body_ResolveContact`. Confidence **85** on the
structure, and the measurement forbids the alternative independently: a second
application would make the per-frame loss `1 - 0.965² = 6.88 %`, where the
capture never exceeds `5.21 %` and settles at `3.56 %`.

## Frame order, from `Body_StepWorld` (`0x0884f70c`)

Worth writing down, because the whole force-balance investigation turned on
*when* the velocity is touched relative to when the trace samples it:

1. Per body: a swept move through `Collision_RaycastWorld` and `Body_SetPosition`
   (`0x0884d840`).
2. Per body: the vtable `+0x78` callback.
3. Per body: `body+0x370 = 0`, then the vtable `+0x70` callback - **this is where
   `Ship_UpdateCraft` runs and the force accumulators are filled**.
4. Per body: `Body_Integrate(body, subSteps, dt)`, then `0x0884e478`. **`body+0x398`
   is written here**, as `|velocity|`.
5. Broadphase and narrowphase (`0x088159c0`), producing up to 128 contacts.
6. Per contact: `Body_ResolveContact` (one body) or `0x0884ef30` (two bodies).

Step 6 runs *after* step 4 and there is no second integration, so the velocity a
craft carries into the next frame's step 3 is the post-contact one while
`body+0x398` still holds the pre-contact magnitude. That is exactly the
`speed / |velocity|` ratio the capture records, and it is a **direct read of the
per-frame contact loss** with nothing else in it. Confidence **88**.

## What the trace says, and why it is a one-sided test

With `n` the wall normal, `e = 0.4` and `D` the resolver's denominator, one
contact leaves

```text
|v'|^2 = vn^2 * (1 - (1 + e)/D)^2 + (1 - f)^2 * |vt|^2
```

The tangential factor is fixed at `1 - f = 0.965`. The normal factor is smaller
than that for any `D` above about `0.7`, so **moving speed out of the tangent and
into the normal can only increase the total loss**. The per-frame loss therefore
has `f` as a hard *floor*, approached from above as the motion becomes purely
tangential - never crossed.

`data/traces/talons-junction-standing-start.csv`, from the tick the craft meets
the wall:

| Tick | `1 - \|v\| / speed` |
| ---: | ---: |
| 66 | `5.21 %` |
| 67 | `4.03 %` |
| 70 | `3.885 %` |
| 90 | `3.797 %` |
| 150 | `3.636 %` |
| 200 | `3.577 %` |
| 295 | `3.560 %` |

Monotone after the impact transient, and **above `3.5 %` on every one of the 230
contact ticks**, converging on it. A friction of `0.036` is falsified outright by
tick 295 alone; a friction of `0.03` would leave a `0.5 %` gap that never closes.
The prediction `0.035` is the only value in that neighbourhood the data admits,
and it was read out of two literals before the trace was consulted.

### Re-measured 2026-07-29, on an independent capture

The recording above was lost with the rest of `data/traces/` and has been retaken
from `verification/scenarios/standing-start.inputs`. **It is not the same run**:
the craft meets the wall at tick **186** rather than 66, and does so at 119
units/s rather than 54. What it does to the prediction:

| | 2026-07-28 | 2026-07-29 |
| --- | ---: | ---: |
| Contact ticks | 230 | 114 |
| Loss on the impact tick | `5.21 %` | `3.835 %` |
| Loss at the end of the run | `3.560 %` | `3.633 %` |
| **Minimum loss anywhere in contact** | above `3.5 %` | **`3.534 %`**, at 104 units/s |
| Contact ticks above 5 units/s below the `0.035` floor | - | **0 of 114** |

The floor holds on data that did not exist when it was predicted, from a
different impact at twice the speed. The launch half of the same capture
reproduces the other leg too - see
[force-balance-ground-truth.md](../../../physics/force-balance-ground-truth.md).

**One condition on any future use of this test, learned the hard way.** It is
only a friction measurement while the craft is *moving*. Below a few units per
second the normal impulse dominates the ratio and restitution can push
`|velocity|` **above** `speed`, giving a negative "loss"; the whole-lap capture
of the same day has ticks reading `-380 %` for that reason, on a craft wedged at
0.15 units/s. Restrict the test to contact ticks at speed, as the last row above
does.

Confidence **90** for the whole chain: the combination rule is nine plain
instructions, the two constants are single literals on branch-free paths, the
resolver is read at 88, and the measurement is one-sided rather than a best fit.

## The angular half, read at instruction level

`Body_ResolveContact`'s denominator and `Body_ApplyImpulseAtPoint`'s angular
term were both named-but-unread until this pass. Written out, with `r` the lever
arm `contact+0x00 - body+0x30`:

```text
v_p  = body+0x140 + cross(r, M(body+0x00..0x30) * body+0x150)   ; 0884ea98
vn   = dot(v_p, n)                                             ; 0884eb50
D    = body+0x378 + dot(n, cross(M(body+0x40..0x70) * cross(r, n), r))
j    = -(1 + body+0x388) * vn / D          ; and D == 0 returns, touching nothing
p    = j*n            unless contact+0x34 > 0 and v_p - n*vn != 0,
p    = j*n - contact+0x34 * (v_p - n*vn)   in which case
Body_ApplyImpulseAtPoint(body, contact, p)
Body_Translate(body, n * contact+0x30)
Body_RecordContact(body, contact, p, contact+0x20)
```

and the applier is

```text
body+0x140 += p * body+0x378                                   ; 0884d6d0
body+0x160 -= body+0x394 * (M(body+0xc0..0xf0) * cross(r, p))   ; 0884d7c8
body+0x150  = M(body+0x80..0xb0) * body+0x160                   ; 0884d824
```

Two things fall out that a textbook solver would not do.

### `body+0x394` is `0.1`, and only the *application* is scaled by it

The field has exactly one writer in the whole image - `0x08841520` in the
ship-entity constructor `0x08840c74`, storing `0x3dcccccd` - and exactly one
reader, `0x0884d768` in `Body_ApplyImpulseAtPoint`. Both arms of the
friction-branch above the store converge on it, so a racing craft always gets it.
Confidence **90**.

The denominator `D` contains the *full* angular compliance, so `j` is solved as
though all of the resulting spin were going to be applied, and then a tenth of it
is. The net effect is a contact that is **soft in translation** (`D` reaches
three times `invMass` on a corner lever, so `j` is a third of what a point-mass
solve would give) **and very stiff in rotation**. Applying either half without
the other is worse than applying neither: the denominator alone under-bounces
without stabilising, and the angular term alone spins the craft out on contact.

### The denominator applies a body-space tensor to a world-space vector

`0x0884ebc0`-`0x0884ebe8` loads the matrix at `body+0x40..0x70` and transforms
`cross(r, n)` with it. Both `r` and `n` are world-space, and `body+0x40` is
unambiguously the **body-space** inverse inertia:
[rigid-body.md](rigid-body.md#answered-body_setboxinertia-0x0884e1ac-writes-body0x40)
establishes that `Body_SetBoxInertia` writes it from the hull box's own
dimensions and that nothing recomputes it, while the *world* copy the integrator
derives every sub-step lives at `body+0x80` and is exactly what
`Body_ApplyImpulseAtPoint` reads three instructions from the end. So the rotation
into the body frame is skipped here and only here.

`I` is `(15.6, 21.6, 15.6)`, so on a pitched or rolled craft the two forms differ
by up to 38 % - a real difference rather than a rounding one. `crates/physics`
reproduces the literal reading and says so, because writing the textbook form
instead would make the crate disagree with the disassembly on no evidence at all.
Confidence **88** on the field identification, **90** on the instructions.

### Nothing on this path arms the collision stun

`Ship_ApplyCollisionImpulse` (`0x0883f274`) is the only `craft+0x290 += 0.5` in
the image and it is gated on a **pending impulse vector** at
`entity->0x4c + 0x110` being non-zero, which it zeroes on the way out. Nothing in
the contact path writes that vector: `Body_ResolveContact` ends with
`Body_RecordContact`, and the only consumer of that ring - `FUN_088418e0` - reads
the same per-contact impulse magnitude into three separate reactions (below) and
writes no impulse anywhere.

The captures agree, and they are the stronger leg:
`data/traces/talons-junction-time-trial-lap.csv` is 3,146 ticks (not a complete
lap despite the name - it stalls and reverses somewhere in it, see
`docs/tools/oag-trace.md`) with `4.8 %` of them in wall contact, and
`stun_timer` reads `0.0` on **every tick**; `data/traces/talons-junction-standing-start.csv`
adds 300 more, 230 of them one continuous scrape, also `0.0` throughout. So the
stun belongs to being hit by something - a rival, a weapon - and not to
touching the track.
`crates/physics` used to arm it from the wall constraint and no longer does; see
`crates/physics/src/wall.rs`'s `STUN_PER_CONTACT`. Confidence **88**.

### `FUN_088418e0`'s contact loop drives three separate reactions, and one of them **is** a particle

**Read in full this pass**, prompted by planning the collision-spark visual
effect (`oag_fx::sparks`) and finding no prior page said what actually
consumes a hit. The earlier phrase above - "computes camera and audio
amplitudes" - turns out to conflate two of these three, one of them wrongly;
corrected here rather than silently. A later pass (below) found the actual
spark trigger sitting inside reaction #1, which this page had mislabelled
"camera shake" - so the "one candidate left for a visual spark trigger"
paragraph that used to close this section is retired; see
[`ShipCollisionFx_Trigger`](#shipcollisionfx_trigger-0x089246b4-is-the-actual-spark-spawn-function)
below.

For each record in the contact ring (`body + 0x170 + n*0x40`, `n < body+0x370`),
the loop computes `|p|` - the impulse magnitude `Body_RecordContact` stored -
and feeds it, scaled three separate ways, to three reactions. **The scaling
for reaction #1 is a clamp, and this took two passes to get right** - see the
correction below the list, which replaces an earlier wrong reading of what
`Ship_DispatchCollisionFx` actually receives.

1. **`Ship_DispatchCollisionFx` (`0x0883de90`)**, called as
   `Ship_DispatchCollisionFx(fVar21, param_2, piVar17)` where **`fVar21 =
   min(|p| * 0.0125, 1.0)`** - clamped, not raw - only when a squared distance
   to a stored world position (`DAT_08ab10b0 + 0x70`, read as a camera-ish
   anchor) is in `(0, 10000)` - i.e. gated by proximity. **Decompiled in
   full.** It finds the nearest of up to 10 `Ship Collision Fx` (`0x3d0`)
   instances attached to the craft (`param_2 + 0xc80` list, distance to the
   hit point at `param_3+0x10`), then unconditionally calls
   `ShipCollisionFx_Trigger(fVar21, thatInstance, 0, depth > 0.0)` - **this is
   the spark spawn**, not a camera effect.
   **Correction (2026-09-03): the second call is the camera shake, not an
   audio cue - the "retracted" note below stood on an unread function and was
   wrong.** Reading the PS2 binary's collision-response path for an unrelated
   question (`docs/ghidra/functions/ps2-pulse-eu/collision-shake.md`) turned
   up its own `Camera_ArmShake`, structurally identical to this call and its
   callee, which is what prompted decompiling `Camera_ArmShake` (`0x08878750`
   here) in full for the first time. It is `Camera_ArmShake(float magnitude,
   float duration, int camera, int mode)`: four stores (magnitude, duration, duration's
   reciprocal, mode), a keyframed falloff-table reset with precomputed lerp
   factors, and a call to a `[0.2, 0.8]` range randomiser for a phase offset -
   the same shape, and the same two literals, as the PS2's arm function.
   `Camera_SubmitScene` (`0x08878874`, right after it) reads exactly those
   fields at its own start, decaying a two-oscillator shake every frame it's
   called - unremarked until now because nothing on this page had read
   `Camera_SubmitScene`'s own body either. **Correction (2026-09-03, same
   day): it is not an eye offset.** A closer read for
   [`collision-shake.md`](../ps2-pulse-eu/collision-shake.md) on the PS2
   binary found its counterpart (`FUN_0025cbb0`/`FUN_0025ca48`) building a
   Rodrigues axis-angle rotation matrix and `vmmul_t`-ing it into the
   camera's own basis rows - not adding into a position. The PSP side's
   `func_0x002676b4` (`0x08a6b6b4`) and `func_0x00267820` (`0x08a6b820`) do
   the identical thing: build a rotation matrix (`vcos_s`/`vsin_s` off a
   fixed-point-wrapped angle) and `vmmul_t` it into a 4x3 block read from the
   call site, preserving the block's own `[3]`/`[7]`/`[0xb]` w-components.
   Both binaries agree independently: the shake perturbs the camera's
   *orientation*, not its eye position. See `collision-shake.md` for the
   full accounting, including the exact three-key falloff envelope and the
   confirmed `DAT_08ab0dfc = 0.3` / `DAT_08ab0e00 = 0.6` scale constants
   (read directly from `.data`, identical bytes to the PS2's own
   `DAT_0027e8dc`/`DAT_0027e8e0`). So: ~~if the
   reacting craft is the local player (`FUN_0883e64c(param_2) == 1`), it
   separately plays an audio cue via `FUN_08878750(fVar21 * DAT_08ab0dfc,
   ...)` - `fVar21` scaled *again* by a second, still-unread constant, one of
   two sound variants depending on whether the hit point is in front of or
   behind the craft. Nothing in this function's body calls a camera API; the
   "camera shake" reading this page previously carried was a guess from the
   `0.0125` scale alone and is **retracted**.~~ Corrected: gated on the same
   local-player check, `Ship_DispatchCollisionFx` calls
   `Camera_ArmShake(fVar21 * DAT_08ab0dfc, DAT_08ab0e00, DAT_08ab10b0, mode)`
   - the third argument is the same `DAT_08ab10b0` this entry's own proximity
   gate reads `+0x70` of two paragraphs up, closing that loop: it is the
   camera object, not merely "a camera-ish anchor". `mode` is `3` when the hit
   point is ahead of the craft (a dot product against forward) and `1`
   otherwise, the same two-way branch this page previously read as "two sound
   variants". No sound call exists anywhere in `Camera_ArmShake`'s body.
   Confidence **90** on the control flow (nearest-instance search,
   unconditional spark dispatch, gated shake arm) - raised from 80 now that
   the second call is decompiled rather than assumed; **88** on
   `Camera_ArmShake` itself, matched field-for-field against the PS2 binary's
   independently-recovered counterpart.
2. **Hull damage**, `FUN_088439ac(|p| * 0.05 * 0.7, param_2, hitSide, 0, 0)`.
   **Decompiled in full this pass.** It decrements the ship's shield/energy
   (`FUN_0883e6f4(shield - amount, ...)`), accumulates per-kind telemetry
   buckets keyed by the fourth argument (weapon/collision type, `0` here),
   triggers a death-state transition (`FUN_08844100(param_2, 4)`) when the
   result reaches zero, and plays a sound cue on death. This is **not** camera
   or audio amplitude as the earlier phrase read - it is the collision damage
   path, the gameplay-facing twin of the recovered `0.05`/`0.7` scrape-friction
   pair documented above. Gated on the per-contact scalar at
   `record + 0x1a0` (the friction field `Body_RecordContact` stores) being
   positive, and on a per-frame arm check (`FUN_0883e64c(param_2) == 1`).
   **The friction gate read at instruction level, 2026-09-29:** `lwc1
   f12,0x30(s0)` at `0x08842648` (the loop's `s0` is `body + 0x170 + n*0x40`,
   so this is `record + 0x1a0`), `c.le.s f12,f20` against `0.0`, and `bc1t
   0x088426e8` past the `Ship_Damage` call at `0x088426ac`. A contact against a
   `Floor`, `MagFloor` or `Reset` collider carries the `-1.0` sentinel and so
   combines to `0.0`: **those contacts never damage** (confidence **90**). The
   same loop's tail (`0x088426e8`-`0x08842728`) looks the record's mesh collider
   up and calls `FUN_08844100(craft, 3)` when its surface type is `2`, a `Reset`
   contact. See [collision.md](collision.md#every-mesh-surface-reaches-the-hull-narrowphase-2026-09-29).
   Confidence **80**: an unambiguous, branch-clear decompile, but a single
   static reading with no runtime trace corroborating it. Left as
   `FUN_088439ac` for now rather than renamed - see the open thread on
   `HANDOVER.md` for the rename-and-document follow-up this confidence level
   would otherwise call for.
3. **Shield hit flash**, a sibling branch taken *instead of* #2 when a linked
   shield entity exists and its flag `0x10` (at `entity + 0x1b8`) is set:
   `FUN_0885eb04(shieldEntity)`. **Decompiled in full**: six instructions that
   write a stored world-space hit position (`DAT_08b3bf50`, presumably set
   just before the call) and a literal `1.1` into fields on the shield entity
   - a hit-position-and-duration arm for the separately-scoped, still
   unimplemented "Shield hit response" (`docs/overview/roadmap.md`, M5), not a
   hull spark. Confidence **75**. A craft-to-craft record takes this branch too: see
   [the 2026-11-11 section](#a-craft-to-craft-contact-bulges-a-running-shields-shell-2026-11-11-shield-craft-hit).

Also written on this pass: the same loop arms flag bits `0x20` and
`0x400020` on `craft + 0x860` right after reaction #2, whenever the damage
gate fires. A later pass in this same session found the actual spark trigger
(reaction #1, above) instead, so these flag bits are no longer read as the
spark candidate; their consumer is still unlocated and still unimportant to
the spark question. Left as an open, low-priority thread rather than chased
further.

**What `damaged` is, read at instruction level 2026-10-02.** `Ship_DispatchCollisionFx`
computes its fourth argument as `lwc1 f12,0x30(s1)` (`0x0883df38`), `c.le.s f12,0.0`,
`bc1fl` -> `a2 = 1`: **the contact record's combined friction is positive**. `s1` is
the record (`body + 0x170 + n*0x40`), so this is `record + 0x1a0`, the very field
the hull-damage gate tests at `0x08842648`. So `WO_SHIP_COLL_SPARK_NODAMAGE` is the
spark of a contact that cannot damage: a `Floor` or `MagFloor` collider (the `-1.0`
friction sentinel). Confidence **93** on the predicate (**94** with the second circuit), **seen live 2026-12-15**
([the section below](#a-hard-landing-does-not-fire-it-a-friction-0-contact-does-2026-12-15)).

## A hard landing does not fire it; a friction-0 contact does (2026-12-15)

Lane `pulse-floor-sparks`, PPSSPP v1.20.4 on Pulse PSP USA, `scripts/psp-floor-landing-log.py`: a Time Trial state
(`time-trial-<circuit>-*-venom-grid`) stopped at `Ship_UpdateCraft`, the player's body moved `height` units up its own
up row with a chosen forward speed (body `+0x30`, `+0x140`, the other accumulators zeroed), then run on under one
execution breakpoint per run (v1.20.4 fires only the newest; a state loaded the same way replays bit-identically, so
the `Ship_UpdateCraft` stream, the `Body_RecordContact` stream and the `ShipCollisionFx_Trigger` stream of one drop
line up by tick). Never an Autopilot run.

**Claim "a craft that lands hard on the track floor and takes no damage fires `WO_SHIP_COLL_SPARK_NODAMAGE`":
false.** 13 landings on 3 circuits (Talons Junction, Fort Gale, Metropia), body vertical speed at touchdown 16 to 57
units/s (`-16.5`, `-32.4`, `-32.6`, `-38.1`, `-42.1`, `-46.0`, `-46.3` x4, `-56.7`, `-56.9`), drops of 6 to 25 units from
rest and at 40 and 80 units/s forward: after the placement tick **no `ShipCollisionFx_Trigger` call at all** and, in the
`Body_RecordContact` stream (`a0 == body`, 0 records for a straight drop from 8 units), no contact record. The hover
carries the whole landing (the spring turns `-57` into `+6` in about eight ticks); the box does not reach a floor mesh on a landing. A control with the throttle held from the grid (12 s of
race clock each): 795 trigger calls on Talons, all against the pit wall (`damaged 1`, friction `0.035`), none with
`damaged 0`; Fort Gale and Metropia logged no trigger call.

**The predicate holds live.** Where the box does meet a friction-0 collider the loop calls the trigger with
`a2 == 0`, and the spark spawns whenever the locator's 0.8 s gate (`instance + 100 <= *(g_ingame + 0x40)`) is open:

- Talons Junction, forward drops from the grid (`height`/`speed`: 3/40, 4/30, 4/50, 6/40, 8/30, 8/50, 10/60, 12/40):
  **183 calls with `a2 == 0`, 24 spawns** (the rest closed by the gate), every one `kind 0`, caller
  `ra = 0x883df68` (inside `Ship_DispatchCollisionFx`). Two geometries: **160 calls (18 spawns) are floor
  contacts**, the record's impulse almost wholly `+y` (`|p|` about `1.3`, `f12 = 0.016`), its point `y = -54.1`, 4 to 5
  units under the box centre, with the craft jammed against the grid's pit wall (`x` 17 to 22, `z` -204 to -199) 0.8
  to 1.0 units below its resting hover (`-49.6`); and **23 calls (6 spawns) are a vertical face** 5 units ahead of
  the centre at `z = -211.65`, normal `(0.003, -0.01..-0.14, 0.99)`, depth `0.06` to `0.16`, impulse `20` to `52`
  (`f12` up to `0.75`) as the craft hit it forward. No minimum impulse: `f12` runs `0.0002` to `0.75`, and a record of
  `|p| = 0` calls the trigger and spawns.
- Friction and `a2` agree on every call with a record read: 441 calls in the drops, `0.0` exactly when `a2 == 0` and
  `0.035` (the wall pair, `(0.05 + 0.02) / 2`) exactly when `a2 == 1`; the 795 control calls are all `0.035`.

Which collider class those are (`Floor`, `Mag Floor` or `Reset`) is not read: a hook on the tail of
`Collision_AddContact` (`0x08816a14`) never fired, and the entry's arguments are not the colliders.

**Placement artefact, excluded.** The first tick after a placement 15 to 25 units up makes 6 to 8 records of friction
`0.0` and impulse `~0` at points 5 to 6 units above the box (Fort Gale, Metropia and Talons, 23 calls, 13 spawns): the
teleport overlaps geometry above the grid. They prove the predicate and nothing about landings, and are not counted
above.

**A second circuit, and our side (same day, same lane).**

- **De Konstruct (`05_Track`), a ramp crest a player reaches.** Our own Ace field makes its frictionless records at one
  place, `(-631, 70.6, -519)` at 93 u/s, climbing at `+18` (20 ticks before the first record, slots 1 to 7, 12 records in
  12000 ticks). The original placed there (`time-trial-de-konstruct-black-venom-grid`, `--pose`, pose from our physics):
  **169 calls with `a2 == 0`, 7 spawns**, first at 0.3 s, none with `a2 == 1`, record friction `0.0` throughout,
  points 2 to 5 units off the box and impulses `0.2` to `44` (`f12` `0.009` to `0.58`). Not the placement tick. This
  is the second circuit.
- **Our physics reports frictionless contacts there**, of the same kind: `a_craft_pressed_into_the_floor...` (Talon's,
  h10 s60) has 2 `Floor` records at `y = -54.2`, normal `+y`, the original's floor height and normal; the De Konstruct ramp
  pose gives 3 records and 2 sparks in 3 s against the original's 169 calls (the trajectories part once the craft is
  pinned, and ours makes a record per resolved contact where the original's ring repeats it every tick). Landings agree:
  ours makes no record on the straight drops (8, 12, 20, 25 units).
- **Where ours differs.** The Talon's vertical face the forward drops hit (`z -206` for the box centre) is `Wall` in ours
  (friction `0.035`, the damaged spark) and friction `0.0` in the original; both bounce at the same tick and place
  (trajectories agree to 0.1 unit for 0.3 s). That face is another collider class in the original (Floor, Mag Floor or
  Reset, not read) and is not touched here: no physics changed.
- **Collider class** of the contacts: not read (`Collision_AddContact`'s tail hook never fired). Ours calls the
  floor ones `Floor`.

**Wired (Pulse PSP and PS2, `Title::floor_contact_sparks`).** `Race::floor_sparks` gives every
`WallResponse::frictionless` record to `contact_spark(.., damaged = false)`: the locator nearest the record, its
0.8 s gate (`COLLISION_COOLDOWN`), the `.COLLISIONS` cue inside the gate, nothing for a shielded craft. Only the effect
stage and the cue leave the simulation; `reacts()`, the record array, craft movement and the state hash are unchanged.
The no-damage spark spawns at scale `1.0`: the trigger writes `intensity * 2 + 0.4` only after the damaged spawns (point 3
below, read at instruction level), so `contact_spark` passes `1.0` when `damaged` is clear (`spark_severity`; this also
corrects the cage's spark, which had passed the impact scale), and Pure's live force of `a2 = 0` matched `1.0` and not `1.66`
(`psp-pure-usa/rocket-and-collision-fx.md`). Counts, `oag-raceplay` `pulse_floor_contacts_ground_truth`: straight landings 0 records and
0 sparks; 12000-tick Ace fields on `03_Track` 0 / 0, `05_Track` 37 records and 26 sparks, `16_Track` 0 / 0 (before the
change: 0 sparks everywhere). **Frame pair** (`scripts/psp-floor-landing-log.py --shot`, Talon's grid, drop 10 units at 60 u/s, spawn at race clock 215.760,
shot at 215.894): the frame at the call shows no glow; 0.134 s later it shows a large green ring on the wall left of the
craft and a cluster of small orange sparks just ahead of the nose. The orange dots are the no-damage spark: ours' effect
(`--pose-spark 0:1:0.134:1.0:nodamage`) draws the same orange sparks and a warm glow and has no ring at any age (0.01, 0.05,
0.134 s), and the ring stands where the contact was, in the world, 5 units ahead of the craft. **The ring is another
effect of the same contact, not read** (candidates: a Reset-class contact's own effect, the Talon's face being frictionless
in the original and `Wall` in ours). Colours match (orange, white core); place differs because the locator ours picks
(node 1) and the camera (ours is the chase camera, the original's is sprung) are not the original's. Pure stays unwired (its `a2` source is unread): live recipe in the thread. HD, 2048 and
Omega keep their own kind 2 spark (`floor_sparks`).

## `ShipCollisionFx_Trigger` (`0x089246b4`) is the actual spark-spawn function

Reached from reaction #1 above. **Decompiled in full.** It takes
`(float intensity, ShipCollisionFx *instance, int kind, char damaged)` and:

1. **Names all three spark variants as literal strings**, spawned through the
   same `FUN_08915484` resource-by-name path `Ship_DispatchCollisionFx` also
   uses:
   - `kind == 2` -> `WO_WEAPON_ABSORB` (shield-absorb effect - see
     `FUN_08840640` below, not a collision at all).
   - `kind` is 0 or 1, `damaged == 0` -> `WO_SHIP_COLL_SPARK_NODAMAGE`,
     regardless of which of 0/1 `kind` is.
   - `kind == 1`, `damaged != 0` -> `WO_SHIP_SPARK_DAMAGE_LEACHBEAM`.
   - `kind == 0`, `damaged != 0` -> `WO_SHIP_COLL_SPARK_DAMAGE`. This is the
     one `Ship_DispatchCollisionFx` reaches from a wall/track contact
     (`kind` is hardcoded `0` at that call site).
2. **A 0.8-second cooldown, but only for `kind` 0 and 1.** `instance + 100`
   holds "don't fire again before this time"; compared against a global clock
   read at `*(DAT_08ab0818 + 0x40)` on entry, and set to `now + 0.8` after a
   kind-0/1 spawn succeeds. The gate is `(kind != 0 && kind != 1) ||
   (instance+100 <= now)`, so `kind == 2` (absorb) **bypasses the cooldown
   entirely** - it has its own re-trigger discipline via the caller's
   0.1-second stagger loop (`FUN_08840640`, below).
3. **A severity value, `intensity * 2.0 + 0.4`, only for the two "damaged"
   variants** (LEACHBEAM and COLL_SPARK_DAMAGE) - written as the last field of
   a small stack buffer passed into `FUN_088f44d8` right after the spawned
   instance is looked back up by hash. `WO_SHIP_COLL_SPARK_NODAMAGE` and
   `WO_WEAPON_ABSORB` never receive this value at all. `intensity` here is
   `ShipCollisionFx_Trigger`'s own first argument, i.e. **the same
   already-clamped `fVar21 = min(|p| * 0.0125, 1.0)` reaction #1 receives, not
   raw `|p|`** - see the correction below the reaction list, which is the
   important part of this entry.
4. **A `.COLLISIONS` sound cue** (`Sound_Play(1.0, ..., ".COLLISIONS", ...)`,
   `0x08924864`/`0x089392b0`), fired once per surviving kind-0/1 call,
   separate from and in addition to the proximity cue
   `Ship_DispatchCollisionFx` itself plays. **Correction, 2026-09-04: the dot
   is in the executable, not added by the port** - see the caveat below,
   which this entry's own earlier "COLLISIONS" reading got wrong.

Confidence **85**: unambiguous, branch-clear decompile with three literal
string names pinning the variant selection and clean, self-contained
arithmetic for both the cooldown and the severity formula. Not runtime-traced.

**Follow-up pass, same session, in two parts - the second corrects the
first.**

*First part.* `FUN_088f443c`/`FUN_088f44d8` (read in full) are a symmetric
getter/setter pair copying seven words between a stack buffer and offsets
`+0x28..+0x40` of `iVar2` - the object `FUN_088f24d0` looks up **by the
handle the trigger just wrote from the freshly spawned instance**, not the
shared `.pob` resource. So the severity write is confirmed **instance
state**, at field `+0x34` specifically (buffer index 3, disassembly-confirmed:
`swc1 f20,0xc(sp)` writes the same `f20` the `intensity * 2.0 + 0.4`
computation produced). That object is the generic `ParticleSystem` (`0x3c4`)
node the `.pob` resource resolves into, reached through `FUN_08916200` - a
much larger, general-purpose constructor this pass did not fully read, since
doing so is the general-particle-system decode the project's own
collision-sparks plan scoped out. One read past that, `FUN_088f4910`, shows
`+0x34` used as a plain multiplier against six derived fields
(`+0x58`/`+0x5c`/`+0x60`/`+0x64`/`+0x68`/`+0x6c`), computed from a *different*
pointer (`iVar1`) together with two sibling instance fields (`+0x28`,
`+0x2c`), with **no clamp anywhere on that path**.

*This is where the first pass went wrong.* It reproduced `resolve_contact`'s
own formula against this crate's actual impulse magnitudes - `1.39` for a `1`
unit/s graze, `69`-`165` for a realistic `50`-`119` unit/s impact - and read
`intensity * 2.0 + 0.4` as therefore unbounded and unusable without the
resource's own base values. **That used the wrong `intensity`.** It assumed
`ShipCollisionFx_Trigger`'s `intensity` argument was the raw impulse
magnitude `Ship_DispatchCollisionFx` receives unscaled - but the correction
above the reaction list already establishes that argument is
`fVar21 = min(|p| * 0.0125, 1.0)`, clamped to `[0, 1]` **before**
`Ship_DispatchCollisionFx` or `ShipCollisionFx_Trigger` ever see it. Once that
clamp is accounted for, `intensity * 2.0 + 0.4` ranges over a sane, bounded
`[0.4, 2.4]` - nowhere near unbounded.

*What caught it.* Not more static reading - a live PPSSPP capture
(`docs/reverse-engineering/ppsspp-debugger.md`'s methodology), breakpointed
on `ShipCollisionFx_Trigger`'s own stack write during a real standing-start
crash into a wall on Talon's Junction. Six real hits, craft speed `21.7`-
`112.4` units/s, read real `intensity` values of `0.011`-`0.070` - an order of
magnitude below `1.0`, let alone the `69`-`165` the wrong premise predicted.
That contradiction is what sent this pass back to re-read `FUN_088418e0` from
scratch rather than trust the earlier paraphrase, and found the `min(...,
1.0)` clamp sitting right there in the decompile. The six live values are
also internally consistent - `intensity / speed` holds to `0.00052`-`0.00062`
across a 5x speed range - which is exactly the shape a clamped, roughly
linear-in-impulse quantity should have well below its own ceiling.

**So the severity formula is now genuinely ported**, not merely re-scoped:
`oag_fx::sparks::SEVERITY_SLOPE` (`2.0`) and `SEVERITY_FLOOR` (`0.4`)
apply the recovered shape on top of the already-recovered
`SEVERITY_SCALE` (`0.0125`) clamp, replacing what was previously an authored
severity curve with the literal one. `COLLISION_COOLDOWN` was already ported
in the first pass for the same reason this now is: both are usable without
the still-undecoded `.pob` resource data
([`docs/formats/pob.md`](../../../formats/pob.md)), once the actual inputs
are read correctly.

### `FUN_088f4910` derives six instance fields from a plain scalar block

*Second part of the same follow-up, after the severity correction above.*
`iVar1` - the pointer `FUN_088f4910` reads its six base fields from
(`+0x34`/`+0x38`/`+0x40`/`+0x48`/`+0x4c`/`+0x74`, per the reaction-list entry
above) - is not a third indirection layer. A live capture read the first
`0x20` bytes at `iVar1` and got `"WO_SHIP_COLL_SPARK_DAMAGE\0"`: `iVar1` **is
`resource_base`**, the exact address the `.pob` resource's own pointer-fixup
table is relative to (see
[pob.md](../../../formats/pob.md#the-slot-table-is-a-pointer-fixup-table)).
Extracting the resource file and reading the same six offsets from raw bytes
(`resource_base = HEADER_LEN + slots.len() * SLOT_LEN`, computed with
[`ParticleSystem::parse`](../../../../crates/pob/src/lib.rs)) reproduced
the live-captured values exactly: `0.0144`, `-0.00035750002`, `0.0`,
`0.048`, `0.0`, `-0.011232` at `+0x34/+0x38/+0x40/+0x48/+0x4c/+0x74`. These
are plain authored floats sitting in the file, never touched by the
pointer-fixup pass - see
[pob.md](../../../formats/pob.md#a-second-fixed-offset-field-block-sits-right-after-the-name---no-fixup-needed)
for the format-level writeup.

The full decompile of `FUN_088f4910`:

```c
void FUN_088f4910(int param_1)  // param_1 = spawned ParticleSystem instance
{
  float fVar2 = *(float *)(param_1 + 0x34);           // severity, set by the trigger
  int   iVar1 = *(int   *)(param_1 + 0x20);           // = resource_base, confirmed above
  float fVar3 = *(float *)(param_1 + 0x2c) * fVar2 * *(float *)(param_1 + 0x48);
  float fVar4 = *(float *)(param_1 + 0x28) * fVar2 * *(float *)(param_1 + 0x44);
  *(float *)(param_1 + 0x58) = *(float *)(iVar1 + 0x34) * fVar3;
  *(float *)(param_1 + 0x5c) = *(float *)(iVar1 + 0x38) * fVar3;
  *(float *)(param_1 + 0x60) = *(float *)(iVar1 + 0x40) * fVar3;
  *(float *)(param_1 + 0x64) = *(float *)(iVar1 + 0x48) * fVar4;
  *(float *)(param_1 + 0x68) = *(float *)(iVar1 + 0x4c) * fVar4;
  *(float *)(param_1 + 0x6c) = *(float *)(iVar1 + 0x74) * fVar2;
  *(float *)(param_1 + 0x70) = *(float *)(iVar1 + 0x4cc) * *(float *)(param_1 + 0x3c);
}
```

`param_1+0x28`/`+0x2c`/`+0x44`/`+0x48` are **instance-side** co-factors, a
different address space from the resource-side offsets of the same name
(`iVar1+0x28` was probed once out of caution and is unrelated - flagged here
so it doesn't get misread as a correlation later). In the captured hit they
all read `1.0`, the evident default, so `fVar3 == fVar4 == fVar2` (severity)
for this capture and cannot yet be told apart from it alone.

Reconstructing the six output fields from the file's own six values times
the captured severity (`0.4250674545764923`) reproduces every one of the
live-captured outputs to the same printed precision:

| output | formula | predicted | captured |
| --- | --- | --- | --- |
| `+0x58` | `0.0144 * fVar3` | `0.006122` | `0.006120971404016018` |
| `+0x5c` | `-0.00035750002 * fVar3` | `-0.000152` | `-0.00015196161984931678` |
| `+0x60` | `0.0 * fVar3` | `0.0` | `0.0` |
| `+0x64` | `0.048 * fVar4` | `0.020403` | `0.020403238013386726` |
| `+0x68` | `0.0 * fVar4` | `0.0` | `0.0` |
| `+0x6c` | `-0.011232 * fVar2` | `-0.004774` | `-0.004774357657879591` |

This is an end-to-end, byte-exact chain from file bytes through to the
values the spawn actually produces - the strongest evidence tier available
without a second binary. Confidence **90** for the offsets, the
`iVar1 == resource_base` identity and the input-to-output arithmetic (live
capture and static file read agree byte-exact, and the full derivation
reproduces six independently-captured outputs).

**The meanings, left at confidence 0 above, were recovered the next day
(2026-08-01)** by tracing every consumer of the derived fields -
[particle-system.md](particle-system.md) is the full record, and the
function is renamed `ParticleSystem_DeriveScaledParams`. In one line each:
`+0x58/+0x5c/+0x60` are the severity-scaled emitter extents,
`+0x64/+0x68` the severity-scaled ejection-speed centre and spread in
world units per tick, `+0x6c` a flag-gated gravity, `+0x70` a
playback-rate multiplier on the system's `dt`; severity also multiplies
each particle's drawn size per tick. The waiting-for-a-unit discipline
this paragraph recorded paid off exactly as intended - the numbers went
into `oag_fx::psys` only after their consumers were read
and the units confirmed, and the file turned out to hold a four-emitter
tree ([pob.md](../../../formats/pob.md#the-collision-spark-file-is-a-four-emitter-tree))
of which these six fields describe only the root.

The two non-spark callers below are recorded for completeness, not chased
further:

- **`Ship_Damage` (`0x088439ac`)** calls
  `ShipCollisionFx_Trigger(1.0, locator, kind == 7, 1)` with a **hardcoded**
  intensity of `1.0`, on one or two random locators, for **every weapon hit
  that gets through**, the killing one included. It is not scaled by damage
  magnitude. **Corrected 2026-09-24**: this line said "only on the branch where
  shield/energy has just reached zero". The spawn block follows the destroyed
  test rather than sitting inside it, and PPSSPP stops at it (`ra 0x08844050`)
  on hits that leave the pool well above zero. See
  [shield.md](shield.md), "`Ship_Damage`'s weapon branch throws the hit
  sparks".
- **`FUN_08840640`** (named `Ship_PlayAbsorbFeedback` on
  [shield.md](shield.md) as of 2026-09-16) is the shield-absorb ability's own
  effect: it plays an `"ABSORB"` sound once, then calls
  `ShipCollisionFx_Trigger(1.0, ..., 2, 0)` in a loop over up to 10 attached
  instances, staggering a global float (`DAT_08abf564`) by `0.1` per
  iteration - unrelated to wall/track contact.

**Both cues are now played**, and they are the same `Sound_Play` calls this page
found rather than a reconstruction: `.COLLISIONS` on a contact past the
0.8-second gate, `"ABSORB"` on a pickup absorbed and on the Eliminator's lap
refill. **Not on a shielded contact**, which this paragraph said until
2026-09-16 and the port did until the same day: `FUN_08840640`'s callers are
all read on [shield.md](shield.md) and none is a contact, and the contact
loop's own shield branch plays nothing - the shell bulges and that is all. One
caveat, corrected below, is recorded rather than papered over. See
[psp-audio.md](../../../formats/psp-audio.md#a-cue-owns-a-run-of-the-command-table)
and `oag_sound::sfx`.

**Correction, 2026-09-04: the executable passes `".COLLISIONS"`, dot
included - this page's own earlier reading of the call site's string argument
as bare `"COLLISIONS"` was wrong, and so was the confidence-70 "the port
bridges a naming mismatch" conclusion drawn from it.** The call site
(`0x08924854`: `lw a3,0x46ec(a2)` with `a2 = 0x00280000`, i.e. an *indirect*
load) reads a pointer out of a small table at `0x08a886ec` (the raw offset
`0x2846ec` plus this program's `0x08804000` image base) rather than building a
string address directly the way the three spark-name arguments two lines
above it do - so the pseudocode's `"COLLISIONS"` was the decompiler showing
the *table slot's* apparent literal, not the string it points at. The pointer
stored there, read directly as memory rather than inferred, is `0x002846e0`;
correcting that the same way lands on `0x08a886e0`, which reads
`.COLLISIONS\0` - the dot is in the executable's own data, not something
`ship.bnk`/`ship_zone.bnk` add and the port bridges to. `oag_sound::sfx`'s
own `# COLLISIONS is stored as .COLLISIONS` section carried the same wrong
premise and is corrected alongside this page.

**Also checked and ruled out**: the `Ship Collision Fx` `0x3d0` class's own
registration wrapper, `FUN_08924bf0` (`Vex_RegisterClass(&DAT_08b63f18,
0x3d0)`), installs `FUN_08a6ba70` into the class descriptor's constructor
slot. That function is not a constructor at all - it is a three-instruction
thunk (`lui`/`jr`/`addiu` in the delay slot) that returns its own entry
address, the same self-referential shape several other classes' descriptors
install, which reads as a type-identity token rather than a per-instance
constructor. So the authored scene-graph path for this class does not lead
anywhere either, at least not through the route this pass checked; per
HANDOVER's standing rule, an unregistered or trivially-registered class
constructor does not prove the visual is absent, only that this particular
lead is a dead end. Confidence **70** that `FUN_08a6ba70` is a type token
rather than a constructor, on the instruction pattern alone.

## Where the PS2 build diverges, and why this crate follows the PSP

The PS2 twin was read independently, and
[ps2-pulse-eu/craft-update.md](../ps2-pulse-eu/craft-update.md) records it: six passes
per frame in `World_StepBodies` (`0x0015ded8`), with contact collection and
`Body_ResolveContactPair` (`0x0015e600`) in pass 6, after `Body_Integrate` and
before the next frame's `Ship_UpdateCraft`. **That is instruction-level
corroboration of the post-integrate velocity window from a different ISA and
compiler**, and it is the part that matters most, because the whole force-balance
investigation turned on it.

Three things differ, and `crates/physics` implements the **PSP** reading in each,
per the project's PSP-over-PS2 policy. Recorded here so the divergence is a
finding rather than a discrepancy someone rediscovers:

| | PSP (implemented) | PS2 (recorded) |
| --- | --- | --- |
| Restitution | `body+0x388`, a per-body field the ship ctor sets to **`0.4`** | a hardcoded `-1.1` numerator, i.e. **`e = 0.1`** |
| Separating contacts | **no test** - `Body_ResolveContact` applies the normal impulse whatever the sign of `vn`, so the contact is two-sided | **early return when `vn > 0`**, a one-sided push |
| Friction | folded **inline** into the same impulse, `j*n - f*vt`, applied once by `Body_ApplyImpulseAtPoint` | **deferred** through `Body_QueueDeferredImpulse` (`0x0015ce28`) into the 8-entry queue |

The PSP's queue - `Body_RecordContact` above - is the structural twin of the PS2's
deferred queue (same `body+0x370` index, same 8-entry cap, same `0x40` stride),
but it is a consumer-side record on this build rather than a work list, as the
loop in `FUN_088418e0` shows. **The `0.4`-versus-`0.1` restitution split is the
one a reader is most likely to trip on**: both are real, and only the PSP's is
what a Pulse-PSP reimplementation should carry.

The PSP's `Body_ResolveContact` is the single-body variant - its denominator is
`invMass + angularTerm`, where the PS2's pair resolver has
`invMassA + invMassB + angularTerm`. `0x0884ef30` is the PSP's pair twin and is
unread; a craft against track geometry takes the single-body path.

## This corrects two things on other pages

- **[collision.md](collision.md) and [`docs/formats/collision.md`](../../../formats/collision.md)
  call `collider+0x64` restitution.** It is friction. Both are updated; the
  sentinel rule and the values survive untouched, and the reasoning that
  established them was never wrong about anything but the name.
- **[rigid-body.md](rigid-body.md) reads the `4.2 % -> 3.67 %` decay as rising
  toward the coefficient.** It falls toward it. The coefficient is `0.035`, not
  `0.0367`, and the residual above it is the normal impulse, which adds loss
  rather than subtracting it. That page's confidence-80 note on the decay is
  superseded by the arithmetic above.

## Not determined

- **What entity class `+0xb8 == 6` is**, and what the global byte at `0x08ab07e3`
  gates - the branch that gives a collider `0.0` friction instead of `0.02`.
- ~~**`Ship_ApplyCollisionImpulse`'s pickup-flag `0x10`.**~~ **Read
  2026-08-19: it is the Shield pickup**, armed by `Shield_Fire`
  (`0x08861568`) off fire bit `0x20` and cleared when its countdown expires.
  See [shield-pickup.md](shield-pickup.md), which also reads the four `& 0x10`
  gates in this function's own contact loop and the weapon-damage drain
  (`0x0883f13c`) that absorbs a hit into the shield's flash instead. The
  confidence-75 wall attribution in
  [force-balance-ground-truth.md](../../../physics/force-balance-ground-truth.md)
  stays capped where it is for its own reasons, but not for this one: the
  Shield cannot be up during a trace that never picks one up.
- ~~**`0x0884ef30`**, the two-body contact resolver.~~ **Read 2026-08-11** - see
  [the section below](#body_resolvecontactpair-0x0884ef30-the-two-body-path).
- ~~**What posts the pending impulse at `entity->0x4c + 0x110`.**~~ **Read
  2026-08-19** - a write breakpoint at the live address caught two writers.
  See [the section below](#two-writers-found-at-a-live-write-breakpoint-2026-08-19).
- ~~**`0x08815ccc`** (mesh against mesh) and **`0x0881702c`** (box against box,
  gated on `world+0x5464`), the two narrowphase pairs `Collision_DispatchPair`
  can reach that a craft against track geometry does not.~~ **Both read
  2026-08-25** (the kind labels here were also backwards - corrected) - see
  [the section below](#0x08815ccc-is-a-stub-but-it-is-not-what-a-pair-of-craft-dispatches-to).
  `0x08815ccc` is still a stub; `Collision_BoxAgainstBox` is not, and whether
  it fires for a pair of craft is now the open question in that section.

## `+0x150` is negated body-local, so `R^T` is an unrotation and the point velocity is textbook

**Read and measured 2026-09-10.** The open item above asked whether
`Body_ResolveContact`'s point velocity diverges from the textbook form the way
the pair path's was believed to. The answer is that **neither diverges**, and the
`v + cross(r, R^T omega)` reading above - correct as arithmetic on the
original's bytes - is not what a reimplementation should write against its own
state.

### The full read of `Body_ResolveContact` (`0x0884e968`)

Confirmed at instruction level, and byte-identical to the pair path's idiom:

```text
0884e9ac  lv.q   C300,0x0(s1)      ; contact+0x00, the point
0884e9b8  vsub.q C320,C300,C310    ; r = contact.point - body+0x30      -> sp+0x10
0884ea20  lv.q   C400,0x0(a1)      ; a1 == body+0x150                   -> sp+0x670
0884ea34  lv.q   C100,0x0(a1)      ; sp+0x20 == body+0x00   \
0884ea3c  lv.q   C110,0x0(a1)      ; sp+0x30 == body+0x10    | the basis rows,
0884ea44  lv.q   C120,0x0(a1)      ; sp+0x40 == body+0x20    | w components zeroed
0884ea4c  lv.q   C130,0x0(a1)      ; sp+0x50 == 0x08a90a10  /  at 0884ea0c-0884ea14
0884ea58  vtfm4.q C000,E100,C200   ; R^T * body+0x150                   -> sp+0x60
0884ea98  vmov.q C320,C300         ; preserve w across the 3-component cross
0884ea9c  vcrsp.t C320,C300,C310   ; cross(r, that)   -- r on the LEFT  -> sp+0x70
0884eae0  vadd.q C220,C200,C210    ; + body+0x140                       -> sp+0x0
0884eb50  vdot.t S220,C200,C210    ; vn = dot(v_p, contact+0x10)
```

`0x08a90a00` (which seeds `sp+0x0` and the denominator accumulator at `sp+0xe0`)
and `0x08a90a10` (the basis matrix's fourth row) are both `(0, 0, 0, 1)`, so
neither `vtfm4.q` nor the denominator carries a constant or a translation term.
The `vdot.t` at `0x0884eb1c` writes `sp+0x280`, which nothing reads - `vn` is the
second one - dead like the `-1.0` scale at `0x0884ed0c` already recorded above.

### What `body+0x150` holds, fitted against the basis's own rotation

A `data/traces/*.csv` capture records the basis rows **and** the column every
tick, so the question needs no emulator: the rotation the recorded basis
performs between two ticks is `omega_true = 0.5 * sum_i cross(row_i,
d(row_i)/dt)`, and each candidate reading predicts a different column from it.
Median residual against the recorded column, in rad/s
(`scripts/omega-column-reading-fit.py`):

| trace | tick pairs | median \|omega_true\| | World | NegatedWorld | Local | **NegatedLocal** |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `talons-junction-time-trial-lap` | 3145 | 1.0333 | 2.0533 | 0.1778 | 2.0634 | **0.0205** |
| `talons-junction-clean-lap` | 2976 | 1.5435 | 2.8725 | 0.3165 | 3.0417 | **0.0330** |
| `talons-junction-autopilot` | 3019 | 1.5968 | 2.9687 | 0.3118 | 3.1387 | **0.0332** |
| `talons-junction-standing-start` | 299 | 0.1075 | 0.1711 | 0.0992 | 0.2151 | **0.0028** |

`NegatedLocal` is a 2 % residual against a 1.0-1.6 rad/s signal where `World` is
a 200 % one, on four captures including one taken at a tenth the rotation rate.
So

```text
+0x150      = -R * omega_true
R^T(+0x150) = -R^T R omega_true = -omega_true
v_p         = v + cross(r, -omega_true) = v + omega_true x r
```

and `R^T` is the **body-local to world unrotation**, not a spurious rotation of
an already-world vector. This reproduces independently what `crates/trace`'s
`Frame::angular_rate` doc comment records as a per-axis fit of `-1.0011`,
`-0.9999`, `-0.9993`, and it is the `w_game = -w_physics` contract
`crates/physics/src/integrate.rs` states as a whole-crate rule - the same
substitution that already explains `Body_AddForceAtPoint` computing torque as
`F x r` and the surface alignment being `-400 * cross(up, avgNormal)`.
Confidence **92**: four independent captures, three of them whole laps, against
a kinematic identity with no fitted scale in it, agreeing with two conventions
already established in the tree for other reasons.

### What that cost, measured both ways

`crates/physics/src/wall.rs` was changed to `cross(r, R^T omega)` against this
crate's own `Body::angular_velocity` before the fit above was run, and both
available measurements rejected it:

- **Offline, from the original's own state.** Over the ten box sample points
  `Collider_BoxSamplePoints` builds and a lateral (wall) normal, the difference
  between the two expressions on the recorded laps runs a median of **8.2 to
  11.0 units/s** of `vn`, p95 16-23, worst 24-30. For a level craft yawing about
  `up` the two are *opposite in sign* on the dominant mode, so the error is twice
  the angular contribution rather than a small rotation. That figure is the size
  of the mistake, not of a fidelity gain.
- **In the simulation.** `race_ground_truth`'s
  `a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round` went from
  twelve clean laps to eleven: `07_Track` lost its clean lap (2 laps in budget,
  down from 4 at 48.4s), `06_Track` went 43.8s to 61.5s, `09_Track` 50.0s to
  54.9s, all with **zero** extra respawns - a craft losing more speed per wall
  contact, which is exactly what a sign-flipped `vn` does through the ungated
  normal impulse. `01_Track` held at 1 respawn at `[794]` throughout.

`wall.rs` is unchanged as a result. `wall::tests`'s
`the_point_velocity_of_a_yawing_craft_is_textbook_and_that_is_the_originals`
pins the case with a 1 rad/s yaw, tightly enough to fail under the other
reading; every other wall test starts at `omega == 0`, where the two forms agree,
which is why nothing caught this either way.

### The application point, from a dedicated read

`0x0884eea0`-`0x0884eeac` is `move a0,s0` / `move a1,s1` / `jal 0x0884d64c`, and
`s1` is the contact struct whose `+0x00` is the very point `r` was built from at
`0x0884e9ac`. **So the one-body path really does apply its impulse at the real
contact point, with no subtlety** - this page recorded that from the pair
investigation looking sideways, and it now has a read of its own. The lever arm
is real, `cross(r, p)` is non-zero, and a wall hit spins a craft at the
`0.1`-scaled share, unlike a craft-to-craft hit.

### What was open instead, and is now closed (2026-09-10)

Both of these were opened by the paragraph above and both are settled; kept here
because the reasoning is what the corrections rest on.

- **`crates/physics/src/pair.rs` had the defect `wall.rs` was thought to have -
  fixed.** `pair::contact_velocity` fed this crate's `Body::angular_velocity` -
  which is `omega_true` - through `orientation * (-omega.x, omega.y, -omega.z)`,
  which is only `R^T(+0x150)` if the field held the original's raw
  negated-body-local bytes. In the running simulation it does not, so `vn`'s
  angular contribution came out with the wrong sign. The pinned test passed
  because `pair/tests.rs`'s `captured()` fixture put the raw `+0x150` triple
  straight into `angular_velocity`, building a `Body` the simulation would never
  produce. `respond` now calls `Body::velocity_at` like every other path and the
  fixture maps the raw triple to `-R^T(raw)`; the correction is self-checking and
  it checked out - `j` came back **bit-identical**, `43.1697235107` and
  `0.1843950450` either side of it, because `omega_ours == -R^T omega_raw` makes
  `omega_ours x r` the same two products as `cross(r, R^T omega_raw)` subtracted
  the other way round. `race_ground_truth` is unmoved at twelve clean laps
  (`01_Track` still 1 respawn at `[794]`) - a lone craft never touches another
  craft - and `craft_sticking_ground_truth`'s pair-tick metric moved the way a
  corrected `vn` should: 1134 overlapped pair-ticks to 1052, and 808 sustained
  (streak > 10) to 625. **The pair path's headline finding is unaffected**: the
  impulse is still applied at each body's own centre, so a craft-to-craft hit
  still imparts no angular velocity.
- **The `+0x80` reading was re-derived, and the labels swapped.** The claim that
  `+0x150` is world-space rested on `+0x150 == inverse(I_world) * +0x160` with
  `+0x80` read as the world tensor. The block is the **body**-space copy and
  `+0x40` is the world-axis one: `body+0x150 = R (body+0x40) R^T (body+0x160)`,
  which is `omega_world = (body+0x40) * L_world` written in the body coordinates
  both fields are stored in. Derived at instruction level and confirmed by an
  exact fit on three captures, in
  [rigid-body.md](rigid-body.md#corrected-2026-09-10-the-inverse-inertia-is-a-world-axis-diagonal-and-0x80-is-its-body-space-copy).
  **This makes both denominator findings stronger rather than weaker.** Applying
  the `+0x40..0x70` diagonal to a world-space `r x n` with no rotation is not a
  literal-but-wrong transcription that happens to reproduce `j`; `+0x40` is the
  world-space inverse inertia as this engine uses it, so the resolvers agree with
  the integrator. Neither `pair.rs`'s nor `wall.rs`'s denominator changes.

## `Body_ResolveContactPair` (`0x0884ef30`): the two-body path

**Read 2026-08-11.** This page listed it under "Not determined" until then, as the
one thing standing between the engine and craft-to-craft collision. Confidence
was **80** on that reading - the arithmetic is unambiguous and every VFPU step is
accounted for, but decompilation of one function with no runtime leg and no
second binary, which the
[rubric](../../../reverse-engineering/confidence-rubric.md) caps at 84. **Raised
to 95 on 2026-09-10**: six live contacts caught at the resolver's own `jal`
sites with every input and the applied impulse read back, `j` reproduced
offline to five significant figures, and the PS2 twin agreeing on the one
thing the static reading had wrong - see
[the pair impulse is applied at the body's own position](#live-2026-09-10-the-pair-impulse-is-applied-at-the-bodys-own-position-not-the-contact-point).

Signature, as the narrowphase calls it (see [collision.md](collision.md)):
`(contact, bodyB, bodyA)`. The contact record is read at three rows - the contact
**point**, the contact **normal**, and a row carrying a scalar plus a handle.

### The gate: a separating test the one-body path does not have

```text
if ((vA . n) - (vB . n)) - 0.5 <= 0.0   -> resolve, else return
```

`vA` and `vB` are each body's velocity **at the contact point** - the full rigid
term, `linear + omega x r`. This is the clearest divergence from
`Body_ResolveContact`: the one-body path applies its impulse whatever the sign of
`vn`, and this one refuses on a pair that is already separating faster than
`0.5`. The threshold is a code literal, not a body or collider field.

### The impulse

```text
j = -(1.1 * vn) / (angular + invMassA + invMassB)
```

with `vn` the relative normal velocity recomputed from the same two point
velocities, and `angular` the usual `n . ((I_A^-1 (r_A x n)) x r_A + (I_B^-1 (r_B x n)) x r_B)`,
built here from two `vtfm4_q` inverse-inertia transforms and two cross products.

Two things to take from it:

- **`invMassA + invMassB`, which is what makes it a pair resolver.** This page
  predicted exactly that from the PS2 twin, and it holds.
- **Restitution is a hardcoded `-1.1`, so `e = 0.1`** - and that is *not* the
  PSP's one-body value. `Body_ResolveContact` reads the per-body `body+0x388`,
  which the ship constructor sets to `0.4`. So a craft bounces off the **track**
  with `e = 0.4` and off **another craft** with `e = 0.1`, in the same build. It
  is also the PS2 pair resolver's own numerator, so the two builds agree with
  each other about pairs while the PSP disagrees with itself across the two
  paths. Worth stating plainly because the `0.4`-versus-`0.1` split was already
  flagged as the thing a reader trips on, and this is a third instance of it.

`invMass` is at `body+0x378`, read on both bodies.

### What it does with the impulse

Equal and opposite, through the named `Body_ApplyImpulseAtPoint`
(`0x0884d64c`): `+j*n` to A and `-j*n` to B. **Not at the contact point** - this
page said so until 2026-09-10 and was wrong: the "point" argument of both calls
is the body's *own position*, `body+0x30`, so the applier's lever arm is zero
and no angular velocity results. The section below has the instructions and the
live capture; the consequence for `crates/physics` is that a craft-to-craft hit
never spins either craft.

Then a **symmetric positional correction**: each body is moved along the normal
by `±0.25 * s`, where `s` is the contact row-3 scalar (penetration depth by
position and use, unconfirmed). A quarter each way rather than a half, and the
same magnitude for both bodies regardless of mass.

**No friction.** The one-body path folds `- f*vt` into the same impulse; this one
has no tangential term at all.

### The two calls after the impulses, resolved - and both ruled out as the pending-impulse writer

**Read 2026-08-19, correcting the row above.** `Ship_UpdateCraft` was never
checked against these two addresses; its real span is
`0x08849618-0x08849ed0`, and `0x0884d9f8`/`0x0884dc60` both sit thousands of
bytes before it - the "lands inside `Ship_UpdateCraft`" claim was a research
error, not a real boundary trap. The rebasing rule holds fine, same as it
does for `Body_ApplyImpulseAtPoint`'s call two lines above in the same tail.

- **`0x0884d9f8` is `Body_Translate`**, already named and documented above.
  Nothing new here - it is the pair path calling the same routine the
  positional-correction section describes, once per body, with `∓0.25 * s`
  each way.
- **`0x0884dc60` had no function boundary at all** - a genuine, if narrow,
  auto-analysis gap, bracketed by `Body_RecordContact`'s own `jr ra` just
  before it and a `jr ra` of its own at `0x0884dcc4`. Boundary created
  2026-08-19 (`FUN_0884dc60`, confidence 95 for the boundary itself - the
  bracketing returns and both call-site xrefs agree). Its body is a
  near-twin of `Body_RecordContact` just above: the same ring append at
  `body+0x370`, the same `+0x180`/`+0x190`/`+0x1a0` writes, but it stores
  `1` at `+0x170` where `Body_RecordContact` stores `0`, and it never
  writes `+0x1a4` (it takes one fewer argument - no `contact+0x20`
  equivalent). Read directly against the sibling function's bytes,
  confidence 85. **Left unnamed rather than guessed at**: the call's `a1`
  argument is not a "point" in either invocation - the first call passes
  the *other body's own pointer* as `a1`, so the callee's `lv.q 0x0(a1)`
  reads that body's `+0x00..0x0c` (an orientation-matrix row, not a
  position), and the second call passes this function's own third
  parameter (set up at entry exactly like the single-body path's
  `contact`) as the record's *owner* (`a0`) rather than as a point source.
  Whether that third parameter is a real manifold contact struct being
  reused as a ring owner, or the pair path's actual second-craft data
  wearing the name this page has been calling "contact," is unread.
  Confidence on that question: 50, which is why the function stays
  `FUN_0884dc60` rather than `Body_RecordContactPair` or similar.

  **Named 2026-10-14: `Body_RecordPairContact` (`0x0884dc60`), confidence 82
  for the role, not for the argument semantics.** Its consumer is found: the
  ring entries it appends (kind word `1`, friction `f12` = the pair contact's
  `+0x34`, positive `0.02` for two racing craft) are read by `FUN_088418e0`'s
  loop like `Body_RecordContact`'s, and arm `craft+0x860 & 0x20` for both
  bodies - see [hud-message-triggers.md](hud-message-triggers.md) for the
  chain from `Collision_BoxAgainstBox` and what it does to a perfect lap. What
  the `a1`/`a2` quads mean is still unread, which is why the confidence stops
  below the 84 a single-binary static read caps at.

**Neither call posts the pending impulse.** `Body_Translate` only ever
touches `body+0x30/0x34/0x38`. `FUN_0884dc60` only ever touches
`body+0x170/0x180/0x190/0x1a0/0x370` on whatever it is handed as `a0`. There
*are* two `swc1 f12,0x15c(...)` writes inside `Body_ResolveContactPair`
itself (`0x0884eff8` on `s0`, `0x0884f190` on `s1`) that are tempting given
`0x4c + 0x110 = 0x15c` - checked directly and ruled out: `f12` is the
function's `0.0` constant at both sites, and each write clears the
w-component of that body's own `+0x150..0x15c` quad immediately before the
whole quad is reloaded (`lv.q`) for a `vtfm4.q` matrix transform two
instructions later. That is a clear-to-zero on the body pointer directly,
not a post to `*(entity+0x4c)+0x110` - a different object and a different
operation. Confidence 90 this is unrelated to the stun mechanism.

So the pending-impulse writer stays unfound by static reading alone, but the
exclusion now covers both of `Body_ResolveContactPair`'s tail calls, not just
an unresolved "lands somewhere odd" note. It is somewhere else in the weapon
or rival-contact code, which the next section confirms directly.

### Two writers, found at a live write breakpoint, 2026-08-19

The static sweep above exhausted the cheap candidates without finding a
literal `+0x110` store on an entity-derived pointer anywhere in
`Body_ResolveContact`'s or `Body_ResolveContactPair`'s call trees. The
question "does anything write here" is what a live watchpoint answers better
than more decompilation, so this was checked directly: a Single Race
(opponents on the grid, `psp-drive.py menu --single-race`), a write breakpoint
(`memory.breakpoint.add`, `size=16, write=true, log=true`) armed on all eight
craft's `*(entity+0x4c)+0x110` at once - the addresses read live off a
`Ship_ApplyCollisionImpulse` breakpoint hit rather than guessed - and the
player driven into the pack. `docs/reverse-engineering/ppsspp-debugger.md`'s
watchpoint section is the mechanism; a control watchpoint on a craft's own
rigid-body position (thousands of hits) ran alongside the whole time to prove
the instrument was live throughout, per that page's rule that a quiet
watchpoint and a working one that saw nothing look identical.

**Correction, 2026-08-27: that control watchpoint's own craft address was
computed with a wrong offset, `scripts/psp-watch-pending-impulse.py`'s
`ENTITY_TO_CRAFT = 0xFC0` added straight to `entities[0]`.** It happened to
land on a valid, live-written rigid body that day, which is why the control
fired and read as corroboration - but checked against a *known* player craft
address, that formula resolves 7 of 8 live `Ship_ApplyCollisionImpulse` a0
values to out-of-RAM-range garbage, and the one slot that happened to work
was not the player. **`Ship_ApplyCollisionImpulse`'s own a0 is the entity
directly** - the same object reached elsewhere via `craft+0x1c4`
(shield.md/camera.md's `ENTITY_POINTER`) - and `craft` is recovered by
*dereferencing* the reciprocal owner pointer, `*(entity + 0x94)`, not by
adding a constant to `entity`'s own address. Confirmed both directions live:
`*(entity+0x94) == craft` for the known player craft, and - the stronger
check, since a wrong pointer would not coincidentally satisfy a physics law -
`entity+0x790` matches `0.075 * dot(fwd, vel) + entity+0x7c` to float
precision only when `entity` is resolved this way. Fixed in
`psp-watch-pending-impulse.py`; the day's actual finding (the two writers, the
addresses, the pending-impulse mechanism) is untouched, since the control
watchpoint firing was corroboration, not load-bearing evidence for either
writer's identity.

Three of the eight armed craft took a hit during one drive. Every hit logged
one of two program counters, immediately followed by a **write** from
`Ship_ApplyCollisionImpulse` itself (`0x0883f3d0`/`0x0883f398`/`0x0883f410`) -
the zero-on-consume this page already reads - landing on the same watched
address a beat later. That is the consumer this page already reads,
corroborating the target address rather than a coincidence.

#### `Weapon_PostBlastImpulse` (`0x0886794c`), confidence 82

The more frequent of the two (5 of 6 logged hits). A short, straight-line
function - no loop, disassembled and read instruction-by-instruction because
the decompiler would not complete on it (nor on `Body_ResolveContactPair` or
`FUN_08868ea4` below, checked directly against a function this page decompiled
cleanly on 2026-08-11, so this is the decompiler failing on this database
session rather than these three functions being unusual).

Signature as called: `(craftArray, sourceIndex, targetIndex)`, all three plain
values, not pointers to a manifold. `craftArray + sourceIndex*4 + 0x64` gives
a source entity, call it `S`. `craftArray + targetIndex*4 + 0x44` gives, after
one indirection, what this function reads as the target, call it `T` - and it
is `T+0x110` that gets written - **what is measured, and no more**: the write
instruction's operand computes `T + 0x110`, and the live watchpoint (armed at
`*(entity+0x4c)+0x110`, `Ship_ApplyCollisionImpulse`'s own addressing) fired at
exactly that address, so `T+0x110` really is the pending-impulse slot for
whatever entity `T` names, corroborated at runtime rather than only in the
static trace.

**Identified 2026-08-26: `stats` is the per-speed-class `<WeaponStats>` struct,
and the four offsets this function spends are the Mine's.** The block
`WeaponStats_ParseMine` (`0x0880d124`) writes runs `+0xe8`..`+0x100`, and the
four fields read below land on it in four matching roles:

| read | as | is |
| --- | --- | --- |
| `stats->0xe8` | accumulated into `T->0x120` | `<Mine>` `damage` |
| `stats->0xec` | the falloff's radius | `<Mine>` `blastradius` |
| `stats->0xf0` | the impulse's magnitude | `<Mine>` `blastforce` |
| `stats->0xfc` | accumulated into `T->0x130` | `<Mine>` `slowdown_time` |

**The fourth is the cross-check that makes this more than four numbers lining
up.** `+0x130` was already recorded across this tree - before anyone knew what
`+0xfc` was - as the consumer of the unspent mechanic behind
`<Global slowdown_limit>`. It is `slowdown_time`'s accumulator, and it was
identified from the other end.

Two consequences:

- **The table's identity, which step 1 below leaves open, is settled**: it
  resolves to the weapon stats struct `WeaponStats_Parse` fills, not to some
  other per-weapon record. What `S->0x40` selects is still open, and it no
  longer matters much - every entry has to reach the same struct for these
  offsets to mean anything.
- **This whole chain is the Mine's blast.** `0x0886794c`, its caller
  `Mine_SweepCraftTrigger` and *its* caller `MinePool_Update` all sit in `0x08867xxx`, which
  is `Weapon_DropMines`' own subsystem, and the fuse `MinePool_Update` counts down
  at `+0x48` is the one `Mine_Init` (`0x08859ac8`) loads `<Mine> timetodie`
  into. See [mine.md](mine.md). `MinePool_Update` is **still not renamed** - see
  that page for the one measurement that resists it.

Raised to **82** on that basis. What holds it off 84 is listed under "what is
not verified": `stats->0x368`'s tri-state, and what `T->0x120` and `T->0x124`
are consumed by. **`T->0x130`'s consumer is no longer open** - recovered
2026-09-06, it is drained once a tick into the victim's slowdown timer and
clamped there to `<Global slowdown_limit>` by `Ship_AddSlowdown`
(`0x08848690`); see [engine.md](engine.md).

**Full instruction-level re-read, 2026-08-19** (`disassemble_bytes` over
`0x0886794c`-`0x08867b4f`, the whole function body), corrects and extends the
first pass:

1. `S->0x40` indexes a global table (`0x0885bff0`, itself image-base-relative
   in the raw bytes - `0x00057ff0` plus `0x08804000`) of pointers, one per
   weapon type; call the pointed-to block `stats`. Shaped exactly like a
   per-weapon stats block (compare `WeaponAIstats` in
   `docs/reverse-engineering/ppsspp-debugger.md`'s watchpoint section, a
   different table with the same "index through a global, read named floats"
   shape), read at `+0xe8`, `+0xec`, `+0xf0`, `+0xfc` and branched on
   at `+0x368`.
2. **Correction: the tri-state branch reads `stats->0x368`, not `source->0x368`.**
   The first pass misattributed this field to the source entity; the
   instruction sequence is `S->0x40` → table lookup → `stats` pointer → `lw
   a0, 0x368(a0)`, three loads deep from `S`, landing on `stats`, not on `S`
   itself. **This means the field
   [HANDOVER.md](../../../../HANDOVER.md) flags as "the shield path's last
   unmeasured field: `entity + 0x368`" is a different field from this one** -
   that entry stands unchanged, and this page's own prior claim that the two
   were the same field is withdrawn. What the tri-state actually gates,
   corrected: **`T->0x124 = 1` when `stats->0x368` is `0` or `2`, skipped only
   when it is `1`** (traced through the full three-way branch, not "when it is
   not `0`" as the first pass had it - a case dispatch that sets a boolean
   from `tri == 0 || tri == 2` is easy to misread as `tri != 0` from a partial
   trace). Still unread: what `stats->0x368`'s three states mean, and what
   `T->0x124` is consumed by. A per-weapon-type flag (rocket vs. mine vs.
   missile behaving differently) is a better fit now than a per-source-craft
   one, but that is still a guess.
3. `S->0x90` is the source position - found by resolving the call at
   `0886798c`'s `jal`: raw operand `0x00055cd4`, real address
   `0x08859cd4` after the same image-base correction, a **three-instruction
   leaf** (`a0 += 0x90; *a1 = *a0; jr ra`) that is exactly `Vec4
   GetPosition_q(entity, out)` and nothing more. **Named `Entity_GetPosition`
   2026-08-26** - three instructions with one possible reading is as settled as
   a function gets. The first pass did
   not resolve this call at all.
4. `d = |T->0x50 - S->0x90|` (`vsub.q` then `vdot.t`/`vsqrt.s`) - the first
   pass's "target_position" is `T->0x50` specifically, and it is the **same**
   subtraction reused for the direction below, not two separate reads as
   steps 1 and 4 of the old list implied.
5. `T->0x120 += stats->0xe8` - an accumulator on `T`, read nowhere in this
   function; a shake or cooldown timer is the obvious guess, unread.
6. `falloff = 1.0 - d / stats->0xec` - a linear falloff over a radius, not
   clamped here (a hit outside the radius drives `falloff` negative; nothing
   in this function stops that, so either the caller gates on distance first
   or a far hit posts a negative-magnitude impulse - unread).
7. `direction = normalize(T->0x50 - S->0x90)` - the same difference vector
   step 4 already computed, guarded against a zero-length vector the way
   `FUN_08868ea4` below does too (`vrcp` on a `MaxFloat`-substituted zero
   denominator rather than a divide-by-zero).
8. `impulse = direction * (falloff * stats->0xf0)`.
9. `*(T+0x110) = *(T+0x110) + impulse` - **accumulated**, via `vadd.q`, not
   overwritten. Two blasts in the same tick stack. The write itself is `sv.q
   C400, 0x0(a2)` at **`0x08867b0c`**, the address every watchpoint hit
   logged.
10. **Three more writes the first pass missed entirely**, all after the
    pending-impulse accumulate and none touching it: `T->0x130 += stats->0xfc`
    (a second, distinct scalar accumulator on `T`, unread consumer);
    `T->0x138 = 4` (a literal, unread - a state or mode tag is the obvious
    guess); `T->0x13c = S->0x40` (records the *source's* weapon-stat index
    onto the target - "what hit me last" bookkeeping is the obvious guess,
    unread). None of these three feed `Ship_ApplyCollisionImpulse` or
    anything else this page has read, so they stay measured-and-unported.

**What `T` actually is - settled, 2026-08-19, at a live breakpoint.** The
static read above left this as an open contradiction: `T+0x50` is used exactly
the way a world position is used, but `rigid-body.md`'s own offset table puts
`body+0x40..0x70` as the inverse inertia tensor, body space - so if `T` were
the body pointer, `T+0x50` should be tensor storage, not a position, and the
two readings could not both hold.

A live check settles it in favour of `T` being the body pointer. Method: a
`Ship_ApplyCollisionImpulse` breakpoint enumerated all eight live craft
entities and each one's body pointer (`*(entity+0x4c)`), same as the original
two-writers hunt; a second, execution breakpoint at `0x08867aa8` (right after
`Weapon_PostBlastImpulse_q`'s `lw a2, 0x44(s0)` loads `T`, before the `+0x110`
`addiu`) caught a real AI-on-AI blast during a driven Single Race. At the hit:

```
T (a2)  = 0x09ba1a80  -- exactly the body pointer already enumerated for one
                         of the eight craft (entity 0x09b41790)
T+0x50  = (-668.16, 7.92, 139.64, 1.0)  -- track-scale, matches the craft
                                            positions read moments earlier
                                            (e.g. -132.30, -49.58, -175.27)
T+0x110 = (0.0, 0.0, 0.0, 1.0)          -- resting, consistent with a tick
                                            with no pending impulse yet
```

`T` is the body pointer, confirmed by direct pointer equality against the
enumerated list, not inference. `T+0x50` holds a value that is unambiguously
position-shaped and position-scaled for the craft it belongs to. So
`Weapon_PostBlastImpulse_q` really does read `body+0x50` as this craft's world
position - which sits in genuine, unresolved tension with `rigid-body.md`'s
own confidence-**88** reading of `body+0x40..0x70` as a single 4x4 inverse
inertia tensor, body space. That reading is not weak: it is backed by
`Body_Integrate` actively *consuming* the block every sub-step
(`vtfm3.t`/`vscl.t` off `body+0x40`, the result cached to `body+0x80..0xb0`
and read again by `Body_ApplyImpulseAtPoint`), not merely by
`Body_SetBoxInertia` zeroing it at construction.

**Checked further, same session, and the contradiction stands rather than
resolves.** `Body_SetBoxInertia`'s diagonal patch-back (`disassemble_bytes`
over `0x0884e218`-`0x0884e22c`) writes three scalars at `+0x40`, `+0x54`,
`+0x68` - stride `0x14` apart, exactly what a row-major 4x4 with `0x10`-byte
rows at `+0x40`/`+0x50`/`+0x60`/`+0x70` predicts for its own diagonal
(`row_base + column*4`: `0x40+0`, `0x50+4`, `0x60+8`). The constructor's own
arithmetic requires row 1 to start at `+0x50` for `+0x54` to be its diagonal
entry - so this does not weaken `rigid-body.md`'s tensor reading, it
independently confirms the construction-time layout. Which makes the runtime
observation sharper, not softer: for an axis-aligned box, the off-diagonal
terms of row 1 (`+0x50`, `+0x58`, the ones this session read as `-668.16` and
`139.64`) should be `0.0` forever after construction, and they visibly are
not. Something writes real, non-zero, per-craft data into that row at
runtime, and `Weapon_PostBlastImpulse_q` reads it as this craft's position.
Left as a genuinely unreconciled contradiction, not a range-label
imprecision: the next check is whether `Body_Integrate`'s `vtfm3.t` reads all
four quad-words as one matrix or only three (a `.t` transform is 3x3; which
three rows it actually addresses from a `+0x40` base is not yet read), and
what writes `body+0x50` every tick if it is not the tensor's own math - the
integrator's own position update is the obvious candidate, given what this
function reads there.

**Separately, and read with a caveat this time.** The same live check also
read `body+0x30` (`rigid-body.md`'s own `Body_AddForceAtPoint` comment, `a0 =
body+0x30 ; position`) for all eight craft - but **at the start line, before
the countdown**, not at the mid-race moment `T+0x50` was sampled. Every
craft's value clustered near `(0, 0.7-0.75, 0)`, unit-scale. That is not a
controlled comparison against the mid-race `T+0x50` reading - a parked grid
sitting close together in some local frame is also a plausible explanation for
tight clustering, and `rigid-body.md` already documents `Body_Translate` doing
`body->position(+0x30) += ...`, i.e. a field that does accumulate like a
position. So this is not evidence that `body+0x30` is not position, only a
recorded observation from one uncontrolled sample: worth a same-breakpoint,
mid-race re-read before anyone treats it as a finding.

**Why 68, and the `_q`, unchanged despite settling `T` and reading the
caller.** The write site, its accumulate-not-overwrite semantics and the
falloff formula are now traced across the whole function body, the
source-position helper is resolved, `T`'s identity is now measured rather
than disputed, and the caller (`Mine_SweepCraftTrigger`, below) is now fully read
rather than found-but-unread - genuine gains, and `targetIndex`'s origin (a
range-checked sweep over every craft) is settled, not guessed. What still
holds it under 70: the `stats` table's identity and its
`sourceIndex`/`targetIndex` calling convention are still read off this
function alone with no second independent site to cross-check; the
`stats->0x368` branch's three cases are not understood, only observed; and
the trigger two hops further up - what arms a craft's fuse timer and what
calls `MinePool_Update` each tick - is still open, so "a rocket, a mine or a
missile" is narrowed (see `MinePool_Update`'s own section for why a mine now
fits best) but not confirmed.

#### A second writer at `FUN_08868ea4` (`0x08868ea4`), not renamed

The other logged PC, once. Also decompiler-resistant, and only partially read
by hand: it loops (`t7` against a bound read through a `lui`/`lw` pair shaped like a
`$gp`-relative access - the same pattern [HANDOVER.md](../../../../HANDOVER.md)
already flags as unreliable to address literally from its displayed
immediate, so the loop's actual bound is unread), and inside the loop
computes `*(cursor+0x48)+0x110` as its target address, where `cursor` starts
at the function's own `a0` and advances by one word (`4` bytes) per loop
iteration - the same `+0x48` offset `Weapon_PostBlastImpulse_q` reaches
through `+0x44`, one word apart, which is consistent with either of two
readings this project has not distinguished: a cursor walking successive
*entities*' pending-impulse pointers (each entity's own `+0x48` slot, one per
iteration), or a cursor walking consecutive *fields* inside one entity
(`+0x48`, `+0x4c`, `+0x50`, ...) that happen to alias the pending-impulse
offset on one particular iteration. Nothing read here settles which, nor what
the loop is walking a list *of*. That shape - iterate something, post an
impulse to each entry - still reads like the rival-contact half of "weapon or
rival-contact code" the way `Weapon_PostBlastImpulse_q` reads like the weapon
half, but it is a guess about the shape, not a measurement. Confidence on that
reading: under 50, so no name - `FUN_08868ea4` stays as it is rather than
guessing `ShipContact_PostRivalImpulse` or similar. **Two callers found, both
unread**: `FUN_08868a10` (`0x08868ad4`) and `FUN_088690fc` (`0x08869450`) -
same image-base-relative search as `Weapon_PostBlastImpulse_q`'s caller
above. Left for whoever picks the loop bound, the list identity, and these two
callers apart.

#### `FUN_08868a10` and `FUN_088690fc`, `FUN_08868ea4`'s two callers, read 2026-08-25

Both decompile cleanly (unlike everything above on this page); read from that
output rather than disassembly. Both call sites resolve the same way the rest
of this page's `jal` targets do: `func_0x00064ea4`'s relative operand plus
this program's `0x08804000` image base is `0x08868ea4`, i.e.
`FUN_08868ea4` itself - the same check `search_instructions` on the
relative operand already used to find these two functions as callers in the
first place.

**`FUN_08868a10(craftArray, impulse)`**, `0x08868a10`-`0x08868b0b`: a fixed
`0x30` (48)-iteration loop over a pointer array based at `craftArray+0x68`
(`entity = *(craftArray + 0x68 + i*4)`, `i` from `0` to `47`) - a **third**
parallel entity-pointer array on `craftArray`, distinct from the `+0x64` one
`Mine_SweepCraftTrigger` sweeps and the `+0x48` one `FUN_088690fc` sweeps below; this
page has still not settled whether the three are independent lists or views
into the same one at different strides. For each `entity`, a gate
(`func_0x0005abdc(impulse, entity)`, unread, real address `0x0885abdc`)
decides whether this entry is hit at all. When it is: `impulse+0x8`, compared
against the sentinel `-1`, picks between two branches that both end up
building the same `local_30`/`local_2c`/`local_28` 12-byte vector from
`impulse+0xc`/`+0x10`/`+0x14` (so `impulse` itself is a small struct - a
target index or `-1` "no specific target" sentinel at `+0x8`, an xyz vector
at `+0xc..+0x18`) and both set a flag on `entity+0x3c` (`|= 0x4` on the `-1`
path, `|= 0x24` otherwise) - the same bit `Weapon_PostBlastImpulse_q` and
`Mine_SweepCraftTrigger` set on their own "this connected" flag, corroborating that
`entity+0x3c` is a shared flags word across all of this page's contact
paths, not a per-function coincidence. The non-`-1` branch additionally calls
`func_0x00065054(craftArray, *(impulse+0x8), i)` (unread, real address
`0x08869054`) before setting its flag - `FUN_088690fc` below calls the same
function at the equivalent point, so whatever it does is common to both
callers, not specific to either. Both branches then call
`func_0x00064d50(craftArray, &local_30)` (unread, real address
`0x08868d50`) and finally `FUN_08868ea4(craftArray, &local_30,
*(entity+0x4c))` - `entity+0x4c` is the same "gives a pointer" field
`Ship_ApplyCollisionImpulse` reads as the body pointer, so this caller hands
`FUN_08868ea4` a body, not an entity, as its third argument.

**`FUN_088690fc(craftArray, sourceIndex)`**, `0x088690fc`-`0x0886951b`: reads
`source = *(craftArray + sourceIndex*4 + 0x68)` (the same `+0x68` array
`FUN_08868a10` walks, this time indexed directly rather than swept), gates on
a validity check (`func_0x0005ed4c`, the same unread validity function
`Mine_SweepCraftTrigger` calls at its own step 1) applied to `*(craftArray +
*(source+0x40)*4 + 0x48)` - the **`+0x48`** array, a fourth entity-pointer
list. Reads two vectors off `source` (`func_0x0005601c`, unread, real address
`0x0885a01c`) and builds a normalised direction between them (the
zero-guarded normalise idiom: substitute `1.0` before reciprocal when the
length compares equal to zero, rather than dividing by it - the same shape
`FUN_08868ea4`'s own body was read as using, per the note above). Then
sweeps `0..*(0x00577f8)` - a *dynamic* global count, not `FUN_08868a10`'s
fixed `0x30` - over the `+0x48` array, **skipping `i == *(source+0x40)`**:
`source+0x40` read here as "this entity's own index, so the sweep does not
test itself against its own line" corroborates `Mine_SweepCraftTrigger`'s identical
`entity+0x40` field, read there as a per-entity counter/index compared
against its own loop variable the same way. For each candidate that is not
`source` itself: two dot-product bounds checks against the direction vector
(`<= 1.0` and `>= -1.0` - a unit-length slab test along the swept segment
between `source`'s two read vectors), then a cross product against the same
direction, normalised again, and a third dot product bounded to `(-6.0,
6.0)` - read together, this is a swept-capsule proximity test: "is this
candidate within one unit along the segment `source` moved through this
tick, and within six units of the segment itself" is the shape, not
confirmed against a live trace. A passing candidate gets `*(source+0x3c) |=
0x24` (the same combined flag `FUN_08868a10`'s non`-1` branch sets, this
time on `source` rather than the candidate), then the identical pair
`func_0x00065054(craftArray, i, sourceIndex)` and `FUN_08868ea4(craftArray,
&<direction-endpoint vector>, *(source+0x40))` that `FUN_08868a10` calls -
except this caller's third argument to `FUN_08868ea4` is `*(source+0x40)`,
an index, not `entity+0x4c`, a pointer; `FUN_08868ea4`'s own parameter is
therefore not consistently typed across its two callers on the evidence
read so far, which is itself worth flagging rather than silently reconciling.

Confidence on both functions' shape: **60** (the flag bits, the shared
`FUN_08868ea4`/`func_0x00065054` call pair, and the `+0x40` self-index
corroboration are read off two independent decompiles and agree with each
other and with `Mine_SweepCraftTrigger`'s established fields); **under 50** on what
either function is *for* semantically (a name like
`ShipContact_ApplyImpulseSweep` is a guess about the swept-capsule reading,
not a measurement), so neither is renamed. `func_0x0005abdc`,
`func_0x00065054`, `func_0x00064d50` and `func_0x0005601c` are all still
unread past what this pass needed to trace the vector/flag flow through
them.

### `Ship_ApplyCollisionImpulse` (`0x0883f274`), read at instruction level, 2026-08-19

`engine.md` already carried this function's behaviour as a confidence-85
summary (the forward-axis projection, the Shield gate, `craft+0x290 += 0.5`).
Read in full off its disassembly - the decompiler would not complete on it
either, same as every function on this page checked today - it comes apart
into six steps, `s0` holding the function's own `a0` (called `entity` below)
throughout:

1. **The zero test.** `*(entity+0x4c)` gives a pointer; `+0x110` off it is the
   pending vector. Read component-wise - `x != 0` short-circuits the other two
   checks, `y` next, `z` last - and if all three are `0.0`, jump straight to
   the function's cleanup with nothing touched. This is why a live watchpoint
   only firing on three of eight craft this session is not "five armed
   watchpoints were dead": most craft simply had nothing pending that tick.
2. **The Shield gate.** `*(*(entity+0x4c)+0x1b8) & 0x10` - if set, skip both
   the projection and the timer arm below and go straight to step 6. This is
   the field `engine.md` already read as `craft->0x1b8`; whether it is really
   the same struct `weapon-fire.md` calls `entity+0x1b8` (the fire-request
   word, read one indirection shallower) or a same-shaped field on a distinct
   struct is not settled here - see "Not determined" below.
3. **The projection, and it really is what the summary said.** `magnitude =
   |pending.xyz|`; `forward = *(*(entity+0x794))` (`+0x794` is already read
   elsewhere as the ship's scene node - [`camera.md`](camera.md),
   [`exhaust.md`](exhaust.md), [`missile.md`](missile.md) all cite it, and its
   first quad reads as an orientation row here, consistent with a scene node's
   transform); `sign = dot(forward, pending.xyz) < 0 ? -1 : +1`; the pending
   vector's storage is then **overwritten in place** with `forward * (sign *
   magnitude)`. The original direction is discarded entirely - only its
   magnitude and which way it pointed relative to the ship's own forward axis
   survive. "Scales the ship's own forward axis by the impulse magnitude
   rather than using the impulse direction" is exact, not a summary.
   **Corrected 2026-11-26: the row is the craft's left row, not forward.** The
   arithmetic above stands; the name does not. `*(entity+0x794)`'s first row is
   the left row ([`camera.md`](camera.md), 93), and a live capture of 11 drains
   puts every velocity change on that row
   ([below](#the-drain-pushes-along-the-side-row-measured-2026-11-26)). Read
   `forward` in this step as `left`.
4. **The impulse is applied through `Body_ApplyImpulseAtPoint` (`0x0884d64c`)**
   - the same function [the pair path below](#what-it-does-with-the-impulse)
   uses, called `(body = *(entity+0x794), point = a1, impulse = &pending)`.
   `a1` is the whole function's own second parameter, passed through
   unexamined the entire way - what the caller supplies as a point is not
   read here.
5. **The timer arm.** `*(entity+0x94)` is already established as the
   entity-to-craft back-pointer ([`shield.md`](shield.md) reads a live example
   at the identical `0xfc0` offset this page's own watchpoint session
   measured between "entity" and "craft" independently). `craft->0x290 +=
   0.5` there - `STUN_PER_CONTACT` in `crates/physics/src/wall.rs`.
6. **The consume.** Whether or not the Shield gate fired, `*(entity+0x4c)+0x110`
   is overwritten with a constant quad read out of `.rodata` (read live as all
   zero, matching every idle craft this session's watchpoint saw as `(0, 0, 0,
   1)` before a hit and presumably `(0, 0, 0, 0)` or similar after - not
   independently confirmed which).

Confidence **85** on the mechanism (matches `engine.md`'s existing figure; the
instruction trace adds detail, not a different reading), lower on `a1`'s
identity (unread) and on whether step 2's struct is the same one
`weapon-fire.md` names (undetermined, see below).

#### Its call target needed the image base added by hand - Ghidra's own bytes are pre-relocation

**The trap that cost the most time today, and the diagnosis took a wrong turn
before landing right.** Ghidra's stored bytes for the `jal` at `0x0883f3e0`
(`read_memory`: `93 25 01 0c`) decode, by the ordinary MIPS J-type rule
(`target = ((addr+4) & 0xF0000000) | ((word & 0x03FFFFFF) << 2)` - the high
bits are `0` for every PSP text address in this build), to `0x0004964c` - a
small, sub-`0x08000000` address nowhere in this program's loaded text.
Reading the same address **live**, in the running emulator
(`Debugger.read(0x0883f3e0, 4)`), returns *different* bytes - `93 35 21 0e` -
decoding to `0x0884d64c`: `Body_ApplyImpulseAtPoint`, already named, already
the function this call site should sensibly reach.

The reconciliation: `0x0004964c + 0x08804000 = 0x0884d64c`, where
`0x08804000` is this program's own image base
(`get_current_program_info`'s figure at the top of every session). Checked
against a control - all **six** `jal`s inside `Body_ResolveContactPair`,
calls to `Body_Translate`, `Body_ApplyImpulseAtPoint` and `FUN_0884dc60` this
project has trusted since 2026-08-11 - and the same addition recovers the
live-verified target from Ghidra's static bytes at every one of them,
including the exact pair this page's tail-call row already cites
(`0x499f8 + 0x08804000 = 0x0884d9f8` is `Body_Translate`; `0x49c60 +
0x08804000 = 0x0884dc60` is `FUN_0884dc60`) - so that earlier finding was
right, not lucky.

**So this is not database corruption.** Ghidra's stored instruction bytes
hold the **pre-relocation** `R_MIPS_26` target field - the raw word-address
bits an `R_MIPS_26` relocation entry is meant to patch - while the bytes
PPSSPP's loader actually runs are **post-relocation**, patched at load time.
Ghidra's importer evidently set the image base correctly (every address this
page cites by name resolves fine) without applying that relocation to the
`jal` instructions' own encoded bits. **The rule going forward**: a `jal`
target read from Ghidra's *static* disassembly needs the image base added by
hand - `target = image_base + ((word & 0x03FFFFFF) << 2)`, no `(addr+4) &
0xF0000000` term, since the field itself is unrelocated. A `jal` target read
from *live* memory needs the ordinary hardware rule instead, since the
relocation is already applied there. Mixing the two - which is what the first
pass through this investigation did, computing `0x08800000 + 0x0004964c` by
hand and landing inside `Ship_UpdateCraft` instead of at a real function - is
the actual trap; the fix is not a health check, it is remembering which of
the two addition rules the bytes in front of you were produced by. Prior
static readings that cited a call target by number are mechanically
recoverable with this constant, not suspect.

**Left open**: whether this is a general PSP-ELF-relocation trait or specific
to how this project's importer step handled `BOOT.BIN`, and whether it
explains anything about the decompiler failing on every function this session
tried to decompile (including `Body_ResolveContactPair` itself, clean in
2026-08-11) - no evidence ties the two; unapplied `jal` relocations would not
on their own explain a decompilation failure, so treat the decompiler outage
as a separate, undiagnosed thing rather than the same bug.

**One part answered 2026-08-27: within this program, it is every `jal`, not
some of them.** A separate pass (closing
[the unrelocated-address thread](../../../../HANDOVER.md#working-rules-that-were-learned-expensively))
found and retracted a competing claim that the wart was regional; a full
`search_instructions` sweep found zero `jal` targets anywhere in
`psp-pulse-usa`'s `BOOT.BIN` that render already-relocated (`0x08`-prefixed),
out of 524,728 instructions scanned. Whether the *same* is true of the other
three PSP imports, or of a PSP-relocatable-ELF import in general, is still
untested.

### `FUN_0883f540` (`0x0883f540`-`0x0883f7b7`): `a1` is the ship's own position

**Read 2026-08-19.** `Ship_ApplyCollisionImpulse`'s caller, and it settles the
`a1` question: this function reads `s1 = *(entity+0x794) + 0x30` early
(`entity+0x794` is the ship's scene node, already established via
[`camera.md`](camera.md)/[`exhaust.md`](exhaust.md)/[`missile.md`](missile.md)),
carries `s1` unchanged through three other calls, and passes it as `a1` at the
`Ship_ApplyCollisionImpulse` call site (`0x0883f5a0`/`0x0883f5a4`). The scene
node's own layout, read off this same function's copy loop at
`0x0883f720`-`0x0883f758` (four `lv.q`/`sv.q` pairs at `+0x00`, `+0x10`,
`+0x20`, `+0x30` into `entity+0xf70..0xfa0`), is three 16-byte orientation
rows followed by a fourth: **`+0x30` is the scene node's world position.** So
`a1` is the ship's own current position - not a contact point, not anything
weapon- or rival-supplied. `Body_ApplyImpulseAtPoint`'s lever arm
(`point - body.position`) is therefore zero by construction for every call
this project has found, which is why [`crate::wall::apply_pending_impulse`]
applies the impulse as a pure linear push with no angular term: not an
approximation, a structural fact of the one caller that exists.

`FUN_0883f540` itself is a ship's per-tick combat-reaction dispatcher, not
collision-specific - worth recording so the next reader does not mistake it
for a second contact-response function. In call order: `FUN_0883efb4`
(unread), `Ship_ApplyPendingWeaponDamage` (`0x0883f13c`, already named and
already cited by `crates/physics/src/damage.rs`'s own module doc), a third
"pending scalar, consumed once" function at `FUN_0883f228` (unread as a
function, but its own body is small and clean: `if (*(entity+0x4c)+0x128) >
0.0`, call `Ship_AddShield(entity)`, then zero that field - a *fourth*
pending-value slot on the same struct, this one arming a shield grant, unread
beyond that), `Ship_ApplyCollisionImpulse`, then weapon-fire bookkeeping
(`Ship_AcquireLock`/`Ship_FireHeldWeapon`, gated on `*(entity+0x4c)+0x1bc`
being `1` or `10`), `FUN_08844ec4` (unread), `FUN_0883f424` (unread), and
`Ship_State` (`0x0883e64c`, already named) - plus a large branch on the same
`+0x1bc` state building what reads like HUD hit-notification text, not
chased.

### `Mine_SweepCraftTrigger` (`0x08867b50`-`0x08867f1b`): `Weapon_PostBlastImpulse_q`'s caller, and it settles `targetIndex`

**Read 2026-08-19.** Disassembled in full (decompiler resistant, same as
everything else on this page today). Signature `(craftArray, sourceIndex)` -
no target argument at all. It sweeps `0..*(0x0885b7f8)` (a fixed global -
a different count source than `MinePool_Update`'s own `craftArray+0x164`, which
turned out live to be `1`, not a craft count at all - see that function's own
section) as *candidate targets* over `craftArray`; whether `*(0x0885b7f8)`
itself resolves to `8` is not independently measured here, but the *target*
half of this sweep is corroborated another way - the live check settling
`T`'s identity (two sections up) confirms at least one real candidate this
sweep selects lands on a genuine craft. For each candidate:

1. Skip if a validity check (`FUN_0005ed4c` real address, unread) rejects the
   candidate.
2. **A box pre-check**, axis by axis: reject unless the candidate's position
   lies within `±f20` of the source's position on every axis, where `f20` is
   `+0x100` off a per-weapon-type stats entry - looked up through a **fixed
   global weapon-type index** at `*(0x0885bff8)`, not through the source
   craft's own `+0x40` field the way `Weapon_PostBlastImpulse_q` itself
   indexes its `stats`. Whether these two lookups always agree (plausible if
   the global tracks "the weapon type of the blast currently being
   processed") is not shown here - left open rather than assumed.
3. **A sphere check** against the same `f20`, then a **second, separate**
   check against `+0xec` off the *same* fixed-global-indexed stats entry -
   `+0xec` being the exact field `Weapon_PostBlastImpulse_q` itself reads as
   `radius`. Two radii, coarse then precise, both from the same lookup.
4. If both pass: `*(source+0x3c) |= 0x4` (a "this blast connected" flag, set
   on the source, not the target), then **`Weapon_PostBlastImpulse_q(craftArray,
   sourceIndex, candidateIndex)`** - `candidateIndex` is exactly this loop's
   own counter. This settles `targetIndex` completely: it is not chosen by
   any targeting logic in `Weapon_PostBlastImpulse_q` itself, it is handed in
   by whichever candidate this sweep is currently on.

After the loop, unconditionally: a two-call side effect (`0x0885abc4` then
`0x0894c784`, both unread, called with a `100.0` literal and `-1`/`0`
sentinel-shaped trailing arguments - a camera shake or a screen/audio cue is
the obvious guess given the shape, not confirmed), gated on
`*(0x0885b7f8)->0xb8 < 14` skipping it. Measured, not chased further; nothing
here feeds the pending-impulse path.

### `MinePool_Update` (`0x08867370`-`0x0886759b`): the fuse that drives the sweep

**Read 2026-08-19**, following `Mine_SweepCraftTrigger`'s one confirmed caller
(`search_instructions` on the image-relative `jal` operand, same method as
every other caller found this session). Signature `(craftArray, dt)` - `dt`
in `f12`, the leading-float-does-not-reserve-`a0` convention this project has
already seen on `Ship_Damage`. It loops `0..craftArray->0x164` - **corrected
below: measured live at `1`, not `8`, so "every craft" was an unverified
extrapolation from the loop's shape and is withdrawn** - and for each one:

1. `craft->0x48 -= dt`, written back unconditionally - **a per-craft countdown
   timer**, decremented every call.
2. If the timer is now `<= 0.0`: an optional side effect identical in shape to
   `Mine_SweepCraftTrigger`'s own post-loop block (same two unread calls, same `< 14`
   gate, same `source+0x3c |= 0x4` flag - gated here on `*(craft+0x3c) & 0x1`
   rather than always), then **unconditionally** `Mine_SweepCraftTrigger(craftArray,
   thisCraftIndex)` - the expiring craft becomes the blast's `sourceIndex`.

So the chain from `MinePool_Update` down is: `MinePool_Update` counts down whatever
`craftArray->0x164` names (see the correction just below - not a craft
count), and fires `Mine_SweepCraftTrigger` sourced from whichever entry's timer
expires → `Mine_SweepCraftTrigger` sweeps its own candidate targets over `craftArray`
(a different, wider count - see that function's own section above), box-then-
sphere range-checks each one, and calls `Weapon_PostBlastImpulse_q` for every
candidate that qualifies → `Weapon_PostBlastImpulse_q` posts the impulse this
page has already fully read. What arms the timer, and what calls
`MinePool_Update` itself, are both still open - the next two sections narrow the
first without closing either.

**Correction, same session: `craftArray->0x164` is not "eight race craft" -
but `craftArray` the pointer is still the roster.** A live breakpoint at
`MinePool_Update` (`0x08867370`), read for its own `a0` and `*(a0+0x164)`,
measured the count at **`1`** during a driven Single Race with a full
eight-craft grid. "It loops every craft" - this page's own first attempt at
describing this loop - does not survive that measurement: whatever
`+0x164` off `craftArray` counts, it is not a fixed roster size, and the
loop only visits that many entries via `craftArray + i*4 + 0x64`, so it is
not visiting all eight craft as fuse-bearers either. That is a narrower claim
than it first looks, though: it says `+0x164` is not a craft count, not that
`craftArray` itself is some other base entirely. The pointer keeps flowing
unchanged into `Mine_SweepCraftTrigger` and then `Weapon_PostBlastImpulse_q`, and
*that* function's own target identity was independently settled at a live
breakpoint two sections up, by a completely different route (enumerating
craft off `Ship_ApplyCollisionImpulse`'s own `a0`, not through `craftArray`
at all) - `T` matched a real craft's body pointer by direct equality, which
would not hold if `craftArray` itself were some other pool. So the open
question is narrow and specific: what `craftArray->0x164` actually counts,
not what `craftArray` is a base of. **One guess it rules out rather than
supports: "mines currently armed."** The breakpoint was hit right after
loading into the race, before any craft had fired a weapon - no mine could
have been armed yet - and the count still read `1`, not `0`. A count of `1`
taken that early is at least as consistent with "the player's own craft" (the
watchpoint script that follows enumerates entity `0` at this same point and
it is the one whose `+0x48` gets hit repeatedly) as with any mine-related
count. Left open rather than guessed at.

### `FUN_08863a20` (`0x08863a20`-`0x08863ba3`): `Weapons_DispatchFire`'s `world+0x44` handler, and it looks like the Mine's own fire handler

**Corrected 2026-08-26: it is the Bomb's, not the Mine's**, and the function is
`Weapon_FireBomb`. Everything read below stands - the negated-forward spawn, the
pool cursor, `+0x40` being the owning craft's index - only the weapon's name
changes. The Mine is the bit-`0x2` handler this section explicitly ruled out.
See [mine.md](../psp-pulse-usa/mine.md), which reads the weapon-id jump table as
a table and finds its entries 8 and 9 out of address order.

**Read 2026-08-19**, chasing `weapon-fire.md`'s own hint: "`world+0x44`'s
handler ... fires *backwards* (`vneg_q` on the craft's forward row), which
reads as a Bomb or a Mine". Disassembled in full - the decompiler fails on it
too. Signature `(subsystem, craft, craftIndex)`, matching the dispatch call
`FUN_08863a20(world+0x44, craft, i)` `weapon-fire.md` already documents. In
order:

1. Sets bit `0x2` on `subsystem+0x2c` (an armed/active flag on the subsystem
   itself), clears `craft->held` (`craft+0x1bc = -1`) and its own dispatch bit
   (`craft+0x1b8 &= ~0x100`) - the same "one shot, cleared immediately" shape
   every other fire handler on this page uses.
2. **A pool-capacity gate**: skip spawning entirely if `subsystem+0xc4` (a
   cursor) is `>= 32`.
3. Allocates the pool slot at `subsystem + cursor*4 + 0x44` - **the exact same
   `+0x44` indexing every function on this page has been reading as
   "craftArray-style, index then dereference to an entity pointer"** - and
   sets, on the new entity: `+0x3c = 1` (an active/alive flag, the same
   offset `Weapon_PostBlastImpulse_q` and its own callers read/write as a
   tri-state or bit flag elsewhere on this page); `+0x40 = craftIndex`,
   **the owning craft's own index, not a weapon-type index**; `+0x44` = the
   next value of a global incrementing counter (a unique spawn id).
4. **`+0x40 = craftIndex` corrects an assumption this page was carrying
   forward uncritically.** `Weapon_PostBlastImpulse_q` reads `S->0x40` as
   "indexes a global per-weapon-type stats table" purely from its shape (index
   then dereference); this spawn site shows at least one entity's `+0x40` is
   populated with the *craft's own index*, not a weapon-type enum. The two
   are reconcilable if the table at `0x0885bff0` is keyed **by craft** (each
   of the eight craft's currently-armed weapon) rather than by a flat weapon
   type - consistent with everything read on this page, since a mine's
   source craft and its currently-held weapon type would coincide at the
   moment of firing - but that is an inference from one spawn site, not a
   read of the table's own contents. Left as a correction to the assumption's
   confidence, not a settled fact.
5. Spawns the entity via a call at `0x0885f188(entity, craft's own node+0x30,
   staged_direction)`, where `staged_direction` is the craft's forward row
   **negated** (`vneg.q`) before being passed in - **this is the "fires
   backwards" behaviour `weapon-fire.md` already flagged**, now traced to its
   exact mechanism: not a separate reversed-facing spawn, a literal negation
   of the same forward vector every other weapon fires along. Confirms this
   handler places something *behind* the craft, the shape a dropped mine
   wants and a forward-flying rocket or missile does not.
6. The same `< 14` side-effect gate and the same two unread calls
   (`0x0885abc4`/`0x0894c784`) every function on this page has now shown at
   least once, here with a `20`-literal parameter where `Mine_SweepCraftTrigger` and
   `MinePool_Update` both used `12` - a per-caller intensity/duration argument is
   the obvious guess, unread.
7. Increments the pool cursor.

**`craft->0x48` - the fuse `MinePool_Update` decrements - is written nowhere in
this function.** A clean negative result, not an oversight: every field this
function touches on the new entity is listed above, and `+0x48` is not among
them. The spawn call at `0x0885f188` was the next candidate this page
expected to chase - it did not pan out cleanly; see the next section for why
and for where the search actually landed instead.

**Confidence on "this is the Mine": informed guess, not measured** - and the
guess was wrong; see the correction at the top of this section. The
"fires backwards" mechanism, the subsystem-pool-plus-craftIndex-plus-unique-id
spawn shape, and process of elimination against the Rocket
(`Weapon_FireRocket`), Missile (`Weapon_FireMissile`, `world+0x4c`'s handler)
and Cannon (`Weapon_UpdateBurstFire_q`, the likelier read for the bit-`0x2`
handler per `weapon-fire.md`) all point the same way, but nothing read this
session confirms it against a weapon-select UI string or inventory label.

### A fuse-arming candidate, found by searching for the write directly - unconfirmed

> **Corrected 2026-11-03: this candidate is refuted.** `FUN_0885bf84` is
> `Plasma_Launch` ([plasma.md](plasma.md), confidence 90): the `+0x48` it writes is
> the Plasma bolt's launch speed (`|craft velocity| * 3.6 + stats->launchspeed`,
> `stats+0xbc`), not a fuse and not on a craft. `FUN_0886a920` is its pool's
> allocator (`Plasma_SpawnRemote`). The `+0x164`/`+0x64` pool `MinePool_Update`
> walks is the Mine's own, and its `+0x48` is `mine+0x48`, armed from
> `stats+0xf4` (`timetodie`, [mine.md](mine.md)). No craft-side fuse exists. The
> text below is kept as the record of how the wrong lead arose; the measurement
> that closes the stun question is the last section of this page.

**Read 2026-08-19**, after the register-provenance chase into `0x0885f188`
(the previous section's own spawn-helper call) turned out too ambiguous to
resolve statically - two callers jump directly into that address, past the
function's real prologue at `0x0885efc4`, leaving its expected locals unset
the way normal entry would set them. Rather than force that open question,
`search_instructions` for every `swc1` storing to a `+0x48` offset off a
non-stack register found **`FUN_0885bf84`** (`0x0885bf84`-`0x0885c153`):

```
entity->0x48 = |a2| * 3.6 + weaponTypeRecord->0xbc
```

`a2` is this function's own third argument, a vector whose magnitude is taken
first; the per-type record comes from a **different** global table than the
one `Weapon_PostBlastImpulse_q` reads (indexed the same "count-then-lookup"
way, but a distinct base address and a distinct field, `+0xbc` rather than
`+0xe8`/`+0xec`/`+0xf0`/`+0xfc`). This is exactly the shape a fuse-arming
write should have - a distance- or launch-speed-scaled base time plus a
per-weapon-type offset - and it is a `=`, not a `-=`, consistent with arming
rather than the routine per-tick decrement `MinePool_Update` already reads.

**Its caller, `FUN_0886a920`, is its own pool-allocation function - and its
pool does not obviously match `FUN_08863a20`'s Mine pool.** Read for its
shape only: cap `16` (`FUN_08863a20`'s was `32`), allocates via
`subsystem + cursor*4 + 0x64` (`FUN_08863a20` used `+0x44`) - two real
differences pointing at a **separate pool for a separate weapon type**, not
the Mine's own path read in the previous section. (A third-looking signal
doesn't hold up: this function also tags the new entity `+0x3c = 2` where
`FUN_08863a20` set `1`, but both zero the field first and then set it in the
same two-step shape, which reads just as well as one shared entity layout
using `+0x3c` as a type discriminant as it does as two unrelated pools - the
tag value alone isn't independent evidence either way, so only the cap and
the indexing offset are counted above.) Reached through a two-instruction
trampoline,
`FUN_0886b458` (`0x0886b458`-`0x0886b473`, forwards its third argument into
the second slot too), whose own caller is not found by a static `jal` search
- the same indirect-dispatch shape as `MinePool_Update` itself.

**A static re-read the same session found a positive match that cuts the other
way, though.** `MinePool_Update`'s own decrement instruction - read in full this
time (`disassemble_bytes` over the whole function, not inferred from the
earlier partial trace) - resolves its per-slot entity with `lw s4, 0x64(s3)`,
where `s3` walks `craftArray + i*4` exactly like every pool on this page. That
is the identical `subsystem + i*4 + 0x64` indexing `FUN_0886a920` uses to
allocate the very entity `FUN_0885bf84` arms, and the decrement itself -
`lwc1 f12, 0x48(s4)` / `sub.s` / `swc1 f12, 0x48(s4)` at `0x088673fc`-
`0x08867410` - lands on the exact field `FUN_0885bf84` writes. Two matches,
not one: the slot arithmetic and the field offset both line up. What still
does not line up: `FUN_0886a920`'s own allocation cursor lives at
`subsystem+0xa4` (`sltiu a0, a2, 0x10` gates it against the cap `16` there),
while `MinePool_Update`'s loop bound is `craftArray+0x164` - a different offset,
so this is not proof the two functions read the very same field, only that
they index the very same *shape* of array off what could plausibly be the
same subsystem struct (a rotating write-cursor and a separate live-count on
one struct is an ordinary shape, not a stretch). Confidence moves from
"unconfirmed, pool shape doesn't match" to **"unconfirmed, but the slot
arithmetic and the written field now both match exactly"** - a real
upgrade, not a settled question.

**A live check followed up on this, properly controlled - and it neither
confirmed nor refuted it, for a new and specific reason.** A first attempt
used a halting write watchpoint with no control alongside it, which
`ppsspp-debugger.md`'s own "always arm a positive control" section already
warns reads as indistinguishable from a false negative - so it is not
reported on its own here, only folded into the second attempt below. Redone
per that page's actual recipe - `enabled: False, log: True` at full speed,
plus a positive control watchpoint over 156 bytes of a live craft body
(the same shape as that page's own worked example) running alongside:
caught `FUN_0885bf84` arming a fresh entity, armed the log watch on its
`+0x48` and the control on the craft body, ran free for 90 seconds. The
control counted **30,413 hits** - proof the watch mechanism, the log, and
the emulator were all healthy the whole window, not stalled or wedged. The
target counted exactly **one** hit, `FUN_0885bf84`'s own arming write,
logged correctly with its PC. And yet by the end of the same 90 seconds,
that entity's `+0x3c` tag had changed (`2` to `5`) and its `+0x48` field
held a new value neither `0.0` nor what the arm write had set - meaning
something wrote there, controls says the watch works, and the log has no
line for it. Repeated with a lighter, uncontrolled version of the same
setup on a separate entity, tag changed `9` to `5` inside three minutes;
both changes read as the pool slot being freed and recycled to a different
occupant faster than expected, well inside the two-to-three-minute windows
tried here, and whatever writes a freed slot's memory during that handoff
is not going through the path `CHK Write*(CPU)` logs. **New trap for
`ppsspp-debugger.md`, not just a dead end on this page**: a watchpoint with
a verified-working control can still miss a real write if the writer takes
a different path than an ordinary CPU store - a zero count is not proof of
absence the way the existing "always arm a control" section implies, only
proof the *ordinary* path stayed silent. See
[ppsspp-debugger.md](../../../reverse-engineering/ppsspp-debugger.md#a-controlled-watch-can-still-miss-a-write---the-pool-slot-outlives-the-log-does-not)
for the full account.

So: settling whether `FUN_0885bf84` is really the write `MinePool_Update` needs
is still open, but for a narrower reason now - not "the pool shape doesn't
match" (it mostly does), but "this weapon-instance's slot lifetime is
apparently too short to catch mid-flight with a write watch, and the
watch's blind spot for however it gets recycled is itself unexplained".
Reading what `+0xbc`'s per-type table actually enumerates, finding
`FUN_0886b458`'s own caller, or catching a slot at the *moment* it is
armed and reading its `+0x48` on every single tick thereafter (rather than
trusting a watchpoint to report absence) are the concrete next steps.

### Not determined, again

- **Whether step 2's Shield flag and `weapon-fire.md`'s `entity+0x1b8`
  fire-request word are the same struct or two different ones that happen to
  share an offset.** `weapon-fire.md` reads the flag word one indirection
  shallower (`craft+0x1b8` direct) than this function does
  (`*(*(entity+0x4c))+0x1b8`); reconciling the two needs either a struct dump
  at both addresses or a live comparison, neither done here.
- **What `*(entity+0x4c)+0x1bc`'s states mean**, beyond `1` and `10` gating a
  weapon-fire-bookkeeping call and the HUD-text branch above - a full case
  read of `FUN_0883f540` past what this pass needed.
- **`Weapon_PostBlastImpulse_q`'s caller chain is now read two hops up**:
  `Mine_SweepCraftTrigger` and its own caller `MinePool_Update` (the fuse driver), both
  above. Still unread: `FUN_08868a10` and `FUN_088690fc` (the second writer's,
  two call sites), `FUN_0883f540` (`Ship_ApplyCollisionImpulse`'s - now partly
  read above, but its own five unread callees are not), what arms
  `craft->0x48`'s fuse in the first place, and whatever calls
  `MinePool_Update` itself every tick (not found via a static `jal` search -
  see that section for why an indirect/table dispatch is the working guess).
  Reading the second writer's callers is what would identify its own trigger
  and confirm the consumer's calling context beyond the `a1` answer above.
- **What is still not wired.** `Ship_ApplyCollisionImpulse` has a Rust port -
  [`crate::wall::apply_pending_impulse`] - and so does
  `Weapon_PostBlastImpulse_q` - [`crate::wall::post_blast_impulse`], both
  correct and tested against directly-supplied inputs. But nothing in this
  crate calls `post_blast_impulse`: `Mine_SweepCraftTrigger` and `MinePool_Update` are read
  well enough now to know exactly *how* a blast is dispatched and *why*
  `targetIndex` is whatever it is, but not well enough to know *when* one
  actually fires - the fuse-arming site and the per-tick caller feeding
  `MinePool_Update` its `dt` are both still open. The second writer has no port
  at all. So `pending_impulse` is still never set by anything in this crate,
  and `apply_pending_impulse` stays a correct, tested, but fully inert no-op
  end to end.

### `0x08815ccc` is a stub, but it is not what a pair of craft dispatches to

**Read 2026-08-11 as "box proxy against box proxy is a stub, so craft-to-craft
contact does not come from the narrowphase"; corrected 2026-08-25 - the
kind/shape labels behind that reading were backwards.** `0x08815ccc` itself is
still exactly what it was read as:

```
08815ccc  jr    ra
08815cd0  _nop
```

Two instructions, reports nothing, ever, Ghidra does not even claim it as a
function. Confidence **90** on that fact alone stands.

**What changed is which pair reaches it.** `collision.md`'s own dispatch
reading has been corrected: `Collision_DispatchPair`'s shape-kind values are
`1 = mesh`, `3 = box`, not the reverse this section relied on, and the box
collider's classifier is now read directly - a two-instruction stub of its own
(`jr ra; li v0, 0x3`, confidence 92) wired into every box collider
unconditionally. So `0x08815ccc` is kind-1-vs-kind-1, **mesh against mesh**
(static track geometry against static track geometry, which has no reason to
need pairwise detection), not box against box. **Craft, being box proxies,
never reach `0x08815ccc` at all.**

What a pair of craft actually dispatches to is `Collision_BoxAgainstBox`
(`0x0881702c`, kind 3 vs kind 3), gated on `world+0x5464` - and that function
is **not a stub**. Decompiled in full this pass: a genuine fifteen-axis
oriented-box-against-oriented-box SAT test that, on overlap, writes a real
contact (normal, midpoint, penetration depth, both collider indices, both
owner ids, a friction term) into the same `world+0x2450`-counted, `+0x40`-stride
contact array `Collision_AddContact` already documented. Full account on
[collision.md](collision.md#collision_stepnarrowphase-0x088159c0-builds-the-pair-list).

**Settled 2026-09-07, live: both gates are open during a race, and the
function genuinely fires and writes a contact for two craft.** PPSSPP v1.20.4,
`pulse-psp-usa.chd`, a full eight-craft SINGLE RACE grid. Reading `world+0x5464`
during the race gave `1`; reading every one of the eight craft's own box
collider's `+0x68` byte (`craft+0x1cc` -> body, `body+0x3bc` -> collider, per
`Body_SyncBoxCollider`'s own field write) gave `1` for all eight, not a
sample. Two craft were then teleported onto the same point - the same
body-write mechanism `scripts/psp-drive.py place` uses for one craft - and a
breakpoint on `Collision_BoxAgainstBox`'s own entry fired **ten times running**
with `a1`/`a2` resolving through the proxy table at `world+0x2454` (stride
`0xc`) to exactly the two placed craft's colliders, their `+0x60` owner ids
matching the two known craft directly. `world+0x2450`'s own contact counter
read `0` at the first hit's entry and `1` at the very next hit's entry (same
frame, the pair revisited in the opposite order) - the counter incrementing
across the call in between, not just a dispatch with no effect. Full recipe
and readings on
[collision.md](collision.md#collision_stepnarrowphase-0x088159c0-builds-the-pair-list).
**The pending-impulse open item's narrowphase exclusion is retired, not just
reopened**: the narrowphase is confirmed live as a real source of craft-pair
contacts. What still rests on the static reading rather than a live one is the
*consumption* side - that `Body_StepWorld`'s pass 6 is what reads the contact
`Collision_BoxAgainstBox` just wrote and hands it to `Body_ResolveContactPair`;
see "Still not determined" below for exactly what that gap is.

**The consequence for `oag_physics::pair`**: its own doc comment used to claim
"there is no recovered test to approximate" - no longer accurate, and now
corrected there. `Collision_BoxAgainstBox` has been decompiled in full and
compared against `pair::overlap` in the detail this page asked for, and three
differences were found and ported:

- **Only the six face axes ever choose the normal.** The nine edge-edge cross
  products are reject-only in the original - they can throw a pair out as not
  touching, but never supply the contact normal, unlike `pair::overlap`'s old
  all-fifteen-compete shape. They are also tested **unnormalized** (`vcrsp.t`
  feeding `vdot.t` directly, no `vsqrt.s`/`vrcp.s` anywhere in that block), so
  their depth was never even in the same units as a face axis's - the original
  could not have compared them into one running best, not merely chose not to.
- **Each hull's own "up" axis needs to beat *half* the reigning best depth to
  become the normal**; its right and forward axes (and the other hull's right
  and forward) only need to beat it outright. Checked at instruction level
  because a fully-inlined VFPU function is exactly the shape
  `docs/ghidra/workflow.md`'s `lv.q`/`sv.q` trap warns about trusting from the
  decompiler's summary alone: `A.right` seeds the running best unconditionally,
  and disassembly shows exactly two of the remaining five face-axis compares -
  `A.up` and `B.up` - preceded by a real `mul.s` against `f13`, the same
  `0.5f` register loaded once at function entry and reused nowhere else but
  the half-extent computation; `A.forward`, `B.right` and `B.forward` compare
  directly against the running best with no such multiply nearby. So the bias
  is a genuine scalar op on a genuine constant, not a decompiler artifact -
  confidence in this reading is as high as the rest of the function's, **92**.
- **The contact point is the plain midpoint of the two box centres**,
  `(a.position + b.position) * 0.5`, not a support point on the chosen axis -
  a collider's `+0xb0` centre is its body's own position by construction, so
  this reduces to the two bodies' positions unconditionally. Consequence
  carried into `pair.rs`: the lever arm for the angular half of the impulse is
  now always measured from each body's centre to that shared midpoint, never
  out on either hull's surface, so a craft-to-craft graze imparts noticeably
  less spin than the old support-point construction did.

Confirmed unchanged by the same read: **no friction term reaches
`Body_ResolveContactPair`** (this page's own account above already established
that), and the contact is **one per pair**, matching `pair::overlap`'s shape.

### Still not determined

- ~~**What the live session confirmed is the write, not yet the read.**~~
  **Closed 2026-09-10**: `Body_ResolveContactPair` was breakpointed at its
  own `jal` sites during a live eight-craft race and caught consuming real
  contacts between real craft bodies six times, including a staged one - the
  section below. `Collision_DispatchPair`'s own broadphase pairing is still
  unchanged from what `collision.md` already documents, not re-verified.

## Live, 2026-09-10: the pair impulse is applied at the body's own position, not the contact point

**Why this was looked at.** A player of all of the originals reported
craft-to-craft collision in this port as too much spin on a hit against Pulse
PSP, HD/Fury and 2048 alike. The port's `oag_physics::pair` applied the pair
impulse at the contact point with the full angular half, and a real eight-craft
race had logged two first contacts at `vn = -146` and `-157` units/s producing
`-267` and `-276` degrees per second of yaw in one tick. Whether the original
did the same at a comparable `vn` was the open question.

**It does not, and the reason is one register.** `Body_ResolveContactPair`'s
tail, at instruction level:

```text
0884efdc  addiu s3,s0,0x30        ; s3 = bodyA + 0x30   (bodyA.position)
0884f178  addiu a1,s1,0x30        ; a1 = bodyB + 0x30   (bodyB.position) - never rewritten
...
0884f62c  move  a0,s1
0884f630  jal   Body_ApplyImpulseAtPoint      ; (bodyB, &bodyB.position, -j*n)
0884f634  _move a2,s5
...
0884f674  move  a0,s0
0884f678  move  a1,s3
0884f67c  jal   Body_ApplyImpulseAtPoint      ; (bodyA, &bodyA.position, +j*n)
0884f680  _move a2,s4
```

`Body_ApplyImpulseAtPoint` builds its lever arm as `*a1 - body+0x30`
(`0x0884d6dc`-`0x0884d6f8`), so on the pair path `r == 0` exactly, `cross(r, p)`
is zero, `body+0x160` is left as it was, and `body+0x150` is recomputed from the
unchanged momentum. **A craft-to-craft contact imparts no angular velocity at
all in the original.** The one-body path is different: `Body_ResolveContact`
passes the *contact* as `a1` (`0x0884eea4: move a1,s1`), so a wall hit has a
real lever arm and the `0.1`-scaled angular half described above. Only the pair
path is centred.

The denominator still uses the contact point: `r` for the angular compliance
term is `contact.point - body+0x30` on both bodies (`0x0884ef88`-`0x0884ef94`,
`0x0884f124`-`0x0884f130`). So `j` is solved as though the spin were going to
happen, and then it is not applied - the pair-path form of the soft-in-translation
split.

**The PS2 twin does the same.** `Body_ResolveContactPair` (`0x0015e600`,
`SCES_547.48`) calls its applier as `FUN_0015d980(body, body + 0x30, impulse)`
for both bodies - `pauVar1 + 3` on a 16-byte-stride pointer in the decompile.

### The capture

PPSSPP v1.20.4, `pulse-psp-usa.chd`, an eight-craft SINGLE RACE, the player's
craft left on the grid. `scripts/psp-pair-capture.py` arms `0x0884f630`, reads
the registers, the contact record and both bodies, moves the breakpoint to the
return (`0x0884f638`) and reads body B again, then to `0x0884f684` for body A,
and finally follows both bodies' `+0x150` through 20-30 `Ship_UpdateCraft` ticks.
Six contacts: four natural grid-start touches, and two staged by writing the
player's body into a rival's path (the same write `psp-drive.py place` uses).

| contact | `vn` (original's form) | `j` | lever `|contact - body+0x30|` | `a1 == bodyB+0x30` | `omega` delta, both bodies | struck rival's peak `|omega|` over the next 20-30 ticks |
| --- | --- | --- | --- | --- | --- | --- |
| grid 0 | -1.10 | 0.591 | 4.98 | yes | `0.00000` on every axis | 1.1 deg/s |
| grid 1 | -1.10 | 0.534 | 5.27 | yes | `0.00000` | 8.4 deg/s |
| grid 2 | -1.49 | 0.794 | 4.87 | yes | `0.00000` | 18.6 deg/s |
| grid 3 | -0.66 | 0.345 | 4.99 | yes | `0.00000` | 12.8 deg/s |
| staged, tumbling | -0.36 | 0.184 | 1.17 | yes | `0.00000` | 22.6 deg/s |
| staged, rear-end at 99 units/s closing | **-78.5** | **43.17** | 4.59 | yes | `0.00000` | **6.4 deg/s** |

The rear-end row is the measurement the thread asked for: a rival doing 89
units/s ran into a placed craft doing 10 the same way, took `j = 43.17` (its
speed went 89 to 46 in the tick), and its angular velocity did not move across
the call - `(0.0036, -0.0074, -0.0358)` before and after, bit for bit - and
peaked at 6.4 deg/s over the following 30 ticks, all of it the driver steering.
The follow-up peaks in the other rows are cornering yaw from the AI's own
steering (they rise linearly over ten ticks, not in a step), not a reaction to
the contact. `d(v)` equalled `j` exactly on every row, `invMass` being `1`.

The staging itself has a trap worth writing down: the placed craft tumbled at
51-84 rad/s within a tick of the write, whether it faced the rival or drove the
same way. `psp-drive.py place` never showed that on a craft already racing, so
it reads as the un-launched player craft on the grid fighting the write, not a
property of the write. It did not matter for the measurement - the rival is the
struck craft either way - and it produced the one sample that settles the next
point.

### `j` reproduced offline, and what that fixes about the point velocity

With the basis rows (`+0x00..0x30`) and the inverse-inertia block (`+0x40..0x70`)
recorded alongside, the original's `j` recomputes from its own inputs. Three
candidate conventions for the point velocity, against the two staged rows:

| point velocity | tumbling `j` | rear-end `j` |
| --- | --- | --- |
| `v + cross(r, R^T omega)` (**the original**) | **0.18440** | **43.1697** |
| `v + omega x r` (textbook) | -0.0850 | 46.180 |
| `v + cross(r, R omega)` | 22.30 | 40.81 |
| recorded | 0.18440 | 43.16971 |

`R` is the basis-rows block, `R^T omega` the `vtfm4.q C000,E100,C200` at
`0x0884f038`, and the `vcrsp.t` at `0x0884f078` has the lever arm on the
**left**. **This pass called `+0x150` world-space, on the grounds that it equals
the world inverse inertia at `+0x80` times `+0x160` on the tumbling body rather
than the body-space one. That is wrong** - see [the section
below](#0x150-is-negated-body-local-so-rt-is-an-unrotation-and-the-point-velocity-is-textbook),
where the column is fitted against the rotation the recorded basis performs and
comes out negated body-local by two orders of magnitude. The arithmetic in the
table above is untouched by that: it recomputes `j` from the original's own bytes
and reproduces it. What changes is the *interpretation*, and therefore what a
reimplementation should write against its own state. Both the operand order and the rotation are the
original's, and the tumbling row is what makes them visible - on a level craft
yawing about `up`, `R^T omega == omega` and the two orders differ only in sign
on a term that is small.

The denominator, on the same row: the `+0x40..0x70` diagonal applied to the
**world-space** `r x n` without rotation (`0x0884f3a8`-`0x0884f3d0`) gives
`0.18440`; the rotated form gives `0.18398`; the `+0x80` block gives `0.18341`.
The literal reading wins by the same margin the one-body denominator above was
already read to use - and it is now known *why* it wins, rather than only that
it does: `+0x40` is the inverse inertia in **world** axes and `+0x80` is its
body-space copy, so applying `+0x40` to a world-space cross product is the
engine's own convention. See
[rigid-body.md](rigid-body.md#corrected-2026-09-10-the-inverse-inertia-is-a-world-axis-diagonal-and-0x80-is-its-body-space-copy).

`crates/physics/src/pair.rs` now applies the impulse through
`Body::apply_impulse` alone (no angular half), builds `vn` from
`Body::velocity_at` - which *is* `v + cross(r, R^T omega)` once `+0x150`'s
convention is accounted for, corrected 2026-09-10 - and applies the world-axis
diagonal to the world-space cross product; `pair/tests.rs` pins both staged rows' `j` from the
raw captured inputs, with tolerances set between the candidate conventions.
Confidence **95** on `Body_ResolveContactPair` as a whole: runtime trace on the
predicted addresses, `j` reproduced to five figures, and the PS2 twin agreeing on
the centred application.

**Closed 2026-09-10, with a negative result**: `Body_ResolveContact`'s one-body
point velocity is built by the same idiom (`vtfm4.q E100` at `0x0884ea58`,
`vcrsp.t` with `r` on the left at `0x0884ea9c`), and `crates/physics/src/wall.rs`
computes the textbook `omega x r` there - **which is the same thing**. The
section below is the read and the measurement.

## Live, 2026-10-19: the angular half against the original's own rotation

The instruction-level read above put the lever arm, the `cross(r, p)` torque, the
inertia term in the denominator and the `0.1` application scale into
`crates/physics/src/wall.rs`. Until this pass the only end-to-end check on the
angular half was indirect: `race_ground_truth` moving when the point velocity's
sign was wrong. This pass measures it directly against the original.

**Method.** `crates/trace/tests/wall_angular_pose_walk_ground_truth.rs` seeds
`oag_physics::step` from every recorded pose of a capture (position, basis,
velocity and the `NegatedLocal` reading of `+0x150`), steps once with the
recorded controls, and compares the resulting angular velocity with the
original's recorded rate on the next tick. `step` reports the share its wall
constraint contributed (`WallResponse::angular_velocity_delta`), so on a tick
where our hull touches a wall the original's own wall share is the recorded
rate minus what our step produced without it. Away from walls the step
reproduces the next rate to `0.0001` rad/s on the standing start and
`0.02`-`0.04` on the laps, which is the noise floor everything below is read
against.

**Result**, over the wall ticks where our share exceeds `0.05` rad/s:

| Capture | ticks | median `\|measured\| / \|ours\|` | median cos | mean residual with / without |
| --- | ---: | ---: | ---: | --- |
| `talons-junction-standing-start` | 1 | 1.035 | 0.999 | 0.008 / 0.128 |
| `talons-junction-time-trial-lap` | 65 | 0.990 | 0.965 | 0.073 / 0.155 |
| `talons-junction-clean-lap` | 69 | 0.998 | 0.994 | 0.057 / 0.255 |
| `talons-junction-autopilot` (untracked) | 87 | 0.986 | 0.996 | |

On all 114 standing-start wall ticks, the small sustained-scrape shares
included, the least-squares scale is `1.023`, and the residual is `0.0009`
with the share against `0.0207` without it. **Confidence 92** that the angular
half is the original's in size and direction, and that the application scale is
`0.1`: three tracked captures and one untracked one, at every approach the laps
hold, against the original's own state with no fitted constant. The scale is
refused on its own: setting `ANGULAR_IMPULSE_SCALE` to
`0.2` gives a median ratio of `0.505`, `0.05` gives `2.07`, and `0` leaves no
wall share at all, and the test is red in all three cases. **The denominator's
form is not discriminated by these captures.** Applying the inverse inertia in
the body frame instead (`body_frame_inverse_inertia` at `wall.rs`'s
`angular_compliance`) still passes, at `0.994` and `0.991` on the two laps: the
craft is close to level at every wall contact in them, where the two forms
nearly agree. The world-axis reading rests on the instruction-level read and
[rigid-body.md](rigid-body.md#corrected-2026-09-10-the-inverse-inertia-is-a-world-axis-diagonal-and-0x80-is-its-body-space-copy)
alone.

**The one disagreeing tick examined is contact timing, not the law.** Five of
the 135 significant ticks point more than 60 degrees away (time-trial lap 410
and 2458, clean lap 1257, 1681 and 2724). On the time-trial lap at tick 410, ours
fires a `0.61` rad/s share that the original does not show until tick 411,
where the two then agree to `cos 0.999`. The other four were not examined.
Tick 410 is the detection residual
`crates/trace/tests/wall_contact_ground_truth.rs` already records (3-5 ticks on
the first contact), seen from the rotation side. A pooled least-squares scale
is dominated by those ticks (the time-trial lap pools to `0.555`), which is why
the test asserts medians.

**Not a craft-to-craft check.** All four captures are solo runs. The pair path
applies its impulse at each body's centre and spins neither craft (the 2026-09-10
section above), and nothing here exercises it.

### One wall hit our hull does not find: clean lap, tick 1584

[`docs/physics/README.md`](../../../physics/README.md#the-crest-phase-drift-traces-to-a-wall-event-not-a-force-term-2026-09-10)
left the clean lap's tick-1583 "near-elastic redirect" as most plausibly a wall
the pose walk could not see. Measured: it **is** a wall, and our hull misses it.

- The recorded velocity goes from `(-65.59, -8.45, -86.15)` (tick 1583) to
  `(-83.44, 3.96, -53.43)` (tick 1584), so `|v|` falls from `108.61` to `99.16`.
  The `108.79` the README quoted is the `speed` column, `body+0x398`, which
  `Body_Integrate` writes before the contact pass. `speed / |v| = 1.097` on
  that row is the contact's own signature
  ([force-balance-ground-truth.md](../../../physics/force-balance-ground-truth.md)).
  The change is not elastic.
- `dv` has a length of `39.29` along `(-0.455, 0.316, 0.832)`. `16_Track`'s
  collider 139 (a `Wall`; the index is
  `oag_gameplay::collision_world`'s order) passes `3.37` units from the tick-1583 position, and
  its nearest triangle's normal is `(-0.458, 0.285, 0.842)`, `1.86` degrees
  from `dv`. `vn` goes from `-44.91` to `-5.64`, which with `e = 0.4` puts the
  resolver denominator at `1.60`, inside the soft range the angular term
  produces on a corner lever.
- The recorded rate jumps by `0.770` rad/s on the same tick, as a corner
  contact's angular share would.
- **Our `step` from tick 1583 finds no contact, against any collider.**
  `wall::pre_integration_clip` moves nothing. At the post-integrate pose no
  centre-to-sample segment of the ten-point hull crosses any triangle, and
  that still holds with the box scaled to `1.33x` (the unscaled `<Misc>`
  dimensions).

So the miss is in contact *generation*, upstream of every gate
`Collision_AddContact` applies: no segment reaches the wall. The response law
is not involved. **Not determined:** what the original's hull reaches there.
The next step is a PPSSPP breakpoint on `Collision_AddContact` (`0x08816864`)
on that tick of an `oag-trace drive` replay of the clean lap's inputs, reading
the sample point and the triangle it crossed. The scratch sweep
`gates_at_the_clean_lap_redirect` in the same test file prints our side of it
at any tick (`OAG_SWEEP=1 OAG_GATE_TICK=<n> OAG_GATE_SCALE=<s>`).

**Resolved 2026-10-20: it is not a hull contact at all.** The original's
narrowphase makes no contact at tick 1583 either; the redirect is the
**collision cage** (`Cage_ResolveCraft`, `0x08831aa4`), an invisible elliptical
tube along the AI track data that resolves the box's corners through this same
`Body_ResolveContact` with friction `0`, after `Body_StepWorld`. Our step from
1583 plus the cage lands `0.18` units/s from tick 1584 (`38.43` without), and
the same law matches Fort Gale's airborne redirect at tick 1341. At the
original's own narrowphase pose our hull reproduces 818 of 818 and 1,466 of
1,466 of the original's contacts on two captures, so contact generation is not
the miss. Evidence and the law:
[collision-cage.md](collision-cage.md#the-cage-is-a-contact-source-live-2026-10-20).

### HD: the resolver is not where Pulse's is

Checked against `EBOOT-ps3-hdfury-eu.elf`. The answer is **not determined**, as
a clean negative; details on
[ps3-hdfury-eu/physics.md](../ps3-hdfury-eu/physics.md#the-wall-response-is-not-in-the-pair-narrowphase-2026-10-19).
HD keeps Pulse's response in `crates/physics` (`docs/physics/README.md`,
inherited, not measured).

### HD's resolver is found (2026-10-20)

This supersedes "HD: the resolver is not where Pulse's is" above. HD's wall response is
`Body_ResolveContact` (`0x000f7770`), reached from `Physics_StepWorld`'s contact loop, and
was measured live on RPCS3. Its friction (`0.035`), world-axis denominator, `0.1` angular
scale, push-out and shield drain are Pulse's. Four things differ, and all four are ported for
wall contacts: restitution `0.8` from the disc's `<Collision shipWallCofR>`, a one-sided
impulse, a steer-away yaw torque and a body-local point rate. Omega and 2048 inherit them,
and 2048 holds the point rate. The collision cage keeps this page's Pulse law on every
title. Evidence:
[ps3-hdfury-eu/wall-response.md](../ps3-hdfury-eu/wall-response.md).

## Live, 2026-10-26: a craft-to-craft contact sparks both hulls, and the dispatch has no distance gate

Lane `collision-cages-and-contact-sparks`, on `data/saves/pulse-psp/race-talons-venom-alongside.ppst`
(the `pulse-psp-race/talons-boost` compare pair: the player 9.9 units behind EGX, Talon's Junction,
Single Race, weapons off). `scripts/psp-contact-fx-read.py` loads the state, runs the player's ticks to
race clock 39.3429 as the pair script does, logs every `ShipCollisionFx_Trigger` call (`0x089246b4`) in
the last 0.6 s and tests each call's instance gate (`instance + 100`) against the world clock
(`*(g_ingame + 0x40)`, the clock the trigger reads).

- **A pair contact reaches `Ship_DispatchCollisionFx` for both bodies.** Two spawns of
  `WO_SHIP_COLL_SPARK_DAMAGE` on the one tick (race clock 39.2598, five ticks before the frame): the
  player's locator 2 and the craft ahead's locator 0, each `kind 0, damaged 1`, `f12 = 0.1619`, so the
  `intensity * 2 + 0.4` severity is **0.724** (`|p| = 12.95`). Their gate stamps read equal to the float,
  the signature of one ring record dispatched on two bodies (`Body_RecordPairContact`, above). Four older
  equal-stamp pairs sit on other craft (`4`/`7`, `5`/`7`, `2`/`3`), one pair per contact. Confidence 80
  (one state, one tick; the second hull of the pair is read off the equal stamp and the call log, not
  off a captured ring).
- **The grid slot is not our field row.** `g_race_manager + 0x78 + 4 i` lists the player at slot 7 here;
  a pair's `field.csv` lists the player first. The reader maps by team name.
- **The `(0, 10000)` test at `0x08842614`-`0x0884262c` is not a camera distance.** The page above read
  it as the squared distance to a stored camera position. Here the call's hulls are the player's (9.9
  units from the camera) and the craft ahead, and the next call in the log is on a craft 291 units down
  the tunnel (`talons-boost`'s other fresh stamps are on craft 140 to 460 units off). The value is
  `vdot.t S220, C200, C210` of two quads (`0x088425f4`), not identified. `Ship_DispatchCollisionFx`
  itself has no distance test (decompiled again 2026-10-26). Ours applies no gate.
- **A cage contact is the no-damage variant.** The cage's contact record carries friction `0`
  ([collision-cage.md](collision-cage.md)), `Ship_DispatchCollisionFx`'s `damaged` is `friction > 0`
  (`0x0883df38`), so a cage contact spawns `WO_SHIP_COLL_SPARK_NODAMAGE` through the same ring loop,
  past the shield branch (`0x0884255c`) and with no `Ship_Damage` (that call is behind the same friction
  test, `0x08842648`). Static; no live cage spark caught.
- **Ported:** `oag_raceplay`'s `Race::contact_spark` (the locator nearest the contact, the locator's
  0.8 s gate shared with a weapon hit, severity `intensity * 2 + 0.4`, the `.COLLISIONS` cue inside the
  gate, nothing for a shielded craft, whose shell bulges instead, below), called for both hulls of every `oag_physics::pair` contact (the
  contact point is the box-centre midpoint, `PairContact::point`) and for every `oag_physics::cage`
  corner (`CageResponse::resolved`, `Trigger::CollisionSparkNoDamage`). Pulse only, where a hull's
  `Ship Collision Fx` locators are read (`hit_sparks::anchors`, or `Race::load_hull_locators` without the picture). Tests: `tests::hit_sparks` (pair, cage,
  shield, gate) and `cage_sparks_ground_truth` (de Konstruct Black's Ace field: 3 to 8 cage sparks per
  race with the cage, none without).
- **Against the other titles.** HD: checked, differs: its dispatch is reached through a reaction table
  and its pair and cage contact paths are unread ([ps3-hdfury-eu/ship-collision-fx.md](../ps3-hdfury-eu/ship-collision-fx.md));
  it runs no cage. Pure: the cage is off by its data and `Ship_Damage` is unread. 2048 and Omega: not
  wired, no locators read and no cage; not checkable from the PSP side.

## A craft-to-craft contact bulges a running Shield's shell (2026-11-11, `shield-craft-hit`)

**Claim tested:** a shielded craft that another craft bumps shows the shell reaction iff the original does.
**Result: yes. Confidence 80** (static, decompiled twice plus one live leg on the record, below).

`FUN_088418e0`'s contact loop (re-decompiled this pass) tests one record at a time, with no read of the
kind word `record + 0x170`:

```c
if (0.0 < record->friction /* +0x1a0 */ && Ship_State(entity) == 1) {
    if (entity->0x4c == 0 || (entity->0x4c->0x1b8 & 0x10) == 0) {   // no Shield running
        Ship_Damage(|p| * 0.05 * 0.7, entity, record->kind != 0, 0, 0);
        entity->0x860 |= 0x400020;
    } else if (entity->0x8c8->active /* +0x74 */) {
        ShipShield_Hit(entity->0x8c8);                              // 0x0885eb04
    }
}
```

`ShipShield_Hit` has two callers in the image (`get_xrefs_to`): this loop (`0x088426e0`) and
`Ship_ApplyPendingWeaponDamage` (`0x0883f204`). So the loop is the only contact path to the shell, and a
pair record takes it exactly as a wall record does:

- `Body_ResolveContactPair` calls `Body_RecordPairContact` (`0x0884dc60`) for **both** bodies (`0x0884f6c8`,
  `0x0884f6dc`), appending to the same ring (`body + 0x370`) with the pair contact's friction at `+0x1a0`
  ([hud-message-triggers.md](hud-message-triggers.md): `0.02` for two racing craft).
- Live leg: the 2026-11-03 diff below found the struck craft's ring holding a record with `+0x1a0 = 0.02`
  (`0x3ca3d70a`) one tick after a staged rear-end hit, and the 2026-10-26 call log shows `damaged 1`
  (`friction > 0`) sparks on both hulls of one pair contact.

So a pair contact on a craft in state 1 with a running Shield **bulges the shell, on each of the two
craft that run one, every tick the ring holds the record**, and charges nothing (the amount is
discarded, as for a wall). The cage's record carries friction `0`, so a cage contact never does
(`Cage` row above). Not read: `ShipShield(entity->0x8c8)->active` is the shell object's own byte; the port's
`ShipShield::hit` has the same no-op guard.

**Port:** `Race::resolve_craft_pairs` raises `Stage::shield_hit` for each hull of a pair contact that is
racing with `shield_pickup_timer > 0`, the complement of the lap-spoil bit it already sets for an
unshielded one (`pair_spoil`). `oag_physics` is untouched (the shell is a view-side output), so no state
hash moves. Tests: `tests::shield_hits` (both shells, one shell, a craft that is not racing). Drawn: a
headless frame of the bump (a posed rival, `--give shield`) shows the shell turn from violet to bright
cyan and swell on the next frame, then settle over about ten ticks.

**Absorbed weapon hits.** The weapon leg already raised it: `Race::tick` calls `shield_hit` for every
`WeaponHit::absorbed` that `oag_weapons::projectile::step` reports (rocket, missile, mine, plasma, bomb,
the Cannon's direct hit), and `repulser.rs` and the LeachBeam do likewise. `tests::shield_hits::a_rocket_a_shield_swallows_bulges_the_shell`
fires a real Rocket at a shielded craft through `Race::tick` and goes red if the call is removed. **Two
weapons are the exception, read 2026-11-11** ([cannon-quake-leachbeam.md](cannon-quake-leachbeam.md#2026-11-11-a-shielded-targets-shell-under-a-quake-and-a-leachbeam-shield-weapon-reactions)):
a Quake wave never posts to `craft + 0x120` and skips a running Shield, so the shell stays at rest (as ours);
a LeachBeam link on a Shield-holding target posts through its break tick and 0.5 s linger, so the shell
bulges (wired, view-only).

**Closed 2026-11-11 (`pair-bump-damage`): the unshielded branch charges the pool for a pair record.** Measured
live in [the section below](#measured-2026-11-11-an-unshielded-craft-to-craft-bump-charges-the-energy-pool);
it is a simulation change and not wired here.

**Against the other titles.** Pure: ported by the same wiring; its loop, `ShipShield_Hit` twin and
pair-record writer are read ([`psp-pure-usa/craft-physics.md`](../psp-pure-usa/craft-physics.md),
"The contact loop's shield branch"). HD: checked, applies, not wired as a measured law (its pair path is
unread, [ps3-hdfury-eu/ship-collision-fx.md](../ps3-hdfury-eu/ship-collision-fx.md)); the wiring is
title-generic and HD inherits Pulse's. 2048 and Omega: no shell is drawn, so nothing is seen; not checkable
against a drawn original.

## Measured 2026-11-11: an unshielded craft-to-craft bump charges the energy pool

**Claim tested** (lane `pair-bump-damage`): an unshielded craft-to-craft bump does or does not charge the energy
pool (`entity + 0x88`), and by how much per contact. **Result: it does, `Ship_Damage(0.035 * |p|)` per ring record on
each of the two hulls, with `source = 1`; `Ship_Damage` then halves it when weapons are off.** Confidence **92**:
a live breakpoint on every call, 1,358 contact-loop pair-record calls over 14 runs (two bit-identical replays of one window dropped; 661 distinct `|p|` values), the
static read in the section above, and the same code path as the wall leg's `25 of 25` ([shield.md](shield.md),
"Contact damage is `|p| * 0.035`"). Not 95: **one PPSSPP boot, one state, one circuit** (the repeats of the 40
units/s run replay the same state bit-identically, so they are not independent runs), PSP USA only, no second binary
read (Pure's twin is read statically, below).

**Method.** PPSSPP v1.20.4, `pulse-psp-usa.chd` (the grid saves and every address on this page are USA builds),
software renderer, `data/saves/pulse-psp/race-talons-venom-alongside.ppst` (Talon's Junction, Single Race, Venom,
**weapons off, damage on**: `g_weapons_enabled = 0`, `g_damage_enabled = 1`, read at `0x08b30fa8`/`0x08b30fa9`).
`scripts/psp-pair-bump-damage.py` restores the state, stops at the first `Ship_UpdateCraft`, and places the player's
craft 20 units ahead of the first rival `Ship_UpdateCraft` visits (slot 6), facing as it does, at 0, 30, 40 or 50
units/s (`psp-pair-capture.py`'s `stage_head_on`; the rival does 105 along its forward, and the pair closes and meets 2 to 3 s later; which hull struck which was not read). It then breaks on `Ship_Damage` (`0x088439ac`) with the condition `ra == 0x088426b4` (the contact loop's
call at `0x088426ac`, plus its delay slot), so no weapon or other caller stops it, and reads at each stop `a0` (the
entity), `a1` (source), `f12` (the amount), and the ring record the loop is on (`s0`: kind `+0x00`, point `+0x10`,
impulse `+0x20`, friction `+0x30`). It swaps the breakpoint to the call's return address and reads the pool again,
one breakpoint at a time (v1.20.4 fires only the most recently added one). `--probe-j` first stops at
`Body_ResolveContactPair`'s impulse call for the staged pair (`0x0884f630`) and reads `j`, the normal and the
relative normal velocity `vn`. Craft state 1 and no Shield (`entity + 0x4c` links a flag word `0x800`, no `0x10`)
on every hull logged. No input was sent, and whether the loaded state's player craft was under the
original's Autopilot was not read: no number here is a physics reference, because the law is a function of the
recorded `|p|` and the craft state, not of how the craft is flown.

**Result 1: the ring record is the resolver's impulse.** At the first contact of each probe run the ring's `|p|` is
bit-equal to the `j` read at the resolver (`Body_RecordPairContact` copies the `+j*n` quad verbatim to body A's
record and `-j*n` to B's):

| placed speed | `vn` before | `j` at the resolver | first ring `|p|` | `f12` | pool, hull A (entry to return) | hull B |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | -12.08 | 6.57400 | 6.57400 | 0.23009 | 0.11505 | 0.11504 |
| 30 | -35.43 | 22.78985 | 22.78985 | 0.79764 | 0.39882 | 0.39882 |
| 40 | -51.65 | 30.72239 | 30.72239 | 1.07528 | 0.53764 | 0.53764 |
| 50 | -66.16 | 36.95369 | 36.95369 | 1.29338 | 0.64668 | 0.64669 |

(`vn` is the relative normal velocity of the two hulls at the contact point, recomputed from the bodies as
`scripts/psp-pair-capture.py` does; the placed speed is only how the staging got there, the craft having been
driven on for 2 to 3 s before they met.) Four closing speeds, `j` from 6.6 to 37.

**Result 2: the amount is `0.035 * |p|`, on every call.** `f12 / |p|` over the 661 distinct pair-record
values (`kind = 1`, `source = 1`, friction `0.02` = `0x3ca3d70a` on all 1,358 calls) ranges `0.03499999` to
`0.03500000`, the float32 rounding of `0.05 * 0.7`. `|p|` itself ranged `5e-05` to `36.95` (median `0.23`). A wall
record (`kind = 0`, `source = 0`, friction `0.035`; six seen when a placed craft met the wall first) gives the
same ratio. Amount and `|p|` are therefore one law for walls and pairs: the contact loop does not read the kind
word for the amount (only for the `source` argument and `ShipCollisionFx_Trigger`'s `kind`).

**Result 3: the pool falls by the amount, halved with weapons off.** Over the 36 calls with an amount above
`0.05` and weapons off, `(pool_entry - pool_return) / f12` is `0.49992` to `0.50010`; with `g_weapons_enabled`
written to `1` before the stage (one run, 3 such calls) it is `0.99999` to `1.00000`, with `f12` unchanged at
`0.035 * |p|`. So `Ship_Damage`'s `if (!g_weapons_enabled) amount *= 0.5` applies to a pair bump as to a wall
(shield.md, "`Ship_Damage` is the single subtraction"), and the loop passes the same `f12` either way. Weapons
on, a pair contact of `|p| = 33.13` cost `1.1595` energy per hull; weapons off, `|p| = 36.95` cost `0.6467`.

**Result 4: both hulls pay, equally; nothing else does.** Each ring record is dispatched on both bodies
(`Body_RecordPairContact` for A and B), and the two calls of one record read the same `f12` (`0.53764` and
`0.53764` above). The pools of the four craft not in any contact (slots 0, 1, 4, 5) are unchanged to the last bit in
every run, and the struck rival's pool (slot 6) equals the sum of its logged entry-to-return deltas exactly
(`-0.7559` over 26 calls, `-0.9854` over 106), so nothing but the logged calls moves it (damage is on, so there is
no regeneration).

**Result 5: more than one record per tick; origin unread.** On 637 of the 693 (run, tick, hull) groups there are
two records, 11 have three and 2 have four. Each is its own `Ship_Damage` call. The second record's `|p|` is not a
fixed share of the first (`1.2374` then `0.5783` on a first-contact tick, `0.3461` then `0.0274` in a graze; over
all groups from `0.015 %` to `214 %` of the first). Summed over all groups the energy is `1.061` times the first
record's alone, so one charge per pair per tick undercounts by about 6 % over these ticks. **What makes the
extra records is not read**: a second contact of the box pair's manifold, or a second pass of the resolver (or a
physics substep) on the same pair, both fit (same point, parallel impulse). The resolver probe took only the first
`0x0884f630` hit for the pair and stopped, so it counted nothing per tick. Recipe: count `0x0884f630` hits for
one pair between two consecutive `Ship_UpdateCraft` stops of one craft.

**Control.** A run with nothing staged over the same window: slots 0, 1, 4, 5 and 6 make no contact-loop call
and keep their pool to the last bit; slots 2, 3 and the player have natural pair contacts in this state (129, 51
and 169 calls, all `source = 1`) and lose `1.1804`, `0.5541` and `1.3705`, each equal to the sum of its logged
entry-to-return deltas to four places. A natural contact, then, charges exactly as a staged one.

**An unexplained placement cost, not the bump.** In every staged run the placed player's pool ends lower than its
logged calls account for, by exactly `10.8` (`-11.5494` against `-0.7494` logged, `-11.7854` against `-0.9854`,
`-11.9595` against `-1.1595` with weapons on) and by `5.0` in an earlier, shorter run; the control player has no such
gap. The loss is already there at the player's first contact call (`134.467` at the load, `123.667` at the first call),
and no `Ship_Damage` call of any caller arrived in between (the run with `--all-callers`), so it is not the bump and
it is not a `Ship_Damage` call. One call from `0x0884049c` (`source = 0`, `f12 = 5.0`, `2.5` of pool with weapons off,
no ring record) was caught once at race clock `41.44`, a different caller of `Ship_Damage` that is unread. Both are
artefacts of moving the craft by writing its body, and are why the figures above come from each call's own
entry and return reads and never a before/after pair on the player. Recipe if wanted: a write watchpoint on
`entity + 0x88` from the placement.

**What ours does (wired 2026-11-11).** `oag_raceplay::Race::resolve_craft_pairs` (`crates/raceplay/src/field.rs`)
calls `oag_physics::damage::apply_pair` on both hulls of every touching pair with the returned
`PairContact::impulse` (this `j`): `contact_damage(impulse, rules)` through the shared `subtract`, so the racing gate,
the Shield refusal, the weapons-off halving, the clamp, the 20 % edge and the destroyed transition are the wall's.
Once per pair per tick (Result 5's extra records stay open). The gate is read before the charge, so a bump that
empties a pool still spoils the lap. It runs outside the drawing feature, so `oag-server` charges too. Pinned by
`oag_raceplay`'s `tests::shield_hits` (unshielded both pay `0.035 * impulse` bit-exact, half with weapons off, a
shielded hull and a destroyed hull pay nothing while the partner pays; red with the call removed) and
`oag_physics`' `damage::tests::a_pair_contact_costs_the_wall_law_and_a_shield_refuses_it`. Not title-gated: Pure
and HD inherit as below, 2048 and Omega inherit from HD by lineage (not checkable here). What it did to our AI
field is on [ai.md](../../../gameplay/ai.md#craft-to-craft-bumps-cost-the-field-energy). A wall contact charges
through `oag_physics::damage::apply_contact` from `integrate.rs`, with `CONTACT_DAMAGE_SCALE = 0.05 * 0.7` and
`NO_WEAPONS_DAMAGE_SCALE = 0.5`, which are exactly the two constants measured here.

**What the wire changed.** For each hull of a touched pair that is racing (state 1) and not holding a
Shield, subtract `damage::contact_damage(contact.impulse, rules)` through the shared `subtract` path, once per ring
record. `ShipState::shield` is part of the state hash, so every race with a craft-to-craft bump moves its hash
and `race_ground_truth` moves with it: the wire lane quotes it before and after and regenerates references in a
separate commit. Charging `contact.impulse` once per pair per tick undercounts the original by about 6 %
(Result 5) until the origin of the extra records is read; that residual is the open item, small beside the bump's own
cost. The AI hulls pay too, so a rival can be wrecked by a bump; the lead-in is the same shared path.

**Against the other titles.** Pure: the loop's twin `FUN_08926ae4` calls `Ship_Damage`'s twin `FUN_08928274` with
`|p| * 0.05 * 0.7` for a record of positive friction on an unshielded craft ([`psp-pure-usa/craft-physics.md`](../psp-pure-usa/craft-physics.md),
"The contact loop's shield branch"): checked, applies, not measured live, and the pair friction value is still
unread, so the port inherits Pulse's `0.02` (the gate is only "positive"). Pulse PS2: inherited from PSP, not
captured. HD: checked, applies, not wired (its pair path is unread, [ps3-hdfury-eu/ship-collision-fx.md](../ps3-hdfury-eu/ship-collision-fx.md)).
2048 and Omega: not checkable here; no PSP pool to compare.

**Tool.** `scripts/psp-pair-bump-damage.py` (this section's reproduction, with `psp-state.py load --stop-at 0x08849618`
before each run). It resumes the CPU on exit, which the next `psp-state.py load` needs
([emulator-recipes.md](../../../reverse-engineering/emulator-recipes.md)); `psp-pair-capture.py`'s `stage_head_on`
now clears the queued rebroadcast before each resume, as `Debugger.each_hit` does.

## Measured 2026-11-03: a craft-to-craft hit arms nothing on the craft

**Claim tested** (`pulse-craft-stun` lane): whether Pulse arms a stun, fuse, flag or
timer on a craft that another craft hits. **Result: no. The effect of a pair
contact on a craft is its velocity change plus one contact-ring record in its
body. Confidence 80** (one staged rear-end, struck rival, placed craft and an
untouched control; weapons off).

**Method** (PPSSPP v1.20.4, `pulse-psp-usa.chd`, SINGLE RACE, eight-craft grid,
weapons off, software renderer). Player craft `0x09b781e0` placed 20 units ahead
of the first rival at 10 units/s (`psp-pair-capture.py`'s `stage_head_on`, same
facing: the rival ran at 95 units/s, closing 105). Breakpoint on
`Body_ResolveContactPair`'s first applier call (`0x0884f630`) until the staged pair
arrived (first pair visited, 0 skipped). At that stop, and then at each of the
struck craft's, the placed craft's and a control craft's next `Ship_UpdateCraft`
entries (ticks 1, 3, 10, 30), the whole craft struct (`0x800` bytes from the craft
pointer) and the whole body (`0x420` bytes from `*(craft+0x1cc)`) were dumped and
diffed word for word. A snapshot diff reads memory directly, so it does not depend
on a write watch's blind spot
([ppsspp-debugger.md](../../../reverse-engineering/ppsspp-debugger.md#a-controlled-watch-can-still-miss-a-write---the-pool-slot-outlives-the-log-does-not)).

**What changed from contact to tick 1 on the struck craft (58 craft words, 16 body
words)**, split by whether the control craft changed the same word:

- Pose following, changed on every craft: the basis rows, the node
  transforms and position copies (`craft+0x80..0x258`, `0x3a0`, `body+0x30`).
- **Velocity (`body+0x140`, mirrored at `craft+0x4b0`): rival `(37.86, -14.04,
  -86.47)` (95.0) to `(17.57, -7.58, -44.95)` (48.9); the placed craft
  `(4.6, -2.2, -9.2)` to `(24.9, -8.6, -50.7)`.** The control moved by
  `0.13`. This is `Body_ResolveContactPair`'s impulse, the only effect.
- **Rival-only, placed also, control never: `body+0x170..0x1e0`** (mirrored at
  `craft+0x4e0..0x550`, same memory because the body sits at `craft+0x370`). At
  contact it holds stale ASCII (an XML buffer's leftovers, in the control too, at
  tick 30 still); at tick 1 it holds a record: word `+0x170 = 1`, `+0x180` the
  contact point `(-625.5, -9.07, -222.0)` (track scale), `+0x190` the normal,
  `+0x1a0 = 0.02` (`0x3ca3d70a`), and by tick 30 a second record at `+0x1b0..`. This is the
  ring `Body_RecordContact` fills (sits with the contact-fx data in
  `psp-contact-fx-read.py`). Its consumer is not read here.

**Nothing else is rival-only.** At ticks 3, 10 and 30 the rival-only word set is
that same ring region (`craft+0x4e0..0x550`) and nothing more; no counter, flag
or timer steps at contact and decays afterwards, on the struck or the placed craft.
So the craft-to-craft law is exactly what `Body_ResolveContactPair` reads: the
`-1.1` restitution term (`e = 0.1`), no friction, a centred impulse (no spin).
Shield damage is separately absent, as established above (only wall scrape and
weapon blasts charge it). **Corrected 2026-11-11:** a pair record charges the pool too, see
[the section above](#measured-2026-11-11-an-unshielded-craft-to-craft-bump-charges-the-energy-pool); this diff
dumped the craft and the body, not the entity at `+0x88`, so it could not see it.

**The pair-versus-wall elasticity gap stays as recorded** (`0.1` pair, `0.4`
wall, same build): nothing found arms or scales anything else.

**What this does not close**, by address: the ring record's consumer (what reads
`body+0x170`), PS2 (not captured; corroboration only), and a hit with weapons on
or from a heavier closing speed than `105`.

### `Weapon_PostBlastImpulse`'s `T+0x50` is not `body+0x50`: `T` is a different object

The tension recorded in rigid-body.md and in the 2026-08-19 section above
("`body+0x50` as position against `body+0x40..0x70` as inverse inertia") came from
treating `T` (the pointer `Weapon_PostBlastImpulse` loads at
`0x088679c0`/`0x088679d8`: `lw a0,0x44(s0)`, `s0 = subsystem + targetIndex * 4`)
as the rigid body. **It is not the rigid body.** Live, in a single-craft Time
Trial state (`time-trial-talons-venom-grid`, stopped at `Ship_UpdateCraft`):

| object | address | `+0x30` | `+0x50` | `+0x110` |
| --- | --- | --- | --- | --- |
| craft (`Ship_UpdateCraft`'s `a0`) | `0x09a0dea0` | not a vector | not a vector | a position-shaped value |
| body (`*(craft+0x1cc)`) | `0x09a0e210` | position `(5.655, -50.083, -196.662, 1)` | tensor row 1: `(0, 0.046, 0, 0)` (the diagonal at `+0x54`, as rigid-body.md reads it) | `0` |
| `T` (`*(*0x08b3bf88 + 0x44)`) | `0x09a4a880` | `(-0.004, 0.750, -0.014)` | **`(8.039, -50.151, -200.914, 1)`** | `(0, 0, 0, 1)` |

`T` holds three 4x4 transforms at `+0x20`, `+0x60`, `+0xa0`, each with the same
basis (the up row scaled `0.75`) and a translation at `+0x50`, `+0x90`, `+0xd0`.
`T+0x90` is bit-for-bit the body's position; `T+0x50` is the body position plus
`4.875 * forward`, and `T+0xd0` is the body position minus `4.875 * forward`
(measured: length `4.875`, projection on the forward row `4.875` and `-4.875`, in
both of two loads of single-craft states). So **`Weapon_PostBlastImpulse` measures its
blast distance and direction from the craft's nose point, `4.875` units ahead of
the body's position, not from the centre.** The blast direction (`T+0x50 - S`)
therefore points at the nose. Confidence **75** on "`T` is a separate node object
and `+0x50` is the nose point" (one craft, one pose, exact lengths, direct pointer
inequality against the body). The sign of `4.875` as hull nose/tail hardpoints
rather than something else is a reading (50), and the object is left unnamed.

The rigid-body.md confidence-88 reading of `body+0x40..0x70` is untouched; the
contradiction came from two different structs. **Not generalised to all eight
craft**: the race-time pointer `0x08b3bf88` pointed at a different 0x1f0-stride
pool in the eight-craft run and the pattern search for `T` per craft found nothing
in that race, so the layout is read off the single-craft states only.

## Wired: every blast posts its push through the pending impulse from the nose point

2026-11-09. **Claim** (`pulse-blast-impulse` lane): on Pulse, a weapon blast pushes the struck craft
through `ShipState::pending_impulse`, measured from the craft's nose point, as the
original does, instead of changing velocity at once from the centre. **True, wired;
the nose point itself stays at confidence 75** (see above) and the writers beyond the
Mine's are an inference.

**Which weapons reach `+0x110`, settled from the docs, no new breakpoint.** Every
blast function the original has writes the slot with the identical
`(1 - d / blastradius) * blastforce` and no clamp:

| Function | Address | Weapon | Page | Conf. |
| --- | --- | --- | --- | --- |
| `Weapon_PostBlastImpulse` | `0x0886794c` | Mine trip (one caller, `Mine_SweepCraftTrigger`) | this page | 82 |
| `Bomb_ApplyBlast` | `0x088643d0` | Bomb, tripper included | [mine.md](mine.md) | 85 |
| `Plasma_ApplyBlastForce` | `0x0886ae08` | Plasma craft hit, all but the firer | [plasma.md](plasma.md) | 88 |
| `Rocket_ApplyBlastForce` | `0x0886ee88` | Rocket craft hit, all but the firer | [rocket-visuals.md](rocket-visuals.md) | 90 |
| `Missile_ApplyBlastForce` | `0x08868ea4` | Missile craft hit, all but the firer | [missile.md](missile.md) | 88 |

**`FUN_08868ea4` is `Missile_ApplyBlastForce`** (confidence 88, `names.tsv`); the "under 50,
unnamed" account of it above is superseded. Its callers `FUN_08868a10`
(`MissilePool_DestroyRemote_q`) and `FUN_088690fc` are the missile's. The Wipeout
Pure `Bomb_ApplyHit` is the same arithmetic ([weapons.md](../psp-pure-usa/weapons.md)).

**What the port does.** `oag_physics::wall::post_blast_impulse` measures from
`oag_physics::wall::nose_point` (position + `NOSE_OFFSET` = `4.875` x forward) and
accumulates into `pending_impulse`; `oag_weapons::projectile::blast::post_impulse` is the one
helper all of `blast`, `blast_mine_trip` and `blast_direct_hit` call (they carried
three inline copies of a radial `apply_impulse`). `wall::apply_pending_impulse`, already
ported, drains it on the craft's next physics step: a push along the craft's own
side axis (sign from the vector's side of it, magnitude its length; [measured
2026-11-26](#the-drain-pushes-along-the-side-row-measured-2026-11-26)), `+0.5 s` of
stun (no thrust, no lateral grip), and **nothing at all under a running Shield**. That is
the player-visible change: a hit craft loses its engine for half a second per blast, a
shielded one is not shoved.

**Departures, labelled.** (a) The reach: `Plasma_ApplyBlastForce` gates on `d <
blastradius` off the nose point, so the push uses the nose distance for the gate as well
as the falloff (never a negative falloff). Damage and slowdown keep their existing
gate on the craft's position, which no page contradicts. (b) The three twins other
than the Mine's and Plasma's are taken to read the same `T+0x50` (their pages say
"position" without an offset); chosen, not measured. (c) The Shuriken's blast law is
unread and keeps taking the Mine's through `blast`. (d) A blast centred exactly on a
nose point posts nothing (the original's zero-guarded normalise), where ours used to
push up.

**Other titles: gated per title, `Weapons::blast_push`.** Pulse (PSP and PS2) is
`Posted`, measured. Pure is `Posted`, inherited: its Bomb push is the same arithmetic
([weapons.md](../psp-pure-usa/weapons.md)) and no Pure test moved. **HD, 2048 and Omega
keep the previous immediate velocity change, chosen.** The first attempt inherited
Pulse's law everywhere, and `hd_eliminator_hud_ground_truth::a_novice_score_eliminator_reaches_its_target_at_about_the_originals_pace`
(a pace measured against HD's own original) stopped reaching 200 in 1,000 s, and HD's
Bomb-laying ground truth lost its craft: the stun is unmeasured on HD (its blast loop
`FUN_00146470` and its collision-impulse consumer are unread). The
"inherit Pulse's law where a title has none measured" rule and that measured test
disagree; the axis keeps the test's evidence and lets a title flip by data once its
consumer is read. Flipping HD is one line in `crates/hd/src/lib.rs` plus that test's
bound. 2048 and Omega follow HD because their craft and weapon lineage is HD's; a
2048/Omega census against their blast tables was not run (the delivery moves no number).

**Open.** The nose offset is measured on one hull (`4.875 = 0.375 * 13`, may be
hull-derived); whether the Missile, Rocket and Bomb twins read `T+0x50` (a Ghidra
`program=` read of each position load settles it); the Shuriken. The collision stun
is `+0.5 s` per hit and adds, so two blasts in a tick stun for a second: confirmed in
the consumer's code, not watched in a race.

## The drain pushes along the side row (measured 2026-11-26)

**Claim.** `Ship_ApplyCollisionImpulse` (`0x0883f274`) drains a blast's pending impulse along
the craft's **left** row (row 0 of `*(entity+0x794)`), keeping the sign of `dot(left, pending)`
and the pending vector's full length, and applies it at the body's own position. Confidence
**92**: instruction-level read plus 11 live drains on two PPSSPP boots, at three headings
of blast and both signs, every one exact to float precision.

**Static read.** At `0x0883f31c`-`0x0883f324` the projection axis is `lv.q 0x0(*(s0+0x794))`,
the node's first quad; `sv.q C400,0x40(sp)` (`0x0883f334`) keeps the raw pending vector on
the stack, which nothing later in the function overwrites. The node is the craft matrix
[`camera.md`](camera.md) reads as rows **left, up, forward**, position (93).

**Same object, checked live.** At every drain `*(entity+0x94)` is the craft,
`*(craft+0x1c4) == entity`, `*(craft+0x1cc) == *(entity+0x794)`, and the twelve row floats
of the two pointers are equal. So `camera.md`'s `entity` and this function's `a0` are the
same object, and its row 0 is this function's projection axis.

**Method.** `scripts/psp-pending-drain.py` against Pulse PSP USA (`UCUS98712`), PPSSPP
v1.20.4, software renderer, state `race-platinum-white-single-grid.ppst` (Platinum Rush,
Single Race, the player parked 8th on the grid). The script fires the player's weapon
N frames after GO by setting its bit in the record's fire word. It then breaks at `0x0883f3e0`,
the `jal Body_ApplyImpulseAtPoint`, which runs only for a non-zero pending vector with no
Shield running. There it reads the raw pending vector (`sp+0x40`), the node's rows, position and
velocity (`+0x140`) and mass (`+0x374`), the point argument (`*a1`), and the record's nose
and centre points (`T+0x50`, `T+0x90`, `T = *(entity+0x4c)`). It then moves the breakpoint
to `0x0883f3e8`, after the call, and reads the velocity again, so the change is the call's
alone. Three runs: Rocket at GO+120 (4 drains), reload, Rocket at GO+60 (4), a fresh PPSSPP
boot, Plasma at GO+90 (3).

**Forward is row 2, identified without reading the rows' names.** On every drain
`(T+0x50 - T+0x90) / 4.875` (the nose direction) has dot `1.000` with row 2 and `0.000`
with rows 0 and 1, and the struck rival (racing ahead of the parked player) has velocity
`dot(row 2, v) = 74` to `112` units/s against `|v|` within a few units of it.

**Result.** `dv` is velocity after minus before; mass is `1.000` on every craft.

| run | weapon | `pending` on rows 0, 1, 2 | `dv` on rows 0, 1, 2 | `|pending|`, `|dv|` |
| --- | --- | --- | --- | --- |
| 1 | Rocket | -0.396, 3.440, 25.922 | -26.152, 0, 0 | 26.152, 26.152 |
| 1 | Rocket | -2.320, -0.034, 3.727 | -4.390, 0, 0 | 4.390, 4.390 |
| 1 | Rocket | -2.539, -0.070, 3.498 | -4.323, 0, 0 | 4.323, 4.323 |
| 1 | Rocket | -1.335, -0.013, 1.956 | -2.368, 0, 0 | 2.368, 2.368 |
| 2 | Rocket | -3.475, 3.546, 25.618 | -26.095, 0, 0 | 26.095, 26.095 |
| 2 | Rocket | -3.443, -6.356, 25.908 | -26.897, 0, 0 | 26.897, 26.897 |
| 2 | Rocket | -3.644, -0.205, -4.085 | -5.478, 0, 0 | 5.478, 5.478 |
| 2 | Rocket | 45.260, -2.069, 4.484 | 45.529, 0, 0 | 45.529, 45.529 |
| 3 | Plasma | -13.762, 3.756, 9.108 | -16.925, 0, 0 | 16.925, 16.925 |
| 3 | Plasma | 0.293, 1.800, 3.948 | 4.349, 0, 0 | 4.349, 4.349 |
| 3 | Plasma | 0.741, 1.845, 3.621 | 4.131, 0, 0 | 4.131, 4.131 |

Every velocity change lies on row 0 alone, with the pending vector's full length and the sign of
its row-0 component. That holds even where the blast came almost square from behind (first row:
`25.9` forward, `-0.40` sideways, a `26` units/s shove to the right) and from ahead (seventh
row: negative on forward). A forward drain would have put these on row 2; a raw push (`dv =
pending`) or a plain projection (`dv = (pending . row) row`) would not have had `|dv| =
|pending|`. The point argument equals the body position on every drain, and in the
`0x380`-byte node block only the velocity (`+0x140`-`+0x148`) changes across the call: no
angular term.

**What the port does.** `oag_physics::laws::Laws::PULSE` sets `pending_impulse_on_side`, so
`oag_physics::wall::apply_pending_impulse` drains along `Body::right()` under the same sign
rule; left or right only differs on an exactly zero dot (the original keeps left there).
Pure inherits it (`CraftLaws`, labelled inherited from Pulse); Pulse PS2 runs `Laws::PULSE`,
inherited from PSP, its own drain unread. The test
`wall::impulse::tests::pulses_drain_reproduces_the_captured_velocity_changes` pins four of
the rows above (1, 7, 8, 10).

What moved with it: no determinism hash (the gameplay scenario's blast stays pending, as it
never runs the physics step), and not the lone-craft gate (all twelve circuits clean before
and after). Three field pins moved and were re-bounded:
`ai_dekonstruct_black_ground_truth`'s FLASH seed 2 forward (0 to 1, noise not systematic:
destroyed 184 to 181 over the nine `BOUND_OFFSETS`), Pulse `05_Track`'s pit rescues
(`arena_beneath_ground_truth`, 2 to 1), and Pure Chenghou Project's respawn bound
(`pure_original_ai_ground_truth`, 1 to 2, the field still all finishes).

**Reproduce.**

```sh
scripts/ppsspp-start.sh <lane> 97 47895 "$PWD/data/images/pulse-psp-usa.chd"
# then source the env.sh it names, which sets PP_HOME for psp-state.py
uv run --with websocket-client python3 scripts/psp-state.py --port 47895 load 1 \
    --file data/saves/pulse-psp/race-platinum-white-single-grid.ppst
uv run --with websocket-client --with evdev python3 scripts/emu-run.py -- \
    python3 scripts/psp-pending-drain.py --port 47895 --fire-frame 120 \
    --weapon rocket --drains 4 --out data/traces/pulse-pending-drain/rocket.json
```

The image path must be absolute: `ppsspp-start.sh` starts PPSSPP from its own directory. The
eleven drains above are kept in `data/traces/pulse-pending-drain/` (three JSON files, one per
run).

