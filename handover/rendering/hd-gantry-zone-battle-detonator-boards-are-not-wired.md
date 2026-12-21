---
status: ready-to-wire
titles: [hd]
updated: 2026-12-21
summary: "Zone board measured, agrees with ours on paper; Zone Battle board measured and ready to wire"
categories: [rendering, gameplay]
difficulty: medium (30)
---

# HD's Zone Battle and Detonator start boards are measured and not drawn

2026-10-08, `hd-gantry`: slot 8 is a 512 x 256 card. **2026-10-12, `hd-zone-board`: a Zone race now shows
its own board** (`321Go_Zone.vex`, `DATA00`'s copy, the loop icon assembling over 210 ticks): the blank
panel was the Zone grade replacing the quad's albedo, not the model. See `docs/rendering/start-gantry.md`,
"Wipeout HD: the Zone board". Zone Battle and Detonator are what is left.

## Open

- ~~Detonator (14) needs a mode~~: **wired 2026-11-13** (`Mode::Detonator`, `gantry_mode`; HD's
  `321go_hd_detonator.vex` is the one `DATA00` copy). Its 210 assembly ticks are Zone's, chosen.
- **Zone Battle's board is not chosen.** Zone Battle (`GetMode()` 13, and 21 on the PS4) has a `Mode` now, and
  its board still has to be chosen; the rule is `oag_title::adverts::Adverts::mode_gantries`, which is a
  `Mode::Zone` rule today and would become a table by mode id. Files: `321Go_HD_Zone_Battle.vex`,
  `321Go_HD_Detonator.vex`; both are loaded as a card the same way, and each probably needs its own check
  of which `DATA0N` copy is live (the game's own load order is last-wins, `data00` last).
- **The Zone board's onset and after-GO behaviour are measured and agree with ours on paper**: first piece 178 ticks
  before release (ours 180), loop held with side triangles every 87 +- 2 ticks (ours: `race_windows`, the 86-tick
  pre-lap loop). Not compared by picture. Evidence: `docs/reverse-engineering/rpcs3-capture.md`, "A third look".
- **Zone Battle's board is measured**: three chevrons and side triangles, first piece 139 to 145 ticks before release
  (prediction: its first key sits about 35 to 41 frames into the asset's own timeline, unchecked), stays after GO;
  its loop period is unmeasured (the craft drives away, only 14 game s held behind HUD or moving scenery).
- **How the original keeps the board in a Zone race**: the Zone variant of the quad's material
  (`sign_emissive_glow`, block #7) samples no albedo. Ours switches the grade off for that quad (chosen,
  not measured, `ZONE_EXEMPT_RATE`). If the original selects the variant per chunk, the same per-material
  rule would also stop the blanket grade reaching the sky, pads and signs, which `zone.wesl` calls an
  approximation.
- HD's own code site (which function fills the name) is unread; the only references to the four names
  are the hash registration loop at `0x003f1300`.

## Next Steps

1. Picture check only: render ours `--mode zone` at about 2.5 and 0.9 s before the release, at it and 14 s after,
   against `data/reference/hd-zone-battle/43` to `46` and `62` (nothing to wire unless it differs).
2. `Mode::ZoneBattle` exists: add its row to the chooser, check which `DATA0N` copy of
   `321Go_HD_Zone_Battle.vex` is live, and compare with frames `49` to `52`.
