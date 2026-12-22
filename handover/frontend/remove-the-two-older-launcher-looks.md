---
status: ready-to-wire
titles: [all]
updated: 2026-12-22
summary: "The chooser still carries its classic cards and its list beside the route look; remove both"
categories: [tooling]
size: M (60)
difficulty: easy (65)
kind: debt
---

# Remove the two older launcher looks

The chooser draws its cards as a route by default (`docs/ui/launcher.md`, "Cards";
`crates/game/src/launcher/route.rs`). Two older looks are still in the tree and are to go:

- **classic**: `[launcher] style = "classic"`, `Launcher::draw_cards` and `layout` in
  `launcher/cards.rs`, with `draw_steam_badge` and the disc glyph (`assets/ui/launcher-disc.svg`).
- **list**: `[launcher] style = "list"` and `--launcher-list`, `draw_list` in `launcher.rs`.

## Open

- **`draw_list` is more than the list.** The first screen (NO GAME YET), every add screen (question,
  progress, report) and the NOTICE are drawn by it, so only its rows can be deleted. Those screens
  still have the old look; restyling them is a separate step and not needed for the removal.
- **The list is the debugging view.** `just launch` and scripts use `--launcher-list`, and it is the
  only screen that shows every image with its file name and every refusal (the cards show at most two
  notes). Decide what replaces that before it goes: a printed listing on the terminal is enough.
- **Tests still build the classic look**: `launcher/cards/tests.rs` calls `chooser(..)` without
  `with_route(true)`, so its click and layout tests cover the classic layout alone.

## Next Steps

1. Make the route the only card layout: drop `is_route`, `with_route` and `Clock::on`, move
   `launcher/cards/tests.rs` onto `route_screen()`'s layout, then delete the classic drawing.
2. Move the list's users (`just launch`, scripts, `crates/game/tests/launcher_cards_ground_truth.rs`,
   the drive page name `launcher-list`, `device_loss.rs`'s flag list) onto the cards or a printed listing.
3. Delete `LauncherStyle`. A `settings.toml` that still says `classic` or `list` must keep loading.
4. Update `docs/ui/launcher.md`, `docs/tools/oag-game.md` and the other pages that name the flag.
