---
status: ready-to-wire
titles: [2048]
updated: 2026-12-21
summary: "2048: the hardcore verdict, the lap and place lines, the speech queue, the roll's Turbo and the engine loops' second voice"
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
- **The roll's `NGP_Turbo`** outside Zone matches the static read (one 4.46 s pair, not stopped).
  Reported 2026-12-18 as sounding too long and "a bit off"; nothing found statically. Next checks: how many
  `Cue::Turbo` one roll raises on 2048, the player branch's unread opcodes, then a capture of the original.
- **Engine loops play one waveform of their pair.** The Zone bank's looping layers key two waveforms
  (90/270 or 120/240), and the crossfade (`sfx::xfade`) and gearbox (`sfx::gearbox::band_sound`) take the
  first. [pad-sounds.md](../../docs/ghidra/functions/vita-2048-eu-v104/pad-sounds.md), "Voices".
- **`Ship_Gear_up_PirProto`** at the countdown's end in the Zone family is not wired.

## Next Steps

1. The hardcore tier, then its line.
2. Read the lap/place callers above, then wire them on the same path.
