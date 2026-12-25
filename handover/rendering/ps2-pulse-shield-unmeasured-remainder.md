---
status: re-first
titles: [pulse]
updated: 2026-12-25
summary: "PS2 shield: read the PS2 camera's real eye for a pixel-matched frame; an unexplained brightness gap"
---

# PS2 Pulse's shield: an unexplained brightness gap

The shell is `extrashield.vex`, additive and untinted (2026-10-01, GS dump;
[shield-pickup.md](../../docs/ghidra/functions/ps2-pulse-eu/shield-pickup.md), method in
[pcsx2-debugger.md](../../docs/reverse-engineering/pcsx2-debugger.md), "GS dumps"; test
`ps2_shield_ground_truth.rs`).

## Open

- **Brightness:** shell-only median added blue **67** original (20/80/101 at three clocks) against
  **44** ours (42/44/47, 21 to 69 across the scroll phase), registers agreeing. Candidates: scroll
  clock phase (the original reaches 101 where ours tops at 69), sRGB against linear blending, a post
  pass. The pixel counts differ by the camera (hull 38% of the frame's width against 23%) because no
  published eye reproduces the PS2 chase camera (`--pose -385.617,4.004,127.095`).
- **Cockpit sphere** (`vr_shield_cockpit.vex`) not measured; ours tints it.
- `FUN_001df718` (the model colour setter `ShipShield_Update` calls): destination unread.
- **Hit flash** (`ShipShield_Hit`, `0x00169af8`) and timer running-out on PS2 unmeasured.
- Teams other than Assegai checked for shape only, not by a dump.
- **PSP Concept race** (`<Team>\extrashield.vex`, built in `oag_livery::entry::shield_entry_names`):
  no frame of the original taken (loyalty locked), registry value not read live, and `extrawreck.vex`
  is not used by the wreck loader.

## Next Steps

1. Read the PS2 camera's real eye, redo the shell-only difference at pinned phases, then test sRGB
   against linear additive.
2. One dump from the internal camera for the sphere.
3. Decompile `FUN_001df718` (headless, `program=SCES_547.48`).
