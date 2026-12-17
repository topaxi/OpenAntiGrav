//! Where a network race is run, and what that decides about the code its mods carry
//! (`docs/architecture/adr/0121-a-network-race-runs-its-mods-code-and-online-play-leaves-it-out.md`).
//!
//! Every machine of a race takes the path [`oag_raceplay::race_mods::mounting::race_mount`];
//! [`Venue::modules`] is the one thing that differs between LAN and online play.

use oag_raceplay::race_mods::mounting::Modules;

/// Whether an online race runs its mods' simulation modules.
///
/// It does not: a module is code by someone the player has not met, and the sandbox is the only
/// thing between it and the machine (docs/architecture/wasm-extensions/sandbox.md). Online play
/// leaves it out until that is trusted. A constant and not a setting, so neither a player nor
/// who runs a server can turn it on.
const ONLINE: Modules = Modules::LeaveOut;

/// How a machine came to a network race. Each machine judges it by its own side of the
/// connection, never by what the other end says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Venue {
    /// Hosted or joined from the LAN screens, HOST GAME and JOIN GAME.
    Lan,
    /// Anything else: a room a lobby gave out, a server's or a player's, and a server named on
    /// the command line.
    Online,
}

impl Venue {
    /// Whether a race here runs its mods' simulation modules.
    #[must_use]
    pub const fn modules(self) -> Modules {
        match self {
            Self::Lan => Modules::Run,
            Self::Online => ONLINE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lan_race_runs_mod_code_and_an_online_race_does_not() {
        assert_eq!(Venue::Lan.modules(), Modules::Run);
        assert_eq!(Venue::Online.modules(), Modules::LeaveOut);
    }
}
