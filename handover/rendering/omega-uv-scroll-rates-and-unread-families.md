---
status: re-first
titles: [omega, 2048]
updated: 2026-12-25
summary: "Omega scroll rates and sign are chosen; read a scroll shader's GCN; several families have no consumer read"
---

# Omega and 2048 scroll rates are chosen and several families are still

Scroll is wired (rates from HD's records where identical, labelled inherited):
`docs/formats/2048-material-params.md`, "Inherited from HD", and
`docs/formats/omega-status.md`, "The material uniform and sampler table". The blend-equation gaps
are in [hd-needs-a-per-material-shader-path-and.md](hd-needs-a-per-material-shader-path-and.md).

## Open

- Scroll rates and the plain scroll's sign are **chosen, not measured**: no GCN microcode of a
  scroll shader has been read.
- Families no consumer reads, drawn still: `time` alone (`cf_uvanim_emssive*`, `mr_uvanim_em_*`,
  `scroller_glow_v3`), `TimeScaler` alone (`videoscreen_*`, and Omega's copies of
  `fc02_effects_uscroll_scanlines_emissive` and `fc07_..._5x5colume`, whose Vita programs are read
  and play: checked, applies, not wired), `lambert_spec_mult_*scroll`, flipbook and inline `time`.
- No isolated frame of an inherited surface; Vineta K's motion is subtle and no circuit was compared
  with a recording of the original.

## Next Steps

1. Read the real program of `cf_chevron_pulse_displacement2out`: Omega's original draws it flat, and
   HD's law matched by hashes draws it worse on `omega/anulpha-pass` (41.04 to 48.68). Start from
   2048's Vita `cf_chevron_pulse` GXP (`scripts/vita-gxp.py`), then Omega's GCN
   (`omega-status.md`, "Anulpha Pass's chevron floor").
2. Read a scroll shader's GCN (`ps4-omega-eu`) to settle `TimeScaler` versus `time` and the sign,
   which would measure 2048's rates too.
