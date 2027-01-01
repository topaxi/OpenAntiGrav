---
status: blocked-hardware
titles: [pulse]
updated: 2026-12-29
summary: "Both consoles offer the desktop's ship skin row and fly the pick; the real PSP and 3DS have not been looked at, nor the PSP's paint read time"
categories: [rendering]
---

# The consoles' ship skins wait for the real consoles

## Open

- Team Selection on both ports builds the desktop's row
  (`oag_raceplay::ship_select::livery_row::ship_livery`) and the race flies the
  pick. Seen in PPSSPP and Azahar only.
- **PSP paint read time.** The page reads one `.dat` once the cursor rests on a
  skin and logs `<skin>: read and <n> slot(s) painted in <ms> ms` to the run's
  result file. The emulator says 2 ms, which says nothing about the memory
  stick.
- **3DS folder.** The painted packs come from the converter, so a folder built
  before them offers Classic and the hull variants only.
- **Pure** offers no skin row: it declares no `PI_ModelSkin`, and the desktop's
  only skins for it are player pictures, which neither console reads.

## Next Steps

1. On the real PSP, open Team Selection with a team that has 100000 loyalty,
   rest on Alternative, and read the logged time.
2. On the real 3DS, convert the folder anew and repeat.
