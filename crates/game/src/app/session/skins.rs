//! The player's skin folder, read when the menus open and again when Ship Select does
//! (`docs/gameplay/player-skins.md`, "The folder").

use super::Session;

impl Session {
    /// The hull stem the circuit about to be raced forces on every craft
    /// ([`oag_title::RaceDefaults::hull_by_track_type`]).
    pub(super) fn circuit_hull(&self) -> Option<&'static str> {
        let shell = self.shell.as_ref()?;
        let track = self
            .launch_cell()
            .and(self.race_options.as_ref())
            .and_then(|options| options.track.clone())
            .unwrap_or_else(|| self.settings.race.track.clone());
        oag_raceplay::ship_select::livery_row::circuit_hull(
            shell.title,
            shell.tracks.iter().map(|(track, _)| track),
            &track,
        )
    }

    /// Which of the player's pictures a `mode` race about to be run offers.
    pub(super) fn skin_offer(&self, mode: oag_race::Mode) -> crate::app::picker_stage::Offer {
        self.shell.as_ref().map_or_else(Default::default, |shell| {
            crate::app::picker_stage::Offer::new(shell.title, mode, self.circuit_hull())
        })
    }

    /// Reads the folder on a worker, waiting for it only as long as a press may
    /// ([`super::preps::PRESS_WAIT`]); a scan that takes longer lands for the next screen.
    pub(super) fn rescan_skins(&self) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let Some(skins) = shell.title.race.player_skins else {
            return;
        };
        let teams = shell.teams.iter().map(|team| team.value.clone()).collect();
        let scan = oag_livery::user_skin::rescan(skins, teams);
        let _ = scan.wait_within(super::preps::PRESS_WAIT);
    }
}
