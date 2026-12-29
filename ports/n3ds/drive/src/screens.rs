//! The pause list and the result table as draw lists in the HUD's 480x272,
//! for [`crate::ui::Screen`].
//!
//! Stand-ins: the pause list where a port has no disc page, and the result table only where
//! the disc's own screens do not load (`docs/architecture/console-targets.md`). The layout
//! and colours here are chosen, not measured. The wording is the disc's wherever it has the
//! string.

use oag_raceplay::flow::{PAUSE_ROWS, Pause};
use oag_raceplay::scoreboard::Board;
use oag_ui::frontend::{Align, Draw};
use oag_ui::language::StringTable;
use oag_ui_screens::endrace::draw::format_ticks;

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
        let y = 110.0 + 40.0 * at as f32;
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

/// Over the grid while this project's driver learns the circuit.
#[must_use]
pub fn learning(strings: &StringTable) -> Overlay {
    Overlay {
        // The rows' face: the large one draws capitals as small letters.
        rows: vec![
            dim(),
            say(
                word(strings, "OAG_RACE_LEARNING", "LEARNING THE TRACK"),
                240.0,
                124.0,
                1.5,
                WHITE,
                Align::Centre,
            ),
        ],
        large: Vec::new(),
    }
}

/// Race-clock ticks as `m:ss.hh`.
/// Says when the stand-in table comes up, for a program's log: once a race, not once a
/// picture.
#[derive(Debug, Default)]
pub struct StandIn(bool);

impl StandIn {
    /// The log's line where `shown`, the stand-in being on this picture, is newly so.
    pub fn line(&mut self, shown: bool) -> Option<&'static str> {
        let new = shown && !self.0;
        self.0 = shown;
        new.then_some("results: the disc's own screens did not load, a stand-in table is shown")
    }
}

/// The finished race: the board's rows, `teams` naming each grid slot. The columns are the
/// desktop's (`oag_game::scoreboard`): a scored race reads points for times, and a field of
/// one has no place.
#[must_use]
pub fn result(strings: &StringTable, board: &Board, teams: &[String]) -> Overlay {
    let mut rows = vec![dim()];
    let head = |said: &str, x, align| say(said, x, 58.0, 1.0, WHITE, align);
    if board.shows_place() {
        rows.push(head("POS", 16.0, Align::Left));
    }
    rows.push(head("CRAFT", 62.0, Align::Left));
    rows.push(head("LAPS", 248.0, Align::Right));
    rows.push(head("BEST", 356.0, Align::Right));
    let last = if board.scored() { "POINTS" } else { "TIME" };
    rows.push(head(last, 462.0, Align::Right));
    for (at, row) in board.rows.iter().enumerate() {
        let y = 80.0 + 19.0 * at as f32;
        let color = if row.player { PICKED } else { WHITE };
        let team = teams.get(usize::from(row.slot)).map_or("?", String::as_str);
        let laps = match board.laps_target {
            Some(target) => format!("{}/{target}", row.laps_completed),
            None => row.laps_completed.to_string(),
        };
        let best = row
            .best_lap_ticks
            .map_or_else(|| "-".to_owned(), |t| format_ticks(u64::from(t)));
        let total = match row.points.filter(|_| board.scored()) {
            Some(score) => score.points.to_string(),
            None => row.finish_tick.map_or_else(|| "-".to_owned(), format_ticks),
        };
        let cell = |said: &str, x, align| say(said, x, y, 1.0, color, align);
        if board.shows_place() {
            rows.push(cell(&row.place.to_string(), 16.0, Align::Left));
        }
        rows.push(cell(&team.replace('_', " "), 62.0, Align::Left));
        rows.push(cell(&laps, 248.0, Align::Right));
        rows.push(cell(&best, 356.0, Align::Right));
        rows.push(cell(&total, 462.0, Align::Right));
    }
    // Confirm leaves the finished race, in the words of the desktop's built-in table.
    rows.push(say(
        "A  LEAVES THE RACE",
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
