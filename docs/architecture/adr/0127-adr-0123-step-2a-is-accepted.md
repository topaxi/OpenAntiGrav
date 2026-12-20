# ADR-0127: ADR-0123 step 2a is accepted

## Status

Accepted (2026-12-20). It records a decision about
[ADR-0123](0123-the-engine-owns-what-is-drawn-and-wgpu-draws-it.md), which is immutable and not edited.

## Context

ADR-0123 was accepted for steps 1a and 1b only (2026-12-17), with 2a to 4 left proposed until the
numbers of 1a and 1b were in hand. Both landed, and
[ADR-0126](0126-oag-mesh-splits-into-a-data-crate-and-a-gpu-crate.md) split `oag-mesh` into a data
crate and a GPU crate. Step 2a is the next lane in ADR-0123's table.

## Decision

1. **Step 2a is accepted as ADR-0123 writes it:** `Material` and its lowering, for the HD, Pulse
   and Pure loaders, with the proof ADR-0123 names for it (every lowered vertex and table row equals
   the old bytes on every circuit and hull; stills at `compare -metric AE` 0; load time equal;
   `check-wgpu-reach` not rising).
2. **Steps 2b, 3 and 4 stay proposed.** Each needs its own decision, taken with 2a's numbers in
   hand. Nothing in 2a may start them: 2048 and Omega loaders, the race's `PROGRAM_` lookups and
   `ViewPlan` are untouched.
3. **ADR-0123's rules for `Material` stand:** it lowers to exactly today's bytes, it has no
   per-title branch, and the shader does not change.

## Consequences

Step 2a adds a `Material` vocabulary beside `Emissive` and the slot word, which the loaders write today. Until 2b, 2048 and Omega still write floats, so the engine has two ways of
saying a program for a while; that is the cost of landing the steps one at a time.
