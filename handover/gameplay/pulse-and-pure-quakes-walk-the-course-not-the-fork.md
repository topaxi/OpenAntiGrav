---
status: ready-to-wire
titles: [pulse, pure]
updated: 2026-12-26
summary: "Pulse's and Pure's Quake is one course-progress wave: at a fork it follows no route of its own and reaches a branch craft by course distance"
---

# Pulse's and Pure's Quake does not fork

The original walks spans with forward neighbours, so a wave splits into child spans at a fork
([cannon-quake-leachbeam.md](../../docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md),
`Quake_PropagateForward` `0x0891b7f4`). Ours keeps one `progress` along the ring under
`LiftLaw::Smoothed`; a craft on a branch is compared by course distance (stand-in).

The rising-wave titles (HD, 2048, Omega) fork through `oag_weapons::projectile::quake::fronts`
([quake-wave.md](../../docs/ghidra/functions/vita-2048-eu-v104/quake-wave.md), "Forks"); the walk,
`Spline`'s graph and the per-front drawing are reusable, the split and join rules are not (Pulse's
spans are records with their own lifetimes).

## Open

- Which Pulse and Pure circuits fork has not been counted.
- Pulse's neighbour walk is read; Pure's is not.

## Next Steps

1. Count forked circuits (`Spline::has_forks`) across Pulse and Pure.
2. Run a craft on a branch through a Quake on the original (PPSSPP) and compare with ours.
