---
status: measure
titles: [pulse, pure, 2048, omega]
updated: 2026-12-25
summary: "Whether Pulse PS2, Pure, 2048 and Omega have motion blur is unread; HD and Pulse PSP have none"
---

# Motion blur in the originals: Pulse PS2, Pure, 2048 and Omega are unread

HD/Fury (confidence 85) and Pulse PSP have no motion blur; the table and the rule for an
`original` setting value are in
[motion-blur.md](../../docs/rendering/motion-blur.md), "What the originals have, per title".
Decided 2026-10-05: the setting gains `original` (`oag_display::display::MotionBlur`,
`[graphics] motion_blur`) only on a title whose original has a recovered blur, at confidence 70
or more.

## Open

Leads, from strings and docs only, none verified:

- **Pulse PS2:** [camera.md](../../docs/ghidra/functions/ps2-pulse-eu/camera.md) has an unconsumed
  camera roll angle at `+0x124`, with "motion-blur direction" as one guess.
- **Omega:** a settings registrar names a `MotionBlur` group beside Vignette and DepthOfField
  ([lightmap-prelit.md](../../docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md)); keys and
  consumer unread.
- **2048:** `ImageMotionBlur` and a front-end `Motion Blur Ship Button` look like UI. Check the
  `.gxp` program names (`scripts/vita-gxp.py`).
- **Pure:** only the `ImageMotionBlur` string, which ships in every title from Pure on and is
  probably a front-end widget type; confirm and exclude it.

## Next Steps

One `oag-re` lane (lane name `mblur-originals`):

1. Static, per title (about 2 hours a title): find the race-time blur pass or prove its absence.
   Stay in the post-processing, frame-blend and render-target-feedback functions. The HD method
   (`scripts/rpcs3-hd-postchain.py`, `rsx-frame-census.py`, `rsx-fp-names.py`) is the template:
   complete frames only, programs named by microcode, inputs read at the pause.
2. Where static reading is ambiguous: a matched pair at speed and at rest (PPSSPP software renderer
   for the PSP titles, Vita3K for 2048).
3. Write the result per title in motion-blur.md and [status.md](../../docs/overview/status.md).
4. Wire `original` only at 70 or more: strength against speed, direction, skipped layers, whether
   the HUD is excluded. The new option needs its `string_id` and English text.
