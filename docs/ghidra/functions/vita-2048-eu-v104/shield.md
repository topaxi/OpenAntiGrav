# 2048's Shield pickup: the Omega code on ARM, and the `ShieldColour` encoding (4 x f16)

**Binary:** `vita-2048-eu-v104` `eboot.elf` (Ghidra `/2048/eboot-vita-2048-eu-v104.elf`, ARM Thumb-2,
image base `0x81000000`). Read 2026-11-03, lane `omega-2048-shield-read`: Ghidra decompile, **static
reading, no live capture**, capped at **85**. Checked against Omega's twin
([`../ps4-omega-eu/shield.md`](../ps4-omega-eu/shield.md)) function for function: same skeleton, same
constants, same mode gate. The values below are 2048's own and agree with Omega's.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x81208240` | `ShipShield_Construct` | 82 |
| `0x8120807c` | `ShipShield_BindColourParam` | 85 |
| `0x8120851c` | `ShipShield_Activate` | 85 |
| `0x81208b28` | `ShipShield_Update` | 85 |
| `0x81208d16` | `ShipShield_Hit` | 85 |
| `0x812089e4` | `ShipShield_DrawCockpit` | 70 |
| `0x812087bc` | `ShipShield_DrawShell` | 70 |
| `0x818ae574` | `g_shipshield_activation_colour` (data) | 85 |
| `0x818ae564` | `g_shipshield_hit_colour` (data) | 85 |

`FUN_81208d4c` writes the two colour blocks and also a run of unrelated hash constants; left as
`FUN_`. `FUN_81000930` is already named `GameMode_IsHdLineage` ([`ships-effects.md`](ships-effects.md)):
it returns `1` for mode `< 0x17`, the test this page calls "HD content".

## Found the same way

`search_strings`: `Backend/Weapons/Shield.cpp` `0x814a4108`, `vr_shield_cockpit.vex` `0x814a413c`,
`%s\%sshield.vex` `0x814a4154`, all referenced from `FUN_81208240` only. The `FE_TeamModel` fallback
is read at `0x814a4124`: `ship`.

## The law, against Omega

Object layout (Vita, 32-bit): live colour `+0xc0`, lerp target `+0xd0`, colour rate `+0xe0`, swell
`+0xe4` / target `+0xe8` / rate `+0xec`, active `+0xf4`, fading `+0xf5`, time `+0xf8`, cockpit model
`+0xfc`, shell model `+0x100`, bound target `+0x104..+0x110` (HD's `+0x104`, so 2048's layout is HD's;
Omega's is the same fields shifted).

- **`ShipShield_Construct`** (`0x81208240`): the cockpit path is `FUN_8120c3b4("vr_shield_cockpit.vex")`,
  `Data/Weapons/%s` when `FUN_81000930(.., -1) != 0` (mode `< 0x17`), else `Data/Weapons2048/%s`; the
  shell is `%s\%sshield.vex` with `*(*(craft+0x58e8)+0x1b0)` and `FE_TeamModel` / `"ship"`. Each model
  goes through the bind. At the end, **`if (shell_alpha < cockpit_alpha) target.a = cockpit_alpha`**
  (`param_1[0x44] = fVar6`), a missing model counting as `1.0`: Omega's target-alpha maximum, on both
  titles (and, by the HD lineage, probably on HD, unrecorded there).
- **`ShipShield_BindColourParam`** (`0x8120807c`): looks `~crc32("ShieldColour")` up in the model's
  parameter list (`FUN_812f3c4a`), reads **four IEEE half floats** from the value pointer, widens them
  (exponent `0` and exponent `0x1f` read as `0.0`, so a half subnormal is flushed to zero and Inf/NaN
  to zero), stores the four `f32` at `+0x104..+0x110`, then rebinds the parameter pointer of every
  mesh's entry to `shield+0xc0` (`FUN_812edc80`).
- **`ShipShield_Activate`** (`0x8120851c`): tints both models with the activation colour
  (`FUN_812885e0`, packed ARGB of `* 255`); lerp target `+0xd0..` = bound target; live `+0xc0..` =
  `g_shipshield_activation_colour` = `(0.547, 0.1, 0.1, 0.0)` (written by `FUN_81208d4c` as
  `0x3f0c0831, 0x3dcccccd, 0x3dcccccd, 0`); **rate `+0xe0` = `0.05` (`0x3d4ccccd`) when
  `FUN_81000930 == 0`, `0.15` (`0x3e19999a`) otherwise**; swell start `DAT_81520138` = `0x3f333333` =
  `0.7`, target `1.0`, rate `0.2` (`0x3e4ccccd`); active `1`, fading `0`, time `0`.
- **`ShipShield_Update`** (`0x81208b28`): `steps = (int)(dt * 59.999996)`, the same per-channel lerp
  and swell lerp, `n = sin(time)` (`SceLibm_4A496BC0`), `alpha = live.a * (n * 0.25 + 0.75)`, a camera
  check (`DAT_8154135c`, the craft's `+0x55e7` flag) choosing `FUN_812089e4` (cockpit: scale
  `(swell + 0.012 + n*0.012) * 1.8`) or `FUN_812087bc` (shell), `time += dt`, and the same
  `fading && live.a <= 0.1` switch-off.
- **`ShipShield_Hit`** (`0x81208d16`, a real function here, unlike Omega where it is inlined at three
  sites): `live = g_shipshield_hit_colour` `(1.0, 0.2, 0.0, 1.0)` (`0x3f800000, 0x3e4ccccd, 0,
  0x3f800000` at `0x818ae564`), `swell = 1.1` (`0x3f8ccccd`).

So the rate rule is: **HD content `0.15`, 2048 content `0.05`.** On both titles the two content
families are decided by the same mode id, and the 2048-content shell is a different shell (below).

## The `ShieldColour` encoding, per container

| Title | Value storage | Component order |
| --- | --- | --- |
| Vita 2048 | four IEEE `binary16` (half) at a pointer in the `0x18`-byte parameter entry (`+0x0c` offset, pool `0x2000` = half pool) | R, G, B, A |
| Omega | four `f32` at the entry's `+0x10` pointer (`0x28`-byte entries) | R, G, B, A |

Both are read by `oag_rcs::rcsmodel::psp2` (`Material::params`). **One reader caveat:** the reader
widens half subnormals (`Feisar_c1` red is `0x384e0000` as `f32`, a half subnormal); the game reads
`0.0`. Flush exponent-`0` halves to zero when wiring. The Omega values differ from the Vita's only by
the half quantisation (Omega `0.2652` against Vita `0.2651`, the same artist value).

## Per-team values on 2048

Base `data.psarc` (`PSP2/data.psarc`), then the v1.04 patch (`data2.psarc` replaces 12 `_n1`
directories); the **effective** value is the patch's. HD-content shells, `hdships/<Team>/shipshield`
(2048's own naming has capital letters):

| Team | RGBA (alpha 1) | Differs from HD? |
| --- | --- | --- |
| Feisar | (0.9585, 0.9956, 0.0000) | yes (HD blue) |
| Assegai | (0.2109, 0.6567, 1.0000) | no |
| Piranha | (1.0000, 1.0000, 0.0000) | yes (HD orange) |
| Qirex | (1.0000, 0.0417, 1.0000) | yes |
| Goteki | (0.7490, 0.2040, 0.7725) | no |
| EGX | (0.2196, 1.0000, 0.2196) | no |
| AG_Systems | (0.2651, 1.0000, 1.0000) | no |
| Triakis | (1.0000, 0.9326, 0.2793) | yes |
| Zone | (1.0000, 0.3022, 0.0000), alpha **0** | as HD DATA00 |
| Auricom | (0.1050, 0.1050, 1.0000) | yes |
| Harimau | (0.0000, 1.0000, 1.0000) | no |
| Icaras | (0.0000, 0.0314, 0.9961) | no |
| Mirage | (1.0000, 1.0000, 0.0000) | yes |
| Detonator | none (white default) | none |

`_c1` variants equal Omega's `_c1` list. `_n1` variants: the base package differs from Omega's
(`Assegai_n1` (0.7788, 0.7451, 0.1387), `EGX_n1` (0.6943, 0.0907, 0.7139), `Icaras_n1`
(0.7061, 0.1355, 0.7061), ...), but **the v1.04 patch's 12 `_n1` files equal Omega's `_n1`** (for
example `Assegai_n1` (1.0, 0.8184, 0.2035), `Icaras_n1` (0.9736, 0.2402, 1.0)); Omega shipped the
patched art.

2048-content shells: `ships/<team>2048/<1..4>/shipshield.rcsmodel` (ag_systems, auricom, feisar,
piranha, qirex; 20 files) all author **(0.0, 4.5938, 4.5938, 0.0)**, material
`2048_magnetic_shield.rcsmaterial`; so does `Data/Weapons2048/vr_shield_cockpit.rcsmodel`. RGB above
`1.0` (HDR cyan), alpha `0`; with the target-alpha maximum, a 2048-content shield has target alpha `0`
because no model authors another.
`Data/Weapons/vr_shield_cockpit.rcsmodel` (HD content) is (0.2651, 1, 1, 1), material
`hd_shipshield_old`.

## What it takes to build their shell (feeds the wire thread)

Not a missing format: `oag_mesh::mesh::rcs::psp2::build` builds every shield geometry on both
titles. Probed with the texture callback returning nothing (textures were therefore not exercised):

| File | Vita | Omega |
| --- | --- | --- |
| `hdships/<feisar>/shipshield.rcsmodel` | 3351 vertices, 2193 triangles, 1 submesh | same |
| `ships/feisar2048/1/shipshield.rcsmodel` | 1728 vertices, 2496 triangles, 1 submesh | same |
| `Data/Weapons/vr_shield_cockpit.rcsmodel` | 1152 vertices, 768 triangles | same |
| `Data/Weapons2048/vr_shield_cockpit.rcsmodel` | 280 vertices, 328 triangles, 2 submeshes | same |

What refuses today: `shield_model` in `crates/livery/src/shield.rs` always takes the PS3 route
(`mesh::rcs::build`) for a `.vex` with external geometry, with no `is_psp2` branch as the hull path in
`crates/livery/src/lib.rs` has; and `shield_colour()` parses with the PS3 `rcsmodel::Model::parse`,
which rejects the PS4/Vita container, so the colour is `None`. Both titles ship `shipshield.vex`
beside `shipshield.rcsmodel` in every directory above.

## Cross-title status

- Omega: **ported** (same code, same values; [`../ps4-omega-eu/shield.md`](../ps4-omega-eu/shield.md)).
- HD: **checked, differs**: palette (seven of thirteen teams), colour rate in 2048-content modes,
  the cockpit path by mode. Law otherwise identical.

## Raised by an Autopilot or a Leech Beam

2026-12-26. Read statically in the per-craft weapon update, the undelimited body
around `0x8120e646..0x8120ef5a` (HD's `WeaponManager_DispatchFire`), and in
`LeachBeamManager_Update`; Omega's executable reads the same
([its page](../ps4-omega-eu/shield.md#raised-by-an-autopilot-or-a-leech-beam)),
so two builds agree. **Confidence 85**; no live run.

`r5` is the weapon slot (`*(craft+0x557c)`): `+0x1f4` flags (`0x10` Shield runs,
`0x800` Autopilot runs), `+0x1b8` Shield seconds left, `+0x1bc` its length.
"Own events" are game modes `>= 0x17`, where `GameMode_IsHdLineage`
(`0x81000930`) is `0`.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x811c6ca8` | `Ship_RaiseShield` | 85 |
| `0x811c6d5e` | `Ship_LowerShield` | 80 |
| `0x812086ea` | `ShipShield_Deactivate` | 80 |
| `0x811e955a` | `LeachBeam_InitLocked` | 85 |
| `0x811e97aa` | `LeachBeam_InitUnlocked` | 85 |
| `0x811edc8e` | `LeachBeamManager_Update` | 85 |

**Autopilot** (`0x8120e9c8..0x8120ec50`): after the fire stores the Autopilot's
`time` (table `+0x10c`) at `+0x148`, an own event with `time > 0` stores the same
seconds at `+0x1b8` and `+0x1bc`, sets `0x10` and calls
`Ship_RaiseShield(craft, 0, 0)`.

**Leech Beam** (`0x8120ee26..0x8120ef00`): after `LeachBeamManager_Fire`, an own
event whose new beam is in state `1` stores `active_time` (table `+0x1d0`) the
same way. Only `LeachBeam_InitLocked` sets state `1`; `LeachBeam_InitUnlocked`
sets `4`, so a beam fired at nobody raises nothing.

- **How long**: the authored seconds from the press. Race table: Autopilot `5`,
  Leech Beam `3`. Elimination table: `5` and `5`.
- **A running Shield is replaced**, without a test of `0x10`, even by a shorter
  one. A Shield *pickup* fired into a running one is still refused (`0x8120eab4`).
- **It protects**: the bit and timer are the pickup's, and every reader of the
  bit is the pickup's reader (`Pilot_ApplyPendingHit` `0x811bd214`, the blast push
  `0x811bcf32`). The shell rises and bulges alike, and `ManualShield` drains.
- **It is silent**: `Ship_RaiseShield`'s two flags are the `shieldactive` speech
  and the `~SHIELD` loop; the pickup passes `1, 1`, these two `0, 0`.

**What ends it early.** Both stores are outside the mode test, so they end a
picked-up Shield too, on the HD and Fury packs' events as well:

- the Autopilot's end (`0x8120e8b4`), on its timer or on the absorb cancel
  (`Craft_AbsorbHeldWeapon` `0x812d0000` stores `0` at `+0x148`), stores `0` at
  `+0x1b8`, and the Shield's own countdown right below lowers it in the same
  update;
- a beam leaving the pool (`0x811edf7c`) stores `0` at its firer's `+0x1b8`, a
  beam fired at nobody included.

### The beam under its own Shield

`LeachBeamManager_Update` keeps two of HD's Shield tests for HD-lineage modes
only, without which a beam's own Shield would stop its drain:

| A running Shield on | HD-lineage | Own events |
| --- | --- | --- |
| the firer (`0x811ede24`) | no drain, no repair | drains |
| the target (`0x811ee01c`, `0x811eddda`) | the link breaks | the link holds; no drain, no repair |

`FUN_811ee7ba`, the network receiver, has the same firer test (`0x811ee846`).

### Wired

`oag_title::weapons::WeaponShields` (`raised`, `ended`) through
`Title::weapon_shields(circuit, add-on campaign)`: `RAISED` on 2048's own events
and Omega's 2048 circuits, `ENDED` on the HD and Fury packs' events and Omega's
HD circuits, `NONE` elsewhere. `Ship::weapon_shield` is what tells it from a
pickup's (silent, its length for the HUD), and
`oag_weapons::projectile::leach_beam::ShieldLaw` is the beam's half. Player,
second pads and opponents take the same path. Tests:
`crates/raceplay/src/tests/weapon_shields.rs`.

`Ship::weapon_shield` is hashed only while such a Shield runs, so a race without
one keeps its hashes. The race's rules hash and the server's state message both
carry it, so two builds on either side of this change do not share a race. A room
shared with HD/Fury (`oag_2048::cross_play::RULES`) takes HD's `NONE`. A replay's
hand-back borrows the Autopilot's timer and neither raises nor ends a Shield.

**Not wired**: `FUN_812ccb82` (`0x812ccc40`) raises a held Shield by itself on a
hit, in the multiplayer pilot class; its reach was not read.

## The HUD: `ManualShield` drains while the Shield runs

2026-11-27, lane `shield-countdown-titles`. Static reading of the disassembly,
no live frame of the original with a Shield up (Vita3K was in use).
**Confidence 80** on the crop, **70** on which branch an ordinary race takes.

`ManualShield` is a 72 x 134 image under `DamageBarParent` in
`data/xml/2048_hud/HUD_damage_indicator.xml`, the bright outline over the dim
one round the energy silhouette. `Hud_BindWidgets` (`0x81192cd0`) keeps it at
`hud+0x6c` and hides it.

**`Hud_UpdateWidgets` (`0x81195cdc`)**, every update:

- `0x81195e44`: `hud+0x10 & 0x8000` clear branches to `0x8119606c`.
- There `slot = *(ship+0x557c)`. With `slot+0x1bc > 0`,
  `f = min(slot+0x1b8 / slot+0x1bc, 1)`, else `0`.
- The widget is made visible, its height is `hud+0x1f4 * f`, its y
  `hud+0x200 + hud+0x1f4 * (1 - f) / 2` (the sprite is centred, so the bottom
  edge holds), its source height `hud+0x1fc * f` and its source v
  `hud+0x1f8 + hud+0x1fc * (1 - f)`. A bottom-anchored crop: it drains from the
  top.

**The `0x8000` gate.** The race managers `OR` their widget set into `hud+0x10`
after `Hud_Construct` (`0x81192940`) zeroes it, and none carries `0x8000`:
`0x200df` (`SpArcadeRaceManager_Construct`, `FUN_81160574`, `FUN_8116471c`,
`FUN_811853ec`), `0x10097` (`FUN_81161170`, `FUN_8117fb48`), `0x97`
(`FUN_81183e50`), `0x2` (`FUN_81161c74`, `FUN_81182148`, `FUN_8117c5ce`,
`FUN_81186584`), and `0xdf | 0x20000`, `0x20800` in the factory at
`0x812bc7b4`. With the bit set `FUN_81195620` would drain by the ship's
`ManualShieldStats` instead (`life_time`, `recharge_time`). The two other `OR`s
of `0x8000` found by instruction search are not this word: `0x8111e246` writes
an object's `+0x32420` and `0x81364d8a` converts a buffer of halfwords. A writer
using another instruction form is not excluded.

**The slot's two timers.** The Shield's start writes `+0x1b8` and `+0x1bc` to the
same duration, clears the held id (`+0x1f8 = -1`, so the weapon box is empty)
and sets `+0x1f4 & 0x10`; the per-slot update (`0x8120e906`) takes `dt` off
`+0x1b8`. The percentage under the silhouette is unchanged:
`Hud_UpdateEnergyBar` (`0x811957a2`) reads no shield timer.

**HD's countdown is in this executable and has nothing to draw on.**
`FUN_8115dfea` is [`Hud_SetShieldTimer`](../ps3-hdfury-eu/hud-readouts.md#the-shield-countdown)'s
twin and `FUN_81156220` prints `%2.1f` in `0xff30ff30`, both through
`DamageBarShieldBg`. No layout a 2048 race loads authors that widget or
`ShieldBarText`: the `2048_hud\` copy of `HUD_damage_indicator.xml` has neither
(only the root copy, which the demo roots include, does).

**Wired**: `oag_title::HudArt::shield_drain_widget`, drawn by
`oag_hud::dialect_2048::shield_drain` from `Readout::shield_drain_fraction`
(the running timer over its value when it was armed). Test:
`crates/raceplay/tests/vita_2048_hud_event_ground_truth.rs`.

**Omega**: **ported, inherited from 2048**. `data00.psarc`'s
`2048_hud\HUD_damage_indicator.xml` authors `ManualShield` at its own atlas's
rectangle (`omega_2048_mode_hud_names_are_authored_by_its_layouts`) and its
2048-dialect bind (`FUN_012d1590`) hides it at the start
([`hud-radar.md`](../ps4-omega-eu/hud-radar.md)); the update that would drain it
was not read. **HD**: no `ManualShield`; it draws the countdown instead.

## How long a pickup's Shield lasts

2026-12-26, static on both executables. **Confidence 85** (two independent
executables, the parser and the constructor agree; no live run).

The slot's update tests `slot+0x1f4 & 0x20`, then calls
`GameMode_IsHdLineage` (`0x8120eaae`):

- **2048's own modes** (`0x8120eab6`): `craft->0x5640->0x80->0x4cc`, the ship's own
  `<Stats><ManualShieldStats life_time>`. The parser stores it at
  `0x811ae2b0` (`FUN_811ad9d6`, the string at `0x8148fb98`), and
  `Handling_InitDefaults` starts it at `0` (`0x811ab912`).
- **HD-lineage modes** (`0x8120eb70`): the weapon table's `time`.

Both then share the rest: a running Shield or a time at or below zero drops the
request, else the timer and the HUD's full length (`+0x1b8`, `+0x1bc`) take the same
number, so `ManualShield` drains over the ship's time.

| Craft | `life_time` | Race table | Elimination table |
| --- | --- | --- | --- |
| all 20 of 2048's own (five teams, four ships each) | `3` | `5` | `2.5` |
| the same 20 on Omega | `3` | `5` | `2.5` |
| HD's and Fury's craft, Pulse's, Pure's | not authored | n/a | n/a |

**Omega** (`FUN_013a2cd0`) has the same test: mode `>= 0x17` loads the ship's
`+0x4cc` at `0x013a5c33`, the others the table's `+0x104`.

**The AI** reads no Shield length: an opponent's press sets the same bit `0x20`, so it
gets the same time.

**Wired**: `WeaponShields::pickup_lasts_craft_time` with
`CraftArmament::shield_life_time`, through `RaceSim::shield_pickup_seconds`, for the
player, second pads, opponents and a mod's `give-shield`. An HD guest craft in one of
2048's own events authors no time: the original would raise nothing for it, ours keeps
the table's (chosen). **HD**: checked, differs, always the table's.

### The Eliminator's absorb

2026-12-26, static, 85. Pulse and HD turn the weapon an Eliminator's absorb spends into a Shield. 2048
never does. What it pays depends on the event:

| Event | `m_bSoloScoring` | An absorb in the original |
| --- | --- | --- |
| all 15 single-player Eliminators of `SP.xml` | `true` | pays the table's energy, with the feedback |
| the 11 multiplayer ones | empty | spends the weapon for nothing |

- **No Shield.** `Craft_AbsorbHeldWeapon` (`0x812d0000`) tests no Eliminator mode and sets no bit
  `0x20`; an instruction search finds one setter on the weapon slot, the fire press (`0x8120f876`).
- **The byte.** The Eliminator's craft factory (`0x812bf360`) copies the mode object's `+0x440` into
  the craft's "may absorb" (`0x812c564e`), which `Craft_CanAbsorb` tests. The constructor writes `0`
  (`0x812be75e`), the class's schema registers the offset as `m_bSoloScoring` (`0x812bf046`), so the
  event's XML fills it, and the mode's start clears it for a multiplayer event (`0x812bf50a`).
- **Under a running Autopilot** (bit `0x800`) the function stores `0` at `+0x148` and returns before
  it clears the slot: the Autopilot ends and the weapon stays held.
- **What it does to our races** (parked player, 12-minute cap, 6 seeds on Cathedral and 3 on Tower,
  the same seeds under the Shield law and under the original's): the original's driver's opponents
  made 62 kills against 31 and 8 of 9 races reached the target against 4; ours 26 against 0 and 1
  against 0. Its targets heal, and ours also spends the weapons it used to keep.
- **Omega** has the same branches for the 2048 ships (`0x017bc510`, schema `+0x556` at `0x015de883`).
  HD's ship there has a Shield arm (`0x01317acf`).

**Ours keeps Pulse's Shield on purpose** (decided 2026-12-26): an Eliminator absorb raises it for the
weapon table's time in every title, 2048's own events included.

## Open

- ~~How the `2048_Magnetic_Shield` program uses `ShieldColour`~~ Read 2026-12-14 (`vita-usse.py`,
  the material's fragment program `#1`, confidence 85): `ShieldColour` is a **three-component**
  uniform, so `.a` never reaches a pixel; output alpha is `tex.r^2 * attribute`. The same as the
  PS4 recompile. With the cockpit sphere now loaded from `Data\Weapons2048` (alpha `0`, the same
  material), the target-alpha maximum gives `0`, which reaches no pixel ("The shell's look").
- `ShipShield_DrawCockpit` was read for constants, not traced instruction for instruction.


## The lattice scrolls

2026-11-26, lane `shield-anim`. Listed with `scripts/vita-usse.py disasm
<material> 1`, literal records dumped from the program header. Confidence **85**
(static; the same constants as the PS4 recompile of the same material, no live
frame). Three programs animate a shield:

- **`2048_shipshield_old`** (the HD-content shells, `hdships/<team>/shipshield`)
  and **`hd_shipshield_old`** (the cockpit sphere): the unlit fragment programs
  of the two are the same instruction for instruction. With `t` the `time`
  uniform and the literal records at words `10 = 0.8`, `11 = 0.2`, `12 = 3.0`
  (secondary program: `sa22 = sa22 * t` and `sa10 = sa21 * t`):
  `diffuse(u + 3 t, v)`; `noise = lightning(u2, 0.8 (v2 + 0.2 t)).a`;
  `lightning(uv2 + t + noise)`, **squared** (`pa2 = pa0 * pa0`) before
  `Lightning_RGB_Multiplier`. That is the PS4's law (`B = 0.8`, `C = 0.16`).
  The alpha tap stays at `(u, v)`; the vertex program sends the first pair of
  `Uv1_Uv2` to the diffuse and the second to the lightning, as on PS4.
- **`2048_magnetic_shield`** (2048's own craft, the player's default): the
  **vertex** program adds `time * Speed_multiplier` to `Uv1.u`
  (`sa32 = sa34 * sa35`, `add pa4.x, pa4.x, sa32.x`); the multiplier is the
  material's (`0x68292521`, `1.0`). Its pixel program has no clock.

The lit variants carry the same three literals at other word indices (the
compiler's order is not stable, as on PS4), so
`oag_rcs::gxp::lightning_rates` reads the unlit programs' records at the indices
disassembled above, not by data flow.

**Wired**: `psp2::shield_lightning` admits both lightning materials on the Vita
(previously PS4 only) and `hd_shipshield_old`, whose alpha now comes from the
diffuse's alpha as the shell's does; `shade.wesl` squares the lightning tap on
the gamma-2 scene only. The magnetic shell rides the plain scroll track
(`AnimTrack::Scroll`). Ground truth: `omega_2048_shield_colour_ground_truth`
and `game::shield_shell_scroll_ground_truth`. **Open:** the cockpit sphere's
blend stays the chosen alpha-over (its material has no HD equivalent in the
lineage blend table), the Vita lit variants and `constantAmbientColour` are
unread, and of a raised shield only the magnetic shell's steady state has been judged against a frame
("The shell's look").

## Wired (lane `omega-2048-shield-wire`)

- `oag_livery::shield` builds the shell through `psp2::build` and reads `ShieldColour` with `oag_rcs::rcsmodel::psp2` (a missing fourth component reads `0.0`, unread). Ground truth: `crates/raceplay/tests/omega_2048_shield_colour_ground_truth.rs` (every one of 13 teams' colours and a built shell).
- Target alpha is `max(shell.a, cockpit.a)` (`ShieldPalette::Omega`, `Palette::target_alpha_from_cockpit`, `Origin::Measured`); the cockpit is `Data\Weapons\vr_shield_cockpit` with alpha 1, so Omega's HD-content shells always target alpha 1.
- The colour rate is `Palette::colour_rate`: `0.05` (`CONTENT_2048_COLOUR_RATE`) in 2048's own events, `0.15` elsewhere. `roster::own_event` answers the original's mode test (`>= 0x17`) for the rate and for the cockpit sphere, `Data\Weapons2048\vr_shield_cockpit` (alpha `0`) there and `Data\Weapons\vr_shield_cockpit` (alpha `1`) elsewhere.
- Render-only: `ShipShield` is not simulation state; no hash or lone-craft gate moves.

## The `2048_Magnetic_Shield` program (read 2026-11-03, PS4 pixel shader, confidence 70)

`ShieldColour` is a 12-byte (three-component) constant in the pixel program's cbuffer: only `.rgb` is loaded. Output RGB is `ShieldColour.rgb * Texture1 * attr0.w * attr2.x`, lerped toward fog; output alpha is `tex.r * attr2.x`, where `attr2.x` is the vertex stream's `VertexColour1.w`. So `ShieldColour.a` never reaches a pixel through this program, and the alpha `0` authored on these shells does not by itself hide them. Drawn on 2048 (HDR cyan `(0, 4.59, 4.59)`): a cyan lattice around the hull. The Vita's lightning programs were read 2026-11-26 ("The lattice scrolls"); the magnetic pixel program's alpha-and-colour reading above is the PS4's.

## The shell's look

2026-12-26. Static reading of the shell's programs, model and draw, judged against one Vita3K
frame (a Feisar with a Shield up for 2 s, the `shield` row of
[2048-weapon-pairs.md](../../../rendering/2048-weapon-pairs.md)).

**The pixel (85).** With `a = VertexColour1.w`:

```text
rgb   = a * ShieldColour.rgb * tex(u + time * Speed_multiplier, v)^2
alpha = a * tex.r^2            (PS4: a * tex.r)
```

`a` is painted along each ribbon, from `0` at its ends. The mesh build had dropped it on every
shell, so ribbons ended in hard edges at full strength. The colour carries `a` as well as the
coverage does. The packs' craft keep HD's materials (`hexagonalshield_rich`, 9 shells;
`hexagonalshield_alpha`, 3; `zonebattle_shield`, 1), and those programs multiply their alpha by the
same `a` and by the picture's alpha.

**The flicker reaches no pixel (85).** `ShipShield_Update` writes it to the per-submesh tint, which
no shell program reads. The cockpit sphere runs a shell program too.

**The blend pair (75).** The model header names none. Four pairs were drawn at the frame's pose; the
row is red added over cyan added by a ribbon on bare road, in three bands of the ribbon's strength:

| Pair | weak | middle | full |
| --- | ---: | ---: | ---: |
| original | 0.42 | 0.34 | 0.33 |
| `SRC_ALPHA` / `ONE` | 0.38 | 0.33 | 0.35 |
| `SRC_ALPHA` / `ONE_MINUS_SRC_ALPHA` | 0.28 | 0.25 | 0.25 |
| `ONE` / `ONE` | 0.79 | 0.41 | 0.41 |
| `ONE` / `ONE_MINUS_SRC_ALPHA` | 0.78 | 0.38 | 0.36 |

`SRC_ALPHA`/`ONE` is also what HD authors for its own shell, and what `2048_engine_additive`, of the
same state word `0x39`, was captured with. Not read off a shield draw.

**The cull (80).** The state word's cull bit holds, and the front faces are the outer ones: with the
winding flipped the error at the frame's pose rises from 32.8 to 44.3.

**The end (85).** The target alpha is `0` in 2048's own events, so the shell goes on the first update
after its end, where HD's fades.

**The light (85).** `ShipShield_DrawShell` submits one vertex light a frame at the craft plus `2.0`
along its up: [weapon-lights.md](weapon-lights.md), "The Shield's gate".

**Against the frame.** RMS over the shell's box (360 x 275 at `300, 250` of 960 x 544), 16 ages across
one scroll period: `45.7` before (43.3 to 48.7), `33.1` after (30.0 to 35.9), and every age improves.
The scroll's phase at the frame is unknown, so the spread is what a phase is worth.

**Checked against Omega: ported.** One loader, blend row, light and event test serve both; the PS4
program's unsquared coverage is `Surface::MagneticShield`'s flag. No live Omega frame.
**Checked against HD:** its shell already faded by `a`, culled and added; its cockpit sphere loses
the flicker, as its live `ShieldColour` has none
([HD's page](../ps3-hdfury-eu/shield.md), "The cockpit sphere's draw", 88).

**Tests:** `omega_shield_lightning_lit_path::the_magnetic_shell_fades_by_the_vertex_alpha_twice`,
`omega_2048_shield_colour_ground_truth`, `hd_lineage_blend_ground_truth`,
`zone_fallback_ground_truth` (which sphere), `title_table::a_raised_shield_lights_every_mode_but_zone_battle`.

**Open:**

- The raise, the hit, the end and the cockpit have no frame of the original.
- The cockpit sphere draws no visible pixel in ours on 2048, before or after.
- `hexagonalshield_rich`'s and `hexagonalshield_alpha`'s Vita programs scroll their colour
  (`u + k * time`), and the second has the lightning layer. The packs' shells hold still in ours.
