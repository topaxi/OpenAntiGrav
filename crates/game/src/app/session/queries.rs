//! The CRAFT TITLE/TRACK TITLE/TEAM rows' query answers, for the RACE page and a
//! mod's two-title race page alike.
//!
//! Split out of [`super::menus`] under this project's 1,000-line ceiling
//! (`scripts/check-file-size.py`) - a move, with no behaviour change, except
//! for the CRAFT TITLE/TEAM/VARIANT guest-roster fold this file introduced
//! alongside the split. [`oag_raceplay::ship_select::livery_row::variant_choices`]/
//! [`super::menus::combine_variant`] stay there: they are shared with the
//! ordinary RACE page's own VARIANT row, not this module's alone.

use log::warn;

use crate::title_lists;
use oag_ui::{menu, strings};

use super::Session;
use super::disc_data::DiscData;

/// Brings a stored setting into step with the list its row is about to be
/// given, by **`Menu::supply`'s own rule**: keep the stored value when the new
/// list still offers it, take the first one otherwise, and hold nothing at all
/// when the list is empty. `Menu::seed` can only move a row to a value its list
/// carries and `supply` resets an unmatched row to index 0, so without this the
/// row would show one value while the setting a launch reads holds another
/// (`crate::title_lists::settle_queries` is the same rule for a mod's picks).
pub(super) fn settle(stored: &mut String, offered: &[menu::Choice]) {
    if !offered.iter().any(|choice| choice.value == *stored) {
        *stored = offered
            .first()
            .map(|choice| choice.value.clone())
            .unwrap_or_default();
    }
}

/// CRAFT TITLE's own offered list - `titles` plus a synthetic "Wipeout HD"
/// choice when 2048 is among them and a real HD source is not, so 2048's
/// reused twelve teams stay reachable even with no real disc to reach them
/// from. Absent when a real HD source already offers the row, so the two
/// never both appear.
///
/// A free function over `titles` rather than a method reading `self.titles`
/// directly so it is unit-testable against hand-built candidates - see
/// `tests` below - without a live `Session`, which needs a window.
fn craft_title_choices(titles: &[oag_ui_screens::shell::launcher::Candidate]) -> Vec<menu::Choice> {
    let mut choices: Vec<menu::Choice> = titles
        .iter()
        .map(|candidate| menu::Choice::plain(candidate.title()))
        .collect();
    for guest in titles
        .iter()
        .filter_map(|c| c.playable()?.race.guest_roster)
    {
        let mounted = titles
            .iter()
            .any(|candidate| candidate.title() == guest.reships);
        let entry = match (mounted, guest.alongside_label) {
            (true, Some(label)) => label,
            (true, None) => continue,
            (false, _) => guest.reships,
        };
        if !choices.iter().any(|choice| choice.value == entry) {
            choices.push(menu::Choice::plain(entry));
        }
    }
    choices
}

/// Which of `titles` backs `craft_title` - the matching one if it is there,
/// or Wipeout 2048's own package when "Wipeout HD" is named and no real HD
/// source is among `titles`.
///
/// **For a craft title only** (a `craft_titles` row, `teams_of`, `variants_of`,
/// the launch's craft side). 2048 reships
/// Wipeout HD/Fury's own twelve-team roster verbatim under a tree of its own
/// (`oag_title::RaceDefaults::guest_roster`) - a real disc still wins when
/// this machine has one, matching `oag_assets::Archives::open_with_packs`'s
/// own precedent that a more canonical source always wins a collision.
/// A `tracks_of` answer does not call this: 2048's own circuits are not HD's,
/// so no fallback applies there.
///
/// A free function for the same testability reason [`craft_title_choices`]
/// is.
pub(super) fn resolve_craft_backing<'a>(
    titles: &'a [oag_ui_screens::shell::launcher::Candidate],
    craft_title: &str,
) -> Option<&'a oag_ui_screens::shell::launcher::Candidate> {
    let alongside = |candidate: &&oag_ui_screens::shell::launcher::Candidate| {
        candidate
            .playable()
            .and_then(|title| title.race.guest_roster)
            .is_some_and(|guest| guest.alongside_label == Some(craft_title))
    };
    titles
        .iter()
        .find(alongside)
        .or_else(|| titles.iter().find(|c| c.title() == craft_title))
        .or_else(|| {
            titles.iter().find(|candidate| {
                candidate
                    .playable()
                    .and_then(|title| title.race.guest_roster)
                    .is_some_and(|guest| guest.reships == craft_title)
            })
        })
}

/// The list a table-form query offers, off the survey `titles` and the custom-track scan.
/// `None` when the title the query names cannot be opened here.
///
/// `teams_of` is a craft title's roster ([`craft_catalogue`]: the guest roster of ADR-0035
/// folded in, narrowed to the companion class); `variants_of` resolves its title the same way;
/// `tracks_of` on CUSTOM is the scan's files, each checked against its host disc and the
/// companion craft title.
///
/// While the disc a list comes from is being read, the list is empty rather than the one the
/// row holds: that one belongs to the title picked before, and a launch would not race what it
/// shows. An empty row keeps its saved pick (`title_lists::settle_queries`).
fn query_lists(
    titles: &[oag_ui_screens::shell::launcher::Candidate],
    custom: &crate::custom_tracks::Scan,
    strings: &oag_ui::language::StringTable,
    modes: &mut ModeList<'_>,
    query: menu::Query,
    args: title_lists::QueryArgs<'_>,
) -> Option<Vec<menu::Choice>> {
    match query {
        menu::Query::ModesOf => two_title_modes(titles, modes, strings, args),
        menu::Query::TracksOf if args.title == crate::custom_tracks::CUSTOM => {
            let craft = args
                .companion
                .and_then(|craft| resolve_craft_backing(titles, craft))
                .and_then(oag_ui_screens::shell::launcher::Candidate::playable);
            Some(custom_track_choices(titles, custom, strings, craft))
        }
        menu::Query::TeamsOf => {
            let candidate = resolve_craft_backing(titles, args.title)?;
            let title = candidate.playable()?;
            if modes.data.catalogue(&candidate.source).is_none() {
                return Some(Vec::new());
            }
            let catalogue =
                craft_catalogue(titles, modes.data, args.title, args.companion.unwrap_or(""))?;
            title_lists::query_choices(query, &catalogue, title, None, args.mode)
        }
        menu::Query::VariantsOf => {
            let candidate = resolve_craft_backing(titles, args.title)?;
            let title = candidate.playable()?;
            let catalogue = match args.companion {
                Some(_) => title_lists::Catalogue {
                    tracks: Vec::new(),
                    every_track: Vec::new(),
                    teams: Vec::new(),
                    multiplayer_teams: Vec::new(),
                },
                None if modes.data.catalogue(&candidate.source).is_none() => {
                    return Some(Vec::new());
                }
                None => craft_catalogue(titles, modes.data, args.title, "")?,
            };
            title_lists::query_choices(query, &catalogue, title, args.companion, args.mode)
        }
        _ => {
            let candidate = titles
                .iter()
                .find(|candidate| candidate.title() == args.title)?;
            let title = candidate.playable()?;
            match modes.data.catalogue(&candidate.source) {
                Some(Ok(catalogue)) => {
                    title_lists::query_choices(query, catalogue, title, args.companion, args.mode)
                }
                Some(Err(e)) => {
                    warn!("{}: {e}", candidate.source);
                    None
                }
                None => (query == menu::Query::TracksOf).then(Vec::new),
            }
        }
    }
}

/// What `modes_of` answers from: the booted title's MODE list, and what the craft discs hold.
pub(super) struct ModeList<'a> {
    pub booted: &'a [menu::Choice],
    pub data: &'a mut DiscData,
}

/// The booted title's MODE list narrowed to what the craft title `args.title` names can race on
/// the circuits of the track title the companion names ([`title_lists::two_title_offers`]).
/// While the craft's disc is still being read, a mode that may need it stays listed, dimmed, so
/// a saved pick is not overwritten. `None` when this machine has no such craft title.
fn two_title_modes(
    titles: &[oag_ui_screens::shell::launcher::Candidate],
    modes: &mut ModeList<'_>,
    strings: &oag_ui::language::StringTable,
    args: title_lists::QueryArgs<'_>,
) -> Option<Vec<menu::Choice>> {
    let candidate = resolve_craft_backing(titles, args.title)?;
    let craft = candidate.playable()?;
    // The track title's own circuit list decides whether it has one the mode is offered on.
    let no_circuit = args
        .companion
        .and_then(|name| titles.iter().find(|candidate| candidate.title() == name))
        .is_some_and(|candidate| {
            let Some(title) = candidate.playable() else {
                return false;
            };
            matches!(modes.data.catalogue(&candidate.source), Some(Ok(catalogue))
            if !catalogue.tracks.iter().any(|(track, _)| {
                title_lists::offers_circuit(title, oag_race::Mode::Detonator, track)
            }))
        });
    let held = modes.data.held(&candidate.source, craft);
    let reading = held.is_none();
    let held = held.unwrap_or_default();
    let track = args
        .companion
        .and_then(|name| titles.iter().find(|candidate| candidate.title() == name))
        .and_then(oag_ui_screens::shell::launcher::Candidate::playable);
    let offered = |choice: &menu::Choice| {
        let Some(mode) = oag_race::Mode::from_name(&choice.value) else {
            return Some(choice.clone());
        };
        if mode == oag_race::Mode::Detonator && no_circuit {
            return None;
        }
        if title_lists::two_title_offers(mode, craft, held, track) {
            return Some(choice.clone());
        }
        // Offered if the disc turns out to hold the data: asked as though it did.
        let every: Vec<String> = craft
            .detonator_data()
            .into_iter()
            .map(str::to_string)
            .collect();
        (reading && title_lists::two_title_offers(mode, craft, &every, track)).then(|| {
            let why = strings
                .get("OAG_REMIX_CHECKING_DISC")
                .unwrap_or("checking the disc");
            choice.clone().unusable(why)
        })
    };
    Some(modes.booted.iter().filter_map(offered).collect())
}

/// [`crate::class_names::name_union_rows`] off the catalogues already read; a circuit whose disc
/// is still being read is named when `resupply_queries` runs again.
fn name_union_rows(
    menu: &mut menu::Menu,
    titles: &[oag_ui_screens::shell::launcher::Candidate],
    data: &mut DiscData,
    union: &[menu::Choice],
    strings: &oag_ui::language::StringTable,
) {
    crate::class_names::name_union_rows(menu, union, strings, |name, track| {
        let candidate = titles.iter().find(|candidate| candidate.title() == name)?;
        let title = candidate.playable()?;
        let Some(Ok(catalogue)) = data.catalogue(&candidate.source) else {
            return None;
        };
        Some((title, catalogue.track(track)?.location.clone()))
    });
}

/// The custom tracks as TRACK offers them under CUSTOM: the scan's files, each unavailable
/// with the reason when its host disc is not here or `craft` cannot race it.
fn custom_track_choices(
    titles: &[oag_ui_screens::shell::launcher::Candidate],
    custom: &crate::custom_tracks::Scan,
    strings: &oag_ui::language::StringTable,
    craft: Option<&'static oag_title::Title>,
) -> Vec<menu::Choice> {
    let mut choices = custom.choices(strings);
    for choice in &mut choices {
        if choice.unavailable.is_some() {
            continue;
        }
        let Some(listing) = custom.listing(&choice.value) else {
            continue;
        };
        if let Some(host) = listing.host.as_deref()
            && let Err(why) = crate::custom_tracks::host_disc(titles, host)
        {
            choice.unavailable = Some(why);
        } else if let Some(why) = crate::custom_tracks::not_offered(listing, craft) {
            choice.unavailable = Some(why);
        }
    }
    choices
}

impl Session {
    /// Re-lists the rows whose `values_from` carries an `of`, for the values the settings they
    /// read hold now, and settles the mod picks under them (`title_lists::settle_queries`).
    /// `changed` limits it to the queries that read that setting.
    pub(crate) fn resupply_queries(&mut self, changed: Option<&str>) {
        let strings = strings::project_table(self.settings.language.as_deref());
        let union = self.speed_classes_union();
        let (titles, custom) = (&self.titles, &self.custom_tracks);
        let mut modes = ModeList {
            booted: self.shell.as_ref().map_or(&[][..], |shell| &shell.modes),
            data: &mut self.disc_data,
        };
        let mod_settings = &mut self.settings.mod_settings;
        if let Some(stage) = self.stack.menus_mut() {
            title_lists::settle_queries(&mut stage.menu, mod_settings, changed, |query, args| {
                query_lists(titles, custom, &strings, &mut modes, query, args)
            });
            if let Some(shell) = &self.shell {
                let menu = &mut stage.menu;
                name_union_rows(menu, titles, modes.data, &union, &shell.strings);
            }
        }
    }

    /// Called once a frame: when a disc has been read, re-lists the rows that waited for it.
    pub(crate) fn poll_disc_data(&mut self) {
        if !self.disc_data.poll() {
            return;
        }
        self.resupply_queries(None);
    }

    /// [`Self::resupply_queries`] on a model not yet on screen.
    pub(crate) fn resolve_menu_queries(&mut self, model: &mut menu::Menu, shell: &super::Shell) {
        let strings = strings::project_table(self.settings.language.as_deref());
        let union = self.speed_classes_union();
        let (titles, custom) = (&self.titles, &self.custom_tracks);
        let mut modes = ModeList {
            booted: &shell.modes,
            data: &mut self.disc_data,
        };
        title_lists::settle_queries(
            model,
            &mut self.settings.mod_settings,
            None,
            |query, args| query_lists(titles, custom, &strings, &mut modes, query, args),
        );
        name_union_rows(model, titles, modes.data, &union, &shell.strings);
    }

    /// CRAFT TITLE's own offered list - [`craft_title_choices`]'s own doc
    /// comment for the rule.
    pub(super) fn craft_title_choices(&self) -> Vec<menu::Choice> {
        craft_title_choices(&self.titles)
    }

    /// Every speed class any title this machine can currently open a source
    /// for authors, as one ladder, filtered to the rungs this build can put a
    /// ship on.
    ///
    /// # Built from what is actually here, not from a list of every title
    ///
    /// [`Self::titles`] is the survey of *readable* sources, so a machine
    /// holding only the Pulse images unions Pulse's ladder and nothing else,
    /// and a machine that also has Wipeout Pure unions Pure's five rungs in
    /// too. A class whose title is absent is not offered at all - not greyed,
    /// not shown as a hint that the disc exists elsewhere. Drawing nothing is
    /// the honest absence; an entry that cannot load is not.
    ///
    /// That is the same rule the rows above it already follow: `TRACK TITLE`
    /// offers the titles this machine can open rather than the four this
    /// project knows about.
    ///
    /// # Vector is authored, raceable, and offered here
    ///
    /// Wipeout Pure authors a fifth rung, `VECTOR`, in every one of its race
    /// teams' `handlingstats.xml` files, and this build can put a ship on it -
    /// a race carries the rung as the name the disc spells and resolves it
    /// against the file that authored it, so no four-wide table
    /// had to grow a fifth entry. `is_selectable` says `true` for it and
    /// filters nothing here: with a Pure image present the *union* genuinely
    /// contains five names and this row offers all five.
    ///
    /// **This is the union row.** `oag_title::SpeedClasses::is_offered_on_race_page` is a
    /// *different*, narrower filter the ordinary RACE page's own row applies
    /// instead (`crate::scoreboard::speed_class_choices`): it drops a ladder's
    /// `union_only` rungs (2048's `SUPERPHANTOM`). See `docs/architecture/menus.md`,
    /// "SPEED CLASS".
    pub(super) fn speed_classes_union(&self) -> Vec<menu::Choice> {
        let ladders = self
            .titles
            .iter()
            .filter_map(|candidate| candidate.playable()?.race.speed_classes);
        let union = oag_title::SpeedClasses::union(ladders);
        super::menus::to_choices(
            union
                .into_iter()
                .filter(|name| oag_title::SpeedClasses::is_selectable(name))
                .collect(),
        )
    }

    /// A two-title race page's AI DIFFICULTY options: the four tiers and a `none` option
    /// the row is pinned to while the chosen class has no controller
    /// (`oag_ai::coverage`), labelled with the reason.
    pub(super) fn ai_difficulties(&self) -> Vec<menu::Choice> {
        let table = strings::project_table(self.settings.language.as_deref());
        let mut choices: Vec<menu::Choice> = ["novice", "skilled", "elite", "ace"]
            .into_iter()
            .map(menu::Choice::plain)
            .collect();
        choices.push(menu::Choice::labelled(
            "none",
            table
                .get("OAG_RACE_NO_DRIVER")
                .unwrap_or("NO OPPONENTS: NO DRIVER FOR THIS CLASS")
                .to_string(),
        ));
        choices
    }
}

/// The roster a craft title offers: [`resolve_craft_backing`]'s title, with 2048's guest
/// roster folded in or out by which name was picked, and narrowed to the teams that author
/// `class` (none when `class` is empty).
pub(super) fn craft_catalogue(
    titles: &[oag_ui_screens::shell::launcher::Candidate],
    data: &mut DiscData,
    requested: &str,
    class: &str,
) -> Option<title_lists::Catalogue> {
    let candidate = resolve_craft_backing(titles, requested)?;
    let mut catalogue = match data.catalogue(&candidate.source)? {
        Ok(catalogue) => catalogue.clone(),
        Err(e) => {
            warn!("{}: {e}", candidate.source);
            return None;
        }
    };
    if let Some(guest) = candidate
        .playable()
        .and_then(|title| title.race.guest_roster)
    {
        if candidate.title() == requested {
            catalogue
                .teams
                .retain(|choice| !is_guest_team(guest, &choice.value));
        } else if requested == guest.reships || guest.alongside_label == Some(requested) {
            catalogue
                .teams
                .retain(|choice| is_guest_team(guest, &choice.value));
        }
    }
    // **A team whose files do not author the chosen class is hidden**
    // (chosen, not measured; `oag_title::RaceDefaults::team_races_class`).
    // Pure's VECTOR and 2048's SUPERPHANTOM are on one title's ladder or
    // one roster only, and a two-title race can pair them with a craft title whose
    // teams author neither: the TEAM row narrows, possibly to nothing,
    // rather than offering a team that fails to load.
    if let Some(title) = candidate.playable() {
        let class = class.trim();
        if !class.is_empty() {
            catalogue
                .teams
                .retain(|team| title.race.team_races_class(&team.value, class) != Some(false));
        }
    }
    Some(catalogue)
}

/// Whether `id` is one of `guest`'s reused teams - its own
/// [`oag_title::GuestRoster::variants`] list (2048's twelve HD/Fury teams).
fn is_guest_team(guest: &oag_title::GuestRoster, id: &str) -> bool {
    guest.variants.teams.contains(&id)
}

#[cfg(test)]
mod tests;
