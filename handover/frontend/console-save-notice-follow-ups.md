---
status: ready-to-wire
titles: [pulse, pure]
updated: 2026-12-28
summary: "The consoles show the save icon and SAVE FAILED; Pure's boot notice, real consoles and two small looks are open"
---

# The consoles' save notice: what is left

Both ports show the desktop's icon and SAVE FAILED
([save-notice.md](../../docs/ui/save-notice.md), "The consoles"), seen on emulators only.

## Open

- Pure's boot notice ("THIS GAME SAVES AUTOMATICALLY...") is on the desktop and on neither port:
  no port runs the boot `Frontend`.
- Neither console has been tried: the icon, the question, and a save ended by the power switch.
- A records save has not been ended half way on an emulator (the card tests cover the copies).
- The SAVE FAILED corner line has not been looked at with SCREEN SIZE below 100.
- Pure's menu background on the 3DS turns black once SCREEN SIZE is below 100, with no save
  involved.

## Next Steps

- Give the notice's drawing (`crates/ui/src/frontend/draw/storage_warning.rs`) an entry that
  takes the XML globals and the sheet instead of `&Frontend`, ship the two warning globals with
  the 3DS converter, and add a wait-for-cross state to each port's boot.
- On a real console: `saveslow=3000` for the icon, `savefail` for the line and the question.
