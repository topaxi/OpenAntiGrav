---
status: ready-to-wire
titles: [all]
updated: 2026-12-02
summary: "Claim false: Quake road bump, craft-select turn, menu tweens and shield colour step at 60 Hz; hull lift and HD clock materials blend."
size: S (30)
difficulty: medium (30)
---

# Between-ticks resurvey, 2026-12

Scout read, 2026-12-02, on `main` 73bc1415b. Code reading only: no build, no
run, no emulator. It follows
[`drawing-between-ticks-what-is-still-stepped.md`](drawing-between-ticks-what-is-still-stepped.md)
(the 2026-10-13 survey) and [`docs/rendering/between-ticks.md`](../../docs/rendering/between-ticks.md).

**Claim:** every per-tick pose or scalar the race scene and the front-end
previews draw from either goes through the between-ticks blend (`draw_alpha`)
or is deliberately stepped as listed in `docs/rendering/between-ticks.md`.

**Verdict: false.** Three families are read per drawn frame, from state a tick
set, with no blend, and none is in the doc's "Stays stepped" list:

1. the Quake road bump (2048, Omega and HD) and its lift of the road surface;
2. the front-end per-tick tweens: the craft turn on Ship Select and the craft
   picker, and the Pure chain's choice and art follow;
3. the shield shell colour (the swell is blended, the colour is not).

Everything in the race scene named in item 1 of the brief is blended except
item 1's road. The Quake hull and eye lift, the HD time-driven materials and
the spray are blended.

Two notes that change the reading of the brief:

- **The menus run on the same 60 Hz catch-up clock as the race.** The screen
  tick runs once per catch-up step (`crates/game/src/app/session/frame.rs:347-352`,
  screen tick at `:820`), so `1.0 / 60.0` in the menu tweens is the right
  per-tick step, not a frame-rate bug. The menu tweens are a per-tick family
  drawn per frame with no blend, which is the same gap as the picker.
- **HD's Quake hull lift is blended, not stepped.** `drawn_model` (which
  folds `wave_ride` in) is captured per tick and blended by `ship_between`.

## Ranked table

Columns: item, where it is set, where it is read, blended, player-visible at
90-144 Hz, fix sketch and estimate. Estimates are estimates (not measured).
Size and difficulty: carry, confidence 30 (scout).

| # | Item | Set in (per tick) | Read in (per frame) | Blended | Visible 90-144 Hz | Fix sketch and estimate |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Front-end craft turn: Ship Select and the craft picker, every title with a ship law (the `ShipControl` law) | `crates/game/src/preview/ship_model/control.rs:136-160` (`advance`: an owed-time loop runs `frame()` once per `FRAME_SECONDS`, `pose` is the last step); `crates/game/src/preview/ship_model.rs:292-322` (`ShipPlayer::tick`) | the picker's craft draw, `crates/game/src/app/picker_stage/craft.rs:93-116` (reads `ship_player` / `pose()` each frame) | no | **high** (the turn steps at 60 Hz: two or three frames held on a 144 Hz panel) | Keep the pose of the last two owed steps; lerp by `owed / FRAME_SECONDS`, which `advance` already holds, so the alpha is free. Keep captures at alpha 1 (`menu_page.rs:1109-1131` uses `FitMotion::stepped`, a separate path). Half a day to a day with a capture hash check. **No sim.** |
| 2 | Quake road bump on the road surface (2048, Omega, HD) | `crates/raceplay/src/weapons/visuals/quake.rs:165-204` (`advance_quake_visual`, run from `crates/raceplay/src/tick.rs:579-581`); the bump's own position is `world.quake` (`crates/weapons/src/projectile/quake.rs:60`, `SPEED_UNITS_PER_SECOND = 270`, so 4.5 units a tick) | `crates/raceplay/src/scene/frame/road.rs:40-49` (`Wave::at(wave.progress, wave.direction, wave.age)` from `race.core.sim.world.quake`, per frame into `Ripple::update`); `crates/raceplay/src/effects.rs:629-633` (`quake_wave`) into `crates/raceplay/src/scene/frame.rs:522` | no | **med** (a 4.5-unit step per tick on a bump up to 12 units high; the front edge judders at 144 Hz) | Keep the previous `Wave` (centre, amplitude, half-width) and the previous `QuakeWave` in `RaceView`, the way the poses are kept; blend by alpha; snap on a wave start or end (`None` on either side). Cost: unchanged (`Ripple::update` already runs per frame). 2-4 hours with a test that a tick boundary is continuous. **View side only.** |
| 3 | Shield shell colour (`shell_colour`, `colour`) | `crates/raceplay/src/effects.rs:1244-1251` (`advance_shields`, per tick with `sim.dt`); `crates/render/src/shield.rs:464-534` | `crates/raceplay/src/scene/frame.rs:831-841` (`shell.tint(queue, state.shell_colour(), ...)` per frame) | no (the swell is blended: `between_ticks.rs:486-494`, `shield_scale_of`) | low (fade of a few tenths of a second; steps are small) | Blend the colour the same way the swell is (previous tick's `shell_colour` in the captured pose, `between_ticks.rs:739`). Flicker stays stepped (a per-frame random draw in the original). Under an hour. |
| 4 | Enhanced weather splashes (known open item 1, `weather-enhanced` lane) | `crates/raceplay/src/scenery_fx/splash.rs:134-161` (`advance`, `spawn`, per tick) | `crates/raceplay/src/effects/vertices.rs:105-110` (gated by `enhanced_weather()`) into `splash.rs:169-207` (`extend_vertices`, reads `splash.age`) | no (confirmed) | med-low | Draw at `age + draw_alpha / 60` (the motion is analytic: age and gravity). Half a day. Already on the 2026-10-29 thread; no new facts. |
| 5 | Pure chain choice follow and art advance, the Pure menu | `crates/game/src/app/session/pure_chain.rs:118-132` (per catch-up tick, `1.0 / 60.0`) | the screen's draw, per frame (not traced in full) | no | low-med (stepped art and description) | Same family as item 1 (a per-tick menu tween drawn per frame). Blend the tween's previous state or leave as a deliberate stepped menu. Scope unknown. |
| 6 | Endrace tournament table toggle | `crates/game/src/app/race_stage/endrace.rs:405-414` (`tick_tournament_table`, per tick via `session/endrace.rs:488`) | the results draw, per frame (not traced) | no | low | As item 5. |
| 7 | HD rain and snow fields, cloud sprites, reticle chase, particle size and colour | per tick | per frame | no | low-med | Listed as deliberately stepped in `between-ticks.md` ("Stays stepped"). Confirmed; no action. |

### Checked and blended (no action)

- **Quake hull lift and the QUAKE LIFTS SHIPS lift.** Set per tick in
  `QuakeFx::advance` (`crates/raceplay/src/weapons/visuals/quake.rs:77-86`, run
  from `tick.rs:577`) and in `ship.quake_lift` (`crates/weapons/src/projectile/quake.rs:326-351`).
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
  They read the scene clock `seconds` (`crates/raceplay/src/scene/frame.rs:365-366`),
  which is `Race::world_clock_seconds` (`between_ticks.rs:593-594`), which is
  `Race::clock_seconds` (`between_ticks.rs:568-572`, blended with `draw_alpha`).
  **Not a tick count.** Caveat: I did not trace every program's uniform to
  that `seconds`; program 35 (layer opacity) may not read a clock at all.
- **Spray (enhanced water).** Emitters are built per tick
  (`crates/raceplay/src/scenery_fx.rs:335`, `scenery_fx/spray.rs:320-345`) from
  `body_between` (`spray.rs:331`), and the particles move on the GPU
  (`between_ticks.rs` particle shift). Blended.
- **Hull shake.** `advance_hull_shakes` runs per tick
  (`crates/raceplay/src/stage/hooks.rs:108`); `hull_shake_of` is read inside
  `drawn_model` (`correction.rs:371`), so it blends with the hull.
- **Trail hits.** Spawns are per tick (`crates/raceplay/src/effects.rs:949-1000`),
  discrete by design; the particles blend. The red trail-hit line's fade end
  (`crates/fx/src/exhaust/centre_line.rs:62-81`) is reached through the
  ribbon's fractional-age path (landed 2026-10-27), not checked further.
- **Flyer cards.** `tick_cards(dt)` and `tick_ticker(dt)` take the real frame
  `dt` (`crates/game/src/app/menu_stage.rs:372-373`, `campaign_stage.rs:481-493`),
  so they are smooth at any rate. Not a between-ticks item.
- **Gantry.** `gantry_seconds` is stored per tick (`between_ticks.rs:599`) and
  the gantry board's panels move on a frame index (`crates/raceplay/src/gantry/board.rs:266`,
  `frame / 60`). Lights are discrete by design. Whether the panel slide is
  continuous was not checked; low.
- **Screen wash.** `screen_wash` (`effects.rs:665`, colour per frame). Flashes
  are discrete by design (`between-ticks.md` lists flashes and washes as
  stepped). Low; no action.

## How to measure

- Item 1 (craft turn): screenshot pair at the same tick, alpha `0.25` and
  `0.5`, through `--menu-page` (a still), plus a frame-sequence capture through
  `--draw-alpha` if the picker is reachable headless. Number that should move:
  the per-frame yaw delta on the picker craft; today it is 0 between frames
  inside one tick. Do not run an emulator for this.
- Item 2 (road bump): `--race --screenshot --draw-alpha A` at `A` = 0, 0.25,
  0.5, 0.75 on an HD race with a fired Quake (`--ticks` at the wave's
  launch). Number: the road's vertex height at a fixed vertex, per alpha. It
  should move continuously, not in 4.5-unit steps.
- Read-only checks: `cargo nextest run -p oag-raceplay between_ticks` (no
  GPU).

## Risks

- Items 1 and 5-6 are front end. Captures that draw the menu at alpha 1
  must hash the same before and after (`menu_page.rs`, `preview_pass.rs`).
  None of these touch the simulation (`oag-core`, `oag-physics`, `oag-gameplay`,
  `oag-ai`, `oag-race`, `oag-formats`).
- Item 2 touches the road ripple, which is shared by HD, 2048 and Omega
  (the Quake's `quake` vertex). The 2048 and Omega rule (CLAUDE.md, "A 2048
  finding is checked against Omega") applies: the road's law is HD's.

## Open

- Item 2, the Quake road bump, is the largest blend gap found in the race
  scene. Its sim state is `world.quake`; the blend belongs in the view.
- Item 1, the craft turn, is the same family as
  [`hd-srgb-pair-leftovers.md`](hd-srgb-pair-leftovers.md) item 6, which asks
  for the same thing. The owed-time remainder gives the alpha for free.
- Menu tweens (items 5-6) are a family, not two items. The full list was not
  enumerated; the scout read only the Pure chain and the tournament table.
- Item 3, the shield colour, and item 4, the splashes, are small.

## Next Steps

1. Blend the craft turn (item 1) from the owed remainder, behind a capture
   check. Lane: `oag-wire`, sonnet or opus; half a day.
2. Keep the Quake road bump's previous wave in `RaceView` and blend it
   (item 2). Lane: `oag-wire`; 2-4 hours.
3. Enumerate the front-end tweens (items 5-6) with a census in
   `crates/game/src/app/session/` and decide each: blend, or stepped by
   choice (write the choice into `between-ticks.md`). Lane: `oag-docs` or
   `oag-scout`, haiku-capable.
4. Shield colour (item 3) with the swell's pattern: under an hour, bundle with item 2.
