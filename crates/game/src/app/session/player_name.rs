//! The player's name and tag: asked once on a first interactive launch, and editable from the
//! OPTIONS page.
//!
//! One name is stored for every title (`settings.player`); a title's [`Profile`] says whether it
//! shows the name and whether it also uses a tag. Pulse plays its own `<TagInput>` cell row
//! ([`Entry`]); every other title, and a Pulse source that
//! cannot spell the text, gets this project's grid.
//!
//! [`Profile`]: oag_title::profile::Profile

use log::{debug, warn};

use oag_ui_screens::campaign::footer::NavigationLegend;
use oag_ui_screens::player::entry::{Entry, Field};

use crate::app::overlay::{Prompt, Purpose};
use oag_ui_screens::player;

use super::Session;

impl Session {
    /// Asks for what a first interactive launch of this title is missing, once per run.
    pub(crate) fn ask_player(&mut self) {
        let Some(shell) = &self.shell else {
            return;
        };
        // A wallpaper takes no input, so a prompt over it would stand there for good.
        // A benchmark from the command line asks nothing first: it is on its way to a race.
        if self.demo.cli == Some(true) || self.benchmark.cli.is_some() {
            return;
        }
        let ask = player::what_to_ask(
            &shell.title.profile,
            &self.settings.player,
            self.interactive_launch,
            self.player_asked,
        );
        let purpose = match Field::of(ask) {
            None => return,
            Some(Field::Name) => Purpose::PlayerName,
            Some(Field::Tag) => Purpose::PlayerTag,
        };
        self.player_asked = true;
        self.open_player_prompt(purpose);
    }

    /// The OPTIONS page's PLAYER NAME row.
    pub(crate) fn edit_player_name(&mut self) {
        self.open_player_prompt(Purpose::PlayerName);
    }

    /// The OPTIONS page's PLAYER TAG row.
    pub(crate) fn edit_player_tag(&mut self) {
        self.open_player_prompt(Purpose::PlayerTag);
    }

    fn open_player_prompt(&mut self, purpose: Purpose) {
        let Some(shell) = &self.shell else {
            return;
        };
        let field = match purpose {
            Purpose::PlayerName => Field::Name,
            Purpose::PlayerTag => Field::Tag,
            _ => return,
        };
        let mut archives = self.tag_archives().ok();
        let Some(opened) = Entry::open(
            field,
            shell.title,
            archives.as_mut(),
            field.stored(&self.settings.player),
            Some(&shell.strings),
            self.roles().back,
        ) else {
            return;
        };
        match opened.fallback {
            None => debug!("player {field:?}: using Pulse's own TagInput"),
            Some(reason) => {
                debug!(
                    "player {field:?}: using the on-screen grid, not Pulse's TagInput - {reason}"
                )
            }
        }
        let prompt = match opened.entry {
            Entry::Row(row) => Prompt::tagging(purpose, *row),
            Entry::Grid(grid) => Prompt::typing(purpose, *grid),
        };
        if let Some(stage) = self.stack.menus_mut() {
            stage.prompt = Some(prompt);
        }
    }

    /// A name or tag prompt was accepted: store it, and go on to the tag when this title uses
    /// one and none is stored. An empty answer changes nothing, so a stored name is never
    /// blanked by a prompt that was accepted without typing.
    pub(crate) fn player_entered(&mut self, purpose: &Purpose, text: &str) {
        let field = match purpose {
            Purpose::PlayerName => Field::Name,
            Purpose::PlayerTag => Field::Tag,
            _ => return,
        };
        if !field.store(&mut self.settings.player, text) {
            return;
        }
        if let Err(e) = self.save_settings() {
            warn!("cannot remember the player name: {e:#}");
        }
        if let Some(stage) = self.stack.menus_mut()
            && let Some(legend) = &mut stage.nav_legend
        {
            legend.set_tag(&self.settings.player.tag);
        }
        if let Some(campaign) = self.stack.campaign_mut() {
            campaign.set_tag(&self.settings.player.tag);
        }
        if let Some(next) = self
            .shell
            .as_ref()
            .and_then(|shell| field.then(&self.settings.player, &shell.title.profile))
        {
            self.open_player_prompt(match next {
                Field::Name => Purpose::PlayerName,
                Field::Tag => Purpose::PlayerTag,
            });
        }
    }
}

/// `legend` with the stored tag set where `title` uses one, for a stage about to draw it.
pub(crate) fn tagged(
    legend: Option<NavigationLegend>,
    player: &oag_ui_screens::player::Player,
    title: &oag_title::Title,
) -> Option<NavigationLegend> {
    legend.map(|legend| legend.with_tag(player.footer_tag(&title.profile)))
}
