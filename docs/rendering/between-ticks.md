# Drawing between simulation ticks

The simulation steps at a fixed 60 Hz
([ADR-0007](../architecture/adr/0007-fixed-timestep-vs-original.md)); the
window draws at whatever its frame limiter allows (240 by default, 144 on a
common panel). Until 2026-10-13 every frame inside one tick redrew the same
state, so above 60 fps the craft, the camera and everything tick-driven moved
in 60 Hz steps, each held for two to four frames unevenly: judder at any frame
rate but an exact 60. The window now draws each frame between the last two
ticks, by how far its frame clock has got into the next one.

This is an enhancement of this project's, not a recovery: the originals ran a
variable timestep and drew every frame from a fresh state.

## How it works

Code: `crates/raceplay/src/between_ticks.rs`. Tests: its unit tests in
`crates/raceplay/src/tests/between_ticks.rs` and the disc-backed
`crates/raceplay/tests/between_ticks_ground_truth.rs`.

- **A draw-side history, never `World`.** At the start of every tick path
  (`Race::tick`, `Race::tick_intro`, `Race::tick_cosmetics`) the race copies
  the poses a draw reads into `RaceView`, which is out of the state hash. So
  the previous pose is always exactly one tick old, including below 60 fps
  where one frame runs several ticks.
- **A draw alpha on the race.** `Race::set_draw_alpha` sets how far between the
  previous tick and the current one the next reads are. The window sets the
  frame clock's `TickClock::interpolation_alpha` before it draws a race and
  puts `1.0` back after the HUD; every tick path puts `1.0` back too, so
  nothing the tick computes reads a blend. `1.0` is the current tick exactly.
  The frame acquires its swapchain image before it reads the clock
  ([engine lifecycle](../architecture/engine-lifecycle.md), "Frame
  structure"), so under a blocking present mode the alpha describes the moment
  after the acquire's wait, not before it.
- **Blended at the choke points.** The accessors every continuous pose is read
  through blend by the alpha, so their readers follow without each being
  changed:

  | Accessor | What follows it |
  | --- | --- |
  | `RaceView::view`, `Race::view_unshaken` | every camera reader: the sky, the fog and PVS eye, opaque sorting, billboard axes, the lock-on reticle, the LOD eye, the motion blur's shake term |
  | `RaceView::vertical_fov` (the speed widen and the boost kick) | the projection and the LOD switch |
  | `RaceView::ship_model_matrix_of` | hull, shield shell and cockpit sphere, engine flame, boost plume, absorb overlays, wrecks, shine, the shadow map's casters and blob silhouettes, the exhaust nozzle, HD's engine lights |
  | `RaceView::body_between` | the blob shadow's ray, which reads the body's own pose (no barrel roll, no model yaw) |
  | `Race::projectile_between` (inside the weapon model matrices) and the billboard fallback | every live projectile body, HD's rocket point lights |
  | `Race::ghost_draw_matrix` | the replay ghost |
  | `Race::trail_head_of` | the PSP ribbon and the HD tube: the nozzle as drawn at age 0, every older sample at its fractional age (below) |
  | `Race::clock_seconds` | texture scroll, `Anim Transform` nodes, the flame surface's scroll |

  Positions lerp, rotations slerp along the shorter arc (glam's `Quat::slerp`),
  scales lerp; a view matrix is blended as the camera transform it inverts, so
  the eye moves in a straight line and turns about itself.
- **The `original` tier's hulls are gathered per tick and lerped.** The gather (a floor ray per
  hull vertex, about 1.7 ms a frame on Pulse's eight-craft grid, 0.4 ms a tick since each distinct point is asked once) used to run every drawn frame
  from the blended pose. It is now taken at each tick's own poses (`Race::pose_generations` keys
  the cache, `Race::ship_tick_model` and `ship_tick_body` read the tick exactly) and a draw
  between ticks lerps the projected vertices of the last two by the alpha, skipping a craft
  whose blend `Race::ship_swept_from` says is skipped. At alpha `1.0` it is the tick's gather
  untouched. See "Chosen, not measured" below and
  [split-screen.md](split-screen.md#cost) for the size of the difference.
- **The trail rings are read at fractional ages** (2026-10-27,
  `crates/fx/src/exhaust/ribbon.rs`). Sample `k` of the PSP ribbon and the HD
  tube is drawn at age `k - 1 + alpha` with the drawn nozzle at age 0, so its
  stretch, taper, fade, tint, texture coordinate and glow byte follow the age
  rather than the index; the scroll phases go back a share of their last step.
  The tail reaches its fixed age through the sample the last push dropped off
  the ring, kept beside it (the ring, and `Tube::nearest` the trail-hit test
  reads, are unchanged); that is one segment more between ticks, inside the
  trail buffer's budget. At alpha `1.0` the ages are the indices and the
  ribbon is the recorded one, byte for byte. A tick path that pushes no
  sample (the flyby, the cosmetic ticks) draws the ring as recorded with only
  the head moved. Unit tests: the ribbon and the tube are continuous across a
  tick (`exhaust::ribbon::tests`).
- **The lock-on reticle follows its target as drawn** (2026-10-27,
  `Race::drawn_sight`). The reticle's law (`oag_race::sight::Sight::follow`)
  still runs once a tick off the tick's camera and target, and the lock stays
  the simulation's (`RaceSim::locks`). Each tick keeps which craft the reticle
  followed and where the tick projected it; a draw between ticks projects that
  craft again with the blended camera and the blended body
  (`RaceView::body_between`) and moves the whole reticle by the difference
  (`Sight::shifted`, a draw-only copy). A locked reticle, whose centre is the
  target's projection, so sits on the craft as drawn; the law's own chase while
  it seeks still steps per tick, and the law's one-tick lead (`2 * new - old`)
  leaves a jump across the tick of the projection's second difference, 0.002
  grid units against a 1.8-unit step a tick in
  `tests::weapons::a_locked_reticle_follows_its_target_between_ticks`. At alpha
  `1.0`, or with no target on screen, the reticle is the tick's untouched.
- **The per-tick scalars on the hull blend too** (2026-10-27): the airbrake
  flaps' levels (`Race::airbrake_flaps_of` through `flaps_between`), the shield
  shell's and cockpit sphere's swell (`Race::shield_scale_of`; the shell's
  flicker is a per-frame random draw in the original and stays stepped) and
  the HD sprite flare's nozzle axis (`Race::hd_sprite_quad` reads
  `RaceView::body_between`). The previous tick's flap levels and swell ride in the
  craft's captured pose. The cannon muzzle flash stays stepped: a flash, drawn
  for a tick where it fires.
- **Particles move between ticks on the GPU** (2026-10-27). Every `.pob`
  particle (`oag_fx::psys`: the stage's effects, the collision sparks, the
  scenery effects, Omega's heat haze) keeps where its pool's last advance found
  it, and each vertex of its quad carries that tick's move in two slots a
  particle has no other use for. The vertex shader draws at
  `position + move * (draw_alpha - 1)`, the alpha in the particle uniform
  block, so the CPU writes the same vertices a frame as before and moves
  nothing per frame (`crates/fx/src/psys/between_ticks.rs`). A particle born
  this tick draws at its spawn point at every alpha and one that died this tick
  is gone: spawns and deaths stay discrete. Every tick path first zeroes every
  pool's move (`RaceView::hold_particles_still`), so a pool the path does not
  advance (the flyby, the cosmetic ticks) draws still rather than replaying a
  stale move. A move past 64 units draws where it lands. A `from_spawn` streak's
  tail stays on its spawn point. Size, colour, sprite frame and roll still step
  per tick.
- **Weather splashes are drawn at their age between ticks** (enhanced weather, ours,
  `crates/raceplay/src/scenery_fx/splash.rs`). A splash's ring, droplets and flake are a function of its
  age (age and gravity are the whole of their motion), so a draw `behind = (1 - alpha) * dt` short of the
  newest tick draws each at `age - behind`, to no younger than its landing: a splash that landed this tick
  draws at its spawn point at every alpha, as a particle born this tick does. At alpha `1.0` the age is the
  tick's and the frame is unchanged. The sign is the particles' one (every other item here is drawn up to a
  tick behind the newest); `age + alpha / 60` would put the splashes a tick ahead of the craft they fall
  beside and move a capture, which is drawn at alpha `1.0`. Unit test:
  `scenery_fx::splash::tests::a_draw_behind_the_tick_shows_the_splash_a_tick_younger_and_never_before_it_landed`;
  disc-backed (Fort Gale, enhanced against original at the same alpha, so nothing else that moves with the alpha
  can pass it; passing `0.0` for `behind` turns it red): `weather_splash_ground_truth::splashes_are_drawn_at_their_age_between_ticks`.
- **The Quake's road bump and the shield shell's colour blend** (2026-12-02, `crates/raceplay/src/between_ticks/road.rs`).
  The wave moves 4.5 units a tick under a bump up to 12 high, so its front edge stepped on a fast panel. The
  captured pose keeps the previous tick's simulation wave (`world.quake`), the previous `quake_surface` and each
  shell's fade colour (`ShipShield::fade`, before flicker and palette flags). Two readers, one per road path:
  Pulse and Pure's CPU ripple (`RaceView::ripple_wave`, read by `Scene::write_road`) blends the wave's *inputs*,
  `progress` the shorter way round the lap and `age`, and reads the profile off them (`Wave::at`), so a fixed
  vertex rises and falls as the crest passes it; HD, 2048 and Omega's surface uniform (`Race::quake_wave`) blends
  `point_a`, `point_b` (`w` included) and `up`, and rebuilds `offset` from the blended points. QUAKE LIFTS SHIPS
  dresses Pulse and Pure with HD's lift program in place of the ripple (`load/ripple.rs`, `dress_quake_fx` clears
  `Ripples` once it marks the road), so a race with it on takes the second path. The shell's colour
  (`RaceView::shell_colour_of`) blends the fade by the craft's own `ship_alpha` and puts this tick's flicker
  and the palette's flags back on through `ShipShield::shell_colour_from`. All three draw the tick as it is at
  alpha `1.0` and on a snap: a wave with no wave a tick ago (its first tick), a wave that is not the same one
  (another shooter or way round, not older: a re-press that replaced it), no wave now (its last tick draws
  nothing, as before), a surface whose edge jumped past `SNAP_DISTANCE`, and a shell that was not up a tick ago
  or is not now. Unit tests (`tests::between_ticks::road`): a flank vertex's lift, the uniform's fields and the
  shell's channels lie strictly between the two ticks at alpha 0.25, 0.5, 0.75, are the tick's to the bit at 1,
  and snap on each case; reverting the wave gate turns the ripple and uniform tests red, reverting the shell
  branch turns the shell test red. Pixels (Pulse and HD, `--race --force-quake 100:1 --ticks 118`, 480x272): a
  build with the blends dropped draws the same frame at alpha 1 and a different one at 0.5 (7,648 pixels on
  Pulse, 33,727 on HD for the road; 6,170 and 5,609 for the shell at tick 4). That difference is not a test: the
  quake's sprites and washes move with the alpha too (35,694 pixels differ outside a no-quake control with the
  blend, 35,254 without it), so a pixel floor cannot tell the road call sites apart, and they stay covered by the
  accessor tests alone. **Checked against 2048 and Omega: ported**, one code path (`Race::quake_wave` is their
  road's reader, `crates/2048/src/lib.rs:271`, `crates/omega/src/lib.rs:268`), tested title-agnostically; no
  disc run of either title.
  **LOW LATENCY MOTION with QUAKE LIFTS SHIPS (no float or sink seen):** the craft and camera are drawn a tick
  ahead of the interpolated road and carry the tick's wave lift swept with them, so a lifted craft is up to one
  tick of the wave's own motion ahead of its bump. Bound, from the profile: slope `12 * pi / (2 * half_width)`
  per unit, 0.75 at launch (`half_width` 25) and 0.29 at the end (65), times the 4.5 units the wave moves a
  tick plus the craft's own 2 or so: up to about 5 units at the steepest flank early in a wave, about 2 later.
  A frame of the Quake reaching the local craft on Pulse (`--force-quake 302:1 --ticks 310`, alpha 0, 0.5, 1, with
  and without the option) shows the hull riding the road with no gap either way, but the wave's own wash covers
  the road around the hull, so it does not settle the bound above. The road under this option takes the
  uniform path, whose wave position is the course sample nearest the wave (`advance_quake_visual`), a coarser
  step than the craft's own lift, which reads the wave's progress; that gap is older than this change.
- **Stays stepped**, because it is discrete in the originals too: HUD numbers,
  message lines, sprite frames, particle spawns, flashes and washes, the
  shield's flicker (the colour fade under it blends), the cannon muzzle flash. Also stepped, by choice: the
  weather's rain and snow fields (field coordinates placed with the drawn
  camera, so they draw with no move), and the cloud sprites, which never move (only their roll phase
  steps, by at most 0.002 rad a tick, invisible).

## Drawn past the tick (LOW LATENCY MOTION)

Interpolation shows the world up to one tick (16.7 ms) behind the newest. `graphics.low_latency_motion`
(GRAPHICS ADVANCED, off by default, ours, applies live, every title) wins that back for the two things a
player steers by: **the local craft's model matrix and the chase camera's view** are drawn at
`t = 1 + alpha` along previous -> current (`between_ticks::sweep_transform` and `sweep_view`, the same
decompositions as the blend with `t` allowed past `1`: positions and scales continue along their line and
the slerp keeps its angular speed). The cockpit view follows the craft's pose, so it extrapolates with it. The
pose at alpha `0` is then the newest tick and the pose at alpha `1` the one after it, so the frame is a tick
nearer the newest than interpolation, at the price of guessing the next tick from the last.

- **A tick that struck the craft is drawn as it is.** `RaceView::note_seat_tick` sets a contact flag at
  the end of every tick path (cleared first by `capture_poses`) when the local craft met a wall
  (`Evaluated::wall.impact`, or any non-floor wall contact such as a scrape), another craft
  (`RaceView::pair_contacts`), a landed weapon hit, or went out of the world. While it is set the craft
  and camera are drawn at `t = 1`, the newest tick untouched, not interpolated: the frame before was
  already drawn near that tick, so falling back to `t = alpha` would jump a whole tick backwards. The
  next clean tick extrapolates again; the flag is draw state, outside `RaceSim::state_hash`.
- **The snap keys apply as before** (a cut, a view cycle, a respawn, `SNAP_DISTANCE`): a snapped pose
  is drawn at the tick, never swept. Pure's sheared chase view extrapolates through the same
  `shape * rotation` split `blend_view` uses ("A view that is not a rotation").
- **Only the local craft and its camera.** Remote craft, projectiles, the ghost, the trail rings, particle shifts
  and the reticle stay interpolated (a tick behind): the trail head is the nozzle as drawn, so it follows the
  extrapolated hull and the ring behind it is up to one tick older than the head. The head's stretch
  between its newest sample and the nozzle grows by up to a tick of travel; in the captures read for this change
  (Pulse PSP and Pure, autopilot, alpha 0.5) the plume is longer, not detached. The camera's speed terms (field
  of view widen, boost kick) stay interpolated: a linear extrapolation of a clamped quantity is not worth a
  tick of lag in a few degrees. The `original` shadow tier's hull lerp takes the same `t` for the local craft
  (`HullGather::blend_into`; its colour strength stops at the tick), and the blob shadow's ray reads
  `RaceView::body_between`, which sweeps the same way.
- **One view only.** A split-screen race (`viewport_count() > 1`) and a multi-window race
  (`Race::windowed`) are drawn between the ticks as before: each seat's pose there is blended by
  `viewpoint`'s own per-seat path, and extrapolating one seat beside another's interpolated craft
  was not worth a second mechanism. The setting stays offered; it applies when the race is one view.
- **Captures, pauses and parked races are the tick.** The extrapolation is gated on a draw alpha below
  `1.0`: a capture, `--screenshot`, a trace, a paused race (the window passes `1.0`) and a race parked
  behind the menus draw `t = 1` exactly, with the setting on or off. A headless capture hands the setting over only
  for `--draw-alpha` below `1.0`, so no capture without it moves.
- **It enters no state.** The flag lives on `RaceView`; `the_setting_leaves_the_simulation_alone`
  (`crates/raceplay/src/tests/between_ticks/extrapolation.rs`) holds the state hash equal across thirty ticks drawn
  at alpha `0.5` with the setting on and off, and nothing here is in a replay, a net message or a bench or record key.
- **The cost** is the same blend with `t > 1`: one model matrix and one view per frame. Frame-phases on the
  Steam Deck (the recipe in the thread this came from) is owed by the maintainer; it is a handful of blends.

Evidence (Pulse PSP first circuit, EU disc, autopilot, 960x540, `--ticks 700 --draw-alpha A`, the same settings
file but for `[graphics] low_latency_motion`): at `A = 1.0` the capture hashes identically on and off on Pulse PSP,
Pure, Pulse PS2 and HD (internal view too on Pulse PSP). The mean absolute pixel difference from the real tick 701
(`--ticks 701`) of the frame drawn at `A = 0.5` after tick 700 is 12.4 off and 6.6 on for Pulse PSP, 19.6 off and
10.2 on for Pure: the extrapolated frame is the nearer to the next tick, where the interpolated one is half a tick
behind the one before. 2048 and Omega are Vita and PS4 packages with encrypted contents, so no capture was taken there; they
share the code path (nothing in the draw is per title).
Unit tests (same file): a sweep past one carries the motion on, rigid and sheared; the local craft and its camera
sit `1.25` of the way along at alpha `0.25` while a remote craft is at `0.25`; a wall-impact tick and a craft-contact
tick are drawn at the tick at every alpha (reverting `note_seat_tick` turns both red) and the next clean tick extrapolates
again; a split race draws between the ticks (dropping the one-view gate turns it red).

## A view that is not a rotation

Wipeout Pure's chase view is sheared
([Pure camera](../ghidra/functions/psp-pure-usa/camera.md),
`oag_render::camera::chase::sheared_look_at`): the side row is not
renormalised and up is not square to forward. Until 2026-11-29 `blend_view`
inverted it and decomposed it into scale, rotation and translation, as it does
a rotation. That drops the shear, so every frame drawn between ticks (in a
running race, all of them) showed about half the pitch of the tick and a roll
that neither tick had, changing with heading and jumping where the quaternion
extraction switched formula. A paused frame draws the tick exactly, so pausing
moved the camera. The maintainer reported it as the camera tilting in steps.

A view whose linear part is not orthonormal (to `1e-4`) is now split into
`shape * rotation` about the eye (the rotation takes the view's back axis and
as much of up as is square to it), and the eye lerps, the rotation slerps and
the shape lerps. A rigid view takes the old path unchanged. Every view is
rigid except Pure's two external chase views (Close and Far).

Measured on the first circuit of each PSP title (EU discs), autopilot, 2400
ticks of four draws each (`alpha` 0, 0.25, 0.5, 0.75). Roll is the screen angle
of world up, pitch its lean toward the eye; "off" is the distance from the
straight line between the two ticks' own values, degrees:

| Run | roll off, mean / max | pitch off, mean / max | roll steps over 3x the median of 16 neighbouring steps (floor 0.05) |
| --- | --- | --- | --- |
| Pure, before | 1.604 / 2.932 | 2.473 / 3.834 | 36 (pitch 4) |
| Pure, after | 0.0001 / 0.0042 | 0.0001 / 0.0063 | 0 (pitch 0) |
| Pulse, before and after | 0.0014 / 0.288 | 0.0004 / 0.049 | 0 |

Pulse's dump is byte-identical before and after. Before, Pure's roll offset
changed by up to 1.44 degrees from one drawn frame to the next. The 0.05
degree floor on the last column drops steps nobody can see: without it the
counts are 36 roll and 42 pitch before (largest 1.43 degrees), 4 and 20 after
(largest 0.008), and 0 and 12 on the untouched Pulse (largest 0.005).

The table is a one-off dump: `race::load` with the default circuit and
`VENOM`, `set_autopilot(true)`, `COUNTDOWN_TICKS + 60` ticks, then per tick
and alpha `view_state().view(&core)` applied to world +Y, with roll
`atan2(x, y)` and pitch `atan2(z, hypot(x, y))`. The same loop with a bound of
0.05 degrees, over 900 ticks, is the test that holds it (it prints its worst,
0.0024 degrees; without the fix it fails on the first tick, 2.83 degrees off):

```sh
cargo nextest run -p oag-raceplay --run-ignored all --no-capture \
  -E 'test(pures_camera_tilt)'
```

The unit test is `a_sheared_view_blends_without_gaining_a_tilt_of_its_own`.

Photo mode's entry used the same decomposition and turned Pure's picture by
+2.49 degrees of roll and -2.83 of pitch (66.7 px at 1440x816); it now carries the
shape ([photo mode](../ui/photo-mode.md#a-sheared-view)).

## Discontinuities draw where they land

A blend is skipped, and the current tick drawn as it is, across:

- for the camera: a cut (`RaceView::camera_cuts`: the player's respawn, the destroy
  and spectator cameras, the flyby's shots), a view cycle, or a pose imposed or
  lifted (the flyby starting and ending);
- for a craft: its own respawn, or a change of whether it is racing;
- for a projectile: a slot that held nothing, or a different shot (another
  kind or owner, or a lifetime that went up), a tick ago;
- for the ghost and the clock: a tick path that did not step the world (the
  flyby and the cosmetic ticks after a non-line finish hold `World::tick`);
- for anything: a move of more than `SNAP_DISTANCE` (64 world units) in one
  tick, as a backstop for a teleport nothing counts;
- a paused race (the window passes `1.0` while paused), a race parked behind
  the menus (drawn at `1.0`), and a race just resumed from there
  (`Race::settle_poses` forgets its last tick).

## Captures stay byte-identical

A capture, a trace, `--screenshot` and the headless paths advance one tick per
drawn frame, and draw at alpha `1.0`; `race_capture` sets it explicitly. At
`1.0`, and on a snap, every blended reader returns the tick value untouched,
never a decomposed-and-rebuilt copy, so these paths draw exactly what they
drew before. Five captures (Pulse PSP standing and holding thrust at tick 420,
the same with motion blur `high`, the cockpit view, HD with motion blur
`medium`) hashed identically before and after the change.

`--draw-alpha A` with `--race --screenshot` draws the captured frame at alpha
`A` instead: captures at one `--ticks` and rising alphas are the frames a
fast window draws inside that tick.

## Evidence

`between_ticks_ground_truth` drives one second of frames on Pulse's first
circuit, the window's way (a `TickClock` fed a fixed frame period,
`between_ticks::frame_alpha`, the scene's accessors), with thrust held from
two seconds past the countdown:

| Frame rate | Frames | Craft and eye still, every frame at the tick | Still, between ticks | Per-frame step between ticks |
| --- | --- | --- | --- | --- |
| 240 Hz | 240 | 180 | 0 | 0.444 to 0.506 units |
| 144 Hz | 144 | 84 | 0 | 0.740 to 0.843 units |

At the tick every moving frame jumped a whole tick's travel, 1.78 to 2.02
units. Every step between ticks went forward along the craft's travel, and at
alpha `1.0` the accessor returned the tick's body position bit for bit.

## Chosen, not measured

- **Interpolation, one tick late.** Drawing between the last two ticks shows
  the state up to one tick (16.7 ms) behind the newest. Extrapolating past the
  newest tick avoids the latency but overshoots a wall hit by up to a tick:
  the local craft and camera do it behind an off-by-default setting, and not
  across a tick that struck the craft ("Drawn past the tick"). A craft that
  is about to hit a wall is still drawn up to a tick into it on the frames
  before the tick that lands the hit: nothing can know the hit is coming.
- **Slerp, not nlerp.** A handful of matrices a frame; slerp keeps the angular
  speed even across the tick.
- **The shadow hulls lerp between two ticks' projections** rather than projecting from the
  blended pose: median 0.0006 world units apart, p99 0.053, worst 0.237 over three 60-tick
  Zone windows (`hull_gather_ground_truth`), against a craft some 13 units long.
- **`SNAP_DISTANCE` = 64 units**: about ten times a craft's top speed per tick
  and well under any respawn or camera cut.

## Motion blur

[Motion blur](motion-blur.md) measures each drawn frame against the previous
drawn frame now, so its shutter is a fraction of the real frame delta; frames
drawn at a tick exactly (captures, a paused race) still measure one tick, as
they did. See that page's "Blur length" section.

## The mist overlay

`oag_fx::mist::Layers` keeps the previous tick's quads (UV rectangle, alpha, roll)
and `Layers::quads`/`alphas` blend to the current ones by the draw alpha; the
step itself stays per tick. The `% 1.0` that wraps a layer's offset is undone by
moving the old offset a whole texture over, so the blend never sweeps the
texture. A layer snaps (draws the current tick) when it re-rolled its offsets, or
when a tick's scroll moved more than 0.25 (a camera cut); `Layers::hold` clears
the blend on a tick that does not step. On Fort Gale (reversed) over 1,500
ticks each layer re-rolled about every 28 ticks (53 and 50 times), at a layer
alpha of at most 0.026 of the authored 0.3, and the largest scroll step was
0.059. Alpha-1 captures on Fort Gale and on a circuit without mist hash
identically before and after.
