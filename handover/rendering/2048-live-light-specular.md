---
status: re-first
titles: [2048, omega]
updated: 2026-12-23
summary: "Altima's violet was a Vita3K artefact and its orange marks are elimination pads; left: Omega's fc16 emissive add and the HD cells' pad masks"
size: S (60)
difficulty: medium (50)
---

# Altima: Omega's `fc16` emissive and the HD cells' pad masks

2026-11-19, lane `2048-leftovers`; the violet closed 2026-12-23, lane `vita-mip-fault`.

**Do not chase violet on Altima.** The band at `533,172,541,196`, the dotted line along the far edge and the violet
patches are Vita3K reading past a texture's last level
([2048-material-params.md](../../docs/formats/2048-material-params.md), "The short-level fault over the compare pairs").
No second light and no specular lobe.

## Open

- **Ours has no source for an HD Campaign cell's `m_activeWeaponPads`** (they are compiled into the
  executable). The original's Vineta K Race cell, run on Altima, draws the elimination pads; ours' free-play mask hides
  them ([water.md](../../docs/rendering/water.md), "The orange marks are pads"). Read the mask out of
  the guest's cell records before wiring anything.
- The patch near `500,95` at Altima's pond pose is undecided.
- Omega's fc16 emissive add is **checked, applies, not wired**: its lightmapped pixel program
  (`data00.psarc`, `gcn_dump --at 0xad44`) ends `E + light * D + spec` (E unsquared), but a PS4
  fc16 submesh binds its normal map third (`psp2::normal_map`), so `E` needs a binding of its own:
  2048's now rides the fourth (`psp2::nova_phong`, Vita only).

## Next Steps

1. Bind Omega's `E` on a slot of its own and wire the add.
2. Read the Vineta K Race cell record's pad mask out of Vita3K's memory (the stored Vineta K
   poses have no elimination pad in view).
