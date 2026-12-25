//! The player's skin folder, read when the menus open and again when Ship Select does
//! (`docs/gameplay/player-skins.md`, "The folder").

use super::Session;

impl Session {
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
