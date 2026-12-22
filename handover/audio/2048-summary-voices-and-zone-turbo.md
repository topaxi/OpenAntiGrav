---
status: re-first
titles: [2048]
updated: 2026-12-22
summary: "2048: what an HD-lineage race still does not sound like the original"
size: S (55)
difficulty: medium (55)
---

# What is left of 2048's HD-lineage sounds

A HD or Fury campaign race loads HD's announcer, weapon and ship sounds
([hd-lineage-sounds.md](../../docs/ghidra/functions/vita-2048-eu-v104/hd-lineage-sounds.md)).

## Open

Each row and its read recipe is in that page's "Open" list:

- `TOURN_COMPLETE` on a tournament's last leg.
- The HD campaign's medal lines: `gold_med`/`silver_med`/`bronze_med` at the end-race photo
  (`0x8111bb6c`) and the speed lap's `*_med_shrt` (`0x811c2ad6`).
- The Zone class lines and the Zone wave and pulse of a lineage race.
- `MINEEXPL`: our reader does not run opcodes `0x1b`/`0x05` of its list.
- **Omega** posts the same race lines; conditions unread
  ([race-voices.md](../../docs/ghidra/functions/vita-2048-eu-v104/race-voices.md), "Omega").

## Next Steps

1. Wire the medal and tournament lines (speech_results.bnk, posts read).
