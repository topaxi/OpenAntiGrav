# ADR-0111: The original driver gets the original's rescues

## Status

Accepted (2026-12-08, maintainer: "Both, A first").

## Context

A field is rescued as `RespawnCause::Beneath` when a craft stays on the ground
more than `BENEATH_LINE` under its line while the corridor latch
(`RaceSim::beneath_wide`) is up. The rule is this project's (`BENEATH_LINE` and
`Title::reset_enables`, both chosen); the original has four triggers and none
is this one ([arena-beneath-census.md](../../gameplay/arena-beneath-census.md)).
On 2048's and Omega's `arena` it fires on a craft driving its own road, 21
units under a deck the line crosses: the latch rises on one grounded tick up to
1.2 units outside a narrowing corridor and never lowers. All 24 rescues the
census counted were under the original driver, a default race.

## Decision

1. A field the original's recovered driver flies (`RaceSim::use_original_ai`)
   is rescued by the original's triggers only; `Beneath` never fires for it.
   Same split as [ADR-0110](0110-the-fire-law-follows-the-driver.md): the
   rule is derived from whether the original driver flies, not stored.
2. This project's driver keeps `Beneath`. Its latch margin is a separate
   change.

## Consequences

- A default race's field cannot be rescued from its own road on `arena`.
- A craft of the original driver that really drops onto a road under the
  circuit is not rescued by `Beneath`; the original's distance and airborne
  triggers still apply.
