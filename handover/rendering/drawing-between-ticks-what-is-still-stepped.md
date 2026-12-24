---
status: ready-to-wire
titles: [all]
updated: 2026-12-25
summary: "Drawing between ticks: a windowed 240 Hz look (player), and optional off-by-default local-craft extrapolation"
---

# Drawing between ticks: a 240 Hz look and optional extrapolation

What is blended, what still steps by choice and the evidence are in
[between-ticks.md](../../docs/rendering/between-ticks.md).

## Open

- **Seen only headlessly.** Unit tests and `--draw-alpha` sequences prove it; nobody has watched a
  windowed race on a 144 or 240 Hz panel. Ten minutes for a player (`just play`, frame limit 240),
  chase view and cockpit.
- **Optional, off by default: extrapolate the local craft and chase camera** (asked 2026-10-13).
  Interpolation draws up to one tick (16.7 ms) late; drawing those two past the current tick by
  the same alpha wins it back. It overshoots on contact, so a tick with a wall hit
  (`Evaluated::wall.impact` in `Race::tick`) or a craft-to-craft contact must not extrapolate: the
  snap keys in `between_ticks` need a contact flag for those two poses. Remote craft and projectiles
  stay interpolated. Alpha `1.0` is the current tick, where captures and parked races draw, so
  extrapolation draws at `t = 1 + alpha` (`blend_transform` with `t > 1`) and a capture still draws
  `t = 1`. Particle shift, trail ages and reticle offset would need the same treatment.
- **Acceptance on the Deck (CPU bound):** a `frame-phases` total on HD Anulpha Pass, moving race,
  before and after, with no measurable rise. Particles stay on the GPU
  (`docs/rendering/frame-thread-cpu.md`).

## Next Steps

1. The 240 Hz look on a high-refresh panel.
2. Extrapolation behind an off-by-default setting, with a test that a contact tick never
   extrapolates. Half a day to a day.
