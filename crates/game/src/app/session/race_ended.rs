//! What a player is told of a network race that ended before its finish, on the menus it leaves
//! them on.

use oag_net::ended::Early;

use super::Session;

/// The string id and English of what is said of `early`.
fn words(early: Early) -> (&'static str, &'static str) {
    match early {
        Early::HostLeft => crate::lan_list::HOST_LEFT,
        Early::WithoutYou => ("OAG_NET_WITHOUT_YOU", "THE RACE STARTED WITHOUT YOU"),
        Early::NotLoaded => ("OAG_NET_NOT_LOADED", "THE RACE COULD NOT BE LOADED"),
        Early::Ended => ("OAG_NET_ENDED_EARLY", "THE RACE ENDED EARLY"),
    }
}

impl Session {
    /// Why the race of `reason` ended, asked before the menus take its link.
    pub(crate) fn race_ended_early(&self, reason: &str) -> Option<Early> {
        // Without a lobby another player's machine runs it.
        let hosted = self.online.is_none();
        self.net.as_ref().and_then(|_| Early::read(reason, hosted))
    }

    /// [`Self::race_ended_early`] for a race still waiting to start.
    pub(crate) fn race_ended_before_start(&self, reason: &str) -> Option<Early> {
        let players = self
            .online
            .as_ref()
            .is_none_or(|online| online.player_hosted_race);
        self.net
            .as_ref()
            .and_then(|_| Early::read_before_start(reason, players))
    }

    /// Says it once the menus are up: in the room the player is back in, else over the menus.
    pub(crate) fn say_race_ended(&mut self, early: Option<Early>) {
        let Some((id, english)) = early.map(words) else {
            return;
        };
        let text = self
            .shell
            .as_ref()
            .and_then(|shell| shell.strings.get(id))
            .unwrap_or(english)
            .to_string();
        if !self.online_race_ended(&text) {
            self.notice = Some(super::shot_open::Notice::new(text));
        }
    }
}
