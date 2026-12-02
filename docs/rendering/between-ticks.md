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
  | `Race::clock_seconds` | texture scroll, `Anim Transform` nodes, the flame surface's scroll, the countdown art and the Detonator medal; with `Race::flyby_seconds` and the gantry's `drawn_clock` (below) |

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
- **Stays stepped**, because it is discrete in the originals too: HUD numbers,
  message lines, sprite frames, particle spawns, flashes and washes, the
  shield's flicker (the colour fade under it blends), the cannon muzzle flash. Also stepped, by choice: the
  weather's rain and snow fields (field coordinates placed with the drawn
  camera, so they draw with no move), and the cloud sprites, which never move (only their roll phase
  steps, by at most 0.002 rad a tick, invisible).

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

## The front end

The menus step at 60 Hz as the race does: `MenuStage::tick` runs inside the session's
fixed-step loop with the tick's `dt`. A display faster than 60 Hz used to redraw the last
step's state until the next one. Two things a player watches move are now drawn between the
last two steps, by the frame clock's `TickClock::interpolation_alpha`
(`MenuStage::draw_alpha`, set by the session before it draws the menus and `1.0` for every
capture):

- **The craft on a picker** (every title's Ship Select, Track Select's circuit model).
  `PickerStage::tick_step` keeps the previous step's `ShipPlayer` (the player's turn, pan and
  zoom, and the depth fit's framing) and the circuit turntable; the draw blends them
  (`ShipPlayer::between`, `Turntable::between`). The turn is carried across the law's wrap
  (HD's `3.1459`) rather than swept back through it. A Pulse/Pure orbit (`orbit_for`) and the
  model's animation clock are drawn at the step's seconds less the part of a step the frame
  is short of the next one. A step to another selection keeps no previous pose and draws
  as it stands (a snap).
- **The campaign flyer cards' swing** (`CardSwing::between`, `CampaignStage`): each card's
  yaw and pivot between the last two steps; leaving `Campaign Selection` forgets the swing.

**Fury Ship Select and the flyer cards draw into the backdrop's scene**
(`FuryBackdrop::prepare`), which steps its cloud, feedback and the bloom chain's adaptation
once per backdrop clock frame. Redrawing the whole scene per display frame would step all
three 2.4 times too fast at 144 Hz. So a frame the backdrop already drew is not stepped
again: `FuryBackdrop::redraw_models` copies the backdrop-only field it kept
(`Targets::base`), draws the models over it with the new pose, presents it to the chain and
runs the chain with `Chain::run_again`, which steps the adaptation from the state the frame's
first run started from, not the one it left. The craft therefore keeps the chain's exposure
and bloom, and its luma still feeds the adaptation, once per backdrop frame. Only the live
menus ask for it (draw alpha below `1.0`); `settle_fury_backdrop` and captures never do, so
every menu capture (`--menu-page`, `preview_pass`, `FitMotion::stepped`) hashes as before.
Outside the craft's box a redrawn frame differs from the first by at most 2 of 255 (the bloom
reading the moved craft).

`--drive` reads this with `frames F` (a fraction of a tick per frame) and `screenshot`:
`frames 0.25` then eight shots of HD's Ship Select after `rstick 1 0 20` moved the craft's
box changes by 22.4k to 23.1k pixels (over 30 levels of 765) between frames inside one
step, where the stepped draw repeats the frame; the campaign selection's swing by 23.5k to
23.9k. Omega's Ship Select (**ported**, with its own unit test `the_drawn_turn_follows_omegas_law_with_no_fit`; HD's front end, no Fury backdrop: the craft is drawn straight
over the page each frame, with Omega's own `ship_control` law and no fit) moves 9.9k pixels
per in-step frame in the same box.

A mouse drag on the craft (`mouse X Y; drag 150 0`) turns it and the blend follows it.

The other front-end clocks that move continuously are drawn the same way, each by the part of
a step the frame is short of the next one (`MenuStage::step_dt`, the last step's seconds):

- **The page-change tween** (`Tween::eased_back`). The step on which the tween finishes is kept
  as `MenuStage::change_tail` and drawn blended into the arrived page, then dropped on the next
  step; `change` itself (what a drive's `busy` reads) ends exactly where it did.
- **The footer ticker** (`MenuStage::drawn_ticker_elapsed`, and the campaign stage's own
  clock): the text's scroll is one pixel of the PSP's grid a step.
- **The Pure chain's picture** (`Player::draws(back)`): its half-second fade-in, and the
  sprite state's own clock. Levels move by at most 10 of 255 a frame inside a step, so the
  drive test counts any difference over 2 rather than 30.

**Stepped by choice, because the original's value is discrete:** the Tournament table's
legs/standings toggle (`TournamentResults::tick`, a flip every 3 seconds with nothing between),
the Pure chain's description (typed a character at a time) and its list window (whole rows:
`ListWindow::first` is an index even while a drag coasts), a menu row's pulse and the marquee
(not traced; their steps are a fraction of a pixel or a level).

Tests: `drive_ground_truth::between_steps` (the page change, the footer ticker on Pulse's Ship
Select, the Pure chain's picture), each red when its blend is dropped.

**Cost of the Fury redraw** (release build, HD Ship Select, a quarter-tick per frame, 80 frames,
machine load average about 58 so only the order counts): the CPU time of
`prepare_fury_scene` is a median of 0.32 ms on a frame redrawn over the kept backdrop field
(mean 0.39 to 0.58 ms with the frames that step the backdrop), against 0.003 ms when the
frame was left as it was (`again` off), so the redraw adds about 0.3 ms of CPU per extra
display frame, the copy, the craft's encode and the chain's passes. The GPU time was not
measured (the machine was loaded).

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

## The race-start clocks

Measured 2026-12-02 (`race-start-clocks`), Pulse PSP EU (Talon's Junction, and Zone for the
overlay) and HD/Fury EU (Talon's Junction), `--race --screenshot` at 960x540, debug build. Three
readers sat on the whole-tick clock while everything around them was blended:

| Item | Read | Now |
| --- | --- | --- |
| The start gantry's timeline (Pulse PSP, HD; a card too) | `gantry::race_clock` | `gantry::drawn_clock`: the clock's value a share of the last tick back while it runs straight on |
| The countdown art on a circuit with no gantry (Pulse's Zone) and Detonator's medal | `RaceStage::draw_hud`, `race_capture::overlays` | `Race::clock_seconds` |
| The flyby's share of the world clock (texture scroll, animated scenery) | `Race::flyby_seconds` | a share of the last flyby tick back (`Poses::intro_ticks` keeps the tick before) |

**How it was measured.** A fixed box per item; "changed" counts pixels whose RGB differs, "mean" is
the mean of the summed absolute channel difference (255 x 3 at most). Every step is one tick of the
item's own clock with the camera held (alpha 1): the gantry through `--gantry-seconds` (`s` against
`s + 1/60`; the clock is `(tick - 92) / 60` on Pulse and `(tick - 93) / 60` on HD, and the capture
aid at that value is byte-identical to the default), the flyby through `--world-clock-offset`, the
countdown art as the HUD pass alone (a frame with the HUD minus the same frame under `--no-hud`).
The alpha sweep is `--draw-alpha` 0, 0.25, 0.5, 0.75 against 1 at one `--ticks`.

Before the change (zero change between alphas means stepped):

| Item, box | One tick of its clock | Alpha 0 to 0.75 against 1 |
| --- | --- | --- |
| Pulse PSP gantry panel (520x100 px), at the digit changes (clock 0.4-0.7, 1.2-1.4, 1.9-2.2, 3.0-3.4 s) | 16 000 to 40 000 px changed, mean 1.5 to 47.7 (the `GO` burst at 3.0 s: 26 413 px, mean 47.7, max 125) | at ticks 122, 170, 212, 266, 272: 1 to 610 px changed, max 3: noise, zero |
| Pulse PSP gantry, between digit changes | 1 300 to 5 000 px, mean 0.07 to 0.4 | the same noise |
| HD gantry panel (470x120 px), at the digit changes (clock 0.6, 1.3, 2.2, 3.3 s) | 7 600 to 19 100 px changed, mean 4.4 to 5.5, max 173 | the chase camera moves in HD's countdown, so the frame moves with the alpha (mean 1.2 to 4.1); against the same frame with the gantry clock blended: 5 314 to 9 770 px, mean 1.9 to 6.3 |
| Pulse Zone countdown art (160x80 px, `GO` at ticks 220-260) | 2 088 px, mean 14.6, max 520 (tick 222); 5 033 px, mean 9.8 (tick 232) | 47 to 223 px, max 7 (a few ticks reach 196): zero |
| Flyby term, Pulse intro tick 300 / 700 (whole frame) | 18 736 px (3.6 %), mean 0.23 / 302 632 px (58 %), mean 9.5 | not separable: the flyby camera is blended; against the same frame with the term blended 15 215 to 19 853 px (tick 300) |
| Flyby term, HD intro tick 300 / 700 | 37 792 px (7.3 %), mean 2.1 / 18 532 px (3.6 %), mean 1.2 | the same; HD's flyby camera is the same at every alpha in a capture |

So all three stepped, visibly where the art moves (a digit change, the `GO` burst, a scrolling
surface) and not between them.

After: the whole 960x540 frame at alpha 0 and 0.5 is byte-identical to the previous build drawn
with the capture aid set to the blended value (`--gantry-seconds` on Pulse tick 200, the saved
ideal on HD tick 129, `--world-clock-offset` on Pulse and HD intro tick 300); a frame at alpha 1
is byte-identical to the previous build (Pulse tick 200, HD tick 171, Zone ticks 140 and 240, Pulse
intro tick 300). One exception: Pulse intro tick 700 at alpha 0 differs in 420 px (max 102), where
the cause was not isolated (probably a second reader of `flyby_seconds`, a scenery effect or ribbon, which moves
with the term now where the capture aid moves only the meshes). The countdown art at alpha 0.5 sits half way between its alpha 0 and
alpha 1 frames (mean 8.5 against 16.7 at tick 222; 5.9 against 11.5 at tick 232).

**Not blended.** The gantry's clock snaps on a loop's reset of a release window and on a window
entered on the line crossing (`drawn_clock` blends only a step of one tick forward), and holds
where the clock holds. The countdown art stays on `world.tick / 60`'s axis, which is 92 ticks
ahead of the original's widget clock (`docs/ghidra/functions/psp-pulse-usa/gantry-clock.md`); only
its stepping changed. Detonator's medal reads the same clock; no capture of it was taken.
2048 and Omega place no gantry (`docs/rendering/start-gantry.md`); the flyby term is the same code
for every title with a flyby and was measured on Pulse PSP and HD only.

Tests: `between_ticks::the_gantry_clock_runs_between_ticks_while_it_runs_straight_on`, `..._snaps_where_it_is_not_a_step_of_one_tick`
(oag-raceplay unit), and the disc-backed `intro_camera_ground_truth::the_flyby_term_of_the_scenery_clock_runs_between_ticks`.
Removing the blend turns the first and the third red; removing the one-tick guard turns the second red.

## Chosen, not measured

- **Interpolation, one tick late.** Drawing between the last two ticks shows
  the state up to one tick (16.7 ms) behind the newest. Extrapolating past the
  newest tick avoids the latency but overshoots a wall hit by up to a tick.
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
