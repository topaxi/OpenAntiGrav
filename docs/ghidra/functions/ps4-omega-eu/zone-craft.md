# Omega: Zone's craft, the player's own for a 2048-era craft and one shared hull for an HD-era one

Function in `eboot.bin` (WipEout: Omega Collection, PS4, EU), Ghidra program
`/omega/eboot-ps4-omega-eu.bin`, image base `0x01000000`. The same finding as
[`vita-2048-eu-v104/zone-craft.md`](../vita-2048-eu-v104/zone-craft.md), read in
the third recompilation of the `Backend/` tree.

## `Ship_LoadModelSet` - `0x01301ba0`

**Confidence: 75** (static; one source tree, so the Vita and PS4 reads corroborate
the structure, not the behaviour; no PS4 emulator exists here).

`FUN_01301ba0(ship, team_name)` has the same switch as Vita's `0x811b6dae` on
`DAT_01f999e4` (the game mode): mode 6 formats `%s\Zone` and `%s\Zone\Ship.vex`
over `s_Data_Art_Published_HDShips_0193fd50` (`Data\Art\Published\HDShips`);
`0xd`/`0x15` the `_n1` pair; `0xe` Detonator; otherwise the craft entry's own
directory (`+0x220`, picked as `speed`/`normal` by `DAT_01f99bc0`) `%s\ship.vex`.
Mode 6 never reads `param_2` or the entry. Mode 6 alone loads
`%s\Zoneship_dead\zoneship_dead_whiteshell.vex`, and the `0x8181 >> (mode - 6)`
mask selects exactly modes {6, 0xd, 0xe, 0x15}, the same four special cases as
Vita's switch.

Livery: the entry's name at `+0x218`, or the literal `Zoneship_Faisar` when no
entry is set and the mode is in that mask. The material key differs from Vita's:
Omega assembles it from stack bytes `0x6873656e6f7a 0x7069 0x6d6165745f` =
`zoneship_team` (`zoneship_zone` on Vita). **Checked, differs** (key only; the
mechanism is the same). Omega's per-team Zone liveries are
`hdships/zone/Zoneship_<Team>/Team.gnf`.

## Census

`hdships/zone/` carries in `data01.psarc`: `Ship.vex`, `ship.rcsmodel`,
`Ship_LOD.vex`, `Locators.vex`, `Engineflare.vex`, `shipwreck`, `ship_ghost`,
`Zoneship_dead/*`, `Zoneship_<Team>/Team.gnf` and `handlingstats.xml`. The
18 per-craft 2048 `ship_zone.vex` files are in the archives too; this binary has
no `ship_zone` string (63 `_zone` matches checked), so as on 2048 they are
unreferenced as far as found.

## Zone livery, as wired (2026-10-06, `omega-2048-craft`)

The plugin definition authors each HD-era team's livery name:
`PI_TeamModel name="zone"` `texturelocation="zoneship_<x>"` (twelve teams plus
`Tigron`/`VanUber`), each resolving to one `hdships/zone/Zoneship_<x>/Team.gnf`.
The hull's own texture requests include `.../zoneship_team/team.gnf`; the swap
replaces that component.

**Ship Select preview (2026-11-16): ported.** Omega's picker draws the Zone hull in the picked team's
livery through the same `zone_livery::swap` and `Reads` as the race
(`omega_zone_preview_wears_the_livery_the_race_does`); see
[`ps3-hdfury-eu/zone-craft.md`](../ps3-hdfury-eu/zone-craft.md), "Ship Select preview".

## A 2048-era craft (2026-12-16): ported

`GameMode_SpawnShip` (`0x015c1bd0`, confidence 85, v1.07) is 2048's `0x812b07d6`: for slot 0 the livery is `4` where the
game mode's kind (`+0x21c` here) is `0`, Zone, or where bit 2 of `+0x22c` is set the caller's own; else `PlayerSkin`.
`0x017b8280` (unnamed, the native craft's loader) loads `%s\shipwreck.vex` beside the hull and replaces `textures_1` by
`textures_<livery>` as 2048 does; a `PI_TeamModel` with the flag at `+0x74d` (the reskinned prototypes) replaces a
file-name component instead, which is not wired. `data00.psarc` ships `Textures_1` to `_4` for every 2048-era craft.
So a 2048-era craft flies its own hull in its `Textures_4` paint, as 2048's do
([`vita-2048-eu-v104/zone-craft.md`](../vita-2048-eu-v104/zone-craft.md), "A native event"), wired with the same data
(`omega_2048_era_craft_fly_their_own_hull_in_the_zone_paint`).

## 2048-era craft

Resolved 2026-10-06: the craft list carries `modellocation` and
`handlingstatslocation` per craft, so a 2048-era craft was a roster gap
(`GuestRoster.handling_dir`), see `docs/formats/omega-status.md`.

## HD/Fury

Checked 2026-11-16: HD's loader has the same mechanism under 2048's key `zoneship_zone` ([`ps3-hdfury-eu/zone-craft.md`](../ps3-hdfury-eu/zone-craft.md), confidence 80). The key differs here (`zoneship_team`); the mechanism is the same.
