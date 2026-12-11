---
status: measure
titles: [pulse]
updated: 2026-12-11
summary: "The HUD countdown art (gantry-less circuits) shows GO about 1 s before the release; the original widget's clock start is unread"
---

# The HUD countdown art runs ahead of the release

Evidence and the rule: [start-gantry.md](../../docs/rendering/start-gantry.md#a-start-with-no-gantry-2026-12-11-start-countdown-everywhere).

## Open

- `Cockpit_321GO.vex` is played on the race tick from 0. It reads `GO` at tick 210; the release is 272,
  the `go` cue 271, and a gantry's digits run about a second behind it. Seen on Pulse's Zone circuit,
  a Pulse craft on a Pure circuit and a track file.
- When the original starts the widget's clock is unread. The gantry's starts beside `ready`
  (`gantry-clock.md`), but that law puts the art's `GO` (3.6 s in) after the release, so it does not
  transfer as it stands.

## Next Steps

1. PPSSPP on a Pulse Zone circuit: screenshot every few frames through the countdown and read which
   tick each digit and `GO` first show (1 to 2 hours), then set the art's start tick in
   `oag_game::start_countdown::art_seconds`.
