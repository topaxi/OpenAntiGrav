//! The ONLINE address prompt's note for a title an online lobby does not offer by default
//! (`docs/architecture/adr/0115-online-lobbies-do-not-offer-a-title-whose-official-servers-run.md`).

use super::Session;

impl Session {
    /// The note under the address question when this game's title is not offered by an online
    /// lobby unless its operator opts in (`Title::online_by_default`).
    pub(super) fn online_lan_only_note(&self) -> Option<String> {
        let shell = self.shell.as_ref()?;
        (!shell.title.online_by_default).then(|| {
            self.online_say(
                "OAG_ONLINE_LAN_ONLY",
                "THIS GAME IS LAN ONLY: ITS OFFICIAL SERVERS STILL RUN",
            )
        })
    }
}
