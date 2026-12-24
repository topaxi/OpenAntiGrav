---
status: re-first
titles: [pure, pulse]
updated: 2026-12-25
summary: "Pure screen_m/screen_tt unread, Phantom preview trigger at 60, Pure borrows Pulse rects; Pulse mesh framing unmeasured"
categories: [rendering, tooling]
---

# Race-setup previews: what is left on Pure and Pulse

Meshes on Pulse and HD, stills on Pure, stat panels drawn:
[race-setup.md](../../docs/formats/race-setup.md).

## Open

- **Pure's `screen_m.xml` and `screen_tt.xml` are unread** (`oag_game::preview::slideshow` takes no
  race mode); on the circuit checked all three name the same stills.
- **Pure's one preview mesh** (`Phantom.vex`, `TeamSelection_ApplySelection` `0x08951bd0`,
  [race-box-screens.md](../../docs/ghidra/functions/psp-pure-eu/race-box-screens.md)) is not wired:
  its trigger is at confidence 60.
- **Pure's `Layout` borrows Pulse's `panel` and `preview` rects**; its XML states
  `<Viewport> x=12 y=45 width=233 height=162`. Nothing drawn reads them today.
- German `RUNDEN-REKORD` runs into the neighbouring column; the original's handling is not captured.
- Pure's DLC packs ship encrypted and add more entries than were counted.
- Pulse's track preview meshes (10-23 KB, not the race ribbon) have not been decoded and looked at.
- Framing of the Pulse PSP and PS2 preview meshes is our own (`oag_game::preview::orbit_for`).
- Whether `Skin_ApplyToModel`'s four-slot swap
  ([ship-skin.md](../../docs/ghidra/functions/psp-pulse-usa/ship-skin.md)) applies to `ship_FE.vex`.

## Next Steps

1. Break at `0x08951bd0` and read screen `+0xe1`/`+0xe2` on a save deep into the campaign.
2. Give Pure's `Layout` its own rects from the `<Viewport>`.
3. Thread a race mode into `slideshow` for `screen_m.xml` and `screen_tt.xml`.
