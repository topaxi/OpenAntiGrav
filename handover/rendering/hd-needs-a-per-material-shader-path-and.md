---
status: re-first
titles: [hd, 2048]
updated: 2026-12-25
summary: "HD material gaps: glass probe tint, track normal maps, specular 0.0 bucket, ship glows, Omega/2048 blend laws"
---

# HD per-material shading: what is still unread or unwired

Do not look for a general rule that splits lit families: two were tried and refuted
(SHO-declared families, `output_lit_by` dataflow). Which interpolator carries scene light is a
per-material fact ([renderer.md](../../docs/ghidra/functions/ps3-hdfury-eu/renderer.md)).
Formats: [rcsmaterial.md](../../docs/formats/rcsmaterial.md);
hull findings: [hd-ship-materials.md](../../docs/rendering/hd-ship-materials.md).

## Open

- **Glass floor reflection tint.** `etched_glass_tech`'s `paraboloidReflectionTex` term (weight
  `0xe93dfe2c`: 1 on the glass, 0.6 on the magstrip floor) is not drawn, and `glass_sheen.rs`
  says no probe exists. A probe now exists (`mesh::sky_paraboloid`), so this is wiring.
  `mag_effect_loop_opaque`'s probe (unit 2) is the same gap. `vertexLight`'s `f[TC0]+f[TC1]`
  composition is approximated by `in.colour.rgb`.
- **Track normal maps.** Hulls use a tangent frame; a track vertex carries none, so
  `track_surface`'s unit-1 normal map is not applied in world space.
- **Tone gap on the glass floor** (Talon's Junction): ours clips 21% of pixels to white against the
  original's 15% (measured before the camera harness was fixed, not re-measured on a matched pair).
- **Zone draws the wave family without its wave** (gated in the shader); no RPCS3 Zone frame of
  the strip to compare the grid and reflection terms.
- **Specular exponent.** The `0.0` literal bucket was 79% unexplained by `SpecularPower`
  patching; `specular_exponent_parameter` (hulls patch `0x4232e459`) postdates that count, so
  re-measure. The `0x3b` op (probably `NRM`, about 70) feeds chains `dp3_feeding` rejects; an
  RPCS3 register watch would settle it. 540 blocks have an `LG2` not fed by a saturated `DP3`
  (about 1.2%). The ship block's `N.H` cross-dot was not re-derived (`@0x24` decodes as a self dot).
- **Three ship families keep a glow from a texture with no settled role:** `carbonfibre`,
  `nitro_body_new`, `glass_texture_n` (the same shape on 80 circuit slots).
- **Lambert sun diffuse** (86: the colour set's fourth byte is the sun occlusion) not checked
  against RPCS3 pixel for pixel; a same-camera Talon's Junction pair is reproducible with
  `scripts/rpcs3-drive.py capture` plus `oag-game --camera-pose`/`--camera-fov`.
- **Omega and 2048:** where their per-material blend equation lives (neither authors a factor
  pair; 70 names inherit HD's, the rest draw alpha-over, chosen). The 2048 model-material pass
  calling `sceGxmShaderPatcherCreateFragmentProgram` is not located (the 22 callers of
  `FUN_812f6bee` are not it). Read the GCN pixel programs for the real alpha source. 16 2048
  materials with state mode 3 (`fc06_lambert_alpha`) draw opaque. 2048 Tower's lit floor
  saturates (`Lighting.Exposure*` authored, no consumer). Priority bits 9 to 11 are unused for draw
  order. Omega's `etched_glass_tech` sheen and `Transparency` param unread; HD not retuned.

## Next Steps

1. Wire the glass reflection tint from the existing sky paraboloid.
2. Compare the sun diffuse with a matched RPCS3 pair.
3. Re-count the specular `0.0` bucket with `specular_exponent_parameter`.
