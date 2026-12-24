---
status: re-first
titles: [hd]
updated: 2026-12-25
summary: "HD Morton address function and the +0x30 consumer are uncorroborated in the executable (cap 88)"
categories: [rendering, tooling]
---

# `.gtf`: the Morton address function is uncorroborated in the executable

All 7,333 `.gtf` decode (`oag_texture::gtf`); format, traps and confidence on
[gtf.md](../../docs/formats/gtf.md), test `crates/texture/tests/gtf_ground_truth.rs`.

## Open

- **The Morton address function** (`decode::morton_index`, 88) is not corroborated: `EBOOT.elf`
  has no `swizzle` string and no texture-upload routine is located.
  `Texture_BuildGcmRegisters` (`0x005a9998`,
  [renderer.md](../../docs/ghidra/functions/ps3-hdfury-eu/renderer.md)) builds the descriptor,
  not the tiling.
- **The command-buffer write that consumes `+0x30`** (the remap word) is not traced, so `Remap`
  stays at 88 too.
- **HD's `blob` ambient shadow has never been judged in a window**, only headless
  ([shadows.md](../../docs/rendering/shadows.md)).

## Next Steps

- Find the texture-upload path: `Texture_BuildGcmRegisters`'s seven callers are the place to
  start, one of them has to tile a `.gtf`'s texels.
