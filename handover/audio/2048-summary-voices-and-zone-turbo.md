---
status: ready-to-wire
titles: [2048]
updated: 2026-12-22
summary: "2048: the hardcore verdict, the HD-campaign lap lines, medal lines and the roll's Turbo"
size: M (60)
difficulty: medium (55)
---

# 2048's summary voices and Zone's turbo cue

The RE is done ([pickup-voice.md](../../docs/ghidra/functions/vita-2048-eu-v104/pickup-voice.md)); the streamed
reader plays the pickup lines (`oag_sound::sfx::Banks::load_streamed_speech`).

## Open

- **Hardcore.** Pass and elite play since 2026-12-18 (`Cue::PassVoice`, `Cue::ElitePassVoice`, raised by the
  touch summary); `RACE_Hardcore_pass` (`WOVO_PR_54`) waits for a hardcore tier in the port's grader.
- **HD-campaign lap lines**: an HD-lineage race posts `PERFECT_LAP`/`NEW_LAP_REC` out of `speech.bnk`
  (hashed names), and `FINAL_LAP` for the last lap. Needs a per-race lineage flag the port lacks; until
  then it plays the `RACE_` spellings
  ([race-voices.md](../../docs/ghidra/functions/vita-2048-eu-v104/race-voices.md), "In the port").
- **Zone's verdict lines** (`RACE_Pass`, elite) are read from `speech_NGP.bnk` in the port; the original's
  Zone slot holds `speech_zone_NGP.bnk`.
- **Medal, Combat Start and ContElim lines**: posts listed with addresses on the same page, conditions unread.
- **Omega** posts the same race lines; conditions unread, not wired (same page, "Omega").
- **The roll's `NGP_Turbo`** outside Zone matches the static read (one 4.46 s pair, not stopped).
  Reported 2026-12-18 as sounding too long and "a bit off"; nothing found statically. Next checks: how many
  `Cue::Turbo` one roll raises on 2048, the player branch's unread opcodes, then a capture of the original.

## Next Steps

1. The hardcore tier, then its line.
2. The HD-campaign spellings, with a lineage flag on the race.
