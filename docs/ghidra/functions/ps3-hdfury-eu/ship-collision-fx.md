# HD's own collision-fx dispatch, read for the first time - and it is richer than Pulse's

2026-08-31. The open thread on HD's particle effects left
`WO_SHIP_COLL_SPARK_DAMAGE`'s owner at confidence 55 - "that a looping effect
needs one is the flag's own contract, that the owner is *wall contact* is
inference... what would settle it is HD's own dispatch, which nothing has
looked at." This reads that dispatch. **It does not confirm the wall-contact
guess as stated** - it finds a real three-function call chain and a
previously undocumented effect name, and the picture that comes back is more
specific than "wall contact": HD splits weapon damage from generic contact in
a way Pulse's own recovered dispatch does not obviously mirror.

## The chain

```
0x00875800 (reaction dispatch table, entry 11 of >=12, {func,toc} pairs)
  -> FUN_0010f730 @ 0x0010f730           ("a reaction handler", not renamed - see below)
       -> Ship_DispatchCollisionFx @ 0x000d14c8   (nearest-of-ten locator pick)
            -> ShipCollisionFx_Trigger @ 0x002d9730  (kind-switched particle spawn)
```

**2026-09-15: both functions below are corroborated by an independent
reading on a second binary and confidence raised past the `_q` threshold -
see "Corroborated on a second architecture" below.** The per-function
sections keep their original reasoning; the corroboration is additive.

### `Ship_DispatchCollisionFx` (`0x000d14c8`), confidence 78

Takes `(craft, contactPoint, kind)`. Reads ten pointer slots at
`craft+0x79d0..+0x79f4` - the same locator-array shape `hd-status.md` already
measured from the *data* side (`locators.vex` carries exactly ten `Ship
Collision Fx` nodes on `data/ships/detonator`) and the same count
`hd-status.md` predicted from it: "ten is also the number
`Ship_DispatchCollisionFx` picks the nearest of." This is that prediction
read from the executable rather than inferred from the node count. For each
non-null slot it calls `FUN_002d91e8(locator, contactPoint)` - confirmed by
raw disassembly to be squared Euclidean distance (`vectorSubtractFloatingPoint`
then a self dot-product) - and keeps the minimum, exactly Pulse's
nearest-of-N selection. The winner and the caller's `kind` are then passed to
`ShipCollisionFx_Trigger`.

Raw disassembly at the call site (`0x000d1714`, `bl 0x002d9730`):
`r3 = lwzx r3,r8,r11` (the winning locator, indexed by `iVar1*4+0x79d0`),
`r4 = rldicl r4,r27,0,0x20` where `r27` was set from the function's own third
parameter at entry (`or r27,r5,r5`, `0x000d1500`) - i.e. **`kind` is forwarded
unchanged from caller to callee**, confirmed at the register level rather than
trusted from the decompiler's parameter reordering (which for this function
renders the args in a confusing order - see the pitfall this avoided, below).

**Confidence 78 (was 68).** The behavioural match to Pulse's
`Ship_DispatchCollisionFx` is exact and independently corroborated by a
doc page written before this one existed, but nothing inside this function
names itself - the identification was, and still is, entirely structural.
Raised past the `_q` threshold 2026-09-15 by a second, independent
structural match on `ps4-omega-eu` - see "Corroborated on a second
architecture" below; still capped below 85 since neither reading is
runtime-verified.

### `ShipCollisionFx_Trigger` (`0x002d9730`), confidence 76

Takes `(locatorOrObject, kind, ...)` and gates the whole body on a flag byte
(`*(object+0xe4)+0x5f42 == 0`) before switching on `kind`:

- **`kind == 0`**: no-op, returns immediately.
- **`kind == 1`**: the "real" spawn path. Builds a locator-relative transform
  (a long run of `vectorMultiplyAddFloatingPoint` composing what reads as a
  3x4 or 4x4 matrix), allocates a `0x180`-byte object of type `0x21e|0x21e`-tagged
  via `FUN_006762b8`, and names it from a pointer read at TOC displacement
  `0x6a94` - resolved (TOC `0x008ad4d8`, the ordinary default TOC; this
  function needed no per-function TOC correction) to `0x008b3f6c`, which holds
  `0x007a1c68`, which is the string **`WO_SHIP_SPARK_DAMAGE_WEAPON`** -
  **not previously recorded anywhere in this repository.** It is not in
  `crates/raceplay/tests/psys_inventory_ground_truth.rs`'s HD notes, not in
  `hd-status.md`, not in the picked handover thread. Whether it is a `.pob`
  the disc actually ships (as opposed to a name only the executable
  references) is unchecked here - see Open.
- **`kind == 2`**: the no-damage path, and it repeats the same
  `< 0x16` / `& 0x206040` game-state mask `FUN_002d9270` uses to choose
  between a plain and a `_ZONE` resource set (see that function's own
  reading, in the picked thread's evidence). Under the mask it names the
  spawn from TOC `+0x6aa0` (`0x008b3f78`, holding `0x007a1ca8`,
  `"WO_SHIP_SPARK_NODAMAGE_ZONE"`); otherwise from `+0x6a9c` (`0x008b3f74`,
  holding `0x007a1c88`, `"WO_SHIP_COLL_SPARK_NODAMAGE"` - the bare name,
  confirmed to be the same string `docs/formats/hd-status.md` and the picked
  thread already know as an asset on the disc).
- **`kind == 3`**: a teardown/release call (`FUN_00281cb8(x, 1)`), gated on a
  flag bit (`object+0x34 & 0x1000`) and only if a stashed handle
  (`in_stack_00000094`) is non-null. Read as the release half of the
  attach/detach pair `oag_raceplay`'s own `sparks_attached` doc comment
  already predicted a looping effect needs.

**What this does not show.** No branch here names `WO_SHIP_COLL_SPARK_DAMAGE`
(the plain, non-weapon damage variant) or `WO_SHIP_SPARK_DAMAGE_LEACHBEAM`.
Only four `kind` values exist (0-3) and all four are read above in full - this
is not a partial read stopping short of a fifth case. Either this function is
not the sole owner of every `WO_SHIP_*SPARK*` variant (a sibling function
plays the plain-damage one), or the plain-damage variant is reached through a
different caller of this same function with a `kind` this pass's one found
call site never supplies. Both are open - see below.

**Confidence 76 (was 65).** Four literal string names pin the variant
selection across two of four branches (as strong a signal as Pulse's own
`ShipCollisionFx_Trigger` read at 85), the switch is branch-clear, and the
flag-gated no-op/spawn/spawn/teardown shape matches what
`oag_raceplay::Race::sparks_attached`'s doc comment already needed to
exist. The kind-to-Pulse-variant mapping still isn't a one-to-one match to
Pulse's own three kinds, and `WO_SHIP_COLL_SPARK_DAMAGE` itself is still
absent from all four branches read here - that gap is not closed, just now
independently explained (see below), which is why this moves into the
70-84 band rather than higher.

### Corroborated on a second architecture

**2026-09-15.** [`ps4-omega-eu/ship-collision-fx.md`](../ps4-omega-eu/ship-collision-fx.md)
read the same chain independently on `eboot.bin` (x86-64) - found by
searching for these three `WO_SHIP_*` string names and following their
cross-references, not by looking for a structural match to this page. It
landed on the same three-way `kind` mapping (0/off, 1/weapon, 2/zone-masked
no-damage) and the same ten-slot locator cap this page's own two functions
read. Two independent decompilations of two unrelated ISAs reaching the
same kind mapping is the "second binary" the confidence rubric weighs above
a second reading of the first - hence both functions' scores above.

**It also resolves this page's own open question about the missing
variants**, in the "sibling function" direction rather than the "different
caller, different kind" one: on the PS4 binary, `WO_SHIP_COLL_SPARK_DAMAGE`
(plus a fourth variant this page never found, `WO_SHIP_COLL_SPARK_DAMAGE_ZONE`)
and `WO_SHIP_SPARK_DAMAGE_LEACHBEAM` are each referenced from a different
function, not from `ShipCollisionFx_Trigger`'s own PS4 counterpart. Whether
HD's own binary has the matching three sibling functions is not checked -
the PS4 finding is real and independently verified on *that* binary, but is
being used here as a strong lead for this one, not substituted for it.

**One divergence, deliberately not resolved here**: the PS4 switch has at
least two `kind` values (4, 5) this page's read never found, one of them
(`kind == 5`) spawning an unrelated effect (`WO_FORCE_FIELD`) with nothing
to do with collision sparks. Two explanations are open and neither is
checked: this build could genuinely combine behaviour HD/Fury and 2048 keep
separate (Omega is a remaster of both), or the PS4 binary could simply
inline a sibling dispatcher's body into the same switch more aggressively
than this compiler does - `ps4-omega-eu/ships-effects.md`'s own
`MagstripWake_Construct` finding already recorded that binary inlining setup
this one calls out to separately. Either way it doesn't change the kind
0-3 mapping both binaries agree on above.

### The dispatch-table entry, `0x0010f730` - `Cannon_ApplyCraftHit`, confidence 72

**2026-09-24: it is the Cannon's craft-hit handler.** The earlier read
stopped at the spark call. The block above it, re-read for the Pulse
hit-spark question, writes the struck craft's pending-hit channel exactly
as Pulse's `Cannon_MarkCraftHit`/`Cannon_ApplyCraftDamage` do
([`psp-pulse-usa/cannon-quake-leachbeam.md`](../psp-pulse-usa/cannon-quake-leachbeam.md)):

```c
if (round->flags /* +0x40 */ & 1) {                       // after `|= 0x24`
    victim->attacker /* +0x13c */ = shooter;
    victim->by_rival /* +0x124 */ = FUN_0012d7e0(...);
    victim->kind     /* +0x138 */ = 3;                   // the Cannon's own tag
    victim->pending  /* +0x120 */ += stats->0x90;        // damage per bullet, by position
    victim->slowdown /* +0x130 */ += stats->0x94;        // slowdown time, by position
}
Ship_DispatchCollisionFx(victim_entity->0xf0, contact, 1); // WO_SHIP_SPARK_DAMAGE_WEAPON
```

So **on HD the Cannon throws its own spark on a craft hit, from the weapon's
side**: `WO_SHIP_SPARK_DAMAGE_WEAPON` on the locator nearest the contact.
On Pulse the Cannon spawns nothing on a craft, and the struck hull sparks
from `Ship_Damage` instead
([`psp-pulse-usa/shield.md`](../psp-pulse-usa/shield.md), "`Ship_Damage`'s
weapon branch throws the hit sparks"). The spark call is not inside the
`& 1` gate. `Ship_DispatchCollisionFx` has no other direct caller.
Confidence **72**: the tag literal `3` and the three field offsets match
Pulse's Cannon field for field. Two things are not read: which stats fields
`+0x90`/`+0x94` are, and whether HD's own `Ship_Damage` also sparks.

What follows is the 2026-08-31 reading, kept as written:

**Confidence below 50, per `CLAUDE.md`'s own rule - left as `FUN_0010f730`.**

It is entry 11 (0-indexed, byte offset `0x58`) of a table of >=12 raw
`{func, toc}` descriptor pairs starting `0x00875800` - the same shape as the
already-named `g_CraftVtable`/`g_DebrisVtable` (`physics.md`), i.e. a
reaction/handler table selected by some contact or material-pair type this
pass did not identify. Its own body runs an indirect ("virtual") call through
an object's own vtable slot `+0x44` to get a contact result into two stack
buffers, ORs `0x24` into a flags word at `object+0x40` - the same
flag-writing shape Pulse's own contact-response code uses
(`docs/ghidra/functions/psp-pulse-usa/contact-response.md`'s `0x20`/`0x400020`
bits) - and then unconditionally calls `Ship_DispatchCollisionFx` with
`kind` **hardcoded to the literal `1`** at this call site (confirmed in
disassembly, not decompiler paraphrase).

That hardcoded literal is structurally identical to Pulse's own "`kind` is
hardcoded `0` at that call site" wall-contact reaction
(`contact-response.md`) - a reaction table entry that always fires one fixed
kind is exactly the shape a per-material collision reaction takes in this
codebase. **But `kind == 1` is the branch that names
`WO_SHIP_SPARK_DAMAGE_WEAPON`**, a weapon-sounding name, which is the reason
this entry is not named `Ship_WallContactReaction` or similar on the
strength of the structural match alone - doing so would be exactly the kind
of plausible-but-unverified name `CLAUDE.md` and `vex-classes.md`'s own
"framing trap" section warn against. What table index 11 actually represents
- wall, weapon impact, or something this pass has not distinguished - is
undetermined. See Open.

## The reusable technique, and why it was necessary

Every step above needed the whole-image literal-address technique
`toolchain.md`'s PS3-traps section already describes (`zone-effectsettings-loader.md`'s
"nineteenth pass") - `get_xrefs_to` on every string and every dispatch-table
address in this chain came back **empty**, consistently, because each
consumer reaches its target through its own per-function TOC rather than the
one Ghidra defaults to. What is new here is doing that search **with a
script instead of by hand**: for a target address, walk every function's
`r2` value (read from the program's own context register - reliable, because
`AssignPs3R2FromOpd.java` already populated it during import, confirmed by a
before-writing sanity check that reproduced `zone-effectsettings-loader.md`'s
already-known `Scene_PrepareFrame @ 0x003aaf8c: lwz r9,-0x61f8(r2)` finding
exactly, with zero other hits), compute the byte displacement to the target,
and keep only functions whose own disassembly contains a `d(r2)`-addressed
instruction at that exact displacement. This is mechanical, sound (validated
against a known answer before being trusted on an unknown one), and turns a
technique that previously took nineteen manual passes into a few seconds per
target - see `run_script_inline`'s script body, not committed anywhere but
reproducible from this description. Worth reaching for first on any future
"this string/global has no xrefs" dead end on this binary, before assuming
the consumer doesn't exist.

One target searched this way came back **empty** and stayed empty even after
widening to the dispatch table's own base address (`0x00875800`) - the
reaction table is reached through at least one more hop (very likely a
runtime object field holding the table pointer, populated once at
construction, itself reached through machinery this pass did not trace) than
the single-TOC-slot pattern the rest of this chain used. That is why
`FUN_0010f730`'s own caller/index is open rather than read.

## 2026-11-15: who owns the looping spark, and kind 0 is not a no-op

Lane `hd-impact`. This section corrects two readings above: "`kind == 0`: no-op, returns
immediately" and "`Ship_DispatchCollisionFx` has no other direct caller" (true, and beside the
point: the contact path calls the trigger itself). The sound half of the same ring walk is on
[collision-cues.md](collision-cues.md).

| Address | Kind | Name | Confidence |
| --- | --- | --- | --- |
| `0x000e6fd8` | function | `Ship_SpawnContactFx` | 80 |

### The chain

```text
Ship_UpdateEntity ring walk, per contact record              0x000ec378..0x000ec4a4
  not under a Shield (slot bit 0x10), and for some local view i:
  the view shows this craft (ship+0x7a3c[i], and FUN_002d4c20's mask bit),
  0 < |view eye - record point|^2 < 10000
    -> Ship_SpawnContactFx(ship, record, min(|p| * 0.0125, 1))      call 0x000ec9fc
         nearest of the ten locators (ship+0x79d0) to the record's point   0x000e6fd8..0x000e71c8
         Track_UpdateCursor(*(ship+0x7d84), .., search 100)               0x000e726c
         kind = record.friction > 0 ? 0 : 2                               0x000e7348, 0x000e7414, 0x000e7730
         if the craft is not racing (state != 1): kind = 3                0x000e7428..0x000e7434
         -> ShipCollisionFx_Trigger(locator, kind, basis...,
                                    instance = ship+0x7d30, matrix = ship+0x7d40)   0x000e74dc
         ship+0x7d80 = 1                                                  0x000e74f0
         the player, racing: pad rumble 0x000a3528(0.3 * intensity, 0.6, .., motor 3 or 1 by
         which side of the craft the point is on)                         0x000e76c0..0x000e7754
```

`ship + 0x7d30` is the particle instance `Ship_Construct` makes from
`WO_SHIP_COLL_SPARK_DAMAGE` (or its `_ZONE` twin), attached, and stops at once
(`0x000df6a0`..`0x000df708`: `FUN_002c9108(.., fourcc 'DSPS', .., 1, 0)`, the lookup
`0x0027c288`, then `0x00281db8(instance, 1)`). `ship + 0x7d84` is the `"AI track data"` handle
([pilot-assist.md](pilot-assist.md)), not an effect.

### `ShipCollisionFx_Trigger` kind 0 and kind 3: the ship's own instance

The dispatch at `0x002d97ec`..`0x002d9804` sends kind 1 to `0x002d9878`, kind 2 to
`0x002d9d18`, kind 3 to `0x002d9bd8` and **anything under 1 to `0x002d9bd0`, which returns
unless the kind is 0 and then falls into `0x002d9bd8`**. So kinds 0 and 3 run one body, on the
instance the caller passed on the stack (`sp + 852` after the prologue; null returns):

```text
0x00281cb8(instance, 1)                                   start it                  0x002d9c18
0x00283b40(instance, craft velocity * (1 / 60))           the instance's velocity   0x002d9c20..0x002d9c40
*matrix = the caller's three basis vectors, translation = the locator's world position
                                                                                    0x002d9c48..0x002d9c70
0x00280ca8(instance, &block)                              read the scale block      0x002d9c74
x = min(|craft velocity| * 0.0125, 1.0) + intensity       0x002d9c7c..0x002d9cec
block[5] = x < 0.1 ? 0 : x                                0x002d9cf0..0x002d9d00
0x002846d0(instance, &block)                              write it back             0x002d9d0c
```

The constants are at TOC `+0x6a6c`..`+0x6a7c` (`0x008b3f44`: `1/60`, `1.0`, `0.5`, `0.0125`,
`0.1`). `intensity` is the caller's `f1`, `min(|p| * 0.0125, 1)`. The earlier reading of kind 3
as a release took `0x00281cb8(x, 1)` for a teardown; the constructor's stop is the sibling
`0x00281db8`. What tells kind 0 from kind 3 afterwards is only the word the trigger stores at
`locator + 0xe0` (`0x002d97dc`), whose reader was not looked for.

### Who lets go

Every frame `Ship_UpdateEntity` (`0x000ebf8c`..`0x000ebfb8`) tests `ship + 0x7d80`: when no
contact effect was asked for this frame and the instance is running (`instance + 0x170 & 1`),
it stops it (`0x000ed0cc`), then clears the byte. The same block decays the contact measure,
`ship + 0x5f78 *= 0.85` (`0x000ebf80`..`0x000ebf94`).

### What this settles and what it changes for this engine

- **The owner of the looping `WO_SHIP_COLL_SPARK_DAMAGE` is the contact ring**: any record
  with friction, a wall's or another craft's, restarts the ship's one instance at the locator
  nearest the record's point, and the first frame with no such record stops it. Confidence 85
  (static, both functions read at instruction level; not run). `contact_fx.rs`'s attached mode
  is that rule for the track; its "confidence 55 on the owner" is this.
- **A craft-to-craft contact throws the same sparks**, on both craft, each from its own nearest
  locator. This engine starts them for a wall only on HD. Open, ready to wire.
- **Every craft a view can see within 100 units throws them**, not the seat's craft alone.
  Wired (`crates/raceplay/src/field_sparks.rs`): one riding `Stage` instance per opponent, the
  same start/hold/release rule as the seat's, asked only from a craft within 100 units of a local
  view's eye (the player's and each extra seat's) and not under a Shield. A full twelve-craft grid
  reaches 11 such instances beside the seat's own pool, inside the stage's 64.
- **A frictionless record throws kind 2** (`WO_SHIP_COLL_SPARK_NODAMAGE`, or the `_ZONE`
  file under the mode mask), a one-shot. Read on [collision-cues.md](collision-cues.md)
  ("2026-11-23: which records carry no friction, and the spark they throw"): floor, mag floor
  and reset contacts carry friction 0 (`g_ShipFloorFriction` at `0x0098d5b8`, never written,
  conf 78) and throw kind 2 while racing; walls and live craft carry `0.035` (`0.025` for
  walls in the masked modes) and keep kind 0; `Cage Collision` makes no collider (conf 82)
  and a wreck's compound is never paired with a craft's box (conf 75).
- **The spark's strength is `min(speed / 80, 1) + min(|p| / 80, 1)`, cut to zero under 0.1**,
  in the instance's scale block slot 5, and the instance carries the craft's velocity over 60.
  Wired (`oag_fx::sparks::attached_strength`) where the effect is authored looping, the craft's
  velocity carried; Pulse and Pure keep `severity`. The wall record's `p` is the frame's largest
  contact impulse (`WallResponse::impulse_largest`, what the sound law reads). That slot 5 is
  the particle system's *severity* was a stand-in and is wrong: read 2026-11-25, slot 5 is the
  emission **count** multiple ("2026-11-25: slot 5 is the particle count", below).
- **RPCS3**: see [particle-triggers.md](particle-triggers.md), "2026-11-15: the damage smoke
  re-read, and a film of a hit", for the frames where two hulls touch.

## Open

- **What names the plain `WO_SHIP_COLL_SPARK_DAMAGE` and
  `WO_SHIP_SPARK_DAMAGE_LEACHBEAM` variants on *this* binary is still
  unfound**, though the shape of the answer is no longer a mystery -
  `ps4-omega-eu/ship-collision-fx.md` found the equivalent names owned by
  three sibling functions there, and HD/Fury very plausibly has the same
  shape. `ShipCollisionFx_Trigger`'s four `kind` values (0-3, all read) do
  not cover them here either way. Finding this binary's own three sibling
  functions - not just assuming the PS4 answer transfers - is the actual
  next step.
- **`WO_SHIP_SPARK_DAMAGE_WEAPON` is a newly found name**, referenced only
  from `ShipCollisionFx_Trigger`'s `kind == 1` branch. Not cross-checked
  against the disc's own `.pob` inventory (`psys_inventory_ground_truth.rs`'s
  `hd` module) - do that before deciding whether it needs a
  `NO_TRIGGER_RECOVERED`-style entry or is already covered under a name
  variant this repo already lists.
- **Whether this binary's own switch has the PS4 build's extra `kind`
  values (4, a no-op; 5, `WO_FORCE_FIELD`, unrelated to collision sparks)**
  is unchecked - not found in this pass's read, but this pass did not
  specifically look past `kind == 3` either. If HD's own switch turns out
  narrower, that would favour the "PS4 inlines more aggressively" reading
  over "PS4 combines HD+2048 logic" - see `ps4-omega-eu/ship-collision-fx.md`'s
  own open pair of hypotheses, neither resolved yet.
- **HD may have a shield-state damage smoke that Pulse lacks.** The EBOOT
  names `WO_DAMAGE_MILD`, `WO_DAMAGE_MODERATE` and `WO_DAMAGE_CRITICAL`
  (`0x0079be40`..`0x0079be68`, path strings at `0x007a1a20`..`0x007a1a68`).
  Pulse has no such names, and a Pulse craft at low shield draws nothing.
  Their consumer is unread: the only xref is a data pointer at `0x008b2fa0`,
  so the TOC-displacement search above is the way in. Also unread: whether
  HD's `Ship_Damage` throws hull sparks the way Pulse's does.
- **Index 11 is now identified as the Cannon's craft hit** (2026-09-24,
  above); the table's key is still unread.
- **What `0x00875800`'s reaction table is keyed by, and what index 11
  represents**, is undetermined - the table itself is reached through at
  least one hop this pass's literal-address search technique could not close
  in one step (see above). Whether index 11 is wall contact, weapon impact,
  or something this pass has not distinguished is the actual open question
  the picked thread's confidence-55 bullet asked about, and it is **still
  open**, now with a concrete function (`FUN_0010f730`) and a concrete blocker
  (the table's own base is a second hop away) rather than no dispatch read at
  all.
- The other 10+ entries of the `0x00875800` table are unread; at least one
  (`FUN_0010f390`, entry 1) does something unrelated to particle effects
  (queues something into a small array), confirming the table is a general
  reaction dispatch and not specific to collision fx.

## History

- 2026-09-24: `FUN_0010f730` renamed `Cannon_ApplyCraftHit` (72): it writes the
  Cannon's pending-hit channel, tag `3`, before its spark call.
- 2026-08-31: `Ship_DispatchCollisionFx_q` 68, `ShipCollisionFx_Trigger_q`
  65 - entirely structural, single binary, `_q` suffixed per the rubric.
- 2026-09-15: raised to 78 and 76 respectively, `_q` dropped - an
  independent reading on `ps4-omega-eu` (x86-64) reached the same kind
  mapping without looking for a structural match to this page first. See
  "Corroborated on a second architecture" above.

## See also

- [`memory.md`](memory.md) - the two-TOC defect this whole chain had to route
  around
- [`vex-classes.md`](vex-classes.md) - an unrelated table (`g_VexClassTable`)
  sitting nearby in the same data segment; ruled out as a dead end for this
  question early in this pass, kept here as a note so a future reader does
  not re-walk it expecting a trigger
- `docs/ghidra/functions/psp-pulse-usa/contact-response.md` - Pulse's own
  `ShipCollisionFx_Trigger`/`Ship_DispatchCollisionFx`, the shape this page
  compares HD against throughout
- [`ps4-omega-eu/ship-collision-fx.md`](../ps4-omega-eu/ship-collision-fx.md) -
  the second, independent reading that raised this page's confidence

## 2026-11-17: the pair contact starts the attached spark

`ContactFx::advance` takes the seat's craft-to-craft contact (`PairContact`, set by
`Race::resolve_craft_pairs`) beside the wall contact: it ignites the attached
`WO_SHIP_COLL_SPARK_DAMAGE` at the nearest locator when the effect is looping, and the stop rule
counts a pair contact as a contact. Test `a_pair_contact_starts_and_ends_the_attached_spark`.
Burst-effect titles (Pulse, Pure) are untouched by the gate. 2048 and Omega: checked, applies,
not wired.

## 2026-11-25: slot 5 is the particle count

Lane `hd-contact-sparks`. `0x002846d0` and its reader of instance `+0x44` close the open item
"what slot 5 does": the scale block's slot 5 is how many particles an emission throws.

**The block's destination.** `0x002846d0(instance, &block)` (named `ParticleInstance_SetScaleBlock`)
copies the block's eight floats to instance `+0x30..+0x4c`, so slot `k` lands at `+0x30 + 4k`
(slot 4 `+0x40`, slot 5 `+0x44`, slot 7 `+0x4c`), then derives `+0x64..+0x7c` from the
emitter record: `+0x64/+0x68/+0x6c` = slot 1 x slot 3 x `+0x54` x the record's extents
(`+0x34/+0x38/+0x40`), `+0x70/+0x74` = slot 3 x slot 0 x `+0x50` x the record's speeds
(`+0x48/+0x4c`), `+0x78` = gravity x slot 3, `+0x7c` = rate (`+0x4cc`) x `+0x48` (slot 2). It
walks the instance's children (`+0x24`) and siblings (`+0x1b0`) and gives each the same block
(`0x002849bc`, `0x002849d4`, the recursion is the function's own calls). Slot 5 is stored and
used by none of that arithmetic. Confidence 85 (disassembly read in full).

**The reader.** `ParticleInstance_UpdateEmission` (`0x002869b0`, the per-instance emitter tick,
named from this reading) is the only reader of `+0x44` in the particle code's range
(`0x00280000`..`0x0028c000`: a scan for `lfs`/`lwz` with displacement `0x44` finds `0x00286b04`
here and the block reader `0x00280cd0`). Its emission loop, per emission:

```text
interval = instance[+0x40] * Random_RangeInt(record[+0x64], record[+0x68])     0x00286ab8..
count    = instance[+0x44] * Random_RangeInt(record[+0x6c], record[+0x70])     0x00286b04..
n        = ceil(count)         (x + 2^52 - 2^52 rounds to nearest; +1 when that rounded below x:
                                the doubles at 0x008b29c8 / 0x008b29d0 are -2^52 / +2^52)
if n + live(+0x150) <= record[+0xa0]: spawn n particles (0x00281788)
```

`Random_RangeInt` (`0x0028c570`) is the uniform integer in `[lo, hi]` off the system's generator
(`Random_RangeFloat`'s sibling at `0x0028c660`). The record's `+0x64..+0x70` are the authored
interval and per-emission count (`pob.md`, `interval_ticks` and `per_emission`), so **slot 4
scales the time between emissions and slot 5 the particles per emission**. Slot 5 = 0 throws
nothing (the emission still counts, and `+0xc` is decremented); any positive slot 5 throws at
least one particle. Confidence 78: two readers agree on the field (the writer `0x002846d0` and
this loop), the cap and the rounding are read at instruction level; **not run** (a live A/B of
instance `+0x44` on a running spark is the way to move it past 80).

**What it changes here.** `ShipCollisionFx_Trigger` kinds 0 and 3 write `min(speed * 0.0125, 1)
+ intensity` (`0..2`, zero under `0.1`) into slot 5 and nothing else, so the attached spark's
strength is a **count multiple at neutral severity**, not a severity. Wired:
`oag_fx::psys::System::ignite_counting` and `Stage::set_count_scale`
(`crates/fx/src/psys/counted.rs`) throw `ceil(count_scale * drawn count)` per emission;
`contact_fx.rs` (seat, wall and pair) and `field_sparks.rs` (opponents) pass
`sparks::attached_strength` there and leave severity `1.0`. Tests
`the_count_scale_multiplies_each_emissions_particles_and_rounds_up`,
`ignition_without_a_scale_keeps_the_authored_count` (fx) and
`the_seats_attached_spark_plays_at_the_attached_strength` (raceplay, red with the count dropped:
it asserts `count_scale == law`, `scale == 1.0`). Pulse's burst (`sparks::severity`) is untouched.
The original rewrites the block each frame a record asks; ours writes it when the contact starts
and holds it (unchanged from row 1).

**Lineage.** 2048 and Omega: checked the writer only. Omega's `ShipCollisionFx_Trigger` kinds 0
and 3 share one body as HD's do (`../ps4-omega-eu/ship-collision-fx.md`), so the block write is
there; the emission loop's `+0x44` consumer was not located on either, so the count law is
**not checked** there and the wiring stays HD's (the title carrying the looping effect). Weapon
lineage: not a weapon change.

## Names applied (2026-11-25)

| Address | Name | Confidence | Evidence |
| --- | --- | --- | --- |
| `0x002846d0` | `ParticleInstance_SetScaleBlock` | 80 | stores the block to instance `+0x30..+0x4c`, re-derives `+0x64..+0x7c`, recurses over children and siblings (read in full) |
| `0x002869b0` | `ParticleInstance_UpdateEmission` | 72 | the emission loop reading `+0x40`/`+0x44` against the record's interval and count ranges, the live cap and the spawn call; named from the loop, the caller chain not walked |
| `0x0028c570` | `Random_RangeInt` | 78 | uniform integer in `[lo, hi]` off the system's generator, called twice per emission with the record's `+0x64/+0x68` and `+0x6c/+0x70` |

## The spark's look against ours (2026-12-02)

Lane `hd-sparks`. The maintainer's report: HD's contact sparks draw white and their shape and
texture look wrong. RPCS3 0.0.44-20683, Talon's Junction, the Fury Feisar, one wall scrape and one
craft-to-craft contact filmed with `scripts/rpcs3-hd-contact-film.py` (the command ring of every
frame, the textures its particle draws bind, the pushbuffer camera).

**What the original draws** (the ring's `QUADS` draws, view-space vertices; wall scrape, one craft in
contact, strength about 0.67; confidence 85):

| Texture (RSX offset, 64 x 64 DXT5 unless noted) | Emitter | Quads at 4 frames | Quad colour | Shape |
| --- | --- | --- | --- | --- |
| `0ba75780` (grey halo, white core) | `WO_SHIP_COLL_SPARK`, `_TRAIL` (class 6, render mode 5) | 8 | `(254, 182, 37)`, alpha 254 | one sprite quad per particle: `0.7` to `1.6` view units long and `0.4` to `1.0` wide at birth, up to `5` long and `0.06` wide (ratio 100 to 300) at 550 km/h |
| `0ba76780` (white core, yellow halo) | `bits` (class 7, render mode 6) | 72 | `(254, 254, 254)` | **three quads per particle** (twelve vertices): head cap `v` 1 to 0.5, body `v` 0.5, tail cap `v` 0.5 to 0, one depth per particle; `0.4` square at birth, streaks up to `7.8` long at 165 u/s |
| `0849fa80` (32 x 32) | the smoke root (class 3, alpha over) | 1 to 2 | grey `(161, 123, 86)` to `(70, 68, 68)`, alpha 199 falling to 9 | camera-facing |

The counts follow the law already wired: `bits` throws 10 a tick times the slot-5 strength over a
10-tick life (24 particles after four frames: 72 quads), the orange emitter 3 a tick over 2 ticks.
The picture of a scrape at 500 to 600 km/h is a thin gold-yellow streak from the contact (hue 59,
saturation 0.49 over the streak's bright pixels, `(0.93, 0.93, 0.48)`), a few white dots and grey
puffs. Never a white blob.

**Why ours was white** (read in code, confirmed by the draw): `COLLISION_SPARK_EFFECT` was in `oag_hd`'s
`SPRITES` (the smoke samples its sprite) but in neither `FAR_BARS` nor any capped list, so both
streak emitters took the procedural strip, which samples no sprite
(`EmitterSpec::samples_sprite`): the bright emitter's orange palette and `bits`' white palette
stacked additively into one white blob, a few dozen pixels across. Before and after, the same scrape
(`--force-wall-slide 60:0`, ticks 64 to 76), bright pixels (V >= 0.75) in the spark box: hue
random and saturation `0.02` to `0.03` (white) before; hue `38` to `56` (yellow) and saturation
`0.08` to `0.10` after.

**What changed**: `COLLISION_SPARK_EFFECT` joins HD's `FAR_BARS` (the class-6 emitters draw as the far bar
with their own aspect and sprite), and a new per-effect list `oag_title::Effects::capped_bars`
(`oag_fx::psys::streak::Kept::capped`) keeps class 7 as the capped bar for it. The capped bar is the
strip Pulse's PSP builds for class 7 (`particle-system.md`, `ParticleSystem_DrawCappedStreak`); the
ring's three quads and their `v` ranges are that strip with HD's bottom-up `v`. Whether the
depth rule for mode 6 is the mean or the farther of the two ends is unread (all twelve vertices of a
particle share one depth in the ring). Probe, quad long and mid sides at strength 0.67 and
46 u/s carried: orange `1.2` to `1.7` long, `0.4` to `1.0` wide, the original's `0.78 x 1.58`,
`0.72 x 0.77`, `1.33 x 0.67`.

**Not closed**:

- **Saturation.** Ours `0.08` to `0.10` against the original's `0.49`. The scenes differ (the original's
  streak is 550 km/h and near the lens), so this is not a pair; the open cause is the long orange
  streak below.
- **The orange streak's length at speed.** The original's `WO_SHIP_COLL_SPARK` and `_TRAIL` quads reach 5
  to 14 view units at 165 to 190 u/s, which is 2 to 4 ticks of the craft's travel, while the records
  author `+0x4d0 = 0` and a speed of `0` to `0.002` a tick (only `bits` carries, `0.3`, and its 7.8-unit
  streaks are exactly what 0.3 of 165 u/s over nine ticks gives). Ours stays under `1.7` at any
  speed. Which mechanism stretches them (a velocity the instance adds regardless of `+0x4d0`, or the
  local-space frame carrying the position while the origin stays) is unread; both flags
  (`0x82000011`, `0x84000211`) leave `0x2` clear, so the frame ride is not the obvious one.
- **The pair contact** was filmed (`rpcs3-hd-contact-film.py --mode pair --back 3`: the same three textures, 33 white, 6 orange and 2 smoke
  quads two frames after the contact at 490 km/h) but ours has no scenario that makes a pair contact at
  a chosen tick, so there is no pair.

**2048 and Omega: checked, applies, not wired.** Both ship `WO_SHIP_COLL_SPARK_DAMAGE` with the
same draw classes (modes 2, 5 aspect 3.0, 6; 2048 also the `_TRAIL` embers, Omega has none): test
`hd_2048_and_omega_ship_the_collision_spark_with_the_same_draw_classes`. Their
`far_bars` and `capped_bars` do not list it and no frame of their spark has been paired.

**RPCS3**: build 0.0.44-20683 (the binary dated 2026-12-02) refused the `hd-race-talons-venom-pack` state (the others were not tried)
(`No savestate file found or savestate not compatible`); a cold walk (`emu-hd-race-walk.sh <lane> 8 0 0`,
262 s) replaces a restore. The attach needs `OAG_RPCS3_GDB` unset (`emu-env.sh`'s `env.sh` sets it).

## What stretches the orange streak: not the particle code (2026-12-02, `spark-trail`)

The open item above ("The orange streak's length at speed") asked where `Psys_UpdateParticles`
gives a class-6 particle its two ends and what the craft's carried velocity (instance `+0x160`)
does for an emitter with `+0x4d0 = 0`. Both are answered statically, and **nothing in the
particle code stretches either orange emitter with the craft's speed**. Read headless
(`analyzeHeadless -readOnly`, `/hdfury/EBOOT-ps3-hdfury-eu.elf`) and the SPU job with
`scripts/ps3-spu-disasm.py 0x0080a000 0x1b80`.

**The records** (parsed by `oag_pob`, `DATA02`'s `/data/psys/wo_ship_coll_spark_damage.pob`):

| Emitter | Flags | Shape | Speed (ticks) | Life | Per tick | Aspect `+0x4c8` | `+0x4d0` | Roll channel | Children |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `WO_SHIP_COLL_SPARK` | `0x82000011` | 1 (line, extent 0) | 0 +- 0.002 | 2 | 3 | 3.0 | 0 | 0 | none |
| `bits` | `0x80000201` | 1 | 0.06 +- 0.071 | 10 +- 10 | 10 | 1.0 | 0.3 | 0 | none |
| `WO_SHIP_COLL_SPARK_TRAIL` | `0x84000211` | 3 | 0 +- 0.098 | 29 +- 2 | 1 | 1.0 | 0 | 0 | none |

**The two ends** (confidence 84, static, the PPU update and the SPU job agree instruction for
instruction):

- `Psys_InitParticle` (`0x00289890`) sets the position `+0x20`, the streak's other end `+0x30`
  and `+0x40` to the spawn point; for a world-space emitter (record `+0x20 & 2` clear, both orange
  emitters) the streak end is taken through the instance matrix with the position
  (`lbz +0xc1d` at `0x00289988`, the `vmaddfp` chain to `0x00289e68`).
- The per-instance prologues (`0x00281060`, `0x00286698`, `0x00288d98`) store
  `(record +0x20 >> 25) & 1` to the render state's `+0xc1e`; `Psys_BuildUpdateContext`
  (`0x00281ec0`) writes `ctx+0x8 = (+0xc1d != 0) && (+0xc1e == 0)`.
- `Psys_UpdateParticles` (`0x0028cc10`): `ctx+0x8` set copies the position into `+0x30` before
  the step (`0x0028cd64`..`0x0028cd78`), then `position += velocity * ctx+0x10`
  (`0x0028cdd0`..`0x0028cde8`). The SPU job: `0xad4`..`0xaf4` the same copy, `0xf50` the branch
  that skips it, `0xb3c` the step.
- So **`WO_SHIP_COLL_SPARK` (bit 25 set) keeps its spawn point as the far end** and
  **`_TRAIL` (bit 25 clear) drags it to last tick's position**. This is
  `pob::flags::STREAK_FROM_SPAWN` (`0x200_0000`), already wired as `Render::Streak { from_spawn }`.
- Either way the streak is the particle's own travel: `WO_SHIP_COLL_SPARK` moves at most
  `0.002` a tick for two ticks, so it is a zero-length bar of `2 * aspect * size` by `2 * size`.

**The carried velocity is read once, and multiplied by `+0x4d0`** (confidence 85): particle
velocity `+= instance +0x160 * record +0x4d0` (`lfs f0,0x4d0(r10)` at `0x002899f4`, `vmaddfp` at
`0x00289a10`); the second read, `0x0028a330`..`0x0028a354`, gives a child system `+0x160` = the
parent particle's velocity times the child's `+0x4d0` (no emitter here has a child). A scan for
the displacement `0x160` over `0x0027c000`..`0x002d0000` finds no other reader in the particle
code: the rest are the instance constructors (`0x002818a8`, `0x00281ab0`, cleared),
`0x00283b40` (writes it down the instance tree) and stack slots. With `+0x4d0 = 0` both orange
emitters ignore the craft's speed; `bits`' 0.3 is the only carry, which matches its 7.8-unit
streaks. Ours scales the carry by `child_velocity_inherit` the same way (`psys::carried`).

**Other places a stretch could hide, each read and empty:**

- The spawn functions' sub-frame spread (`0x00292ad8`'s two paths, `0x00293170`..`0x002931c0`
  and `0x002931c8`..`0x00293214`): when `*(TOC+0x5714)` is set, the `i`-th of `n` particles
  is moved by `instance +0xd0 * i / n`, **both** `+0x20` and `+0x30` by the same vector.
- The roll step (`ctx+0x6b0`, `0x0028d0xx`; SPU `0xd34`..`0xd60`, `0x1018`, `0x1080`) writes
  word 0 of `+0x30`, which on a class-6 particle is the far end's `x`; both orange emitters
  author a constant roll of `0`.
- `0x00281cb8` (the trigger's "start") only ORs the instance flags down its child chain.
- `Psys_DrawInstance` (`0x002c9248`) hands the job the plain view matrix for a world-space
  emitter (`record +0x20 & 2` clear), so both ends go through the same matrix.

**The film agrees at the first frame.** Splitting the ring's orange-texture quads by draw (both
emitters bind `0ba75780`): `wallfilm2` frame 4 (the HUD reads 165 km/h at frame 10) has one draw of four quads at depth
`-5.7`, long/short `2.99` to `3.01`: exactly `aspect 3`, zero length. The later frames' longer
quads (`|B - A|` 0.2 to 1.2 at frames 7 and 10 of that film; up to 4 units at 550 km/h, always
at depth `-1.3` to `-3`) are near the lens, where the farther-depth rule (`engine-trail.md`, "The
class-6 draw law") scales the nearer end out. What moves those ends apart is **not read**: the
particle code above cannot. The live read that settles it: on RPCS3, at one scrape frame,
dump the instance's particle pool (instance `+0x80`, `0xd0` bytes a particle, `+0x20` and
`+0x30` as world points) beside the ring, and compare each particle's world `B - A` with the
craft's travel since its spawn.

**What the player sees as the long red trail is not the spark: it is the engine-trail ribbon**
(2026-12-03, `engine-trail-check`; confidence 90 for the draw, 60 for the zigzag's cause). The original's frame at
501 km/h (`wallfilm6` frame 6) shows a white-hot core with a red fan leaving the nozzle, and separately two or three
short yellow streaks (the spark draws) near the lens.

- **The draw.** `scripts/rsx-draw-prims.py` on the film's ring (`wallfilm6`, stems `c002`, `c004`, `c005`, `c006`,
  `c008`, `c012`, `c014`) finds in every ring exactly one indexed draw (`0x1824`, primitive 5, TRIANGLES) of **954
  indices** with three vertex attributes at **stride `0x24`**: float3 at `+0` (`position`), float3 at `+0xc`
  (`normal`), float2 at `+0x18` (`Uv1`) and u8x4 at `+0x20` (`VertexColour1`). That is the trail manager's own output
  layout (`engine-trail.md`, "The extruded geometry": 324 vertices, 954 indices, stride `0x24`, those four offsets).
  State: blend `SRC_ALPHA, ONE` (additive), depth test on and mask off, cull off, colour mask without alpha, first
  sampler texture `049f0000`, issued after the scene and before the particle draws (`0ba75780`/`0ba76780`, the orange
  and white spark sprites). No other draw in the ring has that layout or count. Not read: the ribbon's vertex
  buffer (RSX local `0x04a10d80` in ring `c006`; the film dumps only the particle spans), so the ring's world
  positions, the fin width and the ring length of that frame are not in hand, and the picture-to-draw tie is the
  layout fingerprint plus the picture, not a projected overlay.
- **No post pass makes it.** `FunkLayerZoom` draws one 96-vertex ring of 24 quads after the bloom blurs
  (`funklayer-zoom.md`); frame `c006` is complete (bloom chain, then the HUD) and holds no such draw (the bloom chain's 96-index draws have
  stride `0x10` and two attributes); the other six rings were not checked for completeness (`c005` and `c012` span a
  frame boundary). Confidence 80 for `c006` (the damage pulse `P` itself was not read at these pauses). **HD has no motion
  blur** (`engine-trail.md`, "Motion blur smeared the engine glow"; `renderer.md`, "Which of the other `FunkLayer*`
  programs run?"), so the earlier line "fanned by the motion blur" was wrong: the fan is the ribbon's three fins at 0,
  60 and 120 degrees, each `1.0` wide, seen from a chase camera a few units away (frame `c002`, 589 km/h: a straight
  white core with a translucent red fan, no zigzag; frame `c012`, 567 km/h: the same).
- **The zigzag is the path, partly the harness's.** `rpcs3-hd-contact-film.py --mode wall` moves the body `--drift`
  `1.5` units a game frame along its right row until the contact words report a wall, then lets the game run. The
  ribbon samples one position a frame (54 of them), so the bend at about a third of its length (frame `c006`, six
  frames after the first contact) is the drift-then-deflect path of the harness's craft. Frame `c002`, two frames
  after contact, is straight. A free scrape's ribbon is not measured: **a film with no drift** (the craft flown into
  the wall by the pad) is the control.
- **Length.** Both sides push one sample a tick into a 54-sample ring (`exhaust::hd::Tube::push`; the original's ring
  is 54 samples, one a frame), so at the same speed the ribbons span the same distance
  (about `54 * 2.7 = 146` units at 163 u/s). Ours at a free run (`--team feisar_c1 --hold cross`, tick 480, 491
  km/h) draws a long cyan rival ribbon across the frame, so the ring does reach full length in ours at speed.

**Ours against it** (HD's comparison profile, `compare_env.ours_flags`: 1920 x 1080, no motion blur, no reconstruction;
`--team feisar_c1`, Talon's Junction, seed 1, `--hold cross --force-wall-slide 470:0`, ticks 474 and 478; the
first renders at 1440 x 816 with default settings looked the same). The craft runs at 489 km/h at tick 474 and the slide
scrubs it to 430 by 478. The player's red ribbon draws, but as a **wide pale orange wash with blue-purple noise and no
white-hot core**; the original's is a thin white core inside a saturated red fan. Boxes (warm = `R - (G+B)/2 > 60`,
core = every channel above 215, shares of the box): original `c006`, box `(1150, 440, 770 x 640)`: warm 11.7 %, core
13.3 %, bright-warm hue 18, saturation 0.59; ours tick 474, box `(1330, 580, 590 x 500)`: warm 3.8 %, core 1.2 %, hue 15,
saturation 0.48. **These are not a pair**: the camera, craft angle and ribbon age differ (ours is a glancing slide
filmed from the side four ticks after the throw, the original a chase view down a ribbon six frames after contact),
and `--force-wall-slide` throws the craft sideways and the slide scrubs speed.

**The same-camera pair** (2026-12-03): `pairfilm1` frame 7's pushbuffer camera and every craft's pose, put through
`--field-from` (rewound `--lag 4` ticks along each craft's velocity), `--camera-pose` (moved back 3 ticks),
`--field-warmup`, `--pose`, `--pose-hold`, **`--ticks 0`**, HD's comparison profile, against the original's picture of
frame 8 (the picture lags the ring). With that lag the scene and the hull land on the original's. The original is a
pair contact at 488 km/h on a straight (no drift, no wall), so the nozzle's ribbon is the only exhaust in the box.
Box `(250, 880, 450 x 200)` under the nozzle: original warm 4.8 %, core 4.5 %, bright-warm hue 16, saturation 0.42;
ours warm 2.9 %, core 5.2 %, hue 14, saturation 0.40, and the pictures agree on the look: a white-hot core, orange
to pink body, violet edge. **So ours' ribbon matches the original's at 488 km/h on a chase-like view and is not
missing or pale there; no wiring is owed.** Two traps for the next pair: `--ticks` above 0 runs the posed craft's own
sim after the warm-up, whose speed is 0, so the speed ramp fades the ribbon (ticks 1: warm 1.4 %, core 0.7 %; ticks
300 with `--pose-hold-ticks`: warm 0.6 %, core 0.7 %), and a countdown tick count (200 < go tick 272) draws a frozen field.

What stays open is the **scrape frame itself**: ours' `--force-wall-slide` renders (a glancing side view four ticks
after the throw) show a wide pale wash with blue-purple noise where the original's `c006` (six frames after contact,
a chase view down the ribbon) shows a white core inside a red fan. Those are different views of a sideways, kinked
ribbon (boxes: original `c006` `(1150, 440, 770 x 640)`: warm 11.7 %, core 13.3 %, hue 18, saturation 0.59; ours tick
474 `(1330, 580, 590 x 500)`: warm 3.8 %, core 1.2 %, hue 15, saturation 0.48), not a pair; the pair above says the
ribbon itself is right at speed, so a difference in the scrape would come from the path (the slide's throw) or the
camera, and needs the original's own scrape film with the ribbon buffer dumped to place it.

**The post chain does not desaturate the spark** (confidence 80). `--bloom off`
(`docs/rendering/bloom-setting.md`; measured with the debug variable it replaced) draws HD's
chain with `Glow::Suppressed` (the exposure still runs). Ours at the previous lane's scrape (`--force-wall-slide 60:0`), bright pixels
(V >= 0.75) in the box `(730, 430, 120, 80)` of the 1440 x 816 frame:

| Tick | Glow drawn: n, hue, saturation | Glow off: n, hue, saturation |
| --- | --- | --- |
| 68 | 919, 38.3, 0.097 | 764, 43.0, 0.135 |
| 70 | 512, 48.4, 0.087 | 487, 49.8, 0.088 |
| 72 | 123, 54.6, 0.095 | 121, 54.5, 0.092 |

So the gap to `0.49` is the picture, not the glow: ours' box holds the far, pale bars of a
109 km/h scrape, the original's a near-lens streak at 501 km/h. A speed-matched pair stays open.

**2048 and Omega, the ribbon identification:** not checkable here: the 954-index fingerprint is HD's SPU output layout; Omega ships `HD_EngineTrail_BlueRed` materials (`engine-trail.md`, "The vertex colour ramp is per skin") but no Omega ring was filmed, and the Vita and PS4 builds have no film tool for it.

**2048 and Omega:** the same emitters ship with the same draw classes
(`hd_2048_and_omega_ship_the_collision_spark_with_the_same_draw_classes`); this reading is of HD's
particle code only. **Not checkable here** for the stretch: there is no stretch law to port, and
Omega's particle update twin was not read for the `+0x30` rule.

## The no-damage spark against the original

2026-12-03, `hd-hit-fx`. RPCS3 0.0.44-20683, cold Racebox walk (Talon's Junction, the Fury Feisar,
weapons on). `WO_SHIP_COLL_SPARK_NODAMAGE` is thrown by a frictionless record (floor, mag floor, reset
plane), so the film slams the player's body down:
`rpcs3-hd-contact-film.py --mode floor --drift 0 --slam 150 --hold 1 --run-up 3 --frames 12`. The slam
passes the road and meets the reset plane (the body's ring reads three records of class 2), which
throws the spark; the craft is re-placed and the spark rides it for a few frames before the reset fade
blacks the picture. The command ring of those frames binds three textures, all streak sprites:

| Texture (RSX, 64 x 64 DXT5) | Emitter | Quads | Quad colour | Shape |
| --- | --- | --- | --- | --- |
| `0ba7ed00` (grey halo) | root `WO_SHIP_COLL_SPARK_NODAMAGE`, class 6, aspect 1.0, 3 a tick, life 6 +- 3 | 3 to 25 | `(254, 202, 46)` fading to `(254, 178, 40)` | one quad a particle, long 1.21 to 1.54, short 0.80 to 1.08 view units |
| `0ba7fd00` (white core) | `bits`, class 7, 32 a tick for 4 ticks | 96, 288, 768 | white | **three quads a particle**, the head cap `v` 1 to 0.5, the body `v` 0.5, the tail cap `v` 0.5 to 0; the cap 0.40 wide and 0.20 long |
| `0ba80d00` | the root's sprite template | 1 | white then `(254, 170, 35)` | camera-facing; **not wired** (templates are muted for this effect) |

The tolerance was written before the capture: hue within 20 degrees, saturation within 0.15, quad long
side and long to short ratio within 0.5x to 2x, count per tick within 0.5x to 2x, never white where
the original is saturated. Ours, quads read off `System::vertices` with both lists on, against the above:
root `(255, 178, 41)` (hue 38 against 39 to 45), long 1.63, 1.58 and 2.11 at 2, 4 and 8 ticks (1.07 to
1.37x), long to short 1.4, 1.8 and 2.4 (1.1 to 1.4x), 3 quads a tick; `bits` white, width 0.30 to 0.40
against 0.40, one quad a particle (this renderer folds the three spans into one,
`oag_fx::psys::streak`). All within. A wider screen box was not scored: the original frame is the
reset-plane fall and ours is a Chenghou Project landing (the one place ours meets a floor, seat 0, tick
3748), so the pictures judge shape and colour only: before, soft white-yellow blobs; after, thin
yellow-orange streaks.

So `COLLISION_SPARK_NODAMAGE` joins HD's `far_bars`, `capped_bars` and `sprites`
(`the_no_damage_spark_streaks_load_as_sprite_bars_where_the_title_lists_them`).

**2048 and Omega: checked, applies, not wired.** 2048's `Particles2048` and both Omega directories
author `WO_SHIP_COLL_SPARK_NODAMAGE` with the same class 6 and class 7 emitters; their lists do not name
it and no frame of theirs has been paired.

**Open:** the root's template quad (`0ba80d00`), the Zone variant `WO_SHIP_SPARK_NODAMAGE_ZONE`, and
how often HD's box meets a floor at all (ours: seven sparks in 6000 ticks on Chenghou Project).


## The Cannon's craft hit against the original

2026-12-03, `hd-cannon-hit`. RPCS3 0.0.44-20683, Talon's Junction, the weapons-on grid save state.

### Why earlier films landed nothing

**The Cannon is pickup state 3, not 8.** `Ship_UpdateCannonTrigger` (`0x000e9cd0`,
[detonator-cannon.md](detonator-cannon.md), "Fire") returns unless the pickup slot's `+0x204 == 3`,
its round count `+0x164` is above 0 and its ready byte `+0x175` is set. `CannonManager_ArmSlot`
(`0x0010f2e8`, called by the pickup roll among others) writes exactly those, with `+0x208 = 3`. A write
of the state pair alone leaves no rounds, which is why state 3 "never fired" before, and state 8 never
reaches this trigger. Confidence **90** (static read, and the films below count the rounds down).

### What was written and what was pressed

`scripts/rpcs3-hd-particle-ring.py --arm-cannon` writes the fields `ArmSlot` writes to the player's slot
(`*(ship + 0x5edc)`): `+0x174 = 0`, `+0x175 = 1`, `+0x16c = +0x170 = 0`, `+0x180..+0x193 = -1`,
`+0x164 = 30` (rounds read live from the table `ArmSlot` reads, `0x009389a4`; damage per bullet 1.0),
`+0x204 = +0x208 = 3`. **The fire is a real press of TRIANGLE on the virtual pad**, held 90 game frames;
no fire bit is written. The player is also held 20 units behind the nearest rival ahead, re-placed before
every game frame (so its pose and camera are the script's), with CROSS held. `--side 7` offsets that hold
along the player's right axis for the miss control. No shield or AI floor was written.

### The films

| Film | Press | Rounds | Rival shield | Rival slot `+0x138` / `+0x13c` |
| --- | --- | --- | --- | --- |
| `hit1` | TRIANGLE, 20 back | 30 to 16 in 0.73 s | 140 to 127 | 3 / 7 (the player) |
| `hit2` | the same, fresh restore | 30 to 15 in 0.75 s | 140 to 126 | 3 / 7 |
| `miss1` | TRIANGLE, 20 back, 7 to the side | 30 to 16 | 140 throughout | 0 / none |
| `ctl-l2` | L2 | 30 throughout | 140 throughout | 0 / none |

`+0x138 = 3` and `+0x13c` are `Cannon_ApplyCraftHit`'s own writes (above), so the shield drop is the
Cannon's and not a contact. Raw frames, rings and textures:
`data/reference/hd-capture/cannon-hit/`.

### What the ring holds

The effect's file names two sprites: `yellow_glow` (root) and `spark_mblurred` (both
`spherical_spark_emission` and `conical_spark_emission`). The three emitters are all class 6. Texture
names are by exact bytes of the disc's `.gtf` (`scripts/hd-particle-geometry.py --gtf DIR FILM`); median
view-space sides, quads per sampled frame over the whole film:

| Texture | Film | Long | Short | Long / short | Quads / frame | Median depth |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `yellow_glow` | `hit1` | 6.24 | 1.50 | 4.21 | 11.5 | 28.2 |
| `yellow_glow` | `hit2` | 6.52 | 1.42 | 4.41 | 12.3 | 29.2 |
| `spark_mblurred` | `hit1` | 0.431 | 0.311 | 1.46 | 139 | 29.6 |
| `spark_mblurred` | `hit2` | 0.418 | 0.311 | 1.46 | 168 | 30.3 |
| `spark_mblurred` | `miss1` | 2.51 | 0.80 | 3.14 | 55 | 113.5 |

Both sprites are absent from `ctl-l2`; `yellow_glow` is absent from `miss1` too, whose `spark_mblurred`
quads are about 100 units out, on the track and its walls. So the quads at the struck craft's depth are
this effect's. The rows' quad colour is `(254, 254, 254)`; the sprite carries the hue. Both hit films
also hold one or two square `muzzle_flare_psprite_64x64_add` billboards a frame at the same depth. **Not
this effect's file**; HD's damage-smoke files name that sprite and the rival's shield was falling, but
the billboards are not attributed.

### Ours

The tolerance was written before the capture: hue within 20 degrees, saturation within 0.15, quad long
side and long to short ratio within 0.5x to 2x, count within 0.5x to 2x. Ours, with `WEAPON_SPARK` in
`far_bars` and `sprites`, four seeds, read off `System::vertices`
(`streak_quads`, `OAG_STREAK_EFFECTS=WO_SHIP_SPARK_DAMAGE_WEAPON`), pooled over a stream of one burst
every 3 ticks (the films' hit rate, about 14 hits in 0.7 s): for each sampled tick `t = 3, 5, .. 45`,
the single-burst quads at age `t - b` for every burst `b = 1, 4, 7, ..` up to `t`, over the four seeds
(counts divided by four):

| Emitters | Long | Short | Long / short | Quads / frame |
| --- | ---: | ---: | ---: | ---: |
| root before (procedural strip) | 2.11 (0.32x to 0.34x, **outside**) | 1.17 | 1.76 (0.40x to 0.42x, **outside**) | 14.9 |
| root (`yellow_glow`) | 4.26 (0.65x to 0.68x) | 1.19 (0.79x to 0.84x) | 3.41 (0.77x to 0.81x) | 14.9 (1.2x to 1.3x) |
| the two bursts (`spark_mblurred`) | 0.51 (1.18x to 1.22x) | 0.305 (0.98x) | 1.70 (1.16x) | 142 (0.85x to 1.02x) |

"Before" is the same pooling with the effect left out of the lists: the root's far-bar cap (`aspect`
3) is what lengthens it, and the two bursts have the same sides and counts before and after, so for
them the listing changes the fill alone. A burst every 2 or 4 ticks moves the sides by under 4 % and the counts in proportion (root 21 to 11,
bursts 205 to 106), which stays inside 2x. The plain single-burst sweep (ticks 2 to 20, step 2) reads
root 4.32 / 1.24 / 3.45, `spherical` 0.54 / 0.40 / 1.36, `conical` 0.56 / 0.32 / 1.84. Vertex colour
`(255, 255, 255)` and the same two `.gtf` files. **All within**, so
`WO_SHIP_SPARK_DAMAGE_WEAPON` joins HD's `far_bars` and `sprites`
(`the_cannon_craft_hit_spark_streaks_load_as_sprite_bars_where_the_title_lists_them`; the streak census
goes from 43 white HD effects to 42). Headless HD frames of ours before and after
(`--race --mode single_race --give cannon --hold cross --press square`, ticks 42, 60 and 90) show the
white strip at the struck craft become a yellow-gold flare and flecks. **Judged by eye, not posed**
against the original's frames: ours' camera, craft and hit timing differ, and the original's flare
reads larger and brighter.

**2048 and Omega.** See [particle-triggers.md](particle-triggers.md) ("The Cannon's craft-hit spark"):
the lineage check there is of the file and the trigger; neither title's list names the effect and no
frame of theirs has been paired.

**Open.** Not accounted for in the original's frames: the faint `engine_flare_rich` quad
(`data/tex/engineflare/`, about 17 x 4.3, alpha 13, one a frame) at the struck craft's depth in both
hit films and in neither control, an engine flare's sprite and not this file's. The file's root
template (`shazam`) is not wired (HD's `templates` list does not name this effect), and no square
`yellow_glow` quad was found in either hit film (0 of 219 and 0 of 234), so whether the original
draws it is unread.
