//! Ship Select once per seated person, on a split-screen race box.
//!
//! The join screen seats people ([`oag_input::lobby::Lobby`]); Track Select is
//! one pick for the race, any device driving it; then **Ship Select opens once
//! per seat, in seat order, and only that seat's device drives it** - seat 0 is
//! the player the settings belong to, and every later seat leaves the settings
//! alone and keeps its pick in [`Session::split_picks`] until the launch carries
//! them into `oag_raceplay::Options::seat_picks`.
//!
//! **Where this comes from.** Wipeout HD authors it: its `Team Selection
//! Player 1` leads to `Team Selection Player 2`, each titled by its own string
//! (`FE_SHIPSEL_P1`, `FE_SHIPSEL_P2`), and the second's back button is bound
//! to a pad (`InputPad`) in the file. Wipeout Pulse's PS2 disc authors a
//! different screen, both players at once on one page (`Team SelectionSplit`);
//! every other title authors neither, and this one-after-the-other flow is what
//! all of them get. See `docs/ui/selection-screens.md`.
//!
//! **The shared page** keeps one row per half ([`SharedRow`]), apart from the single-player
//! pick within a run of the game: the first row on a fresh profile, then whatever each half was
//! last left on, confirmed or not. Measured on the PS2 original
//! (`docs/ui/selection-screens.md`, "What a seat opens on").
//!
//! **Ours, unlike the original across a restart:** once both halves confirm, the first half's
//! pick is stored as the player's, and the first half opens on the stored pick after a restart.
//! The second half stores nothing.
//!
//! **Chosen, not measured**, for the one-screen-per-seat flow:
//!
//! - A seat opens on the team after the previous seat's, so a bare confirm from
//!   everyone races different teams. Two people may still take the same one.
//! - The pointer drives whichever seat's screen is open, whatever its device:
//!   only one screen is up at a time, so a click is unambiguous.
//! - Back on a later seat returns to the seat before; back on the first goes to
//!   Track Select, as it always did. A later seat's page hears the first seat's
//!   Back too, which HD and Omega do (measured); beyond two seats that is chosen.
//! - A title that authors no `FE_SHIPSEL_P<n>` string reads its Ship Select
//!   title with `PLAYER <n>` after it.

use oag_gameplay::input::{Button, Input};
use oag_input::lobby::{Lobby, Press};
use oag_ui_screens::picker::{Entry, Event, Kind, Layout};

use crate::app::picker_stage::{LiveryAxis, PickerStage};
use crate::app::screen_stage::{Pickers, Screen};
use crate::app::session::Session;

/// The input of a one-screen-per-seat Ship Select. A later seat's screen also hears the first
/// seat's Back, as HD's and Omega's `Team Selection Player 2` does
/// (`docs/ui/selection-screens.md`, "HD's and Omega's split Ship Select, measured"). With three
/// seats or more this is **chosen, not measured**.
pub(super) fn page_input<D: Copy + PartialEq>(
    lobby: Option<&Lobby<D>>,
    seat: usize,
    presses: &[Press<D>],
    back: Button,
) -> Input {
    let mut page = input(lobby, seat, presses);
    if seat > 0 && input(lobby, 0, presses).is_pressed(back) {
        page.inject_press(back);
    }
    page
}

/// What the shared page's buttons do to a confirmed half, decided by the button Back is on
/// (`docs/ui/selection-screens.md`, "A confirmed half").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HeldHalf {
    /// Back on the triangle, as the PS2 original has it (measured): cross on a held half takes
    /// the hold back, the first seat's Back leaves held or not, the second's does nothing.
    CrossReleases,
    /// Back on the circle, derived from HD's and Omega's Player 1 then Player 2 screens (measured
    /// there, not on a shared page): cross on a held half does nothing, either seat's Back takes a
    /// hold back, and with none held only the first seat's leaves.
    BackReleases,
}

impl HeldHalf {
    pub(super) fn of(back: Button) -> Self {
        if back == Button::Triangle {
            Self::CrossReleases
        } else {
            Self::BackReleases
        }
    }
}

/// One seat's finished pick: what the screen was on, to reopen it there, and
/// what the race is told.
#[derive(Debug, Clone)]
pub(crate) struct SeatChoice {
    /// The entry id the screen selected (a base team, not a combined variant).
    pub(crate) entry_id: String,
    /// The livery row's id (`""` is the baseline).
    pub(crate) livery: String,
    /// What the race build receives for this seat.
    pub(crate) pick: oag_raceplay::SeatPick,
}

/// One half of the shared page as it was last left: the team entry and its livery row.
#[derive(Debug, Clone, Default)]
pub(crate) struct SharedRow {
    pub(crate) team: String,
    pub(crate) livery: String,
}

/// The buttons `seat`'s device pressed this tick, as a menu input.
///
/// A device's presses are what the join screen already reads
/// (`Controls::device_presses`): the pad's own press events and the keyboard's
/// newly pressed bits, so a press shorter than a tick still counts and two pads
/// are told apart. A seat with no device in the lobby reads nothing.
pub(super) fn input<D: Copy + PartialEq>(
    lobby: Option<&Lobby<D>>,
    seat: usize,
    presses: &[Press<D>],
) -> Input {
    let device = lobby.and_then(|lobby| lobby.seats().get(seat)).copied();
    let mask = presses
        .iter()
        .filter(|press| Some(press.device) == device)
        .fold(0, |mask, press| mask | press.buttons);
    let mut input = Input::new();
    input.begin_frame(mask);
    input
}

impl Session {
    /// People seated in the race box now: `1` when it is an ordinary race.
    pub(super) fn split_count(&self) -> usize {
        if self.launch_cell().is_some() {
            return 1;
        }
        self.split_lobby.as_ref().map_or(1, Lobby::count).max(1)
    }

    /// `(seat, seated)` for a Ship Select that belongs to a seat, `None` for an
    /// ordinary race's.
    pub(super) fn seat_of_picker(&self, seat: usize) -> Option<(usize, usize)> {
        let count = self.split_count();
        (count > 1).then_some((seat, count))
    }

    /// The team and livery a seat's screen opens on.
    ///
    /// On the shared page, each half's [`SharedRow`], else the pick stored when the game started
    /// for the first half and the first row for the second. On a page per seat, seat 0 is the settings' own (`None` livery: the caller's rule), and a later seat reopens
    /// on what it picked before, or else on the team after the previous seat's.
    pub(super) fn seat_opening(&self, seat: usize, entries: &[Entry]) -> (String, Option<String>) {
        if self.pair_layouts().is_some() {
            if let Some(row) = &self.shared_rows[seat.min(1)] {
                return (row.team.clone(), Some(row.livery.clone()));
            }
            if seat == 0
                && let Some(team) = self.stored_lead_team()
            {
                return (team.to_string(), Some(self.stored_lead_livery(team)));
            }
            let first = entries.first().map(|entry| entry.id.clone());
            return (first.unwrap_or_default(), Some(String::new()));
        }
        if seat == 0 {
            let title = self.shell.as_ref().map(|shell| shell.title);
            let team = title.map_or(self.settings.race.team.as_str(), |title| {
                self.settings.race.opening_team(title)
            });
            return (team.to_string(), None);
        }
        if let Some(choice) = self.split_picks.get(seat - 1) {
            return (choice.entry_id.clone(), Some(choice.livery.clone()));
        }
        let previous = match seat {
            1 => self.settings.race.team.as_str(),
            _ => self
                .split_picks
                .get(seat - 2)
                .map_or("", |choice| choice.entry_id.as_str()),
        };
        let next = entries
            .iter()
            .position(|entry| entry.id == previous)
            .map_or(0, |at| (at + 1) % entries.len().max(1));
        (
            entries
                .get(next)
                .map_or_else(String::new, |entry| entry.id.clone()),
            None,
        )
    }

    /// The team stored when the game started, `None` for a profile that had picked none.
    fn stored_lead_team(&self) -> Option<&str> {
        let title = self.shell.as_ref()?.title;
        Some(self.stored_lead.as_ref()?.opening_team(title))
    }

    /// The livery stored with it, on the axis `team`'s row is stepped on.
    fn stored_lead_livery(&self, team: &str) -> String {
        let Some(stored) = &self.stored_lead else {
            return String::new();
        };
        let skins = self
            .shell
            .as_ref()
            .and_then(|shell| shell.team_details.iter().find(|details| details.id == team))
            .is_some_and(|details| !details.skins.is_empty());
        if skins {
            match self.shell.as_ref() {
                Some(shell) => {
                    oag_raceplay::ship_select::livery_row::stored_on_skin_row(shell.title, stored)
                        .to_string()
                }
                None => stored.skin.clone(),
            }
        } else {
            stored.variant.clone()
        }
    }

    /// The first half of the shared page is the player the settings belong to: store what it
    /// confirmed, as a confirmed single-player Ship Select does.
    fn store_lead(&mut self, team: &str, livery: &str, axis: LiveryAxis, fixed: bool) {
        self.settings.race.pick_team(team);
        if !fixed {
            let forced_skin = self.mode_paints_the_field();
            match axis {
                LiveryAxis::Skin if forced_skin => {
                    super::livery::forced_pick(&mut self.settings.race, livery);
                }
                LiveryAxis::Skin => match self.shell.as_ref() {
                    Some(shell) => oag_raceplay::ship_select::livery_row::pick_on_skin_row(
                        shell.title,
                        &mut self.settings.race,
                        livery,
                    ),
                    None => self.settings.race.skin = livery.to_string(),
                },
                LiveryAxis::Variant => self.settings.race.variant = livery.to_string(),
            }
        }
        let fresh_row = self.has_fresh_variant();
        super::livery::confirmed(&mut self.settings.race, axis, fixed, fresh_row);
        self.resupply_race_variant();
        self.benchmark.save_in_background(&self.settings);
    }

    /// The two halves of the source's own `Team SelectionSplit`, when this race
    /// box has exactly two seats and the source authors one.
    pub(super) fn pair_layouts(&self) -> Option<[Layout; 2]> {
        if self.split_count() != 2 {
            return None;
        }
        self.shell.as_ref()?.ship_select_split.clone()
    }

    /// `layout` titled for the seat, when the screen is a seat's.
    pub(super) fn seat_layout(&self, mut layout: Layout, seat: Option<(usize, usize)>) -> Layout {
        let (Some((index, _)), Some(shell)) = (seat, self.shell.as_ref()) else {
            return layout;
        };
        if self.pair_layouts().is_some() {
            // The authored page has one title and no per-seat one.
            return layout;
        }
        let number = index + 1;
        layout.title = match shell.strings.get(&format!("FE_SHIPSEL_P{number}")) {
            Some(authored) => authored.to_string(),
            None => {
                let player = shell.strings.get("OAG_JOIN_PLAYER").unwrap_or("PLAYER");
                format!("{} - {player} {number}", layout.title)
            }
        };
        layout
    }

    /// Seat `index` confirmed: keep its pick, and open the next seat's screen or
    /// launch the race.
    pub(super) fn confirm_seat(&mut self, index: usize, count: usize) {
        if self.stack.pickers().is_none() {
            return;
        }
        let Some(Screen::Picker(Pickers { picker, .. })) = self.pop_screen() else {
            return;
        };
        let chosen = picker.model.selected().map(|entry| entry.id.clone());
        let livery = picker
            .model
            .variant()
            .map(|(id, _)| id.clone())
            .unwrap_or_default();
        let axis = picker.livery_axis;
        let fixed = picker.model.fixed_livery();
        if let Some(id) = &chosen {
            self.speak_name(Kind::Ship, id);
        }
        if index == 0 {
            // Seat 0's confirmed team is a pick (`Race::open_team` only showed a fresh row).
            if let Some(id) = &chosen {
                self.settings.race.pick_team(id);
            }
            let fresh_row = self.has_fresh_variant();
            super::livery::confirmed(&mut self.settings.race, axis, fixed, fresh_row);
            self.benchmark.save_in_background(&self.settings);
            self.split_picks.clear();
        } else if let Some(entry_id) = chosen {
            self.split_picks.truncate(index - 1);
            let pick = self.seat_pick(&entry_id, &livery, axis);
            self.split_picks.push(SeatChoice {
                entry_id,
                livery,
                pick,
            });
        }
        if index + 1 < count && self.open_ship_picker_for(index + 1) {
            return;
        }
        self.launch_from_settings();
    }

    /// Keeps what a half of the shared page is on, confirmed or not. A livery the mode fixes is
    /// not the player's, so the row keeps the one it had.
    pub(super) fn remember_shared_row(&mut self, partner: bool) {
        let Some(open) = self.stack.pickers() else {
            return;
        };
        let half = if partner {
            open.partner.as_deref()
        } else {
            Some(&open.picker)
        };
        let Some(half) = half else {
            return;
        };
        let Some(team) = half.model.selected().map(|entry| entry.id.clone()) else {
            return;
        };
        let livery = match half.model.variant() {
            Some((id, _)) if !half.model.fixed_livery() => id.clone(),
            _ => match &self.shared_rows[usize::from(partner)] {
                Some(row) => row.livery.clone(),
                None if !partner => self.stored_lead_livery(&team),
                None => String::new(),
            },
        };
        self.shared_rows[usize::from(partner)] = Some(SharedRow { team, livery });
    }

    /// A seat on the shared page confirmed (`partner` is the second seat): hold
    /// its pick, and launch once both are held, storing the first half's ([`Self::store_lead`]).
    pub(super) fn confirm_shared(&mut self, partner: bool) {
        let Some(open) = self.stack.pickers_mut() else {
            return;
        };
        let held = if partner {
            open.partner.as_deref_mut()
        } else {
            Some(&mut open.picker)
        };
        let Some(held) = held else {
            return;
        };
        if held.model.is_locked() {
            return;
        }
        held.model.lock();
        let chosen = held.model.selected().map(|entry| entry.id.clone());
        let both = open.picker.model.is_locked()
            && open.partner.as_deref().is_some_and(|p| p.model.is_locked());
        self.remember_shared_row(partner);
        if let Some(id) = &chosen {
            self.speak_name(Kind::Ship, id);
        }
        if !both {
            return;
        }
        let Some(open) = self.stack.pickers() else {
            return;
        };
        let held = |picker: &PickerStage| {
            let team = picker.model.selected().map(|entry| entry.id.clone())?;
            let livery = picker.model.variant().map(|(id, _)| id.clone());
            Some((
                team,
                livery.unwrap_or_default(),
                picker.livery_axis,
                picker.model.fixed_livery(),
            ))
        };
        let first = held(&open.picker);
        let second = open.partner.as_deref().and_then(held);
        let lead = first.map(|(team, livery, axis, fixed)| {
            self.store_lead(&team, &livery, axis, fixed);
            self.seat_race(&team, (!fixed).then_some(livery.as_str()), axis)
        });
        if let Some((entry_id, livery, axis, _)) = second {
            let pick = self.seat_pick(&entry_id, &livery, axis);
            self.split_picks = vec![SeatChoice {
                entry_id,
                livery,
                pick,
            }];
        }
        self.pop_screen();
        self.launch_race_box(lead.as_ref());
    }

    /// Cross or Back from one half of the shared page (`partner` is the second seat), under the
    /// [`HeldHalf`] rule. `false` when it is left for the caller: the first seat leaving the page.
    pub(super) fn shared_button(&mut self, partner: bool, event: Event) -> bool {
        let rule = HeldHalf::of(self.roles_with_help(Button::Triangle).back);
        let Some(open) = self.stack.pickers() else {
            return true;
        };
        let Some(second) = open.partner.as_deref() else {
            return true;
        };
        let held = [open.picker.model.is_locked(), second.model.is_locked()];
        let own = held[usize::from(partner)];
        match event {
            Event::Confirmed if !own => {
                self.play_navs(event.nav());
                self.confirm_shared(partner);
            }
            Event::Confirmed if rule == HeldHalf::CrossReleases => {
                self.play_navs(event.nav());
                self.release_halves([!partner, partner]);
            }
            Event::Back if rule == HeldHalf::BackReleases && held.contains(&true) => {
                self.play_navs(event.nav());
                self.release_halves(held);
            }
            Event::Back if !partner => return false,
            _ => {}
        }
        true
    }

    /// Takes back the confirm of each half marked, `[first, second]`.
    fn release_halves(&mut self, halves: [bool; 2]) {
        let Some(open) = self.stack.pickers_mut() else {
            return;
        };
        if halves[0] {
            open.picker.model.unlock();
        }
        if halves[1]
            && let Some(partner) = open.partner.as_deref_mut()
        {
            partner.model.unlock();
        }
    }

    /// An event of the second seat on the shared page.
    pub(crate) fn handle_partner(&mut self, event: Event) {
        match event {
            Event::Confirmed | Event::Back => {
                self.shared_button(true, event);
            }
            Event::Moved | Event::VariantChanged => {
                self.play_navs(event.nav());
                if let Some(open) = self.stack.pickers_mut()
                    && let Some(partner) = open.partner.as_deref_mut()
                {
                    partner.refresh_preview(&self.gpu);
                }
                self.remember_shared_row(true);
            }
            // A shared page's halves author no Help.
            Event::Help => {}
        }
    }

    /// Back from a later seat: forget its pick and return to the seat before.
    pub(super) fn back_seat(&mut self, index: usize) {
        if self.stack.pickers().is_some() {
            self.pop_screen();
        }
        self.split_picks.truncate(index.saturating_sub(1));
        self.open_ship_picker_for(index - 1);
    }

    /// The settings as they would be for a seat that picked `team`: a copy, so the stored pick
    /// stays the player's. `livery` of `None` leaves the stored one.
    fn seat_race(
        &self,
        team: &str,
        livery: Option<&str>,
        axis: LiveryAxis,
    ) -> oag_raceplay::settings::Race {
        let mut race = self.settings.race.clone();
        race.team = team.to_string();
        if let Some(livery) = livery {
            let hull = self.shell.as_ref().is_some_and(|shell| {
                oag_raceplay::ship_select::livery_row::hull_of(shell.title, livery).is_some()
            });
            (race.variant, race.skin) = match axis {
                LiveryAxis::Skin if !hull => (String::new(), livery.to_string()),
                LiveryAxis::Skin | LiveryAxis::Variant => (livery.to_string(), String::new()),
            };
        }
        race
    }

    /// What the race is told for a seat that picked `team` in `livery`
    /// ([`pick_for`], on a copy of the settings so the first player's stay theirs).
    fn seat_pick(&self, team: &str, livery: &str, axis: LiveryAxis) -> oag_raceplay::SeatPick {
        let Some(shell) = self.shell.as_ref() else {
            return oag_raceplay::SeatPick {
                team: team.to_string(),
                hull_variant: None,
                skin: None,
                livery: None,
            };
        };
        let race = self.seat_race(team, Some(livery), axis);
        pick_for(shell.title, &shell.teams, &race)
    }

    /// Drops the split-screen race box: the lobby, the picks made in it and any
    /// the last launch carried.
    pub(crate) fn drop_split_lobby(&mut self) {
        self.split_lobby = None;
        self.split_picks.clear();
        if let Some(options) = self.race_options.as_mut() {
            options.seat_picks.clear();
        }
    }
}

/// What the race is told for a seat whose settings are `race`: the same combination of team and
/// variant the single-player launch makes ([`crate::app::session::menus::apply_race_team`]).
fn pick_for(
    title: &'static oag_title::Title,
    teams: &[oag_ui::menu::Choice],
    race: &oag_raceplay::settings::Race,
) -> oag_raceplay::SeatPick {
    let mut options = oag_raceplay::Options::default();
    for warning in
        crate::app::session::menus::team::apply_race_team(title, teams, race, &mut options)
    {
        log::warn!("{warning}");
    }
    oag_raceplay::SeatPick {
        team: options.team.unwrap_or_else(|| race.team.clone()),
        hull_variant: options.hull_variant,
        skin: options.skin,
        livery: options.livery,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_gameplay::input::Button;
    use oag_input::lobby::Device;

    fn press(device: Device<u8>, button: Button) -> Press<u8> {
        Press {
            device,
            buttons: button.bit(),
        }
    }

    fn lobby() -> Lobby<u8> {
        let mut lobby = Lobby::new();
        lobby.join(Device::Pad(7));
        lobby.join(Device::Pad(9));
        lobby
    }

    /// A seat's picked model row reaches the race: the directory in the team id and the livery
    /// folder beside it, on HD and on Omega. 2048's craft rows and Pulse's skins carry none.
    #[test]
    fn a_seats_model_row_carries_its_livery() {
        let pick = |title, team: &str, variant: &str, skin: &str| {
            let race = oag_raceplay::settings::Race {
                team: team.to_string(),
                variant: variant.to_string(),
                skin: skin.to_string(),
                ..oag_raceplay::settings::Race::default()
            };
            pick_for(title, &[oag_ui::menu::Choice::labelled(team, team)], &race)
        };
        for title in [oag_hd::TITLE, oag_omega::TITLE] {
            let skinned = pick(title, "Feisar", "@livery2", "");
            assert_eq!(skinned.team, "Feisar", "{}", title.name);
            assert_eq!(skinned.livery.as_deref(), Some("livery2"), "{}", title.name);
            let chrome = pick(title, "Feisar", "_c1@livery4", "");
            assert_eq!(chrome.team, "Feisar_c1", "{}", title.name);
            assert_eq!(chrome.livery.as_deref(), Some("livery4"), "{}", title.name);
            assert_eq!(pick(title, "Feisar", "", "").livery, None, "{}", title.name);
        }
        let later = pick(oag_2048::TITLE, "Feisar2048", "3", "");
        assert_eq!((later.team.as_str(), later.livery), (r"Feisar2048\3", None));
        let pulse = pick(oag_pulse::TITLE, "Qirex", "", "Alternative");
        assert_eq!(pulse.skin.as_deref(), Some("Alternative"));
        assert_eq!(pulse.livery, None);
    }

    /// Two pads press at once: each seat's screen hears its own pad and not the
    /// other's, which is what keeps one player's confirm off another's pick.
    #[test]
    fn a_seat_hears_only_its_own_device() {
        let presses = [
            press(Device::Pad(7), Button::Down),
            press(Device::Pad(9), Button::Cross),
        ];
        let lobby = lobby();
        let first = input(Some(&lobby), 0, &presses);
        assert!(first.is_pressed(Button::Down) && !first.is_pressed(Button::Cross));
        let second = input(Some(&lobby), 1, &presses);
        assert!(second.is_pressed(Button::Cross) && !second.is_pressed(Button::Down));
    }

    /// A device with no seat, the keyboard here, and a seat past the lobby read
    /// nothing at all.
    #[test]
    fn a_stranger_and_an_empty_seat_hear_nothing() {
        let presses = [press(Device::Keyboard, Button::Cross)];
        let lobby = lobby();
        assert!(!input(Some(&lobby), 0, &presses).is_pressed(Button::Cross));
        assert!(!input(Some(&lobby), 5, &presses).is_pressed(Button::Cross));
        assert!(!input::<u8>(None, 0, &presses).is_pressed(Button::Cross));
    }

    /// A seat a physical keyboard took on the join screen hears that keyboard's raw presses, which
    /// the session keeps feeding through Ship Select (`Session::device_key`), and not the
    /// anonymous keyboard's: the window's own key events are the same presses again once the
    /// keyboards are told apart. Fails if the seat's device stops matching its presses.
    #[test]
    fn a_named_keyboards_seat_hears_its_raw_presses_alone() {
        use oag_input::pad::KeyboardId;
        let (a, b) = (Device::Keys(KeyboardId(0)), Device::Keys(KeyboardId(1)));
        let mut lobby = Lobby::<u8>::new();
        lobby.join(a);
        lobby.join(b);
        let presses = [
            press(b, Button::Cross),
            press(Device::Keyboard, Button::Down),
        ];
        let first = input(Some(&lobby), 0, &presses);
        assert!(!first.is_pressed(Button::Cross) && !first.is_pressed(Button::Down));
        let second = input(Some(&lobby), 1, &presses);
        assert!(second.is_pressed(Button::Cross) && !second.is_pressed(Button::Down));
    }
}
