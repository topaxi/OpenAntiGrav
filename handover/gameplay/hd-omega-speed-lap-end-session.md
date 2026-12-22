---
status: measure
titles: [hd, omega]
updated: 2026-12-22
summary: "HD's END SESSION is wired; whether HD also ends a Speed Lap by itself needs a live run; Omega's is unwired"
size: S (55)
difficulty: easy (50)
---

# HD's and Omega's Speed Lap end

HD's END SESSION ends the run into its end pages
([speed-lap-end.md](../../docs/ghidra/functions/ps3-hdfury-eu/speed-lap-end.md)).

## Open

- **HD's automatic ends** (lap total, first gold lap) are read, not wired. The page has the conditions and
  the cheapest live check.
- **Omega**: checked in part, not wired. No end pages for Omega here, so END SESSION leaves the race.
  Its lap total, gold end and results table are unread.
- **HD's Time Trial table** (`0x002239a8`) is read and not wired; it draws as a race row.
- **Lifetime statistics count a paused and resumed race twice** (the pause capture, then the finish), any
  mode.
- **Time Trial place XP (2048)**: ours pays it; the static read says only the arcade race's class does.
  `place_paid` also serves Omega's events, which are not read.

## Next Steps

1. Run the live check on RPCS3 and settle the automatic ends.
2. Fix the lifetime double count.
