//! `Results`' table, which the disc authors as `<RaceResults>` and native code
//! fills: one column per field, its heading over its value
//! (`docs/ui/endrace-2048.md`, "The Results table").

use oag_ui::font::{Atlas, measure};
use oag_ui::frontend::{Align, Draw};
use oag_ui::language::StringTable;
use oag_ui::screen::argb_to_rgba;

use super::super::modes::Detonator2048Results;
use super::{Layouts, face};

/// The left edge of the first column of a one-row table.
const LEFT: f32 = 186.0;
/// Width the columns share.
const SPAN: f32 = 544.0;
/// Extra width a one-row table shares among its columns.
const ONE_ROW_EXTRA: f32 = 50.0;
/// Between two columns.
const GAP: f32 = 2.0;
/// What a heading leaves of its column.
const HEADING_MARGIN: f32 = 8.0;
/// The headings' centre line.
const HEADING_Y: f32 = 98.0;
/// From one row's centre line to the next.
const ROW_PITCH: f32 = 38.0;
/// The row's bar: `x`, `y`, width, height.
const BAR: [f32; 4] = [183.0, 118.0, 594.0, 36.0];
const FONT: &str = "NEOSANS_BOLD";

/// The draws of a one-row table. A heading wider than its column less eight is
/// scaled down to it, as the original's pen does.
pub(super) fn draws(
    results: &Detonator2048Results,
    layouts: &Layouts,
    strings: &StringTable,
    scales: &[(String, f32)],
    atlas: &Atlas,
) -> Vec<Draw> {
    let columns = results.rows();
    let count = columns.len() as f32;
    let width = (SPAN - count * GAP) / count + ONE_ROW_EXTRA / count;
    let scale = face(scales, FONT);
    let blue = argb_to_rgba(layouts.blue);
    let centred = |x: f32, y: f32, text: String, scale: f32| Draw::Text {
        x,
        y: y - 0.5 * atlas.line_height * scale,
        scale,
        color: blue,
        border: None,
        align: Align::Centre,
        text,
        wrap_width: None,
    };
    let mut out = vec![Draw::Fill {
        rect: BAR,
        color: argb_to_rgba(layouts.white),
    }];
    for (at, (label, value)) in columns.into_iter().enumerate() {
        let x = (LEFT + width * 0.5 + at as f32 * (width + GAP)).trunc();
        let heading = strings.get_or_id(label).to_string();
        let fit = (width - HEADING_MARGIN) / (measure(atlas, &heading) * scale);
        out.push(centred(x, HEADING_Y, heading, scale * fit.min(1.0)));
        out.push(centred(x, HEADING_Y + ROW_PITCH, value, scale));
    }
    out
}
