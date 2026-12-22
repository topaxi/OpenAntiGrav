---
status: ready-to-wire
titles: [hd, omega]
updated: 2026-12-21
summary: "Lane 5b landed: HD draws two eyes by 02.51's law in one FramePlan, anaglyph only (OAG_STEREO); next 5c and per-eye temporal upscaling"
size: XL (45)
difficulty: hard (40)
---

# Stereo 3D first, shaped so VR plugs in later

2026-10-13, queued by the maintainer. No work started. HD/Fury shipped
stereoscopic 3D for 3D TVs, and Omega shipped PlayStation VR. Neither title's
3D or VR code path has been looked at in this project; nothing here is
recovered from an executable.

**Decision (maintainer, 2026-10-13): one stereo layer serves both, built in two
steps.** Stereo 3D lands first. VR is not built alongside it, but the stereo
lane is shaped so VR is purely additive. Doing both at once would hold stereo
back behind OpenXR frame timing, which only a headset can verify. Both modes
are render-side only, so they backport to every title, Pulse and Pure
included, behind the opt-in rule for later-title features on earlier titles.

## How the two differ

| | HD/Fury stereo 3D (PS3, 3D TV) | Omega VR (PS4, PSVR) |
| --- | --- | --- |
| View source | The game camera, offset per eye | Head-tracked eye poses |
| Projection | Parallel eyes plus a projection image shift (measured 2026-12-21, below) | Asymmetric (off-axis) per eye, from the runtime |
| Output | 720p frame packing, two 1280x720 eyes (measured) | Per-eye images, lens warp and reprojection by the headset's runtime |
| Rate | The display's | 90-120 Hz, low latency |
| Comfort | Depth strength, HUD depth | Horizon lock against roll, cockpit view, HUD in the world |

The HD column's projection and output rows are measured (next section); the rest is general knowledge, not a measurement.

## HD/Fury measured (2026-12-21)

Evidence and scores: `docs/rendering/stereo.md`; names:
`docs/ghidra/functions/ps3-hdfury-eu/stereo.md`. What step 5's `FramePlan`
(ADR-0123) must carry for two eyes:

- **Shared pre-pass**: the scene update runs once per frame, before both eyes (74).
- **Per-eye views**: each eye rebuilds and flushes the whole draw list (74).
  The second eye runs with the game paused, so nothing advances twice.
- **Per-eye projection**: view translation += `+-A` along the camera's right
  axis, projection `m02` = `+-B`: an asymmetric frustum, not toe-in (74).
  02.00 defaults A = 0.1, B = 0.045 (80). **02.51 (read 2026-12-21, 84)**: three
  (A, B) pairs, one per camera mode; the race camera's is A = 0.12 x s x
  min(1, 4p/3), B = (65/900) x 0.5625 x s x min(1, p), with p = `3D Power`/100 and
  s = min(1, 1950 / screen width in mm) from `cellVideoOutGetScreenSize`
  (default 900 mm). At 100% that is B = 0.040625, 52 px of far disparity,
  matching the 51 px capture (86). Front-end backdrop: A 0.01, B (65/900) x 0.2.
  Eye order is a setting in 02.00; 02.51 forces it to normal.
- **HUD depth**: flat HUD and front-end text at zero parallax (85);
  world-anchored sights project with the eye offset (74).
- **Target**: 720p frame packing, `0x81`, two 1280x720 eyes (90); 02.51
  composites each eye as a 1280x720 rectangle, forces the 1080p width
  throttle off (80) and flips in VSYNC mode (85). Measured on RPCS3: each eye's
  scene target is 1280x720 (88), and the display swaps once per 3D frame
  (two flip calls, one swap), so each eye runs at the game's frame rate (88).

Still unread (measure; recipes in `docs/rendering/stereo.md`):

- **For 5e: measured 2026-12-22** (`docs/rendering/stereo.md`, "Which passes run
  per eye"): the original shares no render pass between the eyes (92). Ship depth,
  sun occlusion and card targets are redrawn with identical matrices, so sharing
  them is an optimisation of ours, not the original's. Its 320x180 bloom history
  blends the other eye's previous picture in 3D (88). Unread: whether the hull
  probe SPU job (`0x003c4a70`) runs per frame or per eye.
- **For the sights and backdrop wire lane: measured 2026-12-22**
  (`docs/rendering/stereo.md`, "Sights, the race camera and the backdrop, read
  live"; frames and poses in `data/reference/hd-stereo/`). Ready to wire:
  project the Missile and Leach sights with each eye's own race matrix (A 0.12,
  B 0.040625), so they sit at the target's depth (92), with the flat HUD staying
  at zero; give the menu backdrop A 0.01, B (65/900) x 0.2 (92, about 18.5 px at
  1280 wide). Pose ours from `grid-0000.json`'s `render_mono` (Vineta K, Feisar).
- 02.51's mode-0 camera (`FUN_000f5d54`) is unidentified; wiring needs only
  modes 2 (race) and 1 (front end).
- Omega imports `libSceHmd`; its VR path is not traced (callers of `sceHmd*`).

## Decided: 3D forces SCENERY SORT to `depth` on Pulse and Pure (2026-12-22)

While stereo 3D is on, Pulse (PSP and PS2) and Pure draw with `ScenerySort::Depth`, whatever
the player's `scenery_sort` says. It lands with the lane that gives these titles an eye law;
until then they draw mono and nothing applies it. HD, Omega and 2048 are not affected: they keep
their own order and offer no choice (`docs/rendering/draw-order.md`, "SCENERY SORT").

Likely reason, not measured: `original` orders whole tree meshes by one key each, so a farther
tree can be drawn over a nearer one, which contradicts the depth the two eyes show.

What that lane has to do:

- Force the value where it is applied (`session/draw.rs`, the two `set_scenery_sort` calls, and
  `race_capture.rs`), not in the saved setting: 3D off gives the player's own choice back.
- A race that starts under `original` leaves the foliage pipelines unbuilt
  (`foliage_later`, `session/foliage.rs`). A race that starts in 3D builds them at load, and
  switching 3D on in the pause menu starts the same build the SCENERY SORT row starts.
- Show the SCENERY SORT row as `depth` and greyed while 3D is on, with a reason.
- Test per title (Pulse PSP, Pulse PS2, Pure): 3D on with the setting at `original` writes
  foliage depth in both eyes; 3D off does not. On PS2 the picture moves little, because its trees
  already write depth and only its few list-B meshes change.

## Open

The stereo lane takes these design constraints, so VR is additive:

1. **The camera returns a list of views, each with its own view and projection
   matrix**, not one camera plus an eye offset. A hard-coded symmetric frustum
   shifted sideways would force VR to rewrite the camera.
2. **The view source is swappable**: mono, stereo around the game camera, and
   later OpenXR poses. The renderer consumes views and knows no source.
3. **Each view renders into its own target or texture layer, and output is a
   separate step.** Stereo packs side-by-side, top-bottom or anaglyph in
   `oag-present`; VR hands the views to the runtime. wgpu multiview (one draw
   broadcast to two layers) is the efficient path where the backend has it.
4. **The HUD is drawn at a depth**, not stamped flat on the final image. Stereo
   needs it anyway (a flat HUD sits at screen depth and fights the scene), and
   it is the step toward VR's in-world HUD panel.
5. **The render rate is separate from the 60 Hz tick.** Stereo does not need
   this. VR's 90-120 Hz needs the renderer to draw poses between ticks, and
   since 2026-10-13 it does: a renderer sets `Race::set_draw_alpha` from its
   own frame clock before it draws and the race's camera and model accessors
   blend the last two ticks (`docs/rendering/between-ticks.md`). A headset's
   predicted display time maps onto the same alpha. What is still stepped is
   `drawing-between-ticks-what-is-still-stepped.md` in this directory.

Out of the stereo lane: OpenXR, head tracking, lens warp and reprojection
(the runtime owns those), comfort options and a cockpit view.

The simulation sees none of this: no state hash moves, and `oag-render` and
`oag-present` are outside the determinism scan.

Per-title presentation work, for both modes:

- **HUD depth or panel**, per title's HUD layout.
- **Comfort camera** (horizon lock): a camera choice, labelled chosen, not
  measured, unless recovered from Omega.
- **Cockpit view**: HD/Fury and Omega ship cockpit models; Pulse and Pure have
  none, so VR there is the chase camera or a bare nose camera.

Fidelity reference, unread: HD's 3D settings (eye separation, convergence, HUD
depth) and Omega's VR settings (comfort options, cockpit, HUD placement) live
in their executables and front-end data.

## Next Steps

Next: [ADR-0129](../../docs/architecture/adr/0129-adr-0123-step-5-the-frame-as-data-with-stereo-3d.md)
(**Accepted** 2026-12-21: side-by-side default, own rows on HD before 02.30) puts the
steps below into `FramePlan` lanes 5a to 5e; 5a first.

**HD's law is 02.51's (maintainer, 2026-12-21), superseding B = 0.045.** Lane 5b
implements `docs/rendering/stereo.md`, "The law lane 5b implements": per-camera
(A, B) pairs scaled by `3D Power` and `min(1, 1950 / screen width mm)`. Race
camera A 0.12, B 0.040625 at 100 % (84); front-end backdrop A 0.01, B 0.014444
(80); mode 0 (`FUN_000f5d54`, unidentified) A 0.01, B 0.014444 (72); HUD 0.
Desktop screen width (chosen): 900 mm, the original's fallback, or a
player-set size in inches.

1. **Landed (lane 5b, 2026-12-21)**: multi-view camera plus anaglyph output,
   behind `OAG_STEREO=anaglyph` (`docs/rendering/stereo.md`, "Wired"). HD only
   (`Looks::stereo`); the HUD sits at screen depth; each eye keeps its own
   camera history and HD exposure lane; capture writes both eyes and the
   anaglyph. Left open by 5b:
   - **Temporal upscaling per eye.** The window resolves spatially in stereo
     (`RaceStage::temporal` answers `None`): FSR 3 needs a second history and
     its resolve inside `render_stereo`'s per-eye hook (`after_eye`), before the
     right eye overwrites depth and velocity. Half a day.
   - **The window's eyes are laid before the resolve**, so the window has one
     framebuffer, and FXAA, SMAA or FSR 1 run on the laid picture, whose luma
     mixes both eyes; per-eye framebuffers are 5c's, since side-by-side and
     frame-packed outputs need each eye resolved to its own rectangle anyway.
   - **Dynamic resolution holds its scale** in stereo (the frame is not timed,
     as for a split); timing both eyes is open.
   - **Pulse, Pure, 2048, Omega** have no law; an opt-in law is chosen values
     (`StereoLaw` with `Origin::Chosen`), then a check of Pulse and Pure's glow
     over the HUD (`Scene::composite_bloom`), one buffer per frame that the
     right eye's draw overwrites.
   - Front-end backdrop law (mode 1) is not wired: the menus draw mono.
2. Side-by-side and top-bottom packing for 3D TVs and a settings entry, with a
   `string_id` for each new menu row. An hour or two on top of step 1.
3. RE pass on Omega's VR settings, and the HD reads still listed above; HD's
   eye law and defaults are read (2026-12-21).
4. VR through OpenXR: render interpolation (constraint 5, landed), runtime submission,
   comfort camera. A week or more; needs a headset to verify.
