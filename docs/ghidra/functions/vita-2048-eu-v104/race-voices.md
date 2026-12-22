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

What the original's code posts, read statically. What the port raises differs where a run has no lap total (below).

| Event class | Final lap | Race complete | Place |
| --- | --- | --- | --- |
| Race | yes | no | yes |
| Time trial | yes | yes | yes |
| Speed lap | see below | yes | yes |
| Eliminator | see below | yes | yes |
| Zone | no (mode test) | `RACE_Zone_event_complete`, silent | posted, silent |

**Speed lap and Eliminator.** The port gives neither a lap total (a 2048 speed lap authors `laps == 0`, an
Eliminator ends on kills), so neither raises a final-lap line there. What the original's final-lap test does with
their `DAT_8153fc4c` is unread. The port's speed lap has no end either, so it raises no line at all; the
Eliminator raises complete and place (`an_eliminator_announces_race_complete_and_no_final_lap`).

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

Which event classes post which line is title data (`oag_title::lap_hud::RaceVoices`,
`oag_2048::hud::RACE_VOICES`; other titles `None`). The final lap rides the HUD's final-lap message, the
complete line is raised on the tick the person-flown craft finish, the place line when the touch flow reaches
the point `Results` would open. `Results` itself is not drawn, and a tap that wraps the two drawn pages does
not count as opening it (chosen). Pickup, pass and race lines all wait in the speech queue.

The longest announcer file the race bank names runs 1.73 s (`ffprobe` on the English `WOVO_MR_*` and
`WOVO_PR_*` files), so the finish's queued lines start well inside priority 1's 5.0 s wait.

Not modelled: the gantry-node presence test, and a one-lap race's final-lap post at the start line.

Pinned by `race_voices_2048_ground_truth` (a scripted race and a time trial), `race_voice_modes`,
`results_opens_once_after_the_last_page` and `the_race_frame_holds_an_announcer_line_behind_the_playing_one`.

## Omega

**Checked, applies, not wired.** `/omega/eboot-ps4-omega-eu-v107.bin` carries `RACE_Final_lap`,
`RACE_Race_complete`, `RACE_Zone_event_complete` and the eight `RACE_nth_place` strings, referenced from
matching sites: `FUN_0129f470` (final lap, the HD mode completes), `FUN_015e0c60`, `FUN_015df0d0` and
`FUN_015dc6f0` (race complete), `FUN_015e74c0` (Zone), `FUN_014c3e00` and `FUN_01557230` (places). Only the
references were listed; the conditions are unread (50 that they are 2048's). Omega's speech is Wwise, so the
lines would be cues of `oag_omega::race::WWISE_CUES`, and its `LapHud::race_voices` is `None`.
