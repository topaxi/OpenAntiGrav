---
status: ready-to-wire
titles: [all]
updated: 2026-12-25
summary: "shade.wesl's lit_colour is about 2,900 lines; FSR 3 per-pass helpers repeat; refactor with a capture harness"
difficulty: medium (35)
---

# WESL shaders: two logic-neutral refactors

Build-time validation is done (`oag-shader-check`, `docs/architecture/workspace-layout.md`, "Shader
validation at build time").

## Open

- `lit_colour` in `crates/mesh-render/shaders/shade.wesl` runs from line 233 to the end of a
  3,157-line file. Its glow, flame and absorb blocks can move to functions in their own modules.
- FSR 3's passes still repeat upstream's per-pass helpers (`load_dilated_motion_vector`,
  `spd_reduce4`, ...); they can fold into `crates/post/shaders/fsr3/common.wesl`.

## Next Steps

1. Split `lit_colour`, with a capture harness that `cmp`s a fixed set of stills before and after.
2. Fold the FSR 3 helpers, checked against the FSR 3 captures.
