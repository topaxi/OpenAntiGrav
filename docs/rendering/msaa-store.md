# The MSAA colour target is not stored

The race pass draws into a multisampled colour target and resolves it into the frame.
Only a later view of a split screen reads the samples again, so a single view ends the
pass with `StoreOp::Discard`, and a split with `StoreOp::Store`
(`Attachments::msaa_for`, `crates/raceplay/src/scene/motion.rs`).

Where the adapter says a transient attachment saves memory
(`AdapterInfo::transient_saves_memory`), the single-view target also has
`TextureUsages::TRANSIENT_ATTACHMENT`. wgpu then requires `Clear` or `DontCare` with
`Discard`, so a split draws into a second, ordinary target made on its first frame.
The browser reports `None` and never gets the usage bit.

## A Mali-G78 draws a black scene when the samples are stored

Measured 2026-12-27 on a Galaxy S21 (SM-G991B, Mali-G78 MP14, driver
`v1.r38p0-01eac0`), Pulse, Pure and HD/Fury, MSAA 4x, in the live game and in a
headless capture:

| Build | 4x, one view | 4x, four views | 2x, four views | off |
| --- | --- | --- | --- | --- |
| samples stored (main `ffbc963efa`) | **black, HUD only** | **black** | correct | correct |
| `Discard`, transient texture | correct | black | correct | correct |
| `Discard`, ordinary texture | correct | black | not run | not run |

No validation error or warning is logged. The store operation decides it: the two
`Discard` builds give byte-identical captures of Pulse at 4x with one and four views
(the ordinary-texture build ran those two headless captures only). 2x with one view
was not run. **A split screen at 4x is still black on this device**, because its
later views load what the earlier ones stored.

A Galaxy S24 (Xclipse 940) and the workstation's GPU draw the stored path
correctly. One Mali device was measured.

## Pixels

On the workstation's default GPU (the captures do not log the adapter), `--race --autopilot --seed 1 --ticks 600 --size 960x544` captures of
Pulse PSP, Pure PSP and HD/Fury at MSAA off, 2x and 4x with one and four views are
byte-identical before the change, after it, and with the transient usage forced on
(54 captures, compared by file hash between builds of one commit;
across commits compare pixels, the PNG carries the build). Discarding on the split views changes the four-view picture, so the
comparison can see a wrong store op.

On the S21, HD/Fury with MSAA off differs between two captures of the same build (up to
about 500 of 1,175,040 pixels, peak 0.1), so HD is not compared byte for byte there.

## Cost

No gain is claimed, and "no worse" is not established. The one S21 pair at MSAA 2x
(Pulse, live, 60 s, unlimited frame rate) read a median scene pass of 8.12 ms before
and 10.17 ms after, one run each, with the phone at thermal status 0 to 1, which is
too hot for a timing. `dumpsys meminfo` does not count the image on this device.
