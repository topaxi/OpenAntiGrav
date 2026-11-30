---
status: measure
titles: [pulse]
updated: 2026-11-30
summary: "Landed: flyby clock, wash, voice-over, SFX fade, ambience, squared effects. Open: tick-0 ~AMB loop, ramp ceiling below slider 100"
categories: [rendering, frontend]
difficulty: medium (30)
---

# The pre-race flyby plays; its leftovers

2026-10-01. The maintainer's play report (the original flies the circuit before a race) was
measured and ported: the camera is `start_grid.vex`'s `grid_camera1` animation, not a `Camera`
node, played for `AnimEnd` seconds or until a held Cross, with the world held at its first tick
(so the countdown and every hash are unchanged). Everything measured is in
[race-intro.md](../../docs/gameplay/race-intro.md) and
[the code page](../../docs/ghidra/functions/psp-pulse-usa/race-intro.md); the camera is
`oag_vex::grid_camera` and `oag_raceplay::intro_camera`; `--no-intro` skips it and
`--intro-ticks N --screenshot` photographs a tick of it.

## Open

The flyby, its panel, its audio and HD's port are on [race-intro.md](../../docs/gameplay/race-intro.md);
HD's lowered grid hover is on [hd-ride-height.md](../../docs/physics/hd-ride-height.md).

- **Panel**: the name draws 2-3 % narrower than the original's, the paragraph's wrap width (450) is
  chosen, and only Single Race and Time Trial were measured.
- **Settle**: the first second differs (the original's craft rises 2.14 to rest, ours stands still).
- **HD hover**: which caller of `Craft_SetState(1)` runs at GO; modes that skip the grid branch
  (`0x000f2390`); whether a respawn's state 0 re-lowers a craft; rivals unmeasured. Pulse's craft update
  was not read for the same branch.
- Clouds read `World::tick`; there is no draw alpha during the flyby.
- **Audio**: which cue the original's `~AMB` loop is; the `~FLYBY_DIST_*` one-shots have no recovered
  trigger; the fade's ceiling at an SFX slider below 100 (ours ramps slider times 0-1); no WAV; a
  circuit whose camera opens near the grid and other modes are unheard.
- The wash frames (`h0103` to `h0125`) fade faster than the executable's 0.7 s.
- **Demo mode** skips the flyby (`g_game_mode == 2`); the byte at mode object `+0x40` that also skips it
  is unread. Only Single Race and Time Trial were captured.
- A fresh menu-walk load on `03_Track` and Metropia reached the intro already in its fade-out substate;
  `01_Track` and `14_Track` were never watched to their end.
- The field of view (`54.309` vertical degrees) is measured, with no derivation.
- **Other titles** ([census](../../docs/gameplay/race-intro.md#other-titles-census-2026-10-07)): HD's
  `START RACE` prompt overlay and its own fov, hold, lock and mode file; Pulse PS2 (same files, watch on
  PCSX2, then widen `PRE_RACE.on`); 2048 (watch on Vita3K); Pure's `StartSequenceCamera`; HD Zone
  (`zone_N/start_grid.vex` has only `camera1_group`).

## Next Steps

1. Identify the tick-0 `~AMB` loop's cue and measure the fade's ceiling at a slider below 100.
2. Re-measure `01_Track` through to its end, and a fresh-load Zone or Eliminator race.
