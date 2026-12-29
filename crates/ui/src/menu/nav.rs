//! The navigation sounds a menu calls for, and the three row operations that
//! raise them: [`Menu::adjust`], [`Menu::activate`] and [`Menu::back`].
//!
//! The menus do not know a mixer exists. They log a [`Nav`] for each thing the
//! original's front end plays a cue for, and the composition root drains the
//! log with [`Menu::take_nav`] and plays whichever cue the title's front-end
//! bank carries. The four cues and when Pulse plays them are in
//! `docs/ghidra/functions/psp-pulse-usa/menu-sounds.md`.

use super::{Action, Entry, Menu, MenuEvent, Value};

/// The way a cursor moved or a value stepped.
///
/// Pulse plays one cue whichever way it went; HD plays one per direction, so
/// the menus say which and the title's data decides whether it matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    /// Towards the first row.
    Up,
    /// Towards the last row.
    Down,
    /// Towards the previous entry or a lower value.
    Left,
    /// Towards the next entry or a higher value.
    Right,
}

/// One navigation sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    /// The cursor moved to another row or entry (`UPDOWN` on Pulse). `None`
    /// is a screen that does not say which way; the composition root reads
    /// the pad edge it saw.
    Moved(Option<Dir>),
    /// A row's value stepped (`LEFTRIGHT` on Pulse). `None` as for
    /// [`Self::Moved`].
    Stepped(Option<Dir>),
    /// A choice went through: a page opened or an action fired (`ACCEPT`).
    Accept,
    /// A page was left, or a choice was refused (`DECLINE`).
    Decline,
    /// Something happened on a touch front end. Silent on a title whose
    /// `MenuCues::touch` is `None`.
    Touch(oag_gameplay::cue::TouchCue),
}

/// A menu's undrained [`Nav`]s, oldest first.
#[derive(Debug, Clone, Default)]
pub(super) struct Log(Vec<Nav>);

impl Log {
    pub(super) fn push(&mut self, nav: Nav) {
        self.0.push(nav);
    }

    pub(super) fn when(&mut self, condition: bool, nav: Nav) {
        if condition {
            self.0.push(nav);
        }
    }
}

/// Where a reset moves a row to.
enum Reset {
    /// A choice row's index.
    Choice(usize),
    /// A toggle row's state.
    Toggle(bool),
}

/// The direction a value stepped in.
fn step_dir(step: i32) -> Dir {
    if step < 0 { Dir::Left } else { Dir::Right }
}

impl Menu {
    /// The navigation sounds called for since the last call, oldest first.
    ///
    /// Drained by the caller each tick, after [`Self::update`] and
    /// [`Self::pointer`]; a menu nobody drains just keeps the log, which a
    /// stage that does not play them should not leave unbounded - the
    /// composition root drains it either way.
    #[must_use]
    pub fn take_nav(&mut self) -> Vec<Nav> {
        std::mem::take(&mut self.nav.0)
    }

    /// Which way the last page change went, and forgets it. Taken after every batch of input,
    /// so a pop that changed no drawn page cannot turn the next step forward into a step back.
    pub fn take_step(&mut self) -> super::Step {
        if std::mem::take(&mut self.stepped_back) {
            super::Step::Back
        } else {
            super::Step::Forward
        }
    }

    /// Logs a sound for something over the menu that is not a row, a pause
    /// screen's card.
    pub fn note_nav(&mut self, nav: Nav) {
        self.nav.push(nav);
    }

    /// Moves the selected row's value by `step`, wrapping.
    pub(super) fn adjust(&mut self, step: i32) -> Option<MenuEvent> {
        // A disabled row does not move, and does not report a change it did not
        // make. Checked here rather than in `update` so activating one is inert
        // too - `activate` steps an adjustable row forward.
        if self.selected_is_disabled() {
            return None;
        }
        let page = self.current();
        let row = self.cursor[page];
        // An item with a single value has nothing to step to, so reports no change.
        if self.is_item(row)
            && !self.offers_arrows(row, self.definition.pages[page].entries.get(row)?)
        {
            return None;
        }
        let entry = self.definition.pages[page].entries.get_mut(row)?;

        match entry {
            Entry::Choice {
                setting,
                values,
                current,
                ..
            } => {
                let count = values.len() as i32;
                if count == 0 {
                    return None;
                }
                *current = (*current as i32 + step).rem_euclid(count) as usize;
                self.nav.push(Nav::Stepped(Some(step_dir(step))));
                Some(MenuEvent::Changed {
                    setting: setting.clone(),
                    // The stored value, not the label: a settings file holds
                    // `16_Track`, never the words a player read.
                    value: Value::Text(values[*current].value.clone()),
                })
            }
            Entry::Toggle { setting, on, .. } => {
                *on = !*on;
                self.nav.push(Nav::Stepped(Some(step_dir(step))));
                Some(MenuEvent::Changed {
                    setting: setting.clone(),
                    value: Value::Flag(*on),
                })
            }
            _ => None,
        }
    }

    /// Sets the selected row's value to its `at`th, for a list drawn as a strip of tiles where a
    /// tap names the entry. Nothing on a disabled row, one that is not a list, past its end or
    /// already there.
    pub(super) fn choose(&mut self, at: usize) -> Option<MenuEvent> {
        if self.selected_is_disabled() {
            return None;
        }
        let page = self.current();
        let row = self.cursor[page];
        let Entry::Choice {
            setting,
            values,
            current,
            ..
        } = self.definition.pages[page].entries.get_mut(row)?
        else {
            return None;
        };
        if at >= values.len() || at == *current {
            return None;
        }
        let dir = if at > *current { Dir::Right } else { Dir::Left };
        *current = at;
        self.nav.push(Nav::Stepped(Some(dir)));
        Some(MenuEvent::Changed {
            setting: setting.clone(),
            value: Value::Text(values[at].value.clone()),
        })
    }

    /// Records what `setting` is set to on a fresh install, for [`Self::reset`] to go back to.
    ///
    /// Supplied by whoever owns the settings, next to [`Self::seed`] and from the same
    /// source the settings loader fills a new file from, so the menus keep no table of
    /// their own. A value is matched the way `seed` matches one: text against a choice
    /// row's stored value, a flag against a toggle.
    pub fn set_default(&mut self, setting: &str, value: Value) {
        match self.defaults.iter_mut().find(|(key, _)| key == setting) {
            Some(held) => held.1 = value,
            None => self.defaults.push((setting.to_string(), value)),
        }
    }

    /// The words of the reset prompt the footer draws while the selected row is off its
    /// default ("RESET TO DEFAULT"). Supplied from the string table; empty offers none.
    pub fn set_reset_label(&mut self, label: &str) {
        label.clone_into(&mut self.reset_label);
    }

    /// The codepoint the title's faces draw as the reset button (its `Square` stand-in), which
    /// the prompt system redraws for the device in use. `None` where the title's glyphs are
    /// unread: the footer then shows the words alone.
    pub fn set_reset_glyph(&mut self, glyph: Option<char>) {
        self.reset_glyph = glyph;
    }

    /// See [`Self::set_reset_glyph`].
    #[must_use]
    pub fn reset_glyph(&self) -> Option<char> {
        self.reset_glyph
    }

    /// The reset prompt's words, when the footer should show it: the selected row is off its
    /// default and a label was supplied.
    #[must_use]
    pub fn reset_offered(&self) -> Option<&str> {
        if let Some(words) = self.item_toggle_offered() {
            return Some(words);
        }
        if !self.reset_label.is_empty() && self.can_reset() {
            return Some(self.reset_label.as_str());
        }
        self.square_action().map(|(_, words)| words)
    }

    /// Makes Square on a row that fires `on` fire `fires` instead of resetting, with `words`
    /// in the footer's Square prompt while that row is selected (Pulse's RACE CAMPAIGN opens
    /// the campaign editor this way). Empty `words` takes it away again.
    pub fn set_square_action(&mut self, on: Action, fires: Action, words: &str) {
        self.square_actions.retain(|(row, _, _)| *row != on);
        if !words.is_empty() {
            self.square_actions.push((on, fires, words.to_string()));
        }
    }

    /// The selected row's Square action and its words, when it has one and is not disabled.
    fn square_action(&self) -> Option<(Action, &str)> {
        if self.selected_is_disabled() {
            return None;
        }
        let Entry::Run { action, .. } = self.page().entries.get(self.cursor[self.current()])?
        else {
            return None;
        };
        self.square_actions
            .iter()
            .find(|(row, _, _)| row == action)
            .map(|(_, fires, words)| (*fires, words.as_str()))
    }

    /// Where the footer drew the reset prompt, `[x, y, width, height]` in the page's grid, so a
    /// click or a tap on it resets the row. Told after each draw by whoever draws the footer,
    /// and used by the next pointer tick.
    pub fn set_reset_rect(&mut self, rect: Option<[f32; 4]>) {
        self.reset_rect = rect;
    }

    /// Where the selected row's value would go on a reset: `None` for a row that holds no
    /// value, is disabled or pinned, has no recorded default, is already at it, or does
    /// not offer it (a list read off the disc may lack the default).
    fn reset_target(&self) -> Option<Reset> {
        if self.selected_is_disabled() {
            return None;
        }
        let entry = self.page().entries.get(self.cursor[self.current()])?;
        let setting = entry.setting()?;
        let default = &self.defaults.iter().find(|(key, _)| key == setting)?.1;
        match (entry, default) {
            (
                Entry::Choice {
                    values, current, ..
                },
                Value::Text(text),
            ) => {
                let at = values.iter().position(|v| &v.value == text)?;
                (at != *current).then_some(Reset::Choice(at))
            }
            (Entry::Toggle { on, .. }, Value::Flag(flag)) => {
                (flag != on).then_some(Reset::Toggle(*flag))
            }
            _ => None,
        }
    }

    /// Whether [`Self::reset`] would change the selected row. What a reset affordance asks
    /// before it shows itself.
    #[must_use]
    pub fn can_reset(&self) -> bool {
        self.reset_target().is_some()
    }

    /// Puts the selected row back on its default, reporting it as any other edit so the
    /// owner applies and persists it the same way. Nothing on a row that holds no value,
    /// is disabled, or is already there.
    pub(super) fn reset(&mut self) -> Option<MenuEvent> {
        // On a list page Square toggles the item (`items.rs`).
        if self.can_toggle(self.selected()) {
            return self.adjust(1);
        }
        let Some(target) = self.reset_target() else {
            let (fires, _) = self.square_action()?;
            self.nav.push(Nav::Accept);
            return Some(MenuEvent::Fired(fires));
        };
        let page = self.current();
        let row = self.cursor[page];
        let entry = self.definition.pages[page].entries.get_mut(row)?;
        let event = match (entry, target) {
            (
                Entry::Choice {
                    setting,
                    values,
                    current,
                    ..
                },
                Reset::Choice(at),
            ) => {
                *current = at;
                MenuEvent::Changed {
                    setting: setting.clone(),
                    value: Value::Text(values[at].value.clone()),
                }
            }
            (Entry::Toggle { setting, on, .. }, Reset::Toggle(flag)) => {
                *on = flag;
                MenuEvent::Changed {
                    setting: setting.clone(),
                    value: Value::Flag(flag),
                }
            }
            _ => return None,
        };
        self.nav.push(Nav::Stepped(None));
        Some(event)
    }

    /// Activates the selected row.
    pub(super) fn activate(&mut self) -> Vec<MenuEvent> {
        let page = self.current();
        let row = self.cursor[page];
        if let Some(event) = self.open_item() {
            self.nav.push(Nav::Accept);
            return vec![event];
        }
        let Some(entry) = self.definition.pages[page].entries.get(row) else {
            return Vec::new();
        };

        match entry {
            Entry::Submenu { target, .. } => {
                let target = *target;
                // A page that names its row opens on it, whichever row the cursor was left on:
                // one that asks "are you sure" opens on the way back, so a second press of the
                // key that opened it cancels.
                if let Some(row) = self.definition.pages[target]
                    .opens_on
                    .as_deref()
                    .and_then(|id| self.definition.pages[target].row_with_id(id))
                {
                    self.cursor[target] = row;
                }
                self.stack.push(target);
                self.snap_focus();
                self.nav.push(Nav::Accept);
                Vec::new()
            }
            // A row for something not built yet is focusable and refuses the confirm.
            Entry::Run { .. } if self.is_disabled(entry) => {
                self.nav.push(Nav::Decline);
                Vec::new()
            }
            Entry::Run {
                inputs: Some(inputs),
                ..
            } => {
                self.nav.push(Nav::Accept);
                vec![MenuEvent::Launch(inputs.clone())]
            }
            Entry::Run { action, .. } => {
                self.nav.push(Nav::Accept);
                vec![MenuEvent::Fired(*action)]
            }
            Entry::Back { .. } => self.back(),
            // Activating an adjustable row steps it forward, so a player who
            // only ever presses one button can still change everything. Left
            // and right are the discoverable way; this is the forgiving one.
            Entry::Choice { .. } | Entry::Toggle { .. } => {
                let changed = self.adjust(1);
                // A refused confirm is `DECLINE`, not silence.
                self.nav.when(changed.is_none(), Nav::Decline);
                changed.into_iter().collect()
            }
            Entry::Shortcut { action, .. } => {
                self.nav.push(Nav::Accept);
                vec![MenuEvent::Fired(*action)]
            }
            Entry::Binding { .. } | Entry::Inert { .. } => Vec::new(),
        }
    }

    /// Pops a page, or reports that the root was backed out of.
    ///
    /// Public because escape is not a game button and must not become one:
    /// mapping it onto `circle` would give the menus their back key and give a
    /// race a brake. The window layer therefore calls this directly, out of
    /// band with the tick loop, which is safe precisely because the menus hold
    /// no input state of their own - [`Self::update`] takes edges off a
    /// snapshot and this takes none at all.
    pub fn back(&mut self) -> Vec<MenuEvent> {
        // Resuming a race from its pause screen is START's cue, `ACCEPT` (measured).
        let resumes = self.pause_screen && self.stack.len() == 1;
        self.nav
            .push(if resumes { Nav::Accept } else { Nav::Decline });
        if self.stack.len() > 1 {
            self.stack.pop();
            self.stepped_back = true;
            self.snap_focus();
            if self.walked_in == Some(self.stack.len()) {
                self.walked_in = None;
                return vec![MenuEvent::LeftWalkedIn];
            }
            Vec::new()
        } else {
            vec![MenuEvent::Closed]
        }
    }
}
