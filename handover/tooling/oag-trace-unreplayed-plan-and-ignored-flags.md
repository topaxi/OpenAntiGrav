---
status: ready-to-wire
titles: [pulse]
updated: 2026-12-24
summary: "oag-trace plan never replayed into the emulator; --trace-out ignores --give and --autopilot without an error"
difficulty: medium (35)
---

# Two gaps in the trace tools

## Open

- **`--trace-out` silently ignores `--give`, `--autopilot`, `--autopilot-pilot` and
  `--autopilot-skill`.** `write_trace` (`crates/game/src/app/headless.rs`) reads none
  of them, while the `--screenshot` legs and the windowed `--race` route do. A run
  writes a plausible CSV of a craft driven by `--hold`/`--press` (or coasting), with
  no projectile in it. Wiring is not plumbing only: `--give` writes the pickup slot
  from outside `Race::tick`, and `--autopilot` calls `RaceSim::set_autopilot` before
  the loop; `write_trace`'s loop has neither hook.
- **`oag-trace plan` has never been replayed into the emulator**, so nothing confirms
  it against the original. Design and untested list:
  [`autopilot-planning.md`](../../docs/tools/autopilot-planning.md). Start-pose trap:
  `drive`'s default `Start Position` on `16_Track` is about 138 units behind the
  time-trial line.

## Next Steps

1. Wire the two flags into `write_trace`, or refuse them there (as `--dump-audio`
   without `--screenshot` is refused).
2. Run `psp-trace.py --script verification/scenarios/talons-junction-pad-0.inputs
   --script-lead 2` and compare with `plan --trace-out`.
