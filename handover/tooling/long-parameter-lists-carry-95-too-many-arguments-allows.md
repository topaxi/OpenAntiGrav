---
status: ready-to-wire
titles: [all]
updated: 2026-12-22
summary: "148 too_many_arguments exemptions left; scene chain, Stage, weapon builders and menu screen renders done; next ui-screens/src/endrace/draw.rs"
size: L (35)
difficulty: medium (35)
kind: debt
---

# Long parameter lists carry 95 `too_many_arguments` allows

2026-11-02, `debt-survey`. `rg 'allow\(clippy::too_many_arguments'` finds 95 sites: `oag-raceplay` 36,
`oag-game` 25, `oag-post` 7, `oag-mesh` 7, `oag-fx` 6, `oag-sound` 4, `oag-weapons` 3, `oag-ai` 3. Each one
silences the lint instead of bundling what travels together.

Worst read: `crates/raceplay/src/scene/viewports.rs:135` `render_view` takes `device`, `queue`,
`encoder`, `view`, `race`, `window`, `slot`, `area` (a 4-tuple), `fov`, `cull`, `pvs_cull`,
`anim_seconds`, `shadows`, `zone_spectrum`, `shared`, `effects`: 17 parameters, four of them `bool`.
`render_viewports` (`:202`) and `render_window` (`:263`) repeat most of the list. Other 8+ parameter
public functions: `game/src/preview.rs` (4), `game/src/render.rs` (3), `game/src/app/race_stage/endrace_touch.rs` (3).
A boolean-heavy call site (`..., true, false, None, ...`) cannot be read without the signature.

## Why it hurts

Adding one input means editing every signature in the chain and every call site; the compiler cannot
catch two swapped `bool`s; the same parameter group is re-decided in each function.

## Open

- Which groups recur (GPU handles `device, queue, encoder`; view settings `fov, cull, pvs_cull, shadows`;
  window identity `window, slot, area`). Count by reading the 95 signatures: unmeasured.
- Whether some bools are really modes (an enum) rather than flags.

## Next Steps

1. ~~`scene/viewports.rs`~~ (2026-12-20): `render_view`, `render_viewports`, `render_window`,
   `render_window_views` and `render_slots` take `Gpu` (device, queue, target), `Encoding` (a `Gpu`
   and the caller's encoder), `Placement` (window, area, shared), `ViewSettings` (`scene/frame.rs`,
   now public, with `camera_jitter` kept only there) and `WindowEffects` (which now also carries
   `view_timers`). `RaceStage::render_window` followed. 169 exemptions remain in 109 files
   (`just check-too-many-args`); the next group is `Scene::render` itself (17 parameters, the
   same `ViewSettings` fits its first seven) and `RaceStage::render`.
   Then `Scene::render`, `Scene::finish_view` and `RaceStage::render` (2026-12-20, `scene-params`):
   `Scene::render` and `RaceStage::render` take `Encoding`, the viewport, `ViewSettings` and
   `WindowEffects` (its `motion_blur` and three timestamp pairs); `RaceStage::render_window` takes
   `Encoding` too; `finish_view` takes the `OverScene` the flare passes already used. 166 exemptions
   remain in 109 files.
   Then `RaceStage::warm_up` (2026-12-21) takes `WarmUp` (target, size, viewport and the four
   view settings a caller decides; not a `ViewSettings`, whose other four fields it forces), and
   the RACE AGAIN and Watch callers share `Session::warm_up_kept`. 164 exemptions remained.
   `scene/split_record.rs`, `scene/behind_glass.rs` and `scene/weapon_models.rs` followed
   (2026-12-21, `args-scene`): `SplitViews`, `WeaponSources` and `WeaponWrite` are new;
   the glass and weapon builders take a base `mesh_render::BuildOptions` (`early::Targets`) and
   the glass cull is `drawable::TrackCull`. 154 exemptions remained.
   `Stage::race` then took the `RaceStageArgs` of `build_race_stage` (`args-stage-race`), and
   `Stage::race_loading` a `RaceLoadingArgs` (`args-race-loading`; it shares no field with
   `RaceStageArgs`). 152 exemptions remained.
   Then the four page renders of `game/src/app/menu_stage/screens.rs` (2026-12-22,
   `args-menu-screens`) take `scene/viewports.rs`'s `Encoding` and a new `PageBehind` (viewport,
   shown, frozen_race, ticker_tips). 148 exemptions remain in 102 files. The next group: the six
   draw lists of `ui-screens/src/endrace/draw.rs` (`results_draw_list` and its five siblings),
   which share `layout`, `skin`, `frame`, `strings`, `backdrop`, `race_behind` and `sprites`.
2. Delete each `allow` as its signature falls under 8 arguments (`self` counts); the ratchet fails
   on slack, so lower its row in `scripts/check-too-many-args.py` in the same change.

Verify: `just lint`, `just gate-affected`, and the render ground-truth tests of the touched crate.
The numbers must be bit-identical: this is a signature change only.
