---
status: parked
titles: [all]
updated: 2026-12-25
summary: "A pilot file or mod cannot name an AI controller (ours, original, mod); the mod entry point needs an ADR"
---

# A pilot file names its controller: ours, the original, or a mod's

Proposed 2026-10-12; nothing built. Pilot files (`assets/ai/example-pilot.toml`,
`~/.config/oag/pilots/`, OPTIONS > AI PILOTS, `oag_raceplay::pilots`) tune **this project's**
driver only. Since then Racebox has an AI DRIVER row (ORIGINAL or OPENANTIGRAV,
`setting = "ai.driver"`), and mods run WebAssembly (`oag-modhost`).

## Open

- **A `controller` key in the pilot file**: `"ours"` (default, every axis applies), `"original"`
  (only `skill` applies; an error naming the title where no driver is recovered), `"mod:<name>"`.
  Setting an axis a controller ignores is an error naming the key. Original campaigns stay
  vanilla whatever a pilot file says (decided 2026-10-12); a custom campaign may name any
  controller, craft or track.
- **A mod's controller entry point.** `oag-mod` reserves `pilots/` and reads nothing from it, and
  the extension ABI has no controller. It must be a pure, bit-identical function (replays are
  inputs plus hashes, [ADR-0055](../../docs/architecture/adr/0055-replays-are-inputs-and-a-ghost-is-poses.md)):
  a fixed versioned observation (own pose, velocity, shield, spline samples ahead, AI line and
  corridor, other poses) to `InputSnapshot`'s fields, once a tick. `oag-ai` sees a `Controller`
  trait; the host sits in `oag-raceplay`. Mod code in network races is LAN only (2026-12-16).
- **Custom campaigns** (idea): a campaign definition of this project's own (events, foreign and
  track-file tracks, craft files, per-event controller and pilots, medals, unlocks), shown by
  screens like `oag_ui_screens::pure_chain`. Not designed.

## Next Steps

1. A `Controller` trait over `oag_ai::Driver` and `oag_ai::original`, hashes unchanged.
2. `controller = "ours" | "original"` in the pilot file and the AI PILOTS screen.
3. An ADR for the mod controller ABI, then one example module close to `balanced`.
