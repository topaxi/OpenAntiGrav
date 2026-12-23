---
status: ready-to-wire
titles: [pure, pulse, hd, 2048, omega]
updated: 2026-12-23
summary: "Far-field texture level: the PSP stored K per texture (the flyby's -9.0506) ready to wire; HD/Omega cubemap chains"
---

# Far-field texture level, title by title

Lane `farfield-lod-titles`, 2026-11-27. The laws, evidence and confidences are in
[texture-level-per-title.md](../../docs/rendering/texture-level-per-title.md). Each item below wires
read values only, as `Title` data, with a test, a break-it, and the other titles' pairs byte-identical.

## Open

- **2048 pairs: the original is anti-aliased and its profile runs ours at MSAA off**
  ([texture-level-per-title.md](../../docs/rendering/texture-level-per-title.md), "2048 wired: what moved in the
  pairs"; inferred from the spectrum, 60). Read the render target's multisample mode in the executable or off a
  RenderDoc capture, then set the profile. A top-band excess stays at 4x, mostly along y; its cause is open (the material
  chain is the file's own and is not it).
- **HD and Omega chains still not used** (checked, applies, not wired; [gtf.md](../../docs/formats/gtf.md),
  "The mip chain is the disc's"; [gnf.md](../../docs/formats/gnf.md), "Mip chains"):
  - `picture_tint::tinted` rebuilds from the base on HD (one `ModelTexture::mapped` call).
  - `oag_fx::psys::sprite::Sprite::from_gtf`/`from_gnf` keep level 0; `from_gxt`'s `chain` field is the
    form (83 of HD's 116 `psys/` textures author a chain).
  - The menus upload front-end pictures as one level (125 HD `fe/` `.gtf` author a chain).
  - Cubemaps: nothing reads the 6 chained HD probes; Omega's `skyCube` is read at chosen mips into a
    paraboloid (`psp2/sky_reflection.rs`).
- **Pulse and Pure PSP: a stored `K` per texture, ready to wire** (Pulse 93, Pure 85). The `-9.0506`
  is the pre-race flyby camera's (`docs/ghidra/functions/psp-pulse-usa/mesh-draw.md`, "`K = -9.0506` is
  the pre-race flyby camera's"; `docs/ghidra/functions/psp-pure-usa/texture-level.md`). The rule:
  each `.vex` texture holds a `K`, unset at load; at a draw it takes the drawing camera's
  `-log2(272 * m11)` when the two differ by more than 0.2; the flyby's draws count. Our flyby's field
  of view already gives `-9.050638`. It is view-side state, not `World`. Two limits to record, not
  solve: the original's residency rebuild is not modelled (17 of 102 flyby-built textures ended at the
  race value), and `--race`, captures and headless runs skip the flyby, so they keep the race `K` and
  the compare pairs will not move unless the capture runs the flyby's visibility. Worth about 2 to 3
  sixteenths of a level on the textures concerned.
- **Pure: the per-texture bias and mode-0 textures follow Pulse's wiring.** Same functions, K stored at
  texture `+0x2a0` with the 0.2 rebuild.
- **Not read:**
  - Omega's two +1.0-bias samplers' materials;
  - 2048's Detonator track skins and an HD/Fury circuit, live;
  - Pure's four textures at `-9.0491`, and whether Pure has Pulse's residency rebuild.

## Next Steps


1. Decide whether the stored `K` is worth wiring (an afternoon with a level test; the visible size is
   2 to 3 sixteenths of a level on part of the scenery).
