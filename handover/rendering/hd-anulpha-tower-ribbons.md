---
status: re-first
titles: [hd, 2048, omega]
updated: 2026-12-01
summary: "HD time materials still still; 2048/Omega ribbons and laser-rail caps not wired; no original cap frame"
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
  sprite). `cf_startbeam_glow` (all 16 circuits), `cf_waterfall`,
  `dc_flashingglow` and `jd_landinglights` share the ribbons' vertex `ADD` shape
  (`vertex::Program::clock_rate` reads it); their fragment programs are unread.
  No original frame of any of them was compared.
- `cf_laserrail_cap` is wired (`docs/formats/rcsmaterial.md`, "The laser-rail
  caps"), but no frame of the original was compared; the recipe is in that
  section. 2048 and Omega run the same law (read, same section) and are not
  wired: both ship it for Sebenco Climb and Sol 2.
- `cf_laserrail` (the rail beams, Sebenco slot 413, 5,144 triangles, vertex
  `time`, `hd_time_census` shape `other`) draws still: 0 pixels differ between
  `--anim-seconds` 0 and 0.5 in the caps' view. Blocks `0x13a0`/`0x1550`
  unread.
- `cf_offset_animated_lights`, `cf_blimplights_anim` and `jd_landinglights`
  share the caps' fragment programs (shader census keys `e5a857af3daed20a`,
  `47a6c4ed6fe8cdbe`); only their vertex blocks need reading before
  `cap_scroll` could admit them. Likely cheap.
- 2048's and Omega's `cf_plasma_glow2` run the same law (read, doc section) and
  are not wired. Omega's literals differ slightly and its coordinate is
  computed per pixel; 2048 doubles the view triple and squares the sample.
- Our ribbon arcs read crisper and brighter than the original's (scene width
  1300 there; not measured).

## Next Steps

1. Read `cf_startbeam_glow`'s fragment block: it is on every circuit.
2. Wire Omega's and 2048's ribbons through `PROGRAM_PLASMA_RIBBON` from their own
   programs' literals.
3. Wire their laser-rail caps through `PROGRAM_CAP_SCROLL` (2048's squares the
   sample).
4. Read `cf_laserrail`'s blocks; capture the original on Sebenco for the caps.
