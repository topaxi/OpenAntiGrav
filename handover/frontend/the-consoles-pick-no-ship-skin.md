---
status: ready-to-wire
titles: [pulse]
updated: 2026-12-27
summary: "PSP and 3DS have no skin row in Team Selection and paint no skin, so their Eliminator also flies team colours"
categories: [rendering]
---

# The consoles pick no ship skin

## Open

- **No skin row.** Team Selection on the PSP and 3DS shows one fixed row only for
  a mode's own craft (`ports/n3ds/drive/src/team_select.rs`). The desktop's row
  is built by `oag_raceplay::ship_select::livery_row::ship_livery`.
- **The default pick needs no paint.** "Classic" is an empty value: the desktop
  applies no skin for it (`crates/game/src/app/picker_stage/read.rs`,
  `painted_skin`), and the hull draws its own file's textures. It is not the
  first `PI_ModelSkin`, which is "Alternative". From behind, Classic shows the
  hull's olive spine; the page's front quarter view shows mostly blue.
- **Eliminator differs (read in code, not seen on a console).** The desktop forces
  `title.race.eliminator_skin` onto every craft
  (`crates/raceplay/src/load/skin.rs`, `forced`, then `oag_livery::load`). No
  port calls `oag_livery`, so both consoles fly the team paints there.
- **Memory is not measured.** A skin replaces four of the hull's texture slots at
  their own size (`oag_mesh::mesh::ship_skin`), so painting in place should add
  nothing to what stays loaded. Reading the `.dat` while the page is up has a
  cost on both consoles that nobody has measured.

## Next Steps

1. Paint the forced Eliminator skin on both consoles, through the shared rule in
   `load/skin.rs` and `oag_livery::ship_skin::apply`.
2. Add the row to the consoles' Team Selection from `ship_livery`, so names,
   locks and Zone's fixed row are the desktop's.
3. Read one skin at a time once the cursor rests on it, and keep only the raced
   one. Record bytes and read time on the PSP.
4. Pass the pick to the race as `options.skin` does on the desktop.
