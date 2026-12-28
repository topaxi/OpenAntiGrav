---
status: re-first
titles: [hd, omega, 2048]
updated: 2026-12-27
summary: "HD family look-back: markers unplaced against the original; own contact sparks still drawn; trail and wingtips unread"
categories: [rendering]
---

# The HD family's look-back view

The `ReverseHUD` markers draw on all three titles (headless autopilot races with a craft behind,
2026-12-27: HD tick 1500, Omega 700, 2048 5060 to 5400); a view with nobody behind draws none.

The rig and what it hides are wired: `docs/ghidra/functions/psp-pulse-usa/look-back.md`, "The rig's
per-title terms".

## Open

- Own craft's contact sparks while looking back (or from the cockpit): HD returns early
  (`ps3-hdfury-eu/collision-cues.md`, `0x002d97a0`), ours draws them. The `1.9` smoke term is not carried
  either (`particle-triggers.md`, "`+0x5f42` and `+0x5f43` are the player's view flags").
- Own engine trail and wingtip vortices while looking back: not read whether the original hides them.
- Omega with a shield up fills the look-back view with the cockpit's hex sphere; which variant Omega's
  original draws there is unread (2048's code picks the cockpit one, HD's weapon shield is unread).
- The reverse-track flag the look-back HUD's "behind" test reads (Omega `*(hud+0x78)+0x54`):
  ours takes the forward case on every circuit.
- The `ReverseHUD` markers' placement against a frame of the running HD with a craft behind.

## Next Steps

1. Compare the markers' placement with a frame of the running HD with a craft behind.
