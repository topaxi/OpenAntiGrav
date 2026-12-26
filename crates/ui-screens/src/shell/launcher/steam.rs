//! The chooser's Steam action: add the focused title to the Steam library, or
//! take it out again (`docs/tools/steam.md`).
//!
//! This is only the screen's half. It asks for a change ([`Request`]), the
//! stage does the file work on a worker through `oag-game`'s `steam`, and the
//! outcome comes back as a [`Report`] to show. The action is on cards only, for
//! a title that plays, and only where a Steam install was found.

use std::collections::BTreeSet;

use oag_gameplay::input::Button;
use oag_ui::frontend::Draw;
use oag_ui::hints::Entry;

use super::{Candidate, Chooser, text};

/// The id a title goes by in a shortcut and on the command line:
/// [`oag_title::Title::slug`] and the platform in lowercase, so Pulse on PSP
/// and on PS2 differ (`wipeout-pulse-psp`). `None` for a row that is not
/// playable. Nothing in it depends on where the image is, so it survives an
/// update and a moved disc.
#[must_use]
pub fn title_id(row: &Candidate) -> Option<String> {
    let title = row.playable()?;
    let slug = title.slug();
    Some(match row.platform {
        oag_disc::Platform::Unknown => slug,
        platform => format!("{slug}-{}", platform.to_string().to_lowercase()),
    })
}

/// What an Add or Remove came to, for a screen or a terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// A new shortcut. Steam shows it after a restart.
    Added,
    /// The shortcut was already there and was brought up to date.
    Updated,
    /// The shortcut was already there and right.
    AlreadyAdded,
    /// The shortcut is gone.
    Removed,
    /// There was no shortcut to remove.
    NotAdded,
    /// Steam is running; nothing was written.
    SteamRunning,
    /// Nothing was written, and why.
    Failed(String),
}

impl Report {
    /// The string-table id of the line a screen shows for this.
    #[must_use]
    pub fn string_id(&self) -> &'static str {
        match self {
            Self::Added => "OAG_STEAM_ADDED",
            Self::Updated => "OAG_STEAM_UPDATED",
            Self::AlreadyAdded => "OAG_STEAM_ALREADY",
            Self::Removed => "OAG_STEAM_REMOVED",
            Self::NotAdded => "OAG_STEAM_NOT_ADDED",
            Self::SteamRunning => "OAG_STEAM_RUNNING",
            Self::Failed(_) => "OAG_STEAM_FAILED",
        }
    }
}

/// How many updates a result stays on screen.
pub const SHOWN_FOR: u32 = 60 * 8;

/// What the chooser says about Steam, from the string table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Words {
    add: String,
    remove: String,
    badge: String,
    working: String,
    report: [(String, String); 7],
}

impl Words {
    /// Looks the ids up in `table`, falling back to the id itself so a gap is seen.
    #[must_use]
    pub fn from_table(table: &oag_ui::language::StringTable) -> Self {
        let say = |id: &str| table.get(id).unwrap_or(id).to_string();
        let report = |id: &'static str| (id.to_string(), say(id));
        Self {
            add: say("OAG_STEAM_ADD"),
            remove: say("OAG_STEAM_REMOVE"),
            badge: say("OAG_STEAM_BADGE"),
            working: say("OAG_STEAM_WORKING"),
            report: [
                report("OAG_STEAM_ADDED"),
                report("OAG_STEAM_UPDATED"),
                report("OAG_STEAM_ALREADY"),
                report("OAG_STEAM_REMOVED"),
                report("OAG_STEAM_NOT_ADDED"),
                report("OAG_STEAM_RUNNING"),
                report("OAG_STEAM_FAILED"),
            ],
        }
    }

    fn for_report(&self, report: &Report) -> &str {
        let id = report.string_id();
        self.report
            .iter()
            .find(|(key, _)| key == id)
            .map_or(id, |(_, text)| text)
    }
}

/// A change the player asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The row whose image the shortcut is for.
    pub row: usize,
    /// The title's id.
    pub id: String,
    /// Add (or update) the shortcut, else remove it.
    pub add: bool,
}

/// The Steam action's state, beside the cards'.
#[derive(Debug)]
pub(super) struct SteamUi {
    words: Words,
    registered: BTreeSet<String>,
    request: Option<Request>,
    busy: bool,
    message: Option<(String, u32)>,
}

impl Chooser {
    /// Offers the Steam action. `registered` holds the ids that already have a
    /// shortcut. Not called where there is no Steam, so no action shows.
    #[must_use]
    pub fn with_steam(mut self, words: Words, registered: BTreeSet<String>) -> Self {
        self.steam = Some(SteamUi {
            words,
            registered,
            request: None,
            busy: false,
            message: None,
        });
        self
    }

    /// The row the Steam action would act on: the focused card's shown image,
    /// when it plays.
    fn steam_row(&self) -> Option<&Candidate> {
        let list = self.card_list();
        let card = list.get(self.focused_card())?;
        let row = &self.rows[card.variants[self.shown_variant(card)].row];
        row.is_playable().then_some(row)
    }

    /// The V / triangle press.
    pub(super) fn steam_toggle(&mut self) {
        let Some(row) = self.steam_row() else { return };
        let Some(id) = title_id(row) else { return };
        let at = self
            .rows
            .iter()
            .position(|r| std::ptr::eq(r, row))
            .unwrap_or(0);
        let Some(ui) = &mut self.steam else { return };
        if ui.busy {
            return;
        }
        ui.request = Some(Request {
            row: at,
            add: !ui.registered.contains(&id),
            id,
        });
        ui.busy = true;
        ui.message = Some((ui.words.working.clone(), u32::MAX));
    }

    /// The change asked for since the last call, for the stage to carry out.
    pub fn take_steam_request(&mut self) -> Option<Request> {
        self.steam.as_mut()?.request.take()
    }

    /// The row `request` names.
    #[must_use]
    pub fn steam_candidate(&self, request: &Request) -> Option<&Candidate> {
        self.rows.get(request.row)
    }

    /// What the change came to.
    pub fn set_steam_report(&mut self, id: &str, report: &Report) {
        let Some(ui) = &mut self.steam else { return };
        match report {
            Report::Added | Report::Updated | Report::AlreadyAdded => {
                ui.registered.insert(id.to_string());
            }
            Report::Removed | Report::NotAdded => {
                ui.registered.remove(id);
            }
            Report::SteamRunning | Report::Failed(_) => {}
        }
        ui.message = Some((ui.words.for_report(report).to_string(), SHOWN_FOR));
        ui.busy = false;
    }

    /// Counts a shown result down. Called once per update.
    pub fn steam_tick(&mut self) {
        let Some(ui) = &mut self.steam else { return };
        if let Some((_, left)) = &mut ui.message
            && *left != u32::MAX
        {
            *left = left.saturating_sub(1);
            if *left == 0 {
                ui.message = None;
            }
        }
    }

    /// The hint that offers the action, for the focused card.
    pub fn steam_hint(&self) -> Option<Vec<Entry>> {
        let ui = self.steam.as_ref()?;
        let id = title_id(self.steam_row()?)?;
        let words = if ui.registered.contains(&id) {
            &ui.words.remove
        } else {
            &ui.words.add
        };
        Some(vec![Entry::button(Button::Triangle, words)])
    }

    /// Whether the card for `row` has a shortcut.
    pub fn in_steam(&self, row: &Candidate) -> bool {
        match (&self.steam, title_id(row)) {
            (Some(ui), Some(id)) => ui.registered.contains(&id),
            _ => false,
        }
    }

    /// The badge's text for a card whose title has a shortcut.
    pub(super) fn steam_badge(&self, row: &Candidate) -> Option<String> {
        let ui = self.steam.as_ref()?;
        self.in_steam(row).then(|| ui.words.badge.clone())
    }

    /// The result of the last change, while it is shown.
    pub(super) fn steam_message(&self) -> Option<String> {
        let (text, _) = self.steam.as_ref()?.message.as_ref()?;
        Some(text.clone())
    }

    /// The badge on a card that has a shortcut, at its top left.
    pub(super) fn draw_steam_badge(&self, out: &mut Vec<Draw>, rect: [f32; 4], row: &Candidate) {
        let Some(ui) = &self.steam else { return };
        if !self.in_steam(row) {
            return;
        }
        let width = ui.words.badge.chars().count() as f32 * 6.0 + 6.0;
        out.push(Draw::Fill {
            rect: [rect[0] + 3.0, rect[1] + 3.0, width, 11.0],
            color: self.theme.shade,
        });
        out.push(text(
            rect[0] + 6.0,
            rect[1] + 4.0,
            1.0,
            self.theme.shade_text,
            &ui.words.badge,
        ));
    }

    /// The result, or else the hint that offers the action, right of the heading.
    pub(super) fn draw_steam_message(&self, out: &mut Vec<Draw>) {
        let Some(ui) = &self.steam else { return };
        let (text, colour) = match &ui.message {
            Some((text, _)) => (text.clone(), self.theme.text),
            None => match self.steam_hint() {
                Some(entries) => (oag_ui::hints::line_text(&entries), self.theme.quiet_text),
                None => return,
            },
        };
        let line = self.edges().steam;
        out.push(Draw::Text {
            x: line.x,
            y: line.y,
            scale: line.scale,
            color: colour,
            border: None,
            align: line.align,
            text,
            wrap_width: None,
        });
    }

    /// Whether a result is on screen in the hint's place.
    pub fn steam_message_shown(&self) -> bool {
        self.steam.as_ref().is_some_and(|ui| ui.message.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_steam_string_is_in_the_table() {
        let w = Words::from_table(&oag_ui::strings::project_table(None));
        for text in [&w.add, &w.remove, &w.badge, &w.working] {
            assert!(!text.starts_with("OAG_STEAM_"), "{text}");
        }
        for (id, text) in &w.report {
            assert_ne!(id, text, "{id} has no text");
        }
    }
}
