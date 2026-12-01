# Omega's pickup widget table is HD's, and Pulse's

Static read of `eboot.bin` (Omega EU) on 2026-10-30, lane `pickup-fade-titles`. Not run live
(shadPS4 has no memory readout).

| Address | Name | Confidence |
| --- | --- | ---: |
| `0x0193f750` | `g_hud_pickup_widget_table` (data, 14 rows of `0x20` bytes) | 90 |

## The table

14 rows, each: an 8-byte name pointer (row 0 `0x01811056` = the string `PickupBackground`, rows 1-13 the
weapon icon names), an 8-byte widget slot (zero until bound), then four 32-bit words: the icon word,
the backdrop word, `1.0f`, `1.0f`. Read at `0x0193f750` for `0x1c0` bytes: row 0 both words
`0xFFFFFFFF`; the backdrop words of rows 1-13 are `0x80BE1E69` (rows 1, 2, 3, 7, 10, 11, 12, 13),
`0x801CBC1C` (4, 5, 6) and `0x802B1CBC` (8, 9), the same thirteen words as Pulse's table
([pickup-colour.md](../psp-pulse-usa/pickup-colour.md)) and HD's
([hd-pickup-table.md](../ps3-hdfury-eu/hd-pickup-table.md)).

The binder `FUN_0126c020` stores the table's widget slots (xrefs to `0x0193f750` and `0x0193f758` at
`0x0126e892`, `0x0126e8ac`, `0x0126e8ea`, `0x0126e948`), and the HUD update `FUN_0125e9b0` (a 7,249-line
decompile covering the whole in-race HUD) reads the table's rows (xrefs at `0x01264113`..`0x012650bc`,
`0x012647e1`, `0x01264cf1`). I did not rename either function; the rate is read below.

## The fade (read 2026-11-04, `pickup-backdrop-closeout`)

Static, from the decompile of `FUN_0125e9b0` in the base `eboot.bin` program
(`/omega/eboot-ps4-omega-eu.bin`); no live value, because shadPS4 has no memory readout. The table's
row reader sits in the pickup tail (`param_2 + 0x18c` selects the HUD's table copy):

- `fVar82 = param_1 * 1.5`, the step the timers gain per update (`param_1` is the update's `dt`; it is
  the only float argument), **rate `1.5`**, the same as HD's `Hud_UpdatePickupBar` and 2048's
  `FUN_81154172`, where Pulse has `1.2`. Confidence **80** (static; `param_1` being `dt` is read off its
  other uses, not traced to the caller).
- The held timer is `vminss(T + step, 0.5)` (`0x3f000000`), the cap HD and Pulse share.
- The backdrop word is read at `row * 0x20 + hud * 0x1c0 + 0x193f764`, the table's backdrop word
  (`0x193f750 + 0x14`), and scaled through a sine step (`_FSin(x * 9.424778)`, `3 pi x`) plus an
  `expf((x * -150 + 37.5) * (x * 6 - 1.5))` bump, the shape HD builds from `FUN_00676fe8` and
  `FUN_00677528`. The nothing-held branch writes `0x5affffff5affffff` over the backdrop's four corners,
  HD's idle word.
- The per-row timers and the hold are unread here; the patch 1.07 program's copy of the function
  (addresses move, [patch-v107-addresses.md](patch-v107-addresses.md)) was not read.

## Verdict

Omega: **ported, wired 2026-10-30** (static, confidence 90 for the table, unread for the fade). It
inherits HD's behaviour, which carries Pulse's table: the held backdrop takes the table word through
the fade at rate `1.5`, **read in `FUN_0125e9b0`** (static, confidence 80, above; no Omega frame was
taken, shadPS4 race shots being untrusted, and its hold and fade-out stay inherited from HD). The 2048
half of the cross-check: [pickup-backdrop.md](../vita-2048-eu-v104/pickup-backdrop.md) (**the same
table and update, a `1.5` rate; ported**, and 2048 itself draws no coloured backdrop, which Omega's
layout has not been checked for).

## The 2048-mode icon rects (2026-12-01, `omega-2048-held-icon`)

**Omega's executable carries 2048's own held-icon table and doubles it.** Static read of both `eboot.bin`s with a
linear disassembly (the GUI was down; no function or data is renamed). Confidence **90** on the table and the
doubling, **80** on the size rule (the two getters were not read themselves).

**The table.** Rows of four `u32` (`U, V, W, H`), row 0 zero, rows 1 to 11 by the executable's weapon id. The twelve
rows are byte for byte the Vita's `g_pickup_icon_uv_table`
([pickup-icon-uv-table.md](../vita-2048-eu-v104/pickup-icon-uv-table.md)), in **Vita** atlas pixels.

| Package | Row 0 address | Row 1 file offset |
| --- | --- | --- |
| Base (v1.00) | `0x0183d0a0` | `0x8421a0` |
| Patch (1.07) | `0x018a2df0` | `0x8a8230` |

Ids 1 to 11 name Rockets, Missile, Quake, Turbo, Shield, Autopilot, Plasma, Mines, Bomb, Cannon, LeechBeam: read off
the caption string table `0x01914a00` (`FE_ROCKETS` ... `FE_LEECHBEAM`), which the same function indexes by `id - 1`.

**The update, `FUN_012bba20` (base), `0x012bca13` to `0x012bcd32`.** The row is loaded as four integers, converted to
`f32`, **added to itself** (`vaddps xmm0, xmm0, xmm0` at `0x012bcd2e`) and written to `PickupIcon + 0x128`. Then the
icon's size is `hud + 0x158` times the pop-in width and `hud + 0x15c` times the pop-in height (`+0x108`, `+0x10c`),
where the binder `FUN_012b8e90` (`0x012ba530`-`0x012ba55c`) caches the two from `PickupIcon`'s own width and height
getters (`vtable + 0xa0`, `+0xa8`). The binder also stores the slot as `PickupBgFrame`'s centre plus `2.0` in x
(`0x012babdb`-`0x012bac4c`), the Vita's law.

**Against the files.** `2048_hud\HUD_pickups.xml` authors `PickupIcon` at `U=12 V=402 TxtrWidth=170 TxtrHeight=172`
(twice the Vita's `6, 201, 85, 86`) and `width=63.75 height=64.50` (the Vita's `85 x 86` times 0.75), on
`HUD_2048.gnf` (2048x1024, twice `HUD_2048.gxt`'s 1024x512). All eleven doubled rects land on a disc of that atlas
with the same pictogram as the Vita's at the single rect (checked by eye, and for coverage and uniqueness by
`omega_hud_ground_truth`). The atlas is repainted: the picture is not the Vita's pixels.

**Not modelled.** Id 1 (Rockets) reads a second table instead, indexed by a tier at `+0x4a0`: rows 1 to 3 at
`0x0183d180` are `(203, 201)`, `(203, 301)`, `(301, 301)` (base), where the Vita's second table was read as
`(399, 301)`, `(203, 201)`. Ours draws row 1 of the main table, as on 2048.

**Wired** as `oag_omega::hud::PICKUP_ICON_UV_2048`; the frame tint and 8 Hz blink are drawn by 2048's own code and
**inherited from 2048**, not read here. 2048's state-gated widgets (`SpeedBar0`-`4`, `ThrustBar`, `PilotAssist`,
`ZoneLight0`-`9`) stay off on Omega (`HudArt::state_widgets_2048`): unread. Tests:
`omega_pickup_icon_table_ground_truth` (both executables' bytes),
`omega_hud_ground_truth::a_2048_era_circuit_draws_2048s_hud_and_an_hd_era_one_keeps_hds` (every weapon drawn).
No original frame with a held pickup in 2048 mode exists.

