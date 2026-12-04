# 2048's engine gearbox

Program `/2048/eboot-vita-2048-eu-v104.elf` (v1.04). 2026-12-04, lane
`sfx-2048-omega`. Static reading of `ShipTeam_UpdateEngineCrossfade`
(`0x812cd154`, [crossfader.md](crossfader.md)), its constructor
(`FUN_812c7e2c`) and the voice start (`FUN_812609a4`), with the cue names
checked against the shipped banks. Nothing was run on a Vita.

**State machine: 80. Initial values: 85. Trigger conditions of the press and
release sounds: 75. Voice levels: chosen, not measured.**

The port is `oag_sound::sfx` (`gearbox.rs`). Offsets below are the byte offsets
of the ship object; the decompiler's `param_5[n]` is word `n`, byte `4n`
(`param_5[0x1dac]` is byte `0x76b0`).

## The inputs

| Value | Where | Confidence |
| --- | --- | --- |
| speed field | `3.6 * *(*(ship + 0x5f84) + 0x428)`, the crossfade's channel 0 quantity | 82 |
| pedal | `FUN_811c40f6(ship)`, `0..100`; forced to `100.0` when `*(*(ship[0x1590] + 0x80) + 0x486)` is set | 70 |
| player | `*(i32 *)(ship + 0x58dc) == 0` | 70 |
| race phase | `*(i32 *)(race + 0x11d50)`, `1` before the start, `2` racing ([xp-award.md](xp-award.md)) | 70 |
| internal view | `DAT_818c6308` (`FUN_81265064` writes it, `FUN_81265070` reads it): set when the camera mode (`+0x3c`) is `5` and the camera follows this ship | 65 |

Reverse speed (the velocity along the craft's forward below `-5`) forces the
player's pedal to zero and stops the Acc voices, and a flag at `+0x76b9`
(writer unread) does the same. Neither is ported.

## The state machine

`B` is the speed field, `P` the pedal. The thresholds are `30` (engage), `300`
(press sound) and `700`.

- `P > 0 && B > 30`: accelerating (`+0x769c = 1`, `+0x769d = 0`).
- `P > 0 && B < 30`: the four band voices stop; nothing else changes.
- `P == 0 && B < 30`: gear `1` (`+0x76b0`), idle (`+0x769d = 1`), voices stop.
- `P == 0 && B >= 30`: decelerating, the Acc start is re-armed.

While not idle, each tick:

- **Accelerating:** re-arm the Dec start. If the gear is non-zero and the Acc
  start is due, stop all four voices and start the Acc pair of the gear. If the
  Acc plain voice has ended, the gear goes up; past `5` it returns to `4`, and
  the Acc start is due again. So a held pedal plays Low, Mid, High, High,
  vHigh and then alternates High and vHigh.
- **Decelerating:** the same with the Dec pair, and the gear goes down, never
  below `1`.

The gear's band, not the speed, picks the cue: gears `1..5` are `Low`, `Mid`,
`High`, `High`, `vHigh`. Speed only gates the box. The alternate is
`rand() % 3 + 1`, one draw shared by the plain and the `_G_` voice. The names
are `LowAcc_%d` and `LowAcc_G_%d` (and the other bands) formatted into
`~Ship<N>_%s`, with `N` by the team record's name string: `Feisar2048` 1,
`Qirex2048` 2, `Piranha2048` 3, `Auricom2048` 4, `AG_Systems2048` 5. A hull of
any other name gets no gearbox.

Band voices are started for **every** ship, with no player gate. The handle of
a name starting with `~` is stored through the pointer passed to the start
(`FUN_812619f4`); "has ended" is `FUN_81261bf6` on that handle.

## Gains

The plain voice's gain is `+0x7648`, the `_G_` voice's `+0x764c`; the
constructor sets them to `1.0` and `0.0`. Each tick the value `*(ship + 0x6098)`
(the one channel 4 is `70 *`) moved since the last move, the plain gain takes
`+0.05` for a rise and `-0.05` for a fall and the `_G_` gain the opposite,
both clamped to `0..1`. A third value, `-0.2 *` that value, is written to each
voice's `+4` word; what the word does is unread and it is not ported.

**Chosen, not measured:** this port moves the gains on the throttle (the writer
of `+0x6098` is unfound), and the level of a voice is the crossfade engine's
(`ENGINE_BUS_RATIO` times the per-craft distance factor) times those gains.

## One-shots

| Cue | When | Player only | Ported |
| --- | --- | --- | --- |
| `INT_gearchange` | before every pair start, from the internal view | yes | yes |
| `Ship_Gear_up` | every Acc start | yes | yes |
| `Ship_Gear` (gain 0.5) | every Dec start | yes | loads nothing |
| `xpress` / `xpress_low` | pedal reaching `100` while armed, `B > 300` / `B <= 300`, phase above 1 | yes | yes |
| `xrelease` | pedal reaching `0` while armed | yes | yes |
| `flaps_l`, `flaps_r` | a pad button of the control scheme | yes | no |
| `Land_antigrav` | a window on `*(ship[0x1590] + 0x260)` | no gate read | no |
| `c_AfterburnerIg` | not called from this function | | no |
| `BLANKEVENT` | follows each press and release | | authored nowhere |

`Ship_Gear` runs `[30, 08 * 7]`, and its seven child records name no cue and
no index, so it starts no waveform in this bank.

`flaps_*`: `FUN_8122d1e0` reads the pad's pressed state for a button index
from a per-player table (`DAT_818a5058`, stride `0x144`), copied from
`DAT_818a50f8` by `FUN_811a1206`: entry `10` (button `8`, `l1`) or `11`
(button `7`, `square`) plays both cues, entries `5` and `6` (both unbound in
the table read) play one each. The `r1` entry is not read here, so which
action this is on the default scheme is unsettled and the cues are not wired.
The button numbering is `FUN_8122cfbe`'s.

`Land_antigrav`: `+0x260` also opens and closes a cut (`+0x76b8`) that silences
the box; what the value counts is unread.

## The bank

Counted over the 251 names this function can start (the 240 band names and
eleven one-shots) in `Ship_NGP.bnk` (`sblk_v5_hashed_names_ground_truth`):
**249 resolve**, `c_AfterburnerIg` and `BLANKEVENT` do not. `Ship_NGP_Zone.bnk`
resolves only `c_AfterburnerIg`, so a Zone race has no gearbox, and
`shipHD.bnk` resolves `flaps_l`, `flaps_r` and `c_AfterburnerIg`.

## Checked against Omega

*Checked, applies, not wired.* Omega builds `~Ship1_%s` to `~Ship5_%s` over the
same `LowAcc_%d`, `MidDec_G_%d`, `vHighAcc_%d` bands (`FUN_0130b8c0`,
[wwise-cues.md](../ps4-omega-eu/wwise-cues.md)), but posts them as Wwise events
with game parameters, and its team mapping adds the HD teams. Its own state
machine is unread.
