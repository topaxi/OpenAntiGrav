# The announcer's race lines: final lap, race complete, place

2026-12-22. `/2048/eboot-vita-2048-eu-v104.elf`, read statically (every race-line caller of
`SpeechManager_Post` `0x812678c0`), and `data/plugins/frontend/gui/NEWGUI/EndRace_Definition.xml` of the
v1.04 package. **Nothing was heard on a running original.**

| Address | Name | Confidence |
| --- | --- | --- |
| `0x812bebcc` | `GameModeElimination_UpdateFinished` | 75 |
| `0x812c0c8a` | `GameModeSpeedLap_UpdateFinished` | 80 |
| `0x812bbc5c` | `GameModeRace_UpdateFinished` | 78 |
| `0x810cdf7c` | `RaceResults_OnEnter` | 75 |

All posts below pass priority 1 (the queue, [speech-queue.md](speech-queue.md)). On an event race the speech
slot `DAT_818c4df4` holds `speech_NGP.bnk`, on a Zone event `speech_zone_NGP.bnk`
([pickup-voice.md](pickup-voice.md)).

## Final lap

`RaceManager_Update` (`0x8117174a`, post near `0x81171efc`). Conditions, each read (80):

- the gantry node `this+0x11b3c` is present, the race state `this[0x4754]` is 2, 3 or 4;
- once per view (flag `this+0x13112 + view`), and not after the race is over (`this+0x130b5 == 0`);
- `g_RaceMode` is not 2, 6 or `0xd`;
- the craft's crossing count `ship+0x6e50` against the lap total `DAT_8153fc4c` is the final lap (the same
  windows as the gantry clock, [gantry-clock.md](gantry-clock.md)).

`GameMode_IsHdLineage` (`0x81000930`) false posts `RACE_Final_lap` on the 2048 bank; true posts `FINAL_LAP`
on `DAT_818c4df8`. An event race is not HD lineage.

## HD-lineage races

2026-12-22. `GameMode_IsHdLineage` (`0x81000930`) is one test: the mode id (`+0xe4` of the race setup
at `0x8153fc40`, or the argument) is below `0x17` (90). `GameMode_IdFromName` (`0x810016ba`) gives an id
below `0x17` to the 23 HD mode names of the table at `0x815191cc` (`Arcade`, `Time Trial`, `Zone`,
`Elimination`, ..., `Multiplayer Ranked`) and a hash to every other name, which is what a 2048 event
carries (90). The craft and the circuit are not tested. The HD and Fury campaign events are set up by name
(`FE3DCanvas_AddHDCampaignEventButtons` `0x810f817c` zeroes the mode as it builds its buttons; the
event launch itself was not traced), so they are lineage races (70).

The race audio setup `0x8121bce2`, where there is no `GameMode` object (inferred for a lineage race, 70:
the HD banks below are chosen by HD mode ids, and the launch was not traced), loads `ShipHD.bnk`,
`weapons.bnk` and, in the speech slot `DAT_818c4df4`:

| Mode id | Speech slot |
| --- | --- |
| `8`, `0x14` (Elimination) | `data/audio/DLC1/speech_elim.bnk` |
| `0xd`, `0x15` | `data/audio/DLC1/speech_zbattle.bnk` |
| `0xe` | `data/audio/DLC1/speech_det.bnk` |
| Zone family | `data/audio/DLC1/speech_zone.bnk` |
| any other | `data/audio/sound/speech.bnk` |

`DAT_818c4df8`, which holds the lineage final-lap post, is `data/audio/sound/speech_results.bnk`, loaded
once by `SoundManager_Construct` (`0x81262c5a`) (90). None of these banks holds an `NGP_PICKUP_*` or a
`RACE_*` cue, so the pickup, pass, complete and place posts of this page are not what such a race plays.
`RaceManager_Update`'s `RACE_COMPLETE`/`TOURN_COMPLETE`/`SESS_COMPLETE` switch runs on these mode ids,
and the arcade silence below holds for events alone. What an HD-lineage race posts instead at the
finish, for a pickup (`WeaponPickup_DrawPerson`) and on its results screen is unread.

## Race complete

The event classes' finished-state functions (vtable slot `+0x48`, after `UpdateRacing` at `+0x44`) post once
(byte `mode+0x249`), on the first tick of the finished state:

| Function | Class (vtable) | Posts |
| --- | --- | --- |
| `0x812bebcc` | `GameMode_EliminatorRace` (`0x81516340`), `ZombieRace` (`0x815164b8`) | `RACE_Race_complete` |
| `0x812c0c8a` | `GameMode_SpeedLapRace` (`0x815163f0`; time trial and speed lap) | `RACE_Race_complete` |
| `0x812c4538` (no function defined; post at `0x812c4566`) | `ZoneRace` (`0x81516568`) | `RACE_Zone_event_complete` |
| `0x812bbc5c` | `ArcadeRace` (`0x8151611c`) | **nothing**: HUD text, XP and `GameModeBase_OnRaceEnd` only |

So an arcade race's end is silent. The `RACE_COMPLETE`/`TOURN_COMPLETE`/`SESS_COMPLETE` posts in
`RaceManager_Update` sit behind a switch whose cases are all HD mode ids below `0x17`; a 2048 event carries a
CRC id, so they never fire here (80).

## The lap lines

The lap code (`Pilot_UpdateLapProgress`, `0x811c2ad6`) ORs two bits into the HUD status word `+0xf4` at
a crossing, and the drain (`Hud_UpdateMessages`, `0x81150730`) posts one line for each (decompiled in
full 2026-12-22).

| Bit | Set when (local human pilot, `+0x58dc == 0`) | Post | Priority | Conf |
| --- | --- | --- | --- | --- |
| `0x1` | `craft+0x60a4 & 0x20` clear (no wall hit this lap) and `+0x6642` clear | `RACE_Perfect_lap` | 0 | 80 |
| `0x2` | the profile record check `0x8100b45a` passes, this lap is the race's best (`+0x6668 == +0x6664`), `FUN_810006fc(..,0) == 0` and `+0x6642` clear | `RACE_New_lap_record` | 1 | 75 |

- `+0x6642` is written on the crossing whose count is the lap total plus one, to
  `race phase (+0x11d50) == 2` (racing) on an event race, so the finishing crossing raises neither (70).
- Neither bit tests the mode. A Zone race runs the same crossing code, and its speech slot holds
  `speech_zone_NGP.bnk`, which has `RACE_Perfect_lap` and no record line, so the record post is silent (75).
  Speed lap and Eliminator leave the lap total at `0`, so every clean lap posts.
- The drain skips the record line and its post when `g_RaceMode == 5` (Time Trial).
- Both posts need `DAT_8154135c == 0` (single player; [group-volumes.md](group-volumes.md) reads it as the
  multiplayer flag) (80).
- Both take `GameMode_IsHdLineage`: false posts the `RACE_` spelling, true posts `PERFECT_LAP` /
  `NEW_LAP_REC`, both on `DAT_818c4df4`.

## The place line

`RaceResults_OnEnter` (`0x810cdf7c`) is slot `+0x2c` of vtable `0x8150dd34`, which the static registration at
`0x810cf39e` binds to the XML element `RaceResults`: the widget inside `<Screen name="Results">` of
`EndRace_Definition.xml`. It runs when that screen is entered (`FUN_8106878e`), once (script flag `0x14`),
with no mode test beyond a current game mode existing. The place is the local player's index in the sorted
craft array (`GameMode+0x294`) plus one, and posts `RACE_1st_place` to `RACE_8th_place` on `DAT_818c4df4` (75).

The end race's pages are `RaceSummary` (5 s), `ObjectiveSummary` when the event has one (5 s), then `Results`.
A second place post, `FUN_8111e31a`, belongs to the HD-lineage results screen and its mode numbers; a 2048
event reaches none of them.

## Modes

What the original's code posts, read statically.

| Event class | Perfect lap | Lap record | Final lap | Race complete | Place |
| --- | --- | --- | --- | --- | --- |
| Race | yes | yes | yes | no | yes |
| Time trial | yes | no (mode test) | yes | yes | yes |
| Speed lap | yes | yes | no (no lap total) | yes | yes |
| Eliminator | yes | yes | no (no lap total) | yes | yes |
| Zone | yes | posted, silent | no (mode test) | `RACE_Zone_event_complete`, silent | posted, silent |

**Speed lap and Eliminator.** Both leave `DAT_8153fc4c` at `0`, and the final-lap test posts only on a
non-zero total ([speed-lap-end.md](speed-lap-end.md)). The port raises complete and place for both: the
speed lap on END SESSION (`a_speed_lap_ends_on_end_session_with_race_complete_and_no_final_lap`), the
Eliminator on its kill target (`an_eliminator_announces_race_complete_and_no_final_lap`).

`speech_zone_NGP.bnk` holds only `RACE_Perfect_lap`, `RACE_Pass`, `RACE_Elite_pass` and
`RACE_Hardcore_pass`, so a Zone event's complete and place posts make no sound (90).

## Never posted

`speech_NGP.bnk` also holds `RACE_Lap_2`/`3`/`4`, `RACE_Session_complete`, `RACE_Event_complete`,
`RACE_Combat_event_complete`, `RACE_Eliminator_event_complete`, `RACE_Zombie_event_complete`,
`RACE_New_race_record` and `RACE_New_hi_score`. No string of the executable names them (85).

## Posted, not read through to wiring

Speed lap medals (`*_med_shrt`, `Pilot_UpdateLapProgress`, on `DAT_818c4df8`, whose contents on an event race
are undetermined, `0x8121bce2`), the Detonator's medal and threshold lines (`FUN_8117e2ca`),
`RACE_Combat_Start` (`FUN_811743e4`) and `cont_elim`/`RACE_ContElim` (`Ship_SetState`, `FUN_812c57b8`,
`FUN_812c77da`, `FUN_812cc52e`).

## In the port

The lap lines ride the HUD's perfect-lap and record messages and read the streamed table
(`oag_2048::race::STREAMED_SPEECH`), the perfect line out of `speech_zone_NGP.bnk` in Zone. They are
silent with more than one person or in a network seat. The wall-hit test is the HUD line's (Pulse's law;
2048's writers of `0x20` are unread).

A race of the HD or Fury campaign (`Options::add_on_campaign`) is the port's lineage race. It plays
`PERFECT_LAP`, `NEW_LAP_REC` and `FINAL_LAP` out of the banks above (`oag_title::lineage::LineageLines`
on the add-on, `Banks::load_lineage_lines`), in place of the `RACE_` lines, which are never its
fallback. A Racebox or network race with an HD craft or circuit keeps 2048's (chosen: the original has no
such race to read). The pickup, verdict, complete and place lines of a campaign race are still 2048's,
which the original does not play there (open).

Which event classes post which line is title data (`oag_title::lap_hud::RaceVoices`,
`oag_2048::hud::RACE_VOICES`; other titles `None`). The final lap rides the HUD's final-lap message, the
complete line is raised on the tick the person-flown craft finish, the place line when the touch flow reaches
the point `Results` would open. `Results` itself is not drawn, and a tap that wraps the two drawn pages does
not count as opening it (chosen). Pickup, pass and race lines all wait in the speech queue.

The longest announcer file the race bank names runs 1.73 s (`ffprobe` on the English `WOVO_MR_*` and
`WOVO_PR_*` files), so the finish's queued lines start well inside priority 1's 5.0 s wait.

Not modelled: the gantry-node presence test, and a one-lap race's final-lap post at the start line.

Pinned by `race_voices_2048_ground_truth` (a scripted race, a time trial, a Zone run and an HD campaign
time trial, each line loaded and mixed to a non-zero peak, and the banks a campaign race reads), `race_voice_modes`,
`results_opens_once_after_the_last_page` and `the_race_frame_holds_an_announcer_line_behind_the_playing_one`.

## Omega

**Checked, applies, not wired.** `/omega/eboot-ps4-omega-eu-v107.bin` carries `RACE_Final_lap`,
`RACE_Race_complete`, `RACE_Zone_event_complete` and the eight `RACE_nth_place` strings, referenced from
matching sites: `FUN_0129f470` (final lap, the HD mode completes), `FUN_015e0c60`, `FUN_015df0d0` and
`FUN_015dc6f0` (race complete), `FUN_015e74c0` (Zone), `FUN_014c3e00` and `FUN_01557230` (places). Only the
references were listed; the conditions are unread (50 that they are 2048's). Omega's speech is Wwise, so the
lines would be cues of `oag_omega::race::WWISE_CUES`, and its `LapHud::race_voices` is `None`.

The lineage fork: **checked, differs**. v1.07 spells no `PERFECT_LAP`, `NEW_LAP_REC` or `FINAL_LAP`
(string search), and its speech is Wwise.

The lap lines: **checked, applies, not wired**. v1.07 carries `RACE_Perfect_lap` (`0x018731f5`) and
`RACE_New_lap_record` (`0x01873212`); the drain's gate is on
[its own page](../ps4-omega-eu/hud-message-triggers.md) and differs in form (not compared with 2048's
multiplayer and mode tests).
