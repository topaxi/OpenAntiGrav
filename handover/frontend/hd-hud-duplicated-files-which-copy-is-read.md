---
status: measure
titles: [hd]
updated: 2026-12-25
summary: "HD ships some HUD XML in several archives; whether the original reads our copy is unread for zone_hud and four others"
categories: [frontend, tooling]
---

# HD's duplicated HUD files: which copy the original reads

All eighteen HUD roots compose. Several ship in more than one archive with different content, and
`Archives::holder_of` picks `DATA00`, then `DATA02`, then the rest
([hd-hud.md](../../docs/formats/hd-hud.md), "The same path ships in more than one archive").
Measured so far: Eliminator draws `DATA00`'s copy (ours already), and
`HUD_damage_indicator.xml` is read from `DATA06`, not our `DATA02` (handled for that one file).

## Open

- **`zone_hud.xml` resolves to `DATA02`, the only one of three copies without the
  `Zone Perfect Txt` widget** (`ER_PERFECT`, "PERFECT"). `DATA03` and `DATA06` carry it. A player
  would miss that text if the original reads either.
- **`hud_lap_ghost.xml`, `hud_positions.xml`, `rankings.xml` also differ in `DATA06`**, and which
  copy the original takes is unmeasured, as for the other duplicated roots (`speedlap_hud.xml`).
- **The general precedence rule is unknown.** The routes already walked are in hd-hud.md, "Routes
  already walked in the executable"; most predate the Ghidra two-TOC fix.

## Next Steps

1. In an RPCS3 Zone race, check whether the HUD object holds a non-null `Zone Perfect Txt` pointer,
   the method that settled `DamageBarShieldBg`
   ([hud-readouts.md](../../docs/ghidra/functions/ps3-hdfury-eu/hud-readouts.md), "The shield
   countdown"). No clean zone is needed.
2. For the general rule, redo the cross-references from the mount strings on the fixed import.
