---
status: ready-to-wire
titles: [all]
updated: 2026-12-25
summary: "BallisticNG path behind the off-by-default ballisticng feature; atlas, sky, jumps open; untested Unity formats"
difficulty: medium (25)
---

# Unity content support: what the BallisticNG path does not do yet

`oag-unity` reads the bundles ([unity-bundles.md](../../docs/formats/unity-bundles.md), untested
formats scored there), `oag-ballisticng` reads a Workshop track and `oag-bng-import` maps it. The
mapping, every chosen constant, the gates and the raced results are on
[ballisticng-tracks.md](../../docs/formats/ballisticng-tracks.md)
([ADR-0062](../../docs/architecture/adr/0062-unity-content-is-a-generic-reader-with-a-content-layer-on-top.md)).

## Open

- **The whole path is behind the off-by-default `ballisticng` feature** (decided 2026-10-27). Enable
  it in a shipped build once foreign tracks render enough. `just check-ballisticng` keeps it
  compiling; the disc-backed `foreign_*` mapping tests need
  `cargo nextest run -p oag-bng-import --features ground-truth --run-ignored only`, the race ones
  `-p oag-raceplay --features ballisticng -E 'test(foreign)'`.
- Atlas, sky, fog, lights and scenery are not drawn. Floor UVs need the `TrackFloor`/`TrackWall` mesh
  pointers (kept unread), checked equal to `FloorVertices` first.
- Jumps: a craft crosses them only by rescue; the original's `ModJumpZone` push is unmapped. 12 tracks
  lap only with respawns and Valkyrie's Flight stalls at lap 1.
- Pit lanes, recharge strips, the authored grid slots and scenery colliders are not mapped. The world
  scale (x8.7) makes laps longer than Pulse's. Ships (`.csf`) and handling are not started.
- Audio (the `.resource` streams) is not read; some mesh and file layouts no real file uses are
  untested (unity-bundles.md).

## Next Steps

1. Draw the atlas: keep `TrackFloor`/`TrackWall` pointers, check mesh positions equal the arrays, take UVs, decode the
   atlas through `oag_ballisticng::texture`. Then scenery meshes.
2. Map `ModJumpZone` and read what the 12 respawn-dependent tracks need.
3. Ships: Cliffhawk's meshes and liveries, hull from a disc ship's handling at first (labelled chosen).
