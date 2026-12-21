---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-21
summary: "2048 materials clocked in the fragment program or on a second UV pair still draw still"
---

# 2048's fragment-clocked materials

The vertex-clocked families are wired (`docs/formats/2048-material-params.md`, "The vertex
clocks"). These are not.

## Open

- `mageffect*` is wired (`docs/formats/2048-material-params.md`, "The magstrip wave"). Omega's
  compile differs (a `0.75 * e` floor, no squaring) and is not wired; its
  `Mageffect08_Displacement*` variants are unread.
- **`fc08_effects_crowd`** (98): fragment program not read (`lodScale`, `noiseScale`, atlas and noise).
- **`scanlinebillboard*`** (70): fragment program not read; HD's holographic billboard path carries
  `ScanlineRate` and `SmokeRate` under the same names.
- **`scroller_glow_v3`/`_v4`** (52): only the multiply sampler moves, at `U_offest_per_second`,
  `V_offest_per_second`; the drawn base picture does not.
- Second coordinate pair scrolls (`cf_laserrail_cap` 210 and four more) and rates in unnamed `sa`
  words (`cf_chenghou_sign`, `nr_twinblend`): see the doc's "Left still".
- `mr_uvanim_em_glow` (1 submesh, Anulpha Pass): the law is read, not wired, because its picture is
  uniform along the axis it moves. Nothing to do unless the original shows it moving.
- **Omega** ships 14 of the 17 vertex-clocked stems; its GCN clock arithmetic is unread.

## Next Steps

1. Read the crowd and billboard fragment programs.
