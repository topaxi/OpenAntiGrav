//! A network race this machine has loaded while another person's still loads: the loading screen
//! stays up and says what it waits for.

use std::time::Duration;

use log::{error, info};
use oag_gameplay::input::Button;
use oag_ui::frontend::{Align, Draw};

use super::Session;
use super::escape::{RaceExit, race_exit};
use crate::app::run_context::Origin;
use crate::app::stage::Stage;

/// How long the wait lasts before it is said, so machines that load alike never flash the line.
const SAID_AFTER: Duration = Duration::from_millis(700);

impl Session {
    /// Whether the race on the loading screen is ready here and waits for the others to load.
    pub(crate) fn waiting_for_players(&self) -> bool {
        let Stage::Loading(stage) = self.stack.top() else {
            return false;
        };
        stage.race_ready()
            && stage.built_race.as_ref().is_some_and(Result::is_ok)
            && self.net.as_ref().is_some_and(|net| net.waiting_for_start())
    }

    /// What the loading screen says while it waits.
    pub(crate) fn waiting_text(&self) -> Option<&str> {
        let long = self
            .race_ready_at
            .is_some_and(|ready| ready.elapsed() >= SAID_AFTER);
        (long && self.waiting_for_players()).then(|| {
            self.shell
                .as_ref()
                .and_then(|shell| shell.strings.get("OAG_LAN_WAITING"))
                .unwrap_or("WAITING FOR PLAYERS")
        })
    }

    /// Whether a race of this machine's own is loading on a touch build, where it can be left:
    /// iOS has no Back and Android's found nothing to step back to. Not an attract demo's load,
    /// a benchmark's, or one pushed over menus.
    fn own_load_can_be_left(&self) -> bool {
        crate::touch_controls::available()
            && self.net.is_none()
            && self.demo.loading.is_none()
            && self.benchmark_phase().is_none()
            && self.stack.menus().is_none()
            && self.watching.is_none()
            && !self.shot_pending
            && matches!(self.stack.top(), Stage::Loading(stage) if stage.race.is_some())
    }

    /// The line at the top of a loading screen that a finger taps to leave.
    fn leave_own_load(&self) -> Vec<Draw> {
        let Stage::Loading(stage) = self.stack.top() else {
            return Vec::new();
        };
        let (id, english) = self.leave_wait_words();
        let words = self
            .shell
            .as_ref()
            .and_then(|shell| shell.strings.get(id))
            .unwrap_or(english);
        top_line(stage.screen.space().size, stage.atlas.line_height, words)
    }

    /// [`Self::waiting_text`] over the loading screen, or on a touch build the way out of this
    /// machine's own load; empty when there is neither.
    pub(crate) fn waiting_line(&self) -> Vec<Draw> {
        match (self.waiting_text(), self.stack.top()) {
            (Some(text), Stage::Loading(stage)) => {
                let (id, english) = self.leave_wait_words();
                let hint = self
                    .shell
                    .as_ref()
                    .and_then(|shell| shell.strings.get(id))
                    .unwrap_or(english);
                let size = stage.screen.space().size;
                lines(size, stage.atlas.line_height, text, hint)
            }
            _ if self.by_touch() && self.own_load_can_be_left() => self.leave_own_load(),
            _ => Vec::new(),
        }
    }

    /// Whether BACK was pressed, on a pad or the screen, while a network race loads or dials for
    /// its seat: what [`Self::escape`] then leaves. Escape itself reaches it without this.
    pub(super) fn leaves_net_wait(&mut self, back: Button, pointer_back: bool) -> bool {
        let waits = self
            .net
            .as_ref()
            .is_some_and(|net| net.reconnecting() || matches!(self.stack.top(), Stage::Loading(_)));
        waits && (self.controls.take_presses(back) != 0 || pointer_back)
    }

    /// BACK on a network race's loading screen, still loading or waiting for the others, or on
    /// a touch build's own race load, leaves the race for the menus; whether it did.
    pub(crate) fn leave_loading_race(&mut self) -> bool {
        let waits = matches!(self.stack.top(), Stage::Loading(_)) && self.net.is_some();
        if self.shell.is_none() || !(waits || self.own_load_can_be_left()) {
            return false;
        }
        info!("leaving the race before its start");
        // A race already built holds its run: taken back, so it ends as a pending one does.
        if let Stage::Loading(stage) = self.stack.top_mut()
            && let Some(Ok(race)) = stage.built_race.as_mut()
        {
            self.run = Some(std::mem::take(&mut race.run));
        }
        // Where the race came from, read before its run ends. A network race's is the menus.
        let exit = self.run.as_ref().filter(|_| !waits).map(|run| {
            let exit = race_exit(
                run.origin,
                run.campaign_cell.as_ref(),
                run.campaign_difficulty,
            );
            (run.origin, exit)
        });
        self.end_run();
        let origin = exit.as_ref().and_then(|(origin, _)| *origin);
        if let Err(e) = self.open_menus_from(origin.filter(|origin| *origin == Origin::CampaignMap))
        {
            error!("cannot return to the menus: {e:#}");
            self.quit = true;
        } else if let Some((_, RaceExit::CellSelection { cell, difficulty })) = exit {
            self.reopen_cell_selection(&cell, difficulty, true);
        }
        true
    }
}

/// `words` alone on a dark strip across the top of `grid`, in a face `line_height` tall at
/// scale 1: the strip and the hint over it are a finger tall.
fn top_line(grid: (f32, f32), line_height: f32, words: &str) -> Vec<Draw> {
    vec![
        Draw::Fill {
            rect: [0.0, 0.0, grid.0, grid.1 * 0.11],
            color: [0.0, 0.0, 0.0, 0.7],
        },
        Draw::Text {
            x: grid.0 / 2.0,
            y: grid.1 * 0.03,
            scale: grid.1 * 0.045 / line_height.max(1.0),
            color: [1.0, 1.0, 1.0, 1.0],
            border: None,
            align: Align::Centre,
            text: words.to_string(),
            wrap_width: Some(grid.0 * 0.9),
        },
    ]
}

/// `text`, and `hint` smaller under it, centred on a dark band across a `grid`, in a face
/// `line_height` tall at scale 1.
fn lines(grid: (f32, f32), line_height: f32, text: &str, hint: &str) -> Vec<Draw> {
    let height = grid.1 * 0.06;
    let top = grid.1 * 0.5 - height;
    let row = |y: f32, tall: f32, text: &str| Draw::Text {
        x: grid.0 / 2.0,
        y,
        scale: tall / line_height.max(1.0),
        color: [1.0, 1.0, 1.0, 1.0],
        border: None,
        align: Align::Centre,
        text: text.to_string(),
        wrap_width: Some(grid.0 * 0.9),
    };
    vec![
        Draw::Fill {
            rect: [0.0, top, grid.0, height * 2.5],
            color: [0.0, 0.0, 0.0, 0.7],
        },
        row(top + height * 0.4, height, text),
        row(top + height * 1.6, height * 0.6, hint),
    ]
}
