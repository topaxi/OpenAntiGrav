# The prototypes' authored weapon attributes: what the executable does with them

2026-12-12 (`2048-prototype-abilities`). WipEout 2048 EU v1.04 `eboot.elf` (image base
`0x81000000`) and, for the check, Omega's base `eboot.bin`, static, headless Ghidra. No frame or
memory of either original was read live. Implemented by `oag_tables::handling::Weapons`,
`oag_weapons::armament::CraftArmament` and `oag_raceplay`'s `weapons::regeneration`.

`<BespokeStats><Weapons>` and `<BespokeStats><Misc>` are read by `Handling_ReadWeapons`
(`0x811abe80`) and `Handling_ReadBespokeMisc` (`0x811ab9aa`) into the handling record, whose
constructor `Handling_InitDefaults` (`0x811ab7e0`) fixes what an absent attribute means.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x811ab7e0` | `Handling_InitDefaults` | 70 |
| `0x811ab9aa` | `Handling_ReadBespokeMisc` | 75 |
| `0x813ebca0` | `Craft_CanAbsorb` | 80 |
| `0x811bd074` | `Craft_GetShield` | 75 |
| `0x811bd0c2` | `Craft_AddShield` | 80 |
| `0x812cb4da` | `Craft_Update` | 65 |
| `0x811d134a` | `Craft_AddWeaponSlowdown` | 85 |
| `0x811bced4` | `Craft_ApplyBlastPush` | 85 |
| `0x812af5e8` | `Craft_AttachInput` | 78 |
| `0x811cece0` | `Craft_UpdateAirbrakes` | 84 |
| `0x811cf35a` | `Craft_UpdateBrake` | 80 |
| `0x811cf532` | `Craft_UpdateEngine` | 82 |

## The handling offsets

`Handling_ReadWeapons` stores, and the constructor defaults:

| Attribute | Offset | Default | Consumer |
| --- | --- | --- | --- |
| `lockon_speed_multiplier` | `+0x480` | read, unwired | `0x81271e94` (HUD), `0x8127ebde` |
| `can_absorb` | `+0x484` (byte) | `1` | `Craft_CanAbsorb`, below |
| `cant_be_locked_on` | `+0x48c` (byte) | `0` | not read here |
| `absorb_boost_amount` | `+0x490` | `0` | `Craft_AbsorbHeldWeapon`, not authored by any craft read |
| `weapon_slow_down_multiplier` | `+0x498` | `1.0` | `0x811d134a`, below |
| `weapon_blast_force_multiplier` | `+0x49c` | `1.0` | `0x811bced4`, below |
| `gift_cannon_time` | `+0x4c0` | `0` | [gift-cannon.md](gift-cannon.md) |
| `weapon_damage_multiplier` | `+0x4c4` | `1.0` | the eleven hit sites, below |
| `<Misc regenerate_health>` | `+0x47c` | `0` | `Craft_Update`, below |

**The handover named `+0x494` as a consumer to read; it is not authored by these two readers.**
`+0x494` (default `0`) is read by the same `Craft_Update` in a different arm and subtracts
`value * dt` from the shield (disassembly `0x812cbde8`, `vmls`), gated on two floats of an object
at `craft[0x1590] + 0x44`. It is `airbrakes_drain_energy_amount` (`<Class>` reader `0x811ad9d6`, store at `+0x494`,
confidence 75), so that arm is the airbrake's shield drain, a different law from the prototypes'.

## `can_absorb` (confidence 85)

`Craft_CanAbsorb` (`0x813ebca0`, vtable slot `+0x48` of the craft class at `0x81516618`, five
data references at `0x81516660`, `0x81516774`, `0x81516854`, `0x8151696c`, `0x81516a4c`):

```c
bool Craft_CanAbsorb(craft) { return craft->mode_allows_absorb /* +0x7540 */ && handling->can_absorb /* +0x484 */; }
```

`+0x7540` is copied from the game-mode object's byte `+0x440` by the craft constructors
(`0x812c5628`, `0x812c5658`) and zeroed in the subclass at `0x812c7678`. The only caller of the
slot is `Craft_AbsorbHeldWeapon` (`0x812d0000`, `(**(craft->vtable + 0x48))(craft)`, found by a scan
for `ldr r,[r,#0x48]; blx` over the whole executable: fifteen hits, of which this function is the one in the craft code; the others are UI and allocator classes). When it answers
`0`, with a weapon held:

- the held weapon is still **spent** (`FUN_8120f7ee`), a held Turbo or Autopilot is still cut
  (`FUN_8120fb02`, `FUN_8120fb2c`), a Cannon's rounds are zeroed and the counter drops;
- **every `Craft_AddShield` (`0x811bd0c2`) of the figure table is skipped** (each case guards
  `!refused`), so the pool gains nothing;
- the absorb feedback (`FUN_81252f2e`) is skipped too.

Ours: `CraftArmament::can_absorb`; `Race::spend_pickup` and `RaceSim::absorb_opponent_pickup`
take the weapon and skip the pool and the feedback. The HUD's Absorb pill still prints the
figure (not read in the original either way). `Craft_AbsorbHeldWeapon` has no Eliminator arm (its only mode tests are
`FUN_81001982` and the hull's `+0x8c -> +0x1f` byte), so a refusal pays nothing in every mode, and
ours' `Race::eliminator_absorb` (a Pulse-measured law that arms a one-second Shield instead of paying
energy; 2048's own Eliminator absorb is the shared table) takes the weapon and arms nothing for a
refused craft.

## `weapon_damage_multiplier` (confidence 85)

Read at eleven hit sites, always the **firer's** handling (`firer craft + 0x5640 -> +0x80 -> +0x4c4`)
multiplied into the victim's damage accumulator `victim + 0xf4`, with the weapon's kind in
`victim + 0x128` (`0` Rocket, `1` Missile, `2` Plasma, `3` Cannon, `4` Mine, `5` Quake, `6` Bomb,
`7` LeachBeam, the order of [xp-award.md](xp-award.md)):

| Kind | Site |
| --- | --- |
| Rocket `0` | `0x81206a9e` |
| Missile `1` | `0x811f9492`, `0x811fa084` |
| Plasma `2` | `0x811fe9b8`, `0x811ff308` |
| Cannon `3` | `0x811e062c`, `0x811e126a` (gifted or not: `+0xb4` / `+0xdc`, both scaled) |
| Mine `4` | `0x811f43a2` |
| Quake `5` | `0x812cb0c4` (passed as the call's argument) |
| Bomb `6` | `0x811db7f6` |
| LeachBeam `7` | `0x811edc8e`, `0x811ee7ba` (the victim's drain only) |

**Every one of the twenty crafts authors it**, not only the prototypes the earlier table listed:
per team, Fighter / Agility / Speed / Prototype: AG Systems `0.85 0.8 0.8 0.8`, Auricom
`0.95 0.9 0.85 0.95`, Feisar `0.9 0.85 0.8 0.8`, Piranha `0.95 0.9 0.85 0.85`, Qirex
`1 0.95 0.9 1`. Omega's files are the same byte for byte
(`two_title_2048_sources_ground_truth::rocket_and_mine_counts_per_craft`, disc-backed).
The hit sites do not scale the slowdown (`victim + 0x120`); the victim's own multiplier does, below.

Ours: `oag_weapons::Craft::damage_multiplier`, read from the owner in
`projectile::blast::apply_impacts` (Rocket, Missile, Plasma, Shuriken, Mine and Bomb blasts, direct
hits included), `cannon::apply_impact`, `Quake::apply_hits` and the LeachBeam drain. **Not scaled:**
the Detonator's track mines and bombs (no craft fires them), the Repulser (not a 2048 weapon).
The firer's multiplier scales neither the slowdown nor the blast push, as in the original.

## `regenerate_health` (confidence 75)

`Handling_ReadBespokeMisc` stores it at `+0x47c`, **and stores `0` instead when
`GameMode_IsZoneFamily` (`0x810018d4`, modes Zone, Nitro Battle, Detonator and their
multiplayer twins `0x15`) holds**; for any other mode it also consults session flags (the
`FUN_812b5890` pack tests) that were not read.

`Craft_Update` (`0x812cb4da`), for controller kinds `0` and `2` (a person's and a local AI's craft;
`craft + 0x58dc`), each tick:

```c
if (game_state_0x1a == 0) {                    // DAT_8153fc5a, the race's Damage option off
    shield = max(shield + 10.0 * dt, 20.0);    // the damage-off recovery (vmla at 0x812cb5f2)
} else if (handling->regen /* +0x47c */ > 0) {
    shield = min(shield + regen * dt, max_shield);   // Craft_GetShield, then Ship_SetShield 0x811bb524
}
```

(Caveat: that `DAT_8153fc5a` is the Damage option is inferred from the shape of the law, the
10 a second floor-20 recovery matching Pulse's damage-off law, and was not traced to the menu.)
`DAT_8153fc5a` is the byte at `0x8153fc40 + 0x1a`, written by `0x810b7f5c` from the race launch
record's byte `+0xe8` through the session object at `0x818bbf88`: the race's **Damage** option.
The disc's `<Misc>` shield is a pool where more is better (`Craft_AddShield` is what an absorb
calls), so `regenerate_health="1.0"` on Auricom's prototype is **one shield point a second** with
Damage on.

## The damage-off recovery (confidence 80)

The first arm above, disassembly `0x812cb5da` to `0x812cb604` (`vmov` of `10.0` and `20.0`, then
`vmla.f32`): `shield = max(shield + 10 * dt, 20)`, handed to `Ship_SetShield`, which clamps it to the
pool. A craft above 20 keeps climbing to the maximum; one below is raised to 20 in the same tick.
Pulse's measured law has the same shape at 4 a second.

**Omega: checked, differs by circuit (confidence 95, static).** Its v1.07 executable has two ship classes, each with its
own update, and each reads the Damage byte at `0x02012732`:

| Ship class | Update | Adds a second | Floor | Built by |
| --- | --- | --- | --- | --- |
| HD's (`vtable 0x0197db90`) | `0x01304ab0` | **`4.0`** (`0x01305997`) | `20.0` (`0x013059a6`) | the HD race managers (calls at `0x012981f7`, `0x012abdba`, `0x012ace69`) |
| 2048's (`vtable 0x01996d88`) | `0x017b1850` | **`10.0`** (`0x017b2124`) | `20.0` (`0x017b2130`) | the `GameMode_*` classes, `GameMode_SpeedLapRace` among them |

So an Omega Time Trial or Speed Lap recovers `4` a second on an HD or Fury circuit and `10` on a 2048 one. Both kinds have
damage off there: modes 5, 7 and 10 (mask `0x4a0`; Time Trial `5`, Speed Lap `10`, and `7` has no name in HD's mode
table) clear the byte at `0x014165bc`, and a 2048 mode clears it when its kind is `3`
(`0x015c7453`), which `GameMode_SpeedLapRace`'s factory writes (`0x015e410b`).
**HD against Omega's HD ship: the same figures** (`4`/`20`), though HD's own executable is not read here and keeps Pulse's
by inheritance. **2048 against Omega's 2048 ship: the same figures** (`10`/`20`).

Ours: `oag_title::RaceDefaults::damage_off_recovery` picks a circuit's figures, from its
`CircuitLineage::damage_off_recovery` where the family has its own (Omega's `Environments2048`: `10`/`20`), else from
`CraftLaws::damage_off_recovery` (2048 `10`/`20`; Omega's HD circuits, Pulse, Pure and HD `4`/`20`), and it reaches
`oag_physics::DamageRules::recovery`. Which modes have damage off is
unchanged: ours takes Time Trial and Speed Lap (Pulse's law). **Open:** 2048's per-mode default of the
Damage byte (launch record `+0xe8`) is unread. Tests: `prototype_abilities::a_damage_off_craft_recovers_at_the_titles_rate_and_floor`,
`prototype_laws_ground_truth` (2048, and Omega on one circuit of each family) and
`each_circuit_family_recovers_as_its_own_ship_does`.

## The engine amount (the Feisar prototype, confidence 85)

`0x811cf69c`, inside the craft engine update. With handling `+0x46c > 0`:

```c
cooldown /* +0x5e4 */ = max(cooldown - dt, 0);
half = trunc(cap /* +0x474 */ * 0.5);
amount = stats->engine_amount /* +0x28 */ + (count /* +0x5e0 */ - half) * handling->step /* +0x470 */;
```

The amount then goes through the ordinary thrust law (air blend and `0.2`, the acceleration cap). The
handling reader (`0x811ad9d6`) sets `+0x46c = speed_pad_increase_engine_amount_range * 0.001`, `+0x474`
to `number_of_pads_for_engine_amount` and `+0x470 = 2 * (+0x46c) / cap`. Feisar's prototype authors 250
over 10 pads, so the offset runs from `-0.25` at no pads through `0` at 5 to `+0.25` at 10, against a
Venom engine amount of `0.382` (the `<Engine amount>` reader `0x811ac64e` scales by `0.001` too). The count itself (who counts, what takes it back) is on
[proto-hud.md](proto-hud.md), "What drives the meter".

Ours: the count is `oag_gameplay::pad_meter::PadMeter` on the `Ship` (simulation state, hashed once it has
moved), and `Ship::driven_handling` applies the offset at the player's and the field's physics steps. The
This project's driver plans at the amount its count gives and steers for pads
([ai.md](../../../gameplay/ai.md#a-craft-with-a-pad-meter)). On 2048's Feisar prototype, Venom, full throttle from the
grid on Altima, 2 s after GO: 45 units/s at no pads, 104 at 5, 138 at 10 (2026-12-22). The autopilot on Queens Mall crosses the first lap line after 4782 ticks,
slow until it has collected pads.

No other craft has a meter: of every handling file read (2048 native and guest, Omega both rosters, HD,
Pulse PSP and PS2, Pure's base eight), only `Feisar2048\4` authors `<SpeedPad>`, on 2048 and Omega.
Pure's DLC teams and Pulse PSP's packs were not read (2026-12-22).

The cue per counted pad is on [pad-sounds.md](pad-sounds.md), "The prototype's pad".

Ours: `RaceSim::tick_regeneration`, clamped by `oag_physics::damage::add`, only with Damage on,
only for a craft in `Racing`, not in Zone or Detonator. **Chosen, not measured:** the craft-state
gate (the original's arm sits before its craft-state switch; a destroyed craft's pool is not
raised in ours) and the omission of the session-flag tests above.

## `weapon_slow_down_multiplier` and `weapon_blast_force_multiplier` (confidence 85)

Both are read from the **victim's** handling, on the way out of the pending-damage record
(`craft + 0x557c`). Read with `llvm-objdump` where it matters; neither offset fits a `vldr`
immediate (limit `1020`), so each is built with `movw` and an immediate-offset scan for a float
load finds nothing.

- **Slowdown.** The craft update (`0x812cb4da`) calls `0x812cb0c4` each tick; after the
  Quake's own block, any `victim + 0x120 > 0` (every weapon's hit sites write it) goes to
  `0x811d134a`, which adds `+0x120 * +0x498` (`vmla.f32`, `0x811d1370`) to the slowdown timer
  `craft[0x1590] + 0x5a0` and clamps it to the weapon table's ceiling. The word is skipped when
  the record's flag `+0x1f4 & 0x10` (the Shield) is set, and zeroed either way.
- **Blast push.** `0x811bced4` (called by `0x811bd58a` right after `Pilot_ApplyPendingHit`,
  `0x811bd214`) turns the record's push vector `+0x110` into an impulse on the hull body
  (`0x811d3164`). It runs only when the multiplier is above zero (`vcgt.f32 d0,d20,#0`,
  `0x811bcf42`) and the Shield flag is clear, and it multiplies the pushed vector by it
  (`vmul.f32 q0,q0,d2[0]` at `0x811bd01a`, `d2` moved from `d20` the instruction before;
  Ghidra's decompiler and listing print `d0[0]` and lose the multiply). The record's `+0x110`
  is zeroed in every arm.

`0x812ccb82` (vtable slot `+0x30`, the address an earlier read named) is the damage apply and
reads neither.

Ours: `CraftArmament::{slow_down_multiplier, blast_force_multiplier}`, `oag_weapons::Craft`,
applied by `slowdown::drain` (the one place a hit's time reaches the timer) and at the three
blast push sites (`blast::{post_impulse, immediate_impulse}`, the Detonator's two). Auricom's
prototype authors `0` for both, so it takes neither; every other craft authors neither, `1`.
The push sites scale what `oag_physics::wall::post_blast_impulse` posts rather than the
accumulated vector, which is the same product. Tests: `slowdown::tests`,
`blast::tests`, and the census in `two_title_2048_sources_ground_truth.rs`.

## `auto_airbrakes` and `auto_thrust`: a person's input, not a craft force

2026-12-22 (`auto-airbrakes-2048`), static, Ghidra plus an `llvm-objdump` of the Thumb text; no live
read. **The law: confidence 84** (the ceiling for static reading), read independently in Omega 1.07.
Wired for 2048 and Omega, see "In this engine" below.

Both attributes edit the **player's control record** while the pad is read. No craft force knows about
them: what they produce goes down the path of a held trigger.

### Who authors them

**Craft `2` (Agility) of all five teams authors `auto_airbrakes="10"` as well as the AG Systems and
Piranha prototypes: seven files, not two.** `auto_thrust="true"` is on Piranha's prototype alone. Omega
ships the same seven and one. They are the only ones among the 59 handling files of 2048's base archive
(the v1.04 patch and the EU DLC archives ship no handling file), and none authors `disable_airbrakes` or
`airbrakes_drain_energy_amount`. HD/Fury's 02.51
executable does not contain the string `auto_airbrakes`. Neither attribute is a menu option: the only
reference to each string is the handling reader, and the pilot assist is separate code on separate
bytes ([pilot-assist.md](pilot-assist.md)).

### The fields

| Attribute | Handling offset | Type, default | Written | Read |
| --- | --- | --- | --- | --- |
| `<Airbrakes auto_airbrakes>` | `+0x488` | float, a **percentage** clamped to `0..100`; default `0` (`0x811ab89a`) | `0x811ad9d6` (offset built at `0x811ae21c`) | once, at spawn: `0x812af734` |
| `<Misc auto_thrust>` | `+0x486` | byte; default `0` (`0x811ab7ee`) | `Handling_ReadBespokeMisc` (`0x811aba84`) | `0x811b39b6` (the input), `0x812cd440`, `0x812cd632` (engine sound state) |
| `<Airbrakes disable_airbrakes>` | `+0x487` | byte; default `0` | `0x811ae1a4` | once, at spawn: `0x812af716` |

`Craft_AttachInput` (`0x812af5e8`, called by `GameModeBase_SpawnCraft`) copies two of them into the
`PlayerInput` object **only for a person's craft** (controller kind `craft+0x58dc == 0`):

```c
input[0x9a] = (event->flags_0x1a0 & 2) || handling->disable_airbrakes;
input[0x9c] = handling->auto_airbrakes;          // 10.0
```

A kind `2` craft gets `"AI input %d"` and any other `"NULL input"`; neither has the fields filled.

### The law, in `PlayerInput_Update` (`0x811b3072`)

Each update, after the stick has been shaped into the steer (`record+0x00`):

```c
thrust = axis(thrust_button);                                   // 0x811b39a4
if (handling->auto_thrust) thrust = 1.0;                        // 0x811b39bc
left  = axis(left_airbrake);  right = axis(right_airbrake);     // 0x811b41a0 or 0x811b38da
if (input[0x9a]) left = right = 0;                              // 0x811b3a10
if (input[0x9c] > 0 && left == 0 && right == 0) {               // 0x811b3a22 .. 0x811b3a3e
    v = input[0x9c] * 0.01 * stick_x;                           // 0x811b3a52, 0x811b3a5e
    if (stick_x < 0) left = -v; else right = v;                 // 0x811b3a64, 0x811b3a6a
}
record.thrust = min(thrust * 100 / thrust_sensitivity,   1) * 100;   // +0x04
record.left   = min(left   * 100 / airbrake_sensitivity, 1) * 100;   // +0x08
record.right  = min(right  * 100 / airbrake_sensitivity, 1) * 100;   // +0x0c
```

- **Trigger: the stick alone.** No threshold, speed, yaw rate, wall or racing line. The side is the
  side being steered to, and the amount is proportional.
- **`stick_x` is the raw axis in `-1..1`, before the `0.1` deadzone** (`s18`; the steer is computed from
  it separately). The d-pad writes `+-100` straight into the steer (`0x811b3454`, `0x811b353c`) and
  leaves `s18` alone, so **steering on the d-pad gets no automatic airbrake**.
- **`airbrake_sensitivity` defaults to `100` and `thrust_sensitivity` to `30`** in both control presets
  (`0x811a16aa` to `0x811a173e`; live copy at `0x818a5008 + player * 0x144`, `+0x98` and `+0x94`). So
  `10` means **a tenth of an airbrake at full stick**. The "Airbrake Sensitivity" option scales the
  automatic one like a held one.
- **It never adds to a held airbrake.** Any press on either side, the opposite one included, switches it
  off for that update. The brake (both sides) therefore works as usual, and the automatic one can never
  brake: `Craft_UpdateBrake` (`0x811cf35a`) needs both sides above zero.
- With airbrakes disabled by `+0x9a`, the automatic one still acts: the test runs after the zeroing.

`auto_thrust` is **full thrust in every update**, whatever the button does. Letting go or braking does
not cut it. What still does acts later, on the record: the craft flags in the update at `0x811cf9ca`
(`+0x264` bit `0x2`: thrust `0`, both airbrakes `100`; bit `0x800`: thrust `0`).

### Downstream it is an ordinary airbrake

The craft reads the record through `craft+0x8c` (set from the input at `+0x44`, or from the autopilot's
record at `+0x48` while that flies, so neither ability acts then). Order in the craft update:
`Craft_UpdateEngine` (`0x811cffc4`), `Craft_UpdateBrake` (`0x811cffe8`, not in the Zone family),
`Craft_UpdateAirbrakes` (`0x811cfff2`), `0x811cea0e`, `0x811ce8e4`.

`Craft_UpdateAirbrakes` (`0x811cece0`) is HD's: slide, lateral force, yaw and the slidegrip loss all
scale with the ramped value, so a tenth of an input pulls and slides about a tenth as much. **Its ramp
does not stop at its target:**

```c
if (input > state) state += gain * dt; else if (input < state) state -= falloff * dt;
state = clamp(state, 0, 100);        // 0x811cedb0 .. 0x811ceea2, falling arms 0x811cf24a, 0x811cf274
```

A digital button never shows this, a target of `10` does: the state hunts around it. With the authored
`gain 900`, `falloff 500` the arithmetic gives a mean of `12.5` (range `1.7` to `23.3`) at 60 updates a
second and `14.4` (`0` to `30`) at 30. Ours (`oag_physics::controls::ramp`) stops at the target and holds
`10.0`. Which update rate 2048 runs at was not read here.

### Start boost, flaps, sound, HUD, AI

- **Start boost (inferred, 65).** `Craft_UpdateEngine` latches the first update with thrust above zero
  (`+0x594`, one-update edge `+0x595`), which `Race_UpdateLaunchGrade` grades. With `auto_thrust` that is
  the first update the engine runs, the case of a button held through the countdown. The latch and grader
  are read; that this lands in 2048's stall window is taken from Pulse's
  [launch boost](../../../physics/launch-boost.md).
- **Flaps: drawn.** `+0x598`/`+0x59c` ramp to the same record at `<AirbrakeGraphics>`' rates, and do stop
  at the target. The drawn flap takes them times `0.01` (reader at `0x81268664`), so a tenth of travel.
- **Flap cue: none.** It is posted off the pad's pressed mask ([gearbox.md](gearbox.md), "The flap cues").
- **Engine sound.** The craft update sets its throttle field (`+0x767c`) to `100` for a craft with
  `auto_thrust` (`0x812cd440`); that instruction tests no controller kind.
- **HUD.** The whole-image scan for `+0x486` and `+0x488` finds no HUD reader. What a thrust or airbrake
  gauge would read was not followed.
- **AI: no.** An AI craft never gets `+0x9c`, and nothing in the AI reads `+0x486` or `+0x488`. In the
  original an AI's thrust and airbrakes are the driver's own.

### What it is worth on Piranha's prototype

**It does not repair the craft's steering.** This engine, `time_trial`, VENOM, Altima, full thrust, then
full right stick from tick 301 with the right airbrake at `0`, `0.1` (what the ability gives) and `1`.
Heading change in degrees after 45 ticks (2026-12-22, `--input-script` and `--trace-out`):

| Craft | Stick alone | Stick + `0.1` | Stick + full airbrake |
| --- | --- | --- | --- |
| Piranha `4` (Turning `0.10`) | 2.3 | 3.8 | 17.9 |
| Piranha `1` (Turning `0.76`) | 17.2 | 18.2 (not authored there) | 27.1 |
| Piranha `2` (Turning `1.36`) | 30.8 | 31.8 | 40.6 |

The craft leaves the line faster than `1` (34.5 against 21.1 units/s at tick 301), so rows compare only
along themselves. A full airbrake turns the prototype as far as the stick turns craft `1`: it is flown on
its airbrakes. Reading the attribute alone is therefore not expected to make this project's driver
finish on it; a driver that turns with the airbrakes is.

### In this engine

Wired 2026-12-22 (`oag_gameplay::controls::with_craft_abilities`, called by `RaceSim::player_controls` on the
controls of a person's own input). Every seat a person flies gets them, in split screen and in a network
race on the server and each client; a craft flown for its person (the Autopilot, a demo, after the finish)
and every AI craft get neither, as in the original. The finish cap, the Disruptor and the countdown's
thrust gate act after it.

- **Every device counts as the stick: chosen, not measured.** The original gives the d-pad nothing. Here
  the ability reads the steer the input snapshot carries, so a keyboard or d-pad gets the full `10`, and the
  stick's own deadzone applies. Nobody flies a craft without its ability because of a controller.
- **The airbrake holds `10.0`** where the original's hunts around it ("Downstream it is an ordinary
  airbrake"): `oag_physics::controls::ramp` stops at its target. The original's mean is a little higher
  (`12.5` at 60 updates a second), so ours turns slightly less.
- **`auto_thrust` stalls every start.** Thrust lands on the first tick after the countdown and this engine's
  launch grader calls that a stall (multiplier `1.2`, against `1.4` for no boost and `1.7` for a perfect
  start), as it does for a button held through the countdown. The person cannot avoid it. In the original
  this is inferred (65), not watched.
- **A mixed 2048 and HD room has none of the seven**: its roster is the HD packs' craft
  (`oag_2048::cross_play::RULES`).
- A replay of one of the seven recorded before this change plays differently.

Before and after on 2048's files, `time_trial`, VENOM, Altima, the setup of the table below. Heading change
45 ticks into full stick, and the thrust and speed 60 ticks after the button is let go:

| Craft | Turn before | Turn after | Thrust, speed released before | After |
| --- | --- | --- | --- | --- |
| Piranha `4` | 2.26 | 3.83 | 0, 26.4 | 100, 119.0 |
| AG Systems `4` | 37.50 | 39.09 | 0, 29.0 | identical |
| Piranha `2` | 30.84 | 31.83 | 0, 16.3 | identical |
| Piranha `1` (authors neither) | 17.21 | identical trace | 0, 16.3 | identical trace |

Tests: `controls::tests`, `tests::autopilot`, `prototype_laws_ground_truth` and the census in
`two_title_2048_sources_ground_truth` (seven and one, on both titles).

### Unread

- **The update rate, and so the size of the hunting.** Live: Vita3K, any craft `2`, stick held full right;
  read `*(craft+0x5640) + 0x588` (right state) every frame beside `+0x598 + 4` (the flap, which should sit
  at `10.0`), and the update's `dt`, which `Craft_UpdateAirbrakes` takes in `s0`.
- **Whether a resting stick reads exactly `0`.** The deadzone is not applied to `stick_x`, so any drift the
  pad layer (`0x8122cf90`, axis `0x13`) lets through would start the hunting.
- **`<NewBrake>`.** The craft swaps its `<Airbrake>` block for this one (class `+0xa8`) when
  `craft+0x73fd` is set, `craft+0x5578` is clear and the control map's `+0x90` is `1` (the scheme with one
  brake button).
  On Piranha's prototype that halves `amount` (`4` for `8`) and keeps `turn` at `9`. What sets the two
  bytes was not followed.

### This project's driver on them

This project's driver flying each as the one prototype in a field of seven at VENOM (27 circuits,
seeds 0 and 1; 2026-12-22): Piranha's is unfinished at 300 s in 51 of 52 runs. AG Systems' finishes
48 of 52 (mean place 4.3) and in four runs, on `square`, `tower`, `cathedral` and `altima`, is still
on lap 2 or 3 after 600 s where its craft `1` finishes in the same slot and seed. The driver flies
without the ability, as the original's does; what stops AG Systems' there is not known.

## Omega

- `auto_airbrakes`, `auto_thrust`: **ported** (confidence 84), one reader and rule for both titles. Same seven files and one.
  Omega 1.07 stores them at the same offsets (`0x012f8838`, clamped to `0..100` by `VMAXSS`/`VMINSS`;
  `0x012f8bad`), copies the percentage to `PlayerInput+0xdc` at spawn for a person's craft only
  (`0x015d22b9`), and runs the same expression in its input update (`0x01302b50`: thrust at `0x01303939`,
  then `stick_x * 0.01 * [+0xdc]` with both sides at zero). Its default airbrake sensitivity and its
  airbrake ramp were not read on 1.07. One difference: the disable flag is read through a craft
  pointer of the game mode (`+0x18bf0`), the percentage through the craft being bound.
- Damage-off recovery: **ported** (confidence 80). Omega 1.07's craft update `0x017b20a0` reads the byte
  `0x02012732` and, with it clear, runs `0x017b20fc` to `0x017b2140`: `max(shield + 10 * dt, 20)`.
- Engine amount: **ported** (confidence 80). Omega 1.07 `0x0134149f` to `0x01341509` is the same
  expression (`[R12+0x28] +/- (count[R15+0x6a4] - trunc(cap * 0.5)) * [RAX+0x470]`, gated on `+0x46c`),
  and `Feisar2048\4` authors the same `<SpeedPad>`.
- `can_absorb`: **ported, structure checked, getter body unread.** `Craft_AbsorbHeldWeapon`
  (`0x0176bbe0`) calls a vtable slot `+0xe0` before its weapon switch and branches into the
  same "spend, do not pay" shape; Omega's slot was not decompiled (confidence 70).
- `weapon_damage_multiplier`: **ported.** The Plasma hit multiplies the firer's `+0x4c4`
  ([plasma.md](../ps4-omega-eu/plasma.md)) and the Cannon and gift paths read the same offsets as
  2048's (`0x0176b880`); the table values are byte-identical.
- `regenerate_health`: **ported, with a networked shield source.** Omega's craft update reads `+0x47c`
  in the same arm and adds `+0x47c * dt`; in modes `0x10..0x16` the shield it adds to is read
  from a per-player table (`DAT_01f9acd0`, `+0x650c` otherwise). Ours reads the craft's own pool.
- `+0x498`, `+0x49c`: **ported** (confidence 85). Omega's handling XML authors the same values
  byte for byte, and both consumers read the victim's handling the same way. The craft update
  (`0x01762e80`, `VMULSS` at `0x017649f3`; the same block in `0x012eaf20`, `0x012ec5f9`) adds the
  pending record's `+0x130 * +0x498` to the timer `+0x648` of the `craft + 0x6518` object unless
  the record's `+0x214 & 0x10` is set, and clamps it to the weapon table's ceiling. The push
  (`0x012f2080`, `0x012f23aa`) runs only for `+0x49c > 0` with the same flag clear and multiplies
  the pushed vector by it.
