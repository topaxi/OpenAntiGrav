---
status: re-first
titles: [2048]
updated: 2026-12-25
summary: "2048's Vineta K sea is a flat dark blue sheet: dc_seawater's two scrolled samples have no reader; its GXP law is unread"
categories: [rendering]
size: M (50)
difficulty: medium (50)
---

# 2048's Vineta K: the sea is a flat dark blue sheet

Another cause than Altima's. Altima's `fc15` and `fc17` were matched and scrolled, and only their
light was wrong ([water.md](../../docs/rendering/water.md), "2048 (Vita)"). That fix leaves Vineta K's
frame pixel-identical.

## What is known

- **Seen in ours**: from the racing line the sea left of the barrier is an even dark blue sheet, with no
  ripple, glint or reflection: `oag-game data/extracted/vita/PCSF00007 --race --mode single_race
  --autopilot --ticks 700 --screenshot OUT --size 1280x720 --track
  'Data\art\published\DLC1\environments\Vineta_K\track.vex'` (tick 2660 is the second lap).
- **The program**: `dc_seawater.rcsmaterial` (5 batches, 716 triangles) in `dlc1.psarc`, under
  `data/art/published/DLC1/environments/Vineta_K/materials/`. Fragment programs 3, 5, 12, 14, 16 and 18
  bind `time`, `DiffuseTexture`, `DiffuseTexture1`, `ColourConstant`, `SpecularPower`, `SpecularColour`
  and the sun's direction, diffuse and specular colours. The shore is `reflectplane_dc_seawateredging`,
  which binds `NormalMapTexture`, `GradientTexture` and `DiffuseTexture`.
- **No reader**: `oag_mesh::mesh::rcs::psp2::water` matches `fc15` and `fc17` alone.
- **Hypothesis (55)**: the picture bound is the normal map `waves2`, drawn as colour. HD's Vineta K had
  that fault and looked the same, a blue sheet (`crates/mesh/src/mesh/rcs/water.rs`, module doc).
- `Vineta_K/track.EnvSettings` authors `Sun specular colour` 1.4 / 1.098 / 0.565.

## Open

1. How `dc_seawater` combines its two samples: normals or pictures, their scroll rates, the highlight.
2. The original's frame, from the racing line.
3. The shore's program.

## Next Steps

1. `python3 scripts/vita-gxp.py dump
   data/extracted/vita/PCSF00007/dlc1/PSP2/dlc1.psarc:Vineta_K/materials/dc_seawater.rcsmaterial 14`,
   and read it beside HD's law of `reflectplane_dc_seawater` in water.md.
2. A Vita3K pair: `scripts/vita-2048-pair.py --game-mode hd --node 510 340` is the HD Campaign's Vineta K
   cell. Hold the exposure (`--hold-exposure 1.15`); boots hang often
   (`docs/reverse-engineering/vita3k-capture.md`).
3. Wire it as a law of its own in `psp2::water`, then check Omega's Vineta K, which has HD's materials.
