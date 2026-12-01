//! Which selection screens list their entries and scroll them.

use oag_game::boot;

/// Only Pure's selection screens list their entries, nine rows at a time
/// (`docs/ui/selection-screens.md`, "Pure's lists scroll"). Pulse's show one entry, on both
/// platforms and on the shared split page, so the scrolling window must never apply to them.
pub(super) fn check_only_pure_lists(name: &str, shell: &boot::Shell) {
    let expected = name.starts_with("pure").then_some(9);
    let track = shell.track_select.as_ref().expect("a track screen");
    let ship = shell.ship_select.as_ref().expect("a ship screen");
    let halves = shell.ship_select_split.iter().flatten();
    for layout in [track, ship].into_iter().chain(halves) {
        assert_eq!(layout.list_rows(), expected, "{name}: {}", layout.title);
    }
}
