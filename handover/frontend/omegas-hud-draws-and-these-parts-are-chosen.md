---
status: re-first
titles: [omega]
updated: 2026-12-01
summary: "Which race selects Omega's 2048_hud set is unread; Zone classes and runtime tables open"
categories: [frontend, rendering]
---

# Omega's HUD draws off HD's five roots and its own `.gnf`; the 2048 skin set, Zone classes and the runtime tables are open

2026-10-06, `omega-hud`. Evidence and every number: [omega-status.md](../../docs/formats/omega-status.md)
(the in-race HUD section) and
[race-hud-selection.md](../../docs/ghidra/functions/ps4-omega-eu/race-hud-selection.md).

**Shipped.** `oag_omega::hud` names `Data\XML\{Arcade,Elimination,TimeTrial,SpeedLap,Zone}_HUD.xml`
(measured off the single-player race managers) and `texture_extension: .gnf`; the HUD font takes
`Space::font_texel_scale` so Omega's 2x faces lay out at HD's size. The two HUD-atlas WARN lines are
gone. Disc-backed: `crates/raceplay/tests/omega_hud_ground_truth.rs`. An earlier "Omega ships no per-mode
composition" claim was a truncated census (NUL-separated PS4 manifest read by `scripts/psarc.py`).

## Open

- **2048-mode circuits draw no held-pickup icon** (checked 2026-12-01, `--mode single_race --give rocket` on Altima: the HUD
  matches the no-give render; the HD-mode hexagon is within 0.6 px in place of the original,
  [pickups.md](../../docs/gameplay/pickups.md#pulse-hd-2048-and-omega-against-the-original-2026-12-01-hud-pickup-pairs)).
  Needs the `.gnf` rectangles for `pickup_icon_uv`
  ([omega-status.md](../../docs/formats/omega-status.md)) and an original frame in that mode (the `wipeout_pc` walk with GAME
  MODE 2048; a weapon pad needs steering unless 2048's Time Trial gives a free Turbo, untried).
- **Which race selects the `2048_hud\` set.** It composes on Omega and its atlases resolve, but its
  constructors are reached by virtual dispatch (`FUN_015ae4d0`, `FUN_015ac880`, `FUN_015bc700`) and
  `Title::hud` is one set per title. Likely the `environments2048` circuits, as with particles; not read.
- **`wo3_hud` and `2097_hud`** are the "HUD Style" values the arcade manager branches on; wired
  2026-10-16 (`oag_omega::hud::SKINS`, all five modes, unlocked; the other managers' branches are read
  off their literals only).
- **Zone's speed-class text** draws nothing: `zone_speed_classes` is `None` until Omega's class names
  are read.
- **`always_on`, sights, `RUNTIME`, `shield_percent`, `message_slots` are HD's readings**, chosen, not
  measured; every name exists in Omega's layouts, the values are unchecked. No PS4 emulator to compare.
- **The HUD font's half-size layout is an inference (confidence 60)**, shared with the front end.
- **Pilot Assist's indicator is wired (2026-10-11)** from the roots' own `HUD_assist_indicator.xml`
  (HD's four widgets; Zone none); the `2048_hud` set's `PilotAssist` icon waits on the selector above.
- `hdHUD.gnf` is HD's art in part redrawn (mean difference 17 of 255); what changed is not looked at.

- **Census 2026-10-16** ([hud-assets.md](../../docs/ui/hud-assets.md)): `2048_hud` is 119 files on Omega
  (2048's 56 plus `_hd`, `_vr`, `_vr_ext` and `_splitscreen_h/_v` per mode, `.2x.gnf` atlases); the
  bare root and `2048_hud` both compose; five `hud/zone_battle_hud_*.vex` the HD-lineage layouts name
  are absent from Omega (dangling). The `HUD Style` list default is `HD`, which with the arcade
  manager's fall-through puts the bare root as the default (reach 80). `HUD Effects` is read by nothing.

## Next Steps

1. Read the 2048-lineage manager's selector (xrefs to the vtables near `0x018c2380`) and make
   `Title::hud` choose by circuit lineage if it is measured.
2. Read Omega's Zone class strings and fill `zone_speed_classes`.
