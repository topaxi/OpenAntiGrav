---
status: re-first
titles: [2048, omega]
updated: 2026-12-23
summary: "Altima's violet band was a Vita3K artefact; left: the orange road marks and Omega's fc16 emissive add"
size: S (60)
difficulty: medium (50)
---

# Altima after the violet band: the orange marks and Omega's `fc16` emissive

2026-11-19, lane `2048-leftovers`; the violet closed 2026-12-23, lane `vita-mip-fault`.

**Do not chase violet on Altima.** The band at `533,172,541,196`, the dotted line along the far edge and the violet
patches are Vita3K reading past a texture's last level
([2048-material-params.md](../../docs/formats/2048-material-params.md), "The short-level fault over the compare pairs").
No second light and no specular lobe.

## Open

- The orange marks on Altima's road at the `altima2c` pose are not read, and whether they are the same artefact is
  undecided: no original frame of the pose is kept (candidates if real: a decal family,
  `fc18_Blend_TrackSurface_Decal_Lerp`, or the pads). The patch near `500,95` is undecided too.
- Omega's fc16 emissive add is **checked, applies, not wired**: its lightmapped pixel program
  (`data00.psarc`, `gcn_dump --at 0xad44`) ends `E + light * D + spec` (E unsquared), but a PS4
  fc16 submesh binds its normal map third (`psp2::normal_map`), so `E` needs a binding of its own:
  2048's now rides the fourth (`psp2::nova_phong`, Vita only).

## Next Steps

1. Take one Vita3K frame at the pose ([water.md](../../docs/rendering/water.md), "The 'rim' is not the edge"), with a
   RenderDoc capture if the orange marks show, and check the levels they sample first.
2. Bind Omega's `E` on a slot of its own and wire the add.
