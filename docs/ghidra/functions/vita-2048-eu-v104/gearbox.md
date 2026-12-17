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

### The reverse cut

The player's craft only. When the velocity (`*(ship + 0x5f84) + 0x90`) along the
matrix's forward row (`+0x28`) is below `-5`, the pedal `+0x767c` is zeroed and
the two Acc voices (`+0x7660`, `+0x7664`) are stopped (`0x812cd4d0` to
`0x812cd544`; confidence 85). It runs after the autopilot's forced `100.0`, so
it overrides that. Ported (`Action::StopAccel`, `REVERSE_SPEED`).

A flag at `+0x76b9` (writer unread) does the same and also disarms the press and
release sounds (`0x812cd5ae` to `0x812cd5f4`). It is not ported.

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
| `flaps_l`, `flaps_r` | an air-brake press ([below](#the-flap-cues)) | yes | yes |
| `ZONE_Airbrake` | the same press, on a Zone craft | yes | yes |
| `Land_antigrav`, `ZONE_Land` | a height window ([below](#the-landing-cues)) | yes | no |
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

## The flap cues

2026-12-16, static reading. **Trigger, cues and levels: 85.** Wired (`oag_sound::sfx`'s `flaps.rs`).

The craft update tests four slots of the player's control table as one `else if` chain: `10` (both
cues), `5` (`flaps_l`), `6` (`flaps_r`), `11` (both). Each is a button index looked up in the pad's
**pressed** mask (`FUN_8122d1e0`, `pad + 0x6013`, written by `FUN_8122c20c` as held and not held the
update before). The pad's auto-repeat, which would post a held shoulder button again after 0.4 s and
every 0.12 s, is switched off for a race (`FUN_8122d2a0(pad, 0)` at `0x811492b0`,
`Backend/General/BackendRoot.cpp`; the front end switches it on). So one press posts once.

**The table** is one record of `0x144` bytes per player at `0x818a5008`, buttons numbered by
`FUN_8122cfbe` (4 circle, 5 triangle, 6 cross, 7 square, 8 `l1`, 9 `r1`, `0xc` `l3`):

| Offset | Holds |
| --- | --- |
| `+0x00` | the `wipeout` preset, also `motion`'s: slot 0 thrust (cross), 1 fire (square), 2 absorb, 3 look back, 4 camera, 5 left air brake (`l1`), 6 right (`r1`), 10 and 11 unbound |
| `+0x50` | the active table, what the flap chain reads |
| `+0xf0` | the `racer` preset: thrust `r1`, fire cross, slots 5 and 6 `l3` (no such button on a Vita), 10 `l1`, 11 square |

The slot names come from the control-list screen (`0x81086500`, `OPT_CTRL_LAB` for 5 and
`OPT_CTRL_RAB` for 6). The options screen copies a preset into `+0x50` (`FUN_81135e62`) and saves it
as `FuryControlMapping%d`; boot and a fresh save copy the `racer` preset (`FUN_811a1206`,
`FUN_811a1126`). Which preset the scheme word `DAT_818a5098` holds by default is unread. In every preset
an air-brake button raises the cue: slot 5 or 6 one side, `racer`'s 10 or 11 both.

**The post** is `FUN_811b58cc`: the player's craft only (`+0x58dc == 0`), race phase `1` or `2`
(so the grid's countdown is heard too), and `FUN_810016e8` false. The craft update adds
`FUN_810018d4 == 0`: false for mode ids 6 (Zone), 13, 14 (Detonator) and 21
([ships-effects.md](ships-effects.md)) and for one session check, so this port posts no `flaps_*` in
Zone or Detonator and has no mode 13 or 21. `FUN_810016e8` is mode id 2 or the attract mode; this
port's demo presses no button. The post reaches SCREAM through `FUN_81263db8` with **no emitter**, at
a volume of `0.7` while the speed field is `80` or less and `1.0` above.

**It hands over no cue variables.** `FUN_811b58cc` passes its caller's second stack word to
`FUN_81263db8`, which copies four variable bytes from it only when it is non-null. At each
`flaps_l`/`flaps_r` call (`0x812ce924`, `0x812ce976`, `0x812ce9cc`, `0x812ce9ea`) and each
`ZONE_Airbrake` call (`0x812d3dec`, `0x812d3e3c`, `0x812d3e8e`) that word is `0`. So every view reads
variables of zero (confidence 85; SCREAM's own default for them is taken from the other cues'
reading). Two send levels go with the post (`0.4` in slot 1; `0.5` in slot 0 while `FUN_81211522`
holds) and are not ported.

A Zone craft's update (`FUN_812d3876`) posts `ZONE_Airbrake` once for any of the four slots, at `0.7`
below a speed field of `10` and `1.0` from it. `flaps_l`/`flaps_r` are in `Ship_NGP.bnk` and not in
the Zone bank; `ZONE_Airbrake` is in `Ship_NGP_Zone.bnk` alone. No rival posts either.

**The voices.** The records have flags `0`, so no instance limit
([cue-instance-limit.md](cue-instance-limit.md)). At variable 2 = 0, `flaps_l` keys one voice at
270 degrees (left) and `flaps_r` at 90 (right), each one of 10 waveforms bent by the list's draw. The
same list runs a modulator (opcode `0x04`) that turns the voice by up to 17 degrees twelve times a
second and rests between ([handler-modulators.md](handler-modulators.md)); this port plays it.

**This port's choices:** the Veteran scheme posts on `L` and `R`, left alone when both go down on one
tick, as the `else if` chain does; Novice (ours, no such scheme in 2048) posts on `R`, each side the
steering brakes.

**The mix**, one flying lap and the line's approach on the default circuit, the Autopilot's driver,
air brakes pressed every 4 s, offline mixer, without to with the cue
(`OAG_SWEEP=1 OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all -E
'test(/^flaps_2048_ground_truth::the_mix_over_a_lap/)' --no-capture`):

| | ticks, presses | pre-limiter peak | deepest gain | limited frames | RMS whole | RMS, 1 s after each press |
| --- | --- | --- | --- | --- | --- | --- |
| team | 8,741, 35 | 2.93 to 2.93 | 0.324 to 0.324 | 1,642,479 to 2,555,466 | 0.225 to 0.225 | 0.227 to 0.228 |
| Zone | 7,189, 28 | 1.06 to 1.32 | 0.892 to 0.720 | 22,322 to 47,534 | 0.079 to 0.108 | 0.081 to 0.173 |

So the team cue adds little to a loud mix, and `ZONE_Airbrake` (authored volume 64) doubles the RMS
of a Zone race's quieter one for the second after a press. Nothing is heard against the original.

## The landing cues

2026-12-16, static reading. **Law: 80. Not wired: see the last paragraph.**

`*(*(ship + 0x5640) + 0x260)` is **the craft's height over the ground**: `FUN_811d0c4c` casts a
10-unit ray down from the craft's matrix translation, and `FUN_811d0638` stores its distance to the
hit, or `10.0` when it misses. In the craft update, each update in this order:

1. with the flag `+0x76ba` set and the height `3.5` or less, post `Land_antigrav` (the five 2048
   teams; any other hull posts `BLANKEVENT`, which no bank authors) and clear the flag;
2. with a height between `3.0` and `4.5`, set the flag and the cut's arm `+0x76bb`, and clear the cut
   `+0x76b8`.

With the arm set, a height of `5.5` or more cuts the gearbox (`+0x76b8`). `ZONE_Land` (`ZONE_Land`
in the Zone bank) posts from `FUN_812d3876` at a height of `3.0` or less on the same flag, which only
the craft update arms; the Zone craft's vtable carries both (`0x81516ad0`; that both run each update is
read from the vtable alone, 65).

**Why it is not wired.** This port's 2048 craft, measured with a down-ray of 10 from the body's own
position and up axis, averaged `4.10` over 3,780 ticks of one Autopilot run on the default circuit,
717 of those ticks at `3.5` or less and 480 between `3.0` and `3.5`. The law above, run over those
heights, posts 481 times in 63 s at every tick and 237 times at every other tick. The comparison is
not proven: the original's ray starts at the translation of the node at `+0x270` and runs along a
vector of the object at `+0x268`, and neither is tied to this port's body position and up (confidence
of the comparison, 50). The explanations that fit: the original's steady height is different (above
`4.5` only a compression would arm and then fire), it bobs less, or its quantity is measured from a
different point. A live read of `*(*(ship + 0x5640) + 0x260)` over a Vita3K race settles it.

**The flap cues: checked, applies, not wired.** Omega's `FUN_0130b8c0` posts them from the same
function ([wwise-cues.md](../ps4-omega-eu/wwise-cues.md#the-engines-update)); its control table was not
re-read, and this port plays no engine-update cue on Omega. **The landing cue: checked, applies, not
wired**, for the same two reasons and the height question above.
