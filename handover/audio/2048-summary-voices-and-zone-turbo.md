---
status: ready-to-wire
titles: [2048]
updated: 2026-12-21
summary: "2048: the hardcore verdict, the lap and place lines, the speech queue, and Zone's roll/turbo cue"
size: M (60)
difficulty: medium (55)
---

# 2048's summary voices and Zone's turbo cue

The RE is done ([pickup-voice.md](../../docs/ghidra/functions/vita-2048-eu-v104/pickup-voice.md)); the streamed
reader plays the pickup lines (`oag_sound::sfx::Banks::load_streamed_speech`).

## Open

- **Hardcore.** Pass and elite play since 2026-12-18 (`Cue::PassVoice`, `Cue::ElitePassVoice`, raised by the
  touch summary); `RACE_Hardcore_pass` (`WOVO_PR_54`) waits for a hardcore tier in the port's grader.
- **Laps, places, "complete" lines** in `Speech_NGP.bnk` (`RACE_Final_lap`, `RACE_Lap_3`, `RACE_1st_place`,
  `RACE_Race_complete`, ...): posted from `Hud_UpdateMessages`, `Pilot_UpdateLapProgress`, `FUN_8117174a`,
  `FUN_8117e2ca` (callers of `SpeechManager_Post`, `0x812678c0`), unread. `RACE_Perfect_lap` and
  `RACE_New_lap_record` stay behind the unread global on
  [hud-message-triggers.md](../../docs/ghidra/functions/vita-2048-eu-v104/hud-message-triggers.md).
- **The speech queue** (`0x81267598`, priority 0/1) is not modelled: a line starts over one still sounding.
- **Zone's roll and turbo.** `0x81272ee8` (the barrel roll's payout in `0x811bf7aa`, and a second caller at
  `0x8120ebbc`) posts `NGP_Turbo` in an event race but, in Zone (`GameMode_IsZoneFamily`), `ZONE_Pads` and
  `ZONE_Land` (level 0.7) out of `Ship_NGP_Zone.bnk`. The port plays `NGP_Turbo` in Zone too. Outside Zone the
  port matches the static read: one 4.46 s `NGP_Turbo` pair, not stopped. Reported 2026-12-18 as sounding too
  long and "a bit off"; nothing found statically. Next checks: how many `Cue::Turbo` one roll raises on 2048, the
  player branch's unread opcodes, then a capture of the original.

- **`ZONE_Pads` plays one voice of its pair.** Its list keys two waveforms at once, at 90 and 270
  degrees, like `ZONE_Wave`; the front-half pan law refuses it and ours picks one at random. Fix as
  `switches_on_perspective` does for the wave cues (`oag_sound::sfx::hashed_cues`), after checking
  `Pad_<team>` and the other Zone ship-bank cues for the same shape.

## Next Steps

1. Zone turbo: a Zone override for `Cue::Turbo` like `Crossfade::speed_pad`'s `zone`, two posts.
2. The hardcore tier, then its line.
3. Read the lap/place callers above, then wire them on the same path.
