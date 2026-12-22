# 2048's volume groups

Binary: `eboot-vita-2048-eu-v104.elf`. Read 2026-12-21.

Each cue of a 2048 bank names the volume group it plays in, and `GlobalAudioConfig.xml`
authors one gain per group for each game state. The level of a voice is linear in both.

## The cue's group

The 12-byte `SBlk` cue record holds the group at `+0x01` (volume at `+0x00`). Confidence 85:
the byte is read by the voice level function below as the index into the group table, and the
census of the shipped banks files every family where the XML comment says (speech `user1`,
weapons `user3`, pads `user4`, contacts `user6`, engine `user7`, environment `user8`). A child
cue carries its own byte, so an explosion's children can sit in another group than the cue that
posted them.

`userN` is group `N + 2` (confidence 90): the table at `0x814c56bc` that `FUN_812650c2`
walks for `i` in 1..16 reads 3, 4, 5, ... 18, and music (index 0) is group 1.

| Bank (`Data\audio\sound\`) | Group bytes its cues carry |
| --- | --- |
| `Ship_NGP.bnk` | 0, 6, 8, 9, 12 |
| `Ship_NGP_Zone.bnk`, `shipHD.bnk` | 0, 3, 4, 8, 9, 12 |
| `Weapons_NGP.bnk` | 0, 4, 5, 6, 7, 11 |
| `speech.bnk` | 3, 11 |
| `speech_zone_NGP.bnk` | 0, 3 |
| `Speech_NGP.bnk` | 3, 15 |
| `frontend.bnk` | 16 |
| `crowd_NGP.bnk` | 12 |
| `generaltrack.bnk` | 10 |

Bytes 0 to 2 are not a `userN` group. `SoundManager_Update` sets groups 0 and 2 to the SFX
level alone, so such a cue plays at the SFX slider. Guarded by
`every_2048_race_bank_files_its_cues_in_the_authored_groups`.

## The voice level and the live values

- `FUN_81356c4c` (voice level): voice `+0x30` times the group table `0x8153bca8[group]`,
  times `0x8153bdb0[g]`, times the master `0x8153bca4`, times the handler's scales
  (confidence 80). `FUN_81356774` writes a group's value unchanged, so the gains are linear.
- `AudioConfig_Load` (`0x8126571a`) parses `ParameterMaps` into one 0xbc-byte record per
  state at `0x818c4fec`: `transition_speed` (clamped to 1e-5..1), `music`, `user1`..`user16`
  (confidence 85).
- `FUN_812650c2`, called from `SoundManager_Update` (`0x81263432`): group `userN` = live value
  times (1 - ducker) times the SFX level, clamped. `FUN_8126515a` does the same for music.
- `FUN_81264d84`, once per update: each live value moves to the active state's target by that
  state's `transition_speed`, `live += (target - live) * speed`. 2048 updates 30 times a second
  ([gearbox.md](gearbox.md)), so this port steps `1 - sqrt(1 - speed)` a 60 Hz tick.
- `FUN_8126507c` sets the active state (`0x818c5978`); entering PreRace zeroes the live values.

## Which state is active

State indices: 0 FrontEnd, 1 PreRace, 2 Countdown, 3 RaceNormal, 4 RaceCriticalEnergy,
5 PlayerDead, 6 PostRace, 7 DisplayResults, 8 SplitScreen, 9 DemoMode, 10 UnlockScreen,
11 RaceNormalZone, 12 RaceNormalCrossPlay.

The race flow (`FUN_811743e4`) sets 1, then 2 at countdown step 1, then, at GO, 11 for the Zone
family, 12 when `GameMode_IsHdLineage` (`0x81000930`, mode id below 0x17, the named modes) and 3
otherwise (a 2048 campaign event). CrossPlay differs from RaceNormal only in `user4` (0.6
against 0.55). Confidence 75.

The same function also sets state 9 (`g_RaceMode` 2) and, at the finish and the results, the
three states below.

### Critical energy (confidence 85)

`Ship_SetShield` (`0x811bb524`) calls `FUN_8115dc4c` for the local human's craft only
(`ship+0x58dc == 0`), with the energy in percent of the craft's maximum.

- Below 10 (`vcmpe.f32 s0, 10.0` at `0x8115dc78`): the alarm loop starts, no state.
- In `[10, 20)` (`vcmpe.f32 s0, 20.0` at `0x8115dcf8`): where the alarm is not yet running it
  starts and `FUN_8126507c(4)` is called (`0x8115dd8e`), except in modes 6 (Zone) and `0xe`
  (and mode 2 takes state 9).
- 20 or more: the alarm stops and the state returns to 9, 11, 12 or 3.

So the row is latched: it is taken only when the first value under 20 lands in `[10, 20)`,
holds below 10, and ends at 20.

### Finish (confidence 85)

`FUN_811743e4` phase 3 (`0x81174534` on) reads `craft+0x681c` of the player: set, state 6
(PostRace); clear, state 5 (PlayerDead). `FUN_811712aa` writes it (`0x81171394`): the sum of the
craft's lap times is non-zero only with every lap completed, and the destroyed bit
(`craft+0x60a4 & 0x1000`) forces it clear. Phase 4 sets state 7 (DisplayResults). A second
setter of 6, `FUN_811cc2b8` (a craft state's update, 6 s in), is not needed for this port.
No state changes in a multiplayer race (`DAT_8154135c`).

| State | music | user4 | user7 | user8 | user10 |
| --- | --- | --- | --- | --- | --- |
| Countdown | 0 | | 0.7 | 0.4 | |
| RaceNormal | 0.7 | 0.55 | 0.42 | 0.4 | 0.35 |
| RaceNormalCrossPlay | 0.7 | 0.6 | 0.42 | 0.4 | 0.35 |
| RaceNormalZone | 0.7 | 0.55 | 0.42 | 0.3 | 0 |

In RaceNormal `user1` is 1.0, `user2` 0.6, `user3` 0.66, `user5` 0.57, `user6` 0.3, `user9`
0.6, `user13` 1.0, `user14` 0.6.

## What this port does

`oag_2048`'s `SOUND_BANKS.group_mix` names the file; `oag_sound::hd_mix::Maps::load_linear`
reads it and the mixer routes each sound by its group byte, under the player's sliders. HD's own
law (`Law::Hd`) and the titles with no mix are unchanged: routing is off for them.

- Wired: PreRace, Countdown, RaceNormal, RaceNormalCrossPlay, RaceNormalZone,
  RaceCriticalEnergy (the band is `oag_title::GroupMix::critical`), PostRace (a finished race
  whose player has energy left), FrontEnd.
- Not wired: PlayerDead (phase 3 with `craft+0x681c` clear), DisplayResults (phase 4),
  SplitScreen, DemoMode, UnlockScreen.
- The menus play the FrontEnd row: music 0.54 (was a fixed 0.44, +1.8 dB) and the front-end
  bank's cues (byte 16, `user14`) 0.5, -6 dB. By the rows, not measured. The row's `user3` to
  `user12` are 0, so a race-group cue posted on a menu is silent, as authored.
- Chosen, not measured: the SFX slider stands for the original's SFX level, the speech slider
  scales `user1` and `user13`.

The crossfade engine and gearbox lose the `ENGINE_BUS_RATIO` stand-in on 2048 (0.462, HD's
`user7` squared), because the group now applies.

## Measured levels

Mixer output of an autopilot run on the port, RMS dBFS over the 100 ms blocks where the family
sounds, from 10 s to the end, each family soloed by its group byte. The music-slider and
ship defaults are the player's defaults.

| Family (single race) | before | after | change | row value |
| --- | --- | --- | --- | --- |
| music | -15.9 | -11.8 | +4.0 | 0.7, was a fixed 0.44 |
| all of `user7` (engine, byte 9) | -22.3 | -23.1 | -0.8 | 0.42 after 0.462 |
| environment (`user8`) | -28.2 | -36.1 | -7.9 | 0.4 |
| ship idle and crowd (`user10`) | -23.6 | -32.6 | -9.1 | 0.35 |
| speech (`user1`, whole run) | -13.7 | -13.7 | 0.0 | 1.0 |
| all of `user6` | -20.6 | -24.3 | -3.8 | mixed, the two rows below |
| collision cues alone (`user6`, about 0.5 s of sound) | -24.7 | -34.4 | -9.7 | 0.3 (-10.5 dB) |
| pedal and landing shots (`user6`) | | | -3.7 | 0.3 after 0.462, by the rows |
| weapons (`user3`) | -17.4 | -21.0 | -3.6 | 0.66 |
| turbo and pads (`user4`) | -12.8 | -15.5 | -2.8 | 0.6; before alone hit the limiter (peak 1.31) |
| whole mix | -13.0 | -11.1 | +1.9 | |

In a Zone race the line at 64.5 s (the zone 5 milestone) goes from 1.9 dB under the engine,
environment and idle bed to 4.3 dB over it, and the class line at 25 s from 2.4 dB under to
3.5 dB over. The byte 9 family falls 5.2 dB (some of its loud voices never carried the 0.462
stand-in), the ship idle row goes silent as authored.

## Omega

**Checked, applies, not wired.** Omega's package ships `Data\audio\sound\GlobalAudioConfig.xml`
byte-identical to 2048's (31,003 bytes), and its executable (`eboot-ps4-omega-eu-v107.bin`)
holds the path (`0x0189e6df`) and the `ParameterMap` state names (`0x0189eaa7` on). Omega plays
through Wwise, and how it applies the rows to Wwise voices is unread.

HD/Fury: the same group byte matches HD's hand-assigned groups (engine `user7`, emitters
`user8`), so HD's assignment could be read off the banks. Checked, applies, not wired.

## The critical and post-race rows

From the rows (the gains are linear, so these are exact, not rendered), against the named-mode
race row of the table above:

| Family | race, measured | critical | post-race |
| --- | --- | --- | --- |
| music | -11.8 | -16.7 (0.4) | -14.7 (0.5) |
| engine (`user7`) | -23.1 | -21.6 (0.5) | -26.0 (0.3) |
| environment (`user8`) | -36.1 | -36.1 (0.4) | -36.1 (0.4) |
| ship idle (`user10`) | -32.6 | -32.6 (0.35) | -32.6 (0.35) |
| speech (`user1`) | -13.7 | -13.7 (1.0) | -13.7 (1.0) |
| collisions (`user6`) | -34.4 | -30.0 (0.5) | silent (0) |
| weapons (`user3`) | -21.0 | -21.8 (0.6) | silent (0) |
| turbo and pads (`user4`) | -15.5 | -15.5 (0.6) | silent (0) |

Post-race also zeroes `user9`, `user11` to `user13`. The rows ease at their own
`transition_speed` (critical 0.01, post-race 0.02 a 30 Hz update).
