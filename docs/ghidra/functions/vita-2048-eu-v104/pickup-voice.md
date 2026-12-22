# The announcer's streamed lines: pickups, pass and elite

2026-12-18. `/2048/eboot-vita-2048-eu-v104.elf`, read statically (decompiles of `WeaponPickup_DrawPerson`
`0x8120d732`, `0x812678c0`, the race audio setup `0x8121bce2` and the race summary's populate `0x810cf5fe`);
banks read with `Bank::parse_streams`. **Nothing was heard on a running original.**

| Address | Name | Confidence |
| --- | --- | --- |
| `0x812678c0` | `SpeechManager_Post` | 75 |

## The bank is a pool of file names

`Speech_NGP.bnk`, `speech_fe_NGP.bnk` and `speech_zone_NGP.bnk` key their lines with opcode `0x2d`, not the
`0x01`/`0x09` of a waveform. The descriptor `0x2d` points at has the volume at `+0x01` and, at `+0x10`, the
offset of a NUL-terminated `.at9` name in the waveform section: 83 of 83, 61 of 61 and 53 of 53 key-ons land on
a name that starts after a NUL, in the three banks. The files are ATRAC9 in RIFF under
`data/audio/sound/streams/atrac/<language>/`, one folder per language named by its English name (`english`,
`german`, ..., 13 in the base package). Confidence 90 for the offset law (every key-on of the three banks); the
folder a language reads is chosen by name, not read in the executable.

## Who posts what

`SpeechManager_Post(manager, bank, name, priority, variables)` hands a priority above 1 or below 0 straight to
SCREAM (`0x81263db8`, stopping the last line), and 0 or 1 to a queue (`0x81267598`, [speech-queue.md](speech-queue.md)). Every post below
passes 1.

The speech slot it is handed, `DAT_818c4df4`, is the bank `0x8121bce2` opens for the race: `speech_NGP.bnk` for
an event race (the three non-Zone branches), `speech_zone_NGP.bnk` for a Zone event, `speech.bnk` and the
`DLC1` banks for the named modes.

**Pickups.** `WeaponPickup_DrawPerson` posts `NGP_PICKUP_Autopilot`, `_Bomb`, `_Canon`, `_Mines`,
`_Leechbeam`, `_Missile`, `_Plasma`, `_Quake`, `_Rockets`, `_Shield` or `_Turbo` when it hands the craft that
weapon, only for the local player (`+0x58dc == 0`), with cue variable 0 set from the player's team:
`Feisar2048` 1, `Qirex2048` 2, `Piranha2048` 3, `Auricom2048` 4, `AG_Systems2048` 5. Each line's list guards on
variable 0 (`0x22`, mode 1) and keys that team's file: `NGP_PICKUP_Rockets` is `WOVO_MR_01_01_FE`, `_QI`, `_PI`,
`_AU` or `_AG`. The branch with no line is the weapon the `0xb` case hands (`FUN_812036c8`). Confidence 85.

**Pass and elite.** The race summary's populate posts `RACE_Elite_pass`, `RACE_Pass` or `RACE_Hardcore_pass`
(`WOVO_PR_53`, `_52`, `_54`) once, behind flag `0x15` (`FUN_81265050`/`FUN_81265046`), as it writes
`FE_ELITE_PASS`, `FE_PASS` or `FE_HARDCORE_PASS`, with no variables. Confidence 85.

**`RACE_Hardcore_pass` is never posted.** 2026-12-22, from the populate's disassembly (85). The tone is a
selector in `r7`: `0` (pass) from the fall-through at `0x810cfe4a`, or `r9` from `0x810d007e` when the
objective judged is the elite one (`mode+0x1c8`). `r9` is `1` there (`0x810cfb88`, not written again
before `0x810d0080`), so `r7` is `0` or `1`, and the arm that writes `FE_HARDCORE_PASS` and posts the
line (`0x810d00e6`) needs `2`. The string has one reference (`0x810d0144`, inside that arm). A third
tier exists in the data and is not what this arm grades: `MP.xml`'s 210 multiplayer events author
`m_BaseObjective`, `m_MediumObjective` and `m_HardObjective` (the tutorial string calls the third the
Hardcore Pass Target), and the campaign's `SP.xml` events the pass and elite pair. Whether a multiplayer
screen elsewhere shows that tier without this line is unread. The port leaves the line unloaded.

**Not posted by name.** `UNLOCK_21`/`UNLOCK_22` (`speech_fe_NGP.bnk`, `WOVO_UL_21`/`_22`) are spelled in no
string of the executable and no XML of the package; the other `WOVO_UL_*` files are bound by no cue. No caller,
so no trigger: not wired.

## In the port

`oag_2048::race::STREAMED_SPEECH` lists the pickup lines and the team voices;
`oag_sound::sfx::Banks::load_streamed_speech` walks each line with the player's voice, reads the file from the
player's language folder (else `english`) and decodes it at race load. `Cue::PickupVoice` is raised on a grant to
the primary slot. The race summary (`crates/game/src/app/session/endrace/touch.rs`) raises `Cue::PassVoice` or
`Cue::ElitePassVoice` once, when it is built with a pass or elite tone, through the race's own sound path (the race
still runs under the pages). A Zone race reads both verdicts out of `speech_zone_NGP.bnk`
(`StreamedSpeech::zone`), pinned by
`race_voices_2048_ground_truth::a_zone_events_verdict_is_read_from_the_zone_speech_bank`. These lines wait in the speech queue ([speech-queue.md](speech-queue.md)); the race's own lines are [race-voices.md](race-voices.md). Pinned by
`sfx_2048_weapon_cues_ground_truth::every_pickup_line_plays_the_players_teams_streamed_voice`.

## Omega

**Checked, applies, not wired.** Omega's executable carries every `NGP_PICKUP_*` string, but its speech is Wwise
(`Speech_NGP.bnk` under `English(US)`, `oag_omega::race::WWISE_CUES`), not an `SBlk` name pool, so the reader here
does not apply; its call site and event names are open in the Omega SFX handover thread. The Zone
slot's verdict bank: **checked, differs**, for the same reason.
