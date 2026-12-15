---
status: ready-to-wire
titles: [all]
updated: 2026-11-05
summary: "Mods: tracks, craft and pilots read from a mod (the enable switch and the live language rebuild have landed)"
difficulty: medium (30)
---

# Mods and the main menu: what stays open

## Open

- **2026-10-12 `menu-mods`: landed.** Each title's original main menu is data on `Title`
  (`Title::main_menu`, ground truth against every pressing), every row has a stable `id`, this
  project's own rows are the built-in mod `oag-extras`, and a mod is a folder, `.zip` or
  `.oagmod` (deflate, zstd or stored) with `oag-mod.toml`, `menu.toml` and
  `strings/<language>.toml`. Attached rows draw inline (Pulse, Pure, 2048) or revealed below the
  parent (HD, Omega). Permanent write-ups: `docs/architecture/adr/0066-the-menu-is-the-disc-plus-mods.md`,
  `docs/architecture/menus.md` ("The main menu is the disc's, plus mods"), `docs/tools/mods.md`.
- **Only menu rows are read from a mod.** `tracks/`, `craft/` and `pilots/` are reserved names; nothing
  reads them. A mod cannot add a page, a setting, a race mode, a choice row or an action: the closed
  vocabulary is deliberate, opened one kind of content at a time.
- **2026-10-12 `mods-page`: landed.** OPTIONS, then MODS: a read-only page (one MOD row over the list,
  detail lines for the mod it is on, a mod that did not load dimmed with its error). No enable or
  disable. Write-up: `docs/tools/mods.md` ("The MODS page").
- **2026-11-05 `mods-switch`: landed.** The ENABLED row had landed already (ADR-0078, `oag_game::mods::switch`,
  `Session::switch_selected_mod`, `[mods] disabled` by id, `oag-extras` ALWAYS ON). What was open was the
  live LANGUAGE pick: `Session::resupply_language` now rebuilds the tree through `oag_game::menu_tree::rebuilt`
  (shared with the switch) and reopens the menus on the same page and row, so a mod row and the MODS page
  read the new language. Left open: no test reaches the `Session` wiring (it needs a GPU); the seam test is
  `crates/game/tests/mods_menu.rs`.
- **`--menu <file>` takes the file whole**: no title trimming and no mods.
- **`titles` and `oag` in the manifest**: `oag` is checked against the build, `titles` is information and
  filters nothing.
- **The capture path** (`--menu-page`) builds for the title with 2048's update treated as not mounted, since a
  still has no archives.
- **Replays do not say a mod was active.** A menu row cannot change a simulation, so nothing here needs it;
  the header gap ADR-0061 records stays for the content a mod may carry later.
- **The revealed-row keys and placement are chosen, not measured.** No disc authors a second level on the
  main menu. Hardware check on a touchscreen and a real pad: left/right and up/down were walked in
  headless tests only, the pointer through region tests, and the frames are stills.
- **Does 2048's DLC hide the HD and Fury tiles?** Not read. The patch is what grows the grid (four tiles to six);
  `g_bDlc1Mounted`/`g_bDlc2Mounted` are read at dozens of front-end sites and none was traced to
  `GameModeChoice`. A Ghidra `get_xrefs_to` on the two globals, then the tile builders among the readers.
- **HD packs and Pure's packs were not read for a menu**: no HD pack is on this machine and Pure's are
  encrypted and the engine does not decrypt them. The five HD archives agree, and Pulse's and 2048's packs
  carry no menu.

## Next Steps

1. Read `tracks/`, `craft/` and `pilots/` from a mod, one kind at a time, through the layer the disc's
   own archives use (`docs/architecture/asset-layers.md`).
