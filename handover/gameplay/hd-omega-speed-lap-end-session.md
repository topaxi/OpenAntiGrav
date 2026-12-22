---
status: re-first
titles: [hd, omega]
updated: 2026-12-22
summary: "HD and Omega: the Speed Lap's END SESSION still leaves the race, with no end pages"
size: S (55)
difficulty: easy (50)
---

# HD's and Omega's Speed Lap END SESSION

2048's ends the run into its end pages
([speed-lap-end.md](../../docs/ghidra/functions/vita-2048-eu-v104/speed-lap-end.md)). HD's and Omega's pause
screen still maps `IG_PAUSE_ENDSES` to `PauseAction::Quit`.

## Open

- **Omega**: checked, applies, not wired. `0x015e04b0` handles `End Session` and `End Session 2048` alike.
- **HD/Fury**: handler unread in the PS3 executable.
- **Time Trial place XP (2048)**: ours pays it; the static read says only the arcade race's class does.

## Next Steps

1. Read HD's `End Session` handler and its end screen for a speed lap.
2. Give both rows `PauseAction::EndSession`, and check each title's end screen with no lap completed.
