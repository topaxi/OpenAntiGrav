---
status: ready-to-wire
titles: [hd]
updated: 2026-12-21
summary: "Zone board onset and post-GO hold measured (ours fades, original holds); Zone Battle board measured, ready to wire"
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
- **The Zone board's post-release behaviour is measured and ours differs**: the original holds the loop with side
  triangles flashing (about every 88 ticks, one take) and never fades; ours runs on and fades to the arrow by about 6 s.
  Ready to wire. Evidence: `docs/reverse-engineering/rpcs3-capture.md`, "A third look".
- **Onset measured**: Zone's first piece 178 ticks before release (ours 180, fine); the 210-tick reading is gone.
  Zone Battle's board (three chevrons, side triangles) starts 139 to 145 ticks before release and stays after GO.
- **How the original keeps the board in a Zone race**: the Zone variant of the quad's material
  (`sign_emissive_glow`, block #7) samples no albedo. Ours switches the grade off for that quad (chosen,
  not measured, `ZONE_EXEMPT_RATE`). If the original selects the variant per chunk, the same per-material
  rule would also stop the blanket grade reaching the sky, pads and signs, which `zone.wesl` calls an
  approximation.
- HD's own code site (which function fills the name) is unread; the only references to the four names
  are the hash registration loop at `0x003f1300`.

## Next Steps

1. Wire the Zone board's post-release hold and side-triangle flashes (ready-to-wire; reference frames
   `data/reference/hd-zone-battle/43` to `47`, `62`).
2. `Mode::ZoneBattle` exists: add its row to the chooser, check which `DATA0N` copy of
   `321Go_HD_Zone_Battle.vex` is live, and compare with frames `49` to `52`.
