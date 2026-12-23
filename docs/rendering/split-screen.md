# Split screen

`oag-game --race --players N` (1 to 8, default 1) draws one race as `N` views of
one window: one `RaceSim`, one 60 Hz tick, `N` cameras. **An enhancement of this
project's, not a recovery**: the PS2 front end authors split-screen race rows
(`FE_RACE_CAM_SS`, `FE_RACE_CAM_SSH`) and HD, 2048 and Omega ship `splitscreen_hud`
layouts (see "HUD" below), but no capture of the original's split screen has been
read, so every choice below is **chosen, not measured** and carries no confidence
score, except where a section says it is the disc's own data.

Code: `crates/render/src/viewport.rs` (layout), `crates/raceplay/src/viewpoint.rs`
(cameras), `crates/raceplay/src/scene/viewports.rs` (drawing),
`crates/game/src/split_screen.rs` (the flag and the lobby), `crates/game/src/app/session/picker/seat.rs` (Ship Select per seat), `crates/input/src/lobby.rs`
and `crates/input/src/pad.rs` (who plays which slot), `crates/ui-screens/src/join.rs`
and `crates/game/src/app/session/join.rs` (the join screen),
`crates/game/src/hud_views.rs` and `crates/raceplay/src/slot_hud.rs` (the per-view
HUD). Tests: the modules' unit tests, `crates/game/tests/pad_join_end_to_end.rs` and
the disc-backed `crates/game/tests/split_screen_ground_truth.rs` and
`split_hud_ground_truth.rs`.

## Layout (chosen, not measured)

`oag_render::viewport::layout(count, area)` cuts `area` into two rows, the top
holding `count / 2` views and the bottom the rest, each row divided evenly, with
a 2 pixel gap. One view is `area` itself, untouched.

| Views | Top row | Bottom row |
| ---: | ---: | ---: |
| 1 | 1 (the whole area) | - |
| 2 | 1 | 1 |
| 3 | 1 | 2 |
| 4 | 2 | 2 |
| 5 | 2 | 3 |
| 6 | 3 | 3 |
| 7 | 3 | 4 |
| 8 | 4 | 4 |

Two players split top and bottom at full width: a wide strip keeps the authored
vertical field and sees more to the sides, which suits a forward-looking racing
camera better than two tall slivers. View `i` follows grid slot `i`, left to right
then top to bottom. Every count tiles the area exactly (a unit test over 1 to 8
and three odd sizes), and 1, 2, 4 and 8 are screenshot-verified on Pulse.

**Two views can be cut left and right instead** (`oag_render::viewport::Cut::Vertical`,
2026-10-13, `hd-authored-split-setup`): two full-height columns with the same 2 pixel gap.
**The choice between the cuts is the disc's** (HD's `SplitScreen` list, below); the
geometry is **chosen, not measured**. A cut means something for two views only: any other
count is cut in rows whatever was asked (`Cut::for_views`). `Race::cut` and
`Race::view_rects` are the one answer both the scene (`Scene::render_viewports`) and the HUD
(`hud_views::view_draws`, `placements`, `panel_viewport`) read, so a vertical scene cannot
get a horizontal HUD; the cut is view state, outside `RaceSim`, and the state hash does not
hold it. `--split-cut horizontal|vertical` sets it for `--players 2` on the command line;
on HD the race box's row sets it. A column is about 0.9 as wide as it is tall at 16:9, so
`fit_vertical_fov` widens the vertical field exactly as it does for any narrow view, and the
camera needs nothing else.

**Field of view needs no new code.** The aspect comes from the view's rectangle and
`oag_render::camera::fit_vertical_fov` already keeps the authored vertical field at
or above the PSP's 16:9-ish shape and widens it below, so a wide strip sees more to
the sides and a quadrant keeps the full-screen shape.

## Cameras

View 0 is the player's own camera and takes the code path it always took: one view
is byte-identical to before (four Pulse frames compared with `cmp`). Views `i > 0`
each have a `Chase` spring in `RaceView::viewpoints`, advanced on the tick right
after the player's, from slot `i`'s craft. Camera state is view-side: no tick reads
it back, and a unit test pins `RaceSim::state_hash` equal with and without a split
while every camera is read.

The draw selects a view with `RaceView::set_viewpoint(slot)` (a `Cell`, because
`Scene::render` takes `&Race`) and every camera accessor - view, field of view,
visibility sections, LOD eye, the chunk set - follows it. `RaceView::reset_viewpoint`
puts the player's back. Chosen, not measured:

- Every extra view flies the **player's own `<ExternalCameraFar>` rig**, whatever
  team its craft is: the load keeps one team's camera blocks.
- An extra view has no intro flyby, no finish or destroy camera and no cockpit view.
- **Every local person's seat has its own effects** (2026-10-19, lane `local-seat-contact-fx`;
  before, the player's alone were stepped and a second person's wall hit threw no sparks and
  shook nothing). `crates/raceplay/src/contact_fx.rs`'s `ContactFx` is the seat's wall-contact
  effects (the shake and its phase draw, the spark pool, the cooldown and the hull anchor): the
  player's is `RaceView::contact`, an extra view's sits beside its chase camera in
  `Viewpoints::contact` and is stepped by the same `ContactFx::advance` from that seat's craft
  and wall contact. The seat's camera takes its shake when drawn (`RaceView::extra_view`,
  `view_shake_rotation`, so the blur takes it out of its velocities); every spark pool is drawn
  in every view, as particles in the world. Routed to the seat by `RaceView::seat_contact_mut`:
  the weapon-hit shake, the explosion shakes and the shake cancel on the seat's own craft.
  The field of view's speed widen **and the boost kick** follow the viewed craft (`Cam::boost_kick`,
  the player's rule from that craft's `pad_timer`), the borrowed boost zoom pulse is the seat's
  own (`Viewpoints::zoom`, drawn in that view alone; before, the player's pulse drew in every
  view), and a person's craft swings its own airbrake flaps (`RaceView::flaps` is per slot, so a
  rival stays stowed and every person, not the first slot only, deflects).
  Chosen, not measured, like the rest: a person with no view (more people than views) throws
  nothing; the destroy camera stays the player's alone, and so does the full-screen wash
  (`Race::screen_wash` is `None` in another seat's view; before, the player's explosion or
  respawn washed every view of a split); the announcer's
  shield-up cue stays the player's (an audio change, not a view one).
  Checked by `tests/local_seat_fx.rs` (2 and 4 views, each seat against every other; each test
  fails with its fix put back), by `just bench-render pulse --views 1,2h,2v --size 1280x800` before and after (frame p50 one view 1166 and 1145 us, 2h 1713 and 1715, 2v 1664 and 1678, load 7-14 on an RX 7800 XT: unmoved), and by stills 2h and 4-way with
  `--force-wall-slide TICK:SLOT` (a verification aid that throws one craft sideways to its right at 600 units a second, so
  it meets a wall where there is one): the hit seat's view shows its sparks and the shake, the same frame without the change
  shows neither, and with no hit the frames are `cmp`-identical to before for one, two and
  four views.
- **The flyby plays full screen and the split starts when it ends**
  (`Race::views_drawn` is one while `RaceView::in_intro`), with the track panel over the
  whole screen as in a one-player race. The extra cameras keep stepping through the
  flyby, so each is settled on its craft when the split appears. A flyby that never
  begins (a headless capture without `--intro-ticks`) leaves the split alone.
  Reported from play 2026-10-13; checked by
  `split_screen_ground_truth::the_flyby_plays_full_screen_and_the_split_starts_after_it`.
- Extra views are blended between ticks by the draw alpha like the player's, with
  their own previous pose, and re-snap on a respawn.

## Drawing

`Scene::render_viewports` calls the ordinary `Scene::render` once per view. Six
things make that more than a loop:

1. **One encoder per view, and each view's writes ahead of its commands.**
   `Scene::render` writes every drawable's uniforms with `queue.write_buffer`, which lands
   before the *submission's* commands. Two views in one encoder would both draw with the last
   view's matrices. `interleaved` submits per view; a batched recording keeps a later view's
   writes in a log and copies them just ahead of its commands ("One submission", below).
2. **Only the first view clears.** The scene pass clears the whole attachment
   whatever the viewport is. Later views load the colour, the velocity and the
   depth (2026-10-15, rule 3; the depth was cleared each time before, which is
   what kept a later view's blur from seeing an earlier view). Under MSAA the resolve rewrites the whole target
   (`crates/mesh-render/tests/msaa_resolve_viewport.rs`), so the multisampled colour is
   what is loaded, and `crates/mesh-render/tests/msaa_load_keeps_view.rs` pins that a
   loading pass keeps an earlier view.
3. **Motion blur runs once per view, after the last view is drawn** (2026-10-15,
   `split-blur`); **camera jitter and the temporal upscaler per view too** (2026-10-16,
   `split-followups`, "Per-view FSR 3" below). Three things
   make it more than calling the blur per view, and each is a way to get a picture that
   is wrong:
   - *Each view measures against its own camera.* `Scene::histories` holds one history
     per window and now one per seat after them (`motion::split_history`, 16 in all):
     the previous view-projection every drawable's `prev_mvp` is measured against, the
     impact shake the blur takes out, the cut watch. A seat's view reads and writes
     only its own, so two cameras in one frame never read each other's previous pose, and
     no window's history is written by a split. A frame that draws a single view forgets
     the seats' histories (`Scene::retire_split_histories`), so a seat that comes back
     measures its first frame against itself instead of a pose from before the gap. **In a
     multi-window race a seat is forgotten alone** (2026-10-16, `split-followups`): every draw
     that starts a frame (a split or a window drawn with `shared` false) counts a frame, each
     split view stamps its seat, and a seat whose stamp is older than the frame before is
     forgotten before it draws (`Scene::keep_split_seat`). Until then a one-seat window's frame
     forgot every split seat, so a split window beside it (either order) measured each frame
     against itself: no motion, no blur, and HD's and Omega's lanes rebuilt every frame. The
     window's upscaler record is kept cleared; each view's record is its seat's
     (`Scene::temporal` answers one frame per view).
   - *The velocity and depth attachments hold every view.* The scene pass used to clear
     both whole in every view, so only the last view's survived to the end. A later view
     loads them now, exactly as it loads the colour: the first view cleared the whole
     attachment to no motion and depth 1.0, each view draws only inside its own rectangle
     (the viewport clips it), so a later view's rectangle is still at the clear value
     when it draws. No view has a target of its own and nothing is copied; the extra cost
     is the load, which "Per-view blur" measures. The velocity buffer is still always
     written, setting or no setting (`hd-gpu`'s experiment to gate it is on its own branch
     and is not on `main`).
   - *The blur runs per view, after the last, its writes ahead of its commands.* A view's blur
     cannot run as the view is drawn for rule 4's reason (the next view's multisample
     resolve rewrites the whole resolved target). So `Scene::blur_split_views` runs the
     ordinary chain once per view over that view's rectangle: its taps clamp to the
     rectangle (the shader's own `rect_offset`/`rect_size` clamp, written for the aspect
     bars of a capture), and every intermediate target is cleared whole and drawn only
     inside the rectangle, so no view's velocity reaches another's pixels across the 2
     pixel gap. **One encoder per view's chain, its writes ahead of it**, for rule 1's reason:
     `MotionBlur::render` writes one uniform buffer with `queue.write_buffer`, which lands
     before the submission's commands, so two chains in one encoder would both run with the
     last view's rectangle, tile and shake (lanes of a uniform buffer and bind groups per
     view, as the bloom's, were the other way; submits are less code, **chosen, not
     measured**). The order is a single view's: HD's and Omega's chain, then Pulse's bright
     pass (`prepare_split_bloom`), then the blur, then the HUD, then the glow's composite.
     One `ChainTimestamps` pair brackets all the chains (its opening half rides the first
     view's first pass, its closing half the last view's last), so the overlay's BLUR row
     reads the whole.
   Checked by `tests::split_blur` (a moving view blurs and a still one is byte for byte
   what it was with the blur off, with the moving view drawn first and drawn last; a later
   view keeps the velocity and depth of the ones before it; each seat keeps its own camera's
   history; a single view forgets them): reverting the velocity load, the depth load, or
   making every chain use the last view's rectangle each fails one of them. Two more pin what the load relies on: `a_frame_reads_nothing_of_the_frame_before_it` (the same state drawn twice leaves the same depth, velocity and picture; with no whole-attachment clear by the first view the second draw fails the depth test and draws nothing) and the blur test again under 4x MSAA (velocity and depth are multisampled and not resolved, so a later view's colour resolve does not touch an earlier view's; they cannot be copied out at 4 samples, so that one reads the pictures). Camera jitter
   and the temporal upscaler: "Per-view FSR 3" under "Cost".
4. **Pulse's bloom runs once per view, after the last view is drawn** (2026-10-15,
   `split-bloom`; PSP and PS2 alike). A view's glow cannot be composited as the view is
   drawn: the next view's multisample resolve rewrites the whole resolved target from the
   multisampled colour, so the glow would be gone. So every view is drawn and resolved
   first, and `Scene::prepare_split_bloom` then runs the bright pass and the two blurs over
   **each view's own rectangle** of the finished picture (`oag_post::bloom` reads from
   `Frame::origin` now; it read from the target's top-left whatever the origin said, which is
   why a view anywhere but the first glowed from the first view's pixels), each into a
   **scratch lane of its own** (`Bloom::prepare_view`) so view 2's bright pass does not
   overwrite what view 1's composite still owes. `Scene::composite_bloom` adds every lane back
   after the HUD, as a single view's is, each over its view's share of the HUD target's
   rectangle (the area the views were cut from is mapped onto it, so a HUD target of another
   size lines up). Checked by `tests::split_bloom` (every view prepares and composites its own
   glow once; one view uses no lane) and `oag_post`'s `a_rectangle_glows_from_its_own_pixels`
   (a mask in the right half only: read from the corner it is dark, read from its own origin
   it glows).

   **Chosen, not measured: a lane's size** (`oag_post::bloom::lane_extent`). The original
   has one picture and one 240 x 136 buffer. A view that shows a different field of view
   would stretch the same buffer over more or less of the world, and the glow around a craft
   would swell or shrink with the cut (a 2h strip shows twice the horizontal field at half
   the pixels per degree, so a full-size buffer reached twice as far across a craft half the
   size). Each lane's texels instead cover the angle a whole picture's do: its size is
   240 x 136 (320 x 224 on the PS2) scaled per axis by the view's field of view against the
   whole area's, in half-angle tangents, from the one rule the cameras use
   (`fit_vertical_fov`: the authored vertical field at or above the authored aspect, the
   authored horizontal one below it). A one-view frame is the original's buffer exactly. Measured on Pulse
   PSP 16_Track, the player's craft: the glow's 25 % reach around the exhaust is 68 to 72 px
   each way across in the one view and 31 to 33 px in the 2h top view, whose picture is half the
   size (ratio 0.46).

5. **What does not depend on the camera is done once, by the first view**
   (`Layer::Next` skips it, 2026-10-13, `split-render-cost`): the two shadow maps, the
   shadow geometry's gather (each view still uploads it with its own matrix), the
   scenery's animation clocks and the advert cards. They are functions of the craft
   and the race clock, so every picture is byte-identical to doing them per view, and
   they were more than half of a view's CPU on Pulse. See "Cost".

6. **HD's and Omega's post chains run once per view, after the last view is drawn, each
   seat adapting to its own pixels** (2026-10-15, `hd-exposure`). Both draw the scene into a
   linear float target and then *encode* it into the frame with a pass; HD's also reads the
   scene's mean luminance and adapts an exposure and a glow fade from it, Omega's steps a
   luminance history into an exposure and a cubic. Run per view as the views were drawn,
   each encode wiped every earlier view and every later view was graded from the first
   view's pixels (a two-player HD race drew a black top view, `hd-split-black-view`), so the
   views only fill the linear target and `Scene::run_split_post`
   (`crates/raceplay/src/scene/split_exposure.rs`) then runs the chain **once per view over
   that view's rectangle of the finished scene**, one encoder each and its writes ahead of it, for rule
   3's reason (the chain's constants are written with the queue). The chain's own pieces,
   in `oag_post::hd_bloom::Chain::run_view` and `oag_post::omega_tonemap::Chain::run_view`:
   - *Each view's own ladder and exposure.* The luminance reduction ladder is cut over the
     view's rectangle, and the adapted luminance it feeds is a **lane per seat**
     (`hd_bloom::lanes`; Omega keeps a history ring and curve per seat): a 1x1 ping-pong,
     which half the next frame writes, and whether the very first frame's rate-1 jump is
     still owed, so a seat's first split frame settles on its own picture rather than
     lerping from black or from another seat's state. A view in a dark tunnel next to a view
     in daylight is graded with its own exposure, and HD's gate fade (`1 - min(adapted *
     boost * 0.25, 1)`) is its own. **The law is the single-view one in every lane**: the
     rate, the `Tone` clamps and the exposure formula are read off the `.envsettings` and the
     executable as ever, only the pixels that feed them are the view's. **The per-seat lane is
     this project's, chosen, not measured**: the original has no split screen. Lanes are
     forgotten on the first single-view frame after a split (`Scene::retire_split_histories`,
     as the camera histories are), so a seat that comes back settles from its own first frame;
     in a multi-window race, per seat, by the stamp rule of rule 3 (`Scene::keep_split_seat`),
     so a split window keeps its seats' lanes beside a one-seat window. Checked by
     `tests::split_windows` (both window orders, HD and Omega: each seat's previous camera is
     its own last one and a lane is built once in four frames; a seat drawn alone for a frame
     comes back forgotten while the other keeps its lane), which fails under the old rule. A
     one-view, 2h (HD, Omega) and 2v (Pulse, blur `high`) still is `cmp`-identical to `main`;
     `--window-seats 1,2` on HD with the blur on: window 1 identical, window 2's two views
     blur along their travel where they did not before (0.74 % of pixels differ).
   - *Only two taps read the scene target, and they read it at the view's offset.* The first
     downsample and the resolve sample the scene at `(rect.x, rect.y)` of the scene target
     (`drawn_scene` in `hd_bloom.wesl`, an offset in Omega's one `drawn()`); every other pass
     reads a scratch texture whose rectangle starts at its own corner. `x + 0.0` is `x`, so a
     rectangle at the corner reads the bits it always did: **a one-view frame is
     byte-identical** (`cmp`: HD on three circuits, 2048, Omega, Pulse and Pure).
   - *The glow stops at the view's edge.* The two blurs' taps clamp to the view's drawn
     rectangle (the same `uv_max` clamp a short render extent uses), so no view's light
     reaches the other's pixels across the 2 pixel gap. The blur's tap spacing is authored
     against a whole frame's quarter buffer, so it is measured against the area's and not the
     view's, scaled by **a reach per view** (`scene::bloom::mean_reach(area, &[rect])`,
     0.5 on both axes for every two- and four-way cut, which is what the old whole-frame
     chain's mean gave for equal views and is now each view's own for unequal ones; chosen,
     not measured). `Chain::set_reach` is gone: the reach is a field of `View`.
   - *The first view clears the whole frame to opaque black, later views load.* HD's resolve
     pass cleared the whole target (to transparent: the gap is opaque black now, which is what
     the old whole-area resolve wrote there); Omega's apply pass only loads, so its first view
     runs a clear pass before it (without one the gap kept whatever the frame held before, a
     stale menu or single-view frame: `tests::split_exposure::the_gap_between_views_is_cleared_every_frame`
     fills the target white first and fails for either chain if the clear goes).
   - A letterboxed split (a capture whose size is not the window's aspect, so the area starts
     below the bar) used to resolve the scene from its top-left while the views had been
     drawn below the bar: the old picture was shifted by the bar and its second view cut off.
     Each view reads its rectangle where it was drawn now.
   2048 drew through HD's `hd_bloom::Chain` until 2026-10-26 and runs its own `wo_*` chain
   since (`oag_post::wo_composite::Chain::run_view`, a lane per seat, the gate's taps kept
   inside the view on all four edges; a 2h still at tick 600 looked at, two pictures and a
   black gap); **Omega ported** (`omega_tonemap::Chain::run_view`,
   a `split_tests` case, one view `cmp`-identical, 2h and 2v looked at). HD's own boost zoom
   streak, drawn inside its chain, is not drawn under a split (the borrowed ring of Pulse and
   Pure draws in each view from that seat's own pulse) and Omega's distortion offsets are
   not drawn (the pass reads a depth attachment only the last view still has). Both open.
   Checked by `oag_post`'s `hd_bloom::split_tests` and `omega_tonemap::split_tests` (a dark
   and a bright view of one size in one scene target each resolve as the same brightness
   would as a picture of its own: a shared exposure, a scene tap that ignores the offset, a
   uniform cache keyed on the rectangle's size alone and a glow that crosses the cut each fail
   one of them), `tests::split_exposure` (a lane per seat, each view resolved into its own rows,
   the lanes forgotten by a single-view frame; dropping `run_split_post` fails both) and
   `crates/game/tests/split_screen_ground_truth.rs` (HD two and four views, Omega and 2048 two
   views: every rectangle drawn, no two the same).

   **What it looks like** (`hd-exposure`, HD, 1280x720, `--autopilot`, seed 1, before/after of the same
   tick, same binary except this change). Two terms read the adapted luminance: the resolve's exposure
   `Tone maximum brightness - min(Tone adaption boost * adapted, Tone darkening clamp)` and the glow
   gate's fade `1 - min(adapted * Bloom adaption boost * 0.25, 1)`. **On Talon's Junction** (boost 20,
   clamp 3, max 4; `docs/ghidra/functions/ps3-hdfury-eu/renderer.md`, "The exposure is unity") the
   exposure is exactly 1.0 for any view with an adapted luma over 0.15, so it only moves a view darker
   than that; the other circuits' `Tone` values were not read for this. The glow fade is the term that
   moves with an ordinary difference between views.
   - **Zone mode, Zone 4, tick 2400** (`--mode zone --track /data/environments/zone_4/track.vex
     --players 2`, both cuts): one view is in the dark, one in bright orange. Shared, the dark view's
     glow was faded by the bright view's luminance; per view it blooms as it would alone. The dark
     view's share of pixels over 0.9 luma went from **0.4 % to 5.2 %** (2h top view; 2v left view
     0.35 % to 5.1 %), its mean luma from 0.592 to 0.604 (2v 0.598 to 0.611); **the bright view did
     not move** (mean 0.7586 and 0.7587; 2v 0.7632 and 0.7625). A one-view frame of the same circuit
     is `cmp`-identical to `main`'s.
   - Everywhere else it is small: across **all 16 circuits with a `track.vex`**, in `single_race`
     (12 circuits, 275 two-view frames at ticks 400 to 10000, and 72 eight-view ones) and Zone 1 to 4
     in both `single_race` and `zone` mode (73 two-view frames), the darkest view's mean luma (after
     the exposure) was 0.53 to 0.56, and two views of a frame differed by at most 0.12 outside
     Zone 4 (0.17 there, the pair above). On nine before/after pairs of the ordinary circuits (three
     circuits in 2h and 2v, six more in 2h) the per-view mean luma moved by at most 0.0045 (0.7 %).
   - **The mechanism is also proved on a unit** (`split_tests`: with a deliberately strong `Tone`
     block the dark view resolves to byte 96 and the bright one to 86, each equal to its own picture
     alone; with one shared lane the dark view reads 85 and the Omega pair fails the same way).
   Not produced: a crop of seat 1's camera drawn as a one-view picture of its own. `--players 1`
   follows slot 0 and its race state differs, so a still of the same camera cannot be made; the unit
   comparison (a view against the same content as a whole picture) is that check.

## HUD

**The HUD's glow stamps are blurred per view** (2026-12-23). The speed and shield bars' stamps
(`oag_post::bloom::Bloom::stamp_glow`) go in one area per view, with the view's own buffer and its
own `MAX_STAMPS` (one view's most: ten copies of each bar). One list for the whole screen was cut
at that many, so the third and fourth views of a boosting four-way split had no glow, and one
240 x 136 buffer over the whole target left a view's halo as wide in pixels as a whole screen's
beside a smaller bar. **Chosen, not measured** (the original has no split screen): a view's buffer
is sized from the scale its HUD is drawn at, so the halo reaches as far against its bar as a whole
picture's does, and it stops at the view's edge. A single race is unchanged. Checked by
`oag_game::hud_views::tests` (`every_views_stamps_glow_at_two_and_four_seats`,
`a_views_glow_reaches_as_far_as_a_picture_of_its_size`).

**One HUD per view, from that view's slot.** `Race::readout_for(slot)` builds the
`Readout` of the view that follows `slot` (lap, place, lap times, speed, shield,
held weapon, the Eliminator column, Head2Head's gap, wrong way); `readout()` is
`readout_for` of the primary slot, so one view is what it always was. The bars that
animate from the shield (flash and blink, HD's whole-percent twin, 2048's lagging
bar and thrust chase, the Pilot Assist indicator) live per slot in
`crates/raceplay/src/slot_hud.rs` and advance for every viewed slot, for no other
slot, and for the primary exactly as before.

`oag_game::hud_views::draw` draws every view's HUD in **one** list, painted in the
passes one HUD takes. The scene needs a submit per view because
`queue.write_buffer` lands before the submission; the HUD renderers write their
uniform and quad buffers the same way, so one draw per view in one encoder would
show every view the last one's numbers. Each view's draw list is moved into its
rectangle by an `oag_hud::Placement` and anything outside the view is dropped, so
a layout that authors a widget off-screen cannot paint over a neighbour.

Where the layout comes from. **One function answers it per view**
(`oag_hud::split_hud::source`, called by `hud_views::view_draws`), in this order, and
the first source that has a layout for the view's count, mode and shape wins:

1. **A player's override**: `Data\XML\SplitHud_<Title>.toml` under
   `overrides/<title>/` (see [asset-layers.md](../architecture/asset-layers.md#a-split-screen-hud-layout-file)).
2. **The disc's authored layout**: HD, Omega (and 2048, unwired), two views, Single
   Race, Tournament, Head2Head or Eliminator (**measured**, below).
3. **This project's file**, from the fallback layer: Pulse (PSP and PS2 pressings, one
   file), Pure, HD and 2048 ship one in `assets/fallback/Data/XML/SplitHud_*.toml`, **chosen,
   not measured**.
4. **The whole-screen layout scaled** uniformly to fit the view, aspect kept, centred:
   the last resort, **chosen, not measured**. Omega's non-authored cases are still here
   (no file written for it yet).

| | Source | |
| --- | --- | --- |
| HD / Fury and Omega, two views, Single Race, Tournament, Head2Head or Eliminator | the disc's own `splitscreen_hud` layouts, one per player | **measured** (below); Omega **ported, looked at** |
| Pulse (PSP, PS2), Pure, HD otherwise and 2048, any count 2 to 8 and every view shape, both cuts of two views | `SplitHud_Pulse.toml`, `SplitHud_Pure.toml`, `SplitHud_HD.toml`, `SplitHud_2048.toml` | **chosen, not measured** |
| Omega's other cases | the whole-screen layout scaled to fit the view | **chosen, not measured** |

**The file** (`schemas/v1/screen-layout.tosd` with `screen = "split-hud"`, [screen-layout.md](../formats/screen-layout.md), `oag_hud::split_hud`) is a list of
`[[layout]]` rules, each with `views`, `aspect` (a *view's* width over height, so
three, five and seven views, whose views differ in shape, pick a rule per view) and
`modes`, and its `[[layout.group]]`s: a list of the title's own widget names (a
trailing `*` is a prefix), the point of their authored bounding box to pin
(`anchor`: a corner, an edge midpoint or the centre), an `offset` in fractions of the
view, and a `scale` relative to the whole-screen HUD fitted to the view. It **only
places the title's own widgets**; a widget no group names is not drawn in a split,
which is how 5 to 8 views drop the secondary ones. Every number is chosen for
legibility at the size a player sees a view, never measured. Offsets and scales carry
no grid, so one file serves the PSP's 480x272 and the PS2's 640x448 (each view's rectangle
is measured in the grid's own units on each axis, which differ on the PS2).

What each shipped file draws (lap, place, the held weapon, speed and shield, time
where there is room):

| View shape (a view's width/height) | Where it occurs | Pulse and Pure | HD | 2048 |
| --- | --- | --- | --- | --- |
| two views and under 2.4 (`tall`, a rule keyed on `views = [2]`; Pure splits it at 1.4 into `tall` and `tall-wide`, below) | a left-and-right cut: two columns, 0.89 at 16:9 | lap, place, speed, shield (Pulse only: Pure draws none), held weapon, current time; Pulse also the Eliminator's kill column and the Pilot Assist indicator (Pure has no Eliminator and authors no kill widget) | none: the disc's `vert_` layouts answer, and its other modes' columns fall to `portrait` | every group |
| 2.4 and wider (`strip`) | two views cut top and bottom, the top of three | every group at its corner, larger | every group | every group |
| 1.4 to 2.4 (`landscape`) | four views, the top of five | every group | every group | every group |
| 1.0 to 1.4 (`square`) | five to seven views' lower rows | lap, place, speed, shield (Pulse only: Pure draws none), held weapon, current time | no best-time group | no kill column |
| under 1.0 (`portrait`) | seven and eight views' lower rows | the same, larger | the same, larger | the same, larger |

**The `tall` rule (2026-10-13, `split-hud-vertical`).** A vertical cut makes two columns of
about 0.89:1, which `portrait` answered by shape because `portrait` is the only rule under
1.0. `portrait` also serves the lower rows of seven and eight views, which are horizontal
cuts and must not move, so a column has a rule of its own in front of `strip`: `views = [2]`,
`aspect = [0.0, 2.4]`. The upper bound is not 1.0 because a wider screen's columns are
squarer (1.19 at 21:9, 1.78 at 32:9), and a horizontal pair is 2.67 or wider on any screen
4:3 or wider, so 2.4 still keeps the two cuts apart. (The side effect: a horizontal pair in a
window narrower than 1.2:1, a squarish desktop window or a phone held upright (9:19.5 gives
rows about 0.92 wide), now reads `tall`, where it read `landscape`, `square` or `portrait`
before; each such view is a tall one, so the answer fits. Keying a rule on the cut would take
a loader change.) Three or more views are always cut in rows (`Cut::for_views`), so the only
other tall views are seven and eight views' lower rows, which stay on `portrait`. The
`views` key is one every rule already has, so nothing in the loader changed. What `tall` does
over `portrait`:

- **Pulse**: the Eliminator's kill column (`PosTag*`, `KillsText`), which a row of eight has no
  room for and which `portrait` never placed, so an Eliminator column showed lap and speed and
  no kills; and the Pilot Assist indicator (`--pilot-assist extreme`), raised to the left over
  the time readout, since at the bottom centre it lay on the shield and speed bars (seen and
  moved). `HeadToHeadBar` was named too, as its own group, and **drew nothing**: the Head2Head
  readout (`oag_hud::head_to_head`) needs `Position`, `Position Outof`, `PositionOf` and the bar
  in one layout, and a split draws each group on its own, so the swap never fired.
  ~~Head2Head showed no bar in a row or a column~~ **Fixed 2026-10-14 (`split-head2head`)**: the
  bar joined the place group in every Pulse rule (`SplitHud_Pulse.toml`), and a split Head to Head
  now fields exactly the people (two, no AI: `Mode::field_is_fixed`, **chosen, not measured**;
  three or more is refused by name, `Mode::max_people`). Each view draws `1st`, `2nd` and the
  gap against the other person: the one who trails reads a red `+ NNm`, the one who leads a green
  `- NNm`, the same distance in both. Looked at on Pulse PSP, rows and columns, ticks 300 and 1200,
  and in `--window-seats 1,1` (each window its own person's readout), and with one seat sat still
  (`--hold cross`, no `--autopilot`) at gaps of 18 m, 208 m and 488 m, so the bar's length is seen
  at the 60 clamp, between the clamps and at the 180 clamp (`clamp(gap / 2, 60, 180)`). At 488 m
  the top and bottom cut put the second row and the bar's foot on the shield and speed bars at
  the view's lower edge, so a Head to Head variant of `strip` (`strip-head-to-head`,
  `modes = ["head_to_head"]`, place group at 0.8 against 1.3, **chosen, not measured**) kept it
  in the upper 60% of the view. **Replaced 2026-10-14 (`h2h-port-titles`)** by the original's own
  law: the top and bottom cut clamps the half gap to `[40, 85]` (`HeadToHead::stacked`, set by
  `hud_views::view_draws` for two views cut `Horizontal`), the left and right cut keeps
  `[60, 180]`, and the rule is gone. Both rows now draw in the `Default` font, as the original,
  and carry the team names (`1st Triakis` over `2nd Assegai`, each view's own person's row and
  the gap coloured, the other white); with one person only the opponent's row is named, the
  player's profile tag having no counterpart here. Looked at on Pulse PSP EU, both cuts, ticks
  300 and 1200: the short views read cleanly where the HUD-font rows overlapped.
  Pinned by
  `crates/game/tests/split_head_to_head_ground_truth.rs` (both cuts, ticks 300 and 1200, every
  word inside its own view, the second row above the lower quarter) and `crates/raceplay/tests/head_to_head_people_ground_truth.rs`.
  **Other titles, checked:** HD has no Head2Head cell (`docs/overview/status.md`) and Pure's
  Head2Head is unread (`?`); a window of `--window-seats 1,1` on Pure draws its whole-screen
  layout and shows `POS 2 / 2` and no bar, so Pure's own layout authors no readout (HD likewise
  shows its place), and a two-person Head
  to Head there draws the title's own place, `1 / 2` and `2 / 2` (looked at, both cuts and
  windows), and nothing invented - **checked, differs**, the mode on those titles is the next
  lane's. The place now ranks the craft in the race: a field of two read `8 / 2` for the back
  row until the line (empty slots rank at distance zero), fixed for what is drawn only. Omega shares HD's vocabulary (**checked,
  applies, not wired**) and 2048 is unread (**not checkable** here: no 2048 Head2Head evidence).
  Looked at on PSP and PS2 Pulse in Single Race, Zone, Time Trial, the Eliminator and Head2Head,
  1280x720, at tick 900 to 1200.
  **Measured against the original, 2026-10-14 (`h2h-re`, PCSX2, two pads, both cuts):** PS2
  Pulse's own split Head2Head is mode 9 with two people and no AI, so the field above is the
  original's, not only a choice ([ps2 head2head.md](../ghidra/functions/ps2-pulse-eu/head2head.md)).
  Ported 2026-10-14 (`h2h-port-titles`): (1) the two craft start on the **front** two grid
  places (person 2 on place 1, person 1 on place 2; the PSP's one-person race the AI on place 1),
  `oag_raceplay`'s `grid_row`; (2) both views draw the same two rows with each craft's **team
  name**, coloured for the view's own person only; (3) the **top and bottom cut**
  (`Split ScreenH`) clamps the half gap to `[40, 85]`, the left and right cut keeps `[60, 180]`.
  Still different: the original puts the leader row at `y = 49` in the left and right cut where
  this build keeps the authored place, and the player's one-person row is a profile tag.
  HD, 2048 and Omega have no Head to Head to port (switched-off `<aEntry>` lists, no cells) and
  Pure has none at all ([hd head2head.md](../ghidra/functions/ps3-hdfury-eu/head2head.md)): the
  "checked, differs" above stands, and a Head to Head there is this project's own extension.
- **Head to Head on Pure, HD, Omega and 2048 (2026-10-16, `h2h-readout-titles`): the place
  stands and the gap sits one line under it.** Pulse's rows (`1st <team>` / `2nd <team>`) need
  ordinals and a bar only Pulse has; Pure authors no Head to Head widget, HD and Omega a bar of
  no height and no `PositionOf`, and 2048's `HUD_positions.xml` (read: `Position`, `PositionTxt`,
  the `PosTag`/`PlaceString` list, `VoiceCom`; no bar, no `Outof`, no `PositionOf`) a bare `Position`.
  So `oag_hud::head_to_head` draws, where a layout lacks Pulse's four widgets, the gap label
  (`-19m` green leading, `+19m` red trailing, Pulse's colours and `m` format) under the layout's
  own `Position` in its font, alignment and border, at scale 0.8; a place in a panel
  (`vertalign="middle"`, HD's hex) clears the panel by half a line more. Both cuts, single and
  multi-window, every title. **Borrowed from Pulse's gap label and chosen, not measured; no
  confidence score.** Pure was tried with Pulse's rows and a bar built from Pulse's relation to
  `Position`: Pure's string table has no `IG_HUD_1ST`/`IG_HUD_2ND` and its `Default` font is
  HUD-size, so the rows drew as raw ids at a size that covered the view; dropped.
  Cross-check: 2048 and Omega, **checked, applies**: 2048's `HUD_positions.xml` authors the same
  bare `Position` HD-lineage layouts do, Omega reads HD's files; both **ported** (tests
  `*_keeps_*_place_and_gains_the_gap`). HD's `Hud_BindWidgets` (`0x0009bb30`, the branch at `0x0009e0ec`; `HeadToHeadBar` at
  `0x0077fb00`) does branch on modes 9 and 0x12 under HUD flag `0x40`. **2026-10-16
  (`hd-h2h-bar`): the writer is `Hud_UpdatePositionCounter` (`0x00096088`) and HD does author a gap
  label, `DistanceApart`** (the earlier "no gap label" was a name miss for Pulse's `PositionOf`).
  It places the second row at `clamp(2 * gap, 240, 720)` and writes `%s%3.0fm` in Pulse's colours;
  it is **wired on HD and Omega** (rows `1ST`/`2ND`, gap on `DistanceApart`, panel hidden, second row at
  `clamp(2*gap,240,720)`); the bar runs from its authored `y` to the second row, `D - y` tall (`+0xb0` is an `<Image>`'s Height, 78, settled statically 2026-10-16, `hd-h2h-bar-size`). Pure and 2048 keep the borrowed readout. Evidence: [hd head2head.md](../ghidra/functions/ps3-hdfury-eu/head2head.md).
- **Pure**: the weapon grid raised. The loader bounds a model by its centre point alone
  (`oag_hud::split_hud::arrange`), so `anchor = "bottom"` at `-0.04` pinned the grid's centre
  and the lower third of it hung below the view and was cut by the scissor. The column rule
  offsets it to `-0.1`, which clears the edge at the scale it draws up to a 21:9 screen's
  columns. From 1.4 up (`tall-wide`, 2026-10-14, `pure-tall-32x9`, **chosen, not measured**) the
  whole-screen HUD is fitted to the view's height, so the grid stops shrinking at 1.765 and
  `-0.1` left it level with the bottom edge on a 32:9 column (1.78), lower than the corner
  groups and than it sits at 21:9. The rule set has no way to say "depends on aspect" inside
  one rule (`views` and `aspect` only choose a rule), so Pure's file has the same six groups
  twice, `tall` for `[0.0, 1.4)` and `tall-wide` for `[1.4, 2.4)`, and only the grid's offset
  differs: `-0.14`, half its height at scale 1.4 (0.100) plus the 0.04 the corner groups keep.
  Nothing at 16:9 (0.89) or 21:9 (1.19) moved: a 1280x720, 1920x1080 and 2560x1080 vertical
  pair and a one-view race are byte-identical to before, and only the 3840x1080 frame differs
  (`free` aspect, so the window's own shape reaches the columns; the `psp` aspect
  pillarboxes any window to 16:9 and never gives a column wider than 0.89). Pulse and 2048
  keep one `tall` rule: their 32:9 columns were not looked at.
- **2048**: a whole file, below.
- **HD**: nothing. Its authored `vert_` layouts answer Single Race, Tournament, Head2Head and
  the Eliminator and its own Time Trial, Speed Lap and Zone columns still read `portrait`; the
  reading of HD's file is untouched.

**2048's file** (`SplitHud_2048.toml`, 2026-10-13): a mirror of HD's arrangement in 2048's own
widgets, five rules (`tall`, `strip`, `landscape`, `square`, `portrait`) of seven groups, six in the smaller
views. The lap
and time column top left (`Lap*`, `TotalTime*`, `CurrentTime*`, `BestTime*`, `TargetTime*`, and
`Score` and `TimeLimit*` for the Eliminator), the place top right, the shield
(`EnergyBgFrame`, `EnergyBar*`) with the held weapon (`PickupBgFrame` and `PickupIcon`, which the
runtime moves into the frame, see `oag_hud::dialect_2048::pickup_sprites_uv_rewrite`) and the
Zone arc bottom left, the thrust and speed bars bottom right, the kill column right, the
`Info` and `TimeDiff` text in the centre. The campaign's `Objective*` and `XP` widgets are not
placed, since a split has neither. A reticle is the title's own `MissileSight*` and is drawn
as in any other split. Looked at on 2048 (EU, patch 1.04) in Single Race, the Eliminator, Zone
and Time Trial, cut both ways; a Zone race shows `ZONE` with no number and the Eliminator
`SCORE` and `TIME` with no value at those ticks, which is what the whole-screen HUD draws there
too, so it is the readout and not the file. **2048's two-view cut top and bottom is a deliberate
change**: it drew the whole-screen layout scaled into each view and now reads `strip`.

**Checked against Omega** (CLAUDE.md's 2048 and Omega rule): Omega's in-race HUD is **HD's
vocabulary, not 2048's**: of the twelve widgets probed across the Arcade, Elimination, Zone and
Time Trial layouts (`LapPanel`, `PositionPanel`, `ClockIcon`, `ZoneBG` present, `EnergyBgFrame`,
`PickupBgFrame`, `ThrustBar`, `SpeedBar0`, `Laps` absent), Omega authors HD's, so
`SplitHud_2048.toml` **checked, differs** for Omega, and `SplitHud_HD.toml` **checked, applies,
not wired**: Omega names no `split_layout` yet (its `hud.rs` is another lane's today), and its
cases without an authored layout still draw the scaled whole-screen layout.

Each group is its own draw (`ViewDraw`): the layout is cut once at load into one
sub-layout per group (`SplitHudAssets`), and the reticle, which is not a widget of any
group, is one more draw per view, placed as the whole-screen HUD would be. A layout with
no widgets draws nothing whatever the readout holds (`a_layout_with_no_widgets_draws_nothing_from_a_full_readout`),
which is what keeps a group from drawing the whole readout again.

**Per-view scissor.** `Frame` carries a `Span` per view (where its draws start in the
four lists and its rectangle), and `Renderer::set_scissors` turns them into one
scissored draw per view in the one pass, so a widget straddling a view's edge is cut at
it rather than painting over the neighbour. A whole-screen frame has no spans and is
drawn as it always was.

**The authored layouts** (HD, `oag_hd::hud::SPLIT`). `/data/xml/splitscreen_hud/`
holds `splitscreen_hud_{0,1}.xml` and `splitscreen_elimination_hud_{0,1}.xml`,
composed like any HD HUD (16 and 15 files, 109 and 108 sprites, no include missing,
nothing skipped). Both are authored in the whole 1920x1080 screen, and the `_1` is
the `_0` moved down exactly 540: the extents of their widgets differ by 540 in y.
So player `i` is a top-and-bottom half with its layout sitting in it, which is the
shape `oag_render::viewport::layout` cuts for two views. **The `vert_` twins are wired
(2026-10-13)** for a left-and-right cut: `vert_splitscreen_hud_{0,1}.xml` (`DATA03`) and
`vert_splitscreen_elimination_hud_{0,1}.xml` (`DATA00`), each pair one view (960) apart in x
and the same height (`oag_title::hud::VerticalLayouts`, `oag_hd::hud::SPLIT.vertical`; the
four compose with no include missing, 109 sprites each in the arcade pair, the layout
reaching y 1,048 against the horizontal family's 734). `SplitAssets` carries the step to
the next player (`step`, `region(slot)`): down one view's height for the rows, right one
view's width for the columns, and the reticle's view is 960x1080. The arcade vertical
file's own comment asks for "separate sights" and includes the whole-screen sights, so a
vertical view's reticle is the arcade one placed into the column. Single Race, Tournament,
Head2Head and the Eliminator read these on a vertical cut (a window's, see below); Time Trial, Speed Lap and Zone
(no authored pair) draw this project's `SplitHud_HD.toml` by view shape, as they do in rows.
**The window's cut picks the family, not the load's (2026-10-16).** The load composes both
families (`Assets::split` rows, `Assets::split_columns` the `vert_` pair) and `view_draws`
picks by the cut of the window being drawn, so `--window-seats 2h,2v` draws the rows family
in window 1 and HD's columns in window 2 (it used to read one session-wide cut, window 1's,
and drew rows into the side-by-side window); each slot's reticle grid follows its view
(`Race::fit_sights`, 1920x540 or 960x1080; the simulation's lock grid is untouched). Looked at
on HD and Omega, both windows, headless. A title with no `vert_` family (Pulse, Pure) draws
its rows family in a vertical window as before.
The family covers two players, so any other count never reads it. The reticle is authored view-relative
(`splitscreen_sights.xml` places its models off screen and the runtime places
them), so the race projects it into a 1920x540 view and the draw moves it down by
the view's own offset. **2048 and Omega ship the same four files**
(`hd_2048_and_omega_ship_the_same_split_layouts_540_apart`): 2048 as
`Data\XML\SplitScreen_hud\SplitScreen_{,Elimination_}HUD_{0,1}.xml` in
`data.psarc`, Omega as `Data/xml/splitscreen_hud/splitscreen_{,elimination_}hud_{0,1}.xml`
in `data00.psarc`. All three titles compose them to the same 109 sprites and 63
labels (108 and 67 for Elimination), widest 1895 (2208), lowest 734 and 1274 (778
and 1318): the second player is 540 lower in each. **Omega: ported, looked at** -
its HUD grid is HD's 1920x1080, so `oag_omega::hud::SPLIT` is the same row, and
`split_hud_ground_truth` composes the roots that row names and checks them against
HD's; a two-view Single Race on `data/extracted/ps4` (2026-10-13) draws each player's
own lap panel, place, time and speed arc in its half, as HD's does. **2048: checked, differs** - the
files are authored in HD's 1920x1080 while 2048's HUD space is the Vita's 960x544,
so its copy would need scaling first (as `oag_hud::assist::splice` scales a
fragment); `SplitHud_2048.toml` places 2048's own widgets instead (below). The PS2 pressing of Pulse names only
`Arcade_HUD.xml` and `TimeTrial_HUD.xml` as HUD paths in its executable and has no
split layout file (**checked, differs**: its split is the camera's own aspect
change, `Camera_SubmitScene`'s viewport count, see
[aspect-ratio.md](../ps2/aspect-ratio.md)); Pure and the PSP Pulse author none.

**Chosen, not measured:**

- **The scaled whole-screen layout** for a case with no file and no authored layout:
  uniform scale to fit, aspect kept, centred. In a two-up strip (about 3.5:1) the HUD
  is height-limited and sits in the middle of the strip, so its corner widgets are not
  at the strip's corners. Pulse, Pure, HD and 2048 no longer reach it; Omega's
  other cases do.
- **One answer per screen for the intro**: the HUD shows for the primary's flyby and
  `hud_delay`, for every view, since the other views have no flyby. The
  track-description panel draws into the first view's rectangle.
- **The countdown** (the HUD overlay's fallback, drawn only where the circuit has no
  gantry) is drawn once, centred on the screen. The gantry's own count is in the
  scene and so in every view.
- **Message lines are per view; the split gap and time-trial pace are the
  primary's alone.** Every slot a person flies on this machine owns a message
  board (`SlotHud::messages`) and a lap watch (`SlotHud::lap_watch`), so each
  person's perfect lap, new lap record and final lap come from their own craft's
  wall scrapes, craft contacts and laps and show in their own view (2026-10-14).
  A rival bump spoils both craft's laps ([Pulse](../ghidra/functions/psp-pulse-usa/hud-message-triggers.md)).
  Every seat compares against the **same stored best** (the primary's): the PS2
  split's own message drain per view is unread, so this is **chosen, not
  measured**. A network client watches only its own seat. One `MESSAGE` cue plays
  when any board starts a line. The split gap and pace compare against the
  primary's stored best and stay primary-only; per-person records are not read yet. The Zone colour grade is one
  per scene, so every view reads the primary's speed class.
- **The reticle of a view that is not the primary's is display only.** It is
  projected through that slot's own chase camera and field of view
  (`SlotHud::sight`, fed by `RaceSim::sight_target(slot)`) at the title's HUD aspect, so
  a narrow view sees a slightly wider vertical field than it assumes. It is told the
  slot's lock, which is simulation state (`RaceSim::locks`, `crates/raceplay/src/lock.rs`):
  every person-flown slot's shot waits for its own lock, as the primary's does
  (2026-10-14; a second pad runs the primary's law, **chosen, not measured**).

## The end of the race

A person who crosses the line keeps their view until the last person does: the lap
counter holds at the target, the clocks at their crossing, and the layout's last
message line reads `FINISHED`. When the last person finishes one view is drawn
(`Race::views_drawn`) under the end screens, which name every person (`PLAYER 1`,
`PLAYER 2`) in Pulse's own multiplayer table or HD's grid, and write no record. With two
people on Pulse the end screens are `EndRace Results Split` and `EndRace Rewards Split` (the
PS2's own, borrowed by the PSP) and each person banks their own team's loyalty; any other
split banks none. The authored data, the chosen rules and what is open are in
[split-end-race.md](../ui/split-end-race.md).
`--autopilot` flies every local seat, so `--players 2 --autopilot --mode single_race`
reaches the end headless.

## Cost

Measured on the workstation (AMD Radeon RX 7800 XT, RADV, Vulkan, a release build with
`--features perf-probe`), headless at 1280x720 on Pulse's default circuit,
`--mode single_race`, tick 300 and tick 1800, median of 60 frames per run and of 3 runs.
The load average is the machine's, not this process's: the numbers are a floor under
contention, which is why every row carries it.

**How to measure.** `OAG_RENDER_BENCH=N` and `OAG_RENDER_GPU_BENCH=N` on a
`--screenshot --players N` run of a `perf-probe` build (`crates/game/src/race_capture/bench.rs`;
a split race goes through `run_split`). It prints, per run:

- `render_viewports CPU (record + submit)`: one whole frame's CPU cost, the GPU idled first;
- `render_viewports submit-to-idle`: the same plus the wait for the GPU, serialised;
- `sum of N scene pass(es), GPU`: the timestamp pairs of each view's scene pass, summed;
- `pipelined per frame`: frames submitted back to back with one wait at the end, which is
  the cost a frame budget is read against (it hides the smaller of CPU and GPU behind the larger);
- with `OAG_RENDER_PERF=1`, the last CPU run's per-phase spans and allocations.


**Steam Deck at the TV's 3840x2160 under gamescope (2026-10-14, `deck-4k`; Deck figures).** Pulse
and HD/Fury, `--race --autopilot`, `--windows 2` for the split (one window, two views), 62 s each
with `--frame-log`. At render scale 100 (3812x2160) a two-view split costs about what one view
does, because the split halves the pixels per view: Pulse 49.6 fps mean (23.5 worst second)
against 50.2 (23.1) for one view, HD 37.7 (15.4) against 38.9 (15.9). With the gamescope default
of at most 1920x1080 pixels (1906x1080) the split runs Pulse 104.2 (57.0) against 112.3 (56.3)
for one view and HD 69.1 (27.1) against 77.8 (28.5): the split costs 8-11 % of the mean here, and
HD's worst second read near 28 fps either way, but that second is the race's first: one stalled
frame at race start, fixed on 2026-10-19 ([HD GPU cost](hd-gpu-cost.md#the-decks-28-fps-was-one-frame-at-race-start-2026-10-19-deck-hd-28fps));
after it HD's worst second is about 60 to 64 fps for one view and 56.6 for two. The full table and the cause of the "58 then 23
fps" run are in [packaging](../tools/packaging.md#under-gamescope-the-window-is-not-6x-the-size).

**The whole-race version (2026-10-14).** `just bench-render --views 1,2h,2v --size 1280x800`
plays Pulse, Pure and HD from the grid to the last crossing in one view, split horizontally and
split vertically, records every frame and compares across machines by file name; its figures
(RX 7800 XT and the Raphael iGPU, with load average) and the steps for the Steam Deck are in
[render bench](../tools/render-bench.md#split-results-2026-10-14-split-bench). The summary: on the
discrete card the split is CPU-bound at about 1.5 to 1.9x the CPU of one view; on the iGPU it
is GPU-bound and adds 6% (Pulse) to 15% (Pure, horizontal) to the pipelined frame, HD 18%.

**The shine passes were the largest per-view cost left (2026-10-15, `split-cpu`, an Intel
notebook, NVIDIA RTX PRO 2000 Blackwell Laptop GPU and Arrow Lake iGPU).** On Pulse a later view
spent 282 of about 800 us of CPU in `ship+shield-write`: the circuit shine pass turned and
renormalised every vertex's normal per view, and the craft shine passes rebuilt every hull's
vertex buffer per view, neither of which reads the camera past two dot products. The normals are
kept (`oag_render::shine::TrackNormals`) and the craft maps are written by the first view only
(`Layer::Next` skips them; `FrameWork::shine_maps`); the uniform with the view-projection stays
per view. HD's depth prepass also bound a texture per draw for a stage that reads none. Pulse's
two-view CPU fell 8 to 10% (2,098 to 1,897 us at 2h, p50, pinned P-cores, interleaved A/B), HD's
10 to 16% (it also fell in one view), Pure's did not move, and every still of 15 is
byte-identical. The numbers, the iGPU's, and why an unpinned bench on a hybrid CPU is not readable
are in [render bench](../tools/render-bench.md#split-cpu-on-the-notebook-2026-10-15-split-cpu).
What is left is `encoder.finish`, the driver-side validation of the recorded commands, 40% of a
Pulse view and half of HD's, which only fewer commands reduce.

**`encoder.finish` and the uploads, measured (2026-10-15, `encoder-finish`).** One shared buffer of
scene blocks now holds the fog-and-light block every drawable of a kind binds (a block per view and
per kind, a dynamic offset; `oag_raceplay::drawable::SceneBlocks`), so a view writes five instead of
one per drawable (Pulse 89 to 56 `queue.write_buffer` calls a view), and every drawable's matrices (bind group 0) share
one buffer with a region per view, written in runs before the scene pass (Pulse 56 to 36 in one view,
93 to 45 in two; HD 55 to 37 and 93 to 41; Pure 19 to 8 and 33 to 11), and the craft's animation
tables are written by the first view only. Pulse's CPU fell about 4 to 5% from the first, a few
percent more from the rest, HD's two-view CPU about 6%, the pictures are byte-identical. Merging a drawable's contiguous
same-texture batches into one `draw_indexed` (HD 1,447 to 969 calls a view) was tried and reverted:
`finish` fell 19 us on HD and nothing elsewhere, recording it cost 3 to 8. **What `finish` is made of:** the per-draw texture
bind-group switches, 55 to 65% of it (Pulse 216 to 96 us a view, HD 273 to 98, Pure 133 to 39 with a
hack that never re-binds group 1), 20 to 25% of a view's CPU. Taking them out needs a texture array or
bindless scheme: sorting by texture moves pixels, an atlas breaks wrapping, and `binding_array` is
native only. Numbers, the iGPU and the Deck commands are in
[render bench](../tools/render-bench.md#encoder-finish-and-the-uniform-uploads-2026-10-15-encoder-finish).

**The texture switches, taken out where the device allows (2026-10-16, `bindless`).** On a device
with `TEXTURE_BINDING_ARRAY`, `PARTIALLY_BOUND_BINDING_ARRAY` and `IMMEDIATES` (both GPUs of the
notebook; the Deck unchecked) every race drawable binds group 1 once: its distinct textures and
samplers as two binding arrays, and each draw pushes its slot's five indices as immediates when the
slot changes (`oag_mesh_render::mesh_render::bindless`, the `bindless` feature of the one WESL source). The
web, GL and any device without the three keep the per-slot groups and the default shader byte for
byte. NVIDIA, 2h, per-slot then arrays: the second view's `finish` Pulse 208 to 124 us, HD 283 to
160, Pure 138 to 88 (53 to 70% of what the no-switch hack above removed), the frame's CPU 1,499 to
1,264, 2,064 to 1,916 and 638 to 552; on the iGPU, GPU-bound, the pipelined frame does not move. All
twelve stills are byte-identical on both paths. Two designs that lost (an element per slot padded to
a fixed length: `finish` rose; the slot as a flat varying: the iGPU's frame rose 6 to 16%) and the
Deck commands are in [render bench](../tools/render-bench.md#bindless-textures-2026-10-16-bindless).

**Prepare and record (2026-10-15, `threaded-views`).** A view's frame is two halves now.
`Scene::prepare_view` makes every write and every choice the view needs - the culling sets, which
craft, wreck, weapon and effect draws, each effect pipeline's counts (`exhaust::Drawn` and its
kin, returned by the upload rather than read off the pipeline by its draw), the shadow's runs and
the ghost's hull - and returns them as a `ViewPass` value; its passes into other targets (shadow
maps, advert cards, the behind-the-glass target) go into the view's encoder. `Recorder::record`
then records the scene pass from that value and GPU objects no view changes during the frame.
**Nothing a view's recording reads is shared with another view's prepare any more**: `Recorder`
is `Sync` and `ViewPass` is `Send`, asserted at compile time (`scene/record.rs`), so a cell cannot
creep back in unnoticed; a drawable keeps its `LodGroup` choice per view (`ViewBlock::index`) and
its draw scratch per thread; HD's prepass order is sorted from the view's own eye while it
records. Every write of a frame goes through `oag_gpu::writes::Writes`, which `Uploads` is, so a
view's writes can be kept in a `Log` and replayed later. All pictures are unchanged (34 stills and
51 weapon stills byte-identical against the commit before, below).

**Recording the views at once does not pay on the notebook it was measured on.**
`Scene::render_slots` can prepare every view first (the first view's writes go to the queue, every
later view's into its log), record the scene passes, each into its own encoder, and then replay
each view's log and submit in view order (`oag_raceplay::Recording`, `scene/split_record.rs`). With
the recording on scoped threads (`threaded`) the frame's CPU rose 10 to 100% against recording the
same views one after another; batching itself costs nothing. The loss is the second core: one
view at a time on a second thread is as slow as both at once, threads pinned to one core match
serial, and on that machine (`powersave` governor, other lanes' builds on the E-cores) an empty
scoped spawn and join between frames costs about 200 us, and a parked worker gains nothing on a
2 x 250 us split while a spinning one halves it. A view's recording is a 0.2 to 0.4 ms burst once a
frame, which a sleeping core does not wake and clock up for. **So the default is `interleaved`**
(prepare, record and submit per view, as before), and `OAG_SPLIT_RECORDING=serial`,
`reversed` or `threaded` selects the others. On the Steam Deck, whose cores are equal, threads win
instead; the rule that picks them there only, and why it is still off, is under "Threaded
recording on equal cores" below. On the web the views always record on the page's
thread. Numbers in [render bench](../tools/render-bench.md#threaded-views-2026-10-15-threaded-views);
`split_recording_ground_truth` captures one frame interleaved, reversed and threaded and fails on a
difference, which found the one leak there was (a drawable with no slot on the shared matrix
buffer wrote its matrices straight to the queue, so Pure's magstrip effect drew view 0 from view
1's camera).

**A window per seat could use the same halves**: each window's prepare in turn, the recordings at
once, and the acquire, submit and present of each surface on the calling thread, as now. Not
built; it would meet the same cold-core cost.

The previous table here (6,507 and 7,172 draws at eight views, tick 300 and 1800) does not
reproduce: Pulse's default circuit with the default culling submits 3,762 and 3,700 draws at
eight views, and `--pvs false` 7,923 at tick 1800, so the old figures were most likely taken
with the visibility partition off; the cause is not known. The draws column below is the
`frame at tick` line of the same capture, at the default culling.

**Verdict, on the discrete GPU: a split is CPU-bound.** Before the hoist below, Pulse at
eight views cost 19 ms of CPU per frame (over the 16.7 ms of 60 Hz) while the eight scene
passes together cost 1.1 ms on the GPU, about 0.13 ms each. The pipelined cost followed the
CPU number to the decimal, so the GPU hid entirely behind the recording. There, lowering the
render scale buys nothing and dynamic resolution has nothing to act on; the lever is what the
CPU does per view. **That does not carry to a weaker GPU**: see the Raphael iGPU table below,
where the scene passes cost 4 to 7 ms and the same split is GPU-bound at one and two views.

**Where a view's CPU went** (Pulse, two views, per view, `OAG_RENDER_PERF=1`): the shadow
geometry's gather 1.2 to 1.6 ms (a hull projection that casts a ray per vertex onto the
floor, on Pulse's default `original` tier), `encoder.finish` 0.4 ms (the recorded commands are
encoded there, not where they are recorded; it looks proportional to the draw count: 1.1 ms of HD's
1.9 ms per view at twice Pulse's draws), the
craft and shield uniform writes 0.3 ms, scenery clocks and adverts 0.1 ms, the rest under
0.1 ms each. Recording the draws themselves is 0.04 ms.

**What the first view now does alone** (`Layer::Next` skips it): the two shadow maps
(`render_shadow_passes`), the shadow gather (`upload_shadow_geometry`; every view still
uploads it with its own matrix), the scenery's animation clocks and the advert cards.
Each is a function of the craft and the race clock, never the camera: the casters are fixed
buffers and ranges, the coverage fit spans every craft (the `mapped` fit is per view since
2026-10-13, below), the sun-occlusion fit is each craft's own, the adverts draw through their own authored cameras. Every picture was
byte-identical to before the hoist (the `mapped` tier at two or more views has changed since, below): 22 stills (six titles at one view, Pulse at two, four and eight,
Pure, HD, Omega, 2048 and Pulse PS2 at two, and the `mapped` and `original` shadow tiers on
Pulse and HD) plus seven at tick 1200 (up to eight views) `cmp` equal, each pair taken with the
shadow tier that reaches the hoisted code. **Not hoistable**, each reads the view's matrix,
eye, fog sample or LOD: the scene uniform (`ship_scene` carries the eye's fog and the
refraction matrix), craft, shield, flame and pad uniform writes, `select_lod`, behind-glass,
particles, clouds, exhaust and the per-view sort.

Three runs each, the median of each run's median, before (main `c80ed0082`) then after
the hoist, taken one binary after the other. The machine drifts by 10 to 20 percent over
minutes under other lanes' builds, so a row is only comparable inside itself, never against
another row's wall time: the load column is the 1-minute load average at each run's start.

| Title | Views | Tick | Draws | CPU ms before -> after | Pipelined ms before -> after | GPU scene passes ms | Load (before / after) |
| --- | ---: | ---: | ---: | --- | --- | ---: | --- |
| pulse | 1 | 300 | 478 | 2.41 -> 2.78 | 2.47 -> 2.86 | 0.23 | 6 9 10 / 6 6 7 |
| pulse | 2 | 300 | 964 | 4.81 -> 3.63 | 4.80 -> 3.71 | 0.36 | 6 9 10 / 6 6 7 |
| pulse | 4 | 300 | 1887 | 9.64 -> 5.71 | 9.77 -> 5.78 | 0.62 | 7 8 9 / 6 7 7 |
| pulse | 8 | 300 | 3762 | 19.14 -> 9.42 | 19.12 -> 9.48 | 1.06 | 7 8 9 / 5 7 7 |
| pulse | 1 | 1800 | 569 | 2.63 -> 3.07 | 2.60 -> 3.00 | 0.25 | 9 8 9 / 8 8 7 |
| pulse | 2 | 1800 | 1019 | 4.99 -> 3.89 | 5.00 -> 3.98 | 0.35 | 8 9 9 / 8 8 6 |
| pulse | 4 | 1800 | 1755 | 9.85 -> 5.84 | 10.52 -> 5.73 | 0.55 | 8 9 9 / 8 7 6 |
| pulse | 8 | 1800 | 3700 | 19.17 -> 9.57 | 19.68 -> 9.36 | 1.07 | 9 8 8 / 8 7 6 |
| 2048 | 2 | 300 | 1494 | 1.82 -> 1.97 | 1.85 -> 2.09 | 0.34 | 7 / 8 |
| hd | 1 | 300 | 904 | 1.86 -> 2.38 | 1.96 -> 2.31 | 0.57 | 7 6 6 / 7 6 6 |
| hd | 2 | 300 | 1811 | 3.81 -> 3.55 | 3.75 -> 3.34 | 0.81 | 7 6 6 / 6 6 8 |
| hd | 4 | 300 | 3479 | 7.48 -> 5.30 | 7.47 -> 5.23 | 1.39 | 6 6 6 / 6 7 9 |
| omega | 2 | 300 | 2436 | 1.20 -> 1.56 | 1.10 -> 1.25 | 1.11 | 6 / 8 |
| pure | 2 | 300 | 722 | 0.75 -> 0.75 | 0.79 -> 0.84 | 0.24 | 7 6 6 / 7 7 6 |
| pure | 4 | 300 | 1429 | 1.53 -> 1.51 | 1.55 -> 1.57 | 0.32 | 7 6 6 / 7 7 6 |
| pure | 8 | 300 | 2867 | 3.03 -> 2.99 | 3.12 -> 3.17 | 0.48 | 7 6 6 / 7 7 6 |

`GPU scene passes` is the sum of the views' scene passes after the hoist (the hoist does not
move it). The one-view rows are an unchanged code path and read 15 percent apart from drift alone: an
interleaved A/B (the two binaries alternating, six rounds each) gives Pulse one view 2.70 to
3.23 ms before against 2.67 to 3.37 after, and HD one view 2.27 to 2.39 against 2.04 to
2.46, the same population. The same alternating A/B for the split rows, the median of each
binary's runs, with the load average read at the start of each run:

| Title | Views | Rounds | CPU ms before | CPU ms after | Pipelined ms before | Pipelined ms after | Load during the runs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Pulse | 2 | 5 | 4.85 | 3.21 | 4.80 | 3.23 | 6 to 8 |
| Pulse | 4 | 2 | 9.45 | 4.84 | 9.58 | 4.90 | 6 |
| Pulse | 8 | 4 | 20.08 | 11.26 | 21.27 | 9.09 | 4 to 13 |

At eight views the quiet runs (load 4 to 5) read 18.2 to 20.9 ms before and 8.1 ms after; the
machine was shared with other lanes' builds for the rest, which is the spread. Earlier
alternating runs without the per-run load (uptime readings of 7 to 14 around them) agree:
Pulse two, four and eight views 5.81, 11.39 and 22.59 ms of CPU before against 3.74, 5.78
and 9.76 after, and HD four views 8.16 against 5.43.

**2048 and Omega** (the shared-lineage check): the hoist is title-agnostic, so both ran it
(**ported**, nothing title-specific to port). Pictures are `cmp` equal at two and four views
(Omega) and two and four views (2048), and each was timed once at two views (table above;
single runs, so only the order of magnitude: 1.2 to 2.0 ms of CPU, which is the GPU's
business more than the CPU's on Omega, whose scene passes cost 1.1 ms).

**Vertical against horizontal cut, two views (2026-10-14, `split-vertical-cost`): the vertical
cut is not dearer in this build.** Asked because play showed the vertical cut tanking on the
Steam Deck. Not reproduced, on either machine, so no fix was made. Pulse (PSP EU), Single Race,
tick 300 / autopilot, the same seed and track, release build with `perf-probe`.

- *Workstation* (RX 7800 XT, 1280x800 offscreen, `OAG_RENDER_BENCH`, load 20 to 25): draws 981
  horizontal against 954 vertical, 3442 against 3453 culled, CPU 2.17 against 2.02 ms, GPU scene
  passes 0.526 against 0.508 ms, pipelined 2.25 against 2.05 ms. The Raphael iGPU (same size, two
  runs each): scene passes 5.0 and 5.1 ms against 4.75 and 4.80, pipelined 5.40 and 5.41
  against 5.02 and 5.19. So the widened vertical field (`fit_vertical_fov`) admits no extra
  geometry here (the culling and the draws above), and the cut moves nothing the scene pass pays for.
- *Steam Deck* (Van Gogh, RADV, gamescope, a windowed `--players 2` race; the Deck's output was
  3840x2160, so the render scale stood in for a 1280x800 target; mean frame time of the game's
  own meter, vsync off, load 1): at 33 percent (1267x713) one player 6.5 ms, two views cut
  horizontally 12.1 ms (1.85x one player), cut vertically 8.6 ms; at 200 percent 49.8 horizontal
  against 47.1 vertical; at 100 percent both held the compositor's 60 Hz. With FSR 3 at 50 percent: 14.1 against
  13.3 ms. The horizontal cut was the dearer one every time, and two views cost about 1.85x one.
- *Steam Deck, every title, default settings* (Van Gogh, RADV, gamescope borderless on a 3840x2160
  output, so render scale 33 percent = 1267x713, 50 percent = 1920x1080; vsync off, mean frame time of the
  game's own meter at ~2 s intervals, load 1 to 1.6; the Deck, not this host). **The vertical cut
  matches the horizontal one on all four titles**, and no title is dearer vertically:

  | Title | 1 view | 2 views horizontal | 2 views vertical |
  | --- | ---: | ---: | ---: |
  | Pulse 720p | 6.2 ms | 9.0 | 8.8 |
  | Pure 720p | 4.8 | 5.8 | 5.3 |
  | HD 720p | 9.9 | 12.7 | 12.7 |
  | 2048 720p | 5.9 | 7.4 | 7.4 |
  | HD 1080p | 12.5 | 14.8 to 16.5 | 15.5 to 17.2 |

  HD and 2048 two-view splits run on the Deck's iGPU with no gate (removed 2026-10-14): 720p holds
  60 Hz with 4 to 9 ms to spare; HD at 1080p sits at the 16.7 ms edge. A lower default render scale
  for HD on a small iGPU is worth proposing (not built here): **chosen, not measured**.
- Not reached: the menu path to the vertical cut (HD's race box row, the window layout screen)
  and HD, which the observation may have been on; and the Deck's own 1280x800 output.

**The shadow gather per tick, and the `mapped` map per view** (2026-10-13, `shadow-gather-per-tick`).
Both are for the Raphael iGPU and the discrete card alike; the numbers follow.

*The gather.* The `original` tier's hull gather (`oag_raceplay::hull_gather`) is a ray per hull
vertex onto the floor, and it ran every **rendered** frame although the craft move once per
60 Hz tick. Profiled on Pulse's Single Race grid (eight craft, release build, one run of 300
ticks): the placement rays 10 us, `hull_triangles` 20 us and `conform_to_floor` (the per-vertex
floor rays, about 240 vertices a craft) **1,722 us a tick**, so the floor rays are the whole
gather. It is now taken at the tick's own poses, kept with the tick before it, and a draw
between ticks lerps the two by the draw alpha (`Scene::original_hulls`,
`scene/frame/hull_cache.rs`):

- **At alpha 1.0 the picture is main's, bit for bit.** Every capture, trace and screenshot
  draws there: 47 of 49 stills `cmp` equal to main's binary (six titles at one view at ticks 300,
  1200 and 2400 and at two views at tick 300; Pulse at two, four and eight views at ticks 300 and
  1200; the `original`, `blob`, `mapped` and `off` tiers of Pulse and HD at one view; Pulse's `blob`
  at two and four views; `--draw-alpha` 0.25, 0.5 and 0.75 at one and four views, which draw the
  live gather because a single capture has no predecessor to blend from); the other two are the
  intended `mapped` change below.
- **Between ticks it is not the same picture, and is not meant to be.** The old gather projected
  the hull from the blended pose; this lerps the projected vertices of the two ticks. On Zone's
  circuit (three 60-tick windows, 540 frames at alpha 0.25, 0.5 and 0.75, 168,480 vertices,
  `hull_gather_ground_truth`) the lerped vertex sits from the live one by a median 0.0006 world
  units, p90 0.013, p99 0.053, p99.9 0.147 and **at worst 0.237**; a craft is some 13 units long
  and a pixel at the chase camera about 0.03 units, so the p99 is under two pixels and the worst
  vertex (a floor seam under one ray) under eight. **Chosen, not measured** as acceptable.
- **Anything the blend cannot represent is gathered live, as before**: a craft that gained or
  lost its shadow over the tick, a previous gather that is not this tick's predecessor
  (a respawn or a jump past `SNAP_DISTANCE` draws the current gather, as the hull does). Under
  60 Hz the race runs several ticks between draws, so no draw has a predecessor and the cache
  would only double the work: after two misses it stops seeding, and a frame is one gather, as
  before (seeded again on one draw in sixteen).
- The cache key is a pose generation (`Race::pose_generations`, moved by every tick path and by
  `settle_poses`, unique across races) plus each craft's tick model matrix, not `World::tick`,
  which the flyby and cosmetic ticks hold still. Tests: `tests::split_shadows` (once per tick
  at four draws a tick, once per frame under 60 Hz), `hull_gather::tests` (the lerp, a changed
  hull, a snap).

*The bench must say how many frames share a tick.* It draws one captured tick over and over, so a
per-tick cache hits on every frame but the first. `OAG_RENDER_BENCH_FRAMES_PER_TICK=K` (default 1)
makes every K-th benched frame a new tick: **1 is a 60 Hz window (the cost before the cache), 4 a
240 Hz one, and a very large number is the upper bound** where the cache never misses. Pulse,
tick 300, medians of three runs, load average 11 to 14 (the machine was shared), RX 7800 XT,
`render_viewports` CPU and pipelined, ms:

| Views | before (main) CPU / pipelined | 60 Hz (K=1) | 240 Hz (K=4) | upper bound |
| ---: | --- | --- | --- | --- |
| 1 | 2.98 / 3.07 | 3.09 / 3.04 | 1.52 / 1.73 | 1.26 / 1.29 |
| 2 | 3.53 / 3.81 | 3.60 / 3.86 | 2.28 / 2.59 | 2.02 / 2.15 |
| 4 | 5.44 / 5.83 | 5.34 / 5.78 | 3.86 / 4.41 | 3.82 / 4.03 |
| 8 | 8.10 / 8.17 | 8.11 / 8.19 | 6.68 / 7.04 | 6.74 / 6.72 |

A 60 Hz window gains nothing (and loses nothing: the rows are inside the machine's own spread);
a 240 Hz window saves 1.5 ms of CPU at one view and 1.25 to 1.6 ms at two, four and eight (the
gather costs the same however many views share it, since the earlier hoist). The GPU sum was 0.31, 0.49,
0.85 and 1.46 ms in every column. On the Raphael iGPU (load 3 to 5, N = 1, 2, 4; the eight-view
rows were taken at load 33 to 65 and are not quoted) the CPU column moves the same way
(2.21 -> 2.20 -> 1.16 ms at one view, 3.10 -> 1.84 at two, 4.58 -> 3.82 at four, K = 1, 4) and
the **pipelined time does not**: 4.89, 5.81 and 7.92 ms before against 4.75, 5.69 and 7.95 at
K = 4, because the iGPU is bound by its 4.8 to 7.3 ms of scene passes. Pure draws no shadows and
did not move on the iGPU (pipelined 4.58, 4.93, 5.65, 6.11 ms before; 4.65, 4.88, 5.46, 5.83 after,
at one, two, four and eight views, load 9 to 26).

*2048 and Omega* (the shared-lineage check): both draw through the same `original_hulls` and
`render_shadow_passes` code, **ported**, nothing title-specific: their default tier is `off`
and `original` draws no hull there (no authored occluder), so their stills at one and two views
are `cmp` equal to main's, and the `mapped` redraw per view is the same code on every title.

*Open from it:* the floor rays are the cost; **done since, below** ("The floor rays ask the road once
per point").

*The `mapped` map per view.* The depth map is fitted on the craft its view follows
(`RaceView::viewed_slot`), not on slot 0 for every view: each later view redraws the map itself, in
its own encoder (each view is its own submission, and a queue write lands before the submission
that follows it, so no view's fit reaches another's draws). The alternative, one map that fits
every viewed craft, loses texels as the craft spread (a 140 unit box becomes the whole spread
plus 70 each side), and the race's craft are track-lengths apart within seconds. **Chosen, not
measured** for the picture; the cost is measured. Pictures: view one of a two-view race is pixel
equal to main's (ImageMagick `compare -metric AE` 0 over its half), views two and up now carry
their craft's shadow where main's had none; N = 1 is `cmp` equal. Pulse, tick 300, medians of
three, ms:

| Views | RX 7800 XT before -> after (CPU / pipelined) | load | iGPU before -> after (pipelined) | load |
| ---: | --- | --- | --- | --- |
| 1 | 1.13 / 1.16 -> 1.12 / 1.15 | 5 | 7.35 -> 7.21 (unchanged path) | 6 to 8 |
| 2 | 2.30 / 2.27 -> 2.31 / 2.33 | 4 to 5 | 7.80 -> 9.40 | 5 to 6 |
| 4 | 4.27 / 4.23 -> 4.56 / 4.66 | 4 to 6 | 9.74 -> 13.72 | 3 to 4 |
| 8 | 8.19 / 8.02 -> 9.49 / 8.96 | 6 to 10 | 11.74 -> 18.86 | 4 to 5 |

On the discrete card a redraw costs about 0.1 to 0.2 ms a view; on the iGPU **1 to 1.6 ms of GPU
time a view past the first**, because the depth pass drew the whole circuit into every map (the
track was one caster, not culled to the map's box). The shared-map alternative costs what main's
single map does (the "before" column), so that is the price of views two and up getting their
shadows. The `mapped` tier is opt-in and the iGPU split is Pulse and Pure only, and eight views
at 18.9 ms missed 60 Hz. **Culled since, below** ("The track caster is culled to each map's box").
**And gone since 2026-10-25**: the `mapped` tier casts only what moves (craft, weapon bodies,
the circuit's animated nodes), so no view's map draws the static circuit at all - see
[shadows.md](shadows.md), step 7. Not re-measured on the iGPU.

*The floor rays ask the road once per point* (2026-10-13, `shadow-floor-rays`). The hull gather's
cost was `conform_to_floor`: one `RaceSim::floor_above` ray (a `raycast_all` over the circuit's BVH)
per output vertex, twelve per coarse hull triangle. A triangle has six distinct points (three
corners, three midpoints), each shared by three or four of the twelve, and the ear-clipped fan of
a hull ring shares its corners and diagonals across neighbouring triangles, so most rays repeated
an earlier one. `conform_to_floor` now keeps the answer of each `(position, normal)` bit pattern
for the one hull and asks the road once per distinct point. `floor` is a function of exactly
those bits, so **the vertices are the same, bit for bit**: no approximation, no change to
`oag-physics` (the floor query itself is untouched, `just gate-affected` did not select a
simulation crate). The cache lives for one hull in one call, never across ticks (the poses move
every tick, so it would never hit).

- **Proof**: a probe over Pulse's eight-craft Single Race grid, 300 ticks on autopilot, hashes
  every position, normal and colour of the 496,800 gathered vertices through `HullGather::at_tick`:
  `906fd5eb7311ca08` on main and on the branch. 26 stills `cmp` equal to main's binary (Pulse
  `mapped` and `original` at one, two, four and eight views at ticks 300 and 1200; HD `mapped` and
  `original`, Omega and Pulse PS2 and Pure `mapped` at one and two views, tick 300). 2048 has no
  source this checkout can read (its `.pkg` is PFS-encrypted, no `.vpk`), so it was not run; its
  `original` tier draws no hull, so the change cannot reach it. Unit tests: `a_point_shared_by_triangles_is_asked_of_the_road_once`
  counts `floor` calls on a two-triangle quad (24 vertices, 9 distinct points) against a copy of
  the old per-vertex loop and asserts the two outputs bit-equal; it fails if the memo is dropped.
- **Cost**: `HullGather::at_tick`, release build, three runs each, load average 14 to 16: **1,196
  us a tick before, 417 after** (2.9 times). What is left is the rays that are distinct, in
  `raycast_all`'s per-collider `Vec` and sort; answering them from a cheaper query was not done
  because `floor_above` sees only the **first four** hits in collider and triangle order
  (`MAX_HITS`), non-hoverable and coplanar duplicates included, and a nearest-per-collider query
  would not (a semantics change, to be agreed rather than slipped in).

RX 7800 XT, Pulse, `original` tier, tick 300, medians of three runs, load average 1.2 to 1.5, ms,
`render_viewports` CPU (pipelined in brackets), before (main) -> after:

| Views | 60 Hz (K=1) | 240 Hz (K=4) |
| ---: | --- | --- |
| 1 | 2.44 (2.25) -> 1.46 (1.48) | 1.03 (1.40) -> 1.04 (1.17) |
| 2 | 3.24 (3.27) -> 2.22 (2.27) | 1.83 (2.21) -> 1.83 (1.97) |
| 4 | 4.86 (4.91) -> 3.85 (3.89) | 3.46 (3.83) -> 3.45 (3.58) |
| 8 | 8.11 (8.15) -> 7.09 (7.12) | 6.68 (7.06) -> 6.71 (6.85) |

A 60 Hz window now saves 1.0 ms of CPU a frame at every view count (it paid the whole gather every
frame, since the per-tick cache never hits there); a 240 Hz window already paid it once a tick
and saves 0.2 to 0.25 ms of pipelined time. On the Raphael iGPU the `original` tier is bound by
the scene passes (4.8 to 8.0 ms) and the pipelined column does not move (4.83 -> 4.99, 5.68 ->
5.72, 7.67 -> 7.58, 9.83 -> 9.37 at K=1, inside the spread); its CPU column falls the same way
(2.17 -> 1.50, 2.98 -> 2.15, 4.38 -> 3.66, 7.38 -> 6.62 ms).

*The track caster is culled to each map's box* (same lane; **superseded 2026-10-25**, when the static
track stopped casting at all - the culling below is history). `render_depth_map` draws the track,
every craft and nothing else into the `mapped` tier's depth map, and the map covers a box of
`MAPPED_RADIUS` (70) around one craft. Each opaque track draw carries its own world-space
bounding sphere (`DrawCall::bounds`, the one the scene pass frustum-culls with), so the pass now
tests every sphere against the box's own frustum (`Frustum::from_view_projection(fit.matrix())`,
the matrix the pass renders with) and records only the draws that touch it
(`Drawable::opaque_ranges_in`). A draw an `Anim Transform` moves has no trustworthy bound and is
always kept. Nothing is approximated: the sphere test is conservative, and the pass has no
depth clamp, so a draw wholly outside the box was clipped away whole before. Per map, so each
view of a split culls to its own craft. Kept of the track's opaque draws: Pulse 465 of 1,737
(ticks 300 and 1200), Pure 123 of 1,179, HD 286 to 287 of 1,835.

- **Proof**: the same 26 stills `cmp` equal (the `mapped` ones are the claim), plus 16 more `mapped`
  stills at ticks 1200 and 2400 (Pulse, Pure, HD and Omega at one and two views) equal to main's.
  Stills can only catch an over-cull (with no cull the pass draws main's whole circuit), so
  they were checked to be sensitive: a throwaway build whose test sphere has radius 0 differs from
  main on all four stills tried (9,595 pixels of Pulse's two views at tick 300), and `mapped`
  differs from `off` by 25,057. **The cull being there** is the unit test
  `the_mapped_depth_map_records_only_the_track_draws_in_its_box` (`tests/split_shadows.rs`): the
  test circuit is one triangle at the origin, one view's box holds it and the other's clears it,
  and the pass's own count (`FrameWork::track_ranges_in_depth_map`) must read 1 and 0; with the
  cull replaced by "every range" the second reads 1 and the test fails. Also
  `only_the_draws_that_touch_the_light_box_are_kept` (inside, a sphere reaching in at the side,
  outside, behind the far plane, an unbounded moving draw).
- **Cost**, `mapped` tier, Pulse, tick 300, medians of three, before -> after. RX 7800 XT, K=1
  (60 Hz), load 1.0 to 1.4, CPU / pipelined ms: one view 1.11 / 1.14 -> 1.07 / 1.09, two 1.98 /
  2.01 -> 1.89 / 1.93, four 3.77 / 3.79 -> 3.62 / 3.64, eight 7.38 / 7.43 -> 7.05 / 7.05 (0.05 to
  0.4 ms: the discrete card was never limited here). Raphael iGPU, pipelined ms (the rows were
  taken with other lanes' work running, the per-run load average ranged from 1 to 8, so read them
  as a direction): Pulse K=1 one view 7.33 -> 6.60, two 9.70 -> 9.04, four 13.47 -> 12.93, eight 18.45
  -> 16.55; K=4 7.34 -> 7.06, 9.11 -> 9.28, 13.91 -> 12.12, 18.89 -> 16.39. Pure (`mapped`), K=1: 6.32 ->
  5.85, 8.47 -> 7.15, 10.82 -> 9.57, 14.61 -> 12.90. So the single-view tier gains about 0.3 to
  0.7 ms on the iGPU and eight views about 2 ms, **less than the 1 to 1.6 ms a view the map cost**:
  what remains is the 2048 x 2048 depth clear, the craft casters, and the 465 draws Pulse's box
  still touches (the track's draws are big, a sphere is loose around them; a tighter bound is
  not authored in the model).
- **2048 and Omega** (shared lineage): the cull is the `Drawable`'s own and title-agnostic
  (**ported**): HD and Omega's `mapped` stills at one and two views are `cmp` equal; 2048 not
  runnable here, as above.

*Open from this lane:* culling the hull gather to the craft some view can see (with eight craft
and two views most hulls are projected for nothing: needs the visibility to be exact, and the
two-tick cache wants every craft's gather on the tick before); the Steam Deck numbers above
(the maintainer's).

**Steam Deck.** Not measured: the Deck is the maintainer's. Steps, Pulse and Pure first, then HD and 2048:

1. Build the bench binary on the Deck (desktop mode, repo checked out, the two images under
   `data/images/`): `cargo build --release -p oag-game --features perf-probe`. Plugged in,
   nothing else open.
2. For N in 1, 2, 4, 8, three runs each, from the repo root:
   ```sh
   mkdir -p /tmp/oag-bench; for n in 1 2 4 8; do for rep in 1 2 3; do
     echo "== pulse n=$n rep=$rep load=$(cut -d' ' -f1 /proc/loadavg)"
     XDG_CONFIG_HOME=/tmp/oag-bench/config XDG_DATA_HOME=/tmp/oag-bench/data XDG_STATE_HOME=/tmp/oag-bench/state \
     OAG_RENDER_BENCH=60 OAG_RENDER_GPU_BENCH=60 \
       ./target/release/oag-game data/images/pulse-psp-eu.chd --race --no-audio --mode single_race \
         --players $n --ticks 300 --size 1280x800 --screenshot /tmp/oag-bench/shot.png 2>&1 \
       | grep -E '^bench (split|render_viewports CPU|sum of|pipelined)|frame at tick'
   done; done | tee /tmp/oag-bench/pulse.txt
   ```
   Then the same with `pure-psp-eu.chd` for Pure. The private `XDG_*` directories keep it off
   the Deck's own settings and saves; nothing makes a sound or opens a window.
3. Read, per run, the median (microseconds): `bench split: ... on <adapter>` must name the
   Deck's GPU (an AMD RADV device), not llvmpipe; **`pipelined per frame` is the number to hold
   under 16.7 ms (60 Hz) or 25 ms (40 Hz)**; `render_viewports CPU` is the CPU's share;
   `sum of N scene pass(es), GPU` is the GPU's. If `pipelined` sits near `CPU` and far above
   the GPU sum, the split is CPU-bound there too; if the GPU sum approaches `pipelined`, the
   Deck's GPU is the limit and a lower render scale would help.
4. Send the medians of the three runs per N with the load averages.

**The Ryzen 9 7900's own Raphael iGPU (RDNA2, 2 CUs, selected with
`[graphics] renderer = "vulkan: AMD Ryzen 9 7900 12-Core Processor (RADV RAPHAEL_MENDOCINO)"`).
An APU proxy, weaker than the Deck's GPU and paired with a far stronger CPU, so it brackets the
Deck from one side and says nothing about its number.** Same runs, tick 300, three each, medians,
load average 8 to 12:

| Title | Views | Draws | GPU scene passes ms | CPU ms before -> after | Pipelined ms before -> after | Bound by (after) |
| --- | ---: | ---: | ---: | --- | --- | --- |
| Pulse | 1 | 478 | 4.25 | 3.14 -> 2.84 | 4.86 -> 4.76 | GPU |
| Pulse | 2 | 964 | 4.88 | 5.69 -> 4.00 | 5.98 -> 5.48 | GPU |
| Pulse | 4 | 1887 | 6.53 | 11.25 -> 5.97 | 11.03 -> 7.49 | both |
| Pulse | 8 | 3762 | 7.07 | 22.08 -> 9.37 | 22.27 -> 9.65 | CPU |
| Pure | 1 | 363 | 5.07 | 0.74 (unchanged path) | 4.49 | GPU |
| Pure | 2 | 722 | 5.49 | 1.36 | 4.84 | GPU |
| Pure | 4 | 1429 | 6.20 | 2.37 | 5.36 | GPU |
| Pure | 8 | 2867 | 6.61 | 4.49 | 6.23 | GPU |

Pure was run after the hoist only (it draws no shadows, so the hoist does not touch it: 0.75 ms
before and after on the discrete card). Its four rows were taken at a load average of 86 to 163,
another lane's test run, so its CPU column is inflated by contention; the GPU sum and the
pipelined column, which are what the iGPU is bound by, were steady across the three runs
(for example 4.99, 5.07 and 5.09 ms of scene pass at one view). The adapter was confirmed from
the bench's own `bench split: N view(s) on AMD Ryzen 9 7900 12-Core Processor (RADV
RAPHAEL_MENDOCINO) (IntegratedGpu, Vulkan)` line; the setting reaches the headless capture path.

So on an APU the same split flips: the scene passes cost 4 to 7 ms, the hoist is worth
the most at four and eight views where the CPU was the limit, and at one to two views (and
Pure at any count) the GPU is the limit, where a lower render scale would help and the CPU
work does not matter. Eight views hold 16.7 ms on this machine either way: Pulse at 9.7 ms
and Pure at 6.2 ms pipelined, 1280x720 in all.

**Product rule (2026-10-14): split screen is offered for every title on every GPU
class.** An earlier rule (2026-10-13) withheld HD, 2048 and Omega on integrated GPUs; it is gone
(`Title::split_on_integrated_gpu` and `oag_game::split_screen::offered` removed), because iGPUs
improve and a player may try it. What the Raphael numbers say about Pulse and Pure: the GPU cost is set by the pixels and barely
by the view count (Pulse 4.3 ms at one view, 7.1 at eight; Pure 5.1 to 6.6), because the views
share one frame's pixels, so **no view-count cap is implied at 720p**: every count up to eight
holds 60 Hz with 7 ms or more to spare. What the iGPU's budget is made of is resolution: a
frame is about 4.3 ms of scene pass (Pulse) at 1280x720, so the same split at 1920x1080 would
be roughly 2.25 times that by pixel count (an estimate, not measured), still under 16.7 ms. If a
slower APU or a larger window ever pushes a split over, render scale is the lever for these two
titles and a detail budget (draw distance, LOD) is the second; neither is needed on the
evidence here.

**Next steps, ranked by what the numbers say** (recommendations; none is built):

1. **The shadow gather, at any view count.** Still the largest single CPU item on Pulse's
   default tier (1.2 to 1.6 ms a frame, half of one view's cost): a ray per hull vertex onto
   the floor, redone every rendered frame though the craft moves once per 60 Hz tick. Caching
   it per tick, or per craft, is a view-independent win that also helps one view; it needs a
   check that the picture at an interpolated draw alpha does not move.
2. **The Deck number decides the next lever, and it is still to be taken.** The
   workstation's discrete card is CPU-bound and the Raphael iGPU is GPU-bound at one and two
   views (and Pure at every count) and CPU-bound at eight on Pulse; the Deck pairs a stronger GPU than Raphael's with a weaker CPU,
   so it can land on either side.
   - **If the Deck reads CPU-bound** (`pipelined` near `CPU`): a per-view draw-distance and LOD
     rule tied to the view count, which belongs to the graphics-settings cascade design thread.
     `encoder.finish` is the largest per-view cost left (0.4 ms on Pulse, 1.1 ms
     of HD's 1.9 ms) and looks proportional to the draws a view submits.
   - **If it reads GPU-bound** (the scene-pass sum near `pipelined`): resolution is the lever, and
     `Scene::render_viewports`' per-view timers already exist, so summing them into dynamic
     resolution's reading for a split is small; it holds its scale while split today.
3. **Per-view uniform slices** in one buffer with dynamic offsets, so the views stop
   overwriting each other's `queue.write_buffer` data. By itself it saves little (one
   encoder and submit instead of N: about 0.1 ms a view), but it is the prerequisite for
   the item below, and it lets the craft, shield and pad uniform writes (0.3 ms a view
   today) move out of the per-view path.
4. ~~**Recording the views on several threads**~~ **Built and measured, 2026-10-15**
   (`threaded-views`): the views are independent at record time, and recording them at once
   cost 10 to 100% more CPU on the notebook, so it is opt-in (`OAG_SPLIT_RECORDING=threaded`);
   see "Prepare and record" under "Cost". On the Deck it wins; see "Threaded recording on equal
   cores" at the end.
5. ~~Per-view bloom~~ **Done, 2026-10-15** (rule 4); what it costs is measured under
   "Per-view glow". ~~Motion blur~~ **Done, 2026-10-15** (rule 3), measured under "Per-view
   blur". ~~The temporal upscaler stays omitted~~ **Done, 2026-10-16** (rule 3, "Per-view
   FSR 3").

**Limits of these numbers.** The bench re-renders one static frame (the race held at tick 300
or 1800), so it does not see tick-to-tick variation; every view carries an unexplained 0.5 to
1.3 ms of extra CPU on its first spans after the GPU is idled, in both binaries, which was
not chased (the pipelined numbers, with no idle in between, agree with the CPU ones); a
`perf-probe` build adds marks inside the pass that can shift small spans.

### Per-view glow (2026-10-15, `split-bloom`)

What Pulse's per-view bloom (rule 4) costs, measured on the Intel Core Ultra 7 265H notebook,
**NVIDIA RTX PRO 2000 Blackwell Laptop GPU** (the default adapter), release `perf-probe` build,
`taskset -c 0-5`, the gate lock held, 1280x800, Pulse PSP 16_Track at tick 300, the single-frame
bench (`OAG_RENDER_BENCH=60 OAG_RENDER_GPU_BENCH=60 ... --players N --split-cut ...`). **Off** is
the same binary with the bloom not built (what a split drew before, per the same code paths);
**on** is the new default. Three rounds, off and on interleaved, load average 2.3 to 3.7.
Medians per round, us:

| Case | CPU off | CPU on | pipelined off | pipelined on | GPU scene passes off / on |
| --- | --- | --- | --- | --- | --- |
| 1 view | 1,181 / 1,088 / 1,030 | 1,183 / 1,140 / 1,131 | 1,217 / 1,109 / 1,261 | 1,143 / 1,114 / 1,104 | 287 / 304 / 302 and 286 / 300 / 282 |
| 2h | 1,631 / 1,648 / 1,664 | 1,739 / 1,717 / 1,733 | 1,935 / 1,807 / 1,671 | 1,970 / 1,922 / 1,923 | 351 / 353 / 356 and 355 / 358 / 357 |
| 2v | 1,641 / 1,604 / 1,633 | 1,731 / 1,725 / 1,709 | 1,861 / 1,649 / 1,658 | 1,875 / 1,732 / 1,871 | 332 / 328 / 331 and 328 / 332 / 334 |

- **About 90 to 100 us of CPU a frame for two views** (6 %), which is the glow's four passes and
  a bind group per view recorded into the post encoder (nothing else changed: one view is
  byte-identical and reads the same). The pipelined frame moves 0 to 250 us, inside the run to
  run spread. **The scene passes' GPU time does not move**: the glow is outside every view's
  timer, so its GPU cost is in the pipelined column only, and a pipelined frame of 1.7 to 1.9 ms
  on this card is CPU-bound with the GPU far from the limit.
- **The Arrow Lake iGPU** (`VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/intel_icd.json`, the same
  protocol) **was not readable**: the same configuration read 2.3 to 4.4 ms CPU and 2.5 to 8.6 ms
  pipelined from round to round with other members' work on the machine (the off case of 2h
  read 3.9 ms CPU, the on case 2.3 ms). Not quoted as a result.
- **HD's reach change adds no pass and no per-frame write**: the chain's three uniform
  buffers are rewritten when the rectangle or the reach moves, and a split holds both. Its two
  columns here are an A/A (the off switch is Pulse's only), 4.4 to 4.9 ms CPU in both for the
  cuts at this load, which says only that nothing separates them.
- **Through the presentation path** (`--presented --render-scale 50` and `150`, 2h and 2v, Pulse
  PSP): the glow sits on each view's own exhaust and signs and stops at the view's edge, where
  the HUD target is a different size from the scene target (`composite_bloom` maps each view's
  rectangle across).
- **Default**: what one view draws. There is no setting; at about 100 us a frame the effect does
  not need one. The Steam Deck is the machine to check (below).

**Steam Deck, for the maintainer** (not measured: the Deck was not available on 2026-10-15).
Build as in "Cost" above (`cargo build --release -p oag-game --features perf-probe`), then
for each of `1`, `2 --split-cut horizontal`, `2 --split-cut vertical`, three runs, and read
`pipelined per frame` and `render_viewports CPU` of each. To compare with the glow off, check out
the commit before `Split screen: Pulse's bloom draws per view` and build that beside it; the
pair of numbers is the cost on the Deck. Look at the stills too:

```sh
for c in "1" "2 --split-cut horizontal" "2 --split-cut vertical" "4"; do
  XDG_CONFIG_HOME=/tmp/oag-bloom/config XDG_DATA_HOME=/tmp/oag-bloom/data XDG_STATE_HOME=/tmp/oag-bloom/state \
    OAG_RENDER_BENCH=60 OAG_RENDER_GPU_BENCH=60 ./target/release/oag-game data/images/pulse-psp-eu.chd \
    --race --no-audio --mode single_race --track 'Data\Environments\16_Track\track.vex' \
    --players $c --ticks 900 --hold cross --size 1280x800 --screenshot /tmp/oag-bloom/$(echo $c | tr -d ' -').png \
    2>&1 | grep -E '^bench (split|render_viewports CPU|pipelined)'
done
```

### Per-view blur (2026-10-15, `split-blur`)

What the blur per view (rule 3) costs, on the Intel Core Ultra 7 265H notebook, release `perf-probe`
builds, `taskset -c 0-5`, the gate lock held, 1280x800, Pulse PSP 16_Track and Wipeout HD (Talon's
Junction, `racing on` line read), tick 1800, `--motion-blur medium` (the profile's default gather resolution), the
single-frame bench of "Per-view glow" (`OAG_RENDER_BENCH=60 OAG_RENDER_GPU_BENCH=60`). **Before**
is `main` at the merge of `split-bloom` (a split drew no blur); **after** is this branch.
Five rounds, before and after interleaved and the order alternating, **median of the five
medians**, load average 1.7 to 7.9 (a loaded notebook: other members were building). Pipelined
frame in us (CPU in the notes):

| Case | NVIDIA RTX PRO 2000 Blackwell (default adapter) before / after | Arrow Lake iGPU before / after |
| --- | --- | --- |
| Pulse 2h, blur on | 1,679 / 1,741 (+62) | 2,983 / 3,633 (+650) |
| Pulse 2v, blur on | 1,601 / 1,746 (+145) | 2,974 / 3,708 (+734) |
| HD 2h, blur on | 2,457 / 2,755 (+298) | 5,389 / 6,050 (+661) |
| HD 2v, blur on | 2,524 / 2,751 (+227) | 5,372 / 6,052 (+680) |
| Pulse 2h, blur **off** | 1,618 / 1,724 (+106, inside the spread) | 2,995 / 2,992 (-3) |
| Pulse 2v, blur **off** | 1,612 / 1,582 (-30) | 2,962 / 2,985 (+23) |

- **Blur off costs nothing**: the change a split pays with the blur off is the velocity and depth
  loads and a history slot per seat, and the pipelined frame does not move (the iGPU reads -3 and
  +23 us; the NVIDIA card's 1.6 ms frames spread over 1.5 to 1.8 ms between rounds, so its +106
  and -30 are one measurement of noise).
- **Blur on costs one single view's blur, give or take**: a single view's blur chain at 1280x800
  is 217 us (Pulse) and 254 us (HD) of GPU on the NVIDIA card and 530 us and 610 us on the iGPU
  (the chain's own GPU timestamps, `Scene::render`). Two views of half the pixels each is the same
  pixels, and the iGPU, which is GPU-bound at these sizes, reads +650 to +730 us: that chain plus
  about 100 to 200 us of the second chain's fixed passes. The NVIDIA card is CPU-bound on a split
  (1.6 to 2.5 ms against 0.3 to 0.8 ms of scene GPU), so the chains' 6 passes and bind groups per
  view show as +60 to +300 us of CPU/pipelined frame, within the spread for Pulse.
- **The scene passes' GPU time** moves 0 to 25 us (NVIDIA Pulse 2v 284 to 307 us; HD 836 to 846
  us): that is the cost of loading velocity and depth in the later view, measured, not assumed.
- **The Deck's budget**: the two-view blur adds about one single view's blur, which `split-blur-cost`
  measured on the Deck at 2.4 ms (Pulse PSP EU, profile `medium`, half resolution, 2560x1440
  windowed) and 4.7 ms (Pulse PS2 EU, render scale 150, full resolution): expect roughly that
  again on top of a split frame on the Deck's panel, to be read on the Deck (below).
- **The whole race, `just bench-render` (`--views 1,2h,2v --size 1280x800 --motion-blur medium`,
  `--binary` before and after, iGPU, three rounds interleaved, load average 1.3 to 15.6 at the
  start of a run, which other members' builds caused)**, frame p50 in us, per round: Pulse 2h
  5,076 / 4,895 / 5,093 before and 6,132 / 5,554 / 5,814 after (+737 at the median, after slower
  in all three rounds); Pulse 2v **unreadable** (5,189 / 3,423 / 5,035 before, 4,122 / 5,871 /
  4,072 after: the same binary reads two different machines); HD 2h 6,694 against 6,758 (+64) and
  HD 2v 6,703 against 7,132 (+429). The one-view rows are an A/A pair (byte-identical frames):
  Pulse 3,246 against 2,686 and HD 5,572 against 5,701, so the run-to-run spread on this hybrid
  CPU is 0.1 to 0.6 ms, the size of the cost being measured. **The single-frame bench is the
  headline for that reason**: 60-frame medians, five interleaved rounds, and the iGPU's
  pipelined figure repeats to a few tens of us there. The whole-race Pulse 2h agrees with it
  (+0.7 ms).
- **Not measured on the Deck**: it was not reachable on 2026-10-15. Every number above is
  this notebook's.

**Looked at** (`--screenshot`, 1280x800, blur off against `high` of the same frame). Two sets.
*Racing speed*, `--autopilot` (every seat flies) at tick 2,600: Pulse PSP 2h at 425 and 449
km/h, Pulse PSP 2v, HD 2h and 2v: both views streak along their own travel, and **at the cut**
(crops at 2x to 3x of the 2 pixel gap) a heavy smear stops at the black seam: nothing of one view's
colour crosses it (the crops looked at: Pulse 2h, both sides of the seam, and HD 2v). Pulse PSP and HD again with `--msaa 4x`
(the multisampled velocity and depth, read through the sample-0 prepare): the same picture.
*One seat moving*, `--hold cross` at tick 900 to 1,500 (the first seat is driven, the rest sit on the
grid at 0 km/h), which is the proof that a view at rest is untouched: Pulse PSP `2h`, `2v` and
four views (two seats move there, 65 and 25 km/h, and the two at 0 km/h are untouched; the
readouts say which), HD `2h` and `2v`, Pure, Pulse PS2, 2048 and Omega `2h`.
In the second set the moving seats' views are streaked along their own motion (the track
edges and the gantries) and the views at rest are not touched. The difference between the blur-off
and blur-`high` pictures in a still view: **zero pixels** on Pure; **at most one level on one channel**
(sum of channel differences 3, no pixel above 8) on HD, 2048 and Omega; and on Pulse PSP and PS2
one advert sign of about 2,000 pixels whose content differs between the two pictures. **Cause
not isolated for the last two**: the blur capture renders one extra primer frame before the
final one, two blur-off captures of the same frame are byte-identical, and neither difference
is a seam or a smear (a one-level step over the whole still view, a sign's own texture). Nothing
crosses the 2 pixel gap. **A one-view frame is byte-identical to `main`'s** (`cmp`, Pulse PSP
16_Track at 900 ticks and HD at 900 ticks, blur off and `high` each). **2048 and Omega: ported** (the
same scene path; the stills above are with their own tone maps). **Pure, Pulse PS2: checked,
applies** (same chain, stills above).

**Steam Deck, for the maintainer** (not measured). Build as in "Cost" above (`cargo build
--release -p oag-game --features perf-probe`) and the same loop as "Per-view glow", with
`--motion-blur medium` and the picture saved so the stills can be looked at:

```sh
for c in "1" "2 --split-cut horizontal" "2 --split-cut vertical" "4"; do
  XDG_CONFIG_HOME=/tmp/oag-blur/config XDG_DATA_HOME=/tmp/oag-blur/data XDG_STATE_HOME=/tmp/oag-blur/state \
    OAG_RENDER_BENCH=60 OAG_RENDER_GPU_BENCH=60 ./target/release/oag-game data/images/pulse-psp-eu.chd \
    --race --no-audio --mode single_race --track 'Data\Environments\16_Track\track.vex' \
    --players $c --ticks 1500 --hold cross --size 1280x800 --motion-blur medium \
    --screenshot /tmp/oag-blur/$(echo $c | tr -d ' -').png \
    2>&1 | grep -E '^bench (split|render_viewports CPU|pipelined|motion blur)'
done
```

Run it again with `--motion-blur off` and compare `pipelined per frame` (the pair is the blur's
cost on the Deck), and the whole race: `just bench-render pulse --views 1,2h,2v --size 1280x800
--motion-blur medium --tag deck-blur` against the same with `--motion-blur off --tag deck-off`
(`just bench-compare`). The blur row of the overlay (`BLUR`) now reads the sum over the views in a
split.

### Per-view exposure (2026-10-15, `hd-exposure`)

What HD's chain per view (rule 6) costs, on the Intel Core Ultra 7 265H notebook, Wipeout HD
(Talon's Junction, `racing on` line read) at 1280x800, release `perf-probe` builds, `taskset -c
0-5`, the gate lock held. **Before** is `main` at the merge of `hd-shadow` (e1238008a; the
chain ran once over the whole area), **after** is the commit of this change; the one-view rows
are an A/A pair (the one-view path draws the same bits). The single-frame bench of "Per-view
glow", `--ticks 1800 --hold cross`, five rounds, before and after interleaved with the order
alternating, **median of the five medians**, load average 1.6 to 9.6 at the start of a run
(other members' builds), us:

| Case | NVIDIA RTX PRO 2000 Blackwell CPU before / after | pipelined before / after | Arrow Lake iGPU CPU before / after | pipelined before / after |
| --- | --- | --- | --- | --- |
| 1 view (A/A) | 1,421 / 1,664 (+243) | 2,034 / 1,990 (-44) | 4,597 / 4,479 (-117) | 4,039 / 3,995 (-44) |
| 2h | 2,020 / 2,350 (+330) | 2,788 / 2,832 (+44) | 4,211 / 4,371 (+160) | 5,582 / 5,876 (+293) |
| 2v | 1,967 / 2,056 (+88) | 2,806 / 2,842 (+36) | 4,188 / 4,401 (+213) | 5,596 / 5,875 (+279) |

- **About 0.1 to 0.3 ms of CPU and 0.04 to 0.3 ms of pipelined frame for two views.** The extra is
  one encoder, one submit and about fifteen passes and four constant writes per view, where the
  whole-area chain was one of each (the same pixels: the views tile the area, so the ladder, the
  blurs and the resolve fill no more than before). The NVIDIA card is CPU-bound in a split and its
  pipelined frame does not move past the 0.2 ms the one-view A/A pair spreads; the iGPU, which is
  GPU-bound at these sizes, reads +0.28 ms (5 %) in four of five rounds in both cuts. The scene
  passes' GPU time is outside this chain and does not move.
- **The whole race**, `just bench-render hd --views 1,2h,2v --size 1280x800`, `--binary` before and
  after, three rounds interleaved, frame p50 in us. NVIDIA: 2h 5,116 / 5,561 / 5,248 before and
  5,698 / 5,889 / 5,882 after (+0.5 ms), 2v 3,197 (a load spike) / 5,451 / 5,217 before and 5,608 /
  5,889 / 6,109 after (+0.5 ms), one view 2,606 / 4,074 / 3,839 against 3,878 / 5,066 / 3,960 (an A/A
  pair that spreads by 1.2 ms, so this reads +0.5 ms with a floor of the same size). **The iGPU is
  unreadable**: the same binary alternates between two clock states, a one-view race reading 5.2, 14.6
  and 25.8 ms of frame in three rounds before and 13.9, 5.3 and 19.5 after. The single-frame bench
  above is the headline for that reason.
- **Not measured on the Deck**: it was not reachable on 2026-10-15. Every number above is
  this notebook's. A way to make it cheaper: the constants are rewritten and a submit made per view
  because one set of uniform buffers serves every view; per-view slices of one buffer (dynamic
  offsets), as `split-cpu`'s third lever, would record every view's chain into one encoder.

**Steam Deck, for the maintainer** (not measured). Build as in "Cost" above (`cargo build
--release -p oag-game --features perf-probe`) and run, from the repo root, with the HD image
named as on this machine:

```sh
for c in "1" "2 --split-cut horizontal" "2 --split-cut vertical"; do
  XDG_CONFIG_HOME=/tmp/oag-exposure/config XDG_DATA_HOME=/tmp/oag-exposure/data XDG_STATE_HOME=/tmp/oag-exposure/state \
    OAG_RENDER_BENCH=60 OAG_RENDER_GPU_BENCH=60 ./target/release/oag-game data/images/hdfury-ps3-eu-dec.iso \
    --race --no-audio --mode single_race --players $c --ticks 1800 --hold cross --size 1280x800 \
    --screenshot /tmp/oag-exposure/$(echo $c | tr -d ' -').png \
    2>&1 | grep -E '^bench (split|render_viewports CPU|pipelined)'
done
just bench-render hd --views 1,2h,2v --size 1280x800 --tag deck-exposure
```

Send the pipelined and CPU medians of one view, 2h and 2v (the cost is the pair against a build of
`e1238008a`), and look at the stills for a view that is graded differently from its neighbour.
A one-view still is byte-identical to `main`'s (`cmp`).

### Per-view FSR 3 (2026-10-16, `split-followups`)

A split screen with FSR 3.1 chosen used to fall a rung to FSR 1 over the whole picture (no view had
a frame record: one camera's jitter and history cannot describe N cameras). Now **each view is
reconstructed on its own**, where the blur, the glow and HD's exposure already ran per view:

- *Jitter and record per seat.* `render_slots` hands every view the frame's jitter sequence; each
  view's phase is its seat's history's own frame count (`motion::split_history`, the pattern the
  blur's camera history set), and its `TemporalFrame` lands in that history. `Scene::temporal`
  answers one `oag_present::upscale::ViewFrame` per view with the seat and its rectangle of the
  scene target (`None` if any view has no record); a whole picture is one frame with no view. A
  seat forgotten (rule 3's stamp rule, or a frame with no split) restarts its sequence, so its
  record says reset.
- *A chain per seat.* `Framebuffer::resolve_scene` (`crates/present/src/upscale/views.rs`) keeps an
  `fsr3::Fsr3::sibling` per seat: every compiled pass shared, the constants, history and
  intermediates its own, sized to the view's share of the allocation. Each chain reads its inputs at
  the view's corner: `Dispatch::input_offset`, carried in the constants block's last 8 bytes of
  padding (still 160 bytes; zero for a whole picture, so a one-view frame writes the bytes it
  always did) and added to every input load (`prepare_inputs`, `accumulate`). Its output is the
  view's rectangle mapped from the scene's extent onto the presentation rectangle, edges rounded,
  the same place the blit puts the view; the first view's blit clears the gap. The chains are
  dropped by the first frame that resolves a whole picture.
- *Order*: after the last view and every per-view chain of rules 3, 4 and 6, in the presentation
  resolve, as one view's upscaler is.
- *Not timed*: the chains carry no timestamp pair, so the overlay's FSR 3 rows idle in a split
  (`ChainCost`), as they did when a split fell to FSR 1.

**Checked.** `oag-raceplay` `tests::split_temporal` (each view's frame names its seat and
rectangle and jitters at its own seat's count; a single view answers one whole picture),
`oag-present` `a_split_resolves_each_view_with_a_chain_of_its_own` (a chain per seat, kept the next
frame, dropped by a whole picture) and `a_view_lands_where_the_blit_would_put_it`, and
`split_screen_ground_truth::fsr3_resolves_each_view_from_its_own_rectangle` (Pulse 2h, half scale,
presented: two distinct views, the gap clear; with the input offset forced to zero the views differ
in 6 % of their pixels and it fails). **One-view frames are byte-identical** to `main` (`cmp`: Pulse
and HD one view with FSR 3 presented at half scale, Pulse one view and 2h plain, Pulse 2h FSR 1).
**Looked at** (1280x720, half scale, `--autopilot`): Pulse 2h at ticks 900 and 1500, 2v at 900 and
1500, four views at 1500, HD 2h at 1500: each view its own camera, in its own place, no seam or
neighbour's pixels at the gap; at full size the craft and track edges are the FSR 3 resolve's,
crisper than the FSR 1 picture the same frame drew before. A capture shows a primer frame and the
final one, so how the history settles over many frames was not looked at; the Deck run below is
the place.

**Cost** (taken before the bench resolved a steady-state frame: every run was a reset frame, which
`accumulate` finishes in about a third of the time - see [fsr3.md](fsr3.md), "What the two deviations
cost, measured". `OAG_RESOLVE_BENCH=200` on a `--presented` capture: the resolve run 200 times over the
frame, each submitted and waited for, CPU and GPU serialised; release `perf-probe`, 1280x800, render
scale 50, `--ticks 300`, `taskset -c 0-5`, gate lock, three rounds, minimum of the medians, load 1.2
to 2.0), us:

| Case | NVIDIA RTX PRO 2000 | Arrow Lake iGPU |
| --- | ---: | ---: |
| Pulse 1 view, FSR 3 | 571 | 1,944 |
| Pulse 2h, FSR 3 per view | 1,184 | 2,954 |
| Pulse 2v, FSR 3 per view | 1,135 | 2,939 |
| Pulse 4, FSR 3 per view | 1,420 | 2,692 (spread 2.7 to 4.2 ms) |
| Pulse 2h, FSR 1 (what a split drew before) | 417 | 1,259 |
| HD 1 view, FSR 3 | 583 | 1,299 |
| HD 2h, FSR 3 per view | 1,081 | 1,885 |

Two views cost about 0.5 to 0.6 ms more than one on NVIDIA and 0.6 to 1.0 ms on the iGPU: the same
pixels, twice the fixed passes (each chain is eight dispatches, a pyramid and a clear). Against the
FSR 1 a split drew before, a split pays 0.8 ms (NVIDIA) and 1.7 ms (iGPU) more for reconstruction.

**Steam Deck, for the maintainer** (not measured). `OAG_RESOLVE_BENCH` runs only in a
`perf-probe` build; a plain build prints nothing:

```sh
cargo build --release -p oag-game --features perf-probe
for c in "1" "2 --split-cut horizontal" "2 --split-cut vertical" "4"; do
  XDG_CONFIG_HOME=/tmp/oag-fsr3/config XDG_DATA_HOME=/tmp/oag-fsr3/data XDG_STATE_HOME=/tmp/oag-fsr3/state \
    OAG_RESOLVE_BENCH=200 ./target/release/oag-game data/images/pulse-psp-eu.chd --race --no-audio \
    --mode single_race --players $c --ticks 300 --size 1280x800 --presented --render-scale 50 \
    --reconstruction fsr3 --screenshot /tmp/oag-fsr3/$(echo $c | tr -d ' -').png 2>&1 | grep '^bench presentation'
done
```

and a windowed split with FSR 3 on, to look at how each view's history settles in motion.

### The overlay's BLUR row in a split (2026-10-14, `split-blur-cost`)

**Play showed about 30 ms attributed to motion blur on the Deck in a split with no blur
on screen.** A split draws no blur (rule 3; `render_viewports` passes `MotionBlur::Off` and no
timestamps), so the row could not be a measurement of this frame. What was measured and read:

- **Steam Deck (RADV VANGOGH, Mesa 26.2, release AppImage of `main` at `70a43a1d1`, windowed
  2560x1440 from the maintainer's settings, 20:10 to 20:30, load average 0.2 on the Deck),
  Pulse PSP EU, trace log `oag_game=trace`**: single view, 40 s, 3,305 blur readings, **2.4 ms**
  per frame (profile `medium`, half resolution); Pulse PS2 EU (render scale 150, `high`,
  full resolution) **4.7 ms**, 1,599 readings in 40 s. So a single view costs nothing like 30 ms
  there. `--players 2`, 45 s: **0** blur readings, as the code says (case (b) is false: no blur pass is encoded, and
  turning the setting off cannot move a split's frame time).
- **The cause that the code shows (case (a)).** `Session::blur_cost` was a plain `Meter`.
  Every split frame abandons the blur timer's claim, so no reading ever replaced the window, and
  only a stall cleared `scene_cost` (not the blur, HD bloom or FSR 3 meters). Whatever the
  blur had last cost (the last single view, the first frames after a load, a pause menu's
  parked race) went on being shown as BLUR for as long as the split ran, and `OTHER` was
  computed against it. Not reproduced end to end as a single view followed by a split on the
  Deck (the Deck was taken by the maintainer before that walk; no session was seen showing 30 ms), so the
  30 ms figure itself is **unexplained**: it is not a single view's cost in either Pulse profile measured.
- **Fix.** `oag_present::perf::ChainCost` (`perf/chain.rs`) wraps the meter with a floor frame:
  a frame with a scene that did not encode the chain (`SceneStats::blur_encoded`,
  `hd_bloom_encoded` false) calls `idle`, which empties the window and refuses the readings
  of frames already in flight; a stall does the same for blur and HD bloom. A single view
  records exactly as before (no picture changes). Tested by a fed sequence
  (`perf::chain::tests`); the frame loop logs the edge at debug level (`motion blur chain not drawn on frame N`).
- ~~**Open:** whether blur per view is worth drawing in a split.~~ **Drawn since 2026-10-15**
  (rule 3, cost under "Per-view blur"): a split with the blur on now encodes the chains, so
  the BLUR row reads them (the sum over the views) and `blur_encoded` is true.
- **The upscaler rows had the same flaw and were fixed the same way (2026-10-14,
  `split-bench`).** `Session::upscale_cost` and `Session::upscale_presented_cost` (the
  overlay's two FSR 3 rows, `FSR3 REN` and `FSR3 OUT`) were plain `Meter`s too: a split
  has no temporal record, so `resolve_scene` encodes no chain and no reading replaces the
  last one, and the same happens when the setting turns the upscaler off or its shader fails
  to build. Both are `ChainCost` now. The rule moved into one method,
  `ChainCost::after_frame(frame, had_scene, encoded)`, which blur, HD bloom and the upscaler
  all call at the end of the frame (a frame with a scene that did not run the chain idles
  it; a menu frame leaves it alone), and a stall drops the upscaler's readings as it does
  the blur's. The two halves idle together because `resolve_scene` answers for both. The
  frame loop logs the edge at debug level (`upscaler not run on frame N`). Tested by
  `perf::chain::tests::only_a_frame_with_a_scene_and_no_chain_idles_it`; no picture changes.
  Whether the DRS controller reads these meters: it does not, the overlay alone does.

## Who plays which slot (chosen, not measured)

Every rule here is ours. The PS2 build takes its players from the pads in port
order and has no join step to read; its authored flow (`FE_RACE_CAM_SS` and
`FE_RACE_CAM_SSH` route to `Split ScreenV`/`Split ScreenH`, and `Team SelectionSplit`
carries both players' widget sets, `docs/formats/race-setup.md`) is a camera choice
and a per-player team pick, not a device join, so it is not what the entry below
follows. Confidence scores do not apply.

**Any seated player pauses; only they resume, for 30 seconds.** Start pauses from every
seated device, not the keyboard's slot alone (`Controls::take_presses`): with devices seated
a pad's presses land on its own slot, and before 2026-10-13 a Steam Deck's own Start
did nothing in a split race (reported from play). The pause then belongs to the player
who pressed: only their Start resumes and only their Circle leaves the race
(decision, 2026-10-13). A pause nobody pressed for, the window losing focus,
is anyone's to lift. A one-player race is unchanged, since every press is slot 0's there.
All of it is `oag_game::pause`, a pure function of the state, the tick's Start presses,
"now" and which seats still have a device, with the session's wall clock as "now" (a
frozen race has no ticks to count; nothing here is hashed). **Chosen, not measured**
(2026-10-14, decisions and the thread's leanings, no confidence score):

- **The owner's claim lapses 30 s after the pause itself**, no setting. From then the
  pause is anyone's (owner `None`), so a walked-away player or a dead battery cannot
  strand the others. The claim also lapses **at once when the owner's device is gone**:
  `pause::present_seats` asks the same `Assignment::drives` the seat turns to the AI on
  (`split_screen::follow_devices` runs only in a ticking arm, so it cannot be waited
  for). In a multi-window race each window's first seat counts as present whichever window
  the keyboard is at ([multi-window.md](multi-window.md), "Keyboards are seats"), and a
  click on a window is that window's first seat's Start.
- **A line under the pause** says who and for how long: `PLAYER 2 PAUSED - ANYONE CAN
  RESUME IN 0:25`, then `PLAYER 2 PAUSED - ANYONE CAN RESUME` (or `PAUSED - ANYONE CAN
  RESUME` for a focus-loss pause), on a dark band at the bottom of every window that holds a seat, in a race
  with more than one person only (`OAG_PAUSE_*` in the strings files; French is under
  `[untranslated]`).
- **A resume counts down `3`, `2`, `1`, `GO`** for 3 s (`pause::RESUME_SECONDS`, the 180
  ticks the original leaves between `ready` and `go`) before the race moves, in a race
  with more than one person. The race stays frozen through it: no tick runs and no input
  reaches the simulation, so the state hash does not move
  (`pause_resume_ground_truth`). Start during it pauses again and the presser owns the
  new pause (the 30 s runs from there); Circle and a click do nothing through it; a window
  that loses focus during it gives way to an unowned pause. A resume while the race is
  still counting down its own start (`thrust_gated`, or the flyby) is immediate, so two
  countdowns never overlap. **Multiplayer only (decision 2026-10-14):** a
  single-player resume stays instant, with no countdown.
- **The countdown's art is the title's own**: Pulse's `Cockpit_321GO.vex` overlay, played
  on its own clock started 0.6 s in so that its `GO` (lit from 3.6 s, the texel-grid
  derivation in [`start-gantry.md`](start-gantry.md)) lands as the 3 s run out, drawn once
  per view of a split and over the gantry circuits too (a gantry stands at the start line,
  not where the race was paused); `GO` stays 1.5 s after the race moves. The start voice's
  `ready` is raised as the countdown starts and `go` as it ends, on titles that voice their
  start (`SimRace::raise_start_cue`; Pulse only).
- **Where a title authors no countdown art, the count is text in its own `HUD` face**
  (2026-10-14, **chosen, not measured**; the original has no resume countdown at all).
  Pure's HUD authors `Ready_GO.vex` (its start's rings) and no `Cockpit321Go` widget, HD's `hud_ready_go.xml` is
  disabled (`aMode3D`), and 2048's and Omega's HUD layouts carry no `Cockpit321Go` widget
  either (the loader finds none; 2048's `321Go_2048.vex` is not screen-space art this build
  places), so those four draw `3`, `2`, `1` a second
  apart and then `GO` (`pause::Count`), per view, in the face the title's HUD values use
  (`HudArt::hud_font_role`). Which of art and text a title gets is data:
  `oag_title::hud::HudArt::resume_countdown` (`Authored` on Pulse, both pressings share
  `ART`; `Text` on the other four), not a `title.name` test. A title marked `Authored`
  whose model did not load draws nothing and says so in the loader report, never a font
  stand-in. `GO` is a string (`OAG_COUNTDOWN_GO`: `GO`, `LOS`, `VAI`; French is under
  `[untranslated]` and shows the English, as the pause line does now too: it used to
  show the raw string id for any untranslated id). The text goes into the HUD's own
  `Frame` (`hud_views::countdown_frame`, one `Span` per view so each view's scissor
  keeps its digit), because a second pass in the same encoder would be overwritten by the
  HUD's `write_buffer`. Its height is `COUNTDOWN_HEIGHT` (30% of the HUD grid fitted into
  the view, so about 13 to 18% of the view's height for a digit). The glyph census
  (`resume_countdown_ground_truth`): `3`, `2`, `1` and `GO` are all in the loaded `HUD`
  face of Pure, HD, 2048 and Omega (an absent glyph draws nothing, silently). 2048 and
  Omega share the path and the test: **ported** (both ran, 2048 also on screen; Omega on
  screen for the `3` only).
- **Placement** (chosen): a view of a split shows the count `pause::SPLIT_ANCHOR_Y` (30%)
  of the way down it, centred across it; a screen of one view keeps the title's own place
  for text at 63% (`pause::anchor_y`). Pulse's art takes the split anchor in a split, at the
  original's size fitted into the view with a single scale on both axes. On one view it is
  drawn where its layout puts it, 37% down, at the original's size
  ([start-gantry.md](start-gantry.md#wipeout-pulse-the-hud-countdown), 2026-12-11).
- **Its size changed 2026-12-11**: the art is projected through the original's pass, so it has
  the start's size, 16% of the view's height. That is about 1.66 times the earlier split drawing
  (131 x 66 px against 79 x 40 in a 1440 x 408 view), and the split's extra scale is gone.
- **The original resumes at once** (PPSSPP v1.20.4, `pulse-psp-usa.chd`, 2026-12-11: a Zone race
  in zone 8, START then CONTINUE, 12 frames over 4 s): no countdown widget at any of them. Zone is
  the mode that shows the start's art in chase view, so there is no original size to match here.
- **A click on a paused race is slot 0's Start**, through the same owner rule, so a mouse
  cannot lift player 2's pause inside their 30 s. The whole window is the target: there is
  no resume row, since the pause draws no menu.

**The assignment** is `oag_input::pad::Assignment`, generic over the pad's id so
the rules are unit-testable (`gilrs::GamepadId` has no public constructor):

- `Seating::Merged` is the default and the old behaviour exactly: every pad and
  the keyboard drive slot 0, a pad with no entry of its own too.
- `Assignment::seated(n)` is a split screen of `n` people. The keyboard drives
  slot 0. A pad nobody assigned takes the lowest of slots `0..n` no other pad
  holds, in the order the backend lists them, so the first pad shares slot 0 with
  the keyboard and the next pads take slots 1, 2, and so on.
- It runs on every poll (`Assignment::reconcile`), not on connect events: a pad
  plugged in mid-race takes the lowest free slot, and a pad that went away frees
  its slot, whose craft then flies on an empty input.
- **A pad past `n`, with no slot free, drives nothing.** Merging it into slot 0
  would put two people on one craft.
- **A local slot with no device on it is flown by the grid's driver** (chosen, not
  measured; `split_screen::follow_devices`, once a tick in the windowed session). A
  race ends when every person-flown slot has finished, so a slot nobody can steer -
  a pad unplugged mid-race, or `--players 4` on a machine with one pad - would hold
  the end-of-race screens for ever. The slot goes back to `Controller::Ai` and returns
  to `Local` when a pad takes it again; remote slots are never touched. It writes
  `World::controllers` from outside the tick, so a replay or a network client would
  have to carry it as an input (open). Headless captures never run it.
- **A keyboard that did not join still drives slot 0**, merged with that seat's
  pad: it has to reach the pause key and the menus. A keyboard that did join holds
  its seat, so no pad that connects later takes it.
- **A pad plugged in when the join screen seats its players, and not joined, is
  benched** until it disconnects (`Assignment::bench`): a pad on the desk does
  not take a seat the instant the race starts.
- `--players N` seats the default way (`Controls::seat_default`). Leaving a split
  race for the menus merges again (`Controls::merge_devices`), so any device
  drives the one menu cursor; a race parked behind the pause menu keeps its
  seats.

**The join screen** is LOCAL MULTIPLAYER's first step (the entry is the MULTIPLAYER row; see
"Where the entry is, per title"). `oag_input::lobby::Lobby` is the model:

| Device | Press | Does |
| --- | --- | --- |
| no seat | confirm (cross) or start | takes the next seat |
| seated | back (circle) | gives its seat up, the later seats move down |
| no seat | back (circle) | leaves the screen |
| seated | start | begins, with the seated count (two at least) |

Seat `i` flies slot `i`, so the seated slots are always `0..count`. A pad that
disconnects while the screen is open loses its seat. The keyboard, the mouse and
touch are one device (a click arrives as a keyboard tap): a click on the empty
row joins it, a click on a taken seat gives that seat up, START and BACK are
rows, and the secondary button backs out. Escape is the keyboard pressing back.
Per-device presses come from the backend's own press events for pads
(`Pad::take_presses`, so a press shorter than a tick counts and two pads are told
apart before either has a slot) and from the keyboard's newly pressed bits
(`Controls::device_presses`).

### Where the entry is, per title (2026-10-14, `mp-menu-flow`)

**One entry on every title: a MULTIPLAYER row on the main menu** (**chosen, not measured**, the
plan of 2026-10-14). It replaces every per-title split entry this section used to
describe: Pulse's and Pure's two borrowed SPLIT SCREEN VERTICAL and HORIZONTAL rows, the
generic SPLIT SCREEN row of the built-in extras, and the `NUMBER OF PLAYERS` and `SPLIT SCREEN`
rows HD and Omega authored on the race box and 2048 borrowed (all gone from the RACE page;
`race.players` and `race.split_cut` are no settings any more and an old profile that holds them
loads and ignores them).

| Title | The row | Words | Authored by the original? |
| --- | --- | --- | --- |
| Pulse (both pressings) | between RACEBOX/REMIX and OPTIONS, where the PSP's `FE_MP` stands (`Title::main_menu`, `OriginalRow::builds`) | `MULTIPLAYER & SHARING`, line `Race online or over Ad Hoc, and share data`: the PSP disc's own `FE_MP` and `FE_HELP_MP`, the help line read from the disc by its id with the PSP's English as the fallback (`oag_title::MainMenu::multiplayer`; `the_multiplayer_rows_words_are_the_psp_discs_own`; the PS2 disc marks `FE_HELP_MP` `Not Used`, so its boot shows the fallback) | **PSP: yes**, an online and ad-hoc flow (`Multiplayer_Definition.xml`: `Create Single Race`, `Create Tournament`, `Create Time Trial`, `Join Game`) that this build does not have; the page behind our row has LAN (HOST GAME and JOIN GAME, `docs/networking/README.md`) and ONLINE (the lobby flow of `docs/networking/online-lobby.md`) for it. **PS2: no such row**, it authors `FE_RACE_CAM_SS`/`_SSH` instead (`pulses_ps2_main_menu_has_split_rows_that_multiplayer_replaces`); the PSP's design serves both (the rule: Pulse's invented parts are shared) |
| Pure | right after `Single Player`, where its `Multiplayer` row stands | `MULTIPLAYER` (the disc's word is ours too) | **Yes**, a row (`docs/ui/menus-original.md`) |
| HD, Omega | right after RACEBOX, from the built-in extras (`assets/mods/oag-extras/menu.toml`, `only_if_missing`); their `FE_ONLINE` tab builds nothing, so the strip keeps its five tabs | `MULTIPLAYER`, ours | `FE_ONLINE` is the online tab; local split was a race-box pair (`NumberOfPlayers`, `SplitScreen`, read from `racebox_definition.xml`, **checked, no longer used**: the head count is the join screen's and the cut the layout screen's) |
| 2048 | a third tile under RACEBOX and REMIX on `GameModeChoice` (`Launch::Multiplayer`, `EXTRA_TILES[2]`, `(16, 342)`, **chosen**) | `MULTIPLAYER`, ours | Not authored; **checked against Omega**, which shares the extras row: **ported**, same page and flow |

HD's padlock beside `NumberOfPlayers` was a trial-build lock ([racebox-padlocks.md](../ghidra/functions/ps3-hdfury-eu/racebox-padlocks.md), confidence 72);
with the rows gone it matters nowhere here.

**The flow** (`oag_game::main::session::multiplayer`):

1. **MULTIPLAYER page** (`assets/ui/menu.toml`): `LOCAL MULTIPLAYER`, `LAN` (its own page) and
   `ONLINE` (connects to a lobby and opens the ONLINE page, `session::online`; it was an inert
   `Coming later` row until 2026-10-16).
2. **Join** (`session::join`): each device presses to take a seat, **confirm or START** (HD's
   `FE_GUEST_JOIN`, "PLAYER 2 PRESS START TO JOIN", asks for START; on Omega the same id says
   OPTIONS, which is a pad's Start). A seated device's START begins, and **START needs two
   people** (the row dims at one). Seat 2's empty row says the title's own `FE_GUEST_JOIN` line
   on HD and Omega (`oag_ui_screens::join::Labels::guest`, the line the disc's string table
   authors, upper-cased as the title shows it; ground truth `hd_and_omega_say_their_own_join_line_for_the_second_seat`; HD's
   served language table (`DATA02`'s copy) lacks the two ids that its `DATA05` and `DATA06` copies carry, so
   `oag_ui::language::load::overlay_second_seat` fills `FE_GUEST_JOIN` and `FE_GUEST_LEAVE` alone from another archive's copy), the
   generic `PLAYER 2 - PRESS A BUTTON` elsewhere and for every later seat.
   **Devices seated earlier this session are seated again** where still connected
   (`Session::mp_devices`, memory only: a restart joins again), so a second round is OK, OK.
3. **A row per keyboard** where the platform tells keyboards apart (X11 and Windows send a raw
   key event naming the physical keyboard, `Controls::lobby_key` from `Session::device_key`): a
   second keyboard takes a seat of its own, `lobby::Device::Keys(KeyboardId)`, named `KEYBOARD
   2` on the join screen, and the seated keyboards fly their seats from the first tick of
   the race (`Controls::sync_device_keys`, `Assignment::claim_keyboard_device`). One keypress is one device: a raw event
   comes ahead of the window's (measured on X11, assumed on Windows), and from the first raw
   event on the window's own key presses are not the keyboard's (`window_pressed`), so a
   keyboard cannot take two seats; a click or a touch is still the anonymous
   `Device::Keyboard`, and once keyboards are told apart a click on the empty seat seats nobody (a mouse is
   not a keyboard). **Wayland and macOS name no keyboard** and every keyboard is the one anonymous
   device there; a Wayland compositor with a seat per window seats its second keyboard by a press in
   that window after the layout screen (`multi-window.md`, "Who sits where"), which a join *row*
   cannot do because the windows only open then. Tested over stand-in ids
   (`a_raw_keypress_is_one_device_and_its_window_event_is_not_another`,
   `seated_keyboards_fly_their_seats_from_the_first_tick`,
   `two_physical_keyboards_take_two_seats_bound_to_their_devices`); a real second X11 keyboard
   is not available on an Xvfb (one XTEST keyboard), so the live proof of the raw path is `keyboard-seats`'s on sway's Xwayland.
4. **Layout** (`session::window_layout`): windows, monitor, cut, fullscreen, remembered on
   disk (`[race] window_seats`). Skipped where the platform opens no windows (web, phones): the cut
   is then the first window of the remembered layout, else horizontal
   (`Session::remembered_cut`), the one place a cut is not chosen.
5. **Seat assignment** (`session::seat_assign`, `mp-seat-assign`, 2026-10-14): after the layout, when it has
   two or more views in all (several windows, or one window holding a split), each person moves their own marker onto the pane they want (a pane holds one person;
   moving onto a held one swaps), remembered on disk by device. It decides who sits in which pane
   (`Session::pane_people`, `split_screen::deal_windows`); the grid order stays the join order. Skipped only for a
   layout with a single view; one window dealt by `pane_people` is a one-window `deal_windows`
   (`split_screen::deals_the_panes`). See `multi-window.md`, "The seat assignment screen".
6. **Race settings**: the RACE page pushed over the MULTIPLAYER page (BACK from it lands
   there and ends the flow, dropping the lobby; `Session::sync_multiplayer`), remembered as
   ever. **The mode row marks a mode that takes fewer people than are seated** (`oag_ui::menu::cap_modes`,
   `Mode::max_people`: Head to Head, two craft; `OAG_MP_MODE_CAPPED`, "For 2 people at most"): dimmed with the reason, still
   steppable. Head to Head is in `Mode::ALL` since 2026-10-14 (`h2h-port-titles`), so the row is marked with three seated.
7. **Track Select**, then Ship Select per seat, then the race (`session::picker`, unchanged).
   Backing out of Track Select lands on the RACE page with the seats kept.

**Quick paths.** **Race again** from the end screen skips 2 to 5 as it always did: the devices
stay seated and the windows open (`seat_the_windows`). **RETURN TO MENU** after a multiplayer race
(not the campaign's) opens the menus on the RACE page of the flow with the same people seated
(`Session::reenter_multiplayer`, **chosen, not measured**: the disc's redirect lands on the main menu and this
is the one place that is changed): change the track and race again is one START. Leaving
through BACK ends the flow. A fresh entry from the main menu pre-fills every step.

**Where the original's pages differ and this build's RACE page stands in** (carried from the
2026-10-13 entry): the PS2's `Split ScreenV`/`H` rows are mode, class, weapons, difficulty and
eliminations, which MODE, SPEED CLASS, WEAPONS, AI DIFFICULTY and KILLS match. Its `Mode`
list is `Arcade`, `Tournament`, `Head2Head` (Head2Head greys WEAPONS to `OFF` and AI DIFFICULTY,
seen live 2026-10-14); ours is this build's race modes, so Tournament is missing and Head to
Head arrives with `h2h-port-titles`. Time Trial, Speed Lap and Zone stay reachable as split races (a split
fields opponents whatever the mode). `GSDisableEntriesBitField` is not applied. The PS2's
`TournamentLoad` "Abandon tournament progress" dialog is not on this path (progress saves by itself).

**Walked** (2026-10-14, windowed on an own Xvfb with software Vulkan, `scripts/uinput-pads.py`
with three pads and `xdotool` for the keyboard, member `mp-menu-flow`): **every title through the page and the join
screen**, and **Pulse PSP EU, PS2 Pulse EU, Pure EU and Omega through the flow to a two-view race frame** (HD to
`Ship Select - Player 1` and the load screen, its picker is Omega's; 2048 stopped at the join screen: its race has no
Ship Select to walk).

- **Pulse PSP EU, the whole flow**: main menu (`MULTIPLAYER & SHARING` between REMIX and OPTIONS, its authored help under
  it), the page (LOCAL, LAN and ONLINE then still dimmed), join (pad a and pad b, START of pad c joins
  a third and its circle gives the seat up), layout, RACE page, MODE changed to Single Race, Track Select, the shared
  two-person Ship Select, a two-view race. The pause's circle left it for the menus, and **a second round
  came up with both pads already seated, the layout and the Single Race mode remembered**. A race flown by `--autopilot`
  ended in the results and the end menu: **RACE AGAIN** raced the same two views (no join, no layout), **RETURN TO
  MENUS** came up on the RACE page and START went to the two-seat Ship Select (the lobby survived the page).
- **PS2 Pulse EU**: the keyboard joined seat 1 and a pad seat 2, START, layout, RACE page, Track Select, the shared
  Ship Select: the keyboard seat's `X` set its side `READY`, the pad's cross the other, then a two-view race. (That binary had no
  log line for the raw path, so which keyboard path it was is not recorded; Pure's walk below is the proof of the raw one.)
- **Pure EU, keyboard and pad: the raw-key path, live**: with the log line in (`keyboards: a raw key event names the
  keyboard, so the join screen tells keyboards apart`, so **raw key events do reach the game on an Xvfb**), the keyboard
  joined seat 1 and a pad seat 2, START, layout, RACE page, Track Select, and the one-per-seat Ship Select:
  **`X` on the keyboard confirmed `Team Selection - Player 1` (a `Keys` seat reading its own raw presses through the
  picker) and the pad's cross `Player 2`**, then a two-view race.
- **Omega, two pads**: join (`PLAYER 2 PRESS OPTIONS TO JOIN` before the second pad), layout, RACE page, Track Select,
  `Ship Select - Player 1` and `- Player 2`, a two-view race with the HD-shaped HUD.
- **A Time Trial of two or more people** fields the people only and runs Pulse PSP's Multiplayer Time Trial rules
  (craft pass through each other): [mp-time-trial.md](../ghidra/functions/psp-pulse-usa/mp-time-trial.md#the-port).
- **Not walked**: a real second X11 keyboard (a plain Xvfb has one XTEST keyboard), Wayland, a real integrated GPU,
  a layout of two windows through to a race from the menus (the layout screen's own walk is `multi-window.md`'s), the
  LAN and ONLINE rows by click or touch (they go through the menus' one `activate`), a Head to Head cap on screen, HD's
  race frame and a 2048 race from the menus.
- Found by walking: **2048's `MULTIPLAYER` word was clipped by its 122-unit tile** (fixed: a word wider than the box is
  drawn smaller, `touch::CAPITAL_WIDTH`, chosen, not measured); HD's language table lacked the join line (the overlay in step 2).

### Integrated GPUs

No GPU class is gated: a split is offered for every title on every adapter, and the MULTIPLAYER
row is on every title's main page. (The 2026-10-13 rule that withheld HD, 2048 and Omega on an
integrated GPU was removed 2026-10-14.)

A split screen writes **no result and no ghost** (`records.toml` and the ghost
store are for the one person the result is about), and it **fields opponents
whatever the mode** (a Time Trial of several people being the one exception: it fields the
people only, with craft that pass through each other, [mp-time-trial.md](../ghidra/functions/psp-pulse-usa/mp-time-trial.md#the-port)),
so Time Trial, Speed Lap and Zone are reachable as split races from the menus. Restarting a race from the 2048 end-of-race screen, which skips the
menus, keeps the split.

The join screen's START goes on to the window layout and the RACE page (LOCAL MULTIPLAYER's flow above), whose START opens
Track Select and Ship Select; backing out of Track Select lands on the RACE page and the flow
ends when the menu leaves that page. **Each seat picks its
own craft** - see [Ship Select per seat](#ship-select-per-seat). The race build
drains it (`split_screen::seat`): slots `0..count` become local, the screen is
cut into `count` views and each device goes on the slot it joined. One seat, or
none, is an ordinary race and changes nothing. A split race fields opponents
whatever the mode, as `--players` does, because a split of one craft is one view.

On a desktop build the screen's START opens the **window layout screen** first (how many OS windows the people are dealt across, [multi-window.md](multi-window.md#the-layout-screen)); one window is the split screen below, as ever. `--menu-page join[:N]` draws the screen with `N` seats taken (the keyboard first,
then pads named `GAMEPAD n`), off the same labels and string table as the live one.
Verified on Pulse (EU): the row between REMIX and OPTIONS, the screen empty, with
one seat and with three, START opening Track Select, and Escape from Track Select
back on the main menu.

**What is checked.** `crates/game/tests/pad_join_end_to_end.rs` runs the real
`Controls` -> `Race::tick` path with the keyboard assigned to slot 1: slot 1's
craft turns and slot 0's does not, and the same key on slot 0 does the reverse.
A pad reading on slot 1 reaching slot 1's snapshot, and the lobby's and the
assignment's rules, are `oag-input`'s unit tests. The session wiring (the
`seat_for_launch` call in the race build, the merge on returning to the menus, the
lobby dropping on Track Select's back, the front end's seat picks reaching
`Options::seat_picks`) has no test of its own: it was **walked live on 2026-10-13**
with two virtual pads (`scripts/uinput-pads.py`, below) on PSP and PS2 Pulse EU in an
Xvfb, through the join screen, Track Select, each Ship Select and a race, and a
change that dropped the `launch_from_settings` copy of the picks would fail no test.
The walk, to repeat it: start an Xvfb, `oag-game data/images/pulse-psp-eu.chd
--no-audio` windowed under the member-rules env prefix, and drive the pads with
`uv run --with evdev python3 scripts/uinput-pads.py < fifo` (commands in its
docstring): `a press cross`, `b press cross` at the join screen, `a press start`, and
on.

## Ship Select per seat

Track Select is one pick, any device. Ship Select then belongs to the seats, each
driven by its own device alone (`session::picker::seat::input` reads the seat's
device out of `Controls::device_presses`, so two pads pressing at once never move
each other's pick):

- **PS2 Pulse, two seats: the disc's own page.** `Team SelectionSplit` authors both
  players' Ship Selects on one page, top and bottom; both lists move at once and a
  confirm holds a seat (its arrows and counter grey) until the other confirms too. What cross and Back
  do to a hold follows the button Back is on ([selection-screens.md](../ui/selection-screens.md#a-confirmed-half)).
  Read, drawn and pointed by the same code as the single-player screen
  (`oag_ui_screens::picker::split`). Evidence and the widget inventory:
  [selection-screens.md](../ui/selection-screens.md#the-split-screens-team-selection-2026-10-13).
- **Everywhere else, and any count above two: one screen per seat, in seat order**,
  the order HD authors (`Team Selection Player 1`, then `Player 2`); the first seat's Back also leaves a
  later seat's screen, as HD's and Omega's do (measured,
  [selection-screens.md](../ui/selection-screens.md#hds-and-omegas-split-ship-select-measured-2026-12-01)). Titled
  `FE_SHIPSEL_P<n>` where the source's string table has it, `SHIP SELECT - PLAYER <n>`
  otherwise. **Chosen, not measured.**

A seat's pick (team, variant, skin) never touches `settings.race`, which is the first
player's and persists: seat 0 writes the settings as it always did, the others go to
`oag_raceplay::Options::seat_picks` (`SeatPick`), so the 2048 end-of-race restart keeps
them. The race build gives slot `i + 1` its seat's team and paint
(`load::roster::apply_seat_picks`, `oag_livery::load`'s per-slot `Paint`) and moves the
opponent that would have flown the same team onto a team a person left, so the opponents
keep every other team once; two people may take the same team (**chosen**). A seat's
handling is its team's own (`opponent_handling[slot]`), not slot 0's. `--seat-team
TEAM[@LIVERY][:SKIN]` (repeatable) is the headless way to set them; `@LIVERY` is HD's and
Omega's skin folder (`docs/formats/race-setup.md`, "HD-era model unlocks").

Verified live on PS2 and PSP Pulse EU in an Xvfb with two virtual pads
(`scripts/uinput-pads.py`): each pad moved only its own list, a confirm held and a held
seat ignored the other pad, back on the second seat while the first held took both to
Track Select with the hold dropped, the mouse clicked a half's arrows and craft and its
wheel stepped the half it was over. The race that followed showed the pad-picked
Qirex and EG-X on PSP (live, both views); the PS2 pair's AG Systems is the headless
`--players 2 --team Qirex --seat-team AG_Systems` race (the live PS2 frame cut it off
at the view's edge). Both seats confirming launches at once, so a "both done" still
does not exist: the race frames are that evidence.

## Where the people start on the grid (measured on two originals, 2026-10-13)

**Two people start on the last two rows: person 1 on the back row (slot 8), person 2 on the row
before it (slot 7), the six opponents ahead on slots 1 to 6.** Before this the second person got an
opponent's place at the *front* of the grid and the first the back (reported from play).
Confidence **85**, decompile of two binaries that agree (decompile only; no two-pad run on an
emulator yet): PS2 Pulse `FUN_0012ad78`/`FUN_0012b880` and HD/Fury's `SPArcade` race manager
`FUN_00061770` each spawn the AI on racers `0..N-3`, person 1 on racer and slot `N-1`, person 2 on
`N-2`, where slot `N-1` is the back row (`docs/ghidra/functions/ps3-hdfury-eu/grid-local-players.md`,
`docs/ghidra/functions/ps2-pulse-eu/grid-local-players.md`). The field stays eight craft.

- **Pulse PSP and Pure** have no local split in the original and take PS2 Pulse's rule; **Omega and
  2048** take HD's (both ship the same `SPArcade_RaceManager`, found by string, **checked, applies,
  not decompiled**). All five are the same code path in ours: `oag_gameplay::rank_from_back`, fed
  `Setup::people` (`Options::people`, the seats across every window; `Options::views` only when it is `0`).
- **Three to eight people are chosen, not measured**: the originals ship two. The law is continued
  - person `k` on the `k`-th row from the back - and the opponents keep their own order ahead.
- **One person is untouched**: ship 0 at the back and ship `s` on the row `8 - s`, bit for bit
  (`race_ground_truth::a_lone_craft_gets_round_the_circuits_it_is_known_to_get_round`, all twelve
  clean before and after; no golden changed).
- A craft keeps its own pilot and driver seed when it changes row, so nobody's character moves.
  The laws that key on the grid *row* follow the new row: the original AI's `8 - grid` formation slot
  and `GridPlace<N>` start stats take `rank_from_back` (`RaceSim::use_original_ai`, campaign only, so one
  person there today), and the `pilots on the grid` log line lists the rows.
- If the head count at launch is higher than the devices that turn up (an unplugged pad), the rows are still the people's and the vacant ones are flown by
  the grid's driver (`follow_devices`).

Tests: `oag-gameplay` `spawn::grid_tests` (the rank law, a permutation at every head count),
`oag-raceplay` `tests::people_grid` (the order, the same eight places at every head count, each person
on an opponent's former row), `oag-game` `split_grid_ground_truth` (Pulse PSP, Pulse PS2, Pure PSP,
HD and Omega, one and two people; 2048 is not tested: its only source here is a PFS-encrypted `.pkg` that
cannot be read in place, plus a DLC `.vpk` with no base game).

## Open

- **A boosting view's HUD is doubled and its speed bar saturated**, in a split as in a single race:
  the original's boost smear and glow stamp
  ([hud-boost-smear.md](../ghidra/functions/psp-pulse-usa/hud-boost-smear.md)), not a split fault.
  Checked 2026-12-23 (EU PSP disc, `--race --players 2 --autopilot`, tick 600): a single race at
  the same boost phase smears the same way, and a view given no boost phase is sharp beside a
  boosting one. 3D draws it the same way in both eyes.
- **A launch must set `race::Options::views`** (the CLI's `--players` does, in
  `prepare.rs`) for any race that will call `split_screen::apply(.., 2)`: without it
  HD reads no authored layout and the reticle projects into the full screen.
- ~~**HD draws only the last view's scene** in a `--screenshot` of `--players 2` or
  `4` (the earlier views are black).~~ **Fixed by the once-over-the-area post chain
  (see "Drawing")**; seen again 2026-10-13 (`split-render-cost`): HD at two and four
  views, tick 300 and 1200, draws every view.
- HD's Wo3 and 2097 skins and its Zone layout are shipped and not wired (and the Wo3 and
  2097 `vert_` copies with them). 2048's authored two-view HUD is **checked, differs** (1920x1080
  files in a 960x544 HUD space, needs scaling first); `SplitHud_2048.toml` draws in its place.
  Omega's other cases draw the scaled whole-screen layout.
- The split-HUD files were looked at in Single Race at every count, and in Zone and
  the Eliminator at four views on Pulse and Zone at four on HD; Time Trial and the
  Eliminator on Pure and HD, and every mode at five to eight views other than Single
  Race, were checked by name against the layouts (`the_shipped_split_files_name_only_widgets_their_titles_author`)
  and not by eye. The PS2 pressing draws its text smaller against its bars than the
  PSP does (that is how its whole-screen HUD is authored here, one file serves both),
  so its split HUD reads smaller; a per-platform scale is open.
  **PS2 Pulse's split HUD sat too high (found and fixed 2026-10-13, `split-hud-vertical`):**
  its 640x448 grid is shown 16:9, so a grid unit is 2.0 pixels wide and 1.607 tall, and
  `oag_game::hud_views` converted pixels to grid units with the width's number for both
  axes, which made a view 20% short in grid rows: every bottom-anchored group floated at
  about 76% of the view (the speed and shield bars ended at y 275 of a 360-pixel row, and at
  545 of a 720-pixel column). `grid_of` now returns a number per axis and `grid_rect`,
  `place_into` and `scissor_rect` use each axis' own; a grid shown as itself (PSP, HD, 2048,
  Omega) takes one number for both, so those are byte-identical. Only PS2 Pulse's split frames
  moved (not its single view, which never goes through these).
- **Pure's weapon grid clipped in every horizontal rule, and Pulse's kill column on the bars
  (found by `split-hud-vertical`, fixed 2026-10-14, `split-hud-fixes`; chosen, not measured, both
  are `SplitHud_*.toml` data, no title branch).**
  *Pure*: the grid is a model and the loader pins a model by its centre, so `bottom` at `-0.04`
  left the lower half of it below the view in `strip` (two rows, the top of three), `landscape`
  (four views), `square` and `portrait` (seven and eight): scissored off, seen in every
  split of two to eight views. It is about 39 units tall on the 272-unit screen (read off a
  render: 67 pixels at scale 1.3 in a 358-pixel row), so a view shows it `39 * scale *
  min(width / height / 1.765, 1) / 272` of its height. Each rule's offset is now half that at
  the widest view the rule answers, plus the 0.04 the corner groups keep from the edge:
  `strip` -0.135, `landscape` -0.115, `square` -0.11, `portrait` -0.1 (and `tall`'s -0.1,
  unchanged, clears a column at 21:9's 1.19; from 1.4 up the `tall-wide` rule below raises it
  to `-0.14`, which a 32:9 column, 1.78, needed).
  *Pulse*: in a row the kill column (title and eight lines) is 0.61 of the view's height at
  scale 1.0, centred at the right edge it ran across the bars (about 0.2 tall at the bottom
  right), and in four views it touched them. `strip` and `landscape` now hang the column from
  the top right corner (`KillsText`, `PosTag*` at `top-right`, offset y 0.04) at scale 1.0
  and 0.95, ending 0.07 (rows) to 0.14 (four views) of the view above the bars; `HeadToHeadBar` is its own
  group again at the old place and scale, so that row did not move (no frame has drawn it).
  Pulse's Eliminator draws no place readout in a row, so the top-right corner is free. The
  Eliminator's column cannot be both whole and large in a row; the original's own split
  screen has not been read, so what it does is unknown. Looked at on PSP and PS2 Pulse
  (Eliminator, 2 to 5 views) and Pure (Single Race, `--give rocket`, 2 to 8 views),
  1280x720 at ticks 300 and 1200; `crates/hud/tests/split_hud_schema.rs` holds the arithmetic
  (`pures_every_rule_raises_the_weapon_grid_clear_of_the_bottom_edge`,
  `pulses_kill_column_stops_above_the_bars_in_a_row`). A one-view race, a vertical pair, HD,
  2048 and Omega are byte-identical (their files and the `tall` rules were not touched).
- ~~**Open from `split-hud-vertical`**: the weapon grid of Pure still hangs partly below a
  horizontal two-view row (and the lower rows of seven and eight views), the same defect the
  `tall` rule fixes for columns; the strip's kill column on Pulse overlaps the speed and
  shield bars at the right edge (a row is too short for eight lines and the bars)~~ **Both
  done, 2026-10-14 (`split-hud-fixes`), above, and Pure's grid on a 32:9 column too
  (`pure-tall-32x9`, the `tall-wide` rule).** Still open from `split-hud-vertical`: Zone's own
  pale text (`speed class`, `zone`, `lap`) is hard to read over its white and cyan scenery in
  both cuts and on the whole screen alike, which is the title's colour and not placement;
  Omega's Zone vertical variant (`Zone_HUDvert`) and Omega's non-authored cases are unwired;
  nobody has seen the columns on a real display. HD's Eliminator
  column, lap times and Zone ladder are placed by name and have not been judged on a
  real display. Per-person records (messages are per view now), and a lock that
  gates another person's fire.
- ~~HD's front end shows no SPLIT SCREEN row, so its authored one-after-the-other Ship
  Select is unreachable by menu there.~~ **It always had one** (the `oag-extras` row,
  revealed under RACEBOX); walked 2026-10-13, join to `Ship Select - Player 2`. 
  **Done, 2026-10-13 (`hd-authored-split-setup`, then `split-entry-mirror-hd` for Omega and 2048)**: HD's authored `NumberOfPlayers` and
  `SplitScreen` rows are wired (see "Where the entry is, per title") and the vertical cut
  exists. Open from it: the authored row draws `FE_OFF` when the cut cannot be focused (this
  build greys the row and keeps the stored cut); the join screen's hint line on HD and Omega
  is small (0.6 of the row scale, under the rows); the vertical cut is HD's alone, since no
  other title authors a choice (`--split-cut` reaches every title and Pulse, Pure, Omega and
  2048 draw their scaled or file layouts in the columns, not judged by eye).
- ~~**Omega's Ship Select screen is bare**~~ **Done, 2026-10-14 (`omega-ship-select`)**: open model cells, each model's ratings
  and the craft, for one person and each seat of a split (walked, join to a two-view race). Open from it: ~~the five
  2048-era teams are not offered~~ (offered since `omega-2048-era-teams`) and the craft's pose is
  HD's (the statistics bars' two halves coincided until 2026-10-14, `omega-colour-template`: Omega's boot copies `WOHD_Colours` over `HD_Colours`, so `HD_Grey` is `0xFF010001` and the fill shows) (see [omega-status.md](../formats/omega-status.md#ship-select-2026-10-14-omega-ship-select)).
- **2048's seats pick no ship either**, for a different reason: it authors no per-player pair.
- A seat past the second on the PS2 (the authored page holds two) and every other
  title take Ship Select in turn; a third and later seat's pick is the same
  machinery, but only two seats were walked live.
- A team of a variant family on HD (`Feisar_c1`) is compared by exact id when a seat's
  pick is moved out of the opponents' draw, so a seat on `X_c1` can still face an
  `X` that `follow_player` then moves onto the player's variant.
- Replays: the game does not record one yet (`Race::start_recording` is called only by
  tests), but when it does, the header carries slot 0's `team` alone, so a split race's
  seat picks would not be in it and playback would desync.
- Stick navigation on a seat's screen: a seat reads its device's pressed buttons
  (the d-pad, the keys), as the join screen does, so a pad with only a stick
  cannot move a pick.
- Two real pads: the assignment is unit-tested over stand-in ids and the keyboard
  path runs end to end, but no second pad has been plugged in.
- Per-team camera rigs, ~~per-view bloom (an origin in `oag_post::bloom`)~~ **done, rule 4**, motion blur
  ~~under a split~~ **done, rule 3**, ~~the temporal upscaler under a split~~ **done, "Per-view FSR 3"**, and a check of HD's and
  Omega's chains.
- ~~The results scoreboard and the end-race flow still key on slot 0 and end every
  view when slot 0 finishes.~~ **Done, 2026-10-13**: see "The end of the race", with
  `EndRace Results Split` and per-person rewards for two people on Pulse. Open from it:
  per-person records, a live walk with two real pads.
- Resolution holds its scale while split: the scene pass is not timed (timing one
  view of `N` would read as a cheap frame), so dynamic resolution gets no reading.
  The render bench does time every view (`Scene::render_viewports`' `view_timers`);
  it also shows resolution would not help a split here: the GPU is not the limit
  (see "Cost").
- ~~**Motion blur is not drawn per view**~~ **Done, 2026-10-15** (rule 3). **The temporal
  upscaler and camera jitter still are not**: they need a frame record, a jitter phase and a
  resolve per view (see rule 3). Open.
- ~~**HD's exposure is one for the whole picture**~~ **Done, 2026-10-15, `hd-exposure`** (rule 6,
  "Per-view exposure" under "Cost"): HD's and Omega's chains run per view with an adaptation per
  seat, and the glow stops at the cut. Open from it: the exposure itself only moves a view darker
  than an adapted luma of 0.15 on Talon's Junction (rule 6: the glow fade is what a Zone 4 split
  shows), the multi-window single-seat window re-seeds the lanes every frame, and the Deck reading.
- **CPU per view is mostly the driver now**: `encoder.finish` is about 220 us of a Pulse view's
  590 and about 280 us of an HD view's (see "Cost", 2026-10-15), more than half of it the texture
  bind-group switches. The scene uniform is one block per kind and view now, and the texture
  switches are binding arrays where the device has them (`bindless`, 2026-10-16: Pulse's second
  view's `finish` 208 to 124 us); open: the Deck's reading of that, and group-0 matrices packed into
  one write a view. The per-view
  state is split (prepare and record, "Cost"); threaded recording measured slower on the notebook
  and is opt-in. Open in the `split-screen-cpu` thread.
- ~~**The `mapped` shadow tier follows slot 0 only**~~ **Done, 2026-10-13**: each later
  view redraws the depth map fitted on its own craft (see "The shadow gather per tick,
  and the `mapped` map per view" under "Cost"). Open from it: the track is drawn whole
  into every one of those maps, 1 to 1.6 ms of iGPU time a view.
- `--players N > 1` **changes `RaceSim::state_hash`**, because `World::controllers`
  is hashed; the cameras, views and draw do not.
- Not a 2048 or Omega finding: the viewport and camera code is title-agnostic, but
  only Pulse's frames were looked at, so Pure, Pulse PS2, HD, 2048 and Omega are
  unchecked under a split.

## Split finish under an interleaved split (2026-11-04)

With `oag_gpu::split_finish` on (the default where every core reports the same capacity: the
Steam Deck, a desktop Zen; `OAG_SPLIT_FINISH=1` forces it), each view's scene pass is split
off the view's encoder and held for the frame's own submit. The interleaved loop in
`Scene::render_slots` submits each view as it is recorded, so what followed the scene pass in
the view (the sun flare, the glow's bright pass, the zoom, the timer resolve) went to the
queue ahead of the pass it reads, and the passes ran after every view's tail. A two-player
Pure race on Vineta K at the grid showed it: the first view's sun flare and the washed-out
glow around it were missing with `OAG_SPLIT_FINISH=1` and present with `=0`, on a binary built
before the flare's buffer change as well. The windowed run is the only place it shows (the
split frame opens only in the window's draw loop, never in `--screenshot`), with the screen
filter, motion blur, MSAA and reconstruction forced off so the post chain does not hide it.

`oag_gpu::split_finish::submit_with_closed` submits a view's buffer behind whatever the open
frame has split off so far, and the loop uses it. Test:
`tests::split_finish::a_split_drawn_in_an_open_frame_is_the_picture_it_is_without_one` draws
a blurred split with and without an open frame and compares each view's rows (red with the
plain `queue.submit`, green with the helper); `split_finish::tests` covers the helper's order.
The batched recordings (`Serial`, `Reversed`, `Threaded`, `Overlapped`) never call
`Scene::render`, so they split nothing.

**On the Steam Deck (2026-11-04).** Two-player Pure on Vineta K, vertical split, in a headless
gamescope. **The "800p" rows are a 1280x800 window drawn at 1920x1200**: the Deck profile's render
scale 150 applied there, while the 1080p and 4K rows pass `--render-scale 100` so the render size
is the window's. Compare arms within one size, never across sizes (the 1080p rows draw fewer
pixels than the "800p" ones). Settings: `vsync = "off"`, `frame_limit = "unlimited"`, `target_fps = "off"`, dist
build with znver2 in the Debian container, mean of the phase line after the first six seconds,
the Deck's lock held, arms interleaved, 4 rounds (3 for the modes). Frame-thread ms a frame
(`scene` / `submit` / `total`): before the fix, split finish on, 4.4 / 0.83 / 6.06 (the picture
was wrong); after the fix, split finish on, 6.3 / 0.47 / 7.65; after, `OAG_SPLIT_FINISH=0`,
6.1 / 0.45 / 7.40. So the fix costs 1.5 ms against the build with the bug, which skipped the
wait on the finishing thread, and 0.25 ms against no split at all: under an interleaved split
the finish is on the critical path again and the split gains nothing there. fps was 102.6 in every arm (something
other than this CPU time paces the frame), so these are CPU headroom numbers. The recording
modes, same setup, `total`: `serial` 7.40, `overlapped` 7.73, **`threaded` 6.94** (6.78 to 7.18),
against 7.65 for the interleaved default. `threaded` is the lead on this machine, the notebook
that measured it slower being a hybrid part (`split_record`); not made the default here.

Other sizes, same setup with `--render-scale 100` (2 rounds each, `total` ms; at 4K the frame
is GPU-bound, fps 28.5 and p99 38 ms in every arm, so only the CPU headroom differs). 1080p:
before the fix 5.69, after 7.47 (7.27 and 7.68), `OAG_SPLIT_FINISH=0` 7.20, `threaded` 7.33 (6.81
and 7.86, noisy). 4K: before 7.71, after 10.10, `OAG_SPLIT_FINISH=0` 10.10, `threaded` 9.52.
So the split finish costs 0.25 ms at 800p, 0.27 ms at 1080p and nothing at 4K under an
interleaved split, and `threaded` saves 0.6 to 0.7 ms at 800p and 4K. Pure only.

**Rerun at a true render size, and HD (2026-11-04).** The "800p" rows above drew at 1920x1200; these
rerun every size with `--render-scale 100` so the render is the window (1280x800, 1920x1080,
3840x2160), same Deck and setup, `--players 2 --split-cut vertical`, `total` ms and fps, mean of the
rounds. "Before" is the build ahead of the fix (wrong picture, finish overlapped across views: a CPU
upper bound only, its GPU order was wrong).

| Two-player | before the fix (ceiling) | fixed, interleaved | `OAG_SPLIT_FINISH=0` | threaded |
| --- | --- | --- | --- | --- |
| Pure 800p | 5.33 (178 fps) | 6.62 (146 fps) | 5.84 (165 fps) | 5.73 (168 fps) |
| Pure 1080p | 5.69 | 7.34 | 7.20 | 6.97 |
| HD Anulpha 800p | 10.40 (91 fps) | 12.83 (76.5 fps) | 12.25 (79.8 fps) | 11.56 (84.4 fps) |
| HD Anulpha 1080p | 11.93 | 14.91 | 14.50 | 13.59 |
| HD Anulpha 4K | 14.60 | 18.63 | 17.51 | 16.90 |

HD p99 ms (fixed / split finish off / threaded): 800p 16.5 / 15.8 / 15.6, 1080p 20.5 / 23.9 / 20.8,
4K 54.1 / 53.8 / 53.7. Pure 800p p99: 7.8 / 7.4 / 7.4. At 4K the frame is GPU-bound (26 fps). What
follows from it:
- The fix costs HD two-player at 800p about 14 fps (91 to 76.5), below the Deck's 90 Hz target.
- Turning the split finish off recovers 0.4 to 1.1 ms on HD but its p99 at 1080p is 3.4 ms worse than
  with it on: not a policy to ship alone.
- Threaded recording is lower than the fixed path at every size on both titles with p99 equal or
  better: HD -1.17 / -1.42 / -1.54 ms (800p / 1080p / 4K), Pure -0.89 ms at 800p and -0.37 ms at
  1080p (three rounds). It gets about 40 to 50% of the gap to the ceiling.
- The ceiling is 1.3 ms on Pure at 800p and 2.4 / 3.0 / 4.0 ms on HD: about a fifth of the frame
  thread, which is what one submission with the finish overlapped could recover (uploads recorded in
  the encoder instead of `queue.write_buffer`, so a view's data no longer depends on its submit).



## Threaded recording on equal cores (2026-11-04)

`oag_raceplay::Recording::default_for_target` has a rule for `threaded`: native Linux, at least
two cores, every `/sys/devices/system/cpu/cpu<N>/cpu_capacity` readable and the same. The Steam Deck
(8 x 1024) passes; a hybrid Intel part (the Core Ultra 7 265H reads 6 x 1024, 8 x 758, 2 x 301), a
Galaxy S24 (253 x 4, 653 x 3, 730 x 2, 1024), an unreadable list, one core, Android, Windows, macOS
and the web do not, and keep `interleaved` whatever the rule says. Positive evidence only: an
unreadable list counts as uniform for the split finish (`oag_gpu::split_finish::uniform_cores`) but
not here. The rule sits behind `THREADS_ON_EQUAL_CORES` in `scene/split_record.rs`, **true
since 2026-11-05** (see "Two views, Pulse and the release call" below). `OAG_SPLIT_RECORDING` overrides it both ways, the choice
is logged once (`split recording: Threaded (probe, core capacities [...])`), and one view is always
drawn interleaved. Pictures: `split_recording_ground_truth` (Pure two views, Pulse four) passes,
and two-view `--screenshot`s of HD Anulpha Pass and Pulse at tick 900 are byte-identical threaded
and interleaved.

**Deck numbers.** Same setup as the section above (headless gamescope, `--render-scale 100` so the
render size is the window's, vsync and frame limit off, dist build with znver2, mean of the phase
line after the first six seconds, the Deck lock held per run, arms alternated). "Threads" is a build
with the rule on and no variable (the production default it would be); "interleaved" is the same
binary with `OAG_SPLIT_RECORDING=interleaved`. Frame-thread `total` ms, then mean p99 ms, then fps;
two rounds, four for HD three views at 1080p and Pure three views at 800p, and at Pure three views
1080p three rounds of threads and four of interleaved (the threads arm of its fourth round was cut
short). Load 1.2 to 2.6.

| Title, views, size | threads `total` | interleaved `total` | threads p99 | interleaved p99 | fps |
| --- | ---: | ---: | ---: | ---: | --- |
| HD, 3, 1280x800 | 14.03 | 16.72 | 16.08 | 19.87 | 70.2 / 59.1 |
| HD, 3, 1920x1080 | 15.81 | 18.16 | 21.51 | 21.36 | 60.7 / 54.3 |
| HD, 3, 3840x2160 | 20.04 | 24.02 | 44.21 | 44.69 | 25.6 / 25.6 (GPU) |
| HD, 4, 1280x800 | 16.63 | 21.13 | 18.68 | 24.81 | 59.5 / 47.1 |
| HD, 4, 1920x1080 | 18.37 | 21.93 | 23.80 | 25.72 | 52.9 / 45.2 |
| HD, 4, 3840x2160 | 22.84 | 28.34 | 45.91 | 46.95 | 23.9 / 23.9 (GPU) |
| Pure, 3, 1280x800 | 9.30 | 9.37 | 10.45 | 10.39 | 105.2 / 104.5 (paced) |
| Pure, 3, 1920x1080 | 10.95 | 10.98 | 14.32 | 13.53 | 89.4 / 89.4 |
| Pure, 3, 3840x2160 | 17.24 | 17.57 | 38.39 | 38.75 | 27.8 / 27.9 (GPU) |
| Pure, 4, 1280x800 | 8.63 | 11.37 | 10.04 | 12.64 | 113.1 / 86.2 |
| Pure, 4, 1920x1080 | 10.20 | 12.52 | 12.38 | 13.98 | 87.4 / 78.4 |
| Pure, 4, 3840x2160 | 14.80 | 17.69 | 39.89 | 40.04 | 26.8 / 26.8 (GPU) |

Threads take 2.3 to 5.5 ms off the frame thread at three and four views in HD and at four in Pure,
and change nothing at Pure's three views. Why is not measured; a guess is the layout (one wide
view over two), whose wide view, recorded on the calling thread, may be the critical path. The p99 rows within the spread of the rounds are HD three
views at 1080p (threads 21.09 to 21.83, interleaved 21.01 to 21.82) and Pure three views at 800p.
**Pure three views at 1080p is the one to watch**: threads 13.85 to 14.65, interleaved 13.21 to
14.02, the ranges touching but the mean 0.8 ms worse with no gain in `total`. Per-second p99 in a
threaded run swings more (HD three views 1080p: 18.5 to 24.7 ms against 20.1 to 22.5), so the mean
of p99 hides a wider tail. Earlier two-view runs with `OAG_SPLIT_RECORDING=threaded` on the same
setup: HD 12.73 to 11.56 at 800p, 15.01 to 13.59 at 1080p, 18.44 to 16.90 at 4K; Pure 6.62 to
5.73 at 800p, 7.34 to 6.97 at 1080p, p99 equal or lower.

**Two views, Pulse and the release call (2026-11-05).** Same setup, same binary (the rule on, built
before the merges since; both arms are that binary, so the comparison stands), two rounds, Pure three
views at 1080p four more. Load 1.3 to 2.3.

| Title, views, size | threads `total` | interleaved `total` | threads p99 | interleaved p99 | fps |
| --- | ---: | ---: | ---: | ---: | --- |
| Pure, 2, 1280x800 | 5.66 | 6.64 | 7.18 | 7.86 | 170.1 / 145.4 |
| Pure, 2, 1920x1080 | 7.02 | 7.19 | 10.41 | 10.23 | 105.7 / 105.9 (paced) |
| Pure, 2, 3840x2160 | 9.74 | 10.47 | 38.00 | 38.13 | 28.6 / 28.6 (GPU) |
| HD, 2, 1280x800 | 11.32 | 12.81 | 15.45 | 16.66 | 85.9 / 76.6 |
| HD, 2, 1920x1080 | 13.35 | 14.74 | 20.00 | 20.76 | 68.2 / 65.8 |
| HD, 2, 3840x2160 | 16.55 | 18.43 | 54.53 | 54.01 | 26.1 / 26.1 (GPU) |
| Pulse, 2, 1280x800 | 7.08 | 8.35 | 8.54 | 9.99 | 137.9 / 117.2 |
| Pulse, 2, 1920x1080 | 8.68 | 9.46 | 12.21 | 12.93 | 95.6 / 95.4 (paced) |
| Pure, 3, 1920x1080, rounds 5 to 8 | 10.89 | 10.93 | 14.18 | 13.51 | 89.8 / 89.7 |

Threads lower `total` in every cell. p99 is worse in three: **Pure three views at 1080p is a real
cost**, +0.53 to +0.82 ms in all four new rounds as in the four before, with no gain in `total`;
Pure two views at 1080p reads +0.14 and +0.21 at a paced rate; HD two views at 4K reads -0.13 and
+1.19, the rounds' spread, GPU-bound. The release criterion written beforehand kept the rule off for
any worse p99. It was flipped anyway: 14.2 ms stays inside
the frame budget at 90 fps, and the gain is up to 1.9 ms of frame thread and 25 fps elsewhere.

## One submission (2026-11-06, `uploads-encoder`)

Claim: a split's uploads recorded per view let a split submit once, so the Deck's frame thread falls
at two views at no picture change and one view loses nothing. **True, with one correction**: the
copies live in a command buffer of their own ahead of each view, not in the view's encoder, and the
gain is not the submission. Folding alone saved nothing. It is what lets a view's `finish` stop
holding up everything after it.

| `total` ms, base to tip | 1v 800p | 1v 1080p | 1v 4K | 2v 800p | 2v 1080p | 2v 4K |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Pure | 3.31 to 3.29 | 4.28 to 4.28 | 5.12 to 5.14 | 5.25 to 4.76 | 7.49 to 5.68 | 9.21 to 7.34 |
| Pulse | 3.93 to 3.93 | 5.38 to 5.37 | 6.44 to 6.45 | 6.36 to 5.92 | 8.79 to 7.93 | 11.68 to 9.79 |
| HD | 6.28 to 6.27 | 7.81 to 7.63 | 10.43 to 10.39 | 10.48 to 9.38 | 12.79 to 9.89 | 20.56 to 14.29 |

| fps | 1v 800p | 1v 1080p | 1v 4K | 2v 800p | 2v 1080p | 2v 4K |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Pure | 270.4 to 271.7 | 141.2 to 142.1 | 32.7 to 32.7 | 183.2 to 195.9 | 118.4 to 118.1 | 31.1 to 31.1 |
| Pulse | 237.1 to 236.9 | 132.2 to 132.7 | 31.3 to 31.3 | 153.3 to 162.9 | 106.8 to 108.0 | 29.1 to 29.2 |
| HD | 146.9 to 147.0 | 100.4 to 100.7 | 34.3 to 34.2 | 92.8 to 98.4 | 73.9 to 74.5 | 29.1 to 29.5 |

| p99 ms | 1v 800p | 1v 1080p | 1v 4K | 2v 800p | 2v 1080p | 2v 4K |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Pure | 5.04 to 5.10 | 7.83 to 7.76 | 33.10 to 33.18 | 6.65 to 6.56 | 9.81 to 9.38 | 34.94 to 34.97 |
| Pulse | 5.74 to 5.68 | 8.95 to 8.89 | 38.79 to 39.09 | 7.77 to 7.46 | 12.06 to 10.89 | 37.97 to 37.77 |
| HD | 9.14 to 9.06 | 11.75 to 11.45 | 31.92 to 31.94 | 14.26 to 14.55 | 20.32 to 18.11 | 49.10 to 48.77 |

**Method.** Steam Deck, RADV, `dist` `znver2` `perf-probe` container builds, base `a26bf2258`, tip
`5f613fb59` (the lane's one code commit after it adds a lint `allow`). `--render-scale 100`, headless
gamescope, the race arguments of `frame-thread-cpu.md`, 3 rounds, arm order rotated each round and
reversed every other round, each run under the Deck's lock, mean of `frame-phases` after six lines.
Governor off in the profile, AC every round, load 0.8 to 2.5.

**Noise.** The tip under a second name, 800p, 3 rounds: `total` differs by at most 0.03 ms, fps by
0.9, p99 by 0.11. The one-view columns are that noise, but for HD 1080p's -0.18 (rounds -0.25, -0.25,
-0.07). With `OAG_REAP_THREAD=1` on both arms, the state if the one-view reaper rule is reverted, the
result is the same: two views 800p Pure 5.26 to 4.75, Pulse 6.34 to 5.91, HD 10.41 to 9.39, one view
within 0.03.

**Three and four views**, 2 rounds, base to tip, `total` then fps: Pure three views 800p 8.58 to 7.45,
113.8 to 129.3; 1080p 10.18 to 9.22, 96.2 to 102.6; four views 800p 7.85 to 7.30, 123.9 to 131.6;
1080p 9.61 to 7.93, 96.8 to 95.3. HD three views 800p 12.73 to 11.11, 77.2 to 83.3; 1080p 15.08 to
11.57, 64.9 to 67.9; four views 800p 15.22 to 13.59, 64.9 to 70.2; 1080p 17.11 to 14.40, 57.1 to
59.3. Pure three views at 1080p, the p99 threaded recording paid for ("Threaded recording on equal cores"), reads 12.55 to 12.11.

**How to read it.** `scene` falls by half and `submit` rises, because the wait for the views moved
into the frame's submit: compare `total`. At 1080p and 4K a split is GPU-bound, fps holds and the
time saved is spent in `present`, waiting for the GPU. At 800p the CPU binds and fps rises 6 to 7 %.
HD's two-view p99 at 800p pays, +0.29 ms against 0.11 of noise, in every round. Pure four views at
1080p pays in fps, 96.8 to 95.3 in both rounds while `total` falls 1.7 ms; a later start of the GPU in
a frame that holds its work to one submission would do that, not measured. Pulse one view at 4K
reads p99 +0.30 at a 39 ms p99 (rounds +0.27, +0.01, +0.61); there is no A/A at 4K.

**Pictures.** Byte-identical by `cmp` on the Deck's RADV, final binary, Pure, Pulse and HD at ticks
900, 1,500 and 2,400: 18 of 18 against base at one and two views, 9 of 9 two views against
`interleaved`; on the notebook's NVIDIA the same against `interleaved` at ticks 900 and 1,500 and
in a `--window-seats 1,2` race. `split_recording_ground_truth` now opens the frame a session opens
(`OAG_SPLIT_FINISH=1`), and a capture does too, or a hybrid machine never takes this path.
**Single frames do not reach a stale buffer.** For that: `raceplay::tests::split_frames` draws twelve
frames with the race moving and the count of views going 2, 1, 2, 4, through each post chain, glow
and blur, for every batched recording against interleaved under an open frame, and fails when a
post stage's writes go to the queue. `oag_gpu::writes` tests order inside one submission, a frame
with no writes, growth mid-frame and textures against a queue write.

### What was built

- **`oag_gpu::writes::Log::encode`.** A log's bytes go up as one `queue.write_buffer` into an
  `UploadBuffer`, one buffer kept by the scene and grown on demand, and its writes become
  `copy_buffer_to_buffer` in a command buffer the caller places ahead of the commands that read
  them. Texture writes are repacked to a copy's row spacing. Reusing the buffer is ordered: the next
  frame's write lands after this frame's copies.
- **Why not the view's own encoder.** `prepare_view` records shadow maps and advert cards into it
  while the writes are still being made, and each of those passes reads the view's last write, as
  it did from the queue. A copy at the write's place would come after a pass that reads it.
- **Every per-view write goes through a sink.** `finish_view`, the post chains, the glow and the blur
  take `&dyn Writes`; the flare, the boost zoom and each chain's constants would otherwise all land
  ahead of the first view.
- **`Folded`.** A later view's copies, its commands, a post stage's copies and its commands, in
  order. A later view is a few writes: 22 to 32 of them, 0.65 to 1.34 MB, none to a texture at tick
  900, no destination written twice (Pure, Pulse, HD Anulpha).
- **`split_finish::defer`.** The list waits for the frame's own submission, with the HUD's encoder
  behind it. The contract: a queue write made after `render_viewports` lands ahead of the split's
  commands, so nothing the caller writes may be what the views read. A one-view frame already lives
  by this. A window's split does not wait: its window submits on its own (`with_frame`).
- **The view's encoder goes to a finishing thread once recorded**, and the first view's other passes
  before that, so they finish while the second view is prepared. Three finishing threads where
  cores are equal, and each encoder goes to the one holding the fewest.
- **No encoder for a view with no post pass.** It was an empty command pool to reset.

`interleaved` is untouched, so a hybrid notebook, a phone and the web keep today's path and need no
fallback. `overlapped` keeps a submission per view. `OAG_SPLIT_SUBMIT=views` is the A/B switch.

### What each step gave

Two views, 800p, change in mean `total` in ms against the arm before it **in the same session**, 2
rounds. A session's absolutes do not carry to the next, so they are not listed. A/A 0.03.

| Step | Pure | Pulse | HD |
| --- | ---: | ---: | ---: |
| fold only, submit at the split's end, against per view | -0.04 | 0.00 | +0.29 |
| to the frame's submit, post encoders on a worker, against per view | -0.17 | -0.19 | -0.22 |
| view encoders on a worker too | -0.17 | -0.17 | -0.04 |
| three finishing threads, least held, no empty post encoder, against two | -0.13 | -0.06 | -0.14 |
| the first view's other passes closed early | +0.02 | +0.02 | -0.92 |

So HD's split post chains, which waited on the write log, are unblocked at -0.22, and the larger part
for HD is the first view's shadow maps no longer queueing behind its scene pass.

### What staging costs, and the belt

Frame pointer profile, 14 s of race, 800p, 2 kHz, Deck, base. Share of the frame thread's samples,
`OAG_REAP_THREAD=0` so that all of it lands there, and in ms against that run's `total`. 99.7 % of
samples reach `oag_game::run`, so RADV having no symbols did not break the walk; its leaves count
under their wgpu callers.

| | `StagingBuffer::new` | freeing it in `maintain` | together | encoder drop in `maintain` | all of `write_buffer` |
| --- | ---: | ---: | ---: | ---: | ---: |
| HD 1v | 2.43 % | 1.66 % | 0.26 ms | 10.36 %, 0.66 ms | 6.2 % |
| HD 2v | 2.13 % | 1.62 % | 0.43 ms | 10.78 %, 1.22 ms | 4.5 % |
| Pulse 1v | 3.40 % | 2.39 % | 0.23 ms | 9.23 %, 0.37 ms | 8.3 % |
| Pulse 2v | 2.88 % | 2.71 % | 0.38 ms | 9.73 %, 0.67 ms | 6.6 % |

So staging is real, 0.2 to 0.4 ms a frame, and the encoders' command pools cost 1.6 to 2.8 times
that. With the reaper on, the free moves with the rest of `maintain`.

**Taking it away at one view loses.** A probe sent a one-view frame's writes, and a split's first
view's, through the upload buffer: one staging buffer for all of them. It costs more than it saves:
one view HD 6.25 to 6.50, Pulse 3.90 to 4.12, Pure 3.29 to 3.45, fps -2 to -5 %; two views Pulse and
Pure +0.1, HD -0.06. The saving goes on the copies, an encoder to finish and reset, and copying the
bytes twice, once into the log. A `StagingBelt` removes that last copy and adds a `map_async` per
chunk and frame. It was not built: that copy is about 0.1 ms by estimate, not measured, and the probe's loss is 0.2. At two views a
later view's log gained where it had to exist anyway. One view stays on `queue.write_buffer`.

### Tried and dropped

- **Four finishing threads**: nothing over three (Pure 4.77 and 4.78, Pulse 5.93 and 5.97).
- **Waking the reaper before the frame's submit waits**: nothing, HD 9.49 against 9.48.
- **Polling every 250 us**: Pulse 5.95 to 5.85, Pure 4.78 to 4.67, HD 9.48 to 9.42, `present` +0.04.
  Small, and the reaper's interval is set by another cost (`gpu::reaper`). Open.
- `wgpu` was neither patched nor was a PR tried: our own levers were not exhausted.

### What is left

Tip profile, two views, 800p: `Queue::submit` is about 19 % of the frame thread on HD and 20 % on
Pulse, and most of that is dropping encoders, 9.5 % and 10.1 %, against 2.1 % before the fold: with
one submission a frame the reaper catches fewer of them. `Log::encode` is 3.3 to 3.6 %. HD's `submit`
phase is 3.8 ms, about 1.8 of it wgpu's work and the rest a wait for the finishing threads: a view's
scene pass is one `finish`, and nothing here splits it.
