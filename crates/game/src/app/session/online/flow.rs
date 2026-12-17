//! Which lobby, which name and what comes next: the connect step as data, with no socket, no
//! screen and no settings file behind it (`docs/networking/online-lobby.md`, "The menus'
//! connect step").
//!
//! Every method answers with the [`Effect`]s the session is to carry out, in order.

use oag_net::wt::CertRefusal;

use crate::app::overlay::OnlineField as Field;
use crate::online_screen::with_port;
use crate::settings::Online as Saved;
use crate::settings::player::clean_name;

/// The lobby a connection is for, as the settings spell it: an empty `address` is the default
/// lobby, which a later build may move.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Target {
    pub(super) address: String,
    /// The pinned certificate, or empty to check it against the address's name.
    pub(super) hash: String,
}

impl Target {
    pub(super) fn is_default(&self) -> bool {
        self.address.is_empty()
    }
}

/// Why a lobby was not reached, or would not have this player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Failure {
    /// Nothing answered at the address.
    Unreachable,
    /// The handshake refused the certificate.
    Certificate(CertRefusal),
    /// The lobby is another build or speaks another protocol. Its words name build hashes,
    /// which do not say which side is older.
    Versions,
    /// The lobby refused the name.
    Name(String),
    /// Any other refusal, or a lobby that hung up before its welcome: its own words.
    Said(String),
}

/// A screen of rows with a line over them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Screen {
    /// The lobby was not reached.
    Failed(Failure),
    /// Which lobby: CHANGE LOBBY away from one that is not the default, or the ONLINE
    /// page's LOBBY row, which also asks the name again.
    Lobby {
        /// The way back to the default lobby is offered: the lobby is another one.
        to_default: bool,
        /// The name is offered too.
        name: bool,
    },
}

/// A row of a [`Screen`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    TryAgain,
    ChangeLobby,
    EnterAddress,
    DefaultLobby,
    Name,
    Back,
}

impl Screen {
    /// The rows above BACK.
    pub(super) fn actions(&self) -> Vec<Action> {
        match *self {
            Self::Failed(_) => vec![Action::TryAgain, Action::ChangeLobby],
            Self::Lobby { to_default, name } => std::iter::once(Action::EnterAddress)
                .chain(to_default.then_some(Action::DefaultLobby))
                .chain(name.then_some(Action::Name))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Effect {
    /// A keyboard, opened on `initial`, with why it is asked again.
    Ask {
        field: Field,
        initial: String,
        why: Option<Failure>,
    },
    /// Dial [`Flow::dial`] and say hello.
    Connect,
    Show(Screen),
    /// Write `settings.online`.
    Save(Saved),
    /// Store the player's name, the one every title shares.
    Name(String),
    /// Stay on, or go back to, the ONLINE page of the lobby already joined.
    Hub,
    /// Leave online play.
    Leave,
}

/// Where backing out of a question or a screen goes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Origin {
    /// Nothing yet: online play ends.
    Start,
    Failed(Failure),
    Hub,
}

#[derive(Debug, Clone)]
pub(super) struct Flow {
    /// The default lobby's address.
    default: String,
    /// The player's name, empty until one is stored.
    name: String,
    /// The name the question opens on while there is none.
    suggested: String,
    /// What `settings.online` holds: a typed lobby is written here only once it welcomes.
    saved: Saved,
    target: Target,
    /// An address typed and not yet in force: the certificate question is still up.
    typed: Target,
    origin: Origin,
}

impl Flow {
    pub(super) fn new(default: String, name: String, suggested: String, saved: Saved) -> Self {
        let mut flow = Self {
            default,
            name,
            suggested,
            target: Target::default(),
            typed: Target::default(),
            origin: Origin::Start,
            saved,
        };
        flow.target = flow.target_of(&flow.saved.address, &flow.saved.hash);
        flow
    }

    /// `address` and `hash` as a target: the default lobby, spelled out or left empty, is
    /// always the empty one with no pinned certificate.
    fn target_of(&self, address: &str, hash: &str) -> Target {
        let address = address.trim();
        if address.is_empty() || with_port(address).eq_ignore_ascii_case(&with_port(&self.default))
        {
            return Target::default();
        }
        Target {
            address: address.to_string(),
            hash: hash.to_string(),
        }
    }

    /// The host and port to dial, and the certificate field to judge it by.
    pub(super) fn dial(&self) -> (String, String) {
        (with_port(self.shown()), self.target.hash.clone())
    }

    /// The lobby's address as the player reads it.
    pub(super) fn shown(&self) -> &str {
        if self.target.is_default() {
            &self.default
        } else {
            &self.target.address
        }
    }

    /// The name to say hello with.
    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// ONLINE was chosen: a player with no name yet is asked for one, then the saved lobby is
    /// dialled.
    pub(super) fn open(&mut self) -> Vec<Effect> {
        self.origin = Origin::Start;
        if self.name.is_empty() {
            return vec![self.ask_name(None)];
        }
        vec![Effect::Connect]
    }

    fn ask_name(&self, why: Option<Failure>) -> Effect {
        let initial = if self.name.is_empty() {
            self.suggested.clone()
        } else {
            self.name.clone()
        };
        Effect::Ask {
            field: Field::Name,
            initial,
            why,
        }
    }

    pub(super) fn entered(&mut self, field: Field, text: &str) -> Vec<Effect> {
        let text = text.trim();
        match field {
            Field::Name => {
                let name = clean_name(text);
                if name.is_empty() {
                    return vec![self.ask_name(None)];
                }
                self.name.clone_from(&name);
                vec![Effect::Name(name), Effect::Connect]
            }
            Field::Address => {
                let target = self.target_of(text, "");
                if target.is_default() {
                    return self.use_default();
                }
                // The hash typed for this address before is offered again.
                let known = [
                    (&self.target.address, &self.target.hash),
                    (&self.saved.address, &self.saved.hash),
                ]
                .into_iter()
                .find(|(address, _)| address.eq_ignore_ascii_case(&target.address))
                .map(|(_, hash)| hash.clone())
                .unwrap_or_default();
                self.typed = Target {
                    hash: known.clone(),
                    ..target
                };
                vec![Effect::Ask {
                    field: Field::Hash,
                    initial: known,
                    why: None,
                }]
            }
            Field::Hash => {
                let hash = text.to_lowercase();
                // Asked again as typed: the keyboard counts the digits under it.
                if oag_net::wt::Trust::from_field(&hash).is_err() {
                    return vec![Effect::Ask {
                        field: Field::Hash,
                        initial: hash,
                        why: None,
                    }];
                }
                self.target = std::mem::take(&mut self.typed);
                self.target.hash = hash;
                vec![Effect::Connect]
            }
        }
    }

    /// A keyboard was closed without an answer.
    pub(super) fn cancelled(&mut self) -> Vec<Effect> {
        match self.origin.clone() {
            Origin::Start => vec![Effect::Leave],
            Origin::Failed(why) => {
                vec![Effect::Show(Screen::Failed(why))]
            }
            Origin::Hub => vec![Effect::Hub],
        }
    }

    /// The default lobby is chosen: remembered at once, as a choice with nothing to mistype.
    fn use_default(&mut self) -> Vec<Effect> {
        self.target = Target::default();
        self.saved.address.clear();
        self.saved.hash.clear();
        vec![Effect::Save(self.saved.clone()), Effect::Connect]
    }

    pub(super) fn chose(&mut self, screen: &Screen, action: Action) -> Vec<Effect> {
        match action {
            Action::TryAgain => vec![Effect::Connect],
            Action::ChangeLobby => self.change_lobby(),
            Action::EnterAddress => vec![self.ask_address()],
            Action::DefaultLobby => self.use_default(),
            Action::Name => vec![self.ask_name(None)],
            Action::Back => match (screen, &self.origin) {
                (Screen::Lobby { .. }, Origin::Failed(_) | Origin::Hub) => self.cancelled(),
                _ => vec![Effect::Leave],
            },
        }
    }

    fn ask_address(&self) -> Effect {
        Effect::Ask {
            field: Field::Address,
            initial: self.target.address.clone(),
            why: None,
        }
    }

    /// CHANGE LOBBY on the failure screen. On the default lobby there is no way back to
    /// offer, so the address is asked straight away.
    fn change_lobby(&mut self) -> Vec<Effect> {
        if self.target.is_default() {
            vec![self.ask_address()]
        } else {
            vec![Effect::Show(Screen::Lobby {
                to_default: true,
                name: false,
            })]
        }
    }

    /// LOBBY on the ONLINE page, which what is asked from here backs out to.
    pub(super) fn open_lobby(&mut self) -> Vec<Effect> {
        self.origin = Origin::Hub;
        vec![Effect::Show(Screen::Lobby {
            to_default: !self.target.is_default(),
            name: true,
        })]
    }

    /// The connection did not come to a welcome.
    pub(super) fn failed(&mut self, why: Failure) -> Vec<Effect> {
        self.origin = Origin::Failed(why.clone());
        match why {
            // Trying the same name again cannot help.
            Failure::Name(_) => vec![self.ask_name(Some(why))],
            _ => vec![Effect::Show(Screen::Failed(why))],
        }
    }

    pub(super) fn welcomed(&mut self) -> Vec<Effect> {
        self.saved.address.clone_from(&self.target.address);
        self.saved.hash.clone_from(&self.target.hash);
        self.origin = Origin::Hub;
        vec![Effect::Save(self.saved.clone()), Effect::Hub]
    }
}

#[cfg(test)]
mod tests;
