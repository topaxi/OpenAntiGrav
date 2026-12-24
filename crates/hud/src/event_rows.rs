//! Text of 2048's HUD rows that only some races fill: the `TARGET` pair.

use oag_ui::language::StringTable;

use crate::{Label, Precision, Readout, format_lap_time};

/// `HUD_target_time*.xml`'s pair: only a timed `SP.xml` event has a target, so both halves are
/// empty everywhere else (`docs/formats/2048-hud.md`, "The TARGET row").
pub(super) fn target(
    readout: &Readout,
    label: &Label,
    strings: &StringTable,
    precision: Precision,
) -> Option<String> {
    let ticks = readout.target_time_ticks?;
    if label.name == "TargetTime" {
        Some(format_lap_time(ticks, precision))
    } else {
        crate::draw::caption(label, strings)
    }
}
