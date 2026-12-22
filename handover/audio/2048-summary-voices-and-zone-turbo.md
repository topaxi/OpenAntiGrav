---
status: ready-to-wire
titles: [2048]
updated: 2026-12-22
summary: "2048: the hardcore verdict, the perfect-lap and record lines and the roll's Turbo"
size: M (60)
difficulty: medium (55)
---

# 2048's summary voices and Zone's turbo cue

The RE is done ([pickup-voice.md](../../docs/ghidra/functions/vita-2048-eu-v104/pickup-voice.md)); the streamed
reader plays the pickup lines (`oag_sound::sfx::Banks::load_streamed_speech`).

## Open

- **Hardcore.** Pass and elite play since 2026-12-18 (`Cue::PassVoice`, `Cue::ElitePassVoice`, raised by the
  touch summary); `RACE_Hardcore_pass` (`WOVO_PR_54`) waits for a hardcore tier in the port's grader.
- **`RACE_Perfect_lap`/`RACE_New_lap_record`**: unblocked (`FUN_81000930` is `GameMode_IsHdLineage`, false
  on events), not wired; `speech_NGP.bnk`, `speech_zone_NGP.bnk` for Zone
  ([race-voices.md](../../docs/ghidra/functions/vita-2048-eu-v104/race-voices.md)).
- **Speed lap and Eliminator** raise no final-lap line, and a speed lap no line at all: the port gives them no
  lap total and a speed lap no end. Read `DAT_8153fc4c` for both and how the original ends a speed lap (same page).
- **Medal, Combat Start and ContElim lines**: posts listed with addresses on the same page, conditions unread.
- **Omega** posts the same race lines; conditions unread, not wired (same page, "Omega").
- **The roll's `NGP_Turbo`** outside Zone matches the static read (one 4.46 s pair, not stopped).
  Reported 2026-12-18 as sounding too long and "a bit off"; nothing found statically. Next checks: how many
  `Cue::Turbo` one roll raises on 2048, the player branch's unread opcodes, then a capture of the original.

## Next Steps

1. The hardcore tier, then its line.
2. Wire the perfect-lap and record lines on the streamed path.
