---
status: re-first
titles: [hd, omega]
updated: 2026-12-22
summary: "HD's END SESSION is wired, and nothing else ends a Speed Lap there; Omega's end and HD's Time Trial table are unwired"
size: S (55)
difficulty: easy (50)
---

# HD's and Omega's Speed Lap end

HD's END SESSION ends the run into its end pages
([speed-lap-end.md](../../docs/ghidra/functions/ps3-hdfury-eu/speed-lap-end.md)).

## Open

- **HD's automatic ends** (lap total, first gold lap): settled 2026-12-22, not wired. The code reads that way,
  play of the original contradicts it. What the results table shows past seven laps is unread.
- **Omega**: checked in part, not wired. No end pages for Omega here, so END SESSION leaves the race.
  Its lap total, gold end and results table are unread.
- **Omega's 2048 events still file at a pause** (`events_file_at_race_end` is `false`): the original files
  at the finish only ([pause-quit.md](../../docs/ghidra/functions/vita-2048-eu-v104/pause-quit.md)), and
  turning the flag on needs END SESSION to finish a run first.
- **HD/Fury DLC cells on a 2048 source file at a pause**: their result writer is untraced.
- **HD's Time Trial table** (`0x002239a8`) is read and not wired; it draws as a race row.
- **Time Trial place XP (2048)**: ours pays it; the static read says only the arcade race's class does.
  `place_paid` also serves Omega's events, which are not read.

## Next Steps

1. Read what fills HD's lap table past seven laps.
