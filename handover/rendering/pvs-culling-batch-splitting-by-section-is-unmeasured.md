---
status: measure
titles: [all]
updated: 2026-12-25
summary: "Measure the draw-call cost of splitting batches by section; models without a section are never culled by the authored mask"
---

# PVS culling: splitting batches by section is unmeasured

Placement is the authored section (ADR-0014); moving circuit meshes are culled by section mask and
section box (`crates/render/src/pvs.rs`).

## Open

- A craft's bounding sphere reaches 6 to 14 of the 64 sections. Splitting batches by section at load
  is the lever; it trades draw calls, unmeasured.
- Models with no section node (craft, weapon bodies) are not culled by the authored mask.

## Next Steps

- Measure the draw-call trade-off before building batch splitting.
