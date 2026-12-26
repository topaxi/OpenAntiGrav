---
status: re-first
titles: [omega]
updated: 2026-12-26
summary: "Omega: Sebenco's lettering and the sign bloom halo are still dim; three emissive families keep their old shading"
size: S (30)
difficulty: medium (30)
---

# Omega: what the lighting pass left

2026-12-26, lane `omega-light`. The wired laws are in
[`lightmap-prelit.md`](../../docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md).

## Open

- **Sebenco Climb's lettering** is dim blue where the original has a lit yellow "e". Material not identified.
- **The MODESTO letters' halo** is weaker than the original's: no bloom is fed by `sign_emissive_glow2uv` here (not measured).
- **`diffuse_emissive_rt`, `fc06_lambert_emissive_scaler`, `fc06_lambert_emmissive_alpha_rt`** have no vertex-lit pixel
  program, so they keep the shading they had before; their own programs are unread.
- **The fog-only pictures outside the race circuits** (weapon glows, front-end flyers, Zone video screens) are wired from
  their constant lists and not compared with a picture.
- **The light cone's blend, sRGB decode and colour clamp** are HD's; none is measured on Omega.

## Next Steps

- Name Sebenco's sign material by skipping materials with `OAG_SKIP_MATERIAL` on the `omega/sebenco-climb` pair, then dump it
  with `gcn_dump`.
