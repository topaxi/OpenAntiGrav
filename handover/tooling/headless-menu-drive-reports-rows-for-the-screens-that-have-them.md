---
status: ready-to-wire
titles: [all]
updated: 2026-12-25
summary: "--drive: prompts, pure-chain, window-layout, seat-assign and campaign report no row list; refused launches show only in the log"
---

# `--drive`: what a script cannot see yet

`oag-game --drive "<steps>" --state-log f.jsonl` runs the real `Session` with no window
(`docs/tools/oag-game.md`, "Driving the menus with no window"; `crates/game/src/app/drive.rs`,
`oag_game::drive`). The race box and RACE REMIX with a `--track-file` race are proven on Pulse by
`crates/game/tests/drive_ground_truth.rs`.

## Open

- **Some screens report no row list.** `prompt`, `window-layout` and `seat-assign` show as
  `screen=<kind>` alone, and `pure-chain`, `campaign` and `join` add only the focused row. A script
  can wait for them and `press` through them but not `select` by id
  (`screen`, `campaign_screen`, `join_screen` in `app/drive.rs`).
- **`string_id` is not reported.** `RowMeta` holds `id` only, and the
  string id is resolved away in `menu/definition`. A row without an `id` is selected by its
  setting key or its action name (`launch_race`), which are language-stable.
- **A refused launch shows only in the log** (`app/session/launch_keys.rs`). START on RACE REMIX
  before the custom-track check finishes logs "cannot race this custom track: still checking the files" and stays on the page;
  the script sees `until stage=race` time out. `set remix.track=...` waits for the checked list,
  which avoids it; the refusal itself is not in the state.
- **`--size` is ignored**: the headless surface is `display.window_size`.
- **Omega menus are not driven by any test** (`drive_ground_truth` covers Pulse, HD, 2048 and Pure);
  `select` probes Down then Right where a screen does not name its buttons, which a strip layout may
  defeat.
- **Methods that panic headless.** `gpu::Host` derefs to the winit window and panics on anything
  it does not override (`set_fullscreen`, `set_resizable`, `request_inner_size`,
  `set_outer_position`: `apply.rs` reaches them when a DISPLAY row changes). Changing a display
  setting from a script is not supported.

## Next Steps

1. Give the prompts, the join screen and the campaign grid row lists in `app/drive.rs`, and a
   campaign ground-truth test that picks a cell by id and checks the launched race.
2. Run `boot; select racebox; press cross; until page=race` on Omega and record what holds.
3. Report a refused launch as a state field (`notice`) so a script can fail on it at once.
