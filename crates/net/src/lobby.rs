//! A host's waiting room: connections that have said hello and are waiting for the head
//! count to be fixed.
//!
//! A fixed-size server ([`crate::host::Host`] as `oag-server` runs it) welcomes a hello at
//! once, because the race it carries already has its head count. A LAN host does not know
//! it until its player presses START, and the welcome carries the race, so the welcomes are
//! held here. Joiners wait on their reliable stream meanwhile; [`Lobby::take`] hands the
//! links over, in the order they arrived, to be seated with [`crate::host::Host::seat`].

use crate::link::Link;
use crate::wire::{Control, PROTOCOL};

/// The most connections a lobby keeps that have not said hello; past it the oldest is
/// closed. **Chosen.**
const MAX_JOINING: usize = 48;

/// A connection that has not said hello.
struct Joining {
    link: Box<dyn Link>,
    #[cfg(all(feature = "mod-share", not(target_arch = "wasm32")))]
    mods: crate::mod_share::Session,
}

struct Waiting {
    name: String,
    team: String,
    livery: String,
    link: Box<dyn Link>,
}

/// The connections waiting to be seated.
#[derive(Default)]
pub struct Lobby {
    /// Connected, hello not read yet.
    joining: Vec<Joining>,
    waiting: Vec<Waiting>,
    /// The ship variants this host does not ship.
    absent_ships: Vec<String>,
    /// What a joiner that lacks a race mod is sent; absent, nothing is.
    #[cfg(all(feature = "mod-share", not(target_arch = "wasm32")))]
    shelf: Option<crate::mod_share::Shelf>,
}

impl Lobby {
    /// A lobby with nobody in it.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sends `shelf`'s mods to a joiner that asks for them before its hello.
    #[cfg(all(feature = "mod-share", not(target_arch = "wasm32")))]
    pub fn share(&mut self, shelf: crate::mod_share::Shelf) {
        self.shelf = Some(shelf);
    }

    /// Turns away a hello that asks for one of `ships`, the variants this host does not
    /// ship.
    pub fn refuse_ships(&mut self, ships: Vec<String>) {
        self.absent_ships = ships;
    }

    /// A new connection. It waits when its hello arrives.
    pub fn join(&mut self, link: Box<dyn Link>) {
        if self.joining.len() >= MAX_JOINING {
            self.joining.remove(0);
        }
        self.joining.push(Joining {
            link,
            #[cfg(all(feature = "mod-share", not(target_arch = "wasm32")))]
            mods: crate::mod_share::Session::default(),
        });
    }

    /// Refuses every connection that has not said hello, saying why.
    pub fn turn_away(&mut self, reason: &str) {
        for mut joining in std::mem::take(&mut self.joining) {
            joining.link.send_control(&Control::Reject {
                reason: reason.to_string(),
            });
        }
    }

    /// Reads hellos, refuses a protocol this build does not speak, and forgets a
    /// connection that closed while it waited.
    pub fn poll(&mut self) {
        let mut still = Vec::new();
        for mut joining in std::mem::take(&mut self.joining) {
            let message = joining.link.recv_reliable();
            #[cfg(all(feature = "mod-share", not(target_arch = "wasm32")))]
            let message = match self.share_step(&mut joining, message) {
                Ok(rest) => rest,
                Err(reason) => {
                    log::warn!("net: refused a connection: {reason}");
                    joining.link.send_control(&Control::Reject { reason });
                    continue;
                }
            };
            let Some(bytes) = message else {
                if joining.link.closed().is_none() {
                    still.push(joining);
                }
                continue;
            };
            let mut link = joining.link;
            let reason = match Control::decode(&bytes) {
                Ok(Control::Hello {
                    protocol,
                    name,
                    team,
                    livery,
                    ..
                }) if protocol == PROTOCOL
                    && !self
                        .absent_ships
                        .iter()
                        .any(|ship| ship.eq_ignore_ascii_case(&team)) =>
                {
                    self.waiting.push(Waiting {
                        name,
                        team,
                        livery,
                        link,
                    });
                    continue;
                }
                Ok(Control::Hello { protocol, .. }) if protocol == PROTOCOL => {
                    "the host does not have your ship".to_string()
                }
                Ok(Control::Hello { protocol, .. }) => {
                    format!("this host speaks protocol {PROTOCOL}, you speak {protocol}")
                }
                Ok(other) => format!("expected a hello, got {other:?}"),
                Err(e) => format!("{e}"),
            };
            log::warn!("net: refused a connection: {reason}");
            link.send_control(&Control::Reject { reason });
        }
        self.joining = still;
        self.waiting
            .retain(|waiting| waiting.link.closed().is_none());
    }

    /// The mod exchange of one connection: its message taken, what is due to it sent.
    /// Returns a message that is not part of it.
    #[cfg(all(feature = "mod-share", not(target_arch = "wasm32")))]
    fn share_step(
        &self,
        joining: &mut Joining,
        message: Option<Vec<u8>>,
    ) -> Result<Option<Vec<u8>>, String> {
        use crate::mod_share::wire::{Message, TAG};
        let Some(shelf) = &self.shelf else {
            return Ok(message);
        };
        let rest = match message {
            Some(bytes) if bytes.first() == Some(&TAG) => {
                let message = Message::decode(&bytes).map_err(|e| e.to_string())?;
                joining.mods.take(message, shelf)?;
                None
            }
            other => other,
        };
        joining.mods.pump(joining.link.as_mut(), shelf)?;
        Ok(rest)
    }

    /// Who is waiting, in the order they will be seated.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.waiting.iter().map(|w| w.name.clone()).collect()
    }

    /// How many are waiting.
    #[must_use]
    pub fn len(&self) -> usize {
        self.waiting.len()
    }

    /// Whether nobody is waiting.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    /// The team each waiting person asked for, in the order they will be seated.
    #[must_use]
    pub fn teams(&self) -> Vec<String> {
        self.waiting.iter().map(|w| w.team.clone()).collect()
    }

    /// The skin each waiting person asked for, in the order of [`Self::teams`].
    #[must_use]
    pub fn liveries(&self) -> Vec<String> {
        self.waiting.iter().map(|w| w.livery.clone()).collect()
    }

    /// Hands over everyone waiting, name and link, first arrival first.
    pub fn take(&mut self) -> Vec<(String, Box<dyn Link>)> {
        std::mem::take(&mut self.waiting)
            .into_iter()
            .map(|w| (w.name, w.link))
            .collect()
    }
}

impl std::fmt::Debug for Lobby {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lobby").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::Loopback;

    /// A host on plain HD turns a Fury variant away at the hello, before it can load the race
    /// with a ship it would fly differently.
    #[test]
    fn a_ship_this_host_does_not_ship_is_turned_away_by_name() {
        let mut lobby = Lobby::new();
        lobby.refuse_ships(vec!["Assegai_c1".into()]);
        let hello = |team: &str| {
            let (mut joiner, host) = Loopback::pair();
            joiner.send_control(&Control::Hello {
                protocol: PROTOCOL,
                name: team.into(),
                team: team.into(),
                livery: String::new(),
                token: String::new(),
            });
            (joiner, host)
        };
        let (mut refused, host) = hello("assegai_C1");
        lobby.join(Box::new(host));
        let (_taken, host) = hello("Assegai");
        lobby.join(Box::new(host));
        lobby.poll();
        assert_eq!(lobby.teams(), ["Assegai"]);
        assert!(matches!(
            refused.recv_control(),
            Some(Ok(Control::Reject { .. }))
        ));
    }
}
