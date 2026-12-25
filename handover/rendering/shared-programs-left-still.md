---
status: re-first
titles: [hd, 2048, omega]
updated: 2026-12-25
summary: "Files that share a claimed program and still draw generic: unread clocks, eye frames and vertex scrolls."
size: M (50)
difficulty: medium (50)
---

# Files that share a claimed program and still draw generic

The rule and the list the census test enforces are on `docs/rendering/shader-census.md`, "One
program under two file names" (`GENERIC_UNDER_A_CLAIMED_PROGRAM` in
`crates/mesh-render/tests/shader_census_ground_truth.rs`). Chunk counts are census submeshes.
No scroll speed here is to be guessed: each needs its vertex program read.

## Open

| title | file | chunks, circuits | read next |
|---|---|---|---|
| HD | `cf_offset_animated_lights` | 12: Vineta K 4, track 02 2, Chenghou 6 | vertex block of `data/environments/01_vineta_k/materials/cf_offset_animated_lights.rcsmaterial` (`DATA02`, fragment `@0x13c0`), parameter `loops_per_sec` `0x70e24b2d` (`scripts/ps3-microcode.py vp-file`) |
| Omega | `cf_offset_animated_lights` (key `783054973e31df09`) | 44: Sebenco Climb 42, Vineta K 2 | its GCN vertex stage in `data08`, for the same clock |
| Omega | `diffusenormal` (`1e5814d95336672e`) | 134: arena 34, cathedral 29, park 29, tower 25, square 17 | vertex stage of `data/environments2048/shared/objectlibrary/materials/diffusenormal.rcsmaterial`: is its third output axis the eye (`gcn::third_axis_is_eye`) |
| Omega | `crowd_diffuse_normal_normalizets` (`a974e805869c864c`) | 30: crowd rigs 29, Subway 1 | the same question of `data/crowd/materials/crowd_diffuse_normal_normalizets.rcsmaterial` |
| 2048 | `jd_uvanim_emissivealphamultiply` (`d3888e5f9b125348`) | 8: Sebenco Climb | vertex program of the DLC1 material: the scroll constants (`scripts/vita-usse.py disasm <psarc:entry> 0`) |
| 2048 | `aimi_text` (`5fcab49d10eb632f`) | 8: Tech de Ra | vertex program `#0` of `dlc2/.../tech_de_ra/materials/adverts/aimi_text.rcsmaterial`: what `time` and `Time_Mult` move; fragment multiplies `Colour_Alpha` by `EmissiveMult`, as `fc01_emissive_Alpha_EmisTint` does by `emisiveTint` |
| 2048 | `basic_uv_scroll`, `cf_uvanim_emssive` (`e6697a845779271a`) | 14: Tech de Ra 12, Modesto Heights 2 | the vertex scroll; the fragment program is `fc06_lambert_emissive`'s |
| 2048, Omega | `dc_hologramsigns`, `dc_hologramstars` (2048 `04b8f0455b93a0af`, Omega `5adec871bb14bd44`, `ff5c458e0b5ae8cb`) | shared keys of 287, 145 and 140 chunks with other files; not split by file | each title's vertex programs; HD's are `u + time * rate` and `v - time * rate` at `0x5beb1759` |

The 2048 glows of `aimi_text`, `basic_uv_scroll` and `cf_uvanim_emssive` were tried without
their scroll: on the one tour place they show (Tech de Ra lap 83) the changed pixels scored
0.1630 against the original, 0.1621 without them. Wire glow and scroll together.

Pictures owed against an original: HD's `outersurround01`, `jd_landinglights`, `glass_texture`
and holograms; every Omega row.

## Next Steps

1. Read the 2048 vertex scrolls (one shape may cover `jd_uvanim_emissivealphamultiply`,
   `basic_uv_scroll` and `cf_uvanim_emssive`), then wire glow and scroll together.
2. Read HD's `loops_per_sec` block.
3. Capture one HD frame at a place showing `outersurround01` (Talon's Junction, Tech de Ra).
