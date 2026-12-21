# ADR-0128: ADR-0123 steps 2b, 3 and 4, and a `Model` that holds `Material`s, are accepted

## Status

Accepted (2026-12-20). It records a decision about
[ADR-0123](0123-the-engine-owns-what-is-drawn-and-wgpu-draws-it.md) and
[ADR-0127](0127-adr-0123-step-2a-is-accepted.md), which are immutable and not edited.

## Context

Steps 1a, 1b and 2a of ADR-0123 landed, and [ADR-0126](0126-oag-mesh-splits-into-a-data-crate-and-a-gpu-crate.md)
split `oag-mesh` into a data crate and a GPU crate. 2a kept every byte: 543 per-model digests equal,
stills at `compare -metric AE` 0, load time within noise. Two parameter lanes cut the viewport
chain's long signatures (`Gpu`, `Encoding`, `Placement`, `ViewSettings`) as preparation for step 3.

ADR-0127 named a cost of its deviation: `Model` still carries shader rows, not `Material`s, so a
second backend would first need a `Model` that holds `Material`s.

## Decision

1. **Steps 2b, 3 and 4 of ADR-0123 are accepted as ADR-0123 writes them**, each with the proof its
   table names, beside the common proof of decision 4 (stills at AE 0, `final_state_hash` equal, frame
   time not worse on the Steam Deck and the Galaxy S24).
2. **A further step is accepted: `Model` holds `Material`s**, and the lowering to rows and slot
   words moves behind `oag-mesh-render`, as ADR-0123 decision 2 first wrote it. ADR-0127's reasons
   (a shared, deduplicated row table built at load; rows read back mid-load; the gantry and the hull
   overlay editing rows) become the work of that step, not a reason against it. Its proof is the
   same digest walk 2a pinned.
3. **The order:** 2b, then 3 (they share files under `crates/raceplay/src/scene/`, so 3 may run
   beside 2b only with the files split between the lanes), then the `Model` step (it needs every
   loader building `Material`s, which 2b finishes), then 4 (the weakest case, and it lands in the
   step 3 draw list).
4. **Steps 5 to 8 stay unaccepted** until a second backend has a named milestone.

## Consequences

The scene side of the engine will describe surfaces, draws and effect pipelines without wgpu; the
GPU side lowers them. Most wgpu references still remain after step 4, as ADR-0123 says.
