---
status: measure
titles: [hd]
updated: 2026-12-25
summary: "HD tone: adaptation law undecided, stored originals carry an exposure artefact, chevron pulse, hull and SPU light residuals"
categories: [rendering]
---

# HD's frame tone: what is left

There is no frame-wide darkness or brightness gap: with RPCS3's `Write Color Buffers` on, ours is
within -5 to +7 % at the grid on four circuits
([renderer.md](../../docs/ghidra/functions/ps3-hdfury-eu/renderer.md), "There is no darkening
regression"). Compare only against `*-wcb-on-*` references
([rpcs3-capture.md](../../docs/reverse-engineering/rpcs3-capture.md)). Tone, the blue cast and what
is refused: [hd-track-tone.md](../../docs/rendering/hd-track-tone.md).

## Open

- **The adaptation law** of `oag_post::hd_bloom`: the live number says the ladder averages encoded
  values, the static read of `FUN_003b4690` says linear. Decide against a console, not the emulator.
  The stored `hd/*` pair originals taken at `Resolution Scale 150` carry an exposure artefact until
  re-shot at 100 (not checked whether since re-made).
- **Chevron pulse** (`cf_chevron_pulse`): its colour and phase, and the `+ emask.rgb` term (route in
  hd-track-tone.md, "The chevron panel draws black").
- `m_diffuse_normal_constantspecular`'s `normal.a` factor. Omega's and 2048's shaders for the
  `LIT_ALPHA` family: checked, applies, not wired.
- **Hull:** 0.02 residual under `--shadows original`, the orange rim (unbound unit-2 environment
  lookup, or which `Ambient`/`IBL`/`ShadowMap` variant the original binds), the rest-pose pylons,
  and whether track programs multiply `VertexColour1` too (Vineta K, Chenghou, Amphiseum match the
  rule and are left additive) ([hd-ship-materials.md](../../docs/rendering/hd-ship-materials.md)).
- **Metropia** lamps slightly over (ceiling clipped 0.51 % against 0.03-0.15 % at the grid, 2.72 %
  against 1.02-1.03 % at throttle); one dark Amphiseum interior pose reads 1.21x. Non-road material
  families read 1.1-1.4x (sun, `x8` specular scale, saturation).
- **Cannon muzzle flash model** (`hd_muzzleflash`) reads brighter than the original's at the same
  hull and pose: its material is not compared.
- **Cannon quads on 2048 and Omega**: both halve in `psys_simplegeom`, neither is wired, and
  their depth write is unread
  ([particle-render.md](../../docs/ghidra/functions/ps3-hdfury-eu/particle-render.md), "Which
  program each particle draw binds").
- **HD Cannon bolt B** reads 1.3x the original's light in one matched pair; the other bolt
  matches ([cannon.md](../../docs/ghidra/functions/ps3-hdfury-eu/cannon.md), "The quads' GPU
  state").
- Omega's circuit shaders need an `omod` census for the `/2` output scale.
- **`hd_behind_glass_frame`'s teal window** comes from a capture without the option; re-shoot Vineta K.
- Fury's own circuits and DLC packs have no original frame at all.
- **SPU lights:** what arms the flare's `+0x240` transition tint (`(80,10,0)`), and the producer of
  the `D = 10.0, (2, 2, 0.4)` record (`FUN_001310e8` site 1, confidence 75). The other producers
  into `SpuLight_AddCandidate` are unwired.

## Next Steps

1. Re-shoot the `hd/*` originals at scale 100 with `Write Color Buffers` on (and Vineta K's teal
   window).
2. Compare the `hd_muzzleflash` model's material against the original's draw.
