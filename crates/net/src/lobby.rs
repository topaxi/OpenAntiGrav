//! A host's waiting room: connections that have said hello and are waiting for the head
//! count to be fixed.
//!
//! A fixed-size server ([`crate::host::Host`] as `oag-server` runs it) welcomes a hello at
//! once, because the race it carries already has its head count. A LAN host does not know
//! it until its player presses START, and the welcome carries the race, so the welcomes are
//! held here. Joiners wait on their reliable stream meanwhile; [`Lobby::take`] hands the
//! links over, in the order they arrived, to be seated with [`crate::host::Host::seat`].
//!
//! A lobby told its room's settings ([`Lobby::describe`]) is also the room the players see: it
//! takes their picks and tells each of them the room, in the online lobby's own messages
//! ([`crate::wire::online::Message::Ready`] and [`Message::Room`]).

use crate::sentences;
use oag_title::cross_play::Half;

use crate::link::Link;
use crate::online::notes;
use crate::wire::online::{Member, Message, Phase, RoomSettings, Snapshot};
use crate::wire::{Control, PROTOCOL, can_fly, common_craft};

/// The most connections a lobby keeps that have not said hello; past it the oldest is
/// closed. **Chosen.**
const MAX_JOINING: usize = 48;

/// The most messages read from one waiting person a poll. Chosen: they send one per choice.
const PICKS_PER_POLL: usize = 8;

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
    /// Every craft their install can fly.
    flies: Vec<String>,
    /// Their pick stands: they are ready for START. Taken back while they choose another.
    ready: bool,
    /// The room as they were last told it.
    told: Vec<u8>,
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
    /// The family's name for the circuit of that race.
    pub circuit: String,
}

/// The connections waiting to be seated.
#[derive(Default)]
pub struct Lobby {
    /// Connected, hello not read yet.
    joining: Vec<Joining>,
    waiting: Vec<Waiting>,
    titles: Titles,
    /// The room's settings, for a lobby that shows its room.
    settings: Option<RoomSettings>,
    /// The room's line: why a START was refused.
    note: String,
    /// START was taken: the picks are the race's.
    starting: bool,
    /// What a joiner that lacks a race mod is sent; absent, nothing is.
    #[cfg(all(feature = "mod-share", not(target_arch = "wasm32")))]
    shelf: Option<crate::mod_share::Shelf>,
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

    /// Why somebody with `title` open, who races `family`, cannot join the people waiting;
    /// `None` when they can. Only a room open to the family takes another title of it, and a
    /// mixed one takes only people who hold the family's content.
    fn title_refusal(&self, title: &str, family: &str) -> Option<Control> {
        if !self.is_other(title) && !self.mixed() {
            return None;
        }
        let Some(half) = self.titles.half.filter(|_| self.open_to_family()) else {
            return Some(rejected(sentences::other_title(
                format!("{:?}", self.titles.host),
                format!("{title:?}"),
            )));
        };
        let ours = half.play().family;
        (family != ours || self.waiting.iter().any(|waiting| waiting.family != ours)).then(|| {
            Control::LacksContent {
                family: ours.to_string(),
            }
        })
    }

    /// Whether the race is one the family's other titles can join now: a race the family shares,
    /// hosted in a craft it flies.
    #[must_use]
    pub fn open_to_family(&self) -> bool {
        self.titles.half.is_some_and(|half| {
            self.waiting
                .first()
                .is_none_or(|host| host.team.is_empty() || half.flies(&host.team))
        })
    }

    /// Gives this lobby a room to show, with `settings`.
    pub fn describe(&mut self, settings: RoomSettings) {
        self.settings = Some(settings);
    }

    /// Who the START waits for: a person with no pick made, or one whose install cannot fly
    /// somebody's pick.
    #[must_use]
    pub fn waiting_for(&self) -> Vec<String> {
        self.waiting
            .iter()
            .filter(|w| !w.ready || self.waiting.iter().any(|o| !can_fly(&w.flies, &o.team)))
            .map(|w| w.name.clone())
            .collect()
    }

    /// A pick from the person at `index`. A craft the room does not take is left unmade.
    fn pick(&mut self, index: usize, team: String, livery: String, ready: bool) {
        // In a mixed room everybody flies the family's craft, and in one open to the family
        // every guest does, so that nobody shuts the other title out. The host's own choice is
        // what opens it.
        let family_only = self.mixed() || (index > 0 && self.open_to_family());
        let refused = (ready && team.is_empty())
            || self
                .titles
                .half
                .is_some_and(|half| family_only && !team.is_empty() && !half.flies(&team));
        if let Some(waiting) = self.waiting.get_mut(index).filter(|_| !refused) {
            waiting.team = team;
            waiting.livery = livery;
            waiting.ready = ready;
        }
    }

    /// Reads the waiting people's picks.
    fn hear_picks(&mut self) {
        for index in 0..self.waiting.len() {
            for _ in 0..PICKS_PER_POLL {
                let Some(bytes) = self.waiting[index].link.recv_reliable() else {
                    break;
                };
                match Message::decode(&bytes) {
                    Ok(Message::Ready {
                        team,
                        livery,
                        ready,
                        ..
                    }) => self.pick(index, team, livery, ready),
                    _ => log::debug!("net: a waiting person sent something that is no pick"),
                }
            }
        }
    }

    /// Tells everyone waiting the room as it now stands, once for each change.
    fn tell(&mut self) {
        let Some(settings) = self.settings.clone() else {
            return;
        };
        if self.waiting_for().is_empty() {
            self.note.clear();
        }
        let open = self.open_to_family();
        let family = self.titles.half.filter(|_| open);
        let mut room = Snapshot {
            id: 0,
            settings,
            members: self
                .waiting
                .iter()
                .enumerate()
                .map(|(seat, w)| Member {
                    name: w.name.clone(),
                    team: w.team.clone(),
                    ready: w.ready,
                    owner: seat == 0,
                })
                .collect(),
            phase: if self.starting {
                Phase::Racing
            } else {
                Phase::Open
            },
            note: self.note.clone(),
            board: Default::default(),
            rematch: false,
            player_hosted: false,
            family: family.map_or_else(String::new, |half| half.play().family.to_string()),
            circuit: family.map_or_else(String::new, |_| self.titles.circuit.clone()),
            leg: 0,
            flies: common_craft(self.waiting.iter().map(|w| w.flies.as_slice())),
        };
        for (seat, waiting) in self.waiting.iter_mut().enumerate() {
            // Names on a LAN are whatever each machine says, so each is told its own seat: a
            // LAN room has no id to say there.
            room.id = u32::try_from(seat).unwrap_or(0);
            let bytes = Message::Room(room.clone()).encode();
            if bytes != waiting.told {
                waiting.link.send_reliable(bytes.clone());
                waiting.told = bytes;
            }
        }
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
                    flies,
                    chooses,
                }) if protocol == PROTOCOL => {
                    match self.title_refusal(&title, &family) {
                        Some(refusal) => refusal,
                        None => {
                            // A client with no room screen has made its pick: the hello's
                            // ship, or the host's choice where the room does not take it.
                            // One that picks in the room waits to be heard.
                            self.waiting.push(Waiting {
                                name,
                                team: String::new(),
                                livery: String::new(),
                                title,
                                family,
                                token,
                                flies,
                                ready: !chooses,
                                told: Vec::new(),
                                link,
                            });
                            if !chooses {
                                self.pick(self.waiting.len() - 1, team, livery, true);
                            }
                            continue;
                        }
                    }
                }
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
        self.hear_picks();
        self.tell();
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

    /// What the room is told when its START waits.
    pub(crate) fn note_waiting(&mut self) {
        self.note = notes::waiting_for(&self.waiting_for().join(", "));
        self.tell();
    }

    /// Tells everyone START was taken, so nobody's screen offers a change the race will not
    /// have.
    pub(crate) fn start_taken(&mut self) {
        self.starting = true;
        self.tell();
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
mod tests;
