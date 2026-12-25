---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "PS2 engine flare: the original's violet halo is fainter in ours; pin the PCSX2 aspect and get the GS replay working"
---

# PS2 engine flare: the violet halo is fainter in ours

The flare is one `128x64` quad per craft and the Trail ribbon
([engine-trail.md](../../docs/ghidra/functions/ps2-pulse-eu/engine-trail.md), "The engine flare is
one quad"; `Looks::ps2_trail`). The `.POB` is not played on PS2.

## Open

- The original's quad shows a violet halo round the plate, ours far fainter (sizes agree,
  0.63-0.86 of hull width against 0.77). A `255/128` colour and alpha gain did not change ours
  visibly; a depth offset shows glow below the plate only. Open: the quad's depth placement against
  the plate group and the alpha test.
- A cut-and-replay of the dump (`scripts/pcsx2-gsdump-alpha.py --plain` before and after the flare
  group) would give the original's exact contribution; the replay screenshot logs `Failed to
  render/download screenshot` on Xvfb.
- The ribbon's speckle and pre-texel colour clamp, the draw-gate global `DAT_0027e7f0` and the bake
  `FUN_001f0780`.
- No pixel comparison is valid until the PCSX2 profile's `Aspect Ratio` is pinned
  (`docs/ps2/aspect-ratio.md`) and ours matches it at the same scene lighting. Do not tune to taste:
  a wrong look is a missing mechanism.

## Next Steps

- Get the replay screenshot working, then diff the flare group's contribution at the matched pose.
