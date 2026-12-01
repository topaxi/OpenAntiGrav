---
status: re-first
titles: [hd, 2048, omega]
updated: 2026-12-01
summary: "Other HD time materials with the ribbons' vertex shape draw still; 2048 and Omega Anulpha ribbons not wired"
size: S (60)
difficulty: medium (60)
---

# HD `time` materials still drawn still, after the Anulpha ribbons

The ribbons landed (`docs/formats/rcsmaterial.md`, "The Anulpha tower's
ribbons", "Wired"). What is left:

## Open

- Other `time` materials drawn still: the doc section's census
  (`hd_time_census`, 243 slots, less the two ribbon slots). Largest:
  `nr_crowd_bustle` (310k triangles, 10 circuits; law read, a noise-shifted
  sprite). `cf_startbeam_glow` (all 16 circuits), `cf_laserrail_cap`,
  `cf_waterfall`, `dc_flashingglow` and `jd_landinglights` share the ribbons'
  vertex `ADD` shape (`vertex::Program::clock_rate` reads it); their fragment
  programs are unread. No original frame of any of them was compared.
- 2048's and Omega's `cf_plasma_glow2` run the same law (read, doc section) and
  are not wired. Omega's literals differ slightly and its coordinate is
  computed per pixel; 2048 doubles the view triple and squares the sample.
- Our ribbon arcs read crisper and brighter than the original's (scene width
  1300 there; not measured).

## Next Steps

1. Read `cf_startbeam_glow`'s fragment block: it is on every circuit.
2. Wire Omega's and 2048's ribbons through `PROGRAM_PLASMA_RIBBON` from their own
   programs' literals.
