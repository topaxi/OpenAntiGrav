//! A network Tournament on the built-in table: the race's own board and the running standings,
//! three seconds each, under a hint that says how to go on (`docs/networking/tournament.md`,
//! "Between legs"). For a title whose races end on this table: 2048, whose own end screens sum
//! up one racer.

use oag_ui::frontend::{Align, Draw};
use web_time::Instant;

use super::{
    BORDER, CAPTION, PAD, PANEL, PANEL_W, PANEL_X, PANEL_Y, PLAYER, POS_X, TEXT, TIME_X,
    craft_column,
};

/// Seconds a page stays up: Pulse's own toggle, as on HD's results (`EndRaceResults_Update`,
/// `0x088da530`).
const PAGE_SECONDS: f32 = 3.0;

/// One line of the standings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// Who, as the table's craft column says it.
    pub label: String,
    /// Points so far.
    pub points: u32,
    /// A person flying on this machine.
    pub player: bool,
}

/// What the table adds in a Tournament.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    /// Best total first.
    pub standings: Vec<Standing>,
    /// The standings page's title.
    pub heading: String,
    /// The hint while another race follows; `None` on the last, which keeps the table's own.
    pub next: Option<String>,
}

/// A [`Series`] on screen.
#[derive(Debug)]
pub(super) struct Pages {
    pub(super) series: Series,
    pub(super) since: Instant,
}

impl Pages {
    /// Whether the standings are up now.
    pub(super) fn standings_shown(&self) -> bool {
        (self.since.elapsed().as_secs_f32() / PAGE_SECONDS) as u32 % 2 == 1
    }
}

/// The standings page, in the table's own panel and rows.
#[must_use]
pub fn standings_list(series: &Series, line_height: f32, hint: &str) -> Vec<Draw> {
    let line = (line_height + 2.0).max(10.0);
    let header_y = PANEL_Y + PAD + line * 1.6;
    let first_row_y = header_y + line * 1.4;
    let hint_y = first_row_y + series.standings.len() as f32 * line + PAD;
    let mut out = vec![Draw::Fill {
        rect: [PANEL_X, PANEL_Y, PANEL_W, hint_y + line + PAD - PANEL_Y],
        color: PANEL,
    }];
    let text = |x: f32, y: f32, align: Align, color: [f32; 4], text: String| Draw::Text {
        x,
        y,
        scale: 1.0,
        color,
        border: Some(BORDER),
        align,
        text,
        wrap_width: None,
    };
    out.push(text(
        PANEL_X + PANEL_W / 2.0,
        PANEL_Y + PAD,
        Align::Centre,
        TEXT,
        series.heading.to_uppercase(),
    ));
    for (x, align, caption) in [
        (POS_X, Align::Right, "POS"),
        (craft_column(), Align::Left, "CRAFT"),
        (TIME_X, Align::Right, "POINTS"),
    ] {
        out.push(text(x, header_y, align, CAPTION, caption.to_string()));
    }
    for (index, row) in series.standings.iter().enumerate() {
        let y = first_row_y + index as f32 * line;
        let color = if row.player { PLAYER } else { TEXT };
        out.push(text(POS_X, y, Align::Right, color, (index + 1).to_string()));
        out.push(text(
            craft_column(),
            y,
            Align::Left,
            color,
            row.label.clone(),
        ));
        out.push(text(TIME_X, y, Align::Right, color, row.points.to_string()));
    }
    out.push(text(
        PANEL_X + PANEL_W / 2.0,
        hint_y,
        Align::Centre,
        CAPTION,
        hint.to_string(),
    ));
    out
}
