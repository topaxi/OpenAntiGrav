# Pickups

What a `Weapon Pad` hands out, what a craft does with it, and - separately -
the free Turbo a solo event is given once a lap.

Implemented in [`oag_weapons::pickup`](../../crates/weapons/src/pickup.rs)
(the draw and the inventory),
[`oag_weapons::projectile`](../../crates/weapons/src/projectile.rs) (rockets in
the air and what they hit), `oag_raceplay` (the trigger, the grant and
spending it), `oag_physics::engine` (what a fired Turbo does) and
`oag_physics::damage` (what a fired Shield refuses and what a blast costs). The pad
geometry is [pads.md](../formats/pads.md); the table is
[weapon-stats.md](../formats/weapon-stats.md); the runtime side of the pad is
[the Ghidra page](../ghidra/functions/psp-pulse-usa/pads.md).

## Read this first: what is recovered and what is ours

This subsystem is unusually mixed, so the split comes before anything else.

| Piece | Status | Confidence |
| --- | --- | --- |
| The pad trigger: swept test, distance cache, stamping `<WeaponPad refresh_time>` | **recovered** | 90 |
| `<Pickupodds>`: weights per class, per `ai`/`human`/`front`/`back` | **recovered** | 92 |
| `<WeaponPad refresh_time elimination_refresh_time>` | **recovered** | 90 |
| `SQUARE` fires, `CIRCLE` absorbs | **recovered** | 90 |
| `T += Engine.turbo`, uncapped, and where it lands in `Ship_UpdateEngine` | **recovered** | 84 |
| That flag bit `0x200` is the Turbo pickup's half of that gate | **traced 2026-10-20**: `Ship_UpdateStartBoost` copies the pickup's running bit, watched live ([craft-flags.md](../ghidra/functions/psp-pulse-usa/craft-flags.md)) | 95 |
| `Ship_SetShield`'s clamp, which absorb pays through | **recovered** | 84 |
| Weapons off hides the pads and empties the trigger list | **recovered** | 88 |
| The free Turbo once a lap in a time trial and a speed lap | **recovered**, from two shipped records; 2048's own events give none ([free-lap-turbo.md](../ghidra/functions/vita-2048-eu-v104/free-lap-turbo.md)) | 85 |
| **That a crossing grants anything at all** | **recovered 2026-08-17** - `WeaponPickup_Grant` (`0x08861d20`), called on the pad-crossing flag | 85 |
| **The weighted draw**: `rand() % total` then a cumulative walk over `<Pickupodds>` | **recovered 2026-08-17** | 92 |
| **The inventory's shape** - one slot holding a weapon id, `-1` for empty (`craft+0x1bc`) | **recovered 2026-08-17** | 88 |
| **Granting only into an empty slot** | **recovered 2026-10-26, static**: `Ship_TestWeaponPads` (`0x0883efb4`) asks the pad only with an empty slot. Ours also stamps a full craft's pad, which the original does not (open) | 80 |
| **A craft whose Autopilot runs is granted nothing**, though the pad is still stamped | **recovered 2026-10-26, static**: the grant request sits behind `craft+0x1b8 & 0x800` clear (`0x0883f0c0`); wired as `Weapons::autopilot_pad_grants`, [autopilot.md](../ghidra/functions/psp-pulse-usa/autopilot.md#absorb-cancels-it-fire-does-not-and-no-corner-holds-it-2026-10-26-autopilot-re) | 80 |
| **The free Turbo arrives on every forward line crossing: the first one, which starts lap 1, and each completed lap** (`TimeTrial_UpdateRacing`, `0x0882ddd8`, sets `held = 4` when `craft+0x911` is set; not at the release, which the 2026-09-07 row had) | **recovered 2026-10-04**, read, [gantry-clock.md](../ghidra/functions/psp-pulse-usa/gantry-clock.md#the-free-turbo-granted-on-the-line-crossing-not-on-the-release) | 85 |
| `<Rocket>`: `damage`, `blastforce`, `blastradius`, `launchSpeed`, a speed per class | **recovered** | 92 |
| `Ship_Damage`'s `source == 2` being a weapon hit | **recovered** | 75 |
| `entity+0x1b8` is the fire-request word, one bit per weapon | **recovered** | 80 |
| **A Rocket fires three at once, at `-spread`, `0`, `+spread`** | **recovered** | 88 |
| `spread` is that fan's half-angle, in radians | **recovered** | 82 |
| **That a fired Shield refuses damage, and refuses it outright** | **ours** | - |
| **That a rocket flies straight at a constant speed** | **ours** | - |
| **A sphere for a hull** | **ours** (the original sweeps a 6-unit cylinder along the step, `Rocket_SweepCraftHit`) | [rocket-visuals.md](../ghidra/functions/psp-pulse-usa/rocket-visuals.md) |
| **A rocket's damage lands on the craft it struck alone; the radius is force only, linear falloff, the firer excluded; a wall hit spends nothing** | **recovered, built** (2026-09-16) | 90 |
| **The launch offset, the flight speed being class + `launchSpeed`** | **ours** | - |
| **A rocket that hits nothing is reaped at 5.0 s, silently** | **recovered, built** (2026-09-16) | 90 |
| `<Missile>`: `damage`, `blastforce`, `blastradius`, `launchSpeed`, a speed per class, **and its two lock distances** | **recovered** | 90 |
| **A Missile press puts exactly one in the air**, where a Rocket puts three | **recovered** | 90 |
| The lock: longitudinal window, `0.9` cone, along-track screen, nearest-by-distance | **recovered** | 88 |
| The guidance: a chord-clamped move-towards at `dt * 4.0`, applied a tick late | **recovered** | 95 |
| A missile's speed ramps from its launcher's own speed to the class speed over one second | **recovered** | 90 |
| A missile glances off walls up to five times where a rocket detonates on the first | **recovered** | 92 |
| `<Mine>`: `damage`, `blastforce`, `blastradius`, `absorb`, **`timetodie` and `trigger_radius`** | **recovered** | 92 |
| **A Mine press lays a cluster, one every `0.1 s`**, and the craft holds the pickup until the last is out | **recovered** | 90 |
| The cluster leaves from `craft+0xa0`, the **rear** anchor - the Bomb's too, and nothing else's | **recovered** | 90 |
| A mine's countdown is the authored `timetodie`, taken straight into the entity by `Mine_Init` | **recovered** | 92 |
| **How many mines a press lays: five**, armed at grant time by `WeaponPickup_ArmMine` and measured live on three clusters | **recovered** (2026-09-15) | 92 |
| **That a mine does not move once laid**, and that `trigger_radius` is what sets it off | **ours** | - |
| **That a mine cannot be tripped by the craft that laid it**, at any range | **ours** | - |
| `<Bomb>`: the Mine's six, every one of them larger on both shipped tables | **recovered** | 92 |
| **A Bomb press lays exactly one**, where a Mine press lays a cluster | **recovered** | 88 |
| **That a bomb is static**, like a mine - its spawn direction is recovered and any speed is not | **ours** | - |
| **A bomb's fuse is its own `timetodie`** - `Bomb_AdvanceFuse` counts age up against `<Bomb>+0xe4`, which `WeaponStats_ParseBomb` fills from `timetodie` | **recovered** (2026-09-15) | 85 |
| **A bomb's layer is exempt from tripping it for `0.5 s` only**, then it is a target like anyone; the blast is `damage` and `slowdown_time` on the tripper plus a linear-falloff impulse on everyone inside `blastradius`; a Quake wave detonates it; the detonation is `explosion_hemisphere.vex` + `WO_BOMB_SMOKERING` + `Bomb_Shockwave.vex` with `BOMBEXPL` | **recovered, built 2026-09-23** | 85 |
| **The blast's impulse falls off linearly** over `blastradius`; the damage does not | **recovered** | 82 |
| `<Plasma>`: the Rocket's block less `spread`, at measured offsets `+0x9c`..`+0xc4` | **recovered** | 92 |
| **A Plasma press puts exactly one in the air**, where a Rocket puts three | **recovered** | 88 |
| **A plasma bolt flies the Rocket's own floor-following path** - `Plasma_Update` is `Rocket_Update` | **recovered** | 85 |
| The bolt rides `WO_PLASMA_HEAD` and fires the `PLASMA` cue, both read out of `.rodata` | **recovered** | 90 |
| **This engine now plays all three of the Plasma's own cues**: `PLASMA` at the press (the firing craft's own emitter), `~PLASMATVL` from release to whatever ends the bolt (a new, per-bolt emitter this port tracks by projectile slot rather than by craft), and `PLASMAHITWALL` at every ending it produces - a wall, a craft, or the 10 s timeout, the last two chosen rather than measured since the original's own reading only confirms the first two | **recovered, built** (2026-09-16) | 88 |
| **A plasma bolt winds up for 1.0 s on the nose before it flies** - `Plasma_Init`'s `+0x4c`/`+0x50`, spent by `Plasmas_Update` | **recovered** | 90 |
| **A bolt is reaped at 10.0 s** by the pool walker, a hardcoded ceiling and not an authored `timetodie` | **recovered** | 90 |
| The bolt's detonation is `WO_PLASMA_FLASH`, off `Plasma_SpawnDetonation` in the pool teardown | **recovered** | 88 |
| **What `<Plasma charge_time>` does** - authored on three tables, and a calibrated sweep of both PSP executables says **nothing reads it** | **recovered (negative)** | 90 |
| **A Plasma bolt spends no blast on a wall hit or the `10.0 s` timeout** - both reach the identical teardown, and neither it, `FUN_0886b898` (read in full) nor `Weapon_PostBlastImpulse` (Mine-only, one caller in the binary) ever touches `damage`/`blastradius`/`blastforce` or a craft's pending impulse; ported, `blast: false` | **recovered (negative)** | 85 |
| **A direct craft hit is a third ending, and it does spend a blast**: `Plasma_HitCraft` credits full `damage`/`slowdown_time` to the struck craft unconditionally, and `Plasma_ApplyBlastForce` then pushes every craft in `blastradius`, the struck one included, but the bolt's own firer with a falling-off impulse alone, no damage; ported, `blast: true` routed to a new direct-hit rule | **recovered** | 88 |
| **The detonation's own three models - a halo and two hemispheres - retire at a hardcoded 1.5 s, single-stage, no HD-style collapse** - `PlasmaBlast_Update`'s own age check | **recovered** | 88 |
| Each model gets a per-tick anim-time scrub (`Node_SetAnimTimeTree(age * rate, model)`), most likely playing the model's own baked expansion rather than an engine-computed ease; the `+0x90..+0x114` keyframe-ramp mechanism `PlasmaBlast_Construct` builds ships dead in this binary | **recovered** | 75 |
| **This engine now draws the three models** (`crates/raceplay/src/weapon_fx/plasma.rs` places them, `blast_models.rs` holds the desktop meshes), anchored on the bolt's own impact point and oriented by an ordinary "face the camera" billboard standing in for `PlasmaBlast_Update`'s own unresolved camera-vector read | **ours, chosen orientation; no confidence score there** | - |
| **A bolt leaves at the firing craft's own speed plus `launchSpeed` and blends to the class speed over its first second of flight** - `Plasma_SpeedForClass`, the same linear form and the same second `Missile_SpeedNow` independently tests, and read fresh at release rather than at the press that started the charge; ported 2026-09-16, sharing [`missile::speed_kmh`](../../crates/weapons/src/projectile/missile.rs) | **recovered** | 88 |
| `<Shuriken>`: all thirteen, at measured offsets `+0x144`..`+0x174` | **recovered** | 92 |
| **A Shuriken press throws exactly one blade**, at `±0.349066` rad - `20` degrees - on a coin | **recovered** | 88 |
| A blade carries the **throwing craft's own speed** on top of the class speed | **recovered** | 88 |
| A blade **reflects perfectly off walls** with no damping and no bounce budget | **recovered** | 88 |
| **What ends a blade** - its `fuse` or the cage, with `blastdamage`, `slowdown_time` and `blastForce` on every craft in `blastradius` but the thrower ([shuriken.md](../ghidra/functions/psp-pulse-usa/shuriken.md#what-a-blade-costs)); built | **recovered** | 88 |
| **`rhicochetdamage`/`rhicochetForce` are what a craft the blade passes pays**, alone; the blade flies on; built | **recovered** | 88 |
| **Not firing at all when nothing locks** | **ours** | - |

The three "ours" rows in the middle are not a gap anyone can close by looking
harder in the obvious place. `WeaponPads_TestCraft` (`0x0888727c`) stamps the
pad's refresh timer on a hit and **that is the whole of what it does** - no
pickup-grant call site has been found anywhere, and the craft-side flag word
that would hold the result (`*(entity+0x4c) + 0x1b8`) was unread when this was
written. (The physics craft's flag word `craft+0x1c0` is a different structure: every
writer of it is named in
[craft-flags.md](../ghidra/functions/psp-pulse-usa/craft-flags.md), 2026-10-20.) So the machinery *around* the grant is
recovered in detail and the grant itself is this project's reading of what a
weapon pad is for.

**Those three rows used to say "ours", and the reason was that no grant existed
to read.** `WeaponPads_TestCraft` (`0x0888727c`) stamps the pad's refresh timer
and that is the whole of what it does, so three separate passes concluded there
was no grant anywhere in the executable. There is: `Weapons_DispatchFire` calls
`WeaponPickup_Grant` (`0x08861d20`) on the pad-crossing flag at `craft+0x1c4`,
right after a `WEAPONPICKUP` cue, and it does a `rand() % total` cumulative walk
over `<Pickupodds>`. **Measured rather than inferred**, two independent ways: the
sub-parser `WeaponStats_ParsePickupOdds` (`0x0880e93c`) writes its weights to
exactly the offsets the grant walks, and `WeaponStats_Parse`'s tail sums those
same offsets into the total the grant divides by. Full layout on
[missile.md](../ghidra/functions/psp-pulse-usa/missile.md#by-catch-the-pickup-grant-and-it-is-pickupodds).

**Ported 2026-08-17.** `oag_weapons::pickup::draw` now does what the original
does: the `ai` column flat for an opponent, and for the player a **blend** of
`human` with `front`/`back` by race position -

```text
weight = human + back * t + front * (1 - t),   t = (place - 1) / ship_count
```

`t` is `0` for the leader, so the leader gets `front` added and the tail gets
`back`. With the shipped Venom table - Shield `front="2" back="0"`, Turbo
`back="2" front="0"` - **a player in front draws more Shields and a player at the
back more Turbos. The pickup draw rubber-bands, and it rubber-bands the player
rather than the field.** The divisor is the whole field rather than `field - 1`,
which is the original's own arithmetic and means last place never quite reaches
the `back` column.

The **no-repeat rule** is ported with it: the grant compares each draw against
the craft's previous one and re-rolls rather than handing it over, which is what
the second copy of the held weapon id (`pickup+0x1c0` on the pickup object
`*(entity+0x4c)`, not the physics craft's flag word at the same offset) is for. `pickup::Held` grew
a `last` field, and that field is hashed - what a craft was last given decides
what it can be given next, so it is simulation state.

**Three things about the port are ours, and each is labelled where it lives.**
The *sequence* still cannot match the original, for the reason the next paragraph
gives. The retry behind the no-repeat rule is **bounded** where the original's
loop is not: `IMPLEMENTED` holds eleven weapons, so a table weighting only one of
them would spin for ever, and after `pickup::REDRAW_ATTEMPTS` a repeat is
accepted - about one grant in twenty thousand on the shipped odds. And an
*unplaced* craft spends the `human` column alone, because the original always has
a place to blend against.

**The PRNG bounds what can ever be checked.** The original's generator is
libc `rand()`, seeded from the wall clock at every race set-up
([prng.md](../ghidra/functions/psp-pulse-usa/prng.md)), so the *sequence* of
draws cannot match the original even with a byte-exact algorithm. Only the
*distribution* is testable, and only against the authored weights. Every draw
goes through `World::rng` so that a replay of one of our own races is
reproducible - which is the guarantee that survives.

## Which modes hand out what

Three different things happen, and the disc distinguishes them in two
independent files.

| Mode | Weapon pads | Free Turbo |
| --- | --- | --- |
| Time trial | hidden, trigger list empty | **once per lap** |
| Speed lap | hidden, trigger list empty | **once per lap** |
| Zone | hidden, trigger list empty | no |
| Single race | armed | no |

The first column is `Race_ReadSetupOptions` (`0x08896b84`) and
`World_CollectNodeLists` (`0x088879d4`): a weapons-off race does not ignore a
crossing, it clears each pad node's visibility bits and zeroes the trigger
list's own count. `oag_race::Mode::weapons_enabled` is the port, and
`oag_raceplay::Race::start` drops the volumes rather than testing the mode per
tick, which is the same layer the original decides it at.

### A weapons-off race draws no weapon pad (2048's container)

The rule is the mode's (and the RACE page's WEAPONS row), on every title; only
the drawing differs by container. Pulse, Pure and HD name their weapon pads as
`.vex` nodes, so the scene drops the weapon pad model. **2048's and Omega's
`.rcsmodel` name no pad class**: the weapon pads are submeshes of the world
geometry, and until the loader left them out, both titles drew them in Zone,
time trial and speed lap. `oag_mesh::mesh::rcs::psp2::circuit_pads::HidePads`
is the choice (`load::geometry::hidden_pads`): `Weapon` with weapons off,
`All` where a race draws its own pad model (Detonator).

A weapon pad is a submesh on a shape named `weapon_pad`, or on
`weapon_pads.rcsmaterial` unless the shape is named `speedup_pad`. The shape
wins because Omega's `zone_1` to `zone_4` draw their **speed** pads on
`weapon_pads.rcsmaterial`. A census of every `track*.rcsmodel` of Omega and the
2048 base package found no other case (Omega Vineta K's 7 weapon pad submeshes
match its 7 trigger volumes). Ground truth:
`crates/mesh-render/tests/psp2_circuit_pads_ground_truth.rs`,
`crates/raceplay/tests/zone_weapon_pads_ground_truth.rs`.

Neither 2048's nor Omega's executable was read for this: the rule is
**inherited** from Pulse and HD by lineage. That Omega should follow the other
titles here is a report from play; no frame of the original was
matched at a pad. 2048 and Omega share the container, so both are **ported**.

### 2048's pad sets

2048's ten circuits author four sets of weapon pads, by node name:
`wohdtrack_weapon_pad_offensive_N` (yellow), `_defensive_N` (green) and an `elim_` twin of each.
Altima has 15, 8, 27 and 11 of them, 61 in all; Omega re-ships the same counts on all ten
(`pad_class_census_ground_truth.rs`). HD's circuits and 2048's DLC1 circuits name neither word:
red pads of no class.

**Which sets a race arms** is the event's `m_activeWeaponPads`: bit 0 the offensive pads, bit 1
the defensive, bits 2 and 3 their elimination twins; a pad of no class is always armed. A
disabled pad is neither drawn nor triggered (`WeaponPads_ArmSets`, 2048 `0x8121e676`, Omega
`0x01397bf0`, confidence 84 for inert, 70 for hidden:
[weapon-pad-sets.md](../ghidra/functions/vita-2048-eu-v104/weapon-pad-sets.md)).
An HD or Fury campaign race binds no event, so no mask applies and every pad stays armed
([weapon-pad-sets.md](../ghidra/functions/vita-2048-eu-v104/weapon-pad-sets.md), "A downloadable
campaign's race binds no event").

| Race | Mask | Altima armed (off, def, elim off, elim def) |
| --- | --- | --- |
| Before this change, every mode | none | 15, 8, 27, 11 |
| Free race (the lobby's generated event, kind 0) | `3` | 15, 8, 0, 0 |
| Free Eliminator (the lobby's generated event, always) | `12` | 0, 0, 27, 11 |
| A race event authoring `1` (8 events) | `1` | offensive alone |
| An Elimination event authoring `12` (24 of 26) | `12` | elimination sets alone |

2048 has no single-player quick race. A race no event authors comes from the ad hoc and online
lobby's generated event (`0x812ba404`). That event writes `12` for every elimination and `3` for
a plain race, also drawing one-class and one-weapon race variants by its seed, which ours does
not (confidence 80, the evidence page). The constructors' own `3` never survives to a race.

**Speed pads go with them in some races.** An event whose `m_options` has bit 0 has no speed pads
at all, drawn or triggered: 15 of the 26 Elimination events, and the lobby's generated Eliminator
(so a free one on a native 2048 circuit; HD and Fury circuits and campaigns, and Omega's free
Eliminator, keep them). Every other race keeps all of them, including the other 11 Elimination events,
where an `elim_` weapon pad can stand on a speed pad
([weapon-pad-sets.md](../ghidra/functions/vita-2048-eu-v104/weapon-pad-sets.md#the-speed-pads-m_options-bit-0),
confidence 84; Omega the same).

**What a pad hands out** is its class: a yellow pad's draw keeps the offensive weapons (Rocket,
Missile, Quake, Cannon, Plasma) and a green pad's the defensive ones (Turbo, Shield, Autopilot,
Bomb, Mine, Leach Beam); the other class's weights leave the roll, as they leave the total in
both of the original's draws (confidence 75). It combines with the event's weapon set by
intersection: a yellow pad on an event whose set holds no offensive weapon hands out nothing.
The AI picks up from the same pads under the same rule.

**Ours.** `oag_vex::pads::PadSet` classifies each trigger volume off its node name;
`Title::weapon_pad_sets` (2048, Omega) carries the default mask and the two class lists;
`Options::active_weapon_pads` is the event's mask, set by `load_event`; the load leaves a
disabled pad out of the trigger list and `HidePads::Unarmed` out of the drawn circuit;
`SimRace::test_weapon_pads` excludes the other class's weights. Detonator keeps every pad (its
pads charge the EMP and the original replaces them). Tests: `tests::pad_classes` (the draw per
class), `pad_class_census_ground_truth.rs` (armed sets per mode and event, 2048 and Omega),
`psp2_circuit_pads_ground_truth.rs` (the drawn half), `the_weapon_pad_masks_per_event_kind_are_pinned`.

**The craft's `<WeaponSet>`** gates the same pads. A classed pad does not answer a craft that
holds no weapon of its class (the Leach Beam does not count for a green pad), and is left
unstamped; every draw leaves out what the craft clears; an opponent does not steer for a pad
that would not answer it. Only 2048's and Omega's own twenty craft author one
([the census](../ghidra/functions/vita-2048-eu-v104/weapon-pad-sets.md#the-census)). The Qirex
prototype clears everything and is armed by a
[gift Cannon](../ghidra/functions/vita-2048-eu-v104/gift-cannon.md) on a timer instead. A person's
craft that is refused hears `NGP_DenyWeapon` and, on 2048, sees a crossed-out disc where the icon
appears ([the refusal](../ghidra/functions/vita-2048-eu-v104/weapon-pad-sets.md#the-refusal)).

### The free Turbo, and how the second record was found

`MSC_EVENT_TT` and `MSC_EVENT_SL` both read *"You will be given a free turbo
pickup once per lap"*. That is a shipped string and it was known; what was
missing was any second source, and a mode whose pads are hidden getting a
pickup from nowhere is exactly the kind of claim a manual makes loosely.

**The HUD layouts settle it.** Each of the four authors a different pickup set:

| Layout | Pickup widgets |
| --- | --- |
| `Arcade_HUD.xml` | the backdrop and all thirteen icons |
| `Elimination_HUD.xml` | the same |
| `TimeTrial_HUD.xml` | the backdrop and **`TurboIcon` alone** |
| `Zone_HUD.xml` | none |

A layout carrying exactly one weapon icon, for a mode with no armed pads, is
otherwise inexplicable - and it is the same weapon the event text names. A
string table and a HUD layout agreeing is two independent records of one rule,
the same shape of evidence that settled weapons-off energy recovery in
`oag_gameplay::damage_rules`. Confidence **85**.

This was not found by looking for it. `every_weapon_has_an_icon_widget_named_after_it`
was written asserting that the weapons-off layouts author *no* pickup widgets,
and failed. **The assumption it was written to confirm came from a grep whose
key was wrong** - these files are [shortened XML](../formats/fexml.md) with a
per-file dictionary, so `name` is `b=` in `Arcade_HUD.xml` and `c=` in
`TimeTrial_HUD.xml`, and grepping the first file's key against the second
returns nothing with exit code 0. Expand before grepping, or use the parser.

**Lap 1 gets one too - reported 2026-08-19 as silently missing, since
`grant_free_turbo` originally hung only off `oag_race::Outcome::lap_completed`
and lap 1 never crosses that edge on its way in.** The fix landed at the time
called `Race::start` directly, at tick 0, on the reasoning that lap 1 is a lap
too and should get its turbo "at its own start instead of its own end". **That
reasoning was wrong, caught 2026-09-07 by a side-by-side
against the original**: a green `TurboIcon` hexagon sat over the start gantry
in every Time Trial screenshot with no counterpart in the original, and it was
confirmed directly on `pulse-psp-eu` (our own render target) that
the free Turbo appears only *after* the countdown releases the craft - the
original never holds anything in the pickup slot through the countdown at
all. Confidence 85 (a single, direct play-test on the render-target disc, not
yet corroborated by a second binary or a decoded record). Fixed by moving the
grant from `Race::start` to `Race::tick`, firing once at the tick
`oag_race::state::RaceState::thrust_gated` first reads `false` (`self.world.tick
== oag_race::state::COUNTDOWN_TICKS`) - the same instant the HUD's countdown
board itself releases. Both calls (this one and `lap_completed`'s) share
every other gate: mode, an empty slot, a loaded weapon table. **What is still
not recovered is the moment within a lap for laps 2..N**: "once per lap"
constrains the count, not whether the original grants it crossing the finish
line or at the start line a tick later (the same edge, either description) -
nothing read pins which.

**Superseded 2026-10-04 (`pulse-start-leftovers`): the grant is on the line
crossing, read from `BOOT.BIN`.** The Time Trial racing-state handler
(`TimeTrial_UpdateRacing`, `0x0882ddd8`) and two siblings set the player's
held weapon to the Turbo on every tick the crossed-this-tick byte
(`craft+0x911`) is set, which `Craft_UpdateLapProgress` sets on the first
forward crossing and on each completed lap. Both observations stand under it:
nothing is held through the countdown (the craft sits behind the line), and a
craft driven off the line gets its Turbo moments after the release, which is
what the 2026-09-07 play-test saw. What the release-edge reading got wrong
shows on a stationary craft: the 2026-09-30 capture holds no pickup in 21 s,
and ours drew the `TurboIcon` hexagon over the gantry's banner from the
release on. Now `oag_race::Outcome::first_crossing` and `lap_completed` both
call `grant_free_turbo`. See
[gantry-clock.md](../ghidra/functions/psp-pulse-usa/gantry-clock.md#the-free-turbo-granted-on-the-line-crossing-not-on-the-release).

## The icon is found by name, not by an id

[hud.md](../ui/hud.md) recorded the pickup widgets as "14 `*Icon` widgets" whose
"icon ids are numeric", with no id-to-weapon mapping known - which made drawing
the right icon look like it needed something unrecovered.

It does not. `Arcade_HUD.xml` authors **thirteen**, and names each after its
weapon's own `type` string: `TurboIcon`, `ShieldIcon`, `RocketIcon`,
`LeachBeamIcon` and `RepulserIcon` misspellings included. That is exactly
`oag_tables::weapons::Weapon::ALL`, so the lookup is
`format!("{}Icon", weapon.as_type())` and nothing else -
`oag_hud::pickup_icon_name`. Pinned against the shipped file for all
thirteen by `every_weapon_has_an_icon_widget_named_after_it`.

The numeric ids are still real - `0x0883b3b8` forces one, and it is `6` - they
are simply not needed to draw the right icon.

### Drawing both widgets as authored gives an opaque white hexagon

Found by looking at it, after the first version of this shipped. **It is not a
bug in the reader; it is what the shipped data says**, and both halves are
measured:

- `PickupBackground` samples a **filled hexagon whose alpha is 255** on 2,424 of
  its 2,492 opaque pixels; `TurboIcon` samples a glyph in the same white with
  antialiased edges. Both are pure white masks, so all the colour is meant to
  come from the tint.
- Both are authored `Color="FEConst->HudColour1"`, and that constant is
  `0xFFFFFFFF` - **opaque white**.

So an opaque white hexagon is drawn and an opaque white glyph is drawn on top of
it, and the second is invisible against the first. The original does not look
like that, so **it sets the backdrop's colour at runtime**; that is recovered below.
`0x0883b3b8` is where the runtime forces the icon id.

**Recovered law (2026-10-30, confidence 92).** `Hud_UpdatePickupWidgets`
(`0x0881cdc4`) reads a 14-row widget table at `0x08ab0844` holding one colour
word per weapon, `0xAARRGGBB`, alpha `0x80`: pink `0x80BE1E69` for Rocket,
Missile, Quake, Cannon, Plasma, LeachBeam, Repulser and Shuriken; green
`0x801CBC1C` for Turbo, Shield and Autopilot; blue `0x802B1CBC` for Bomb and
Mine. The backdrop is drawn source-over with that alpha, so the scene shows
through the hexagon, and the icon stays white. Evidence, the live read of all
13 held ids and the decompile:
[pickup-colour.md](../ghidra/functions/psp-pulse-usa/pickup-colour.md).
`oag_pulse::hud::PICKUP_COLOURS` carries the table; the PS2 pressing draws the
same words, inherited from PSP. Earlier frame sampling (2026-09-04) read the
same three groups as opaque approximations; `Turbo`'s brighter read over sky is
this translucency, not a different colour.

**Wired (2026-10-30, `oag_hud::pickup_fade`)**: the fade-in with the eased
overshoot (the word scaled by `Ease_CosineWithBump(3T, 1)`, not a clamp), the
icon gate at `T >= 0.4`, the hold after use, the reverse fade-out and, on Pulse,
the size pulse (width `w / f`, height `h * f`). HD and Omega play the same
colour fade at their own rate, `1.5` (HD read, Omega inherited from HD), without
the size pulse; Pure draws no backdrop and 2048 is not wired. PS2 Pulse shares
Pulse's art, so it plays PSP's law, inherited.

Two ground-truth assertions still guard the authored layout against the shipped
file: the backdrop and the icon are authored in one colour, and the layout
defines `HudBGColour`, the fallback for a weapon with no table row.


The forced id `6` was briefly read as evidence that the `1.2` pickup is the
Turbo. **It is not**: `6` lands on `Shield` or `Autopilot` depending on where
the class-name pool starts counting, and the turbo turned out to be a different
term entirely - see below.

### Pure does the same thing with a different widget kind, not a different answer

**2026-09-04.** Pure's weapon icons are not `<Image>` sprites at all -
`Arcade_HUD.xml` and `TimeTrial_HUD.xml` (`Data.wad`, both byte-identical on
this point) draw each one as a `<Mode3D><Model>`, and ten of them carry a
`colour="0xAARRGGBB"` attribute directly, e.g. `<Model name="TURBO_icon">
<Values Src="Data\HUD\Weapon_turbo.vex" colour="0xff40ff40" .../></Model>`.
Confidence **95**: read straight off the disc, no inference, no reference
frame needed the way Pulse's fill required one - a colour written in the XML
answers the question Pulse's authored-white backdrop leaves for a runtime
substitution table to answer instead.

The same four-colour split Pulse's own reference frames found shows up again,
independently: green (`0xff40ff40`) for `Turbo`/`Shield`/`Autopilot`, one blue
(`0xff40acff`) for `Rocket`/`Missile`/`Disruptor`, a second, purer blue
(`0xff0000ff`) for `Quake`/`Plasma`, and orange (`0xffffc040`) for
`Mine`/`Bomb` - four categories, not ten independent colours, the same shape
as Pulse's pink/green/fallback grouping even though neither the colours nor
the exact membership match weapon-for-weapon.

**`Disruptor` is a weapon Pure's roster has that Pulse's does not.** Pure's
own executable strings carry `WO_DISRUPTOR_EXPLO` alongside every other
weapon's explosion effect name, so this is not a second spelling of `Cannon` -
`Cannon` has no icon in either layout, and Pure's ten omit `LeachBeam`,
`Repulser` and `Shuriken` from Pulse's thirteen as well. Until 2026-09-15
`Weapon` (`crates/tables/src/weapons.rs`) was scoped to Pulse's own table;
it now carries `Disruptor` as its fourteenth variant, appended last so every
Pulse index stays where it was, and the block is decoded whole
(`oag_tables::weapons::DisruptorStats`). See
[`docs/formats/weapon-stats.md`](../formats/weapon-stats.md)'s Pure dialect
section for the roster side by side and `crates/pure/src/hud.rs`'s module doc
for the icon accounting.

**And since the same day it is a weapon this engine fires.** A Disruptor is
a floor-following bolt that hurts nobody: it hands the craft it sweeps
through one of eight control effects for an authored `time`, rolled
uniformly (`Disruptor_RollEffect`, `rand() % 8`). Five of the eight are
built as control filters - Stall (no thrust, human-driven craft only), No
Airbrakes, Mirror Left Right (yaw negated, blending back over the last
second), Autopilot Slow and Autopilot Fast (the driver takes the craft at a
literal 0.7 / 1.3 thrust) - and three land and change nothing: Drunk (the
input scale its `amount` is added at is unread), Rubber Ship (a hover
damping term in `oag-physics`) and Drunk Camera. A shielded or
already-disrupted craft is immune. Bolt and effects are read off
`psp-pure-usa` - `docs/ghidra/functions/psp-pure-usa/weapons.md` - and live in
`oag_weapons::projectile::disruptor` and `oag_weapons::disruption`. Two
recorded deviations: the effect is rolled at the press rather than at the pad,
and the homing lock is the Missile's test run at the press rather than a
reticle's hold. Drawn: `WO_DISRUPTOR_HEAD` on the bolt, `WO_DISRUPTOR_LAUNCH` at the
hull's `Ship Muzzle` node, `WO_DISRUPTOR_EXPLO` with `electric_halo2.vex` at its end, and
`disruptor_effect.vex` on a disrupted craft for the effect's time
(`docs/ghidra/functions/psp-pure-usa/weapon-effects.md`); `disruptor_cockpit.vex`
(the cockpit view's) is named there and unwired.

**This corrects a claim made and merged the same day**: `oag_pure::hud::ART`
briefly stated Pure "has no per-weapon icon widget of any kind to colour",
concluded from grepping `<Image name=` alone and never checking for `<Model
name=` inside a `<Mode3D>` block. The retraction and the corrected reading are
both in `crates/pure/src/hud.rs` now.

### Pure's icons draw, and the size comes from the mesh rather than a guess

**2026-09-04, same day.** `oag_title::HudArt::pickup_icon_models` names the
`<WEAPON>_icon` widget for nine of the nine weapons `oag_gameplay::
pickup::IMPLEMENTED` can hand out on Pure, plus `Quake` for when it joins that
pool; `pickup_icon_backdrop_model` names `weapon_icon_grid`, the frame they
sit in. `oag_hud::draw::pickup_model_draws` reads the held weapon's
model, tints it with its own authored `colour` (Pure's model widgets carry
one, so there is nothing to substitute the way Pulse's backdrop needs), and
draws it centred on the widget's authored position.

**The one thing that could not be measured from the XML alone was each
mesh's own size**, and it is not a hand-measured constant the way the sight
brackets' `SIGHT_SIZE` is: `oag_raceplay::hud::vex_model_art` reads it off
the model's own vertex positions - the widest span on `x` and `y` across
every vertex - once, when the model decodes. The ten weapon-icon meshes are
not one uniform size the way the sight brackets are: read off
`pure-psp-usa.chd`, they run from `Weapon_turbo.vex`'s `31.4x6.5` units to
`Weapon_quake.vex`'s `56.6x11.7`, so a single shared constant would have been
wrong for at least eight of them.

**`Shuriken` is the gap this makes visible rather than papers over.** It is
in `IMPLEMENTED` and has no icon on Pure's disc - the title predates the
weapon - so a Pure race that hands one out draws the backdrop grid and no
icon inside it, which is what `crates/raceplay/tests/pickup_icon_ground_truth.rs`
and `oag_hud::pickup_model_tests` both pin rather than leave to chance.

Verified two ways: a ground-truth test against `pure-psp-usa.chd` confirms
all nine implemented icons plus the grid decode with a real quad extent, and
`cargo run -p oag-game -- <pure image> --race --mode single_race --give
turbo --screenshot out.png` shows a green `TURBO_icon` in its own backdrop -
the first time this build has drawn any part of Pure's pickup on screen.

### Pure's icons are the mesh, not a stretched strip (2026-10-30, `pure-hud-weapon-icons`)

The report from play was that all icons look the same except for
their color, and it was true: `model_draw` drew each icon as its whole
128x16 texture strip squeezed into the mesh's bounding box, at the model's `y`
read downwards. Three things were wrong, each read off the original (PPSSPP
software renderer, Pure USA, Vineta K from the saved Time Trial state, each
weapon id written into the holder's `+0x1d8`, ten frames at 2x):

- **Shape.** Each `Weapon_*.vex` quad windows ten texels of its strip through a
  texture-offset track (`0, 217/256, 217/256, 0` over keys 1, 30, 31, 60 at
  60 keys a second), so the glyph is a *scrolled* view of the strip, drawn
  nearest-filtered. The held state is the track's peak, key 30. The loader now
  rasterises each icon and the grid flat (`model_raster`, the gauge's path)
  at `held_at`, so the sheet entry is the glyph with the model's own vertex
  colour and alpha, and the draw uses the canvas centre.
- **Colour.** The `colour=` word is a vertex colour, **ABGR**, not the
  `<Image>` dialect's `0xAARRGGBB`: `0xFF40ACFF` is orange (Rocket, Missile,
  Disruptor), `0xFF0000FF` red (Quake, Plasma), `0xFF40FF40` green (Turbo,
  Shield, Autopilot), `0xFFFFC040` light blue (Mine, Bomb). The 2026-10-30
  note "authored colour, never recoloured" stands; only its channel order was
  read the wrong way round.
- **Position.** Orthographic `y` counts up, as the gauge's models do: the box
  is at the top middle, `(240, 272 - 250)`, not the bottom middle where it hid
  behind the craft.

The grid is rasterised the same way, which carries its own dark translucent
vertex colour (a plain white-tinted quad drew it light); the rasteriser
samples a hair off the pixel centre so the diagonal of a quad is blended once
(a translucent backdrop showed it as a dark seam, an opaque gauge hid it).

Matched pairs (ours vs original, box `x=208, y=2, w=64, h=40` at 480x272, the
glyph pixels of either, mean absolute grey error on 0-255; "before" is the box
with the glyph absent, which is what the old draw put in it):

| Weapon | glyph px (orig / ours) | mask overlap | grey error before | after |
| --- | ---: | ---: | ---: | ---: |
| Rocket | 354 / 354 | 1.000 | 53.3 | 2.3 |
| Missile | 384 / 384 | 1.000 | 53.0 | 2.6 |
| Quake | 386 / 386 | 0.990 | 49.6 | 4.0 |
| Disruptor | 337 / 336 | 0.997 | 51.9 | 2.5 |
| Turbo | 168 / 168 | 1.000 | 45.0 | 2.3 |
| Shield | 428 / 428 | 0.986 | 45.1 | 2.6 |
| Autopilot | 315 / 314 | 0.997 | 44.4 | 2.0 |
| Plasma | 278 / 278 | 1.000 | 49.7 | 3.9 |
| Mine | 320 / 320 | 1.000 | 31.7 | 1.4 |
| Bomb | 400 / 400 | 1.000 | 30.4 | 1.6 |

`each_held_weapon_draws_its_own_glyph_in_its_own_colour_at_the_top_middle`
pins colour, position and pairwise-distinct glyph masks per weapon. **Not
wired:** the grant animation (the offset track's 0 to 217 scroll when a pickup
arrives, and the reverse on use) - only the held state draws; Pulse's own
fade-in/out and size pulse were measured separately and Pure's equivalents are
open. **Other titles:** HD, 2048 and Omega never took this path (`HudArt::
pickup_icon_models` is `None` for them, their icons are `<Image>` sprites), so
the flat quad never applied; checked, differs.

### The held box against the original (2026-12-01, `pure-hud-pickup`)

**Ours' held-pickup box is within 1 px of the original's, and the glyph's box is exact** (confidence 90:
read off the running original on two boots; not higher, as it is one circuit, state, ship and screen size). Falsifier, written before the captures: any of `x`, `y`, `w`, `h` off by more than
2 px on the backdrop's box or the glyph's.

Pure USA, PPSSPP v1.20.4 software renderer, 480x272, Vineta K Time Trial, Feisar, Vector, state
`time-trial-vineta-vector-feisar-restart.ppst`. `psp-pure-pair.py --hold ID` writes the held id (5 Turbo, 3 Quake)
into `*(ship+0xd0)+0x1d8`, runs 40 updates and shoots; `--hold 0` runs the same updates and writes nothing. Ours takes
`--give`. The box is that of `|held - control|` on each side, so scenery and camera cancel; the glyph box is that of
its saturated pixels. Same figures at thresholds 8 and 24, on Turbo over two loads of one boot and one load of a second
boot, and on Quake once.

| `(x, y, w, h)` | original | ours | ours less original |
| --- | --- | --- | --- |
| box, Turbo and Quake | `208, 3, 64, 39` | `208, 3, 63, 39` | `0, 0, -1, 0` |
| glyph, Turbo | `218, 19, 32, 6` | `218, 19, 32, 6` | `0, 0, 0, 0` |
| glyph, Quake | `212, 16, 56, 12` | `212, 16, 56, 12` | `0, 0, 0, 0` |

The 1 px of width is edge coverage, not placement: on a backdrop stripe row the original's `x = 208` and `x = 271`
columns change by about half the full step (29 of 67, 33 of 58 grey), ours changes `x = 208` fully and `x = 271` not
at all. So the original's grid edges look filtered and ours are hard; the cause is not read. The grant scroll is not
measured here (not wired, above). The other eight weapons, Single Race's `Arcade_HUD.xml` and other screen sizes were
not paired.

```sh
# source the instance's env.sh (scripts/ppsspp-start.sh, USA image); XDG_CONFIG_HOME under data/scratch/<lane>/
for run in "held 5" "control 0"; do set -- $run
  OAG_SHOT_DISPLAY=$DISPLAY uv run --with websocket-client python3 scripts/psp-pure-pair.py --port $OAG_PPSSPP_PORT \
    --home $PP_HOME --out <dir>/$1 --track 01_Vineta_K --class vector --team Feisar --autopilot off --hold $2 \
    --state data/saves/pure-psp/time-trial-vineta-vector-feisar-restart.ppst
done
uv run --with numpy --with pillow python3 scripts/measure-pure-hud-offsets.py --pickup <dir>/held <dir>/control
```

### Pulse, HD, 2048 and Omega against the original (2026-12-01, `hud-pickup-pairs`)

**Ours' held pickup sits within 1 px of the original's on Pulse PSP, HD/Fury and 2048, and within 0.6 px in place on
Omega's HD mode**, at the states below. Falsifier, written before the captures: any of `x`, `y`, `w`, `h` of the backdrop box
or the icon's box off by more than 2 px, thresholds 8 and 24 on the frame difference. Three limits on that:

- **Pulse Rocket fails the falsifier at threshold 8**: the original's box is up to 3 px larger there, from an unexplained
  faint glow (below). It passes at threshold 24 and in place.
- **Omega's backdrop width and height are not measured** (scenery behind the translucent hexagon), and its glyph's size is
  good to 2 px only.
- **Omega in 2048 mode is drawn since 2026-12-01 and not compared**: the pass found no icon there; the rects and size are
  now read from Omega's own executable ([omega-status.md](../formats/omega-status.md), "Held-pickup icon"). The
  original's frame in that mode is still not captured.

| title | state | measure | original | ours | ours less original | confidence |
| --- | --- | --- | --- | --- | --- | ---: |
| Pulse PSP | Turbo, Talon's Junction White Time Trial grid | backdrop box | `210, 8, 60, 53` | same | `0, 0, 0, 0` | 90 |
| Pulse PSP | same | glyph box | `231, 23, 18, 26` | same | `0, 0, 0, 0` | 90 |
| Pulse PSP | Rocket, Platinum Rush White Single Race grid | backdrop box, threshold 24 | `210, 8, 60, 53` | same | `0, 0, 0, 0` | 85 |
| Pulse PSP | same | glyph box, threshold 24 | `227, 19, 27, 27` | `227, 19, 26, 27` | `0, 0, -1, 0` | 85 |
| HD/Fury | Rocket, Talon's Junction, Feisar, after GO | rim box (pink, `R-G > 30`) | `883, 100, 154, 140` | same | `0, 0, 0, 0` | 85 |
| HD/Fury | same | glyph box | `928, 137, 66, 65` and `66` | `928, 136, 65, 66` | within `0, -1, -1, +1` | 85 |
| HD/Fury | Turbo, same circuit, one boot | glyph box | `939, 144, 42, 59` | `939, 143, 42, 60` | `0, -1, 0, +1` | 75 |
| 2048 | Missile, Queens Mall, Feisar | icon disc box (`R-B > 60`) | `102, 405 or 406, 85, 85` | `101, 405, 85, 85` | `-1, 0, 0, 0` | 70 |
| 2048 | same | glyph box | `114, 423, 53, 53` | `114, 423, 52, 53` | `0, 0, -1, 0` | 70 |
| Omega, HD mode | Turbo, Vineta K Time Trial, Feisar | glyph, correlation offset | n/a | n/a | `(0.0, -0.5)` | 80 |
| Omega, HD mode | same | hexagon, correlation offset | n/a | n/a | `(0.0, -0.2)` | 80 |

Pulse is `480x272`, 2048 `960x544`, HD and Omega `1920x1080`. A correlation offset gives place only, not width or height:
Omega's scene behind the translucent hexagon differs between the two sides, so no threshold box of its rim is clean; its glyph
at floor 220 reads `938, 128, 44, 60` against `938, 127, 44, 62` (the original's top edge is lost under the floor).

**What was held and how.** Pulse (PPSSPP 1.20.4 software, USA): `psp-pulse-pair.py --hold ID` writes `record+0x1bc` (4 Turbo,
0 Rocket, -1 the control) and checks the HUD's widgets are settled (`66 x 60`, the table word, a white icon). Two boots.
HD (RPCS3 0.0.43-20574, EU): `rpcs3-hd-pair.py --hold STATE` writes `slot+0x204/+0x208`, turns the Pilot Assist byte off,
grabs through `grab_with_clock`, and grabs the control right after with the slot emptied. Rocket on two boots. 2048:
**not recaptured**; the original is a frame of an earlier Vita3K pass (EU v1.04, one boot, held Missile) against
`--give missile`, so it is seen once. Omega (`wipeout_pc` port): the walk of `wipeout-pc-omega-pair.py` with Race Box's
RACE TYPE moved to Time Trial (Down, Right), throttle held 2.6 s from about 5 s after the HUD, so the free Turbo arrives on the
start line, frames from 2.4 s to about 10 s after the throttle starts; two boots.

**Where a figure needs reading with care.**

- Pulse Rocket at threshold 8 the original's box is up to 3 px larger (`h` +3 on two loads, `w` +3 and `h` +2 on another):
  a faint pink glow of at most 19 levels just outside the hexagon (rows 61 to 63 under it on two loads) on Platinum Rush's
  bright sky. It is not on the Turbo pair (at most 5 outside the box), ours has none, and **its mechanism is unread**. The
  edges at threshold 24 and the glyph are exact, so the placement is not in doubt; the glow is an open render difference.
- HD Turbo's green rim cannot be boxed: Talon's Junction's green scenery passes the same test in the control frame.

**Seen beside the box, not fixed here.** HD and Omega's held icon is not opaque white in the original (brightest pixels about
224 to 229 on HD and 242 on Omega, ours 255). 2048's disc is about 10 % brighter in ours (`189, 155, 28` against
`170, 143, 16`). HD in a Single Race also lights the DAMAGE and Absorb readouts while a weapon is held; ours draws them
(`oag_hud::pickup_figures`, [hd-hud.md](../formats/hd-hud.md), "The DAMAGE and Absorb pills while a weapon is held").

**2048 against Omega:** Omega's HD-mode circuits draw HD's hexagon (measured above); its 2048-era circuits draw 2048's
disc from Omega's own atlas (**ported**, the icon table doubled,
[omega-pickup-table.md](../ghidra/functions/ps4-omega-eu/omega-pickup-table.md#the-2048-mode-icon-rects-2026-12-01-omega-2048-held-icon)).
That disc is not paired with the original: the frame needs a held weapon, which the start grid never has. The recipe is
`scripts/wipeout-pc-omega-pair.py pair --game-mode 2048`'s walk to the race, then driving onto a weapon pad (or a Time
Trial, if 2048 mode hands out a free Turbo as HD mode does; untried).

```sh
# Pulse: source the instance's env.sh (scripts/ppsspp-start.sh, USA image, software); XDG_CONFIG_HOME under data/scratch/<lane>/
for run in "held 4" "control -1"; do set -- $run
  uv run --with websocket-client python3 scripts/psp-pulse-pair.py --port $OAG_PPSSPP_PORT --home $PP_HOME --out <dir>/$1 \
    --track 16_Track --state data/saves/pulse-psp/time-trial-talons-venom-grid.ppst --hud-readout --run-ticks 90 --hold $2
done
uv run --with numpy --with pillow python3 scripts/measure-pure-hud-offsets.py --pickup <dir>/held <dir>/control \
  --window 160,0,320,90 --glyph white --connected
# HD: attached to a serve on the weapons-on Talon's grid state, restarted and past GO
OAG_RPCS3_ATTACH=1 uv run --with evdev --with numpy --with pillow python3 scripts/rpcs3-hd-pair.py --out <dir>/held \
  --team feisar --state <state> --hold 0 --hold-seconds 3 --accept-provenance "hd_savestate_scenery=pickup row only"
uv run --with numpy --with pillow python3 scripts/measure-pure-hud-offsets.py --rim <dir>/held <dir>/held/control \
  --window 878,96,1045,245 --channel r-g --floors 30 --glyph-window 915,125,1005,215
# Omega: place only
uv run --with numpy --with pillow python3 scripts/measure-pure-hud-offsets.py --windows <theirs> <ours> \
  glyph=932,122,988,194 hex=878,98,1042,246
```

## Only what has an effect is handed out

`oag_weapons::pickup::IMPLEMENTED` is the pool a pad draws from, and it holds
**Turbo, Shield, Rocket, Missile, Autopilot, Mine, Bomb, Plasma, Shuriken, the
Cannon and, later the same day, the Quake**, the LeachBeam since 2026-09-08 and
Pure's Disruptor since 2026-09-15 - which only Pure's odds weight, so a Pulse or
HD pad never draws it. **Being on this list is necessary
but not sufficient** - see
"Shuriken and Repulser are gated by mode, not by the pool" below for the two
weapons the *pool* would hand out and the authored *odds* never do.

- ~~**Missile** needs the lock distances its own `<Stats>` authors, and a target
  worth locking - which needs the AI.~~ **Built 2026-08-17**, and what unblocked
  it was not the AI but a reading: the lock is recovered whole from
  `Ship_AcquireLock` (`0x08844784`) and the guidance from `Missile_Update`
  (`0x0885a918`). See
  [missile.md](../ghidra/functions/psp-pulse-usa/missile.md).
- ~~**Bomb** needs the Mine first.~~ **Built 2026-08-26**, the same day, and it
  is the cheapest weapon this project has added: one bigger charge out of the
  same rear anchor, sharing every line of `oag_weapons::projectile::mine`
  except a count.
- ~~**Mine** needs somewhere to sit and something to trip it.~~ **Built
  2026-08-26**, and the thing that unblocked it was somebody else's mistake:
  the fire handler had been attributed to the Cannon and the Bomb's to the Mine,
  because `Weapon_RequestFire`'s jump table holds those two entries out of
  address order. See [mine.md](../ghidra/functions/psp-pulse-usa/mine.md).
- ~~**Plasma** needs a fire path nothing has read.~~ **Built 2026-09-02**, and
  it is the cheapest weapon since the Bomb for the mirror-image reason: the
  Bomb reused the Mine's whole module and the Plasma reuses the *Rocket's*
  whole flight model. `Plasma_Update` (`0x0885c6cc`) is `Rocket_Update`'s floor
  follower instruction for instruction, and `Weapon_FirePlasma` (`0x0886a868`)
  spawns exactly one where the Rocket spawns three. See
  [plasma.md](../ghidra/functions/psp-pulse-usa/plasma.md).
- ~~**Shuriken** needs a ricochet and a fuse.~~ **Built 2026-09-02**, and the
  estimate that said otherwise is the finding. Judged from its constructor and
  its bounce alone it looked like a session's work; `Shuriken_Update`
  (`0x08877bdc`) then turned out to be the *same floor follower* the Rocket and
  the Plasma share, differing only in that a wall bounces a blade instead of
  ending it. One blade, thrown at a coin-flipped **±20 degrees**, carrying the
  throwing craft's own speed, reflecting perfectly off walls until its authored
  `fuse` runs out. See
  [shuriken.md](../ghidra/functions/psp-pulse-usa/shuriken.md).
- ~~**Cannon** needs a fire path nothing has read.~~ **Built 2026-09-07**, the
  same day its evidence page was written, and it is the odd one out among
  every weapon built here: it does not fire through
  `Weapon_RequestFire`'s bit system at all. `Cannon_UpdateReload`
  (`0x0883f424`) advances a per-craft countdown on every frame the **fire
  button is held**, and it is *that* countdown - reloaded from the Cannon's
  own authored `rate` - that periodically arms the bit `Weapon_FireCannon`
  (`0x088577ac`) reads. So holding fire gives auto-repeat at the authored rate
  and tapping gives a few frames of countdown per tap, twin barrels
  alternating by the low bit of its own remaining `rounds`, until the magazine
  runs out - `oag_weapons::pickup::Held::advance_cannon_reload` is the port,
  called from `Race::advance_cannons` for the player alone, on the ticks the
  button is down.

  **Corrected 2026-09-07, after a play report.** The first build of this
  weapon had it self-firing with no press, from reading the countdown's own
  gate - `*(*(entity+0x94)+0x78) + 0x16` - as a *track weapon-pad* flag. It is
  the craft's control record, the block the binary registers under the string
  `player_input`, and `+0x16` is the held state of `OPT_CTRL_FIRE`. Nothing in
  the image writes that byte except the human pad's own update, which is why
  the port fires this weapon for slot 0 only. Each round carries the firing craft's
  own current speed rather than a class figure - the same "carry the
  shooter's speed" shape the Shuriken's throw already has - plus a base this
  engine had to invent: the Cannon's `<Stats>` authors no speed at all, and
  the per-class base `Cannon_Init` adds to it (`func_0x00060af4`,
  `0x08864af4`) was not decompiled this pass. See `oag_gameplay::
  projectile::cannon::BASE_SPEED_KMH`'s own doc comment, marked chosen and
  not measured. Damage is direct-hit only rather than a blast, and that is
  the schema's own shape: the Cannon is the only projectile weapon whose
  block authors neither `blastforce` nor `blastradius`, so a round that hits
  a wall costs nobody anything and one that hits a craft costs that craft
  alone, through `oag_weapons::projectile::cannon::direct_hit`. See
  [cannon-quake-leachbeam.md](../ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md).
- ~~**Quake** needs its per-frame travel and its hit latch, neither
  located.~~ **Built 2026-09-07**, the same day the latch was found inside a
  function this page already had part of the reading of - the "wave has
  reached me" test (`entity+0x860 & 0x40`) sits a dozen lines above the
  damage branch `cannon-quake-leachbeam.md` had already quoted. **The road
  ripples, since 2026-09-24**, render-only: `Quake_UpdateSpan` (`0x0891cab8`)
  lifts the road's own vertices into a raised-cosine bump - 12 units at 0.3 s,
  gone at 5 s, 50 to 150 units wide, rolling at 270 units a second - read at
  instruction level, matched to the short live on PPSSPP, and drawn by
  `oag_raceplay::quake_ripple` from the track file's own `Quake` span table. The craft
  does not ride it, measured: the road rose 10.8 units under a stationary
  craft whose body did not. So the damage path still needs none of it. See
  that page's "the ripple itself" and "measured live" sections. A single travelling instance
  (`oag_weapons::projectile::quake::Wave`) advances at a fixed, unauthored
  `270.0` units a second along the course, tracked as a plain distance-along
  rather than the original's segment-plus-parametric-`t` pair, and its hit on
  a craft reuses the same generic pending-damage channel the Missile and
  Mine/Bomb already share - gated on the Quake's own authored `radius`, the
  one attribute with no other consumer anywhere in the fire chain. The
  visual is the disc's own `WO_QUAKE`, re-positioned and re-scaled every tick
  to the midpoint and width of the track's own two edges nearest the wave -
  orientation is not established by anything read, so it draws
  axis-aligned, chosen rather than measured. **The wave lives 5.0 seconds from
  launch and is then dropped** (`oag_weapons::projectile::quake::LIFETIME_SECONDS`,
  recovered 2026-09-08 at confidence 85), which is also what re-opens the
  once-at-a-time guard so a second Quake can be fired in the same race. Before
  that landed the wave circled the ring forever and a player got exactly one
  Quake a race. See
  [cannon-quake-leachbeam.md](../ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md).
- ~~**The LeachBeam is read but not built** (2026-09-07)~~ **Built
  2026-09-08**, and what unblocked it was three reads the 2026-09-07 pass had
  left open, one of which was blocked on a wrong address: the page's two
  drain-rate functions were rebased `0x4000` low, exactly as its own Cannon
  candidate had been. Corrected, they are `LeachBeam_DrainRate`
  (`0x08872edc`) and `LeachBeam_RepairRate` (`0x08872f18`), each returning an
  authored per-tick rate times a **one-shot** `energy_multiplier` held on its
  own instance byte - so the first draining tick moves fifty times what every
  tick after it does. The two accumulators' consumers, which that pass called
  "the single largest remaining gap", are `Ship_ApplyPendingWeaponDamage`
  (`0x0883f13c`) for the victim - the ordinary `Ship_Damage` path a fired
  Shield swallows - and `Ship_ApplyPendingWeaponRepair` (`0x0883f228`) for the
  shooter, which is `Ship_AddShield` straight into its own pool. The lifetime
  is the authored `active_time`, from `LeachBeam_Advance` (`0x08873fa0`)
  returning `age < active_time`. Target selection is the Missile's lock
  outright, and `FUN_0883f540` confirms that directly by calling
  `Ship_AcquireLock` for held weapon ids `1` and `10` and no others.
  `oag_weapons::projectile::leach_beam` holds the links a race has in flight - a
  whole-race pool (one on the originals' Pulse and HD, eight on 2048 and Omega, eight everywhere
  here, `Weapons::leach_beams`), where a press at the limit spends the pickup -
  and `oag_tables::weapons::LeachBeamStats` now decodes all nine attributes.
  **And the throttle is wired as of 2026-09-16**: `slowShipFactor` lands on
  `craft+0x31c`, the one-shot thrust scale `Ship_UpdateEngine` reads once and
  resets, and here `Beam::drain` arms `Ship::pending_thrust_scale` on every
  tick it lands on a racing, unshielded victim, which the next step spends
  through `oag_physics::Environment::thrust_scale` - 80 % of thrust in a Race,
  50 % in Eliminator, for exactly as long as the link holds. One tick of
  latency at each end is the recovered ordering (the drain runs after the
  step). See
  [cannon-quake-leachbeam.md](../ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md).
  The **Repulser** was read whole and built on 2026-10-04: it is not a
  field the craft is in (the four copies its handler makes onto the firing
  craft are never read) but a blast followed by two shockwaves that walk the
  track - see [repulser.md](../ghidra/functions/psp-pulse-usa/repulser.md).

- **Autopilot** is the AI's own controller taking over: `Ai_Construct`
  (`0x088536bc`) names the local player's input source the literal
  `"autopilot input"`. It is AI work wearing a pickup's clothes, not pickup
  work.

**This is a departure and a deliberate one.** The authored table weights
thirteen weapons and the draw sees eleven of them, so what a player gets is the
authored distribution *conditioned on* the implemented set. It narrows to
nothing as weapons land - adding a variant to `IMPLEMENTED` is the whole change
- and it beats handing out a mine that cannot be dropped.

### Shuriken and Repulser are gated by mode, not by the pool

**Recovered, confidence 84.** `Data\XML\WeaponStats_Race.xml`'s four
`<Pickupodds class="...">` blocks - `Venom`, `Flash`, `Rapier` and `Phantom`,
checked all four - author `ai="0" back="0" front="0" human="0"` for both
`Shuriken` and `Repulser`. `Data\XML\WeaponStats_Elimination.xml` authors the
same two weapons nonzero instead - `Shuriken` at `ai="10" human="10"`,
`Repulser` at `ai="4" human="8"` - and it is a mode split rather than a
per-class one for a stronger reason than "checked all four and they match":
**diffing the four `<Pickupodds>` blocks against each other, block by block,
inside either file, shows the *entire* block is byte-identical across
`Venom`/`Flash`/`Rapier`/`Phantom` bar the `class` attribute itself** - not
only these two weapons, all thirteen. Neither shipped PSP table varies its
pickup odds by speed class at all today; the `ai`/`human`/`front`/`back` split
is the only one doing any work, and it does the same work under every class
name. (The Shuriken/Repulser gate also runs in reverse, which is worth having
in one place: `Autopilot`, `Shield` and `Turbo` are the ones zeroed in
`WeaponStats_Elimination.xml` instead, so the split is not one-directional
toward Eliminator.)

Measured directly off both files on `pulse-psp-usa.chd`; `pulse-psp-eu.chd`
carries byte-identical copies of both files end to end, which is this
reading's corroboration - not yet checked against the PS2 disc or Wipeout
HD's own copy. Held at the rubric's data-read ceiling rather than the
schema's own 92 (`<Pickupodds>` in [weapon-stats.md](../formats/weapon-stats.md)):
two regions agreeing is one title's authoring pass confirmed twice, not an
arithmetic invariant across many independent files, and this is a values
read rather than a traced call site.

**The code does not need a fix for this - it already reads correctly.**
`pickup::draw_once` skips any weapon whose weight is `<= 0.0`, and
`oag_tables::weapons::{RACE_ENTRY, ELIMINATION_ENTRY}` already name both
files. What needs saying is that `IMPLEMENTED`'s list is misleading read
alone: `Shuriken` is on it, and `SingleRace` - the only mode with weapon pads
armed at all, per the table above - loads `RACE_ENTRY`, where `Shuriken`'s
weight is zero in every class. So a `SingleRace` inventory slot can hold a
Shuriken (it can be thrown once granted by a test or a script setting it
directly - see `crates/raceplay/tests/shuriken_ground_truth.rs`) but a weapon pad
in this build can never *hand out* one: not because the pool excludes it, but
because the odds do. **`Shuriken`'s presence in `IMPLEMENTED` was correct-but-unreachable until
2026-09-08, when `Mode::Eliminator` landed and closed the gap this section
used to describe as open.** `oag_raceplay::load_weapons` now takes the mode
and opens `title.weapons.elimination` for Eliminator specifically, falling
back to `race` (with a report line) for a title that ships no second table -
see [race-modes.md](race-modes.md#eliminator). A `SingleRace` weapon pad
still cannot hand out a Shuriken - `RACE_ENTRY`'s odds are still zero there,
unchanged - but an Eliminator one now can, through the table this section
already measured. `Repulser` became reachable the same way on 2026-10-04,
when it joined `IMPLEMENTED`: an Eliminator pad hands it out at `ai="4"
human="8"` (PSP), and a `SingleRace` pad still cannot. The reason it was
held back - "a field the craft is in" with nothing to attach it to - was a
misreading; see [repulser.md](../ghidra/functions/psp-pulse-usa/repulser.md).

`crates/raceplay/tests/shuriken_ground_truth.rs`'s own ground-truth test moved
onto `Mode::Eliminator` the same day, for the reason above - it is the mode
the weapon is actually reachable in, and its own single remaining red
(a thrown blade detonating on a nearby grid-mate rather than flying free, see
that file's own doc comment) turned out to be a fixture confound - a straggler
in the blade's path, unrelated to the mode - fixed by disabling the rest of
the grid before the throw, not by anything about Eliminator's own mechanics.

**HD, Fury, 2048 and Omega are the exception: neither mode hands out either** (2048 and Omega by
lineage from HD, their own draws unread). Its Eliminator table weighs both
(Repulser 8, Shuriken 10) and its executable gates them out with a per-mode weapon mask, so an HD
Eliminator draws eight weapons. A person's roll that lands on one passes to the next enabled weapon
in HD's order (the Rocket takes both weights, 28 of 90), an AI's leaves them out of the total.
Evidence and the two draws:
[pickup-draw.md](../ghidra/functions/ps3-hdfury-eu/pickup-draw.md). Wired as
`Title::pickup_roster`, which also carries HD's two other differences: its AI draw does not refuse a
repeat (`PickupRoster::ai_refuses_repeat`), and both draws leave out the LeachBeam and the Quake
while one is held or running, and the Cannon while two are held (`PickupRoster::exclusions`). An
excluded weapon leaves the total and a person's walk alike, so unlike a disabled one its roll is not
passed on.

## What a fired Turbo does

**`T += Engine.turbo`, uncapped.** From `Ship_UpdateEngine` (`0x0884c5c8`), read
out of the decompiler on 2026-08-11:

```c
if ((flags & 0x200) || (flags & 0x400)) {
    if (craft+0x2a4 == 1) {
        T += Engine.turbo;                        // after the cap, before the * 2.0
        if (controls.buttons & 1)  lift = g_turbo_jump * T;   // d-pad Up
    }
}
```

The add sits **after** the `0.5 * speed + accelcap` clamp and before the fixed
doubling, so it is not clipped by the acceleration cap - which is what makes a
turbo a turbo rather than a nudge. `ShipState::turbo_timer` is the gate and
`oag_physics::engine::engine` is the port.

**Two bits turn one term on, and that is the evidence for reading `0x200` as the
pickup.** `0x400` is held while the barrel roll's timer runs
([input-bindings](../ghidra/functions/psp-pulse-usa/input-bindings.md),
confidence 80), and `<Special>` authors `roll_turbotime` beside it - so a roll
grants a *turbo*, and the term has two sources. `0x200` is the other one.
Its writer was found on 2026-10-20 (`Ship_UpdateStartBoost`, `0x0883fe14`), so
this is a traced path now, confidence **95**.

Not reproduced: the `craft+0x2a4 == 1` gate. The **boost lift** is ported
(2026-10-20): `g_turbo_jump` is `<Special turbo_jump>` (`0.1`, read live), the
button is d-pad Up, and the lift is taken before the doubling. A running Turbo also
keeps the engine through a stun and holds a speed pad's force at zero, fading it
back in over the next second
([craft-flags.md](../ghidra/functions/psp-pulse-usa/craft-flags.md)).

### The `1.2` multiplier is a different pickup, and wiring it here was wrong

Worth keeping because it is an easy mistake and it shipped for a few hours.
`craft+0x2a0 = 1.2` under flag `0x0004` is real and recovered
(`oag_physics::engine::ENGINE_AUTOPILOT_SPEEDUP`), and it is **not** the turbo:

- It multiplies a thrust that has *already been clamped*. On Venom the cap is
  `0.5 * speed + accelcap` with `accelcap` in the tens, so `1.2` buys a few
  units of force; `<Engine turbo>` is authored an order of magnitude above the
  same class's `accelcap`. Measured end to end on the disc's own tunables, a
  fired turbo leaves the craft at **222 units/s against a control's 52** after
  one second - the multiplier version was imperceptible, which is exactly how
  it was reported.
- The branch that arms it lives in the **HUD update** (`0x0883b3b8`), not the
  craft update, and it also forces HUD icon id `6` and drives a fill from the
  pickup's own `+0x148` timer. **It is the Autopilot (2026-10-19)**: `0x800` is
  `Autopilot_Fire`'s running bit ([autopilot.md](../ghidra/functions/psp-pulse-usa/autopilot.md)),
  and the same branch also sets the uncapped bit `0x8`. Read live as
  `craft+0x1c0 = 0xd` under the pickup on two whole races; wired as
  `oag_physics::engine::EngineFlags` (see [ai.md](ai.md)).

**The lesson for the tests**, written down because the unit tests all passed:
asserting the *ratio* between a boosted and an unboosted tick cannot tell a
turbo from a nudge, because a ratio is a ratio. `a_weapon_pad_on_the_disc_hands_out_a_pickup_in_a_single_race`
now compares speed after a second against a control on the shipped numbers,
which is a magnitude and would have caught it.

**The timer itself is ours.** The original holds a bit; this holds seconds.
The bit is now traced (2026-10-20): `Ship_UpdateStartBoost` copies the pickup
object's running bit `+0x1b8 & 0x200` into `craft+0x1c0` every frame, watched
live for the 47 frames a free Turbo ran
([craft-flags.md](../ghidra/functions/psp-pulse-usa/craft-flags.md)). Its duration is the file's own `<Weapon type="Turbo"><Stats time>` and its
magnitude the class's own `<Engine turbo>`, so both numbers are real. The field
is hashed by the determinism gate, which is why it lives on `ShipState` rather
than beside the inventory.

## What a fired Shield does

**It refuses damage outright for `<Weapon type="Shield"><Stats time>` seconds**,
through `oag_physics::ShipState::shield_pickup_timer` and an early return in
`damage::apply_contact`.

**Only the duration is recovered.** `WeaponStats_ParseShield` (`0x0880ca2c`)
reads an `absorb` and a `time` into `craft`-relative `+0x8c`/`+0x90`, and
**no reader of those offsets has been found** - nor any branch in `Ship_Damage`
(`0x088439ac`) that a shield would have to take. So *that* it refuses damage is
this project's reading of what a shield is for, in the same sense that a weapon
pad granting anything at all is. Refusing rather than *reducing* is part of that
reading: the original may well scale, nothing says either way, and refusing is
the choice that cannot half-work.

Two consequences worth having in one place:

- **It refuses on the same edge a destroyed craft does**, before the
  subtraction, so it also suppresses `Shield::depleted` and
  `crossed_critical`. A shielded craft cannot be destroyed and does not cry
  energy-critical. That means a mode ending on `depleted` - Zone's unbuilt end
  condition - could be held open by a pickup. **Not reachable today**, and worth
  saying so rather than implying a live hazard: Zone races with weapons off, so
  its pads are unarmed and it is excluded from the free Turbo, and a craft in
  Zone can never be holding a Shield. It is a constraint on whoever builds that
  end condition, not a bug in this one.
- **It does not refuse momentum.** A rocket's `blastforce` still shoves a
  shielded craft off the racing line. Extending the shield to stop that would
  be a second invented rule stacked on the first.

The timer runs one tick longer than the arithmetic, exactly as the Turbo's does
and for the same reason - it is read before it is decremented. Pinned by
`a_fired_shield_refuses_damage_for_its_authored_duration` rather than tolerated.

## What a fired Rocket does

**One projectile, straight ahead, at the class's own authored speed.** Built in
[`oag_weapons::projectile`](../../crates/weapons/src/projectile.rs); the
damage lands through `oag_physics::damage::apply_weapon`, which is
`Ship_Damage`'s recovered body - the state gate, the weapons-off halving, the
clamp and the destroyed transition - sharing one function with the contact path
so the two cannot drift.

**Recovered:** the numbers. `<Weapon type="Rocket"><Stats>` authors `damage`,
`blastforce`, `blastradius`, `launchSpeed` and a *separate flight speed per
speed class* (`venomspeed`/`flashspeed`/`rapierspeed`/`phantomspeed`), measured
at 800/900/1000/1100 on the shipped race table and a rung lower on the
Eliminator one. Also recovered, at confidence 75: `Ship_Damage`'s `source`
argument, whose value 2 is a weapon hit.

**Ours, and unavoidably so** - no firing call site, no projectile class and no
flight update has been found anywhere in the executable:

- straight-line flight at constant speed, with no gravity and no steering;
- the launch point (the hull's own forward extent, so a shot starts outside the
  craft that fired it) and the flight speed being the class's plus `launchSpeed`
  rather than one or the other, and the craft's own velocity *not* inherited;
- a sphere of half the largest `<Misc>` dimension for a hull, which matches the
  box nose-to-tail and is *wider* than it on the other two axes - so a near miss
  can register as a hit, which favours the shooter and is the generous reading
  rather than the conservative one;
- `blastforce` applied as an impulse rather than a force held over a duration.

**No longer ours, since 2026-09-16** - `RocketPool_Update` was read down and
the port follows it ([rocket-visuals.md](../ghidra/functions/psp-pulse-usa/rocket-visuals.md),
"What a rocket hit spends"): the damage and slowdown land on **the craft the
rocket struck and nobody else** (`Rocket_HitCraft`), `blastforce` reaches
every craft but the firer with the linear `(1 - d/blastradius)` falloff
(`Rocket_ApplyBlastForce`), **a wall hit spends nothing on anyone**, and a
rocket that hits nothing is reaped silently at **5.0 s**. The earlier
"full damage everywhere inside `blastradius`" and the ten-second cap were this
project's readings and are gone.

### Three at once, fanned by `spread` - and this one is recovered

`Weapon_FireRocket` (`0x0886e104`) spawns one rocket through the craft's own
matrix, one through it rotated by `+spread`, and one by `-spread`: **three
literal calls to one spawn helper in a single invocation, with no timer between
them.** They leave together and fly a fan. Confidence **88**; the whole path is
on [weapon-fire.md](../ghidra/functions/psp-pulse-usa/weapon-fire.md).

`spread` is the fan's **half-angle in radians**, at confidence 82 - the original
multiplies it by the VFPU constant `2/pi` before `vcos_s`/`vsin_s`, which is
exactly Allegrex's radians-to-quarter-turns conversion and only makes sense one
way round. Its absence from the Missile reads correctly once this is known: a
homing weapon has no use for a launch fan.

**What is still ours here is the axis.** The original builds its rotation
through four `vpfxs`-prefixed lanes and reading the axis back off them was not
attempted; this engine rotates about the craft's up axis, which is what a
lateral spread of forward-firing rockets wants.

**This corrected an earlier reading, and the correction is worth keeping.** The
first pass through the executable found a *different* multi-shot handler -
`0x088675cc`, one projectile per `0.1 s` until a round counter on the craft runs
out - and wrote it up as the Rocket. That would have produced a staggered
stream. It is almost certainly the Cannon, whose `<Stats>` is the only one
authoring `rounds` and `rate`. What caught it was somebody who had played the
game saying the three fly in parallel.

### What a rocket can hit, and what it still cannot do

`oag_race::Mode::has_opponents` is `true` for a single race now that the AI
drives, so a volley can reach seven moving craft as well as track geometry and
the firing craft's own hull at close range.

**What is missing is aiming.** Nothing picks a target: the player connects by
pointing the craft, and an opponent never fires at anybody at all - see
[ai.md](ai.md). The fan is what stands in for aim, which is a reasonable reading
of what a three-rocket spread is *for*, and is worth remembering before anyone
concludes the rockets are inaccurate.

`a_rocket_fired_on_a_real_track_flies_and_detonates` checks the flight half off a
real disc: 221 units over 16 ticks into Talon's Junction's own collision soup,
with the volley's lateral components measured symmetric on the disc's own
`spread`.

### What is not built

**The slowdown mechanic is recovered, and built.** Its law came out of the
PSP executable on 2026-09-06 - `Ship_AddSlowdown` (`0x08848690`) adds a hit's
`slowdown_time` to a timer at `craft+0x2e0` and clamps the running total to
`<Global slowdown_limit>`, which is therefore a **ceiling on seconds of slowdown
outstanding**, not a speed floor; while that timer runs the victim gets no
engine thrust, a zeroed throttle and no lateral grip, and its hover target
height is lowered. `oag_tables::weapons` decodes `slowdown_time` on all six
decoded blocks as of the same day. **The physics half landed the same day
too**: `oag_weapons::slowdown::drain` runs once a tick for the whole field,
ahead of every craft's own step, and `oag_physics::slowdown` holds the timer,
the clamp and the four effects it drives - a craft hit by a mine, rocket,
missile or plasma bolt does slow down. See
[engine.md](../ghidra/functions/psp-pulse-usa/engine.md). `Ship_Damage`'s `weapon_kind`
sub-bucket - nine cases - is unmapped, and the absorb-spark effect its
`source == 2` branch triggers is not reproduced. The visual is a placeholder: an
additive billboard per rocket and a fading one where it goes off, in the engine
flare's own texture, because `Ship Muzzle` (`0x3e2`) and `cannon_flash`
(`0x3eb`) are the original's own weapon effects and neither is built.

## A destroyed craft

A craft in its destroyed sequence (`CraftState::Destroyed`, then `Eliminated` until the
Eliminator puts it back on the line) cannot fire, lay, absorb or hold a trigger, and
every use it had under way is **cancelled, not paused**. Our rule.

- **The gate**: `SimRace::may_use_pickup`, true only while the craft is `Racing`. Every way
  to use a pickup goes through it: the player's press (`Race::spend_pickup`), an
  opponent's decision (`Race::spend_opponent_pickup`) and a held Cannon trigger
  (`Race::advance_cannons`). A mod's own pickup (`Weapon::Extension`, `pickup-fire`,
  `pickup-absorbed`) is raised from the first two and nowhere else, so a mod adding a
  weapon handles nothing itself.
- **The cancel**: `RaceSim::cancel_pickup_use_of_downed_crafts`, first in the weapon step,
  ends a mine or bomb cluster part laid, a Cannon magazine part fired and an armed Quake
  press. A started mine cluster or magazine is the pickup being used, so the pickup is
  spent with it (the craft respawns with the slot empty, no fresh cluster); an armed
  Quake was never fired, so its pickup stays. Nothing resumes after the respawn.
- **A pickup not yet used stays in the slot** for after the respawn
  (`oag_physics::damage::reset` does not clear it); only the trigger is blocked.

The state test holds in every mode with a wreck and on every title; Eliminator is the one
mode where the craft comes back. Before it, the player's fire and absorb presses, and an
opponent under `FireLaw::Ours`, reached the pickup while the craft was blowing up.
Test: `tests::destroyed_fire`. The AI Rocket has no in-progress state to cancel; the
synthetic test track never lets the driver aim, so its fire-positive control is the
Turbo, which passes the same `spend_opponent_pickup` gate.

## Absorbing

`CIRCLE`, and it pays the weapon's own `<Stats absorb>` into the energy pool
through `oag_physics::damage::add`, which clamps at the skill-indexed `<Misc>`
maximum. **The clamp is recovered**: `Ship_SetShield` (`0x0883e6f4`) takes
`min(amount, max)` and floors nothing, so a full pool gains nothing and the
`ShieldBar` cannot overfill.

Absorb works for every weapon, implemented or not, because `absorb` is decoded
for all thirteen - so a pickup this engine cannot fire is still worth
collecting. That is not a design choice; it is what happens when the file
authors one attribute for everything.

**Except in an Eliminator**, where `CIRCLE` pays nothing and spends the held
weapon on a Shield for the Eliminator table's own Shield `time` (1 s) instead
(`Ship_AbsorbHeldPickup`'s mode-8 path, read statically, confidence 80; see
[race-modes.md](race-modes.md#eliminator)). This build refused the press there,
and kept the weapon, until 2026-10-03.

## The refresh timer is a debounce, not a respawn

`<WeaponPad refresh_time>` is `0.55` seconds for every speed class on both
shipped PSP discs, and `elimination_refresh_time` is `0.05`. A craft at racing
speed clears a pad about 9.6 units long in well under half a second, so what the
timer buys is that one crossing is one pickup - not that a collected pad goes
away for a while.

Stamped on **any** hit, including one that grants nothing, because that is what
Pulse's original does: the stamp is unconditional and the grant is not. (2048's
stamp sits inside its slot checks, and HD's is unmeasured; see the next section
for the mode that does not stamp at all.)

## Eliminator and the pads, per title

2026-11-07 (`eliminator-pads`, wired by `pad-nodisarm`). The question: Pulse stamps a pad with
`elimination_refresh_time` in Eliminator, so does the pad grey for that long on
the other titles? **Pulse yes; HD, 2048 and Omega never stamp in Eliminator, so
their pads never disarm.** Ours disarmed them for `elimination_refresh_time`
anyway on those three until it was wired (see "Ours" below).

### The census: every class authors both numbers

Read out of each title's own `handlingstats.xml` (`/data/xml/handlingstats.xml`,
`Data\XML\HandlingStats.xml`); every `<GlobalClass>` (Pulse and HD five, 2048 and
Omega six with `SUPERPHANTOM`) authors the same pair:

| Title | `refresh_time` | `elimination_refresh_time` | Where |
| --- | --- | --- | --- |
| Pulse PSP USA and EU, PS2 EU | 0.55 | 0.05 | `Data.wad`, `WADS2.WAD` |
| Pure PSP USA and EU | 0.55 | not authored | `Data.wad` |
| HD / Fury (PS3, one disc, one file, every update) | 0.75 | 0.15 | `DATA02.PSARC` |
| 2048 (Vita EU and USA, base) | 0.75 | 0.15 | `data.psarc`, byte-identical (4,516 bytes) with Omega's |
| Omega (PS4 EU, base `data00.psarc`; the patch ships no copy) | 0.75 | 0.15 | `Data/xml/handlingstats.xml` |

So **no title lacks `elimination_refresh_time` except Pure, which has no
Eliminator**; `load/global.rs`'s `unwrap_or(refresh_time)` fallback never fires on a
title that can race Eliminator. Fury is the same disc and the same file as HD.

### The mode gate, per title

| Title | The stamp site | What Eliminator does | How known |
| --- | --- | --- | --- |
| Pulse | `WeaponPads_TestCraft` `0x0888727c`, store at `0x088873dc`: `g_game_mode == 8` picks the elimination table | stamps `0.05` | read, and **run**: PPSSPP, 4 stamp hits all `f12 = 0.05` in `g_game_mode 8`; `0.55` in a single race (`g_game_mode 3`) |
| HD / Fury | not located (the `.opd`/TOC resolution hides its readers) | **no stamp** (a grant is inferred from 2048 and Omega, not seen: the run emptied the slot every sample) | **run**: RPCS3, below |
| 2048 | `WeaponPads_TestCraft` `0x8121f860`; `GameMode_IsEliminatorFamily` first | no stamp; grant straight away | read, not run ([`weapon-pads.md`](../ghidra/functions/vita-2048-eu-v104/weapon-pads.md): 85 for the function, 70 for campaign Eliminator events, whose mode word is a CRC and reach the family through the mode object) |
| Omega | `WeaponPads_TestCraft` `0x01304c50`; `g_game_mode == 8 \|\| 0x14` first | no stamp | read ([`weapon-pads.md`](../ghidra/functions/ps4-omega-eu/weapon-pads.md), conf 85) |

In 2048 and Omega the branch that would pick `elimination_refresh_time` tests mode 8
*after* a test that already sent mode 8 to the no-stamp path, so the attribute is
authored, parsed and never used. That is what the HD run below agrees with.

### Pulse: how long a stamped pad shows grey

PPSSPP v1.20.4, Pulse USA, `scripts/psp-weapon-pad-stamp.py` (`menu --race-type 6
--weapons-on` for Eliminator, `--single-race --weapons-on` for the control; nine
weapon pads on the circuit the profile's first Track Select entry gives): break on the
stamp store, read `f12` and the pad, then read the stamped pad's timer (`+0x1a0`) and
colour (`+0x6c`) at each of the player's `Ship_UpdateCraft` hits.

| Mode | Stamped | Timer per frame | Grey frames (`0xff3f3f3f`) |
| --- | --- | --- | --- |
| Eliminator (`g_game_mode` 8) | `0.05` | `0.0500, 0.0333, 0.0166, -0.00005` | **2** (the stamp tick draws the old colour) |
| Single Race (3) | `0.55` | falls by `0.01667` a frame | **32**, then the cycle resumes |

`dt` is `1/60`. Ours (below) greys the stamp tick itself, so it shows **3** and **33**:
one frame more than the original in both, a draw-order detail. Each mode seen on one
boot (the Eliminator store was hit four times, all `0.05`; the Single Race store once).

### HD: the pad is never stamped in Eliminator

RPCS3, HD/Fury EU, Vineta K, `scripts/rpcs3-hd-weapon-pad-poll.py`: it finds every
`WeaponPad_Importer` object (vtable `0x0086a730`, seven on this circuit), and samples at
about 100 Hz, without pausing the game, each pad's refresh timer (`+0x160`), packed colour
(`+0xf0`), eight per-craft distance caches (`+0x184..+0x1a0`) and the player's lap clock
(`ship+0x7014`). The same instrument, the same circuit, two modes:

| Run | Mode | What it did | Stamps seen |
| --- | --- | --- | --- |
| The player drove a lap (one boot, two runs) with its slot emptied, 200 s host, 20 passes within 12 units of a pad | Single Race | pad timer, colour | **12, all `0.75`** |
| Player pinned on a pad 8 s host (about 2.3 game seconds), slot emptied | Single Race | pad timer, colour | **`0.75` at once, then again every 0.73 to 0.83 s** the craft stayed |
| The same, 200 s host, 39 passes within 12 units | Eliminator | pad timer, colour | **0** |
| Player pinned on a pad, 8 s host, slot emptied: four runs on two boots | Eliminator | in the run that kept the whole pad object, the pad's distance cache for the player read `0.0` (inside) for the whole pin | **0 in all four** |

The pad is *tested* in Eliminator (the player's cache is `0.0` while pinned, the other seven
move) and never stamped, and the colour never goes to the cooling grey `0xff3f3f3f`. In a
Single Race the grey lasted 20 to 23 distinct game frames (`dt` 0.0333, so 0.73 to 0.83 s,
about 45 frames at 60 Hz). A stamp elsewhere, or at a threshold below `0.05`, would have
shown: stamps are any rise above `0.05` of the timer between samples, and `0.15`
(`elimination_refresh_time`) is above it. The pin, not the AI, is the proof in both modes: it
puts a craft inside the pad's box on every tick.

**Confidence 75** for "HD does not stamp in Eliminator": five Eliminator runs on two boots (one lap, four pins),
a control that stamps on the same instrument, a mechanism read in 2048 and Omega
(same lineage). It is below 85 because HD's stamp function itself was not found, so the
reason is inherited, not read. Fury is the HD disc.

### Ours

At 60 Hz `Race::tick` subtracts `dt` once per tick and the road draw greys a pad while its
timer is above zero, the stamp tick included. Measured in ticks, not rendered frames (the real
`Race` with a pad under the craft, `refresh` set per row), and the value each title's real
Eliminator load hands it read through `race::load` on the discs: Pulse USA `0.05`, HD `0.15`,
2048 `0.15`, Omega `0.15` (Single Race `0.55`, `0.75`, `0.75`, `0.75`), nine, nine, 61 and eleven
weapon pads:

| `refresh` | grey frames | Where ours takes it |
| --- | --- | --- |
| `0.05` | 3 | Pulse Eliminator (the original: 2) |
| `0.15` | 10 | **HD, 2048, Omega Eliminator (the original: never grey)** |
| `0.55` | 33 | Pulse Single Race (the original: 32) |
| `0.75` | 46 | HD, 2048, Omega Single Race (the original, HD: about 45 at 60 Hz) |

**Wired** (`Weapons::pads_stamp_in_eliminator`, resolved once in `load/global.rs` into the race's
`weapon_pad_refresh`): Pulse keeps `0.05`; HD, Fury, 2048 and Omega carry `0.0` in an Eliminator, so a
pad is never stamped and never greys, and the loader report says so. Every other mode, and Pulse's
Eliminator, is as the table above. Read through `race::load` on the four discs by
`eliminator_pad_stamp_ground_truth` (Pulse `0.05` / `0.55`, the other three `0.0` / `0.75`).

**One grant per crossing, not per tick.** `SimRace::test_weapon_pads` grants on the entry edge
(`weapon_pad_current`), not on containment, so a zero stamp does not hand a pickup every tick a
craft sits inside; a craft that crosses a pad is handed one pickup, and one that leaves and comes
back in a tick is handed another (unit test `an_unstamped_pad_pays_on_every_entry_and_never_once_per_tick`).
What the original gates the grant on, on the no-stamp path, is the swept containment test alone:
2048's `WeaponPads_TestCraft` is `if (hit) goto grant` every tick, behind the slot checks
([`weapon-pads.md`](../ghidra/functions/vita-2048-eu-v104/weapon-pads.md), "What it does on a hit";
Omega the same shape). It is the full slot that stops a second grant, so a craft that empties its
slot (fires or absorbs) while still inside an unstamped pad is handed another there on the next
tick, and ours is not: **the entry edge is chosen, not measured**, shared with every other pad
law here, and the edge is only ever later than the original's. Cross-check (2048 and Omega, the
same function): **ported**.

### The method, to repeat it

```sh
# HD: boot, walk to a race on the grid (RACE TYPE: three Rights for Eliminator, none for a Single Race),
# then, attached to the serve:
OAG_RPCS3_ATTACH=1 uv run --with evdev python3 scripts/rpcs3-hd-weapon-pad-poll.py \
    --out <dir> --seconds 25 --teleport-pad 3 --pin 8 --empty-slot
# Pulse: a race up with weapons on, then
uv run --with websocket-client python3 scripts/psp-weapon-pad-stamp.py --port <p> --pad 8 --hits 3 --frames 40
```

**The player's pickup slot is emptied** (`*(ship + 0x5edc) + 0x204`, `-1` is empty) because Pulse's
`Ship_TestWeaponPads` asks the pad only with an empty slot and 2048's checks sit before its stamp; the
first attempts pinned a craft that held a weapon, all in Eliminator, which says nothing either way
about HD's slot gate. The game also moves a pinned
craft back to the grid a few game seconds after the pin ends (the respawn), which is why the
pin is short.

## What is not built

- **One of the thirteen weapons**, now that the Cannon, the Quake and the
  LeachBeam have all joined the built set - see
  [cannon-quake-leachbeam.md](../ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md).
  The LeachBeam's beam is a resolved link to whatever the Missile's own
  lock-on already picked, drained continuously while connected; its two rate
  functions (`LeachBeam_DrainRate`, `LeachBeam_RepairRate`) and its
  health/shield consumers (`Ship_ApplyPendingWeaponDamage`,
  `Ship_ApplyPendingWeaponRepair`) were read and wired 2026-09-08 - see "Only
  what has an effect is handed out" above. The Repulser
  remains the one weapon needing a genuine craft-state field, and is
  deferred as Eliminator-only regardless.
- ~~**The Cannon's per-class base speed, `func_0x00060af4` (`0x08864af4`).**
  `Cannon_Init` adds it to the firing craft's own current speed and the
  Cannon's `<Stats>` authors no speed at all for it to be read off the disc
  instead, so this build invents a value - see `oag_gameplay::
  projectile::cannon::BASE_SPEED_KMH`'s own doc comment, chosen and given no
  confidence score.~~ **Read 2026-09-09 and re-verified 2026-09-15**: it is
  `Cannon_BaseSpeedKmh`, three instructions returning a flat `500.0` km/h
  that never reads its class argument, so there is no per-class table to
  recover - `BASE_SPEED_KMH` is `500.0` at confidence 90. See
  [cannon-quake-leachbeam.md](../ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md#func_0x00060af4-decompiled-it-is-not-per-class-it-is-a-flat-5000).
- **What a Cannon round's collision does beyond direct damage.** No
  `Cannon_HitCraft`-style function was located, so this build gives it the
  same floor-following flight and wall/craft detonation every other unread
  projectile weapon here gets as a placeholder, and applies
  `damage_per_bullet` to whatever it struck directly with no splash - the
  schema's own shape, since the Cannon authors neither `blastforce` nor
  `blastradius`.
- **The Plasma's `charge_time` is dead data, and the wind-up it looks like it
  describes is real anyway.** Both closed 2026-09-09, and they are separate
  facts. The weapon *does* wind up before it fires - one second, held on the
  firing craft's nose, from `Plasma_Init`'s `+0x4c`/`+0x50` and the pool
  walker `Plasmas_Update` (`0x0886b490`) that spends them - so the from-play
  report was right and the earlier read had followed the wrong four functions.
  But the duration is a hardcoded `1.0f` in `.rodata` (`0x08a7c098`), not the
  `charge_time="3"` the file authors: a sweep of all 69 functions that reach
  the weapon-stats table finds **zero** accesses at `charge_time`'s `+0x9c`
  against fourteen at the `venomspeed` control offset, and **Pure hard-codes
  the same second in the same two stores**. The attribute earns no field in
  `oag_tables::weapons::PlasmaStats` for the usual reason, and this build now
  holds the shot for `oag_weapons::projectile::plasma::CHARGE_SECONDS`. See
  [plasma.md](../ghidra/functions/psp-pulse-usa/plasma.md#the-charge-is-real-and-it-is-not-charge_time).
- **The Bomb's `damageradius`.** Authored, the only second radius any weapon
  has, and no consumer found - so it is decoded nowhere and spent nowhere. See
  `oag_tables::weapons::BombStats`.
- ~~**A mine or a bomb draws nothing.**~~ **Closed.** `Pulse_Mine.vex` and
  `Pulse_Bomb.vex` both draw at their landed pose (`mine.md`'s 2026-09-05
  section), and as of 2026-09-23 the Bomb's own detonation draws too -
  `explosion_hemisphere.vex` and `Bomb_Shockwave.vex` on their own render
  pool (`oag_raceplay::bomb_blast`) plus `WO_BOMB_SMOKERING`, off
  `Bomb_Detonate`/`BombBlast_Update`. See
  [mine.md](../ghidra/functions/psp-pulse-usa/mine.md#2026-09-23-the-blasts-own-per-tick-animator-read).
  The recovered shockwave alpha fade is not wired - see that section's own
  hedge - and the Mine's own detonation still plays only `WO_MINE_EXPLO`
  with no accompanying `.vex` model, which is a smaller gap than the Bomb's
  own used to be.
- **The pad's ready-to-collect colour cycle.** `WeaponPad_UpdateRefreshTimer`
  (`0x0892c034`) packs a grey into `pad+0x6c` while cooling down and cross-fades
  a small colour table once it is collectable. Observed, not implemented, so a
  spent pad looks the same as a fresh one.
- **`SubWeapon` is not a second weapon.** It is the text line under the icon: the Cannon's
  rounds left or a running Autopilot's seconds left (read 2026-10-26,
  [sub-weapon.md](../ghidra/functions/psp-pulse-usa/sub-weapon.md)), drawn through
  `oag_hud::SubWeapon`. The inventory is one slot.
- **The `front`/`back` odds columns**, which need race positions, which need
  opponents that move.
## The determinism gate, and the hole that used to be here

**The simulation is deterministic.** Nothing here reads a wall clock, OS entropy
or a `HashMap` iteration order; every draw goes through the seeded `World::rng`,
so the same seed and the same inputs give the same race. That part of
[the rules](../architecture/determinism.md) always held.

**What did not hold, until 2026-08-11, is that the gate could see it.** The
committed hash covered `ShipState` and the tick alone
(`oag_physics::probe::hash_state`), and three pieces of this feature's state sat
outside it: the per-pad refresh timers on `Race`, the inventory on
`oag_gameplay::Ship`, and the generator's own position, which nothing had ever
hashed.

That was sharper than "an uncovered field". A pad's refresh timer decides whether
`pickup::draw` is called, and `draw` consumes `World::rng` - so **a refresh timer
one tick out shifted the whole generator stream from there on, changing every
later draw in the race, and the gate reported green.**

### What covers it now

Two halves, and neither needs a disc, so both run on all three CI platforms:

| Half | Covered by | Guarded by |
| --- | --- | --- |
| The whole `World` - ships, inventory, projectiles, lap state, RNG position | `oag_gameplay::hash::hash_world` | committed constants in `crates/gameplay/tests/determinism.rs` |
| The pad timers and distance caches, which live on `Race` | `oag_raceplay::Race::state_hash` | `a_pad_refresh_timer_one_tick_out_moves_the_race_hash` and its neighbours, in `race.rs`'s own `#[cfg(test)]` block |

The split is not tidiness: `Race` normally needs a disc, so its constants could
only live in an `#[ignore]`d test. What makes the pad half coverable is that
`race_with_weapon_pads` builds a `Race` from synthetic pads with no disc at all.
**Nothing here is left to `just test-data`.**

**The fields stayed where they were**, which is what this page previously said
the fix should be: `oag-physics` depends on nothing but `oag-core` and cannot
name a `Weapon`, and pad timers belong to the track rather than to a craft. The
hash widened around them instead.

Every struct `hash_world` touches is destructured **exhaustively, with no `..`
rest pattern**, the same mechanism `probe::hash_state` uses - so a new field on
`World`, `Ship`, `Held`, `Projectile` or `RaceState` stops that file compiling
rather than being silently left out.

### Still open

A **snapshot-based replay** still cannot restore a single race, because the pad
state is not in the world snapshot even though it is now in the hash. Moving it
would be the replay's change to make, with its own reason, rather than a side
effect of this one.

## See also

- [race modes](race-modes.md) - what a single race is, and what it does without
- [weapon stats](../formats/weapon-stats.md) - the table and its schema
- [pads](../formats/pads.md) - the geometry and the trigger volumes
- [the pad runtime](../ghidra/functions/psp-pulse-usa/pads.md) - the trigger
- [shield](../ghidra/functions/psp-pulse-usa/shield.md) - the pool absorb pays
- [the HUD](../ui/hud.md) - the widgets

**Eliminator reads `elimination_refresh_time` on Pulse (since 2026-09-08):** `crates/raceplay/src/load/global.rs` uses the shorter figure (`0.05` against `0.55`) in that mode only; HD, Fury, 2048 and Omega never stamp a pad in Eliminator (see "Eliminator and the pads, per title").
