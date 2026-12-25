# The wrong-way warning on 2048 and Omega

**Binaries:** `eboot-vita-2048-eu-v104.elf`, `eboot-ps4-omega-eu-v107.bin`. Read 2026-12-24 in
Ghidra, static, not watched running. What it means and the other titles:
[wrong-way.md](../../../gameplay/wrong-way.md).

| Address | Name | Kind | Confidence |
| --- | --- | --- | --- |
| `0x81156bd6` | `Hud_UpdateWrongWay` | function | 88 |

## `Hud_UpdateWrongWay` (`0x81156bd6`)

Args: `(float dt, hud)`. Called by the HUD update `FUN_8115c2d8`. HD's function
([hud-message-triggers.md](../ps3-hdfury-eu/hud-message-triggers.md)) with these fields: raw
flag `*(hud+0x3c)+0x54`, shown `hud+0x88`, held `+0x8c`, age `+0x90`, phrase `+0xc0`
(`IG_HUD_WRONG_WAY`), widget `+0x200` (`WrongWay`), HUD index `+0x110`, voice latch
`0x8151f4ac + index * 4`.

- **Delay.** `0.5`, but `2.0` when `GameMode_IsZoneFamily` holds and the raw flag is set. The
  way out stays `0.5`.
- **Blink.** `(int)(age * 1.5) & 1`.
- **Cue.** With no current event object: `GameMode_IsHdLineage` posts `WRONGWAY`, anything
  else nothing. With one: `WrongWay_NGP`, unless `GameMode_IsKind(mode, 1)`, an Elimination,
  which posts nothing. Both from `DAT_818c4df0`, the track loader's weapon bank
  ([weapon-cue-sites.md](weapon-cue-sites.md)).
- **Widget.** Blanked (flag 4 cleared) in an Eliminator-family race of the HD lineage. The rest
  of the function fits `WrongWayFrameLeft`, `Middle` and `Right` round the text.

## Omega

Inlined in the HUD update `0x0126b030` (`ZoneHud_Update`), `0x0126ef47` to `0x0126f38e`: raw
flag `*(hud+0x78)+0x54`, shown `hud+0xcc`, held `+0xd0`, age `+0xd4`.

- The delay is `0x0186e768[raw]`, `{0.5, 2.0}`, in a Zone race (`event+0x21c == 0`, or the Zone
  circuit list), else `0x0185f0b8` = `0.5`. The blink is `0x0185f118` = `1.5`.
- The cue is `WrongWay_NGP` (`0x01873412`) with an event object whose kind (`+0x21c`) is not 1,
  and `WRONGWAY` (`0x0187341f`) without one in a mode below `0x17`.
- Each light also calls the rumble with preset `0x11` (`0x0126f314`), as HD's does.
- Which of Omega's Eliminators carry an event object is not traced, so ours keeps every one of
  them quiet. Unread, one trace of `0x01ea7bc0`'s writers away.
- Modes 8 and `0x14` below `0x17` skip the frame, as HD's do.
