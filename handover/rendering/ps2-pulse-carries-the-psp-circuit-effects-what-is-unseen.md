---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "PS2 reticle on a real AI lock, LeachBeam reticle, steam, weather and destroy cut not yet seen on a PS2 frame"
---

# PS2 Pulse carries the PSP's circuit effects; what is unseen on PS2

Law carried to PS2 for the sight models, countdown model, `shipwreck.vex`, circuit particle effects,
weather, destroy camera and `stats.xml` ([hud.md](../../docs/ui/hud.md),
`ps2_hud_sights_ground_truth.rs`).

## Open

- Not seen on a PS2 frame: a lock on a real AI craft through the original's own pickup, the
  LeachBeam reticle (`FUN_00138d78`), the widescreen scale path (headless needs
  `--mode single_race` for any weapon HUD); steam (circuits 5, 7, 11), weather and destroy camera cut.
- Still PSP-only: absorb and LeachBeam hull overlays (a PS2 VIF batch has no GE batch scale), the
  track chrome shine, GE hull lights.
- **Quake road ripple** (PSP's law carried, unmeasured on PCSX2): a few PS2 stretches sit a constant
  distance off their place (`04_Track/track_reversed.vex` spans 454 to 461, 194 units; reversed
  `09_Track`, `02_Track`), cause unchecked. The orange screen tint is not drawn.
- `<StartBoost>` is still withheld off the PSP (`load.rs`), a simulation change.

## Next Steps

- Measure the PS2 LeachBeam reticle (`FUN_00138d78`) on PCSX2.
- Read how the PS2 builds hull overlay UVs from a VIF batch.
