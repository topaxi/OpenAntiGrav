# The multisampled colour target is resolved or stored, never both

The race pass draws into a multisampled colour target and resolves it into the frame.
One pass does one of two things with the samples (`motion::msaa_ops`):

- **a whole picture, and the last view of a split screen**: resolve, then
  `StoreOp::Discard`;
- **every earlier view of a split**: `StoreOp::Store`, no resolve target, so the next
  view can load the samples.

The last view's resolve covers the whole attachment, so one resolve is enough. It
also replaces one resolve a view by one a frame.

Where the adapter says a transient attachment saves memory
(`AdapterInfo::transient_saves_memory`), the single-view target also has
`TextureUsages::TRANSIENT_ATTACHMENT`. wgpu then requires `Clear` or `DontCare` with
`Discard`, so a split draws into a second, ordinary target made on its first frame
(`Attachments::keep_msaa`). The browser reports `None` and never gets the usage bit.

## What a view draws after its pass waits for the resolve

A view's flares, wakes and borrowed boost zoom draw into the resolved target. Under MSAA
a split has no resolved picture until its last view, and that resolve covers the whole
target, so with a multisampled split all views draw these after the last one, in view
order (`Scene::draw_split_effects`). The wakes and flares then read the depth target
after every view has drawn: a later view loads it instead of clearing it, and every view
stores it (on a tile GPU too), so view 1's occlusion is still its own. MSAA off keeps them behind each view's pass.

Without this, on main, every view but the last lost them at 4x, and with them drawn per
view under one resolve the zoom's history, which the first view fills for all of them,
read an unresolved picture and darkened the last view.

Measured on the workstation at tick 600, per view against main: at MSAA off no differing
pixel (Pulse, HD/Fury and 2048, 2 and 4 views). At 4x, Pulse (boost zoom on) and 2048
change in every view but the last, which is identical to main. HD/Fury places no
wake and no flare in either view at ticks 600, 900 and 1300, so none of its effects are
exercised here. The
five recording paths (`OAG_SPLIT_RECORDING`) give one picture for a four-view Pulse race.
`split_screen_ground_truth::every_view_of_a_multisampled_split_keeps_its_boost_zoom`
holds it.

What reaches the frame target between two views, read from the frame plan
(`frame_plan::plan_split`) and each pass it lists:

| Pass of a split view | Frame target | With MSAA |
| --- | --- | --- |
| Shadow maps, advert cards, behind-the-glass or mirror, probe blend | own targets | unaffected |
| Portal (big screen) | own target, ahead of the views | unaffected |
| Scene pass, mod fragment shaders and engine textures in it | attaches it | loads; the last view resolves |
| Wakes, lens flare, sun flare | writes, some read it | after the last view |
| Borrowed boost zoom (`graphics.boost_zoom`) | reads and writes | after the last view |
| Motion blur, any level | told off per view | runs over all views after the last |

Post chains, bloom, photo controls (not in a split's plan) and the stereo output come
after the views. A split draws no HD boost zoom at all (`Scene::run_split_post`).

## A Mali-G78 draws a pass that stores and resolves as black

Measured 2026-12-27 and 2026-12-28 on a Galaxy S21 (SM-G991B, Mali-G78 MP14, driver
`v1.r38p0-01eac0`), headless captures from a test build, each looked at. "black" is
the HUD over a black scene:

| Build | Pulse, Pure, HD/Fury at 4x, 1 and 4 views | 2048 at 4x, 1 and 4 views | Pulse at 8x |
| --- | --- | --- | --- |
| release 0.5.0 (`e06ef99`) | **black** | correct | **black** (1 view) |
| resolve or store (above) | correct | correct | correct (1 and 4 views) |

- Main (`ffbc963efa`) was black in the same way (Pulse, Pure, HD/Fury at 4x, live and
  headless).
- **The phone offers no 2x** (its framebuffer sample counts are 1, 4 and 8), so
  `--msaa 2x` gives a picture identical to MSAA off.
- One build ran a four-view Pulse race at 4x three ways: store and resolve in every
  view (black), store without resolve plus a resolve in the last view (correct), and
  an earlier cut that discarded only single views (black). The store together with
  the resolve is what draws black; storing alone is fine.
- No validation error or warning is logged. Why the driver does this is not known.
  Why 2048 is unaffected is not known.
- A Galaxy S24 (Xclipse 940) draws main at 4x correctly. One Mali device was measured.

## Pixels

On the workstation's default GPU (the captures do not log the adapter), `--race
--autopilot --seed 1 --ticks 600 --size 960x544` captures of Pulse PSP, Pure PSP and
HD/Fury at MSAA off, 2x and 4x with one and four views (two and three were not captured,
here or on the phone) have no differing pixel between
main and the resolve-or-store change (with the borrowed boost zoom off, its default) (18 captures). Discarding on the split views changes the four-view
picture, so the comparison can see a wrong store op.

On the S21, HD/Fury with MSAA off differs between two captures of the same build (up to
about 500 of 1,175,040 pixels, peak 0.1), so HD is not compared byte for byte there.

## Cost

On the S21, `dumpsys gpu --gpumem` for the game's process in a live Pulse race,
median of three runs of three reads each (bytes, MB = 10^6):

| | release 0.5.0 | resolve or store |
| --- | --- | --- |
| 4x | 529 MB | 490 MB |
| off (two runs for 0.5.0, one for the change) | about 458 MB | about 454 MB |

The two builds differ by more than this change (0.5.0 against the branch), and MSAA
off agrees within the noise. The 39 MB is consistent with one 4x colour target at the
screen's size that the transient target never backs with memory; that is inferred.
`dumpsys meminfo` does not count it on this device. No
frame-time gain is claimed or measured: no timing was taken in a cool enough state.
The S24, the workstation's GPUs and Nobby's have no memory or time figure.
