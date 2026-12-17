---
status: ready-to-wire
titles: [hd, omega, 2048]
updated: 2026-12-17
summary: "HD, Omega and 2048 look back through Pulse's backward rig; their own law is read (no 5.0 rise, Quake lift along the craft's up), not wired"
categories: [rendering]
---

# The HD family's look-back camera is Pulse's, inherited

Holding TRIANGLE looks back on every title. On Pulse and Pure the rig is read
(`Ship_UpdateBackwardCamera`, `docs/ghidra/functions/psp-pulse-usa/look-back.md`). HD, Omega and 2048 have one law of their own, read
from all three executables (the same page, "Other titles"): the eye sits `length` behind the body with
**no 5.0 rise**, and a Quake lifts it along the craft's up. Ours still runs the PSP law there.

## Open

- Wire the law above (Next Steps). It moves every look-back frame of the three titles, with or without a
  Quake.
- Whether the rig widens its field with speed, as the PSP's does: not read. Start at 2048's
  `Ship_UpdateBackwardCamera` (`0x811be958`), the load of the field at params `+0x30`.
- The reverse-track flag the look-back HUD's "behind" test reads (Omega `*(hud+0x78)+0x54`):
  ours takes the forward case on every circuit.
- A frame of the running HD with TRIANGLE held, to compare the rig and the `ReverseHUD`
  markers' placement against ours (`--look-back` screenshots).

## Next Steps

1. Read the field's speed widen at `0x811be958`.
2. Give `oag_render::camera::backward` its rise and its lift axis through `oag_title` data
   (Pulse and Pure: 5.0 and world `y`; the HD family: 0 and the craft's up), with a test that fails
   without each, on a banked craft.
