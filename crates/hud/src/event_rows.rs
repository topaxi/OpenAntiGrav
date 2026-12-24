//! Text of 2048's HUD rows that only some races fill: the `TARGET` pair and the ghost's three.

use oag_ui::language::StringTable;

use crate::{Label, Precision, Readout, format_lap_time};

/// Whether `name` is one of this module's widgets; `ghost_rows` is
/// [`crate::text_rules::TextRules::ghost_rows`].
pub(super) fn owns(name: &str, ghost_rows: bool) -> bool {
    matches!(
        name,
        "TargetTimeTxt" | "TargetTime" | "GhostTimeTxt" | "GhostName"
    ) || (name == "GhostTime" && ghost_rows)
}

/// The text of a widget [`owns`] names.
///
/// `HUD_target_time*.xml`'s pair: only a timed `SP.xml` event has a target
/// (`docs/formats/2048-hud.md`, "The TARGET row"). `HUD_lap_ghost.xml`'s three: filled for a
/// loaded ghost (ibid., "The ghost rows").
pub(super) fn text(
    readout: &Readout,
    label: &Label,
    strings: &StringTable,
    precision: Precision,
) -> Option<String> {
    let name = label.name.as_str();
    if name.starts_with("Target") {
        let ticks = readout.target_time_ticks?;
        return match name {
            "TargetTime" => Some(format_lap_time(ticks, precision)),
            _ => crate::draw::caption(label, strings),
        };
    }
    let ghost = readout.ghost.as_ref()?;
    match name {
        "GhostTimeTxt" => Some(strings.get_or_id("GHOST_MY_BEST").to_string()),
        "GhostName" => Some(ghost.name.clone()).filter(|name| !name.is_empty()),
        _ => Some(format_lap_time(ghost.lap_ticks, precision)),
    }
}
