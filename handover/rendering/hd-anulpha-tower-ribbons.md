---
status: ready-to-wire
titles: [hd, 2048, omega]
updated: 2026-11-30
summary: "Anulpha Pass tower ribbons draw as still smooth helices; wire cf_plasma_glow2's time scroll, alpha-noise warp and view term"
size: S (60)
difficulty: medium (60)
---

# HD's Anulpha tower ribbons are still; the original's crackle

Law, rates, captures and confidences: `docs/formats/rcsmaterial.md`, "The
Anulpha tower's ribbons". Maintainer report from play. Frames:
`data/reference/hd-anulpha-tower/`.

## Open

- **Ribbons (slot 552) draw still and unwarped.** The only missing motion on the
  tower: rings are drawn and in place, column and discs are static in the
  original too.
- `vertex::Program::clock_rate` returns `None` on block `0x1170`: it needs the
  `ADD o[TC].lane, v[k].from, +/-time` shape (rate 1, negated here).
- The fragment side samples one texture twice (`(u, 0.3 v).a`, then
  `(u, v - time + that)`), so a plain `AnimTrack::Scroll` would scroll the clean
  helix without the warp. It needs an emissive program mode.
- The same program's view-dependent blue term is not drawn; the column reads dim
  here. Blend state and the colour space of that term are unchecked, and the
  arcs read brighter in the test shader than in the original.
- Other `time` materials drawn still: the doc section's census
  (`hd_time_census`, 243 slots). Largest: `nr_crowd_bustle` (310k triangles, 10
  circuits; law read, a noise-shifted sprite). `cf_startbeam_glow` (all 16
  circuits), `cf_laserrail_cap`, `cf_waterfall`, `dc_flashingglow` and
  `jd_landinglights` share the ribbons' vertex shape; their fragment programs
  are unread. No original frame of any of them was compared.
- 2048 and Omega ship `cf_plasma_glow2` on Anulpha and name `time`; programs
  unread.

## Next Steps

1. Teach `oag_rcs::rcsmaterial::vertex` the `ADD` shape; admit
   `cf_plasma_glow2` by it.
2. Add the two-tap program mode in `shade.wesl` (precedent:
   `PROGRAM_SHIELD_LIGHTNING`, Omega's shield), with `scene.time` as the clock.
   The original's `time` is the boot clock, so the phase is not visible to a
   player; a pair matches it with `flame_clock_s - 0.06` modulo 1 s.
3. Compare against `data/reference/hd-anulpha-tower/boot1/` at the recorded
   cameras; then settle the view term against the column.
4. Read `cf_startbeam_glow`'s fragment block next: it is on every circuit.
