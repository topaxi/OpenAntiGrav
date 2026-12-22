---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-22
summary: "2048: a few wired surfaces not yet viewed; Omega clocks and offset lights unread or unwired"
---

# 2048's fragment-clocked materials

The vertex-clocked families are wired (`docs/formats/2048-material-params.md`, "The vertex
clocks"). These are not.

## Open

- `mageffect*` is wired (`docs/formats/2048-material-params.md`, "The magstrip wave"). Omega's
  compile differs (a `0.75 * e` floor, no squaring) and is not wired; its
  `Mageffect08_Displacement*` variants are unread.
- `scroller_glow_v3`/`_v4` are wired. Omega's `_v4` reads the same law and is not wired.
- `scanlinebillboard*` and `fc08_effects_crowd` are wired; the sheet-alpha families take the alpha
  lane. Not viewed on screen: the `_alphaboost`/`_desaturate` boards, the three weapon rings and
  `cf_glow_tube`.
- `cf_chenghou_sign` and `2uv_offset_lights` are wired on 2048 (doc, "The one-pair sign", "The
  offset light blocks"). Not wired: HD's and Omega's `cf_chenghou_sign`, Omega's
  `2uv_offset_lights`; HD's glow there is still sampled at the first coordinate set.
- **Omega** ships 14 of the 17 vertex-clocked stems and the second-pair, sign and waterfall
  stems; its GCN clock arithmetic is unread.

## Next Steps

1. View the `_alphaboost`/`_desaturate` boards, the weapon rings and `cf_glow_tube` in a running
   race against the original.
