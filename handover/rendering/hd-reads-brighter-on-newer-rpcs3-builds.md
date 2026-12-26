---
status: measure
titles: [hd]
updated: 2026-12-25
summary: "RPCS3 0.0.44-20683 exposes HD 3.71x where 0.0.43-20574 and ours give 1.72x: find which is the PS3's, then move the pairs to a new build"
size: M (45)
difficulty: medium (50)
---

# HD reads brighter on newer RPCS3 builds

## Open

- On RPCS3 0.0.44-20683 the adapted luma of an HD frame is about the scene's linear mean, not its byte mean
  (`docs/ghidra/functions/ps3-hdfury-eu/detonator-mine-material.md`, "Seen against the original"), so the exposure is
  `3.71` on a Detonator frame where ours takes `1.72`.
- Ours was fitted to nothing here, but its reduction law was read on older builds (`docs/rendering/hd-track-tone.md`, "The
  original's ladder"). If the newer build is right, ours is too dark everywhere in HD and Fury.
- **Which build is right is not known.** Between the two (2026-11-09 and 2026-12-01) RPCS3 reworked fragment shader
  precision: about 20 commits on 2026-11-14, among them `94dbb7b58` (8-bit framebuffer detection), `232f9230e` and
  `6b87f145b` (clamp and overflow of 16-bit registers), `906493bc1` (32-bit outputs into 16-bit surfaces). They state
  hardware behaviour as their aim. That none of them, or which of them, moves HD's exposure was not tested.
- The published HD pairs and the circuit tours are taken on 0.0.43-20574 on purpose, so that they stay comparable.

## Next Steps

1. One Anulpha Pass Time Trial grid boot on each build: `scripts/rpcs3-hd-adapt-probe.py`, then `scripts/hd-adapt-ladder.py`.
   Same scene bytes and another readback puts the change in the reduction; other scene bytes put it in the scene.
2. Bisect the release builds between the two (RPCS3 publishes one per merge), one boot each; read the commit found.
3. Decide by the console, not by the emulator's intent: an HD frame off a real PS3 (a direct capture of a grid start),
   its road and sky against both builds at the same moment.
4. If the new build is right: re-read the reduction there, move ours, retake every HD original on it, re-render ours.
   If it is wrong: keep 0.0.43 pinned in the pair scripts and report the commit upstream once that is approved.
