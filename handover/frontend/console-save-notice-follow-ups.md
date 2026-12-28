---
status: blocked-hardware
titles: [pulse, pure]
updated: 2026-12-28
summary: "The consoles show the save icon, SAVE FAILED and Pure's boot notice; real consoles and two small looks are open"
---

# The consoles' save notice: what is left

Both ports show the desktop's icon and SAVE FAILED
([save-notice.md](../../docs/ui/save-notice.md), "The consoles"), seen on emulators only.

## Open

- Neither console has been tried: the icon, the question, and a save ended by the power switch.
- A records save has not been ended half way on an emulator (the card tests cover the copies).
- The SAVE FAILED corner line has not been looked at with SCREEN SIZE below 100.
- Pure's boot notice has not been seen on a real console.

## Next Steps

- On a real console: `saveslow=3000` for the icon, `savefail` for the line and the question.
