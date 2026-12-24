//! `Results`' table, which the disc authors as `<RaceResults>` and native code
//! fills: one column per field, its heading over its rows
//! (`docs/ui/endrace-2048.md`, "The Results table").

use oag_ui::font::{Atlas, measure};
use oag_ui::frontend::{Align, Draw, Placed};
use oag_ui::language::StringTable;
use oag_ui::screen::argb_to_rgba;

use super::super::modes::{Detonator2048Results, TouchResults, ZoneBattle2048Results};
use super::{Layouts, Tone, face};

/// The left edge of the first column of a one-row table.
const LEFT: f32 = 186.0;
/// The same of a table of several rows, which has the places left of it.
const LEFT_PLACED: f32 = 236.0;
/// The places' centre line.
const PLACE_X: f32 = 208.0;
/// The widest a place is drawn.
const PLACE_WIDTH: f32 = 42.0;
/// The `ER_TEAM` cell's two 64 texel emblems, drawn at this scale.
const EMBLEM: f32 = 64.0 * 0.8;
/// How far left of the team emblem the class emblem starts.
const CLASS_DX: f32 = 40.0 * 0.8;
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

/// The draws of the mode's table.
pub(super) fn draws(
    results: &TouchResults,
    tone: Tone,
    layouts: &Layouts,
    strings: &StringTable,
    sprites: &dyn Fn(&str) -> Option<Placed>,
    scales: &[(String, f32)],
    atlas: &Atlas,
) -> Vec<Draw> {
    match results {
        TouchResults::Detonator(results) => one_row(results, layouts, strings, scales, atlas),
        TouchResults::ZoneBattle(results) => {
            let pen = Pen {
                scale: face(scales, FONT),
                atlas,
            };
            field(results, tone, &pen, layouts, strings, sprites)
        }
    }
}

/// The table's face.
struct Pen<'a> {
    scale: f32,
    atlas: &'a Atlas,
}

impl Pen<'_> {
    /// `text` centred on `x, y`, scaled down where it is wider than `width`, as the
    /// original's pen does.
    fn centred(&self, at: [f32; 2], width: f32, color: u32, text: String) -> Draw {
        let fit = width / (measure(self.atlas, &text) * self.scale);
        let scale = self.scale * fit.min(1.0);
        Draw::Text {
            x: at[0].trunc(),
            y: at[1] - 0.5 * self.atlas.line_height * scale,
            scale,
            color: argb_to_rgba(color),
            border: None,
            align: Align::Centre,
            text,
            wrap_width: None,
        }
    }
}

/// A Zone Battle: the places, then `PRO_TAG`, `ER_TEAM`, `IG_HUD_ZONES` and
/// `ER_PERF_ZONE`, a bar per craft with the player's in the verdict's colour
/// (`FUN_810ce17a`).
fn field(
    results: &ZoneBattle2048Results,
    tone: Tone,
    pen: &Pen<'_>,
    layouts: &Layouts,
    strings: &StringTable,
    sprites: &dyn Fn(&str) -> Option<Placed>,
) -> Vec<Draw> {
    let width = SPAN / 4.0 - GAP;
    let column = |at: usize| LEFT_PLACED + at as f32 * (width + GAP);
    // The first column is wide and drawn from the same left edge as the others.
    let name_width = 1.5 * width - 40.0;
    let name_x = column(0) + name_width * 0.5;
    let heading = |x: f32, width: f32, id: &str| {
        let text = strings.get_or_id(id).to_string();
        pen.centred([x, HEADING_Y], width - HEADING_MARGIN, layouts.blue, text)
    };
    let mut out = vec![heading(name_x, name_width, "PRO_TAG")];
    for (at, id) in [(1, "ER_TEAM"), (2, "IG_HUD_ZONES"), (3, "ER_PERF_ZONE")] {
        out.push(heading(column(at) + width * 0.5, width, id));
    }
    for (index, row) in results.rows.iter().enumerate() {
        let drop = index as f32 * ROW_PITCH;
        let y = HEADING_Y + ROW_PITCH + drop;
        let (bar, ink) = match (row.player, tone) {
            (false, _) => (layouts.white, layouts.blue),
            (true, Tone::Pass) => (layouts.pass, layouts.white),
            (true, Tone::Elite) => (layouts.elite, layouts.white),
            (true, _) => (layouts.orange, layouts.white),
        };
        out.push(Draw::Fill {
            rect: [BAR[0], BAR[1] + drop, BAR[2], BAR[3]],
            color: argb_to_rgba(bar),
        });
        let place = match row.place {
            1 => "IG_HUD_1ST".to_string(),
            2 => "IG_HUD_2ND".to_string(),
            3 => "IG_HUD_3RD".to_string(),
            place => format!("IG_HUD_{place}TH"),
        };
        let place = strings.get_or_id(&place).to_string();
        out.push(pen.centred([PLACE_X, y], PLACE_WIDTH, ink, place));
        let name = match &row.name {
            Some(name) => name.clone(),
            None => strings.get_or_id(&row.team).to_string(),
        };
        out.push(pen.centred([name_x, y], name_width - HEADING_MARGIN, ink, name));
        let logo_x = column(1) + width * 0.5 - 9.0;
        for (src, x) in [(&row.logo, logo_x), (&row.class_icon, logo_x - CLASS_DX)] {
            if let Some(placed) = src.as_deref().and_then(sprites) {
                out.push(Draw::Sprite {
                    // Centred on the row: **chosen**, the original's `y` is not read.
                    rect: [x.trunc(), y - EMBLEM * 0.5, EMBLEM, EMBLEM],
                    uv: placed.sheet_rect([0.0, 0.0, placed.width as f32, placed.height as f32]),
                    color: argb_to_rgba(0xffff_ffff),
                });
            }
        }
        let zone = format!("{}.{}", row.tenths / 10, row.tenths % 10);
        out.push(pen.centred([column(2) + width * 0.5, y], width, ink, zone));
        let perfect = row.perfect.to_string();
        out.push(pen.centred([column(3) + width * 0.5, y], width, ink, perfect));
    }
    out
}

/// The draws of a one-row table. A heading wider than its column less eight is
/// scaled down to it, as the original's pen does.
fn one_row(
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
