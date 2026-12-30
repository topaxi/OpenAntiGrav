---
status: ready-to-wire
titles: [all]
updated: 2026-12-02
summary: "Items 1-10 blend now; open: track previews and loading screens untraced, Detonator medal and 2048/Omega flyby unmeasured."
size: S (30)
difficulty: medium (30)
---

# Between-ticks resurvey, 2026-12

Scout read, 2026-12-02, on `main` 379087021. Code reading only: no build, no
run, no emulator. It follows
[`drawing-between-ticks-what-is-still-stepped.md`](drawing-between-ticks-what-is-still-stepped.md)
(the 2026-10-13 survey) and [`docs/rendering/between-ticks.md`](../../docs/rendering/between-ticks.md).

**Claim:** every per-tick pose or scalar the race scene and the front-end
previews draw from either goes through the between-ticks blend (`draw_alpha`)
or is deliberately stepped as listed in `docs/rendering/between-ticks.md`.

**Verdict: false.** Four families are read per drawn frame from state a tick
set, with no blend, and none is in the doc's "Stays stepped" list:

1. the front end. Every menu tween runs on the 60 Hz catch-up loop, the
   craft turn and the flyer cards among them;
2. ~~the Quake road bump: the Pulse ripple (a CPU vertex rewrite) and the
   HD, 2048 and Omega surface uniform;~~ landed, see `docs/rendering/between-ticks.md`;
3. the race-start clocks: the gantry, the countdown art, and the flyby term
   of the world clock;
4. ~~the shield shell colour (its swell is blended).~~ landed.

Blended and clean: the Quake hull and eye lift, HD's time-driven materials,
the spray, the hull shake and the trail hits (see below).

## Why the menus step at 60 Hz

The session frame runs `steps = clock.advance(nanos)` and then `for _ in 0..steps`
(`crates/game/src/app/session/frame.rs:351-381`). `MenuStage::tick` is called
inside that loop with the fixed tick `dt` (`frame.rs:782-789`). The screen tick
(`frame.rs:820`) is in the same loop. So every menu tween advances once per
60 Hz step with `dt = 1/60`, whatever the display does. `dt` is not the real
frame time: `frame.rs:353` is `self.clock.rate().dt()`.

This is the same clock as the race. The gap is only the draw: the menus draw
the state of the last step, with no `interpolation_alpha` passed in (the race
gets its alpha from `TickClock::interpolation_alpha` through
`Race::set_draw_alpha`, `app/race_stage.rs:280`).

## Ranked table

Set = the tick path that writes it. Read = the per-frame reader. Estimates are
estimates, not measured. Size and difficulty: carry, confidence 30 (scout).
"Visible" is at 90-144 Hz.

| # | Item | Set (per tick) | Read (per frame) | Blended | Visible | Fix sketch and estimate |
| --- | --- | --- | --- | --- | --- | --- |
| ~~1~~ | **Done** (`menu-tweens`, `docs/rendering/between-ticks.md`, "The front end"). Front end: craft turn (Ship Select and the craft picker) | `crates/game/src/app/picker_stage/craft.rs:86-100` (`tick_craft(aspect, dt)`, called per step from `crates/game/src/app/menu_stage.rs:424` with the fixed `dt`); `crates/game/src/preview/ship_model.rs:292-322` (`ShipPlayer::tick`) | the picker's craft draw, `crates/game/src/app/picker_stage/craft.rs:93-116` (`pose()` each frame) | no | **high** (the turn holds two or three frames on a 144 Hz panel) | **Not** a free alpha: `dt` is one tick, so the owed-time remainder in `crates/game/src/preview/ship_model/control.rs:136-160` is about zero on every call. Plumb the clock's `interpolation_alpha()` to the menu draw, keep the previous step's pose, and blend (as `hd-srgb-pair-leftovers.md` item 6 already sketches: "a few hours"). Captures: `FitMotion::stepped` (`menu_page.rs:1109-1131`) is a separate path. |
| ~~2~~ | **Done** (`menu-tweens`). Front end: flyer cards (the swing) | `crates/game/src/app/campaign_stage.rs:481-493` (`tick_cards(dt)`, called per step from `menu_stage.rs:372-373`) | the flyer draw, per frame (not traced in full) | no | **high** on the campaign's flyer row | As item 1: the same alpha plumbing. The swing's previous yaw is a few fields. |
| ~~3~~ | **Done** (`menu-tweens`; the tournament table and the Pure chain's list and description are discrete by design, `docs/rendering/between-ticks.md`, "The front end"). Front end: campaign footer ticker, the menu change tween, the pure chain's choice and art, the tournament table | `campaign_stage.rs:496` (`tick_ticker`); `crates/game/src/app/menu_stage.rs:343-349` (`change.tween.advance(dt)`); `crates/game/src/app/session/pure_chain.rs:118-132`; `crates/game/src/app/race_stage/endrace.rs:405-414` (via `session/endrace.rs:488`) | each screen's draw, per frame (not traced in full) | no | med-low (stepped art and text fades) | The same family. One change covers all: pass the frame alpha to the menu draw, blend the previous step's state, snap on a screen change. A few days across the family. Track previews and loading screens were not traced; any tween advanced in `MenuStage::tick` steps. |
| ~~4~~ | **Landed 2026-12-02.** Quake road bump, Pulse (CPU ripple) | the wave is the sim's `world.quake` (`crates/weapons/src/projectile/quake.rs:60`, `SPEED_UNITS_PER_SECOND = 270`, 4.5 units a tick); Pulse builds the ripple at `crates/raceplay/src/load/pulse_psp.rs:45`; QUAKE LIFTS SHIPS dresses Pulse/Pure's road with HD's law at `crates/raceplay/src/load/ripple.rs:327-331` | `crates/raceplay/src/scene/frame/road.rs:40-49` (`Wave::at(wave.progress, wave.direction, wave.age)` from `race.core.sim.world.quake`) into `crates/raceplay/src/quake_ripple.rs:255-300` (`Ripple::update`, every frame) | no | **med** (a 4.5-unit step a tick on a bump up to 12 units high; the front edge judders) | Keep the previous `Wave` (centre, amplitude, half-width) in `RaceView` as the poses are kept; blend by alpha; snap on a wave's start or end. `Ripple::update` already runs per frame, so the cost does not change. 2-4 hours, with a continuity test. View side only. |
| ~~5~~ | **Landed 2026-12-02.** Quake road bump, HD, 2048, Omega (uniform) | `crates/raceplay/src/weapons/visuals/quake.rs:165-204` (`advance_quake_visual`, run from `crates/raceplay/src/tick.rs:579-581` under `draws()`), into `view.quake_surface` | `crates/raceplay/src/effects.rs:629-633` (`quake_wave`) into `crates/raceplay/src/scene/frame.rs:522` (`QuakeWave`, per frame). 2048 and Omega take the same path: `crates/2048/src/lib.rs:271`, `crates/omega/src/lib.rs:268` | no | med (the same bump, on HD and the 2048 and Omega road) | Blend the `QuakeWave` fields (`point_a`, `point_b`, `offset`, `up`) between the previous and current tick, snap when either side is off. About two hours. |
| ~~6~~ | **Done** (`race-start-clocks`, `docs/rendering/between-ticks.md`, "The race-start clocks"). Gantry (race start and finish) | `crates/raceplay/src/gantry.rs:855-865` (`race_clock`: the raw tick, through `BoardTracker`) | `crates/raceplay/src/scene/frame.rs:643-646` (`gantry.write(..., clock)`, per frame) | no | med, **unverified**: if the gantry's animation tables move during the countdown, they step | Sample `race_clock` at `tick + alpha` the way `clock_seconds` does (`between_ticks.rs:568-572`). Trace the gantry's animation continuity first (one capture, two alphas). Half a day. |
| ~~7~~ | **Done** (`race-start-clocks`, `docs/rendering/between-ticks.md`, "The race-start clocks"). Countdown art and the medal widget | `crates/game/src/app/race_stage.rs:934` and `:964` (`world.tick as f32 / 60`); `crates/game/src/hud_countdown.rs:296-300` | the countdown's per-frame draw | no | med-low (the countdown's `Anim Transform` steps; the gate that shows it stays discrete) | Read `Race::clock_seconds()` (`between_ticks.rs:568`) for the seconds; keep the raw tick for the gate. One hour; a capture at alpha 1 must hash the same. |
| ~~8~~ | **Done** (`race-start-clocks`, `docs/rendering/between-ticks.md`, "The race-start clocks"). Flyby term of the world clock | `crates/raceplay/src/between_ticks.rs:580-594` (`flyby_seconds`, whole ticks, "steps at the 60 Hz tick (no draw alpha of its own)") | `world_clock_seconds` into `scene/frame.rs:365-366` (texture scroll, anim nodes) | no, during the flyby (the world is held, so the whole clock is the stepped term) | low-med (scroll and anim nodes step during the flyby, while the camera is blended) | Blend the flyby term the way the world clock is blended: `(ticks - (1 - alpha)) / 60` while the intro steps. One to two hours. Not listed in `between-ticks.md`; it should be listed or fixed. |
| ~~9~~ | **Landed 2026-12-02.** Shield shell colour | `crates/raceplay/src/effects.rs:1244-1251` (`advance_shields`, per tick with `sim.dt`); `crates/fx/src/shield.rs:464-534` | `crates/raceplay/src/scene/frame.rs:831-841` (`shell.tint(state.shell_colour())`, per frame) | no (the swell is blended, `between_ticks.rs:486-494`) | low (a fade of tenths of a second) | Blend the colour as the swell is, from the previous tick's `shell_colour` in the captured pose (`between_ticks.rs:739`). Flicker stays stepped. Under an hour. |
| 10 | Enhanced weather splashes (known open item 1) | `crates/raceplay/src/scenery_fx/splash.rs:134-161` (`advance`, `spawn`, per tick) | `crates/raceplay/src/effects/vertices.rs:105-110` into `splash.rs:169-207` (`extend_vertices`, reads `splash.age`) | no (confirmed) | med-low | Draw at `age + draw_alpha / 60` (analytic motion). Half a day. No new facts. |
| 11 | Rain and snow fields, cloud sprites, the reticle's own chase, particle size and colour | per tick | per frame | no | low-med | Listed as stepped by choice in `between-ticks.md` ("Stays stepped"). Confirmed; no action. |

## Checked and blended (no action)

- **Quake hull lift and the QUAKE LIFTS SHIPS lift.** Set per tick in
  `QuakeFx::advance` (`crates/raceplay/src/weapons/visuals/quake.rs:77-86`,
  `tick.rs:577`) and in `ship.quake_lift` (`crates/weapons/src/projectile/quake.rs:326-351`).
  Read through `wave_ride` (`quake.rs:97-110`) inside `drawn_model`
  (`crates/raceplay/src/correction.rs:366-376`). `drawn_model` is captured per
  tick (`between_ticks.rs:735`) and blended by `ship_between`
  (`between_ticks.rs:681-690`, read from `models.rs:253-254`). The camera's
  ride is baked into the tick's view (`camera.rs:745-770`, `tick_view_unshaken`),
  so `RaceView::view` blends it. The eye lift (`cockpit_quake_lift`) follows.
- **HD time-driven materials 35-39.** The programs are `PROGRAM_LAYER_OPACITY`
  35 (`crates/mesh/src/mesh/emissive.rs:257`), `PROGRAM_CROWD_BUSTLE` 36
  (`:252`), `PROGRAM_OMEGA_GLASS_FRESNEL` 37 (`:261`) and `PROGRAM_CAP_SCROLL`
  39 (`:266`); the startbeam is `cf_startbeam_glow` (`vertex_scroll.rs:50`).
  They ride the scene clock `seconds` (`crates/raceplay/src/scene/frame.rs:365-366`),
  which is `Race::world_clock_seconds` (`between_ticks.rs:593-594`), which is
  `Race::clock_seconds` (`between_ticks.rs:568-572`, blended). **Not a tick
  count.** Caveat: I did not trace each program's shader to that `seconds`;
  program 35 (layer opacity) may read no clock at all.
- **Spray (enhanced water).** Emitters are built per tick
  (`crates/raceplay/src/scenery_fx.rs:335`, `scenery_fx/spray.rs:320-345`) from
  `body_between` (`spray.rs:331`); the particles move on the GPU. Blended.
- **Hull shake.** `advance_hull_shakes` runs per tick
  (`crates/raceplay/src/stage/hooks.rs:108`); `hull_shake_of` is read inside
  `drawn_model` (`correction.rs:371`). Blended with the hull.
- **Trail hits.** Spawns are per tick (`crates/raceplay/src/effects.rs:949-1000`),
  discrete by design; the particles blend. The red trail-hit line's fade end
  (`crates/fx/src/exhaust/centre_line.rs:62-81`) goes through the ribbon's
  fractional-age path (landed 2026-10-27); not checked further.
- **Scenery effects step** (`effects.rs:1258`, `world.tick / 60`) is a per-tick
  simulation step of the placed effects, not a draw read. Clean.
- **Extension channel starts** (`crates/raceplay/src/extensions.rs:1462-1474`)
  return the integer tick a channel fired at, plus the flyby term. The
  scenery animation then reads the blended clock minus that start. Clean for
  the blend, but item 8's flyby term still steps inside it.
- **Screen wash** (`effects.rs:665`): flashes are discrete by design
  (`between-ticks.md` lists flashes and washes as stepped). No action.

## How to measure

- Items 1-3 (front end): a `--menu-page` still at two alphas is not enough (the
  menus draw the last step). Measure the per-frame change of the craft's yaw
  at a 144 Hz frame limit with the window, or a headless frame sequence with
  the frame clock fed fixed periods. Number that should move: the yaw delta
  between two frames inside one step, from zero to a third of the step's delta.
- Item 4 (Pulse road bump): `--race --screenshot --draw-alpha A` at `A` = 0,
  0.25, 0.5, 0.75 on a Pulse race with a fired Quake (`--ticks` at launch).
  Number: a fixed vertex's height per alpha; it should move continuously.
- Item 5: the same on HD (`QuakeWave.point_a`, read from the uniform).
- Read-only check that holds today: `cargo nextest run -p oag-raceplay between_ticks`.

## Risks

- Items 1-3 are front end. Captures that draw the menus at alpha 1 must hash
  the same before and after (`menu_page.rs`, `preview_pass.rs`). None touches
  the simulation (`oag-core`, `oag-physics`, `oag-gameplay`, `oag-ai`,
  `oag-race`, `oag-formats`).
- Items 4 and 5 are the same bump on two code paths. Blending one does not
  blend the other. The Pulse and QUAKE LIFTS SHIPS road is Pulse's ripple
  law; HD, 2048 and Omega's is the shader uniform. The 2048 and Omega rule
  (CLAUDE.md, "A 2048 finding is checked against Omega") applies to item 5:
  the road's law is HD's, shared by both.

## Open

- Items 1-3 are done: the menu draw gets the frame alpha (`MenuStage::draw_alpha`) and each
  state keeps its previous step or is read part of a step back.
- The front-end census is partial. Track previews and loading screens were
  not traced; any tween advanced in `MenuStage::tick` steps.
- Items 6-8 are done. Not measured: Detonator's medal and the flyby term on Omega and 2048.

## Next Steps

1. ~~Front end (items 1-3)~~ **Done**: craft turn, flyer swing, page-change tween, footer ticker and the
   Pure chain's picture draw between steps; the tournament table, the Pure list and description are
   discrete in the original. Track previews and loading screens were not traced.
2. ~~**Pulse road bump (item 4)**, then **HD and 2048/Omega (item 5)**~~: landed.
3. ~~Race-start clocks (items 6-8)~~: measured stepped and wired (`race-start-clocks`).
4. ~~**Shield colour (item 9)**~~: landed.
