---
status: re-first
titles: [2048, omega]
updated: 2026-12-27
summary: "Tech De Ra leftovers: 2048's TV array and reflecting rail towers, Omega's own programs unread"
categories: [rendering]
difficulty: medium (50)
---

# Tech De Ra on 2048 and Omega: what is left

## Open

2048 draws its clouds, haze, rock floor, `lambert_spec` surfaces and tinted panels by their own
programs (`docs/formats/2048-material-params.md`, "Tech De Ra's own programs").

- `nr_tvarray_02` (312 triangles; 77 px at the tour's lap 50 %) is read and not wired: law in "The trackside lamps". It needs a
  tangent frame, a parallax cell and a one-dimensional glint picture.
- The advert cards' loops are not in step with the original's: which second of `Piranha_LANDSCAPE.vex` is on screen differs.
- `lambert_spec_mult_emissive_scroll` (the rail towers, 10 submeshes) also reflects the sky; not wired.
- Lap 67 %: the banner's lettering is purple, the original's white. Lap 83 %: an orange hologram the
  original does not show there. Materials not identified.
- 27 material families have a file `Uv1` entry at the second pair of `Uv1_Uv2` (same page, "The
  reflective windows"); each may read its picture at the wrong pair. `videoscreen_fc02_patternoverlay`
  is the largest (232 draws), then `cf_laserrail_cap` (208), `2uv_offset_lights` (86) and
  `fc02_effects_uscroll_scanlines_emissive` (85). List the rest by comparing `SubMesh::texcoords`
  with `packed_texcoords` per material name.
- Omega ships `GlassTest`, the lamps, the scrolling tint and the TV array too, all unread.
- Omega ships the same six files by name and parameters, plus the rock blend and `_1`, `_2`, `_reflect`
  variants. Its GCN programs are unread, and its loader (`mesh::rcs::psp2` with `ps4`) wires none.

## Next Steps

1. Wire `nr_tvarray_02` if a player's view of it turns up close.
2. For each family above, compare the sampler's interpolant with the pair the loader binds.
3. Omega: `crates/rcs/examples/gcn_dump.rs` on `tech_de_ra_cloud_effect` first; do not assume 2048's.
