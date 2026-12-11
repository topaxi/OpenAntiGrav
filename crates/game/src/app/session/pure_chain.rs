//! Opens and drives Wipeout Pure's SINGLE PLAYER chain over the menus - the
//! shape `session::campaign` has for the grid titles. The order of the screens
//! is the disc's (`oag_tables::pure_flow`), the state machine is
//! `crate::campaign::pure_chain`'s, the screen is
//! `oag_ui_screens::pure_chain`'s, and what the last screen before
//! `Team Selection` starts is the launch every campaign cell takes
//! (`Session::launch_campaign_cell`): the cell is carried to the race, which
//! evaluates its medal, and the finished race records it
//! (`Store::record_campaign`) into the table the next opening of the chain reads
//! its gates from.

use crate::campaign::pure_art::{Fills, Player};
use crate::campaign::pure_chain::{Chain, Chosen};
use crate::campaign::pure_list;
use log::warn;
use oag_tables::pure_ai_stats::PureClass;
use oag_tables::pure_flow::Step;
use oag_ui::menu::nav::Nav;
use oag_ui_screens::pure_chain::Event;

use crate::app::pure_chain_stage::PureChainStage;
use crate::app::screen_stage::Screen;

use super::Session;

impl Session {
    /// The main menu's campaign row on a title whose campaign is a chain:
    /// reads the disc's screens and events and opens `Single Player`. Called by
    /// [`Self::open_campaign`] with the archives it already opened.
    pub(super) fn open_pure_chain(&mut self, mut archives: oag_assets::Archives) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let title = shell.title;
        let strings = shell.strings.clone();
        let loaded = pure_list::load(&mut archives, title)
            .and_then(|campaign| Ok((campaign, pure_list::load_flow(&mut archives, title)?)));
        let (campaign, flow) = match loaded {
            Ok(loaded) => loaded,
            Err(error) => {
                warn!("{error:#} - SINGLE PLAYER has nothing to show");
                return;
            }
        };
        let art = Player::new(
            archives,
            oag_hud::sprite::Sheet::clone(&shell.sprites),
            shell.globals.clone(),
            shell.strings.clone(),
            (
                title
                    .campaign
                    .flow
                    .map_or_else(String::new, |files| files.selection.to_string()),
                Step::Class.screen().to_string(),
            ),
            Fills::of(&campaign, title.name, self.records.rows()),
        );
        let open = PureChainStage::new(
            // Every opening is the first screen on its first row, as the original's is
            // (`docs/formats/pure-campaign.md`, "The cursor").
            Chain::new(campaign, flow, PureClass::ALL[0]),
            strings,
            title,
            &self.records,
            art,
        );
        self.pure_classic_entries = open
            .chain()
            .campaign()
            .definition
            .tracks
            .iter()
            .filter_map(|track| {
                open.chain()
                    .campaign()
                    .track_entry(&track.name)
                    .map(|entry| (track.name.clone(), entry))
            })
            .collect();
        self.push_screen(Screen::PureChain(open));
    }

    /// The ship directories `Team Selection` must not offer yet: the teams
    /// the disc gates (`PI_Team`'s `<Unlock>` rows) that the profile has not
    /// opened. Empty on a title with no list campaign, and under `--unlock-all`.
    pub(crate) fn pure_locked_teams(&mut self) -> Vec<String> {
        let Some(shell) = self.shell.as_ref() else {
            return Vec::new();
        };
        // Before the source is opened: no list campaign, nothing to read.
        if shell.title.campaign.list_entry.is_none() || crate::unlock::unlock_all() {
            return Vec::new();
        }
        let title = shell.title;
        let records = self.records.clone();
        self.with_menu_archives("Team Selection", |archives| {
            pure_list::locked_teams_on(title, archives, &records)
        })
        .unwrap_or_default()
    }

    /// Opens the chain on the screen that picked the event named `name`, with the
    /// screens before it behind: `Team Selection`'s Back. The cursor rests on the
    /// first row (`docs/formats/pure-campaign.md`, "The cursor").
    pub(crate) fn reopen_pure_chain(&mut self, name: &str) {
        self.open_campaign();
        let Some(Screen::PureChain(open)) = self.stack.screen_mut() else {
            return;
        };
        if let Some(event) = open.chain().campaign().event_named(name) {
            open.chain_mut().return_to(&event);
            open.refresh(&self.records, false);
        }
    }

    /// One tick of the open screen: pad and pointer, and what came of either.
    pub(crate) fn tick_pure_chain(&mut self, pointer: &oag_ui::pointer::Pointer) {
        let roles = self.roles();
        let Some((Screen::PureChain(open), stage)) = self.stack.screen_and_menus_mut() else {
            return;
        };
        open.choice_mut().set_roles(roles);
        let mut events = open.choice_mut().update(self.controls.buttons_mut());
        events.extend(open.choice_mut().pointer(pointer, &stage.skin));
        open.choice_mut().follow(&stage.skin, 1.0 / 60.0);
        open.follow_art();
        open.art_mut().advance(1.0 / 60.0);
        open.advance_description(1.0 / 60.0);
        for event in events {
            self.handle_pure_chain(event);
        }
    }

    /// What one event of the open screen does. The pad path and the pointer path
    /// both end here, so a locked row refuses both alike.
    pub(crate) fn handle_pure_chain(&mut self, event: Event) {
        let Some(Screen::PureChain(open)) = self.stack.screen_mut() else {
            return;
        };
        match event {
            Event::Moved => self.play_navs(Some(Nav::Moved(None))),
            Event::Back => {
                if open.chain_mut().back() {
                    open.refresh(&self.records, false);
                } else {
                    self.pop_screen();
                }
                self.play_navs(Some(Nav::Decline));
            }
            Event::Confirmed(tag) => {
                let title = open.title();
                let chosen = crate::campaign::pure_chain::choose(
                    open.chain_mut(),
                    tag,
                    title,
                    &self.records,
                );
                match chosen {
                    Chosen::Refused => self.play_navs(Some(Nav::Decline)),
                    Chosen::Advanced => {
                        open.refresh(&self.records, false);
                        self.play_navs(Some(Nav::Accept));
                    }
                    Chosen::Start(event) => {
                        self.play_navs(Some(Nav::Accept));
                        self.launch_campaign_cell(event.cell, None);
                    }
                }
            }
        }
    }
}
