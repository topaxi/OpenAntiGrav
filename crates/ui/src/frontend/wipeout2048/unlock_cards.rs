//! The unlock screens of `Unlocks_Definition.xml`: `Unlocks2048`, the cards a finished race
//! queues, and `team_unlock_video`, the replay of a craft's movie from Select Team.
//!
//! Evidence: `docs/ghidra/functions/vita-2048-eu-v104/unlock-presentation.md` ("The cards",
//! "The movie"). The widgets and their places are the disc's; what each card shows is
//! `Frontend/Items/Unlock_Item.cpp` (`0x8111001c`) and its two card classes
//! (`0x812d7cd6`, `0x812d81a8`).
//!
//! # Chosen, not measured
//!
//! - The original runs the cards after the race summary over the frozen race; here they
//!   come up when the race gives way to the campaign map, and the last tick leaves them
//!   for it.
//! - Left and Right page the cards, Cross or Start takes the next (the tick on the last),
//!   Circle leaves. The original's pad handling is unread.

use crate::pointer::{Pointer, contains};
use crate::screen::argb_to_rgba;
use oag_gameplay::cue::TouchCue;

use super::super::*;
use super::w2048;

/// `theImg`'s size, which the text card's apply writes over the authored widget
/// (`0x812d7cd6`: `892.0` by `334.0`, centred on its `x`/`y`).
const CARD_PICTURE: [f32; 2] = [892.0, 334.0];

const BACKGROUND: &str = "theImgBG";
const PICTURE: &str = "theImg";
const TITLE: &str = "unlock_title";
const DETAILS: &str = "unlock_details";
const SHIP_DETAILS: &str = "ShipDetails";
const TEXT_BOX: &str = "TextBox";
const PREVIOUS: &str = "previousButton";
const NEXT: &str = "nextButton";
const CONTINUE: &str = "continueButton";
const TICK: &str = "tickButton";
const PREVIOUS_OFF: &str = "previousButtonDisabled";
const PREVIOUS_OFF_BG: &str = "previousButtonDisabledBg";
const SKIP_TEXT: &str = "skipText";

/// One card of `Unlocks2048`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnlockCardView {
    /// A heading and a picture: the chrome skins or a kind of event.
    Notice {
        /// The heading's string id.
        title: &'static str,
        /// The line under the picture.
        details: Option<&'static str>,
        /// The picture's texture name.
        image: &'static str,
        /// The texture behind it.
        background: &'static str,
    },
    /// A newly opened craft: its movie and its description.
    Craft {
        /// Index into `NATIVE_TEAMS`.
        team: usize,
        /// Index into `SHIP_TYPES`.
        craft: usize,
        /// The movie's archive entry name.
        movie: String,
    },
}

/// The queue the screen walks, and what the movie panel is showing.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::frontend) struct CardQueue {
    cards: Vec<UnlockCardView>,
    at: usize,
    /// The movie `team_unlock_video` was opened on.
    replay: Option<String>,
}

impl Frontend {
    /// Puts `cards` over the screen on show; the last one's tick returns to it. Does nothing
    /// without cards or without the screen.
    pub fn show_unlock_cards(&mut self, cards: Vec<UnlockCardView>) {
        if cards.is_empty() || !self.machine.contains(w2048::UNLOCKS) {
            return;
        }
        let Some(current) = self.machine.current().map(str::to_string) else {
            return;
        };
        self.notes
            .push(format!("unlocks: {} card(s) over {current}", cards.len()));
        self.touch.cards.cards = cards;
        self.touch.cards.at = 0;
        self.touch.history.push(current);
        self.reset_touch_cursor();
        self.on_screen_for = 0.0;
        self.machine.fire(w2048::UNLOCKS);
        self.machine.apply();
    }

    /// Opens `team_unlock_video` on a craft's movie; its tick returns to Select Team.
    pub(in crate::frontend) fn show_unlock_video(&mut self, movie: String) {
        if !self.machine.contains(w2048::TEAM_UNLOCK_VIDEO) {
            return;
        }
        self.touch.cards.replay = Some(movie);
        self.redirect_touch(w2048::TEAM, "replay_unlock", w2048::TEAM_UNLOCK_VIDEO);
    }

    /// Every card queued, in the order the screen pages them.
    #[must_use]
    pub fn unlock_queue(&self) -> &[UnlockCardView] {
        &self.touch.cards.cards
    }

    /// The card on show, `None` off `Unlocks2048`.
    #[must_use]
    pub fn unlock_card(&self) -> Option<&UnlockCardView> {
        if !self.machine.is(w2048::UNLOCKS) {
            return None;
        }
        self.touch.cards.cards.get(self.touch.cards.at)
    }

    /// The movie the screen on show wants playing, by archive entry name: a craft card's or
    /// the replay's.
    #[must_use]
    pub fn unlock_movie(&self) -> Option<&str> {
        if self.machine.is(w2048::TEAM_UNLOCK_VIDEO) {
            return self.touch.cards.replay.as_deref();
        }
        match self.unlock_card()? {
            UnlockCardView::Craft { movie, .. } => Some(movie),
            UnlockCardView::Notice { .. } => None,
        }
    }

    /// Seconds the screen's movie has been up, for the decoder's position.
    #[must_use]
    pub fn unlock_movie_seconds(&self) -> f64 {
        self.on_screen_for
    }

    fn leave_cards(&mut self, current: &str) {
        self.touch_sound(TouchCue::Select);
        self.touch.cards.cards.clear();
        self.redirect_touch(current, CONTINUE, "PreviousScreen");
    }

    fn page_card(&mut self, step: isize) {
        let last = self.touch.cards.cards.len().saturating_sub(1);
        let at = self.touch.cards.at.saturating_add_signed(step).min(last);
        if at != self.touch.cards.at {
            self.touch_sound(TouchCue::Select);
            self.touch.cards.at = at;
            self.on_screen_for = 0.0;
        }
    }

    /// The card, or its tick on the last: what Cross, Start and the right-hand button do.
    fn next_card(&mut self) {
        if self.touch.cards.at + 1 >= self.touch.cards.cards.len() {
            self.leave_cards(w2048::UNLOCKS);
        } else {
            self.page_card(1);
        }
    }

    pub(in crate::frontend) fn update_unlock_cards(&mut self, input: &mut Input) {
        if input.is_pressed(Button::Left) {
            input.consume_press(Button::Left);
            self.page_card(-1);
        } else if input.is_pressed(Button::Right) {
            input.consume_press(Button::Right);
            self.page_card(1);
        }
        if input.is_pressed(self.touch.roles.back) {
            input.consume_press(self.touch.roles.back);
            self.leave_cards(w2048::UNLOCKS);
        } else if input.is_pressed(Button::Cross) || input.is_pressed(Button::Start) {
            input.consume_press(Button::Cross);
            input.consume_press(Button::Start);
            self.next_card();
        }
    }

    pub(in crate::frontend) fn update_unlock_video(&mut self, input: &mut Input) {
        for button in [self.touch.roles.back, Button::Cross, Button::Start] {
            if input.is_pressed(button) {
                input.consume_press(self.touch.roles.back);
                input.consume_press(Button::Cross);
                input.consume_press(Button::Start);
                self.touch_sound(TouchCue::Select);
                self.redirect_touch(w2048::TEAM_UNLOCK_VIDEO, TICK, "PreviousScreen");
                return;
            }
        }
    }

    /// The pointer on either screen; `false` off them.
    pub(in crate::frontend) fn unlock_pointer(&mut self, pointer: &Pointer) -> bool {
        let video = self.machine.is(w2048::TEAM_UNLOCK_VIDEO);
        if !video && !self.machine.is(w2048::UNLOCKS) {
            return false;
        }
        let Some(at) = pointer.at.filter(|_| pointer.clicked) else {
            return true;
        };
        if video {
            // `touchToSkip`: a click anywhere leaves; only the tick is a button.
            if self
                .tiles(w2048::TEAM_UNLOCK_VIDEO)
                .iter()
                .any(|tile| tile.name == TICK && contains(tile.rect, at))
            {
                self.touch_sound(TouchCue::Select);
            }
            self.redirect_touch(w2048::TEAM_UNLOCK_VIDEO, TICK, "PreviousScreen");
            return true;
        }
        let hit = |name: &str| {
            self.tiles(w2048::UNLOCKS)
                .iter()
                .any(|tile| tile.name == name && contains(tile.rect, at))
        };
        if hit(PREVIOUS) && self.touch.cards.at > 0 {
            self.page_card(-1);
        } else if hit(NEXT) {
            self.next_card();
        }
        true
    }

    fn authored_text(&self, screen: &str, name: &str, text: String, out: &mut Vec<Draw>) {
        let Some(widget) = self.screens.by_name(screen).and_then(|screen| {
            screen
                .texts
                .iter()
                .find(|text| text.name.as_deref() == Some(name))
        }) else {
            return;
        };
        out.push(Draw::Text {
            x: widget.x,
            y: widget.y,
            scale: widget.scale * self.face_scale(&widget.font),
            color: argb_to_rgba(widget.color),
            border: None,
            align: match widget.align.as_str() {
                "centre" => Align::Centre,
                "right" => Align::Right,
                _ => Align::Left,
            },
            text,
            wrap_width: widget.width_limit,
        });
    }

    fn authored_fill(&self, screen: &str, name: &str, out: &mut Vec<Draw>) {
        let (width, height) = self.space.size;
        if let Some(fill) = self.screens.by_name(screen).and_then(|screen| {
            screen
                .fills
                .iter()
                .find(|fill| fill.name.as_deref() == Some(name))
        }) {
            out.push(Draw::Fill {
                rect: [
                    fill.x,
                    fill.y,
                    fill.width.unwrap_or(width),
                    fill.height.unwrap_or(height),
                ],
                color: argb_to_rgba(fill.color),
            });
        }
    }

    fn authored_image(&self, screen: &str, name: &str, out: &mut Vec<Draw>) {
        let Some(image) = self.screens.by_name(screen).and_then(|screen| {
            screen
                .images
                .iter()
                .find(|image| image.name.as_deref() == Some(name))
        }) else {
            return;
        };
        if let Some(placed) = self.placed(&image.src) {
            out.push(Self::sprite_at(
                [
                    image.x,
                    image.y,
                    image.width.unwrap_or(placed.width as f32),
                    image.height.unwrap_or(placed.height as f32),
                ],
                placed,
                argb_to_rgba(image.color),
            ));
        }
    }

    /// The place a widget is authored at, whether the file gives it a colour (a fill) or not
    /// (a slot): the executable fills both with a picture.
    fn authored_place(&self, screen: &str, name: &str) -> Option<[f32; 4]> {
        let screen = self.screens.by_name(screen)?;
        let named = |widget: &Option<String>| widget.as_deref() == Some(name);
        screen
            .fills
            .iter()
            .find(|fill| named(&fill.name))
            .map(|fill| (fill.x, fill.y, fill.width, fill.height))
            .or_else(|| {
                screen
                    .slots
                    .iter()
                    .find(|slot| named(&slot.name))
                    .map(|slot| (slot.x, slot.y, slot.width, slot.height))
            })
            .map(|(x, y, width, height)| {
                [x, y, width.unwrap_or_default(), height.unwrap_or_default()]
            })
    }

    fn authored_button(&self, screen: &str, name: &str, out: &mut Vec<Draw>) {
        let blue = self.global_colour("Blue2048");
        let orange = self.global_colour("Orange2048");
        for tile in self.tiles(screen).iter().filter(|tile| tile.name == name) {
            self.draw_tile(tile, blue, false, orange, out);
        }
    }

    /// The craft's description, from its `PI_TeamModel`'s `<FE description>`.
    fn craft_description(&self, team: usize, craft: usize) -> String {
        self.touch
            .team_ratings
            .iter()
            .find(|rating| rating.team == super::team::NATIVE_TEAMS[team] && rating.craft == craft)
            .and_then(|rating| rating.description.as_deref())
            .map(|id| self.strings.get_or_id(id).to_string())
            .unwrap_or_default()
    }

    fn unlock_picture(&self, out: &mut Vec<Draw>) {
        if self.unlock_movie().is_some() {
            out.push(Draw::Video {
                rect: [0.0, 0.0, self.space.size.0, self.space.size.1],
                frame: 0,
                position: 0,
                source: Video::Unlock,
            });
        }
    }

    pub(in crate::frontend) fn draw_unlock_cards(&self) -> Vec<Draw> {
        let screen = w2048::UNLOCKS;
        let (width, height) = self.space.size;
        let mut out = vec![Draw::Fill {
            rect: [0.0, 0.0, width, height],
            color: [0.0, 0.0, 0.0, 1.0],
        }];
        match self.unlock_card() {
            Some(UnlockCardView::Notice {
                title,
                details,
                image,
                background,
            }) => {
                if let (Some(rect), Some(placed)) = (
                    self.authored_place(screen, BACKGROUND),
                    self.placed(background),
                ) {
                    out.push(Self::sprite_at(rect, placed, [1.0; 4]));
                }
                if let (Some([x, y, ..]), Some(placed)) =
                    (self.authored_place(screen, PICTURE), self.placed(image))
                {
                    out.push(Self::sprite_at(
                        [
                            x - CARD_PICTURE[0] * 0.5,
                            y - CARD_PICTURE[1] * 0.5,
                            CARD_PICTURE[0],
                            CARD_PICTURE[1],
                        ],
                        placed,
                        [1.0; 4],
                    ));
                }
                let heading = self.strings.get_or_id(title).to_string();
                self.authored_text(screen, TITLE, heading, &mut out);
                self.authored_fill(screen, TEXT_BOX, &mut out);
                if let Some(details) = details {
                    let line = self.strings.get_or_id(details).to_string();
                    self.authored_text(screen, DETAILS, line, &mut out);
                }
            }
            Some(UnlockCardView::Craft { team, craft, .. }) => {
                self.unlock_picture(&mut out);
                self.authored_fill(screen, TEXT_BOX, &mut out);
                self.authored_text(
                    screen,
                    SHIP_DETAILS,
                    self.craft_description(*team, *craft),
                    &mut out,
                );
            }
            None => return out,
        }
        if self.touch.cards.at > 0 {
            self.authored_button(screen, PREVIOUS, &mut out);
        } else {
            self.authored_fill(screen, PREVIOUS_OFF_BG, &mut out);
            self.authored_image(screen, PREVIOUS_OFF, &mut out);
        }
        let last = self.touch.cards.at + 1 >= self.touch.cards.cards.len();
        self.authored_button(screen, if last { CONTINUE } else { NEXT }, &mut out);
        out
    }

    /// The replay is the movie and its skip line. The authored description box and tick sit
    /// under `TextBox_JAPAN`, which the EU original does not show
    /// (`docs/ghidra/functions/vita-2048-eu-v104/unlock-presentation.md`, "The movie").
    pub(in crate::frontend) fn draw_unlock_video(&self) -> Vec<Draw> {
        let (width, height) = self.space.size;
        let mut out = vec![Draw::Fill {
            rect: [0.0, 0.0, width, height],
            color: [0.0, 0.0, 0.0, 1.0],
        }];
        self.unlock_picture(&mut out);
        let skip = self.strings.get_or_id("FE_TOUCH_TO_SKIP").to_string();
        self.authored_text(w2048::TEAM_UNLOCK_VIDEO, SKIP_TEXT, skip, &mut out);
        out
    }
}
