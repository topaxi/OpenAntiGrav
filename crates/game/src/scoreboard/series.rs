//! A network Tournament on the built-in table: the race's own board and the running standings,
//! three seconds each, under a hint that says how to go on (`docs/networking/tournament.md`,
//! "Between legs"). For a title whose races end on this table: 2048, whose own end screens sum
//! up one racer.

use oag_ui::frontend::{Align, Draw};
use oag_ui_screens::endrace::FieldRow;

use super::{
    BORDER, CAPTION, PAD, PANEL, PANEL_W, PANEL_X, PANEL_Y, PLAYER, POS_X, TEXT, TIME_X,
    craft_column,
};

/// Seconds a page stays up: Pulse's own toggle, as on HD's results (`EndRaceResults_Update`,
/// `0x088da530`).
const PAGE_SECONDS: f32 = 3.0;

/// [`PAGE_SECONDS`] in the session's ticks.
const PAGE_TICKS: u32 = (PAGE_SECONDS * 60.0) as u32;

/// Ticks the final standings are on screen before a confirm may leave them: three seconds.
/// Chosen (`docs/networking/tournament.md`, "The final standings").
pub const FINAL_HOLD_TICKS: u32 = 180;

/// One line of the standings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// The position, equal points sharing one, as HD's standings number them.
    pub place: u8,
    /// Who, as the table's craft column says it.
    pub label: String,
    /// Points so far.
    pub points: u32,
    /// A person flying on this machine.
    pub player: bool,
}

/// The table's lines for `rows` (`crate::results_tables::standings_rows`, best first): a
/// person by name, or by the seat they fly as the race's own table has them, and every other
/// craft by its team, whose name `team_name` gives.
#[must_use]
pub fn standings_of(rows: Vec<FieldRow>, team_name: impl Fn(&str) -> String) -> Vec<Standing> {
    let points: Vec<u32> = rows
        .iter()
        .map(|row| row.score.map_or(0, |score| score.points))
        .collect();
    rows.into_iter()
        .zip(&points)
        .map(|(row, &own)| {
            let label = match (row.name, row.seat, row.team) {
                (Some(name), ..) => name.to_uppercase(),
                (None, Some(seat), _) => format!("P{seat}"),
                (None, None, Some(team)) => team_name(&team).to_uppercase(),
                (None, None, None) => "YOU".to_string(),
            };
            let ahead = points.iter().filter(|&&other| other > own).count();
            Standing {
                place: u8::try_from(ahead + 1).unwrap_or(u8::MAX),
                label,
                points: own,
                player: row.player,
            }
        })
        .collect()
}

/// What the table adds in a Tournament.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    /// Best total first; empty until the server's result is in, and the race's own page alone shows.
    pub standings: Vec<Standing>,
    /// The standings page's title.
    pub heading: String,
    /// The hint while another race follows, blank until Cross takes a person on; `None` on the
    /// last, which keeps the table's own.
    pub next: Option<String>,
}

/// A [`Series`] on screen.
#[derive(Debug)]
pub(super) struct Pages {
    pub(super) series: Series,
    /// Ticks since the pages began.
    pub(super) ticks: u32,
    /// Ticks the standings page has been up.
    pub(super) seen: u32,
}

impl Pages {
    /// Whether the standings are up now.
    pub(super) fn standings_shown(&self) -> bool {
        !self.series.standings.is_empty() && (self.ticks / PAGE_TICKS) % 2 == 1
    }

    /// One tick of the session.
    pub(super) fn tick(&mut self) {
        self.ticks = self.ticks.saturating_add(1);
        if self.standings_shown() {
            self.seen = self.seen.saturating_add(1);
        }
    }

    /// Whether a confirm does nothing: a Tournament's last standings are up and have not yet
    /// been long enough to be left.
    pub(super) fn held(&self) -> bool {
        self.series.next.is_none() && self.standings_shown() && self.seen < FINAL_HOLD_TICKS
    }

    /// A confirm on a Tournament's last results: `true` while it does not leave them. On the
    /// race's own page it turns to the standings, whose hold counts from here.
    pub(super) fn swallow_final_confirm(&mut self) -> bool {
        if self.seen >= FINAL_HOLD_TICKS {
            return false;
        }
        if !self.standings_shown() {
            self.ticks = PAGE_TICKS;
            // This tick is the first of the standings.
            self.seen = 1;
        }
        true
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
        out.push(text(POS_X, y, Align::Right, color, row.place.to_string()));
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
