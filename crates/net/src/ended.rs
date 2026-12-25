//! Why a race ended before its finish, read from the reason its server gave.

/// A host that stopped: a LAN host whose player left, or a race server told to stop.
pub const HOST_STOPPED: &str = "the host stopped";

/// What the seats are told when the host's player leaves a race it hosts.
pub const PLAYER_HOST_LEFT: &str = "the host left: a player-hosted race ends with its host";

/// A race nobody was playing, ended to free its server's race slot.
pub const IDLE: &str = "the race ended early";

/// A game still loading when the race started without it.
pub const STARTED: &str = crate::sentences::RACE_STARTED;

/// How a load that took too long starts, when nobody was named as missing.
pub(crate) const NOT_LOADED: &str = "everyone connected but not everyone loaded";

/// How a load that took too long starts, before the people it waited for.
pub(crate) const TIMED_OUT: &str = "timed out after";

/// How a LAN host's own failed load starts.
pub(crate) const HOST_COULD_NOT_LOAD: &str = "the host could not load the race";

/// How the end of a link that closed under the race starts.
pub(crate) const LINK_CLOSED: &str = "the connection closed";

/// The lobby says the race is over and its link has nothing more to say: its server died.
pub const LOBBY_OVER: &str = "the lobby says the race is over";

/// This player left while the link was gone.
pub const GAVE_UP: &str = "the player left while reconnecting";

/// Whether a LAN joiner's link or exchange failed because the host is no longer there: it
/// left, quit or died. A link that only timed out counts too, so ask it of a room or a join,
/// not of a race, where [`Early::read`] tells a host that quit from a network that stalled.
/// A host's refusal is not one.
#[must_use]
pub fn host_gone(reason: &str) -> bool {
    [
        LINK_CLOSED,
        HOST_STOPPED,
        PLAYER_HOST_LEFT,
        crate::sentences::HOST_WENT_AWAY,
    ]
    .iter()
    .any(|part| reason.contains(part))
}

/// Why a race ended early, as a player is told it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Early {
    /// Its host left.
    HostLeft,
    /// It began while this machine still loaded.
    WithoutYou,
    /// It never began: somebody's load failed or took too long.
    NotLoaded,
    /// Anything else.
    Ended,
}

impl Early {
    /// `reason` read; `None` for a player who left by choice. `hosted` is a race another
    /// player's machine runs: a race server that stops is no host leaving.
    #[must_use]
    pub fn read(reason: &str, hosted: bool) -> Option<Self> {
        let says = |part: &str| reason.contains(part);
        // A host's game that quits takes its link down unsaid; one that times out may be this
        // machine's own network.
        let closed_by_peer = says(LINK_CLOSED) && !says("timed out");
        if says(GAVE_UP) {
            None
        } else if says(PLAYER_HOST_LEFT) || (hosted && (says(HOST_STOPPED) || closed_by_peer)) {
            Some(Self::HostLeft)
        } else if says(STARTED) {
            Some(Self::WithoutYou)
        } else if says(NOT_LOADED) || says(TIMED_OUT) || says(HOST_COULD_NOT_LOAD) {
            Some(Self::NotLoaded)
        } else {
            Some(Self::Ended)
        }
    }
}

impl Early {
    /// [`Self::read`] for a race that has not started. `players` is a race another player's
    /// machine runs, which is then the only peer a joiner waits on: a link lost there, timed out
    /// or closed, is that host gone.
    #[must_use]
    pub fn read_before_start(reason: &str, players: bool) -> Option<Self> {
        match Self::read(reason, players) {
            Some(Self::Ended) if players && host_gone(reason) => Some(Self::HostLeft),
            early => early,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_lost_before_the_start_is_the_host_gone() {
        let dead = format!("{LINK_CLOSED}: connection error: timed out");
        assert_eq!(Early::read(&dead, true), Some(Early::Ended));
        assert_eq!(Early::read_before_start(&dead, true), Some(Early::HostLeft));
        assert_eq!(Early::read_before_start(&dead, false), Some(Early::Ended));
        assert_eq!(Early::read_before_start(IDLE, true), Some(Early::Ended));
    }

    #[test]
    fn a_reason_is_read_as_what_the_player_is_told() {
        assert_eq!(Early::read(IDLE, false), Some(Early::Ended));
        let lan = |reason: &str| Early::read(reason, true);
        assert_eq!(lan(HOST_STOPPED), Some(Early::HostLeft));
        assert_eq!(
            lan(&format!("the connection closed: {HOST_STOPPED}")),
            Some(Early::HostLeft)
        );
        assert_eq!(
            Early::read(HOST_STOPPED, false),
            Some(Early::Ended),
            "a server is nobody's host"
        );
        assert_eq!(Early::read(PLAYER_HOST_LEFT, false), Some(Early::HostLeft));
        assert_eq!(lan(STARTED), Some(Early::WithoutYou));
        assert_eq!(
            lan("timed out after 60s waiting for bob"),
            Some(Early::NotLoaded)
        );
        assert_eq!(lan(GAVE_UP), None);
        assert_eq!(lan("the connection closed: timed out"), Some(Early::Ended));
        let quit = "the connection closed: reliable stream: finished early";
        assert_eq!(lan(quit), Some(Early::HostLeft));
        assert_eq!(Early::read(quit, false), Some(Early::Ended));
    }
}
