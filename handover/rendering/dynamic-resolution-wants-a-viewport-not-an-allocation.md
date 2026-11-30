---
status: measure
titles: [all]
updated: 2026-11-30
summary: "Dynamic resolution per-title default needs a reading of HD versus Pulse scene cost; feature off by default"
---

# Dynamic resolution wants a viewport, not an allocation

**All five phases landed 2026-09-02.** Dynamic resolution works and is off by
default: `[render_profiles.<title>] target_fps` names a target rate,
`minimum_resolution` bounds the fall, `render_scale` is the ceiling - all
three per title, beside each other. The permanent record is
[dynamic-resolution.md](../../docs/rendering/dynamic-resolution.md),
[ADR-0037](../../docs/architecture/adr/0037-dynamic-resolution-varies-a-viewport-not-an-allocation.md)
and
[ADR-0040](../../docs/architecture/adr/0040-the-dynamic-resolution-budget-is-a-share-of-a-frame.md).

**This file survives its own work, which is unusual here.** The phase-by-phase
reasoning it used to carry is on the doc page and in the commit messages; what
is left is the questions the work did not answer, one of which wants hardware
nobody here has. Delete it and its `HANDOVER.md` index line together when those
are closed.

## Traps that still bind

- **Every capture path stays outside the controller.** `race/capture.rs` builds
  its own `Framebuffer` at its own `--render-scale`, never calls `set_extent`
  and never constructs a `drs::Controller`; the front-end capture has no
  `Framebuffer` at all. That is what keeps `--presented` byte-identity usable as
  this project's instrument, and it is a property to preserve rather than a gap
  to wire up. `perf.rs` already makes the same argument for why the overlay is
  window-only.
- **A capture taken with dynamic resolution on is not evidence of anything**,
  for the reason the FSR 1 thread records about `--upscaler`: the setting
  changes the `dev` overlay's own `RENDER` line, so two images differ for an
  unrelated reason.
- **The no-timestamp path cannot be exercised on this machine.** Both adapters
  here have `TIMESTAMP_QUERY`, so a green run is not evidence that a device
  without one degrades correctly - it should simply never move the extent, and
  the menu row cannot grey itself for it.

## Open

- **What each title's default target and floor should be.** `render_profiles` holds them per title;
  HD/Fury's scenes and Pulse's are not the same cost, and all titles default the same.
- **Whether the ceiling allocation's memory is acceptable on the Steam Deck**,
  which [goals.md](../../docs/overview/goals.md) names in the first tier. It is
  the one number ADR-0037 states as unmeasured, and the answer could argue for
  a per-title *ceiling* rather than a per-title floor.
- **Is plain bloom's composite pass worth a split reading?** Plain `bloom` is deliberately left out of
  `drs::Cost::scalable` ([dynamic-resolution.md](../../docs/rendering/dynamic-resolution.md)): its bright
  pass and both blurs draw at a fixed 240x136. The fourth pass, `bloom composite` in
  `crates/post/src/bloom.rs`, targets the scene view at `viewport` and does fall with the render extent.
  Whether it is material is unmeasured.
- **FSR 3.1 will want a moving jitter phase count.** `jitter::PHASES` is a
  fixed sixteen, deliberately: deriving it from the presentation-to-render
  ratio is the FSR 3.1 port's decision, not this thread's. A moving scale means
  a moving phase count when that lands, and `oag_post::jitter::PHASES` is the
  one place it changes.
- **The scale still steps between two adjacent grid points on a marginal
  load.** `RISE_PATIENCE` took a 4K/144 race from 143 resolution changes a
  minute to 49; the remainder is a closed loop tracking a target the machine
  can only just hold, and the honest answer there is a lower target rather than
  a cleverer policy. Whether 49 a minute is visible is a from-play question
  nobody has answered.

## Next Steps

1. Take the Steam Deck memory reading, or say out loud that nobody will.
2. Ask a player whether the stepping is visible at 49 changes a minute, before
   tuning `RISE_PATIENCE` on a hunch.

## From the HANDOVER.md index (moved 2026-09-25)

`[render_profiles.<title>] target_fps` names a target rate and `minimum_resolution` bounds the fall, `render_scale` is the ceiling, every scene pass takes a resource size and a viewport separately, and the budget is a share of the target frame period rather than anything off the wall clock ([ADR-0040](../../docs/architecture/adr/0040-the-dynamic-resolution-budget-is-a-share-of-a-frame.md)). **`render_scale` being a ceiling makes every warning that read it as the drawn size wrong** - three on the graphics page were, and each is now two entries. Still open: what each title's defaults should be, the Steam Deck memory reading, and whether the scale stepping is visible to a player
