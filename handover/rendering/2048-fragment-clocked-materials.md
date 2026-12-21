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

- **`mageffect08`** (115 submeshes, plus `_floor` 4 and `_modded` 3): the program samples the wave at
  `uv * UVScale + time` and dodges the emissive picture by it, squared. That is HD's magstrip wave
  (`rcs::mag_wave`, same parameter and sampler hashes, `Wave` = `0x85c9fd48`); the 2048 squaring
  and the psp2 texture bindings need checking. Confidence 70 on the shape, one program read.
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

1. Wire `mageffect08` through `mag_wave` (about an hour).
2. Read the crowd and billboard fragment programs.
