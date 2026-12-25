---
status: re-first
titles: [omega]
updated: 2026-12-19
summary: "2048 honours state bit 2 (depth write) on blended draws; Omega stays on the cull bit until its state reader is read"
categories: [rendering]
size: S (60)
difficulty: medium (50)
---

# Omega's blended draws do not honour the depth-write bit

2048 now gives a blended draw a depth write when its material's state word carries `0x4`
(`docs/formats/2048-material-params.md`, "A blended surface with state bit 2 writes depth"), read from its
packet player `0x812f32de`. The loader (`crates/raceplay/src/load/geometry.rs`, psp2 branch) applies it only
to Vita models.

## Open

- Which function of Omega's `eboot.bin` turns a material's state word into GNM depth state, and whether bit
  `0x4` is its depth write.
- Census done: Omega's `bridge` ring carries state 45 as 2048's does; its trees are 57 (no depth write).
- State bit 7 (alpha-to-coverage, confidence 80, wired on HD through `Looks::material_render_state`,
  `material-state.md`) is checked, applies, not wired on Omega and 2048
  (`docs/rendering/hd-track-tone.md`, "Moa Therma's trees").

## Next Steps

1. Find the state reader in Ghidra (`/omega/eboot.bin`), starting from the material bind the cull bit's reader uses.
2. If it matches, drop the `is_ps4` guard and record "ported" on the 2048 page's Omega line.
