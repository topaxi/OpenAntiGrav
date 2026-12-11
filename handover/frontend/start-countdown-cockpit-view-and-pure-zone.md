---
status: measure
titles: [pulse, pure]
updated: 2026-12-11
summary: "Start countdown: cockpit view on a gantry circuit draws no HUD art; Pure's Zone, reveal rate and ring zero unread"
size: S (50)
difficulty: easy (50)
---

# What is left of the start countdown

The HUD countdown follows the original where no gantry stands:
[start-gantry.md](../../docs/rendering/start-gantry.md#a-start-with-no-gantry-2026-12-11),
[ready-go.md](../../docs/ghidra/functions/psp-pure-usa/ready-go.md).

## Open

- Pulse, cockpit view on a gantry circuit: the original draws the digits under the gantry, with the
  clock jumped to 3.2 s at the release. Ours draws nothing there. Not wired because gantry circuits
  were left as they are.
- Pure: Zone and the other modes uncaptured; the glyph reveal (`0x088d2310`) unread, ours types one
  glyph every two ticks as the frames show.
- The ring loops' animation zero (Pulse: 10 ticks after ours on one boot; Pure: differs between
  boots). Ours uses the race clock.

## Next Steps

1. Draw the Pulse art in the cockpit view on a gantry circuit, with the 3.2 s write, if wanted
   (an hour; frames `data/reference/start-countdown/pulse-tt-cockpit-*.png`).
2. Capture a Pure Zone start (PPSSPP, half an hour).
