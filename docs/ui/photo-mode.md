# Photo mode

What each title's photo mode is, read off its executable and its data (2026-11-06, lane
`photo-read`). Scores follow the [rubric](../reverse-engineering/confidence-rubric.md). The
functions and their evidence are on each binary's page:
[Pulse EU](../ghidra/functions/psp-pulse-eu/photo-mode.md),
[HD](../ghidra/functions/ps3-hdfury-eu/photo-mode.md),
[2048](../ghidra/functions/vita-2048-eu-v104/photo-mode.md),
[Omega](../ghidra/functions/ps4-omega-eu/photo-mode.md).

Where this build's effects do something other than this page says, with a failing test or a
capture for each: [the 2026-11-24 review](../reviews/2026-11-24-photo-mode-effects-review.md).

## By title

| Title | Has one | Entry | Shot | Conf. |
| --- | --- | --- | --- | ---: |
| Pulse PSP | yes | Pause (`EXT_PHOTO`, single-player screens only); SELECT on `Race End Photo` | 480x272 JPEG 4:4:4, quality argument 90, `/PICTURE/WIPEOUT_PULSE/` | 90 |
| Pulse PS2 | no save path | See [below](#pulse-ps2) | none | 70 |
| Pure | **no** | none | none | 90 |
| HD/Fury | yes | Pause, including split screen; SQUARE on `Race End Photo` | JPEG at display resolution (1920x1080 measured), quality argument 90, exported to the XMB | 90 |
| 2048 | yes, its own | Pause and `Race End Photo`: `PhotoModeTouchButton` to `InGame VitaPhoto` | JPEG at the display surface, `ScePhotoExport` | 84 |
| Omega | yes, cut down | Pause; SQUARE at the finish per the XML, the string says OPTIONS | The console's Share function, no file of its own | 80 |

## Pure has none

Confidence 90. No string containing `photo` (any case) in `BOOT.BIN`, EU or USA, nor `.jpg`. All
1,241 entries of `Data.wad`, `FE.wad` and `FEData.wad` of the EU disc, extracted and searched: no
`photo` in any, including the language files (nine files with `Entry ID=`, up to 909 rows each).
`InGame_Definition.xml` authors no photo screen, and the pause screens START opens (`InGame Main Menu`,
`InGame NoRestart Main Menu`, `InGame Free Play Menu`) have no photo row: walked live on PPSSPP (USA) in Single Race,
Time Trial, Tournament, Free Play and Zone, `docs/ui/pause-menu.md`, "Pure". Short of 94: the USA disc's archives
were not searched, only its binary. This build's PHOTO MODE row follows CONTINUE on every Pure pause screen.

## Pulse

Screens, all in `Data\Plugins\PI001\GUI\InGame_Definition.xml` (`31b50f2e`), `Photo Mode Top Level`:

| Screen | Task | Purpose |
| --- | --- | --- |
| `InGame Photo` | `Pause` | The two rows and the legends |
| `InGame Taking Photo` | none | Empty, so no menu is in the shot; 30 frames, then the save |
| `InGame Taking Photo Saving` | `Pause` | `TRC_SAVING`, waits on the writer thread |
| `InGame Photo Message` | `Pause` | Result dialog, `FE_CONTINUE` back to `InGame Photo` |
| `InGame Race End Photo` | `Pause` | A prompt, `ER_PHOTO_TAKE2`, then `InGame Taking Photo`. No `goto` to it in this file, and only the camera gate names it in code |

**Entry from pause.** `InGame Pause SP`, `SP Time Trial`, `SP Speed Lap`, `SP Tournament` carry
`EXT_PHOTO` as row 3 and `goto="InGame Photo"`. `InGame Pause MP` and `MP Tournament Host` do not:
no photo mode in multiplayer. `GSDisableEntriesBitField="0x04"` strikes the row under Game Share.

**Entry from the finish.** `Race End Photo`'s `Race End Photo Redirect`, `forward="select"`, default
`InGame Photo`, `GSDisable="1"`. The redirect's task flips from `run` to `Pause`.

Rows:

| Row | Values | Default |
| --- | --- | --- |
| `Photo Camera Mode` (`ER_PHOTO_CAM`) | `OPT_INT` internal, `OPT_CLOSE` close, `ER_PHOTO_CAM_FRONT` front, `ER_PHOTO_CAM_ABOVE` above, `ER_PHOTO_CAM_TRACK` track | internal |
| `Photo Hud Display` (`ER_PHOTO_HUD`) | `FE_OFF`, `FE_ON` | `FE_OFF` |

Controls: CROSS takes (the redirect's forward), CIRCLE leaves. The camera:

| Row | Camera | Stick, no digital button held | Digital |
| --- | --- | --- | --- |
| internal | Mode 1: 5 ahead of the nose, looking forward | none | |
| close | Mode 4: 12 behind, 3 above | pitch and yaw | Triangle resets both |
| front | Mode 3: 12 ahead, 3 above, facing back | pitch and yaw | Triangle resets both |
| above | Mode 2: 6 behind, 2.5 above (`camera.md`: "above" is not above) | none | |
| track | Mode 7: the authored `Camera` node nearest the craft | X zooms `+0x270`, `[3, 40]` | L `-5`, R `+5` |

Pitch `+= stick * 0.05` per frame, clamped to **`[-1.0, 0.6]`** radians; stick up is negative, lifting
the eye. Yaw `+= stick * 0.05`, free, wrapped at `+-2 pi`. Confidence 90, live. Reset on a mode change
into close or front, and on leaving.

**There is no free camera on Pulse, and the track does not limit it.** The eye is a rigid offset from
the craft turned by two angles, or an authored node. `|eye - craft|` read 12.3693 at every pitch and
yaw, and at pitch `0.6` the eye sits under the road (the frame shows the hull from below). Confidence 90.
Track "zoom" is the field of view: `+0x270 = z` draws `z + 0.06 * (25.1 - z)` degrees at 112 units
(six values matched; the target is the node framing).

## HD/Fury

Rows, ranges and laws: [the HD page](../ghidra/functions/ps3-hdfury-eu/photo-mode.md#photomode_update).
Screen tree as Pulse's, plus `InGame Taking Photo Transition Screen`, `Pause`, `delay="1"`, so the
menu is gone a second before the shot. Rows, top to bottom: camera, HUD, speed blur, exposure,
saturation, effects, then aperture, focus or shutter for the chosen effect.

| Row | Range, step | Opens on |
| --- | --- | --- |
| Camera | internal, close, track | internal |
| HUD | off, on | off |
| Speed blur | 0 to 100, 5 | 0 |
| Exposure | 0 to 100, 1 | `(int)(33.3 - 33.3 g)`, `g` the race's grade: 21 on Vineta K, live |
| Saturation | 0 to 100, 1 | 20, which is neutral; live |
| Photo effects | off, depth of field; motion blur track and ship in race phases 2 and 3 | off |
| Aperture, focus | 0 to 100, 1 | 40, 20 |
| Shutter speed | 0 to 100, 1 | 20 |

A depth of field shot accumulates 7 more frames, a motion blur shot 120. `close` orbits freely on two
axes, tilts, zooms `[10, 100]` from 65, pans `+-5` (pan static only); `track` zooms `[3, 40]` from 20
and tilts; L1, R1 change the craft. Confidence 90 for the rows that were read live, 84 for the rest.

## 2048

A touch screen, `InGame VitaPhoto`, with three effect toggles (motion blur track, motion blur ship, depth
of field) and a preview before saving. HD's `InGame Photo` code remains in the binary, unreachable.
`MSC_PHOTO_CANCEL` is the Glory Moment, a front-camera picture sent to other racers, not photo mode.
`MSC_PHOTO_CHANGE_CAMERA` and `MSC_PHOTO_CYCLE_*` are text on the help image: the camera toggle is
button 5 between close and internal, the cycle is L and R. Its depth of field law differs from HD's.
Evidence: [the 2048 page](../ghidra/functions/vita-2048-eu-v104/photo-mode.md).

## Omega

**Checked, differs** against 2048 and HD
([page](../ghidra/functions/ps4-omega-eu/photo-mode.md)). HD's `InGame Photo`, not 2048's touch screen,
losing speed blur and saturation and gaining a separate motion blur list, and the shot is the console's
Share. Not run:
shadPS4 has no memory readout, so nothing here has a live number.

## Pulse PS2

`SCES_547.48` holds `InGame Photo`, `InGame Taking Photo`, `InGame Taking Photo saving` and `Photo Mode`
in the camera gate shape, and no `ER_PHOTO_*` state strings and no `.jpg`. PS2 has no save path in its
binary; its XML was not read. Confidence 70. Inherited from PSP if a PS2 port wants it.

## Split screen and multiplayer

Pulse: none, the row is absent from `InGame Pause MP` and `MP Tournament Host`. HD: **yes**, the `Photo`
block is on `InGame Pause Split Player 1` and `2`, the tournament pair and the Zone pair, from either
pad. Read, not run. Omega: same blocks, same screens. 2048: not checked in a split.

## What entering stops

**Pulse, measured (PPSSPP, Pulse USA, 90).** In `InGame Photo`, `Ship_UpdateCraft` and
`RaceManager_Update` take no hits, the craft stands to the bit, and only `Camera_UpdateSpectatorView`
runs. The same holds for `InGame Pause`, so photo mode is the pause plus a camera. The race resumes
where it stopped. Numbers: [Pulse EU, Live](../ghidra/functions/psp-pulse-eu/photo-mode.md#live-ppsspp-pulse-usa).
**Audio stops with it.** The engine note, the cue sequencer and the music callback take no hits in pause or
photo mode and the SAS voices stand still, while the mixer keeps ticking (80). The voice already sounding when the pause opens is not keyed off, though: `pause-menu.md`, "Sound".

**HD, measured (RPCS3, 90).** Same: the craft stands to the bit, Continue resumes. Audio not measured.
[HD, Live](../ghidra/functions/ps3-hdfury-eu/photo-mode.md#live-rpcs3).

**Neither title's camera stops at the track.** Pulse: 12.3693 from the craft at every angle, under the
road at pitch `0.6`. HD: at orbit 1.34 the frame looks up through the road. A port needs no collision
to be faithful.

**Omega: not checkable** live, shadPS4 has no memory readout.

## What ours does

**HD's, 2048's and Omega's exposure follow the still scene at once** (chosen, not measured): while the mode
is open each drawn frame takes its own mean luminance as the adapted one instead of easing to it,
so a shot does not depend on the frames drawn before it and a flown free lens re-exposes instantly.
2048's `wo_composite` chain eases its exposure the same way (`oag_post::wo_composite::Chain::settle_again`);
left to ease, the first speed blur shot of a visit came out about 2 % brighter than the one after it
over the whole frame, which the ring's own settle cannot remove. **Omega's tone map adapts the same
way** (`oag_post::omega_tonemap::Chain::settle_again`) and is settled the same way: **ported**, with
its own first-versus-second test (`first_speed_blur_shot`), left edge 1.19 and right edge 1.87 before,
0.00 and 0.00 after.
Evidence and counts: [shot-png](../formats/shot-png.md#reading-it-back).

One photo mode for every title, on by default (Pure included, which has none in the original).
Code: `oag_raceplay::photo` (the camera), `oag_game::photo` (the screen and the files),
`oag-game`'s `session::photo` (the session half). Everything here that is not a number measured
off an original is **chosen, not measured**; where Pulse's and HD's laws differ the wider one is
taken, and a value one title measured is used on the rest unchanged.

**Entry.** The pause menu's PHOTO MODE row. **On Pulse that is the title's own pause screen**
(`EXT_PHOTO`, the disc's row on the screens that author one, ours after OPTIONS on a screen that
does not; [the pause menu](pause-menu.md)), opened by START or Escape. **On the other titles it is
the front end's main page over the race parked behind it** (Escape, or Back on a phone): the row is
parked off the page unless a race with
one view is held, as a choice with nothing to offer is (`Menu::offer`). A race is held when the menus
open over it and it parks, or one is already parked behind them (`Session::held_race`, the same answer
the park decision, the pause screen and BENCHMARK's row use); an attract demo, a benchmark, a watched
recording and a finished race are not held, so the main menu after a demo never lists the row. The built-in mod
`oag-extras` attaches it, so it is on every title's main page (after OPTIONS' own rows; on HD and
Omega's strip it is the tab right of OPTIONS). On Pulse's `Race End Photo`, SELECT opens it once
the screen takes input (61 ticks after the finish), and leaving returns to the screen. Left out:
split screen (no single picture, no single pad: a follow-up), a LAN or online race (the server's),
and a build that cannot write a file (a page). **A phone offers it**: `photo::WRITES` is true wherever
there is a file system, and a phone writes into the app's own files directory
(`<external files>/data/oag/photos`, the tree a player copies disc images into over USB,
[Android](../tools/android.md)). Android 11 and later hide that directory from an on-device file
manager, so on Android 10 and later a saved shot is also added to the gallery
(`Pictures/OpenAntiGrav`, `oag_mobile::export`; [Android](../tools/android.md), "Photos and replays"):
the message says PHOTO SAVED TO GALLERY, and the gallery holds the only copy (the files-directory file is removed once the gallery has it, `photo::settle`). Earlier Androids, and a shot the gallery refused, keep it in the files directory.
`photo::REACHABLE` is the desktop-only half. 2048 has no pause screen of its own, so on a phone its row is reached by the
Back key.

**While it is open** the race does not tick in the frame loop (`oag_game::photo::ticks`), whatever
state it is in, so its state hash does not move and the race resumes where it stood (a rewind moves
the race on screen through its past and puts it back, "Accumulated shots and rewind" below); the audio is stepped as under
the pause. The camera is a render-side override (`CameraOverride`), put back on leaving. Leaving spends
Circle, Cross, Start, Select and the shoulders, so none reaches the race, and **the tick that leaves is still the
mode's**: the frame loop read the devices into a snapshot before the mode spent its presses, so the leave tick used
to run `Race::tick` with CIRCLE as an absorb press
(`leaving_photo_mode_with_circle_hands_the_race_no_press`, tapped and held). Escape (and Back, and the
window losing focus, which does nothing then) leaves the mode and goes no further; the next Escape
opens the menus.

**Lenses** (the camera row): `internal` (5 ahead of the nose, Pulse's measured), `close` (12 behind
and 3 above, free to orbit; Pulse's measured offset, **chosen** on the others), `track` (the
circuit's authored `Camera` node nearest the craft, aimed at it; only where a circuit authors
one, left out of the cycle otherwise), and `free`, which is ours ("The free lens" below). **The
mode opens on `free`, seeded from the camera on screen when the pause began, so the first frame is
the frame the pause left** (2026-11-15; both originals open on `internal`, a
camera 5 ahead of the nose, which cut the picture on entering). Where that camera is not a rotation
(Wipeout Pure's chase views) the lens is carried by the free camera ("A sheared view"). The cycle is `internal`, `close`,
`track` (where the circuit has one), `free`.

**No visibility culling while it is open** (decision: a shot must never lose
scenery). On every title the section set (`Race::visible_set`: Pulse, Pure, 2048 and Omega
circuits that author sections) is every section, including over the director's station camera,
and HD's chunk set is not built; the draws still go through the frustum test. Leaving the mode
restores the cull on the next frame. Test:
`tests::photo::photo_mode_draws_every_section_and_leaving_restores_the_cull` (red without the
rule); the director case is `tests::wreck_finished::photo_mode_over_the_directors_camera_is_not_masked_by_the_directors_station`.
Why: with the cull following the subject (the section a driver's index gives equals a full
nearest-sample scan's), PVS on against off dropped the background skyline on one Pulse subject
(`03_Track`, seed 7, tick 600, R once) and thin coplanar slivers on the rails. Before any change,
photo mode on another craft was culled to the seat's section where the camera could be placed and
drew everything where it could not (more than 96 samples away), so the symptom was not
reproduced as missing geometry on `main`. With the rule, PVS on is pixel-identical to PVS off
on Pulse (7 subjects) and HD (7 subjects). The weather's section and the boost lens follow the
framed craft (`RaceView::framed_slot`; an opponent's `Ship::segment` is never written, so its
driver's index is mapped through the racing line). 2048 and Omega: **checked, applies, not run
as a frame**: the same `visible_set`, and a circuit with no sections is never culled.
Frame time with the mode open, 1280x800, debug build, drive `screenshot` frames (CPU record and
submit, no GPU wait), twelve frames each, median: Pulse 7.3 ms, HD 6.6 ms (a quiet-machine
number it is not: single frames spread 3.7 to 12.6 ms).

**Controls**, all on one stick and the buttons a keyboard has (the abstract input has one stick):

| Input | Does |
| --- | --- |
| left stick, arrow keys, d-pad | orbit `close` (yaw and pitch, each free, wrapped at +-2 pi, 0.05 rad a tick: HD's law); zoom and tilt `track`; walk `free` (forward and back, strafe) |
| right stick (`free`) | look: yaw and pitch, 0.05 rad a tick |
| SELECT held + stick (`free`) | up and down zoom (field 10 to 100, or down to the seed's own field when the lens opened from a zoomed `track`), left and right roll |
| SQUARE held + stick (`free`) | slide (left and right) and lift (up and down) along the camera's own axes |
| drag (left or right button, or a finger), wheel (`free`) | a mouse drag looks, or moves with the DRAG chip set to MOVE; the middle button's drag pans; the wheel dollies, Ctrl + wheel zooms (turned away zooms in, as stick up does), Shift + wheel rolls |
| mouse click, no drag | presses the chip, row or hint under it (an on/off or choice row toggles or steps); right click leaves, middle click resets |
| right stick (a pad) | `close` and `track`: up and down zoom, left and right tilt (HD's right stick is zoom; the tilt on its X axis is chosen) |
| SELECT held + stick | `close`: zoom (up and down, field 10 to 100 from 65) and tilt (left and right) |
| SQUARE held + stick | `close`: pan, +-5 |
| SELECT tap | next lens |
| SQUARE tap | HUD on or off (off on opening) |
| L1, R1 | previous, next craft, wrapping, skipping craft out of the race |
| L2, R2 | scrub the REWIND row back and on while held, the speed following how far it is pulled (1 to 30 ticks a frame); a full pull of R2 turns PLAY on and any pull of L2 turns it off. Only where the rewind row is on offer. Never the craft, whatever the trigger mode |
| TRIANGLE | reset the orbit, tilt, pan and fields |
| START | the help, then the effects panel, then neither |
| CROSS | take the shot (refused for 0.15 s after opening: HD's guard) |
| CIRCLE, right click | leave |

A click on the five chips along the top (and, on `free`, the DRAG chip under the camera chip) (camera, HUD, EFFECTS, TAKE PHOTO, BACK) does the same, and a
click with the help hidden shows it. A chip says its row and its value, and the value alone where the
row's word is too long for it (Pulse's own `PHOTO CAMERA MODE`). Not ported: HD's separate tilt triggers (L2, R2 scrub the rewind row here), the touch screen
of 2048 (its own `InGame VitaPhoto`; ours is below).

### Touch

**Chosen, not measured**: no title's original has more than 2048's three effect toggles, so the
gestures are the conventions of a 3D viewer or a map: the picture follows the fingers. They are read
by `oag_input::gesture::Gestures` (pure, tick-driven, unit-tested with synthetic touches), handed to
`oag_raceplay::photo::touch` as a `Touch`, and applied to the lens that is up:

| Gesture | `close` | `track` | `free` | `internal` |
| --- | --- | --- | --- | --- |
| one-finger drag | orbits (as the stick does), pi rad a screen height | takes the free lens | looks, by the field of view a screen height | takes the free lens |
| pinch | field of view (spread narrows) | field of view | dollies, 40 units an e-fold | nothing |
| two-finger drag | pans the eye, 8 units a screen height | nothing | slides and lifts, 30 units a screen height | nothing |
| twist | tilts | tilts | rolls | tilts |
| double tap | resets the camera | same | same | same |
| tap on the empty picture | hides or shows the help and the panel | same | same | same |

The free lens opened from `track` or `internal` is seeded from the picture on screen, so the first
tick of the drag that opened it is spent seeding. A flick coasts (0.9 of its speed a tick); pinch and
twist never coast. A second finger landing or lifting re-anchors the pair, so neither jumps the
camera; a touch that ever had two fingers never taps; a third finger is ignored. Any gesture abandons a
shot of several frames, as any input does. Touch is ignored while the effects panel is up. None of it
reaches the simulation: `photo_mode_ground_truth::fingers_move_the_view_and_never_the_race` plays
`touch drag|pinch|twist|tap` steps (`--drive`) through `Session::touch` and compares every live tick's
hash with a race that never visited.

While a finger spoke last the screen is `photo::touch_layout`: thumb-sized chips (0.13 of the
height at least), a shutter under the right thumb with CAMERA above it and EFFECTS below, BACK, HUD and
the DRAG chip down the left, RESET and the craft arrows along the bottom, and a one-line gesture hint
(`OAG_PHOTO_TOUCH_HINT`, English only for now) in place of the key legend. The effects panel's rows
are 25 grid units tall (ten fit under the 272-unit grid) with 30-unit steppers. Everything keeps inside
`oag_input::touch::SAFE_X`/`SAFE_Y`; the SCREEN SIZE row's inset is not applied yet. While photo mode
is open the racing overlay no longer reads fingers (`overlay_reads_fingers`), so its GO, FIRE and
PAUSE taps do not reach the mode.

## The free lens

Ours: no original has a camera the player flies (Pulse and HD move an eye on a rigid rig about the
craft, "There is no free camera on Pulse"). Code: `oag_raceplay::photo` (`Lens::Free`, `Photo::fly`),
the camera maths `oag_render::camera::free::Free` (yaw, pitch and roll; translates along its own
forward, right and up). **Chosen, not measured**, all of it:

- **Where it starts.** `Race::photo_begin` reads the camera the race is drawn from (the override if one is
  imposed, else the view matrix and the authored field of the chase or cockpit camera, without the speed
  widen the draw adds back) and opens the mode on `free` at exactly that pose
  (`tests::photo::photo_mode_opens_on_the_frame_the_pause_left`). Choosing `free` from another lens seeds it
  from the camera that lens put on screen (`choosing_the_free_lens_from_another_starts_where_that_lens_was`).
  TRIANGLE returns to that seed.
- **What it is relative to.** The eye is stored as an offset from the craft in the picture, the
  orientation is the world's. A rewind or PLAY keeps the craft framed (the craft moves, the eye moves with
  it); L1 and R1 carry the offset to the next craft; motion blur on the track rides the craft like `close`,
  ship blur holds the pose the shot's tick left (`photo_hold`) as it does for every lens. The pose is
  presentation state in `Photo`, never `World`; the hash test drives the free lens
  (`a_race_taken_through_photo_mode_hashes_as_one_that_was_not`, and the ground truth that hashes
  every tick of a visit).
- **Bounds.** The eye stays within `FREE_RANGE` = 400 units of the craft, or the seed's own distance when the lens it was seeded from stood further out (a sphere, no collision with the
  road or the scenery, like every lens: "A port needs no collision to be faithful"). Pitch is clamped to
  +-1.5 rad (`oag_mesh::orbit::PITCH_LIMIT`), roll and yaw are free.
- **Speeds.** Walking: 0.4 units a tick at full stick (24 a second), ramping to four times that over 90 ticks
  of a direction held and back to the base the tick it is let go. Look: 0.05 rad a tick at full right stick,
  0.005 rad a grid unit dragged. Dolly: 2 units a wheel detent. Drag-to-move: 0.1 units a grid unit. Zoom and
  roll as the `close` lens (0.6 degrees, 0.05 rad a tick).
- **Pointer and touch.** While the mode is up (`free_look` in `app::pointer`) a mouse press
  only remembers where it landed: under four pixels of travel the release is the click it
  always was (left presses, right leaves, middle resets), and past it the drag is the look's
  for good. A button pressed during a drag is part of the drag and clicks nothing. Left and
  right drags look, the middle drag pans (`Pointer::pan`), the wheel dollies and Ctrl or
  Shift + wheel zooms or rolls (`Pointer::zoom`, `roll`). While any drag is held the painted
  cursor is hidden and the OS pointer is grabbed ("The mouse's grab" below). On the EFFECTS
  panel a drag that began on a numeric row turns it (about half the grid's width covers the
  row's range; the REWIND row scrubs), and a mouse click on an on/off or choice row toggles
  it, while a tap only puts the cursor on it. The camera takes no drag or wheel while the
  panel is up. The same mapping serves the replay viewer: a mouse drag off every control
  opens the free lens, on the bar it scrubs the playhead, and one that began on a button
  does nothing. A finger goes through the gestures above instead (its own drag is not
  counted twice). The DRAG chip switches a one-finger drag to moving.
  A drag or the wheel, modified or not, abandons a shot of several frames, as any input does.
- **Words.** `OAG_PHOTO_FREE` and its help lines are ours; no title's disc words a free camera, so
  `oag_title::photo::Strings` is unchanged. German and Brazilian Portuguese are machine translations
  (`human = false`), French is in `[untranslated]`.

**The stick layout is HD's measured one** (`docs/ghidra/functions/ps3-hdfury-eu/photo-mode.md`, lines 95-98 and 140-141: the left stick
orbits, SQUARE held with it pans, the right stick's Y zooms). **ADR-0088's binding plan misnames a different layout as
HD's** ("the right stick orbits and the left stick pans and zooms"); the layout above, the measured one, is what is built,
by direction. **Chosen, not measured, and different from HD:** the right stick's X axis tilts (HD has no
such binding; it tilts on L2 and R2, which scrub the rewind row here per ADR-0088), and SELECT held still turns the left
stick or the arrows into zoom and tilt for a pad with no right stick. The roles live in one function
(`oag_raceplay::photo::roles`). A left stick and the arrows are the one snapshot stick, so a keyboard player and a pad player
share the fold. The sticks do not move the camera while the effects panel is up, as before.

**View-side only** (`oag_input::view`): the right stick and the triggers' travel are read
from the devices into `Controls::view()`, never into the snapshot a craft is flown from. A trigger is read **before**
`resolve` makes a button of it, so L2 is not L1 (under `airbrakes` a trigger past the threshold sets its shoulder's bit)
and R2 is not CROSS (under `thrust_brake`) on these screens: `Controls::view_take` reads the buttons a device raised
without a trigger, and the race's own snapshot is built exactly as before. Tests:
`oag_input::view::tests` (the L bit and the CROSS bit are in the race's snapshot and not the view's; a right stick
leaves the snapshot bit for bit as it was), `photo_mode_ground_truth::the_right_stick_and_the_triggers_move_the_view_and_never_the_race`
(on Pulse: every live tick hashes as the control's and the stored hashes, inputs and events of the recording are the
control's). `--drive` can inject all of it (`rstick`, `lstick`, `pull`, `docs/tools/oag-game.md`).

**The shot.** The frame the player sees, at the size they see it (`Framebuffer::output`, the
presentation target: the picture at window size, **before** the display grade and anything drawn
over the surface), written as a PNG to `photos/` under the user's data directory
(`<data dir>/oag/photos/oag-<title>-<unix seconds>-<n>.png`, `n` making the name unique). The
screen's text is drawn over the surface, so it is not in the file; the race's HUD is, only when
its row is on, and the end screens and track panel never are. The file is compressed (smaller and
slower than a screenshot's) and written off the frame ([shot PNG](../formats/shot-png.md#compression)); the result message ("PHOTO SAVED")
shows when it is there, and the mode stays open on the same camera. `crates/game/tests/photo_mode_ground_truth.rs`
checks the file is pixel-identical to a `--drive` screenshot of the same tick with the help
hidden, and of the same size.

**Words.** One id per row, `OAG_PHOTO_*` in `assets/ui/strings/english.toml`; where a title's disc
words a row the disc's own text is played instead (`oag_title::photo::Strings`: Pulse's
`ER_PHOTO_CAM` and `ER_PHOTO_HUD`; HD's and Omega's `MSC_PHOTO_HUD`, `_HELP`, `_ROT`, `_PAN`,
`_RESET` and `_SHIP`), checked to be in each disc's string table by the ground-truth test. Pulse PS2
fills `ER_PHOTO_CAM` and `ER_PHOTO_HUD` with `Not Used`: the screen keeps our word there. The
rest is ours, with French named under `[untranslated]`.

**Checked against the other lineage.** 2048 and Omega both run this mode (driven to a race, the
mode opened from the pause menu, orbited, the HUD row on, a shot taken and read): ported, with
`photo_mode_ground_truth` on Pulse and a `--drive` walk on each of the five titles. `Race End Photo`
exists on Pulse only in this build (HD's end-race flow does not open on it), so SELECT at the finish
is Pulse's alone. 2048's own touch screen,
its preview step and its Glory Moment are not used.

**Picture controls** (`photo-effects`; `oag_post::photo_fx`, `oag_raceplay::photo::effects`). The
EFFECTS chip, or START once, opens a panel under the chips: exposure, saturation, speed blur, depth of
field, and aperture and focus while depth of field is on. With it up the stick moves its cursor (up and
down) and the row (left and right, repeating while held) and the camera stands still; a click on a row
puts the cursor on it and the arrows either side of the value change it. HD's rows, ranges and
laws on every title (`docs/ghidra/functions/ps3-hdfury-eu/photo-mode.md`, "`PhotoMode_Update`"):

| Row | Range, step | Opens on | Does |
| --- | --- | --- | --- |
| Exposure | 0 to 100, 1 | 33 | `2^((v - 33) * 0.03003)` on linear light, up is brighter |
| Saturation | 0 to 100, 1 | 20 | `v * 0.05`: 20 is the colour as it is, 0 is grey, 100 is five times |
| Speed blur | 0 to 100, 5 | 0 | HD's zoom ring held at `v * 0.01` (`oag_post::hd_zoom`), on every title |
| Depth of field | off, on | off | HD's focus curve over the scene's depth |
| Aperture | 0 to 100, 1 | 40 | the widest blur, `0.025 * v / 100` of the picture's height |
| Focus | 0 to 100, 1 | 20 | focus distance `d` from 3 to 493 (HD's curve); sharp from `d - c` to `d + 2c`, `c = d^0.55`, widest blur at `c^1.7` further out |

**The game's own motion blur is off while the mode is open, whatever the setting says**, on every
title (it smeared a frozen race whenever the camera moved); leaving puts the player's setting back, and
`the_games_motion_blur_never_reaches_a_photo` checks a shot is the same file with it `high` as `off`. The pass
runs on the finished frame (after the glow of HD, 2048 and Omega, before the HUD), so a shot and the screen show the same picture. The glow Pulse, the PS2 and Pure add over or under the HUD is brought forward while a control is on and added ahead of the pass, so the controls cover it as they cover HD's. **A control at its opening value is not
applied at all, and a pass that is not asked for builds nothing:** the shot with every control at its
opening is the one the mode saved before anything was touched, byte for byte
(`photo_mode_ground_truth::each_picture_control_changes_the_saved_shot_and_at_neutral_it_is_the_unprocessed_one`,
which also moves each control and reads the file: exposure up raises the mean luma, saturation 0 leaves no
colour, the speed blur lands at the edge and not the middle, depth of field softens the far field and
leaves the craft). The values live on the mode and die with it. After leaving, the picture is **byte-identical to the one
a visit that moved nothing leaves** (`a_race_through_photo_mode_hashes_the_same_at_every_tick_as_one_without`
compares the two, with the same state hash at every tick), and to the one the previous build, which had no
picture controls, leaves (a `--drive` run of both on Pulse: 0 of 1,175,040 pixels differ). **It is not
comparable byte for byte with a screenshot taken before entering:** the race keeps running into the pause
menu, and two screenshots of a race that never opened the mode, a frame apart, already differ in 350,590
pixels (503,404 across a visit, on the previous build and this one alike). Measured by
`--drive`, 2026-11-06.

**Chosen, not measured:**

- the **exposure curve**: HD's slider falls as its value rises and what its shader does with the number was
  never read, so the slider here runs the other way (up is brighter) and its step is stops of linear light;
- **`g` is 0** on every title: no title here models the race grade HD opens its exposure on
  (`(int)(33.3 - 33.3 g)`, 21 on Vineta K), so it opens on 33;
- the aperture's reach, and the gather (56 taps over the blur circle; a tap behind the pixel is held to the
  pixel's own radius, so a sharp craft keeps a hard edge and the blurred background does not halo over it);
- **speed blur is the boost pulse only.** HD's `Photo Blur` writes `v * 0.01` into both `FunkLayer+0x64`
  and `+0x68`, the ring's boost `E` and damage `P` pulses
  ([`FUN_00678f18`](../ghidra/functions/ps3-hdfury-eu/photo-mode.md#speed-blur-target-and-depth-of-field-targets), 85); `P`
  tints the streak red, so a photographer's speed blur here leaves it at zero;
- blur and depth of field are two independent rows (Omega's two lists), because the pass runs both;
- **HD's ring, in a dark scene, is faint** (a speed blur of 100 on the default race's opening grid: 38% of the
  pixels differ by more than 10 levels, 22 at the edges and 0.6 in the middle, against Pulse's far
  brighter streak); the ring is HD's own pass, drawn the way HD draws it;
- **the ring lives under its own tick** while the mode is open: the race does not step, so the history draw
  steps once per mode tick.

**The glow of Pulse, the PS2 and Pure is inside the pass** while a control is on. Their composite is
after the HUD in the original's order (`bloom.md`); with a control moved it is added to the frame ahead of the
pass instead (`Scene::finish_view`), so saturation 0 is grey everywhere (the ground truth checks that no pixel
keeps a chroma above 2: before, 9.25 percent of a Pulse start-gate shot kept colour, up to 92 levels), the
exposure scales it and the depth of field blurs it, as on HD. With every control at its opening the order is
the original's and the picture is the one the mode saved before. GL is not built or run here (the WebGPU and Vulkan backends are). `cargo check -p oag-raceplay --target
wasm32-unknown-unknown` builds with the pass.

### A sheared view

Pure's external chase views (Close and Far) are sheared, not rotated
([between ticks](../rendering/between-ticks.md#a-view-that-is-not-a-rotation)); its internal view and
every other title's views are rigid. Opening the mode used to decompose the view into scale,
rotation and translation, which turned the picture. Now `on_screen_camera` splits a view that is not a
rotation into `shape * rotation` about the eye (`between_ticks::split_view`, the split the blend
uses), the pose carries `CameraOverride::shape`, and the frame on entry is the frame before. A view
that is a rotation takes the old decomposition unchanged.

Measured 2026-11-30 at 1440x816: the farthest that world points at the centre, the edge midpoints and
the corners (at 4, 40 and 400 units) move on entry, and the screen angle of world up before and after.
The check is `check_photo_mode_opens_on_the_frame_on_screen` in
`crates/raceplay/tests/between_ticks_ground_truth.rs`, on Pure EU's first circuit after 332 ticks of
autopilot (the countdown and 60), and on Pulse USA's after 392 with the thrust held:

| View | Roll, pitch turned (old) | Moved (old) | Moved (now) |
| --- | --- | --- | --- |
| Pure Close | +2.49, -2.83 degrees | 66.7 px | 0.002 px |
| Pure Far | +2.55, -2.90 degrees | 68.4 px | 0.003 px |
| Pure internal | 0 | 0.003 px | 0.003 px |
| Pulse, all three | 0 | under 0.01 px | under 0.01 px |

On the saved picture (Vineta K Time Trial, the craft at rest on the grid, photo taken on entry against
a frame drawn at the same tick, 2026-11-30), the mean absolute difference per channel went from 34.0 to
0.057 of 255 on Pure; the Pulse control is 0.54, the animated scenery and engine flare.

**Why the shear is carried and not turned into the nearest rotation.** A search over the same eye
for the best rigid camera (a tip about the side axis and a field fit) still misses by 28.9 px on
Close (the same points) at 1440x816, about 10 px at the PSP's 480x272, against the 1 px that would pass for the same
picture.

**The lens stays on the camera when it moves.** The free camera carries the seed's shear on every
pose (walk, look, roll, zoom, drag, wheel, a touch gesture), so the first movement moves the picture by
the movement alone. The camera the controls fly is the one that looks along the ray the centre of the
sheared picture shows (level on Pure): walking dollies toward the middle of the screen, a roll turns
about it, and a zoom leaves it in place. The pose carries the seed's own `shape` matrix, read in a
lens frame tipped back from the flown camera by the seed's pitch. Reset (the mode's reset button, or a middle click) puts the entry frame back.
Choosing another lens and returning to `free` seeds from that lens, which is rigid, so no shear is
left; only the pause's own view is sheared.

Measured 2026-11-30 on the same race as the table above, the farthest the same points move between the
entry frame and the first moved frame (a drag of a hundredth of a grid unit, a 5e-5 rad turn, so any
more than that is the lens changing):

| View | First movement, dropping the shear | First movement, carrying it |
| --- | --- | --- |
| Pure Close | 52.4 px | 0.078 px |
| Pure Far | 53.8 px | 0.078 px |
| Pure internal, Pulse | under 0.1 px | under 0.1 px |

The check is in `check_photo_mode_opens_on_the_frame_on_screen`, which also checks that a drag leaves
the lens the one the pause left. On the saved frames (Pure Vineta K Time Trial, Close, the craft at
rest, one look of 0.015 rad), every patch measured moved 8 to 12 px across and at most 2 up or down;
with the shear dropped the same input also moved the blimp 24 across and 17 down and the flagpole 14
down. A look or a walk leaves the old frame's edges where the movement takes them.

A shot's text records the shear (`[camera].shape`) with the lens frame's `forward` and `up`, and
`--camera-shape` draws it again, so `--from-png` reproduces a shot taken at entry or after a flight
([shot-png](../formats/shot-png.md)), and `--replay-png` reopens the mode on it
([replays](replays.md#a-screenshot-opens-the-viewer)). Checked on a flown shot (walk, look, pan, zoom, roll) on Pure
Close, before a shot recorded its HUD row: outside the HUD, which `--from-png` then drew regardless, 2,924
of 974,220 pixels differed (mean 0.003 of 255, 5 by more than 8 levels).

**Accumulated shots stay off on Pure** (`Title::photo_shot` is `None`). The mount a track blur rides
(`oag_raceplay::photo::mount::Mount`) holds an eye, a rotation and a field, no lens, so enabling it for
a sheared view would need the shear carried by `Mount` and `[camera.mount]`, and a check of the lens
sample of an accumulated depth of field on a sheared view. The live depth of field row is on Pure as on the
others: the shear's third row is `(0, 0, 1)` (read from a flown shot's `[camera].shape`), so view depth
is what a rigid camera of the lens frame would give.

### The mouse's grab

`Session::sync_pointer_lock` asks the window for `Locked`, then `Confined`, when a drag
begins, and lets go when it ends, when the mode is left, and at once when the window loses
the focus, is minimised or is occluded. On release the cursor is moved back to where the
drag was pressed, where the platform can move it. What winit 0.30.13 offers:

| platform | grab | what feeds the drag |
| --- | --- | --- |
| Wayland | `Locked` (pointer-constraints), none where the compositor lacks it | raw motion; positions with no grab |
| Windows | `Locked` (a one-pixel clip) | raw motion |
| macOS | `Locked` | raw motion |
| web | `Locked` (`requestPointerLock`, which the press gesture allows) | raw motion |
| X11, and Xwayland (gamescope) | `Confined` only: `Locked` is not supported | position events, with the cursor re-centred each tick (below) |
| Android, iOS | none | positions |

Raw motion (`DeviceEvent::MouseMotion`) is read under `Locked` only. On X11 under the
confining grab it arrives **twice per motion** (measured 2026-11-29, Xvfb with XTEST
relative moves: two events of `(25, 0)` per 25 px step, both from the same device id 2, one
per step before the grab), so a drag fed by it ran about 1.9 times too far (EXPOSURE read
85% after a 200 px drag from 33%, against 61% expected). With one id there is nothing to
tell the copies apart by, so X11 keeps position events. A relative-pointer assumption also
sits under winit's X11 raw motion: an absolute XTEST move reported its absolute coordinates
as the delta.

**A confined cursor is re-centred** so that the look does not stop at the window's edge.
Once a tick of a held drag, `Session::sync_pointer_lock` moves the cursor to the middle of
the part of the window that is on its monitor (`pointer::visible_middle`,
`pointer::Window::recentre`; the cursor is already hidden, and the release puts it back as
above). The server clamps a move to somewhere off the screen, so a plain window middle that
hangs off it never answers. The move reports a position event of its own, at the target exactly, which
restarts the delta there and adds no travel. Motion queued before the move still measures from
the last position event, so it counts as it is. No second move is asked for while one is
unanswered, or with the cursor already in the middle (winit's X11 backend reports no event
for a position that did not change). A platform that refuses the move (winit's Wayland backend
moves only a locked cursor) keeps the old behaviour. Nothing under `Locked` changes.

Checked on X11 only (2026-11-29, own Xvfb 1920x1080, a 1440x816 window, `xdotool`
relative moves of 25 px, lavapipe):

| drag | travel reaching the drag | cursor |
| --- | --- | --- |
| 1000 px right from x=1300, with the re-centre call removed | 139 px | stopped at x=1439 |
| the same, re-centring | 1000 px | held at (720, 408), released at the press point (1300, 500) |
| 200 px on EXPOSURE from 33% | 200 px, reading 61% | released at the press point |
| 1000 px right, window moved to x=1300, aiming at the plain window middle | (319, -92) px | one move, clamped, never answered; held at the screen's edge |
| the same, aiming at the visible middle | 1000 px | held at screen (1610, 408), 40 moves, 40 answers |

In the 1000 px drag there were 40 moves to the middle, each answered by one position event,
and 80 raw motion events for 40 steps, the same 80 as with no move at all: a move adds no raw
motion. A held drag was confined to the window, and losing the focus mid-drag or leaving the
mode by key mid-drag left the cursor free to move to (1800, 950) (checked before the
re-centring was added). The pan (middle button) is covered by the unit test only. Not run: Xwayland and gamescope (so the Steam Deck), where an X
client's cursor move is the Xwayland server's to honour, and Wayland, Windows, macOS and
the web, which are read from winit's source.

## What a saved shot carries

A shot's PNG says what it is of: an `iTXt` text chunk (keyword `oag`: title and serial, race, the
camera of the lens on screen with the free lens's eye, the render settings, adapter and driver, mods,
build and the flags that draw it again) and the private chunk `oaGs` (the person's input stream to the
tick, the seed and the state hash there). A rewound shot carries the stream to the tick on screen.
The picture controls the shot used (exposure, saturation, speed blur, depth of field with its
aperture and focus, and for a shot of several frames the motion blur, its shutter and the frame
count) are a `[picture]` section, written on every photo mode shot with the opening values as they are: a photo without it predates the keys.
`oag-game --png-info FILE` prints the text; `--from-png FILE` re-simulates, checks the hash and draws
the frame with those controls, and says when a photo has no such section. A motion blur shot is
drawn from its frames and averaged as the mode averaged them, and a speed blur from the zoom ring's
settled history ([the format page](../formats/shot-png.md#reading-it-back)). Layout, privacy and evidence: [the format page](../formats/shot-png.md). It is for
rendering bug reports: take the shot in photo mode and attach the file.

## Accumulated shots and rewind

**The HUD of a shot of several frames is drawn once**, when its row is on: every frame of the
shot leaves the HUD out, and after the race is put back at the shot's tick the average is copied
into the presentation target and the HUD is drawn over it (`oag-game`'s `session::photo_hud`), so
its readouts are the ones on screen at that tick and not an average over the shutter. No input
acts on that one frame. The HUD's own state (each slot's bars and messages, the gap popup, the
warnings waiting, the song line) is kept at the shot's tick and put back after the ticks a blur
replays (`oag_raceplay::photo::shot::Shot`). `a_motion_blur_shot_smears_what_it_should_and_any_input_abandons_it`
checks the blurred shot holds the plain shot's HUD glyphs and no high-contrast pixel outside the
HUD differs from the blurred shot without one.

**A blurred shot puts the particles and every effect back too.** The ticks it replays emit, age and
re-seed everything the race draws as an effect: the particle stage and its generator, the spark
systems and every handle they hold into the stage (collision, damage, weapon and floor sparks, the
flares, absorb bursts, plasma launch, quake, EMP, repulser and leach), the scenery effects with their
own pool and generator, the smoke, trails and blasts, the exhausts (HD's flame, sprite, light jitter
and their generators included) and the wreck and debris effects. The shot keeps them at its tick as it
does the HUD and puts them back at the end (`photo::effects_memory`). **Every field of the view is
named there as restored or live, with no `..`**, so a field added to the view does not compile until
it is sorted; the test then holds the sort to the behaviour. Without it a shot left the next shot
(and the race) other sparks than it found: with the collision spark's particle count wired
(`ship-collision-fx.md`, "slot 5 is the particle count") the two blurred shots of the ground-truth
test differed by two spark streaks outside the HUD. Tests:
`a_blurred_shot_leaves_every_view_field_but_the_cameras_as_it_found_it` (red by name with a field
moved from restored to live: shown for `projectile_flare` held across the replay) and
`a_blurred_shot_leaves_the_particles_as_they_stood_at_the_shot`. Not shown red, because the fixture
race has none of it in play: a rocket, an absorb, the HD exhaust.

Motion blur (track and ship), accumulated depth of field and a rewind, on the titles whose originals
have the first two (`oag_title::photo::Accumulation`: HD and 2048) and on every title for the rewind
([ADR-0087](../architecture/adr/0087-a-replay-and-photo-mode-share-one-timeline.md), stage 6;
code: `oag_raceplay::photo::{rewind, shot}`, `oag_raceplay::timeline::Keeper`, `oag-game`'s
`session::photo_rewind`).

**Rows.** In the effects panel: MOTION BLUR (off, track, ship), SHUTTER (shown with a blur chosen,
0 to 100, opens on 20) and REWIND (the race's clock at the moment on screen, `M:SS.s`) and PLAY (on or off). The first two
are on offer where the title's `photo_shot` is set, **the race records and it can be rewound** (a blur plays the ticks
between keyframes from the recording, which a finished race on `Race End Photo` has no way to do:
`a_race_with_no_recording_is_not_offered_a_motion_blur`), the last two in a race that has keyframes and was
entered from the pause menu (not from `Race End Photo`, which keeps its board), or over the replay
viewer. A click on the row's arrows moves them as the stick does.

The lens ring of an accumulated depth of field is sized in the vertical field the frame is drawn with (the lens's
own plus the craft's speed widen, the player's setting and the window's fit, `Race::drawn_fov_degrees`), so a ring
sample moves the far field the same share of the picture at rest and at speed
(`the_lens_rings_reach_is_the_same_share_of_the_picture_in_the_field_it_is_drawn_with`).

**PLAY** plays the race's recording on from the moment REWIND shows, a tick a frame and silent, and
turns itself off at the live tick (or the end of the recording). Over a live race it steps the same
`Rewind` the scrub moves, so leaving still puts the race back to the bit
(`photo_mode_ground_truth::a_live_race_played_from_a_scrub_and_left_hashes_as_it_was`, and the fixture test
`playing_on_from_a_scrub_follows_the_recorded_run_to_the_live_tick`). Photo mode never offers a take-over.

**Over the replay viewer** ([ADR-0088](../architecture/adr/0088-the-replay-viewer-and-photo-mode-switch-both-ways.md)).
The viewer's PHOTO chip or SELECT opens the mode at the tick on screen, and a photo opened again
(`--replay-png`, or dropped on the main menu) opens it by itself on the shot's own camera, HUD row and
picture controls ([replays](replays.md#a-screenshot-opens-the-viewer)). REWIND is then the viewer's seek over the whole
recording and PLAY plays the viewer on; leaving continues the replay from where the row stands, playing if it
was playing when the mode opened or PLAY is on. The blur rows are not offered over it (the viewer has no
keyframes of the race it moves) and the mode is refused in POSE VIEW.
`replay_viewer_ground_truth::photo_mode_and_the_viewer_switch_both_ways_at_the_tick_the_player_chose`.

| Title | Depth of field | Motion blur | Ship shutter | Evidence |
| --- | ---: | ---: | ---: | --- |
| HD | 7 frames | 120 | `0.05` of the track's | `ps3-hdfury-eu/photo-mode.md`: `this+0x100` and `+0x10c` |
| 2048 | 7 | 130 (`0x82`) | `0.05` | `vita-2048-eu-v104/photo-mode.md`, `VitaPhoto_Update` |
| Pulse, Pure | none | none | | no accumulating shot in the original |
| Omega | **checked, applies, not wired** | | | its `InGame Photo` has a motion blur list of its own (above); its frame counts and shutter were not read and shadPS4 has no memory readout |

The shutter is `(v * 0.01)^2 * 0.25` seconds, at most 15 ticks. **HD's ship factor is 2048's `0.05`,
chosen, not measured**: HD's two blurs were read as one shutter, and at `1.0` the craft crosses a held
camera in a fraction of the window and leaves no picture (read: the ship blur shot of the lane's
first run had no craft in it). At `0.05` the window is 0.75 tick at the longest shutter.

**A departure from the ADR's wording, named.** ADR-0087 decision 5 has the probe `Race` moved and the live
race neither ticked nor written. Drawing a second `Race` through the one `Scene` was not what the replay
viewer does (it moves the race on screen), so this does the same: the race on screen **is ticked and
written** by a rewind, and put back to the bit when the mode closes. The proofs are the hash and text ones
below; the price is that the view (camera spring, exhaust, particles) is rebuilt, not kept (after leaving a
rewind of 5 s on HD the picture one tick later differs from a visit that did not rewind by 0.9 percent MAE,
at five ticks 0.3, at twenty 0.1; before `Rewind::end` ran the pre-roll to the live tick it was 10.3, 7.3
and 1.4). The `Timeline` probe holds the keyframes and nothing is drawn from it.

**Rewind** is the race on screen moved through its own recording: the keyframe a pre-roll (60 ticks,
the viewer's own) before the tick, then the ticks up to it through `Race::tick`, drawn and silent, so
the camera spring and the exhaust have settled there. The live race is **put back to the bit** on
leaving: entering takes `Race::snapshot_sim()` and sets the recording aside
(`Race::pause_recording`), leaving restores both. `Keeper` keeps a keyframe a second from the race's
first tick (a few microseconds a second) and starts the second `Race` it seeks with only when a
rewind first asks. With no recording (a race that records nothing) a seek stops at the whole
keyframe at or before the tick and a motion blur is not offered. Every race records now, a modded one included (the REPLAYS
page's `[replay] record`, on by default), so a Single Race rewinds and blurs; with the setting off
the keyframe rule applies.

**What this rests on, two conditions** (kept by ADR-0088, which records this departure from decision 5). Photo mode never offers a take-over: it shows the
past and cannot play from it (a take-over is the replay viewer's, decision 9), and the race resumes exactly
where it was, to the bit (the proofs below).

**The shot** is made of frames, one drawn each frame of the window behind a progress bar over the
picture (not in the file), and **any input abandons it** and writes nothing (2048's own state 3).
Each frame is read back from the presentation target before the grade, as a single shot is, and the
frames are averaged in 16 bits a channel. A drive draws a frame only when asked, so `--drive` asks
for one while a shot is under way (`photo_job` in the state, `drawn/frames`).

- **Motion blur**, chosen, not measured: the frames are spread evenly over the shutter, from
  `shutter` seconds before the shot's tick to the tick, each drawn from the race at that moment,
  between the two ticks around it (`between_ticks`). **Track blur**: the camera rides the craft, so
  the scenery smears and the craft stays sharp. **Ship blur**: the camera holds the pose it has at
  the shot's tick and the craft smears.
- **Depth of field**, chosen, not measured: the same tick drawn 7 times with the eye moved across the
  lens (a centre sample and a ring of six) through an off-axis frustum that holds the focus plane
  across the whole frame (`LensShift`, applied after the blend in `RaceView::view`). **Every frame is
  the single-frame pass at the full aperture, the picture the preview shows, and the ring only
  refines it.** A thin lens has one sharp distance and no widest blur, while HD's curve is sharp over a
  band and stops at a widest blur, so the ring is sized (`shot::ring_radius`) to move the band's ends
  at most 1/4320 of the height (a quarter of a pixel at 1080 lines, half of one at 2160) and no depth
  more than a quarter of the pass's blur there. Compared with the preview (HD, Anulpha Pass, tick 702,
  close lens, 1440x816, over the craft): at the opening values the saved shot differs by a mean of
  0.18 levels, 0.2 percent of pixels by more than 8, detail kept 0.997; at focus 100, 0.22, none over
  8, 0.995. Before, 2.52 and 10.3 percent, and seven ghost craft at focus 100
  ([review](../reviews/2026-11-24-photo-mode-effects-review.md), PF1).
- **The single-frame pass** gathers over the blur that can reach a pixel: an 8x8 tile pass writes
  each tile's widest radius, a second widens it to the tiles a blur reaches from, and the taps (32
  quads of 2x2 pixels on a spiral, so one-pixel detail averages out) spread over that reach. A pixel
  is its own circle's average of what is at or behind it, with nearer surfaces that reach it laid
  over by the share of it they cover, so a blurred near edge thins out over what is behind it.
- **Both on**: the frames of the blur, the lens samples taken in turn.

**Measured** (HD, Time Trial, Anulpha Pass, close lens, tick 702, debug profile (opt-level 2), the
discrete GPU, headless `--drive`, one frame drawn and read back per tick, the 1-minute load average 6.4 to
6.7 on 24 threads): a 120-frame track blur takes **1.97 s at 1280x800, 2.68 s at 1920x1080 and 3.20 s at
3840x2160**, 16 to 27 ms a frame. (An earlier run waited on the shot with `until`, which holds each frame to
16.7 ms: 2.03, 2.11 and 2.82 s, so the wait step sets the floor of that one. At 1280x800 the unpaced figure
sits on that floor too, so the cost there may be lower.) A 60 Hz window draws a frame a tick, so a shot
takes at least 2 s of wall clock there whatever it costs. 2048 (130 frames, 1440x816): 2.2 s paced. Depth
of field, 7 frames: 0.12 to 0.23 s. A rewind seek: 0.6 to 1.3 ms a push. `Setup::clone` at race build, for
the keeper: 0.8 ms on HD, 1.1 ms on 2048, 1.0 ms on Pulse, resident memory +0, +0 and +1.2 MiB (its large
parts are shared, not copied). Frames were read as pictures:
a track blur leaves the hull sharp and the scenery smeared (detail kept, by horizontal gradient:
hull 0.87, scenery 0.27), a ship blur the reverse (hull 0.49, scenery 1.00)
(`photo_mode_ground_truth::a_motion_blur_shot_smears_what_it_should_and_any_input_abandons_it`).

**Not done, named.** ~~**A rewind into a recorded race's first second of pre-roll** hashes differently from the live
run~~ (fixed): landing at 101 with `--autopilot` and at 102 with the throttle held, a Pulse Single Race with no mod
mounted, differed, and landings from 131 on matched. The first diverging field was `RaceSim.original_ai`: `None` in
the live keyframe 0, `Some` in the live race. The session cut that keyframe when it built the race stage, before
the load applied the AI choice (`use_original_ai`, also a campaign's skill scale and the opponent pilot), so a landing
under 120 ticks pre-rolled from it with this project's driver for the opponents; they only start to steer at about
tick 100, so the first 100 ticks agreed. The first keyframe is now cut just before the first tick
(`Keeper::recut_first`; `docs/architecture/replay-timeline.md`), and
`photo_mode_ground_truth::a_race_through_photo_mode_hashes_the_same_at_every_tick_as_one_without` checks it for
the autopilot and the throttle with no mod mounted. **The stage-6 rewind hash test now runs with no mod mounted
too**: it was added when a modded race recorded nothing, so a landing fell on whole keyframes and only the
keyframes were checked; a modded race records now. ~~`--give` tops the pickup up outside the tick, so a rewind does not see it~~ (fixed): the
session's top-up wrote the slot directly, so nothing in the recording said it had happened; a pre-roll
that replayed a second shot found the slot empty and the hash diverged (tick 376 on a Pulse Single Race
with the rocket fired at about tick 300 and again 30 ticks later). It goes through `Race::give_weapon`
now, one `give` event for each top-up, and
`photo_mode_ground_truth::a_race_handed_a_pickup_hashes_the_same_at_every_tick_after_a_rewind` checks the events
and every rewound tick against a race never visited. The shot is 8-bit frames averaged, so a dark gradient the blur flattens shows
contour bands; the single plain frame shows them in the same places (a rewound shot of the start
tunnel does), so they are the frame's. Rewind is not offered from `Race End Photo` or in a split
screen. Omega's blur and 2048's own depth of field law (`(a * 0.01)^2 * 900 + 100`; HD's focus curve
is used) stand as before. Also left open, as before: split screen, the photo
counter stat, saving on a page, a share sheet for a shot, and HD's real `close` rest offset.
A shot at the scene's own pixels is closed: [A shot is drawn at the output's size](#a-shot-is-drawn-at-the-outputs-size).

**Checked against the other lineage.** Speed blur's target (HD) is the zoom ring `oag_post::hd_zoom`
already ports; 2048's `FUN_8112ea02` carries HD's focus formula (the two agree, as above) and Omega's two
effect lists are what the independent rows follow: ported, the same pass runs on all five (screenshots of
each on a race of its own).

## A shot is drawn at the output's size

A saved shot is drawn with the scene at no less than the output's size: a render scale below 100 %
is raised to 100, no spatial or temporal upscaler (FSR 1 and FSR 3 are off for it), and the
anti-aliasing the profile asks for stays (MSAA, and FXAA or SMAA where one is the reconstruction).
Its pixels do not depend on the render scale below 100 or on the upscaler the player plays with.
The player's own **supersampling stays**: 150 % is drawn at 150 % and downsampled to the output by
the presentation blit, which costs no more than the preview already does. The preview is the live
frame and is unchanged. **Chosen, not measured.**

- **One predicate and one function.** While a shot is being drawn (`Session::photo_draws_natively`:
  asked, a job running, or its average waiting for the HUD) `Session::render_profile` returns
  `RenderProfile::for_a_photo` of the player's profile, so the render target, the camera jitter,
  the upscale pass and the timing all follow it. A profile that already draws that way is drawn as
  it was, which is why a default shot is the same file as before (decoded pixels identical against
  `main`, a Pulse single frame and an HD motion blur shot, each with and without the HUD).
- **A short stall, behind the bar.** The reallocation and the redraw stall one frame (the scene
  target, its depth, the MSAA target, HD's bloom chain), so the frame that shows the progress bar
  (`TAKING PHOTO 0 / 1`, any button cancels) is drawn first, and the shot begins on the next. Only a
  shot that is redrawn takes that frame. The race does not step between the two. Measured on the
  discrete GPU, with the file then written uncompressed on the same thread (the log line now reads
  `drawn at the output's size, T from the first frame to the pixels`, and the write is
  [off the frame](../formats/shot-png.md#compression)): a shot asked for at 50 % through FSR 3): Pulse 67 ms at 1080p and 161 ms at 4K, HD 53 ms and
  167 ms; the frame after puts the preview back, a second reallocation. Neither frame is a frame
  time: both are marked `stalled`, which the frame meters and the resolution controller drop, so the
  controller does not learn from the redraw.
- **A shot waiting to be drawn owns the mode**, as an accumulated one does
  (`photo_wants_frames` and `photo_draws_natively` agree): catch-up ticks or a missed frame do not
  let the preview's input reach a shot that is about to be read, and a drive draws a single shot
  with no screenshot asked for.
- **The HUD** is drawn once over the result at the output's size, as for an accumulated shot
  (`photo_hud`).
- **HD's exposure adaptation is kept across the reallocation.** `hd_bloom::Chain::resize` rebuilt
  the 1x1 adaptation with its targets and seeded it again from one frame (`adapt_jump`), as the
  preview was left and as the shot was entered. The Omega tone map and the WO composite keep theirs
  outside the sized state; the HD chain does now (`Lane::adaptation`). Without it an HD shot drawn
  after a reallocation differed from the default's by up to 8 of 255 (a mean of 0.6), the same at
  25, 50, 75 and 150 %, and the preview jumped after every shot.
- **`--from-png`** on a photo draws what the photo text says it was drawn with: the render scale
  and reconstruction of its `[render]` section (a photo's are at least 100 and never an upscaler),
  through the presentation chain and before the grade, with none of the brightness, gamma or screen
  filter of the machine it runs on, whatever render flags that run was given
  (`Cli::photo_profile`, `from_png::draw_as_the_photo_was`). A photo without the section is drawn
  at 100 % with no upscaler. Outside the HUD (which the re-render draws from the race as it stands,
  and a now-playing banner) it differs from the shot in 0.5 % of its pixels, the craft's own
  animation. `reproduce.flags` carry no render flags: they are the compare-page shape (race, camera,
  picture controls, size), and the render is `--from-png`'s.
- **The text says what the shot was drawn with.** A redrawn shot's `[render]` section carries the
  profile it was drawn with (scale 100 or the player's supersampling, no upscaler,
  `render_scale_chosen` false), not the player's; the default shot's text differs from `main`'s only in
  the commit and version (`--png-info` diff).
- **Evidence.** `photo_mode_ground_truth::native_shot`, each on the same race and tick: a Pulse
  single frame (plain and with the HUD), HD's motion blur shot and HD's depth of field shot, in
  half size through FSR 3, 75 % through FSR 1, 100 % through FSR 3, 100 % through FSR 1 and the
  default, are the same file to the bit, except that HD's against the default differs by one level
  of one channel on a few pixels (a mean of 0.01 for the depth of field, 0.0005 for the blur; the
  frame the redraw adds to the adaptation's lerp, probably). FXAA and SMAA at half size are the shots
  they are at 100 %, and neither is the shot with none. 150 % and 200 % are the same with or without FSR 3, and
  neither is the 100 % shot nor the redrawn one. `--from-png` reproduces each, from a run asked for
  half size through FSR 3. Without the profile function the scaled profiles differ from each other by
  a mean of 2 to 6.
- **The preview after a shot** is the preview before it (the live frame at the configured scale
  through the upscaler), with the "PHOTO SAVED" message: no ghost, flash or smear in the frames after
  (three screenshots under half size and FSR 3).
- **Open.** A 2x supersample for the shot alone (the player's own is kept) is not built. The CPU
  governor's lowered shadows or model detail still reach a shot, as they reach the preview.
