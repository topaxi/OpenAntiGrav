---
status: ready-to-wire
titles: [hd, omega, 2048]
updated: 2026-12-23
summary: "Named HD families wired; Omega and_waterfall and glowtint open; 2048 race hides and_waterfall; captures use world clock"
difficulty: medium (30)
---

# HD animates a texture in two ways now; the rest of its shader families still draw still

2026-10-06, `hd-anim-textures`. HD has no keyframe block. The fragment `time`
glow (119 slots) was already wired; this lane wired the **vertex** half,
`uv + time * rate` with the rate authored on the material, as
`mesh::AnimTrack::Scroll` (76 materials on 12 circuits, pinned per circuit by
`crates/mesh-render/tests/hd_vertex_scroll_ground_truth.rs`). Law and census:
`docs/formats/rcsmaterial.md`, "HD's vertex programs scroll the texture
coordinate". `crates/render/examples/hd_anim_family_census.rs` lists every family.

## Open

- **`nr_twinblend` on 2048 and Omega: ported, inherited from HD** (2026-10-26, `twinblend-2048-omega`;
  rcsmaterial.md). Open: no shadPS4 frame of Omega's Tech de Ra grid (`shadps4-omega-pair.py ... --track-steps 11`
  stayed on the main menu twice, pad input not reaching the game) and no 2048 frame; the rate 1.875 is HD's, unread on both.

- **No frame of a scrolled surface in motion exists.** The whole-circuit camera
  paints 25 and 13 pixels for Tech de Ra and Anulpha Pass, 0 for Amphiseum; a
  matched race camera at an Amphiseum hologram was not framed (`--camera-pose`
  from `hd_scroll_where`'s vertex samples put the eye inside a wall; the
  vertices may not share the pose's frame). Needs a camera that lands on one.
- **The crowd (`nr_crowd_bustle`) is wired** (2026-12-01, rcsmaterial.md "The crowd"). Open:
  no original frame of the wired Omega and 2048 crowds (`fc08_Effects_Crowd`, `NR_crowd_bustle`).
- **A capture feeds our shader `time` the world clock, the original uses its frame context clock**
  (`flame_clock_s - 0.06`, `c[463]`). Feeding the HD pairs' recorded clock as the `time` of every
  scene material (crowd, ribbons, glow and vertex scrolls) would line up their phase; on five
  circuits' crowd pixels it takes the mean error from 10.3-16.0 (still) to 4.2-11.2 (table in
  rcsmaterial.md "The crowd"). Cross-cutting `raceplay` scene work, moves other families' pairs.
- **Not wired** (2026-12-23): `pipefx_v2` and the holograms outside the named families.
- **A 2048 race does not show `and_waterfall`** (DLC1 Vineta K), though the draw is submitted and
  the frame tests draw it; `cf_waterfall` shows (rcsmaterial.md, "The two lit waterfalls"). The
  vertex and fragment stages are ruled out as far as forced outputs go, so look at what the race
  binds for that draw (index and vertex data) against the mesh-render test.
- **`and_waterfall` on Omega**: applies, not wired (rcsmaterial.md, "The two lit waterfalls"). Its
  fragment program is unread.
- **`_glowtint` on Omega**: applies, not wired (rcsmaterial.md, "The one-pair sign's colour, and
  the other still surfaces"). Its program is unread; 2048's is wired.
- Vineta K's water has no two-clock frame test.
- No original frame of HD's `and_waterfall`, the glowtint streaks or the one-pair sign
  (Ubermall's `mr_waterfall` matches the original, rcsmaterial.md, "The two lit waterfalls").
- 2048's DLC `cf_waterfall` and Omega's waterfall, `animlights` and `dc_hologramwithstatic2`
  are wired from their own programs (2026-12-23, `falls-2048-omega`; rcsmaterial.md). Open: no
  original frame of any of them on either title, so level and direction are unchecked; 2048's
  and Omega's falls are unlit and fainter than the still they replace.
- **The waterfall's level is still unmeasured**, and the strips and hologram have no original
  frame. Retry in a fresh race (rcsmaterial.md, "The falls were not framed on the original").
- `hd_time_census`'s `role` column tests `material_slots`, but role bits now come from
  `Model::looks`, so it under-reports wired materials; judge by the code, not that column.
- **The two-pair signs**: Chenghou and Sebenco within 5 %. Modesto is 8 to 18 % over with its
  program's glow mask: compare our mask values with the original's scene-target alpha, then the two
  blooms. Sebenco's split two-colour letters draw as one grey (rcsmaterial.md, "The signs against
  the original").
- The other 15 families declaring `VertexColour1` in the light lane are unread (rcsmaterial.md,
  "The signs against the original").
- Omega: `mr_uvanim_em` and `scanlinebillboard` ship there with GCN programs unread.
- The admitted set is a rate-hash table read off the vertex microcode by
  `scripts/ps3-microcode.py`, not a Rust microcode decode. A Rust read of
  `o[TCn] = MAD(time, rate, v[2])` in `oag_rcs::rcsmaterial::vertex` would admit
  the other two-texture and literal-rate cases honestly.
- Not checked on a PS3 capture: the sign and direction of the scroll against the
  original, and whether the `v[2]` attribute is the coordinate set this renderer
  carries as `texcoord` (the same question the fragment glow records).
- Omega: `basic_uv_scroll`/`scrollingalpha` carry HD's names but the programs are
  GCN and unread - checked, applies in name, not wired.

- The census of HD materials that read `time` and have no animation path is
  `crates/render/examples/hd_time_census.rs` (`hd_anim_family_census.rs`, cited
  above, is no longer in the tree). Anulpha's tower ribbons have their own
  thread, `hd-anulpha-tower-ribbons.md`.

## Next Steps

1. Frame one scrolled hologram or `basic_uv_scroll` strip in a race (find its
   placed position from the draw list) and difference two clocks.
2. Teach `vertex.rs` to read the multiply-add so the table goes.
3. Take a PS3 capture of Tech de Ra's orange strips to settle the direction.
