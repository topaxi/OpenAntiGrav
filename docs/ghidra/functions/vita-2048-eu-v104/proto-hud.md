# The prototype craft's two HUD additions: the pad meter and the team logo

WipEout 2048 EU v1.04 `eboot.elf` (image base `0x81000000`), static, 2026-12-21. Widgets
`SpeedPad*` and `ProtoTypeShipLogo`, all of `proto_HUD.gxt`, authored in
`Data\XML\2048_hud\HUD_speed_bars.xml` beside the ordinary thrust and speed bars.
Read from the disassembly and Ghidra's decompile, then seen on the original (Vita3K, 2026-12-21,
Empire Climb, `data/reference/2048-proto-hud/`).

| Address | Name | Confidence |
| --- | --- | --- |
| `0x81192cd0` | `Hud_BindWidgets` | 80 |
| `0x81195cdc` | `Hud_UpdateWidgets` | 82 |
| `0x811ccdf4` | `Craft_ApplySpeedPad` | 80 |
| `0x811d1398` | `Craft_DropPadCount` | 85 |

## Which craft get which (confidence 90)

`Hud_BindWidgets` decides both once, at bind:

- **The pad meter** (a bind-time float, not a craft name): the handling record's `+0x46c` above
  zero. That is `<BespokeStats><SpeedPad speed_pad_increase_engine_amount_range>` times
  `0.001`, written by the `<SpeedPad>` arm of the handling reader at `0x811ad9d6` (not renamed);
  `Handling_InitDefaults` sets it `0`. `number_of_pads_for_engine_amount` is stored at `+0x474`.
  On the disc only **Feisar2048's prototype** (`Feisar2048\4`) authors the element (10 pads,
  range 250). The meter branch binds `SpeedPadThrustBar` as the thrust bar and hides
  `ThrustBarBG`, which carries `ThrustBar` and `SpeedBar0`-`4` as children; the ordinary
  branch hides `SpeedPadThrustBarBG` and with it every `SpeedPadBar`.
- **The logo**: `strcasecmp(ship type, "prototype")`; a mismatch hides `ProtoTypeShipLogo`.
  For a prototype the team picks the sheet row written to `widget+0xcc` (the source `V`, the
  authored rect being `U=11 V=179`): `AG_Systems2048` 176, `Auricom2048` 221, `Piranha2048`
  265, `Qirex2048` 310, anything else (**Feisar**) hidden. So the four other prototypes show a
  team badge above the bars and Feisar's shows the meter instead.

## What drives the meter (confidence 92)

`Hud_UpdateWidgets` (bit `1` of the dirty word, the same as the speed bars) lights
`SpeedPadBar i` while `i < craft+0x5e0`, `i` in `0..10`. `SpeedPadBar10` is authored and never
bound, so it is never hidden. The thrust crop is the ordinary one, on `SpeedPadThrustBar`.

`craft+0x5e0` is written in exactly these places (every `str` of the offset in the executable):

- `Craft_ApplySpeedPad` (`0x811ccf86`): on each **new** pad `+1`, capped at `+0x474`
  (`min`), for controller kinds `0` and `2` (a person and a local AI).
- `Craft_DropPadCount` (`0x811d1398`): when the cooldown `+0x5e4` is `<= 0` and the count is
  nonzero, `-1` and the cooldown is set to `0.5`. The cooldown falls by `dt` in the craft
  engine update (`0x811cf69c`), floored at zero.
- Its one caller, the damage apply `0x812ccb82`: damage `>= 0.1` of source `0` or `2` (wall
  and weapon; source `1`, a craft-to-craft bump, is not counted), past the same early returns
  that make a shielded craft immune. That `0` is the wall source is read by lineage with
  Pulse's `Ship_Damage` (confidence 70).
- `Pilot_UpdateLapProgress` (`0x811c2f8e`): zeroed when the craft crosses the line.
- The two ship constructors (`0x811b8806`, `0x811c82dc`, through `0x811d0f66`): zeroed at
  creation.

The same function at `0x811cf69c` also moves the engine amount by
`(count - cap / 2) * (2 * range / cap)`, the Feisar prototype's ability
([prototype-abilities.md](prototype-abilities.md), "The engine amount").

## Seen on the original (2026-12-21)

The craft were opened by overwriting `ShipModelData_IsUnlocked` (`0x812d16f6`) with `movs r0, #1;
bx lr` in the running Vita3K's memory; the save was not edited.

- **Feisar prototype, grid:** the meter's backdrop, ten empty segments and `FEISAR` where the
  thrust and speed bars are, no badge. Ours matches it at the same pixels.
- **Feisar prototype, thrusting:** the upper bar (`SpeedPadThrustBar`) crops with the thrust as
  ours does.
- **Feisar prototype, lit meter** (same day, one boot; the craft was put on speed pads by writing
  its body position, so the original's own pad code counted): the count read at `craft+0x5e0` and
  the yellow segments agreed in every frame looked at (7, 8, 10, then 8, 6, 5 and 4). Ours at a
  count of 4 draws the same segments and shapes.
- **Lap line:** the count went from 10 to 0 on the crossing into lap 2 and the meter emptied; it
  then lit again from the next pad.
- **Damage:** driving into walls, the count fell 10, 9, 8, 6, 5, 4 as the shield fell from 94 to
  92 %. So wall damage takes pads back (which `source` value it carries is still read by lineage).
  Weapon damage was not seen: the event has no weapons.
- The original's HUD shifts sideways while steering (its HUD sway), which moves the meter with
  everything else.
- **Qirex prototype, grid:** the `QIREX` badge above the ordinary bars, at the same pixels as ours.
- **Control** (the event's own Feisar, `data/reference/compare-page/2048-vita/empire-climb`):
  neither addition, on both sides.

## Ours

`oag_weapons::armament::CraftArmament::pad_meter` holds the cap for a craft whose file authors a
positive range; `oag_gameplay::pad_meter` holds the count on the `Ship` and `oag_raceplay`'s
`pad_meter` feeds it; `oag_hud::dialect_2048` draws the family. The logo rows are
`HudArt::ship_logos` in `oag_2048::hud`. The count is simulation state: it moves the engine
amount, and is hashed once it has moved.

## Omega

**Checked, applies, not wired.** Omega's `eboot-ps4-omega-eu-v107.bin` carries `SpeedPadBar%d`,
`SpeedPadThrustBar`, `SpeedPadThrustBarBG`, `ProtoTypeShipLogo` and
`number_of_pads_for_engine_amount`; its archive ships the same `HUD_speed_bars.xml` widgets and
`proto_HUD.gnf`, and `Feisar2048\4` authors the same `<SpeedPad>` (cap 10, range 250).
`oag_omega::hud::ART_2048` has `state_widgets_2048: false`, so ours draws none of the state
widgets there. The count and the engine law it drives are ported to Omega; only the meter is missing.
