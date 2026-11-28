---
status: ready-to-wire
categories: [frontend, tooling]
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-11-28
summary: "ADR-0087: stages 1 to 6 landed, the viewer and photo mode switch both ways and share their keys (ADR-0088); stage 7 take-over is next"
size: XL
difficulty: hard
---

# A replay and photo mode share one `Timeline`

[ADR-0087](../../docs/architecture/adr/0087-a-replay-and-photo-mode-share-one-timeline.md) is **accepted** (2026-11-07),
with its take-over hold decided (decision 9: at most one second after GO, ended by the stick or an airbrake). Every size
and cost is measured on all five titles by `crates/raceplay/src/tests/replay_timeline_cost.rs`, an `#[ignore]`d sweep run
with `OAG_SWEEP=1 OAG_SWEEP_TITLE=<title>`.

## Open

- **Replay and photo mode switch both ways: landed** (`replay-photo-switch`,
  [ADR-0088](../../docs/architecture/adr/0088-the-replay-viewer-and-photo-mode-switch-both-ways.md)). The viewer's PHOTO chip or SELECT
  opens photo mode at its tick; photo mode's PLAY row (effects panel, under REWIND) plays the recording on from the
  scrub over a live race or a replay; leaving a mode opened from a replay continues the replay from the scrub; a live
  race resumes to the bit. The CIRCLE leak (the leave tick ran `Race::tick` on a stale snapshot) is fixed.
  **The binding lane landed** (`replay-photo-bindings`, ADR-0088's plan; [photo mode](../../docs/ui/photo-mode.md), "Controls",
  and [replays](../../docs/ui/replays.md)): L1/R1 previous and next craft on both screens (the viewer follows it through
  `Race::set_seat`, view-only), SQUARE the HUD in the viewer, L2/R2 a view-side scrub (photo mode: a full R2 is PLAY),
  the right stick read view-side (photo mode zooms and tilts, the viewer jogs), none of it in `InputSnapshot`. **ADR-0088
  misnames the stick layout as HD's** (right orbits, left pans and zooms); HD's measured layout is built (left stick and arrows
  orbit, SQUARE pans, right stick Y zooms; right stick X tilt is chosen), in one function (`oag_raceplay::photo::roles`).
  The scrub speeds, the jog and PLAY on a full R2 are chosen. A scrub seeks every frame, so a held trigger runs at the seek's
  cost. Not run on a real pad (the right stick and triggers are injected by `--drive`: `rstick`, `lstick`, `pull`).
- **A rewind into the first second of pre-roll: fixed** (`photo-mode-rewind-hash`). The live keyframe 0 was cut at the
  race stage's build, before the AI choice, so `original_ai` was `None` in it and `Some` live; a landing under 120
  ticks pre-rolled with another driver (diverged at 101 with `--autopilot`, 102 with the throttle held). It is cut
  just before the first tick now (`Keeper::recut_first`). The stage-6 hash test and the PLAY test run with no mod
  mounted. ~~`--give` writes the pickup outside the tick and outside the recording~~ fixed (`give-outside-tick`): the
  session's top-up goes through `Race::give_weapon`, one `give` event each; a rewound `--give` race hashes as the live one.
- **Storage gaps (maintainer, 2026-11-09: recorded, not scheduled).** `auto/` is the 20-file, 32 MiB ring and
  `saved/` (KEEP) is never pruned; a pose track is about 1.4 KB/s for 8 craft at Venom, 2 KB/s at Phantom, so a race
  is about 200-300 KB and the one-hour cap about 7 MB (`docs/formats/replay-file.md`). Open: (1) **no KEEP on a phone
  or the web** (`replays::SAVES` is false there, so only the ring exists); (2) **the ring's limits are fixed**, no
  setting raises the 20 files.
- **Over a live race PLAY is photo mode's playback, not the viewer's screen** (ADR-0088, decision 1); a viewer over a
  live race is not built.
- **The viewer's photo mode** offers no blur rows (no keyframes of the race it moves) and is refused in POSE VIEW.
- **Stage 7, `take-over`, is next** (decision 10's text). Stages 3 and 5, its dependencies, have landed.
- **An ADR is owed for photo mode's rewind.** Stage 6 moves the live race on screen and restores it to the bit, departing
  from decision 5's probe. The maintainer accepted that on two conditions, both on `docs/ui/photo-mode.md`: photo mode
  offers no take-over, and the race resumes exactly where it was. ADRs are immutable, so a short new ADR records the
  departure for photo mode alone.
- **Campaign replays (fixed 2026-11-08, `replay-fix`).** Five campaign recordings from the maintainer's Steam Deck could not
  be watched. `Mode::from_name` skips Tournament, so `Mode::from_recorded_name` reads a header. The campaign launch's AI
  tuning and finished-craft thrust were never recorded, so `[options] campaign_skill` carries them. There is no back-compat
  (unreleased; the maintainer deletes the old files). The five Deck files are no longer a test (old recordings are unsupported across hash changes).
  `replay_viewer_ground_truth::a_campaign_race_recorded_from_the_menus_reproduces` passes with `data/dlc` mounted.
  `docs/formats/replay-file.md` names `campaign_skill` and Tournament.
- **Viewer blur (fixed, `replay-fix`).** "LOD and blur all over the place" was motion blur history surviving a seek, so the
  landing frame smeared the whole screen. A seek now restarts the history and counts as a camera cut. No LOD difference
  was found. Open: at 2X and 4X a frame spans 2 to 4 ticks, so blur is stronger there. The maintainer's idea of rendering
  the landing frame from ticks X-3 to X is not built: the frame lands sharp instead.
- **Seen in the viewer's frames (checked, `replay-polish-docs`):** ~~the transport rows overlap the HUD's lap and
  position readouts~~ they do not on Pulse at 1440x816 (PSP aspect), on the PS2 aspect or at 1024x768 free; the chips
  were narrowed from 50 to 46 units before this was checked. ~~The HUD's `current` read `0.04.7` at `0:11`~~ the HUD's
  lap clock is right: lap 1 starts at the first start-line crossing, tick 413 in a pad run (141 ticks after the 272-tick
  countdown), so tick 660 to 719 reads 4.1 to 5.1 s; a test asserts the HUD clocks after a seek equal the live race's
  (`docs/ui/replays.md`, "The screen"). The bar's dark band at the bottom clipped the foot of the HUD's `current` time and covered the
  shield percentage (PSP aspect): ~~fixed~~, the bar is now under the keys at the top, inside the chip row's width
  (`docs/ui/replays.md`, "The screen"). **Open:** the mismatch banner is full width and lies over the lap box on
  the PS2 aspect; a key line in a language longer than English could run wider than the chip row.
- **The Steam Deck tick is not measured.** The command is in the ADR (decision 3). The design needs `tick_sim_only` at or
  under about 280 us there.
- **Whether a fresh `Race` derives `capture_results` and `wreck_ended_tick`** at a take-over after a finish. The plan
  refuses those moments; a stage-7 lane may lift that.
- **Stage 2 landed** ([replay file](../../docs/formats/replay-file.md)): `HEAD` names its schema, `[setup]` and `[options]` rebuild the
  race (`oag_raceplay::rebuild`; tick-zero hash proved for Time Trial, Speed Lap and Single Race on all five titles), `EVNT`
  carries `pilot_assist` and `give`, `[fork]` is read. **Not in `[setup]`, so not claimed:** Zone, Eliminator, Tournament,
  Head to Head, split-screen and multi-window (`seat_picks`, several people), Race Remix, DLC and foreign tracks, campaign
  events (`grid_teams`), capture aids (`pose`, `field`), network and modded races. A recording of one of these may be written
  and its rebuild is refused by the tick-zero hash, never played wrong.
- **Stage 3 landed** ([the timeline](../../docs/architecture/replay-timeline.md)): `Timeline`, keyframes, the ceiling, the
  opening pass, the desync state. A seek reproduces a pad-flown Single Race on all five titles, and split screen on Pulse (two
  people, Head to Head) once `start_recorded` seats `Header::slots`. Its page's "Open" lists what stage 5 inherits: the probe's
  `results` and `wreck_ended_tick` after a seek back, quiet `step`, and `follow_devices` as an unrecorded writer of `controllers`.
- **Stage 5 landed** ([the replay page](../../docs/ui/replays.md)): every race the session hands over is recorded to `auto/`
  (a 20-file, 32 MiB ring), the REPLAYS page (WATCH, KEEP, DELETE), the viewer over a `Timeline` with a bar showing the built
  prefix, the mismatch banner, `Audio::rebuild_race_sfx`, the 60-tick pre-roll, WATCH REPLAY on the Pulse and HD/Fury
  end-of-race menus, and `[replay] record`. POSE VIEW (the viewer past the last agreeing second, on the `POSE` chunk, named end
  at the one-hour cap) is built. Open: split-screen craft cycling in the viewer. Found on the way: a seed above `i64::MAX` made a header unreadable (about half of all
  recordings, ghosts included); a front-end race needs the original AI's request in `[options]`; `follow_devices` is now the
  `controller` event; a DLC pack mounted on the machine fields other hulls, so a rebuild mounts the reader's own.
- **The end-of-race row, still absent** ([the replay page](../../docs/ui/replays.md), "The end-of-race row"):
  - **2048**: the `EndRace` pages end in a strip of two icon tiles (`oag_ui_screens::endrace::touch::Button`,
    `RestartRaceTouchButton` and `QuitTouchButton`). A third tile needs an icon the screen does not author for it, a
    place in the strip, the cursor's third stop and a `Session::tick_endrace_touch` arm. Omega ships 2048's file
    byte-identical and draws no end menu at all, as does Pure.
  - **Network races** (LAN, online) offer no row: `Session::watch_last_race` does not drop the link and
    `finish_loading` takes the `self.net` branch before the viewer's. Offering it needs a decision on leaving the room
    to watch. Not run live.
  - **Leaving the viewer is back on the finished race's end menu** (watched from an end menu), or on REPLAYS
    (watched from the list). The watch is pushed over the finished race and popped on EXIT, so a mid-Tournament
    leg offers the row too. **Acceptance met**: after watching a mid-Tournament leg, the leg's end menu returns with
    NEXT RACE, and the tournament continues at the next leg with its standings intact
    (`drive_ground_truth::tournament::a_tournament_leg_watched_again_comes_back_to_its_next_race`, Pulse PSP EU).
    **Mapped (`nav-stack-map`), steps 1 to 4 landed:** [navigation map](../../docs/architecture/navigation-map.md),
    "The case ADR-0099 was for";
    [ADR-0099](../../docs/architecture/adr/0099-a-run-context-and-an-activity-stack-own-navigation.md). The run
    context owns the launch slots and the tournament (`crates/game/src/app/run_context.rs`); one activity stack
    (`crates/game/src/app/activity_stack.rs`) replaced `Session::stage`, `suspended_race`, `parked_menu` and
    `return_to_replays`. WATCH from REPLAYS over a paused split race resumes it to the bit
    (`replay_viewer_ground_truth::a_race_paused_under_the_menus_survives_a_watch_from_replays`).
    **Step 5 landed with its fallback**: WATCH REPLAY sheds the finished race's scene and EXIT hands the viewer's
    back (no load), so HD/Fury on the S21 reaches the viewer and returns to the end menu (3 of 3; it was killed 3 of
    3 with the race held whole). Held cost now about 650 MiB on HD (was 1.6 GiB), 40 on Pulse;
    [memory](../../docs/architecture/memory.md), "After: the scene shed", and its Open bullets (a paused race keeps
    its scene under a watch from REPLAYS). **WATCH REPLAY now loads nothing**: the watch borrows the finished race's
    scene and overlays and starts a race again from the photo keeper's setup, sharing its banks and particle library
    ([replays](../../docs/ui/replays.md), "WATCH REPLAY without a load"; Pulse 1.0 to 2.2 s to 0.05 to 0.23 s, HD
    2.8 to 6.2 s to 0.06 to 0.12 s, frames byte-identical). The loading fallback stays for network races and the web.
    **Open (HD Single Race frames):** the watch built from a finished HD Single Race differs from a loaded watch
    for its first ~25 s: 165 px (max 10/255) at sim tick 60 and 718 px (max 14/255) at 1,500, a faint speckle
    near a distant craft and on the track far ahead; identical from 4,500 and on the end menu after EXIT.
    Deterministic (6 runs); Pulse Single Race and both titles' Time Trial are byte-identical. It needs the
    finished race's end-menu frame drawn (without it, identical), so it is scene state that frame leaves.
    Ruled out by frames: `LodGroup` reset, the projected-hull shadow cache, the gantry board trackers, a full
    camera `History` reset, the watch race built from a fresh load's setup and view, HUD hidden, shadows off,
    multiplayer tags off. Leads not yet tried: per-craft exhaust/trail/plume history, between-ticks
    interpolation state, post temporal history, particle pools. Reproduce with the walk in
    [replays](../../docs/ui/replays.md), "WATCH REPLAY without a load", `set race.mode=single_race`, against
    a `main` build.
- **Stage 4 landed** ([the replay file](../../docs/formats/replay-file.md), "The pose track"): `POSE`, every
  craft refined to 0.05 unit and 0.5 degree, captured a segment at a time. 156 to 176 B a craft a second at Venom on all
  five titles (Phantom, first 6,000 ticks: 197 to 263; 4.5 percent over the ADR's Venom row: the sweep stored no key index), a respawn bounded to the same error on all five,
  an unknown chunk skipped. `PoseTrack::pose(craft, at: f64)` is the reader stage 5 builds POSE VIEW on.
- **Stage 6 landed** ([photo mode](../../docs/ui/photo-mode.md), "Accumulated shots and rewind"): `Keeper`
  (keyframes from the first tick, the probe on the first visit), `Rewind` (the race on screen moved through its
  recording and put back to the bit), the shot plan (HD 120 and 2048 130 frames, 7 of depth of field) and the
  scrub row. It plays the race's own recording, which every race has now (REPLAYS lane); a race with
  recording off or a modded race rewinds to whole keyframes.
- **Unstaged:** replays of modded races, replays written by `oag-server`, multi-seat take-over.

## Next Steps

1. ~~Stages 1 to 5~~ landed. Zone, Eliminator and one-person Head to Head reproduced 752 ticks on Pulse through WATCH; the
   replay file still claims only the table in its page.
2. ~~Stage 6 `photo-rewind`~~ landed.
3. Stage 7 `take-over`, as the ADR orders it.
4. ~~The photo-mode rewind ADR~~ landed as ADR-0088; ~~`replay-file.md` for `campaign_skill` and Tournament~~ landed.
5. ~~Leaving photo mode with CIRCLE reaches the race as an absorb press~~ fixed (ADR-0088, decision 5).
6. ~~The binding lane~~ landed; then stage 7.
