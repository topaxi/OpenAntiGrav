//! A host's waiting room: connections that have said hello and are waiting for the head
//! count to be fixed.
//!
//! A fixed-size server ([`crate::host::Host`] as `oag-server` runs it) welcomes a hello at
//! once, because the race it carries already has its head count. A LAN host does not know
//! it until its player presses START, and the welcome carries the race, so the welcomes are
//! held here. Joiners wait on their reliable stream meanwhile; [`Lobby::take`] hands the
//! links over, in the order they arrived, to be seated with [`crate::host::Host::seat`].

use crate::sentences;
use oag_title::cross_play::Half;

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
    /// The title they have open, empty for the host's.
    title: String,
    /// The family they can race in, empty for none.
    family: String,
    /// The hello's token: the seat a later leg of a Tournament asks for.
    token: String,
    /// The ship variants their install does not ship.
    lacks: Vec<String>,
    link: Box<dyn Link>,
}

/// What a room says of the titles it takes.
#[derive(Debug, Clone, Default)]
pub struct Titles {
    /// The host's own.
    pub host: String,
    /// The host's half of its family, where the race it offers is one the family shares
    /// ([`crate::lan::Config::shared`]).
    pub half: Option<Half>,
}

/// The connections waiting to be seated.
#[derive(Default)]
pub struct Lobby {
    /// Connected, hello not read yet.
    joining: Vec<Joining>,
    waiting: Vec<Waiting>,
    /// The ship variants this host does not ship.
    absent_ships: Vec<String>,
    titles: Titles,
    /// What a joiner that lacks a race mod is sent; absent, nothing is.
    #[cfg(all(feature = "mod-share", not(target_arch = "wasm32")))]
    shelf: Option<crate::mod_share::Shelf>,
}

fn no_such_ship() -> Control {
    rejected(sentences::HOST_LACKS_SHIP.to_string())
}

/// Whether `ships` names `team`.
fn names(ships: &[String], team: &str) -> bool {
    !team.is_empty() && ships.iter().any(|ship| ship.eq_ignore_ascii_case(team))
}

fn rejected(reason: String) -> Control {
    Control::Reject { reason }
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

    /// Which titles this room takes in: without this, whatever a hello says.
    pub fn take_titles(&mut self, titles: Titles) {
        self.titles = titles;
    }

    /// Whether somebody waiting has another title open than the host.
    #[must_use]
    pub fn mixed(&self) -> bool {
        self.waiting
            .iter()
            .any(|waiting| self.is_other(&waiting.title))
    }

    fn is_other(&self, title: &str) -> bool {
        !title.is_empty() && !self.titles.host.is_empty() && title != self.titles.host
    }

    /// Why somebody with `title` open, who races `family` and flies `team`, cannot join the
    /// people waiting; `None` when they can. A room open to the family takes only craft every
    /// title of it has, whoever is in it, so that nobody shuts the other title out. A mixed one
    /// takes only people who hold the family's content too.
    fn title_refusal(&self, title: &str, family: &str, team: &str) -> Option<Control> {
        let flies = |half: Half| team.is_empty() || half.flies(team);
        if !self.is_other(title) && !self.mixed() {
            return (!self.titles.half.is_none_or(flies)).then(no_such_ship);
        }
        let Some(half) = self.titles.half else {
            return Some(rejected(sentences::other_title(
                format!("{:?}", self.titles.host),
                format!("{title:?}"),
            )));
        };
        let ours = half.play().family;
        if family != ours || self.waiting.iter().any(|waiting| waiting.family != ours) {
            return Some(Control::LacksContent {
                family: ours.to_string(),
            });
        }
        (!flies(half)).then(no_such_ship)
    }

    /// Why somebody flying `team` with `lacks` cannot join the people waiting: one of them
    /// flies a ship they lack, or lacks theirs, so the race START would start could not be
    /// loaded by all.
    fn ship_refusal(&self, team: &str, lacks: &[String]) -> Option<Control> {
        if self.waiting.iter().any(|w| names(lacks, &w.team)) {
            return Some(rejected(sentences::SOMEONES_SHIP_LACKED.to_string()));
        }
        let without = self.waiting.iter().find(|w| names(&w.lacks, team))?;
        Some(rejected(sentences::lacks_your_ship(&without.name)))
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
            let refusal = match Control::decode(&bytes) {
                Ok(Control::Hello {
                    protocol,
                    name,
                    team,
                    livery,
                    title,
                    family,
                    token,
                    lacks,
                }) if protocol == PROTOCOL
                    && !self
                        .absent_ships
                        .iter()
                        .any(|ship| ship.eq_ignore_ascii_case(&team)) =>
                {
                    match self
                        .title_refusal(&title, &family, &team)
                        .or_else(|| self.ship_refusal(&team, &lacks))
                    {
                        Some(refusal) => refusal,
                        None => {
                            self.waiting.push(Waiting {
                                name,
                                team,
                                livery,
                                title,
                                family,
                                token,
                                lacks,
                                link,
                            });
                            continue;
                        }
                    }
                }
                Ok(Control::Hello { protocol, .. }) if protocol == PROTOCOL => no_such_ship(),
                Ok(Control::Hello { protocol, .. }) => {
                    rejected(sentences::host_protocol(PROTOCOL, protocol))
                }
                Ok(other) => rejected(sentences::expected_hello(format!("{other:?}"))),
                Err(e) => rejected(format!("{e}")),
            };
            log::warn!("net: refused a connection: {refusal:?}");
            link.send_control(&refusal);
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

    /// The token each waiting person's hello carried, in the order of [`Self::names`].
    #[must_use]
    pub fn tokens(&self) -> Vec<String> {
        self.waiting.iter().map(|w| w.token.clone()).collect()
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
                title: String::new(),
                family: String::new(),
                token: String::new(),
                lacks: Vec::new(),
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

    /// A room never holds somebody who could not load its race: a joiner that lacks a ship
    /// already picked, or whose pick somebody waiting lacks, is turned away at the hello.
    #[test]
    fn a_hello_that_would_leave_the_start_unable_to_load_is_turned_away() {
        let mut lobby = Lobby::new();
        let hello = |lobby: &mut Lobby, name: &str, team: &str, lacks: &[&str]| {
            let (mut joiner, host) = Loopback::pair();
            joiner.send_control(&Control::Hello {
                protocol: PROTOCOL,
                name: name.into(),
                team: team.into(),
                livery: String::new(),
                title: String::new(),
                family: String::new(),
                token: String::new(),
                lacks: lacks.iter().map(|s| (*s).to_string()).collect(),
            });
            lobby.join(Box::new(host));
            lobby.poll();
            joiner.recv_control().map(|got| got.expect("decodes"))
        };
        assert_eq!(hello(&mut lobby, "ADA", "Feisar_c1", &[]), None);
        assert_eq!(
            hello(&mut lobby, "BO", "Assegai", &["feisar_C1"]),
            Some(Control::Reject {
                reason: sentences::SOMEONES_SHIP_LACKED.into()
            })
        );
        assert_eq!(hello(&mut lobby, "CY", "Assegai", &["AG-Sys_c1"]), None);
        assert_eq!(
            hello(&mut lobby, "DEE", "ag-sys_c1", &[]),
            Some(Control::Reject {
                reason: sentences::lacks_your_ship("CY")
            })
        );
        assert_eq!(lobby.names(), ["ADA", "CY"]);
    }
}
