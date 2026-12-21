# ADR-0129: ADR-0123 step 5, the frame as data, with stereo 3D as its milestone

## Status

**Accepted** (2026-12-21, by the maintainer, with the four answers under "Settled on acceptance"). It amends, for step 5
only, the rule that steps 5 to 8 wait for a second backend: the "Stop here" row of
[ADR-0123](0123-the-engine-owns-what-is-drawn-and-wgpu-draws-it.md)'s step table and decision 4 of
[ADR-0128](0128-adr-0123-steps-2b-3-and-4-and-model-held-materials-are-accepted.md). Both are
immutable and not edited. Steps 6 to 8 stay gated on a named backend.

## Context

Steps 1a to 4 of ADR-0123 and the `Model` step landed. A view's draws are plain data
(`ViewPass`), but a frame is not: targets and passes still live in the recorder.

The project decided (2026-12-21) to build stereo 3D before any new backend or console target. It
needs one frame described for two eyes, which is what step 5 describes. VR and a 3DS top screen
could build on the same two-eye frame later. They do not justify this step (ADR-0123 decision 5).

HD/Fury shipped stereoscopic 3D, so the law is measured and not invented. Evidence and scores:
[stereo.md](../../rendering/stereo.md).

| HD/Fury | Confidence | Read from |
| --- | --- | --- |
| Output is 720p frame packing (`0x81`): two 1280x720 eyes in one 1280x1470 buffer | 90 | 02.51, RPCS3 log |
| Options rows `3D Mode` (default off) and `3D Power`, added by update 02.30 | 85 | XML, RPCS3 log |
| The scene updates once per frame, before both eyes | 74 | 02.00 |
| Each eye rebuilds and flushes the whole draw list, the second with the game forced to paused | 74 | 02.00 |
| Parallel cameras: view x offset +-A and projection `m02` shift +-B, not toe-in. Zero parallax at `-z = m00 * A / B` | 74 | 02.00, two sites |
| 02.00: A = 0.1, B = 0.045, a development value the shipped mode replaced | 80 | 02.00 data |
| 02.51: per-camera (A, B) pairs scaled by `3D Power` and `min(1, 1950 / screen width mm)`; race camera A 0.12, B 0.040625 at 100 % | 84 | 02.51 Ghidra, RPCS3 memory read |
| About 51 px of 1280 far-field disparity, uncrossed; 02.51's law predicts 52 | 86 | 02.51 grabs |
| Each eye's scene target is 1280x720; one display swap per 3D frame, so both eyes run at the game's frame rate | 88 | 02.51, RPCS3 memory read |
| Flat HUD and front-end text at zero parallax | 85 | 02.51 grabs |
| Missile and Leach sights project with the eye offset | 74 | 02.00 |
| No pass is shown to branch on the eye; which passes run per eye is unread | 55 | 02.00 |

2048 and Omega were checked and differ: the Vita has no stereo output, and Omega imports
`libSceHmd` (PS VR), a path that is not traced.

## Decision

### 1. Step 5 is accepted, and stereo is its milestone

`FramePlan` describes a frame's targets and passes as data, with no wgpu type, as ADR-0123
decision 2 sketches it: probe blends, views, post, and then a last pass that lays the eyes into the
output. The `Backend` trait, `upload`, `prepare` and `SceneNeeds` belong to step 7 and are not
built.

- **A frame holds a list of views.** Each has its own `view` and `projection` matrix and names the
  targets it `writes` and `reads`. Step 3 left these out of `ViewPass`; step 5 adds them.
- **The plan holds matrices, not A and B.** Mono is one view. HD's law is one function that makes
  two views from the game camera. A later headset fills the same two views from its poses.
- **Mono output stays pixel-identical.**

### 2. Once per frame, and per eye

**State advances once per frame.** The simulation, the draw-side clocks, particle advance and
asset uploads run before the eyes. Preparing the second eye advances nothing, which is our form of
HD's forced pause.

**Every pass runs per eye by default.** The original's split is unread (55).

| Pass | Depends on the eye? |
| --- | --- |
| Hull probe blend, craft shadow maps and gather, advert cards | No. Running twice gives the same bytes |
| Scene, planar reflection, behind-the-glass target, portal view | Yes |
| Bloom and post | Yes, they read that eye's picture |
| Temporal histories (motion blur camera, jitter, FSR 3 record, exposure) | Yes. Each eye keeps its own, as each split-screen seat does |

The first row rests on our code. Split views with different cameras already share one set of shadow
maps, gather and advert cards (`Scene::does_frame_work`). The `mapped` tier is fitted on the craft
a view follows (`Scene::render_window`), the same craft for both eyes. The probe jobs come from the
craft's position (`EnvProbes::write`), and that blend is not gated to one view today. Sharing this
row between the eyes is a later, measured optimisation.

### 3. The three cases of ADR-0123, with two eyes

| Case | What changes |
| --- | --- |
| **2048 hull probes** (compute pass before the view) | The jobs come from craft positions, so both eyes read the same map. The pass is its own entry in `FramePlan`, ahead of both views. Running it twice is the safe default and changes no pixel |
| **HD water's planar reflection** (a view that feeds another) | The mirror is composed with the eye's own view-projection, so each eye needs its own reflection and its own frustum. The two eyes can reuse one allocation only if the plan orders reflection, view, reflection, view; a `TargetId` per eye states that dependency. The behind-the-glass target is the same case |
| **Bloom hand-off** (post decides the scene's format) | The format comes from settings and title, so it is one for both eyes and no pipeline is compiled twice. The chain runs per eye with per-eye history. Each title's order against the HUD stays `Title` data, applied per eye |

The HUD is drawn into each eye at the same place, so it sits at screen depth. Sights that follow a
world object use the eye offset.

### 4. Output modes

Off by default. An eye order switch is offered, as HD 02.00's `3D Eye Order` setting is.

| Mode | Layout | Standing |
| --- | --- | --- |
| Frame-packed | 1280x720, 30-line gap, 1280x720 | HD's own (90). Whether a desktop can put a display into this mode is unproven |
| Side-by-side | each eye in half the width | ours, chosen |
| Top-bottom | each eye in half the height | ours, chosen |
| Anaglyph | the two eyes in separate colour channels | ours, chosen. HD 02.00 names a developer anaglyph switch; its mix is unread |

In the half-size modes each eye keeps the full picture's field of view and is squeezed into its
half (chosen): the narrow-view widening of split screen does not apply.

**HD/Fury** gets 02.51's measured law, with its rows `3D Mode` and `3D Power`
([stereo.md, "The law lane 5b implements"](../../rendering/stereo.md#the-law-lane-5b-implements)).
The screen width a desktop feeds it is chosen, not measured.

**Pulse, Pure and 2048** ship no stereo 3D, and **Omega** ships no 3D TV mode (its PS VR path is
untraced). There it is an opt-in departure of
ours, as other backported effects are ([shadows.md](../../rendering/shadows.md)). Their A and B are chosen
per title and held as `Title` data ([ADR-0058](0058-per-title-behaviour-is-title-data-with-provenance.md)).
Every new menu row gets a `string_id` and English text.

### 5. Proof

**Mono**, for every step 5 lane:

- Pass count and order equal old and new for Pulse, Pure, HD, 2048 and Omega, from a temporary log
  at every `begin_render_pass` and `begin_compute_pass` call site, run with `OAG_WGPU_DEBUG=1` so
  the labels are there.
- Stills at `compare -metric AE` 0 (at least two ticks per title, one Zone, one split screen, the old
  binary twice as the control), and `final_state_hash` equal.
- Frame time not worse: `just bench-render` on the workstation, one and two views
  ([render-bench.md](../../tools/render-bench.md)), and on the Galaxy S24 the
  [in-game benchmark](../../tools/in-game-benchmark.md) when the maintainer runs it. The Steam
  Deck table ends with lane 5a's checkpoint (maintainer, 2026-12-21).

**Stereo:**

- With A = B = 0 the two eyes are equal at AE 0. This is the test that the second eye advanced
  nothing.
- HUD text starts at the same column in both eyes, and far-field disparity is about `2 * B * 640` px
  of 1280.
- A still per eye against HD's own capture where one exists. A pose-matched stereo pair does not
  exist yet.
- `final_state_hash` equal with stereo on and off.

### 6. Lanes, in order

Sizes are the handover scale (S, M half a day, L a day), with a confidence. They are estimates.

| Lane | What | Size |
| --- | --- | --- |
| 5a | `FramePlan` in mono: targets, passes, per-view matrices, `writes` and `reads` | L (30), ADR-0123's own figure |
| 5b | Two eye views with HD's law, per-eye targets and histories, HUD per eye, anaglyph | L (45) |
| 5c | Side-by-side, top-bottom, frame-packed, settings rows | S (55) |
| 5d | HD fidelity: sights at depth, the front-end backdrop's eye offset, a posed pair against the original | M (40) |
| 5e | Measure the stereo frame, then share the eye-independent passes if it pays | M (35) |

## What stays open

- **Which passes HD runs per eye.** A 02.00 read under RPCS3 (one breakpoint per restored save
  state) or a capture of one 3D frame. It does not block any lane, since per eye is the default.
- **Three 02.51 reads: done (2026-12-21).** `3D Power` scales B linearly and A as `min(1, 4p/3)`,
  with a screen-width factor (84); each eye draws at 1280x720 (88); the display swaps once per 3D
  frame (88). Still open on 02.51: the mode-0 camera `FUN_000f5d54`. Evidence:
  [stereo.md](../../rendering/stereo.md#0251s-eye-law-read-2026-12-21).
- **Stereo with split screen.** HD's present loop takes split screen and stereo as separate
  branches. The first lanes refuse the combination; the plan's list of views does not forbid it
  later.

## Settled on acceptance

- **HD uses 02.51's law** (maintainer, 2026-12-21): per-camera (A, B) pairs scaled by `3D Power`
  and `min(1, 1950 / screen width mm)`; the race camera is A 0.12, B 0.040625 at 100 % (84).
  02.00's B = 0.045 is kept only as that build's development value.
- **The desktop default output mode is side-by-side** (ours, chosen). Frame-packed, top-bottom and
  anaglyph are offered beside it.
- **HD without update 02.30 gets our own `3D Mode` and `3D Power` rows**, with `string_id`s,
  marked a departure as on the other titles.
- **Step 5 starts without a second backend**; steps 6 to 8 stay gated on a named one.

## Alternatives considered

| Alternative | Why it loses |
| --- | --- |
| A second backend first (the earlier condition) | None is named, so step 5 waits on nothing a player sees. Stereo gives it a real second consumer of the frame: two views and per-eye targets |
| VR first | Needs a headset to verify, OpenXR frame timing and 90 to 120 Hz. It has no measured law here yet. Stereo proves the two-view frame on any screen |
| Stereo outside `FramePlan`: two calls of today's render, or two split-screen columns with an eye offset | Cheapest, and it would show a picture sooner. But split columns widen the field of view, lay out one HUD per seat instead of one at screen depth, and draw into rects of one target where a headset needs an image per eye. The reflection and history rules above would be hidden in call order, with no list of passes to test without a device |

## Consequences

**Good.** A frame's passes can be listed and tested with no device. Stereo becomes a list of two
views, and VR a second source for it.

**Bad.**

- Lane 5a adds nothing a player sees.
- Per eye by default draws nearly the whole frame twice. The cost is not measured.
- Per-eye targets and histories cost video memory.
- The defaults for four titles are ours; HD's law is 02.51's, and only the screen width a desktop feeds it is ours.
- wgpu references mostly remain: this is still not "wgpu behind an interface".
