//! The countdown, the pause list and the result table as draw lists in the HUD's 480x272,
//! for [`crate::ui::Screen`].
//!
//! Stand-ins until a port draws the disc's own screens: the layout and colours here are
//! chosen, not measured. The wording is the disc's wherever it has the string.

use oag_raceplay::scoreboard::Board;
use oag_ui::frontend::{Align, Draw};
use oag_ui::language::StringTable;

/// Two layers: `rows` is painted first, in the menu face, then `large` in the HUD's.
#[derive(Debug, Default)]
pub struct Overlay {
    pub rows: Vec<Draw>,
    pub large: Vec<Draw>,
}

const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const PICKED: [f32; 4] = [0.49, 0.93, 0.76, 1.0];
const DIMMED: [f32; 4] = [0.0, 0.0, 0.0, 0.75];

fn say(string: &str, x: f32, y: f32, scale: f32, color: [f32; 4], align: Align) -> Draw {
    Draw::Text {
        x,
        y,
        scale,
        color,
        border: None,
        align,
        text: string.to_owned(),
        wrap_width: None,
    }
}

fn word<'a>(strings: &'a StringTable, id: &str, otherwise: &'a str) -> &'a str {
    strings.get(id).unwrap_or(otherwise)
}

/// Over the whole screen: a little more than the layout, which is shorter than the panel.
fn dim() -> Draw {
    Draw::Fill {
        rect: [0.0, -12.0, 480.0, 296.0],
        color: DIMMED,
    }
}

/// `3`, `2`, `1` over the last three seconds of the grid's hold, then `GO` for one.
/// The original shows these on the start gantry, which a port does not draw yet.
#[must_use]
pub fn countdown(tick: u64) -> Option<Overlay> {
    let go = oag_raceplay::countdown::GO_TICK;
    let said = if tick >= go + 60 || tick < oag_raceplay::countdown::READY_TICK {
        return None;
    } else if tick >= go {
        "GO".to_owned()
    } else {
        (go - tick).div_ceil(60).to_string()
    };
    Some(Overlay {
        rows: Vec::new(),
        large: vec![say(&said, 240.0, 34.0, 2.0, WHITE, Align::Centre)],
    })
}

/// The pause list's rows, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pause {
    Continue,
    Restart,
    Quit,
}

pub const PAUSE_ROWS: [Pause; 3] = [Pause::Continue, Pause::Restart, Pause::Quit];

#[must_use]
pub fn pause(strings: &StringTable, picked: usize) -> Overlay {
    let mut rows = vec![dim()];
    for (at, row) in PAUSE_ROWS.iter().enumerate() {
        let said = match row {
            Pause::Continue => word(strings, "IG_PAUSE_CONT", "CONTINUE"),
            Pause::Restart => word(strings, "IG_PAUSE_REST", "RESTART"),
            Pause::Quit => word(strings, "IG_PAUSE_QUIT", "QUIT"),
        };
        let color = if at == picked { PICKED } else { WHITE };
        let y = 122.0 + 28.0 * at as f32;
        rows.push(say(said, 240.0, y, 1.5, color, Align::Centre));
    }
    Overlay {
        rows,
        large: vec![say(
            word(strings, "IG_PAUSE_GPAUSED", "PAUSED"),
            240.0,
            60.0,
            1.0,
            WHITE,
            Align::Centre,
        )],
    }
}

/// Race-clock ticks as `m:ss.hh`.
fn time(ticks: u64) -> String {
    let hundredths = ticks * 100 / 60;
    format!(
        "{}:{:02}.{:02}",
        hundredths / 6000,
        hundredths / 100 % 60,
        hundredths % 100
    )
}

/// The finished race: the board's rows, `teams` naming each grid slot.
#[must_use]
pub fn result(strings: &StringTable, board: &Board, teams: &[String]) -> Overlay {
    let mut rows = vec![dim()];
    let head = |said: &str, x, align| say(said, x, 58.0, 1.0, WHITE, align);
    rows.push(head("POS", 60.0, Align::Left));
    rows.push(head("TEAM", 110.0, Align::Left));
    rows.push(head("TIME", 340.0, Align::Right));
    rows.push(head("BEST LAP", 430.0, Align::Right));
    for (at, row) in board.rows.iter().enumerate() {
        let y = 80.0 + 19.0 * at as f32;
        let color = if row.player { PICKED } else { WHITE };
        let team = teams.get(usize::from(row.slot)).map_or("?", String::as_str);
        let total = row.finish_tick.map_or_else(|| "-".to_owned(), time);
        let best = row
            .best_lap_ticks
            .map_or_else(|| "-".to_owned(), |t| time(u64::from(t)));
        rows.push(say(
            &row.place.to_string(),
            60.0,
            y,
            1.0,
            color,
            Align::Left,
        ));
        rows.push(say(
            &team.replace('_', " "),
            110.0,
            y,
            1.0,
            color,
            Align::Left,
        ));
        rows.push(say(&total, 340.0, y, 1.0, color, Align::Right));
        rows.push(say(&best, 430.0, y, 1.0, color, Align::Right));
    }
    rows.push(say(
        &format!("A  {}", word(strings, "ER_RACE_AGAIN", "RACE AGAIN")),
        240.0,
        244.0,
        1.0,
        WHITE,
        Align::Centre,
    ));
    Overlay {
        rows,
        large: vec![say(
            word(strings, "ER_RACE_STAN", "RESULTS"),
            240.0,
            20.0,
            1.0,
            WHITE,
            Align::Centre,
        )],
    }
}
