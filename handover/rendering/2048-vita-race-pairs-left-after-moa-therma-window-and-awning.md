---
status: measure
titles: [2048, omega]
updated: 2026-12-14
summary: "Vita v flip wired (modesto 28.6 to 21.8); open: Moa road needs the light lane, Omega GCN reads, amphiseum road, empire flare"
size: M (30)
difficulty: medium (50)
---

# 2048's worst race pairs after the reflective window and the awning

2026-11-19, lane `vita-race-pairs`. Evidence and numbers: `docs/formats/2048-material-params.md`, "The reflective window and
the awning". `2048-vita/moa-therma` whole frame 32.55 to 27.56, tower box 56.12 to 20.81, top band 42.21 to 26.60. The other
fifteen `2048-vita` pairs re-render pixel-identical.

## Open

- **Omega's `fc10_lambert_2uv_emissive` is checked, applies, not wired.** Omega's 2048-mode Arena (`#73`) and Cathedral
  (`#464`, `#824`, `#1106`) ship the file with the same sampler layout (window atlas, `sky5.gnf` second, lightmap third); read its
  GCN programs (`cargo run -p oag-rcs --example gcn_dump -- <data0N.psarc> <entry>`) for the `D.a * R^2` term and the
  `0.5 + 0.5 R.xy` lookup, then set `Kind::ps4` in `mesh::rcs::psp2::emissive_add` and re-render `omega/arena-2048` and
  `omega/downtown-2048` (the Cathedral pair).
- ~~Moa Therma's road and walls (`diffuse_normal_specular` #16)~~: wired 2026-12-14 as program 40 with the Nova
  reader fix; what is left is lane 3 of `2048-pairs-under-10-ranked.md`.
- **Amphiseum** (27.94 after the flip, whole frame bias +11.4): the left road box fell 47.96 to 30.17 but the original's blue
  panels and dark road under the white lines are still not ours (ours brighter, bias +10.8 to +13.9 over the road): not read.
- **Omega: the `1 - v` flip is ported (`oag_rcs::gcn::flips_v`) and dormant.** Nine Omega material files flip (`Track_Wall` of Modesto Heights and
  Talons Junction, Ubermall's `D_S_N_R_uvflip`, each with `_1` and `_2`); no Omega model names one, so no pair moves. Omega's
  Amphiseum and Tech De Ra `track_surface` do not flip (`docs/formats/omega-status.md`, "The diffuse coordinate that writes `1 - v`").
- **Omega's track-surface decals (`fc17`/`fc18`/`fc20_Blend_TrackSurface_Decal*`) are checked, applies, not wired.** The four files ship re-cooked
  and Omega's Cathedral (17 submeshes) and Bridge (6) `track.final.rcsmodel` read the packed `uv1_uv2` on all of them; read the files' GCN programs
  (`cargo run -p oag-rcs --example gcn_dump -- <data00.psarc> <entry>`) for `.xy` to the diffuse and `.zw` to the decal, then drop the `ps4` return in
  `mesh::rcs::psp2::decal_lerp::plan` and re-render `omega/downtown-2048` (Cathedral).
- **Arena (a base circuit) now takes the window term too**, with no kept pair to score it: a Vita3K Arena grid pair would
  measure it.
- **The base copies of `fc10_Lambert_2UV_Emissive`** (54 `ReflectMap` programs in `data.psarc`) were not walked for the
  dlc1 copy's shape; walk them before relying on the term in a base circuit.
- **Lane 3 on every other Vita family** moves `modesto-heights` +0.07 and `empire-climb` +0.09 against `moa-therma` -0.03,
  so they stay on lane 0; each family's gate lane is unread.

## Next Steps

1. Omega: read the GCN programs of `fc10_lambert_2uv_emissive` and wire it (about 30 minutes of reading, an hour to wire and
   re-render two pairs).
2. `amphiseum` road: skip-scan again (the flip is in, so what is left is the white lines and the original's blue pit panels).
3. `empire-climb` top middle: the flare (CPU law read 2026-12-04, shaders open: thread `2048-omega-lens-flare-read-the-shaders-then-wire.md`); (Moa's road: lane 3 of `2048-pairs-under-10-ranked.md`).
