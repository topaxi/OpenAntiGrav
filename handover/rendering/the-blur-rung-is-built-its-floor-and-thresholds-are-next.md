---
status: ready-to-wire
titles: [all]
updated: 2026-12-25
summary: "Drop a full-size pass from the half-resolution blur path and measure on the Deck at 4K; DRS thresholds next"
difficulty: hard (30)
---

# The blur rung: its cost floor, thresholds and a look in motion

Built (ADR-0075, `oag_present::drs::blur`); evidence in
[motion-blur-half-rung.md](../../docs/rendering/motion-blur-half-rung.md).

## Open

- **Cost floor** on the Deck 4K half path: `composite` 2.2 ms, `prepare` 1.1 ms, `tile-max (x)`
  0.7 ms, `copy` 0.5 ms. Folding the copy into the composite, or the reduction into `prepare`, is
  the next lever, each worth a measurement first.
- **Per-strength thresholds** (half is reported more visible at `high` than `low` in some scenes):
  not built; the seam is `drs::Limits` and `drs::blur`'s constants. Strength moves cost little
  (iGPU 1280x800, `low` 7.0 against `high` 8.7 ms GPU), so the case is the picture.
- **A flip in motion has not been looked at.** On HD the rung buys 35% more pixels for 0.7 fps and
  about 1.5 ms of p99.
- **Restore constants are chosen** (`RESTORE_SECONDS = 3.0`, `MAX_BACKOFF = 3`), fitted to one
  machine's spike spacing.

## Next Steps

1. Drop a full-size pass from the half path (the composite reads the scene through `tile_tex`) and
   measure on the Deck under `deck.lock`: `OAG_RENDER_GPU_BENCH=40 OAG_RENDER_PERF=1 oag-game <pulse
   image> --race --mode single_race --seed 1 --autopilot --no-audio --size 3840x2160 --ticks 1500
   --motion-blur high --motion-blur-resolution half --screenshot out.png`.
2. Watch a gather flip in motion (Pulse or HD at 4K, target 30) and decide whether HD's p99 needs a
   guard.
