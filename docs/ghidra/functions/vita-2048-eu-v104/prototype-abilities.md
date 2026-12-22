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

Ours: `oag_title::craft_laws::CraftLaws::damage_off_recovery` reaches `oag_physics::DamageRules::recovery`
(2026-12-22: 2048 and Omega `10`/`20`; Pulse, Pure and HD `4`/`20`). Which modes have damage off is
unchanged: ours takes Time Trial and Speed Lap (Pulse's law). **Open:** 2048's per-mode default of the
Damage byte (launch record `+0xe8`) is unread. Tests: `prototype_abilities::a_damage_off_craft_recovers_at_the_titles_rate_and_floor`
and `prototype_laws_ground_truth` (both titles).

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

## `auto_airbrakes` and `auto_thrust`: authored, not read

AG Systems' and Piranha's prototypes author `<Airbrakes auto_airbrakes="10"/>` in `<BespokeStats>`,
and Piranha's also `<Misc auto_thrust="true"/>`. Nothing in this engine reads either, and neither
was looked for in the executable (2026-12-22). Piranha's `<Turning amount>` is `0.10` in every class
against `0.76` on its craft `1`, so without the ability it barely turns on the stick.

This project's driver flying each as the one prototype in a field of seven at VENOM (27 circuits,
seeds 0 and 1; 2026-12-22): Piranha's is unfinished at 300 s in 51 of 52 runs. AG Systems' finishes
48 of 52 (mean place 4.3) and in four runs, on `square`, `tower`, `cathedral` and `altima`, is still
on lap 2 or 3 after 600 s where its craft `1` finishes in the same slot and seed. That the unread
`auto_airbrakes` is why is a lead, not tested. Omega's files are the same craft's (not flown).

## Omega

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
