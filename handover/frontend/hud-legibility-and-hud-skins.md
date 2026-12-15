---
status: ready-to-wire
titles: [all]
updated: 2026-12-14
summary: "HUD halo about 43 percent closed and the blend underived; hud_scale settings row unbuilt"
difficulty: hard (30)
---

# HUD legibility and HUD skins across titles

Investigation done 2026-10-06; the halo and the stretch filter landed the same day
(`hud-crisp` lane), findings and confidence on
[hud-skins.md](../../docs/ui/hud-skins.md) (part D is what was built). Short version: Pulse's glyph body
matches the original at 1x, but our glyph quad is clipped to the metric box so
the baked outer halo is cut off, and the authored `borderExtendPixels` (HUD 5,
HUDSmall 3) is read by nothing; on top of that a 480x272 raster is stretched
3-8x with linear filtering. HD, Omega and 2048 ship Pulse's HUD atlas at
exactly 4x but not Pulse's typeface at high resolution.

## Open

- The halo is about 43 % closed against PPSSPP's software renderer (rings 2-4
  still 0.07-0.10 lighter), and `best` peaks at 200-218 in the original
  against our 254; the blend is not derived. `hud_scale` below 100 % render
  scale or under FSR acts at the internal resolution (not measured). What the original does with a
  tightly packed face (Pulse PSP's menu faces, 2048's NEOSANS) is not captured;
  our reach cut to half the gap is chosen, not measured.
- The bright-backdrop frame (boost pad) behind the washed-out bottom-left
  readouts is not reproduced; the bloom term over the HUD is measured only on
  dark-backed frames (mean 0-1.5, max 29 of 255).
- Pure: drawn and screenshotted, no PPSSPP Pure frame measured.
- `arcade_hud_old.xml` and `hud_timers.xml` (HD, Omega, 2048) are unreferenced
  from data; whether any executable draws them is unchecked.
- 2048's original route to `2097_hud`/`wo3_hud` and Omega's default HUD are unmeasured (ours
  offers 2048's two sets, `hud-skins.md` part F).
- **Omega's 2048 mode ignores `HUD STYLE`** (only `OFF` applies): `checked, applies, not wired`.
  Wiring would mean deciding whether a 2048-era circuit may draw Omega's HD-lineage `2097_HUD`
  (the original names `2048_hud` outright), then giving `CircuitLineage` a skin list (about half a
  day).
- Retro skins, not modelled: the clock's grey blink under 4 s, `nrgBarWo3`'s slanted edge and
  97-unit floor, and Omega's own laws (not decompiled). HD's default skin probably prints `99`
  in a Speed Lap's second hexagon (same function; capture one first). The `wo3` Time Trial's
  record text overlaps itself top right: no original frame yet.
- `hud_scale` has no settings row and no per-title default; `sharp-bilinear`
  everywhere raster is a chosen default (Deck: `integer` shrinks the HUD 25 %).

- **Census 2026-10-16** ([hud-assets.md](../../docs/ui/hud-assets.md)): the `HUD Style` list
  (`HD`, `2097`, `WIP3OUT`; default `HD`) and its `PI_HUD` unlock rows (loyalty 6000 / 10000,
  `Values Location=` names `Data\XML\2097_hud` / `wo3_hud`) are in HD Fury, the plain HD PSN
  download and Omega, so the two retro skins are reachable on all three and none is selectable
  here. HD's `splitscreenzone_hud` carries `zone_hud_2097*`/`zone_hud_wo3*` (the Zone split follows
  the setting), and `HUD Style P2` gives split player 2 its own. Omega alone adds `HUD Effects`
  (`OPT_HUD_EFFECTS`, default on), unread.

## Next Steps

1. ~~Draw the halo (`borderExtendPixels`)~~ and ~~a HUD scale filter for
   raster-HUD titles~~: landed (`hud-skins.md` part D). Optional: a settings row
   for `hud_scale`, as a follow-up.
2. ~~`skins` table, HD's and Omega's `2097` and `wo3`~~: landed 2026-10-16
   (`hud-skins.md` part E). The loyalty gate landed 2026-10-16 (HD's own `any` evaluation inherited from Pulse, untraced). Open from it: `HUD Style P2`. The retro looks were compared against the
   original and the runtime rules wired 2026-12-14 (`hud-readouts.md`, "The retro skins").
3. **Pulse sprites from the 4x sheet** when HD, Omega or 2048 is also mounted:
   an asset substitution, not a skin; sprites only, the text stays 25 px. Needs a
   product decision first (a Pulse draw depending on a second disc). Not built
   in the `hud-crisp` lane.
4. Low: the 0.6-scale readout loses ink only below about 800x450; reproduce the
   bright frame on both sides and capture one PPSSPP Pure frame.
