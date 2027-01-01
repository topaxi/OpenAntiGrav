---
status: ready-to-wire
titles: [pulse, pure]
updated: 2027-01-01
summary: "PSP still duplicates shared n3ds-drive flows; both ports duplicate racebox/pause/finished/weapons glue, #[path] includes, and CI helpers"
categories: [tooling, frontend, rendering]
size: L (50)
difficulty: medium (60)
kind: debt
---

# Console ports: code deduplication candidates

Review of the `consoles` branch against `main` (`3eba7f9ab4`). `ports/n3ds/drive` (`n3ds-drive`)
and `ports/n3ds/pack` (`oag-console-pack`) already share most console logic across `ports/n3ds/app`
and `ports/psp/race`. The items below are the remaining concrete duplications, grouped by owner and
payoff. No behaviour changes are proposed; each item keeps 32-bit, `no_wgpu`, and PSP RAM constraints
intact.

## Open

### Group 1 — PSP not yet using existing `n3ds-drive` abstractions (highest ROI)

1. **Unified campaign screens (`n3ds_drive::campaign_screens::Campaign`).**
   - Shared: `ports/n3ds/drive/src/campaign_screens.rs` (`Campaign`, `Look`, 179L), used by
     `ports/n3ds/app/src/campaign.rs` (`Screens`, 365L).
   - Duplicated on PSP: `ports/psp/race/src/front/chain.rs` (`ChainPages`, `Asked`, 312L) and the
     separate `CampaignPages` / `open_campaign` / `update_campaign` / `draw_chain` branches in
     `ports/psp/race/src/front.rs`.
   - Switching PSP to `campaign_screens::Campaign` removes `front/chain.rs` and the dual-path
     plumbing in `front.rs`.

2. **Pure unlock reveal state machine (`n3ds_drive::pure_reveal::Between`).**
   - Shared: `ports/n3ds/drive/src/pure_reveal.rs` (`Between`, `Reveals`, 181L), used by
     `ports/n3ds/app/src/reveal.rs` (`Reveal`, 102L).
   - Duplicated on PSP: `ports/psp/race/src/front/reveal.rs` (`Reveal`, 90L) reimplements the
     `unread` / `pages` / `press` state machine directly over `Reveals`.

3. **HUD `Fit` and boost-smear shift caching (`painter.rs`).**
   - Shared/3DS: `ports/n3ds/drive/src/painter.rs` (767L: `Fit`, `moved`, `Kept`/`Copies`).
   - Duplicated on PSP: `ports/psp/race/src/painter.rs` (658L: `Fit`, `shifted`/`place`, `Kept`).
   - Export and reuse `Fit` directly from `n3ds_drive::painter`, and extract the translation-only
     boost-smear shift cache helper.

4. **`Shell` field mirroring in PSP `Front`.**
   - `ports/psp/race/src/front.rs` (1,290L) loads `n3ds_drive::shell::Shell` (639L) and unpacks
     ~18 fields onto `Front` solely so it can drop `sheet` and `archives` to save RAM.
   - Adding `Shell::release_load_buffers()` (or splitting retained metadata from load-time
     sheet/archives buffers) lets PSP hold `Shell` directly.

### Group 2 — Duplicated between `ports/n3ds/app` and `ports/psp/race`

5. **End-of-race `Finished` dispatch and `next_circuit`.**
   - 3DS: `ports/n3ds/app/src/finished.rs` (160L: `Finished`, `CupModel`, `read_pages`, `has`,
     `next`).
   - PSP: `ports/psp/race/src/front.rs` (`Finished`, `finished`, `refresh`, `finished_list`),
     `ports/psp/race/src/pause.rs`, and `ports/psp/race/src/front/craft.rs`.
   - Lift the pure `Finished` wrapper and `next_circuit` dispatch into `n3ds-drive`.

6. **Racebox (`Track` <-> `Team` -> `Race`) state machine.**
   - 3DS: `ports/n3ds/app/src/racebox.rs` (345L: `RaceBox`, `open_track`, `open_team`).
   - PSP: `ports/psp/race/src/front/racebox.rs` (302L: `RaceBox`, `Open`, `Asked`) and
     `ports/psp/race/src/front/team.rs` (343L: `Chooser`, `TeamPages`, `Asked`).
   - Lift the pure transition and error-policy state machine into `n3ds-drive`, leaving texture and
     band uploads per console.

7. **In-race pause and end-of-race flow controller.**
   - PSP: `ports/psp/race/src/pause.rs` (312L: `Pausing`, `Press`).
   - 3DS: inlined inside `ports/n3ds/app/src/race.rs` (`run()`).
   - Lift the platform-agnostic `Flow` + `Pause` + `Finished` + `ViewPick` coordinator into
     `n3ds_drive::pause`.

8. **Weapon model culling (`Weapons::seen` / `Standing`).**
   - 3DS: `ports/n3ds/app/src/weapons.rs` (145L: `KINDS`, `Standing`, `Weapons::seen`).
   - PSP: `ports/psp/race/src/weapons.rs` (168L: `NAMES`, `Standing`, `Models::seen`).
   - Lift matrix gathering, reach/stretch computation, and frustum culling into `n3ds-drive` or
     `oag-raceplay::weapon_poses`.

9. **`settings.toml` and `records.toml` wrappers.**
   - Settings: `ports/n3ds/app/src/picks.rs` (79L, uses `oag_raceplay::front::Kept`) vs
     `ports/psp/race/src/settings.rs` (82L, re-declares `Settings` manually with `serde`/`toml`).
     Unify PSP on `Kept`, layering only `power`.
   - Records: `ports/n3ds/app/src/records.rs` (159L) vs `ports/psp/race/src/records.rs` (279L) both
     wrap `n3ds_drive::records::Records` with `Keeper` (`change`/`file`/`locked` -> `saver::lost`)
     and `SAVE_TEST`. Move the non-platform `Keeper` logic into `n3ds_drive::records`.

10. **Cross-crate `#[path = ...]` includes.**
    - `ports/n3ds/app/src/camera.rs` (90L) is included via `#[path]` in 5 places across `n3ds` and
      `psp` with shim files `ports/n3ds/app/src/camera_math.rs` (8L) and
      `ports/psp/circuit/src/math.rs` (27L). Move it into `oag-console-pack` (`ports/n3ds/pack`).
    - `ports/n3ds/app/src/moving.rs` (210L) is included via `#[path]` in
      `ports/psp/race/src/main.rs`. Move it into `n3ds-drive` (or `oag-console-pack`).
    - `ports/psp/circuit/src/{compact,gu,math,pack_file}.rs` are included via `#[path]` in
      `ports/psp/race/src/main.rs`. Extract them into a small `psp-gu` lib crate.

### Group 3 — Overlap with desktop `crates/` and structural cleanup

11. **Front-end host controllers vs `oag-game`.**
    - `ports/n3ds/drive/src/{shell,menu,campaign,pure_campaign,team_select,track_select,results,pure_results,loading,saving,locks,naming,warning}.rs`
      parallel host glue in `crates/game/src/app/*_stage.rs` because `oag-game` links `wgpu`/`winit`.
    - Gradually lift pure state machines into `oag-ui-screens` or `oag-raceplay` (behind existing
      `no_wgpu` features).

12. **Copied rendering constants from `wgpu`-coupled crates.**
    - Bloom constants (`BUFFER`, `LEVELS`, `TAPS`, `REACH`, `STRENGTH`) in
      `ports/n3ds/drive/src/glow.rs` copy `oag_post::bloom`; move pure constants to `oag-hud` or
      `oag-display`.
    - Weapon stand-in lighting (`AMBIENT`, `TOWARDS`) in `ports/n3ds/app/src/weapons.rs` copies
      `oag-mesh-render`'s `shade.wesl`; move pure constants to `oag-mesh`.

13. **`n3ds-drive` naming and boundary.**
    - Because both consoles depend on `n3ds-drive`, split out 3DS-only modules (`minimap.rs` +
      `minimap/{sheet,style}.rs`, 1,054L; PICA vertex emission in `painter.rs`, 767L) or rename
      the crate to match the console-neutral `oag-console-pack` convention.

14. **Legacy `.pack` path in `ports/psp/race`.**
    - PSP races now load directly from ISO `.vex` (`ports/psp/race/src/disc.rs`), yet still carry
      `scene.rs` (247L), `compact.rs` (401L), `pack_file.rs` (49L), and `Weapons::Packed`, while
      `ports/n3ds/packer/src/psp.rs` (198L) still emits PSP `.pack` assets (~850+ LOC combined).
    - Retire the `.pack` path from `ports/psp/race` (and optionally `packer/src/psp.rs`) if only
      `ports/psp/circuit` still uses it.

### Group 4 — Minor internal and infrastructure deduplications

15. **Internal `ports/psp/` duplicates.**
    - `mask_float_traps()` inline MIPS assembly is duplicated in `ports/psp/circuit/src/main.rs`,
      `ports/psp/physics/src/console.rs`, and `ports/psp/race/src/main.rs`.
    - `reference.rs` extraction from `crates/physics/tests/determinism.rs` is duplicated in
      `ports/psp/physics/build.rs` and `ports/psp/race/build.rs`.

16. **Web converter CI and upload scripts.**
    - `.github/workflows/pages.yml` duplicates the `wasm-bindgen` + `binaryen` (`wasm-opt`)
      download step between the `build` and `converter` jobs; extract a shared helper script so
      version bumps live in one place.
    - `scripts/upload-web-converter.sh` and `scripts/upload-web-modules.sh` repeat the `wrangler r2
      object put` wrapper (~15L each).

17. **`vex::classes_of` -> `quake::batch_offsets` walk.**
    - `crates/raceplay/src/load/ripple.rs` (`movable_batches`, ~35L) and
      `crates/mesh/src/mesh/batch_placement.rs` (`batch_placements`, ~35L) share the same node/batch
      walk. `batch_placements` could reuse the span-only `mesh_batch_spans` walk when only counts
      and headers are needed.

## Next Steps

1. Start with Group 1 (items 1–4): smallest risk and highest payoff, reusing code that already
   lives in `n3ds-drive`.
2. Tackle Group 2 (items 5–10) as focused refactors, moving `camera.rs` into `oag-console-pack`
   and `moving.rs` into `n3ds-drive` to remove cross-crate `#[path]` includes.
3. Confirm whether PSP races still need `.pack` support (item 14) before retiring `scene.rs` and
   `packer/src/psp.rs`.
4. Fold Groups 3–4 (items 11–13, 15–17) into touching lanes as those crates and scripts are edited.
