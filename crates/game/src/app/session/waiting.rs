//! A network race this machine has loaded while another person's still loads: the loading screen
//! stays up and says what it waits for.

use std::time::Duration;

use log::{error, info};
use oag_gameplay::input::Button;
use oag_ui::frontend::{Align, Draw};

use super::Session;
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

    /// [`Self::waiting_text`] over the loading screen; empty when it does not wait.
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

    /// BACK on a network race's loading screen, still loading or waiting for the others, leaves
    /// the race for the menus; whether it did.
    pub(crate) fn leave_loading_race(&mut self) -> bool {
        let loading = matches!(self.stack.top(), Stage::Loading(_)) && self.net.is_some();
        if self.shell.is_none() || !loading {
            return false;
        }
        info!("leaving the race before its start");
        self.end_run();
        if let Err(e) = self.open_menus() {
            error!("cannot return to the menus: {e:#}");
            self.quit = true;
        }
        true
    }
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
