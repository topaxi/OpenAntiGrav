# 2048's engine gearbox

Program `/2048/eboot-vita-2048-eu-v104.elf` (v1.04). 2026-12-04, lane
`sfx-2048-omega`. Static reading of `ShipTeam_UpdateEngineCrossfade`
(`0x812cd154`, [crossfader.md](crossfader.md)), its constructor
(`FUN_812c7e2c`) and the voice start (`FUN_812609a4`), with the cue names
checked against the shipped banks. Nothing was run on a Vita.

**State machine: 80. Initial values: 85. Trigger conditions of the press and
release sounds: 75. Gains and pitch of the band voices: 88 (2026-12-15, the same
law in Omega's build). Voice levels: chosen, not measured.**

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

## Gains and pitch

Read again at instruction level 2026-12-15 (`0x812ced58` to `0x812cee3e`). All of it follows
`x = |*(ship + 0x6098)|`, the size of the craft's **steer lean**, which is not the pedal
([2048-xfx.md](../../../formats/2048-xfx.md#the-steer-lean)), against its value the last time it
moved (`+0x7688`):

| `x` | plain gain `+0x7648` (starts 1.0) | `_G_` gain `+0x764c` (starts 0.0) |
| --- | --- | --- |
| above the last | `-0.05` | `+0.05` |
| below the last | `+0.05` | `-0.05` |
| the same | unchanged | unchanged |

both clamped to `0..1`. So the `_G_` voice comes in while a craft leans into a turn and gives way
to the plain one as it levels. (An earlier reading of this page had the direction reversed and the
value as the pedal's.)

**Pitch.** When `x` moved, `-0.2 * x` goes to `+0x7650` and from there to each voice's `+4`.
`FUN_81261e9c` adds the doppler term to it and stores the sum at `+0x20` of SCREAM's parameter
block, with bit `2` of the block's flags set on a start (`0x2622fe`, `orrs #0xe`) and on an update
(`0x26222c`). `FUN_81352dac` clamps it to `-1..1` into the handle's `+0x154`, and
`Scream_ComputePitchRatio` (`0x8135718a`, 85) makes it `2^(units / 1536)`, `units` being the
word times the waveform's own bend range, the down range for a negative word. 1,536 units is twelve
semitones of 128. So the word is **a share of the waveform's authored bend range**, and a lean
lowers the note of a cue that authors one: Feisar's 48 band cues bend by 4 semitones, so a full stick on
a `shipAmount` of 1.3 lowers them by about one, and the other four teams' 192 author none and hold
their pitch (counted over the shipped bank).

The port takes both. **Chosen, not measured:** the gain step is half of `0.05` a 60 Hz tick, for
the 30 updates a second 2048 draws at; the level of a voice is the crossfade engine's
(`ENGINE_BUS_RATIO` times the per-craft distance factor) times these gains. The doppler term on
the band voices is not ported.

## One-shots

| Cue | When | Player only | Ported |
| --- | --- | --- | --- |
| `INT_gearchange` | before every pair start, from the internal view | yes | yes |
| `Ship_Gear_up` | every Acc start | yes | yes |
| `Ship_Gear` (gain 0.5) | every Dec start | yes | yes |
| `xpress` / `xpress_low` | pedal reaching `100` while armed, `B > 300` / `B <= 300`, phase above 1 | yes | yes |
| `xrelease` | pedal reaching `0` while armed | yes | yes |
| `flaps_l`, `flaps_r` | a pad button of the control scheme | yes | no |
| `Land_antigrav` | a window on `*(ship[0x1590] + 0x260)` | no gate read | no |
| `c_AfterburnerIg` | not called from this function | | no |
| `BLANKEVENT` | follows each press and release | | authored nowhere |

`Ship_Gear` is a `0x30` group of seven `0x08` records, one alternate each, every record naming its
child by hash alone: cues 66 to 72 of the same bank (95, walked over the shipped bank). The group's
record is `[7, 1, 1, 6]`: count, stride, mode and history. `FUN_8134f1b4` ("Random Play Ex") in mode 1
with a history of the count less one is a shuffle bag: it draws among the alternates not yet played,
works out the last one left, then clears the history and starts again (88). The port draws the same
way. One approximation: the walk applies the parent cue's volume (120) and the record's (127), not the
child cue's own (110), which the shared reader drops for every child.

**Which voices: cue variable 2, which is always 2 here (88, static).** Each alternate of `Ship_Gear`
and of `Ship_Gear_up` opens with two `0x22` guards on variable 2 and authors three versions:

| Variable 2 | `Ship_Gear` | `Ship_Gear_up` |
| --- | --- | --- |
| 0 | a pair at 90 and 270 degrees, the second five 240 Hz sequence ticks late | a pair at 90 and 270, together |
| 1 | a pair at 30 and 330 degrees, the same delay | a pair at 30 and 330, together |
| 2 and above | one voice at 0 degrees | one voice at 0 degrees |

The box posts on its own emitter, `ship + 0x7634`, not on the craft's (`ship + 0x5580`). An emitter's
update copies its four variables (`+0x8c` to `+0x98`) into each voice (`FUN_81260fd4` into
`FUN_81261e9c`, where a negative one leaves the voice's zero), as on HD
([cue-variables.md](../ps3-hdfury-eu/cue-variables.md)). For variable 2:

- the ship constructor (`FUN_811c82dc`) sets the craft's perspective word `ship + 0x55b4` to `2`;
- the team constructor, which calls it, copies that word into the new box emitter's `+0x94`
  (`0x812c8530`);
- the per-frame perspective (0 cockpit, 1 chase, 2 others) is stored in the craft's emitter alone
  (`0x812cd218`, `0x812cef56`). None of the uses of `ship + 0x7634` found by its offset writes `+0x94`
  again.

So the player hears the centred version in every view. The 240 band cues and the press,
release and `INT_gearchange` cues have no such guard (walked at 0, 1 and 2, the same voices).
`Land_antigrav` has, and is not wired.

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

*Checked, applies, not wired.* Omega's `FUN_0130b8c0` is this function with Wwise in SCREAM's
place ([wwise-cues.md](../ps4-omega-eu/wwise-cues.md#the-engines-update)): the same band names, gains,
`-0.2 * x`, lean and class factors. What differs: the 1.07 executable no longer holds the strings
`Ship_Gear`, `Ship_Gear_up` or `INT_gearchange` (the base executable does), its team mapping adds the
HD teams, and the crossfade is five Wwise game parameters.
