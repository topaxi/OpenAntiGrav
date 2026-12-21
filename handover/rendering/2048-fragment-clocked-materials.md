---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-21
summary: "2048 second-UV scrolls and unnamed-rate materials still draw still; a few wired surfaces not yet viewed"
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
- Second coordinate pair scrolls (`cf_laserrail_cap` 210 and four more) and rates in unnamed `sa`
  words (`cf_chenghou_sign`, `nr_twinblend`): see the doc's "Left still".
- `mr_uvanim_em_glow` (1 submesh, Anulpha Pass): the law is read, not wired, because its picture is
  uniform along the axis it moves. Nothing to do unless the original shows it moving.
- **Omega** ships 14 of the 17 vertex-clocked stems; its GCN clock arithmetic is unread.

## Next Steps

1. View the `_alphaboost`/`_desaturate` boards, the weapon rings and `cf_glow_tube` in a running
   race against the original.
2. The second-pair scrolls and unnamed `sa` rates (`docs/formats/2048-material-params.md`,
   "Left still").
