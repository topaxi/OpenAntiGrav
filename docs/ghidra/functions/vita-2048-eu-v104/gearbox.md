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
(the per-craft distance factor, under the cue's own volume group,
[group-volumes.md](group-volumes.md)) times these gains. The doppler term on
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
| `Land_antigrav` | a height window ([below](#the-landing-cues)) | yes | yes |
| `ZONE_Land` | the same window, on a Zone craft | yes | no |
| `~ZONE_<team>_LowAcc`, `_G` | a Zone craft, race phases 1 to 3 | no | yes ([below](#the-zone-pair)) |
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
`Land_antigrav` has ([below](#the-landing-cues)).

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

2026-12-16, static reading; extended and wired 2026-12-17. **Law: 85. Height: 80.**

`*(*(ship + 0x5640) + 0x260)` is **the craft's centre over the ground**: a 10-unit ray from the
body's centre down the world's gravity vector, `10.0` on a miss
([hover-four-point.md](hover-four-point.md#the-ground-height-body0x260)). In the craft update, in
this order:

1. **The post**, the player's craft only and not in Zone or Detonator (`0x812cdb40` to
   `0x812cdb58`): with the flag `+0x76ba` set and the height `3.5` or less, post `Land_antigrav`
   (the five 2048 teams; any other hull posts `BLANKEVENT`, which no bank authors) and clear the
   flag. The three height branches (`2.5`, `3.0`, `3.5`) post the same cue at `1.0`.
2. **The cut**, every craft (`0x812cdbca`): with the arm `+0x76bb` set, a height of `5.5` or more
   sets `+0x76b8` and clears the arm.
3. **The arm**, every craft (`0x812cdc02` to `0x812cdc32`): strictly between `3.0` and `4.5`, set
   the flag and the arm and clear the cut.

So a craft held in `(3.0, 3.5]` posts on every update: nothing rate-limits the post
(`FUN_811b58cc`). The cue allows 2 copies and cuts the quietest (flags `0x18`, read from
`Ship_NGP.bnk`), so a repeat restarts one of them
([cue-instance-limit.md](cue-instance-limit.md)).

**The cut** (`0x812cd546` to `0x812cd5ac`) is **the player's craft only**: it sits, with the
reverse cut, in a block that `0x812cd47e` skips for every other (85), so a rival's flags are kept and
silence nothing. It runs before the gearbox's state machine: while the player's `+0x76b8`
is set the pedal is zeroed and the four band voices are stopped. It also clears a byte at `+0x76a8`,
whose reader is not read and which is not ported.

**The variables.** The post hands `{1, 1, view, 1}` (`0x812cd224` to `0x812cd248`, passed on by
`FUN_811b58cc` as the block `FUN_81263db8` copies), `view` being the craft's perspective word: 0
internal, 1 chase (80).

**`ZONE_Land`** (`FUN_812d3876`, the Zone bank) posts at a height of `3.0` or less (`0x812d3d44`)
on the same flag, which the craft update arms.

### What this port does

`Land_antigrav` and the cut are wired (`oag_sound::sfx`'s `gearbox.rs` and `gearbox/landing.rs`;
no post in Detonator or in an attract demo, where `FUN_810016e8` refuses it),
the law run on every other 60 Hz tick for the original's 30 updates a second. The height is cast
from the body's centre straight down (`oag_raceplay`'s `ground_height`); **that the original's
world vector is straight down is inference (65)**, its writer unfound.

**The scale.** 2048's own hover loop is HD's four-point rig
([hover-four-point.md](hover-four-point.md)), and HD's original rests its centre at 4.00 and rides
3.86 to 4.00 on a straight ([hd-ride-height.md](../../../physics/hd-ride-height.md)), inside the arm
window and above the post height. This port flies Pulse's two-point rig on 2048, which rides about
the same height at rest but bobs differently, so **which bumps post is our simulation's, not the
original's**. Measured, our Autopilot's driver, one lap of nine circuits (ticks 600 to 4,500),
posts while the road under the craft moves 0.25 or less over a second: 0 on seven, 23 on Arena and
4 on Cathedral (counted while the port integrated a craft in three sub-steps; not recounted since
2026-12-23, when 2048 took its own single Euler step). On Mall with the single step, ticks 1 to
4,500, in a race with opponents and weapons: landings at 353 (the hover rising through the window
at GO), 897, 1643, 2271, 2387, 3749 and 3969, and none on more than 600 level ticks. At 2271 the
road steepens and presses the craft from 3.7 to 3.5
(`crates/game/tests/landing_2048_ground_truth.rs`). The ticks move with the race: before a hit
damaged the struck craft alone there was one more at 3399, of the same kind.

**Not wired: `ZONE_Land`.** The original's Zone craft is expected to ride near `3.0`, on this cue's
edge (HD's Zone rig holds it just above 3.0 with a trailing ray; 2048's was not read), and this
port's flies the racing rig at about 4, so the cue would fire on other events than the original's.
It follows a 2048 Zone hover.

**Omega: checked, applies, not wired.** The 1.07 executable holds both strings (`Land_antigrav`
`0x01877406`, `ZONE_Land` `0x018a0d3e`) and posts `Land_antigrav` from the engine's update
([wwise-cues.md](../ps4-omega-eu/wwise-cues.md#the-engines-update)); its thresholds were not
re-read, and this port plays no engine on Omega.

**The flap cues on Omega: checked, applies, not wired.** `FUN_0130b8c0` posts them from the same
function; its control table was not re-read.

**Nothing is heard or captured from a running 2048.** A Vita3K read of
`*(*(ship + 0x5640) + 0x260)` over a race would confirm the rest height and the Zone one.

## The Zone pair

2026-12-21, static reading. **Law: 80. Effective pitch and gains: 70** (they rest on the call
order below). Wired (`oag_sound::sfx`'s `gearbox/zone.rs`). There are no bands, gears or crossfade
points: two loops, `~ZONE_<team>_LowAcc` and `_LowAcc_G`, held for as long as the race runs.

| Address | Name | Reading | Confidence |
| --- | --- | --- | --- |
| `0x812d3876` | `ShipZone_UpdateSound` | Posts the pair, writes its gains and pitch; `ZONE_Airbrake`, `ZONE_Land` for the player | 80 |
| `0x812c901e` | `Ship_RaiseZonePitch` | Vtable slot `0x84`: multiplies `ship + 0x7ac4` by 1.5 | 80 |
| `0x812d3fb0` | `ShipZone_Update` | The Zone craft's update (slot 3 of vtable `0x81516a04`); calls the above in race phases 1 to 3, else stops the pair | 75 |

`<team>` is `Feisar`, `Qirex`, `AGsystems`, `Auricom` or `Piranha` by the team record's name. Each cue
is posted while its handle (`ship + 0x11c98`, `+0x11c9c`) is zero, on the box emitter `ship + 0x7634`,
for every craft (no player gate). A `~` cue's instance stays on the emitter when its voices end
(`SoundEmitter_ServiceRequests`, `0x81260fd4`), so a loop an instance limit cuts is not posted again.

Gain is the craft's plain (`+0x7648`) or `_G` (`+0x764c`) lean gain times the race phase
(`race + 0x11d50`, [xp-award.md](xp-award.md); `RaceManager_Construct` writes `4`, the managers set `0`
to `4` through `0x811743e4`):

| Phase | Plain | `_G` |
| --- | --- | --- |
| 1, before the start | 0.3 | 0.2 |
| 2, racing | 1.0 | 1.0 |
| 3, finished | 0.1 | 0.2 |

Phases `0` and `4` stop the pair. When a finished race leaves `3` for `4` is not read, so this port
holds `3` for as long as the finished race is stepped (**chosen, not measured**).

The pitch word is `+0x7650 * +0x7ac4`. `+0x7ac4` is `1.0` from the constructor (`0x812c80a4`), and
**every Zone speed-class change multiplies it by 1.5**: `GameModeZoneRace_Update` (`0x812c4052`) walks
the 12-byte records at `0x81524efc` (`{zone, milestone line, class line}`), and at each record whose
zone is reached and whose class line is not `BLANKEVENT` (`Z_C_Class` to `Z_MX`) posts that line,
`Ship_Gear_up_PirProto`, and calls slot `0x84` on the Zone craft (80). Those zones are 2, 9, 17, 33,
40, 45, 50, 55, 60, 65, 70, 75, 80, 85 and 90, the boundaries of the stage ladder, so the word is
`1.5^(changes so far)`, clamped to `-1..1` (`FUN_81352dac`): from zone 33 a full lean bends the pair
all twelve semitones.

### The class step's two sounds

2026-12-21, static reading of `GameModeZoneRace_Update`. **Confidence 85** (the calls and the table are
read, nothing heard or captured from a running 2048). Wired (`oag_2048::race::ZONE_CLASS_ANNOUNCER`,
`zone_class_2048_ground_truth`).

- On the update that reaches a class record: `SpeechManager_Post` (`0x812678c0`) queues the class line
  (priority 1, speech bank `DAT_818c4df4`, `speech_zone_NGP.bnk` on a base circuit), then
  `Sound_PlayByName` posts `Ship_Gear_up_PirProto` out of the ship bank (`DAT_818c4de0`,
  `Ship_NGP_Zone.bnk`), with no emitter, then the pair's bend rises.
- Lines are streamed (`Bank::parse_streams`, `WOVO_MR_*.at9`) and open on a `0x1a` 0, passed as adding no
  wait (inherited from HD's handler, not read on the Vita).
- **The milestone line is one zone later than the class line** on the same table: `zone_5` sits at zone 6,
  `zone_40` at 41, so the two never share an update.
- Chosen: the base-circuit bank also plays on a pack circuit (the original reads `DLC1/speech_zone.bnk`
  there). Both lines wait their turn in the speech queue ([speech-queue.md](speech-queue.md)).
- The `zone_N` milestone lines are wired from the same bank at their `N + 1`
  (`oag_2048::race::ZONE_ANNOUNCER`, `a_2048_zone_milestone_posts_one_zone_late`).
- Omega: **checked, applies, not wired**. Its executable holds `zone_5` through `zone_100`, `Z_C_Class`
  and `Ship_Gear_up_PirProto`;
  the function that posts the class line is unread, and the one-shot is known there only from the countdown
  ([wwise-cues.md](../ps4-omega-eu/wwise-cues.md)).

**The lean law is the team box's.** `ShipZone_Update` calls the pair first and then `Craft_Update_q`
(`0x812cb4da`), which updates the lean (`Ship_UpdateLean`) and calls vtable slot `0xcc`, which the
Zone vtable fills with `ShipTeam_UpdateEngineCrossfade`. That function steps the same
`+0x7648`/`+0x764c` and writes `+0x7650 = -0.2 * |lean|`. It sees each new lean first, so the pair's
own `+/-0.05` step and `-0.1` factor, gated on the lean having changed, do not run. The port steps
the pair with the box's law.

**The voices.** The box emitter holds variable 2 = `2` (`NativeShip_Init` copies `ship + 0x55b4`, and
the Zone class's override `0x812d424e` calls it). Each cue keys one waveform twice, at 90 and 270
degrees, the second 3 ticks late, at variables `0` and `2` alike (no guard), with a bend range of 12
semitones each way and a limit of 2 copies, cutting the quietest, so a full lean of 1.3 lowers the pair
about 3 semitones. Read from `Ship_NGP_Zone.bnk` for all five teams
(`sfx_xfade_2048_ground_truth`).

**This port's choices:** the band level and distance factor are the gearbox voices'; a Zone craft's
phase 3 is our finished race. Law and limit tests: `sfx::gearbox::zone::tests`.

**Offline**, `--race --event "2048 - Event 3-2" --autopilot --seed 1 --ticks 3600`, without and with
the pair (a solo craft, so no limit binds): left RMS 0.2423 to 0.2450, right 0.2404 to 0.2431, peak
0.950 both (the limiter's ceiling), pre-limiter peak 2.31 to 2.33, deepest limiter gain 0.411 to
0.408, limited frames 607,288 to 640,051 of 2,880,000; the two files differ by 0.0496 RMS. The same
run of the non-Zone `2048 - Event 1` is byte-identical. Not heard against a running original.

**Omega: checked, applies, not wired.** The 1.07 executable holds all ten `~ZONE_` names
(`0x018a0c25` onward) beside `ZONE_Airbrake`; its law was not read, its banks are Wwise, and this
port plays no engine on Omega.

