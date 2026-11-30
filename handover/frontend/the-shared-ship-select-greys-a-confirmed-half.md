---
status: measure
titles: [pulse]
difficulty: easy (60)
updated: 2026-11-30
summary: "Shared Ship Select: the original greys a confirmed half's arrows and counter, ours writes READY; reboot memory unmeasured"
size: S (55)
---

# The shared Ship Select greys a confirmed half

Footer, opening rows and the one-livery arrows match the original
(`docs/ui/selection-screens.md`, "The original on two pads").

## Open

- A confirmed half: the original greys its up and down arrows and its counter and writes nothing;
  ours draws `READY` (`OAG_PICK_READY`) and leaves them white. Seen on one frame (PCSX2, pad 1
  confirmed, 2026-11-30), not measured.
- The shared page's two rows are kept for the run of the game only. Whether the original keeps
  them across a reboot (profile saved to a card) is not measured.

## Next Steps

1. Take a GS dump with one half confirmed (`pcsx2-drive.py gsdump`) and read the arrows' and
   counter's vertex alpha; look for the write in the PSP's `TeamSelection_Update`.
2. Draw the held half that way and drop `READY`, or keep it as our addition (maintainer's call).
3. Save a profile after a split pick, reboot, open the split page.
