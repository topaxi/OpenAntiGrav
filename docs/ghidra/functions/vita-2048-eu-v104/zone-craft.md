# Zone's craft: the player's own in a native event, one shared hull in an HD or Fury cell

Functions in `eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image
base `0x81000000`, Ghidra program `/2048/eboot-vita-2048-eu-v104.elf`. Recovered
2026-10-06 (`zone-craft` lane) against a report that Omega's Zone
does not pick the appropriate ship. The Omega half is
[`ps4-omega-eu/zone-craft.md`](../ps4-omega-eu/zone-craft.md); one source tree
compiled twice, so the two read as **one call site, not two independent ones**.

## A native event (2026-12-16)

**2048's own Zone events are not game mode 6.** The word `g_RaceMode` (`0x8153fd24`) below `0x17` holds
the named HD modes; an event of 2048's own campaign stores a CRC there and is run by a `GameMode_*` object instead
(`GameMode_ZoneRace`, vtable `0x81516568`, constructor `0x812c3d00`; [`campaign-event-card.md`](campaign-event-card.md)
has the table). Its kind is the word at `+0x190`, `0` for Zone. So `Ship_LoadModelSet` and its mode-6 case below never
run for it. Its craft is made here:

| Address | Name | Conf. | What it does |
| --- | --- | ---: | --- |
| `0x812b07d6` | `GameMode_SpawnShip` | 85 | `(mode, slot, pos, rot, team, livery)`: makes the craft through the mode's vtable `+0x8c` and starts it through the craft's `+0x80`. For slot 0, the player: **`livery = 4` where `mode[0x190] == 0`**, else the `PlayerSkin` option (string `0x814dc020`), clamped to 0 |
| `0x812b0880` | `GameMode_IsKind` | 90 | `mode[0x190] == kind` |
| `0x8100188e` | `GameMode_IsZoneFamily` | 85 | true on a circuit named in the Zone list (`0x818bbf88`), else `GameMode_IsKind(GameMode_Current(), 0)` |
| `0x812c4fb6` | `GameModeZoneRace_NewShip` | 75 | the `+0x8c` slot of `GameMode_ZoneRace`'s vtable: allocates `0x11ec0` bytes and constructs the plain native craft (`0x812d37c4`, stem `"ship"`) |
| `0x812c847a` | `NativeShip_Init` | 75 | the craft's `+0x80`: keeps `livery` at `ship+0x11c5c` and the team name at `+0x7b20`, and passes the model stem (`+0x7b44`, `"ship"` by default, `"ship_ghost"` for a ghost) to the loader |
| `0x812c9a00` | `NativeShip_LoadModels` | 80 | the craft's `+0x4c`: `%s\%s.vex` over the `PI_TeamModel`'s `modellocation` (`+0x1b0`) and the stem, then `shipwreck.vex` and `locators.vex`. A Zone craft loads no LODs, and `WO_ZONE_SHIP_EXPLOSION.POB` and `WO_MAGSTRIP_ZONE.POB` in place of `WO_SHIP_EXPLOSION*` and `WO_MAGSTRIP_SPARKS` |
| `0x812c9042` | `NativeShip_ApplyLivery` | 85 | formats `textures_1` and `textures_<ship+0x11c5c>` (`%s%d`, `0x814e32d8`) and replaces the one by the other in the texture paths of the craft's five models (`+0x6130` to `+0x6140`) |

So **the player's craft keeps its own `ship.vex` and is painted from its own `Textures_4`**: a white and black livery with
the team's decals. All 20 native craft ship `Textures_1` to `_4` in the base `data.psarc`. Static, and two builds of the
tree agree: Omega's `0x015c1bd0` has the same `livery = 4` for the same kind word
([`ps4-omega-eu/zone-craft.md`](../ps4-omega-eu/zone-craft.md)). Not read live.

**A native craft's end is not the Zone ship's either.** `0x812c57b8` (unnamed, 65: the Zone craft's destroy call) swaps the
wreck in (`Ship_SelectWreckModel`) and plays `Ship_PlayDestroyExplosion` at once; it has no death shell and no pieces.
Wired so: `zone_end` is dropped for a craft that flies its own hull (`a_vita_2048_zone_run_ends_as_its_craft_does`), the
wreck wears the same paint, and the blast is `Trigger::ZoneWreckExplosion`.

As wired: `oag_title::ZoneCraft::PlayerShip { livery_key: "textures_1", livery: "textures_4" }` is the native roster's Zone
craft and `GuestRoster::zone_craft` the HD-era one's shared hull. The original decides by the event and ours by the
craft's roster. The two agree in the original's own menus, since the HD and Fury campaigns field HD-era craft only and a native event
native ones ([`2048-grid-field.md`](../../../gameplay/2048-grid-field.md)); in our race box, which offers the native
craft on every circuit, each craft brings its own Zone look. Ship Select keeps the craft row for a native team in Zone, and
previews the `Textures_4` paint. Tests: `vita_2048_native_craft_fly_their_own_hull_in_the_zone_paint` (all 20),
`a_race_box_zone_race_flies_the_craft_picked_in_its_zone_paint` and
`vita_2048_hd_era_craft_share_the_zone_hull`.

## An HD or Fury campaign cell: game mode 6

### `Ship_LoadModelSet` - `0x811b6dae`

**Confidence: 75** (static decompile; no live run - no Vita emulator in this
project's toolchain; cross-build structural match with Omega's `0x01301ba0`).

`FUN_811b6dae(ship, team_name)` builds a craft's model set (hull, LODs, wreck,
death shell, `locators.vex`, `engineflare.vex`, `leacheffect.vex`). It switches
on the game mode `DAT_8153fd24`:

| mode | directory | hull |
| --- | --- | --- |
| 6 | literal `Data\art\published\hdships\Zone` | literal `...\hdships\Zone\Ship.vex` |
| `0xd`, `0x15` | `hdships\%s_n1` (the team name) | `...\%s_n1\ship_lod.vex`, livery `livery1` |
| `0xe` | literal `hdships\Detonator` | `...\Detonator\Ship.vex` |
| anything else | the craft entry's own directory (`+0x1b0`) | `%s\ship_lod.vex` |

**Mode 6 is Zone.** `DAT_8153fd24` is the same word
[`crossfader.md`](crossfader.md) reads (`xfship_ZONE_%s.xfx` in Zone, `0xe` for
Detonator), and mode 6 alone loads `%s\Zoneship_dead\zoneship_dead_whiteshell.vex`
as its death shell - the Zone ship's wreck. Confidence 80 on the mapping.

**Mode 6 never reads the craft.** `param_2` (the team) and the craft entry are
not touched on that path, so the hull is `hdships\Zone\Ship.vex` whichever craft
the player picked.

**What the player's pick does select is a livery.** Near the end the function
substitutes materials: in modes 6 and `0xe` the key is the literal
`zoneship_zone` (`0x81493cb4`) and the value the craft entry's livery name
(`+0x1ac`; fallback literal `Zoneship_Faisar`, `0x81493a28`); in every other mode
the key is `livery%d` and the value the same name. The per-team textures it
names ship at `hdships/Zone/Zoneship_<Team>/` (12 HD teams plus `Zoneship_Zone`,
`Zone_Glass.gxt`; `data2.psarc` of the v1.04 patch). Not wired: left open.


## The front-end preview, `0x8113c554` (unnamed, 60)

The team-select page draws `<craft dir>/ship.vex` (`0x814756b8`) and, in modes 6
and `0xe`, remaps `zoneship_zone` to the craft's livery name. So the *menu*
shows the picked craft's own hull wearing the Zone livery key, while the *race*
loads the shared hull. Hypothesis, below 70, not renamed.

Our preview takes the race's livery decision for both rosters
(`vita_2048_zone_preview_wears_the_livery_the_race_does`).

## `ship_zone.vex` is not loaded (85, negative)

The 18 `Data/art/published/Ships/<team>2048/<n>/ship_zone.vex` (+ `.rcsmodel`) files ship only in
`patch-v104/PSP2/data1.psarc` (`ag_systems2048/1` and `piranha2048/4` have none), with two materials, `2048_ship_lights`
and `2048_ship_zonefacing`. No string `ship_zone` exists in the executable or in `SP.xml`, and none is the tail of another
string. The generic templates are closed: `%s\%s.vex` (`0x814e3388`) is `NativeShip_LoadModels`' own, whose stem is only
ever `"ship"` or `"ship_ghost"`; `%s.vex` (`0x81464134`, used at `0x81119ea2`) and `%s%s.vex` (`0x814ca6a0`,
`FatEffectManager_Construct`) load other things.

## Not checked

- ~~Livery texture swap by `zoneship_zone`~~ wired 2026-10-06: the `PI_TeamModel name="zone"` `texturelocation` replaces the path component on the hull's 9 texture requests; native teams author none, so no swap.

## HD/Fury

Checked 2026-11-16: HD's `Ship_ReloadModelForSkin` (`0x000dbdc8`) queues the same `zoneship_zone` substitution, with the same twelve liveries ([`ps3-hdfury-eu/zone-craft.md`](../ps3-hdfury-eu/zone-craft.md), confidence 80). It is now wired on HD. This title's livery swap gained its own ground truth, `vita_2048_zone_hull_wears_the_livery_its_definition_names`.
