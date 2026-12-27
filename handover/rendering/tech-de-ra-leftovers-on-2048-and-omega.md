---
status: re-first
titles: [2048, omega]
updated: 2026-12-27
summary: "Tech De Ra leftovers: 2048's black advert screens and reflecting rail towers, Omega's own programs unread"
categories: [rendering]
difficulty: medium (50)
---

# Tech De Ra on 2048 and Omega: what is left

## Open

2048 draws its clouds, haze, rock floor, `lambert_spec` surfaces and tinted panels by their own
programs (`docs/formats/2048-material-params.md`, "Tech De Ra's own programs").

- 2048's advert screens draw black where the original shows pictures (start grid, lap 17 % and 50 %):
  `nr_tvarray_02`, `diffuse_texture_emissivealphascalar_colourtint`,
  `uvanim_diffuse_emissive_coltint` and its `_bloom` sibling. Laws unread.
- `lambert_spec_mult_emissive_scroll` (the rail towers, 10 submeshes) also reflects the sky; not wired.
- Lap 67 %: the banner's lettering is purple, the original's white. Lap 83 %: an orange hologram the
  original does not show there. Materials not identified.
- 27 material families have a file `Uv1` entry at the second pair of `Uv1_Uv2` (same page, "The
  reflective windows"); each may read its picture at the wrong pair. `videoscreen_fc02_patternoverlay`
  is the largest (232 draws), then `cf_laserrail_cap` (208), `2uv_offset_lights` (86) and
  `fc02_effects_uscroll_scanlines_emissive` (85). List the rest by comparing `SubMesh::texcoords`
  with `packed_texcoords` per material name.
- Omega ships the same six files by name and parameters, plus the rock blend and `_1`, `_2`, `_reflect`
  variants. Its GCN programs are unread, and its loader (`mesh::rcs::psp2` with `ps4`) wires none.

## Next Steps

1. Read the four screen programs (`scripts/vita-usse.py disasm`), then look at the start grid's screen.
2. For each family above, compare the sampler's interpolant with the pair the loader binds.
3. Omega: `crates/rcs/examples/gcn_dump.rs` on `tech_de_ra_cloud_effect` first; do not assume 2048's.
