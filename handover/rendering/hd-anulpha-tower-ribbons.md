---
status: re-first
titles: [hd, 2048, omega]
updated: 2026-12-01
summary: "Other HD time materials draw still; 2048 and Omega Anulpha ribbons and start lasers not wired"
size: S (60)
difficulty: medium (60)
---

# HD `time` materials still drawn still, after the Anulpha ribbons

The ribbons landed (`docs/formats/rcsmaterial.md`, "The Anulpha tower's
ribbons", "Wired"). What is left:

## Open

- Other `time` materials drawn still: the doc section's census
  (`hd_time_census`, 243 slots, less the two ribbon slots and the 18 start
  beam slots). Largest: `nr_crowd_bustle` (310k triangles, 10 circuits; law
  read, a noise-shifted sprite). `cf_laserrail_cap`, `cf_waterfall`,
  `dc_flashingglow` and `jd_landinglights` share the ribbons' vertex `ADD`
  shape (`vertex::Program::clock_rate` reads it); their fragment programs are
  unread. No original frame of any of them was compared.
- 2048's and Omega's start-grid laser
  (`fc01_effects_vscroll_emissive_alpha_glow`) runs HD's start-beam law,
  `(u, v + time)`, in its vertex program (read, doc section "The start beam")
  and draws still in ours: `psp2::glow`'s inherited scroll matches authored
  rate parameters only.
- HD's start beam was not compared with an original frame (recipe in the doc
  section).
- 2048's and Omega's `cf_plasma_glow2` run the same law (read, doc section) and
  are not wired. Omega's literals differ slightly and its coordinate is
  computed per pixel; 2048 doubles the view triple and squares the sample.
- Our ribbon arcs read crisper and brighter than the original's (scene width
  1300 there; not measured).

## Next Steps

1. Give 2048's and Omega's start laser a `Scroll([0, 1])` track in
   `psp2::glow` (read, so no guess).
2. Wire Omega's and 2048's ribbons through `PROGRAM_PLASMA_RIBBON` from their own
   programs' literals.
