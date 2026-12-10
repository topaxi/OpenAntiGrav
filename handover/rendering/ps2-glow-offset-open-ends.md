---
status: measure
titles: [pulse]
updated: 2026-12-10
summary: "PS2 glow: PAL front-end frame unread (ours uses a likely 60 Hz 640x448); original lands 1 to 3 px short of 5/512; live row untested"
size: S (60)
difficulty: easy (60)
---

# Pulse PS2 glow offset: open ends

Evidence: [`docs/rendering/ps2-bloom.md`](../../docs/rendering/ps2-bloom.md), "The offset".

## Open

- **PAL front-end frame unread.** `FRONT_END_FRAME` (`crates/game/src/render/glow.rs`) is
  640 x 448, read off menu states that were very likely in 60 Hz (the 2.9.168 main-menu
  state switches PCSX2 to NTSC). The race uses PAL's `5/512`, so the two may mix modes.
- **The original's net shift is 1 to 3 px short of nominal at 1280 x 720.** The GS
  corner-sampling reading is unverified; ours draws the nominal `5/512`.
- **The picture trails the RAM by 3 to 4 frames** on a PS2 grab at speed, one capture.
- **The live session path of GLOW OFFSET has no test**: the `apply.rs` arm and the
  `set_glow_offset` calls in `app/session/draw.rs` and `windows.rs`. BLOOM has none either;
  a session needs a window and a GPU. The headless and renderer paths are tested.

## Next Steps

- One F9 dump of the PAL Main Menu or Grid Selection: read `FRAME_1`'s `FBW` and
  `DISPLAY1` (`scripts/pcsx2-gsdump.py`).
- To test the shift reading, cut a dump after the downsample and compare the buffer
  against a corner-sampled and a centre-sampled reduction of the frame.
