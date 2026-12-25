//! Hosting from the menus: the notice that comes before anything is offered, and what a host's
//! return from a race does to the race it runs.

use std::net::IpAddr;

use oag_net::online::rooms::answers_an_offer;
use oag_net::online::server::HOST_ASK_INTERVAL;
use oag_net::wire::online::{Refusal, RoomSettings};
use oag_net::wt::{OtherFamily, WtLink};
use oag_thread::Task;
use oag_ui::language::StringTable;
use oag_ui_screens::prompt;

use crate::app::overlay::{Prompt, Purpose};
use crate::net_play::NetPlay;
use crate::online::offers::{Next, Offers, ROUTER_WAIT};

use super::{Instant, Online, Session, Step};

/// How long a finished race's link is held after the menus take it, for the server to confirm
/// the finish this client predicted. **Chosen**: the lead is under a second on any link the
/// race can be flown over.
const PARTING: web_time::Duration = web_time::Duration::from_secs(3);

/// Over the lobby's 5 s between two offers: the lobby times them as they arrive, which jitter
/// can bring closer together than they were sent. **Chosen.**
const AGAIN_MARGIN: web_time::Duration = web_time::Duration::from_secs(1);

/// The address notice as the menus ask it: it opens on no, so a stray press hosts nothing.
pub(super) fn notice(labels: prompt::ConfirmLabels) -> prompt::Confirm {
    prompt::Confirm::new(labels)
}

impl Session {
    /// HOST GAME on the ONLINE page: says who learns this machine's address before anything
    /// is offered. Opens on no.
    pub(crate) fn open_online_host(&mut self) {
        if !matches!(&self.online, Some(online) if matches!(online.step, Step::Hub)) {
            return;
        }
        let confirm = notice(self.host_notice_labels());
        if let Some(stage) = self.stack.menus_mut() {
            stage.prompt = Some(Prompt::asking(Purpose::HostNotice, confirm));
        }
    }

    fn host_notice_labels(&self) -> prompt::ConfirmLabels {
        prompt::ConfirmLabels {
            title: self.online_say("OAG_ONLINE_HOST_NOTICE_TITLE", "HOST GAME"),
            message: self.online_say(
                "OAG_ONLINE_HOST_NOTICE",
                "PLAYERS CONNECT DIRECTLY TO YOU AND CAN FIND OUT YOUR IP ADDRESS.\u{2028}HOST THE GAME?",
            ),
            yes: self.online_say("OAG_ONLINE_HOST_NOTICE_YES", "HOST"),
            no: self.online_say("OAG_ONLINE_HOST_NOTICE_NO", "CANCEL"),
        }
    }

    /// Yes walks CREATE GAME's pages with this machine as the host of the room they make; no
    /// leaves the ONLINE page as it was, with nothing sent.
    pub(crate) fn host_notice_answered(&mut self, yes: bool) {
        if !yes || !matches!(&self.online, Some(online) if matches!(online.step, Step::Hub)) {
            return;
        }
        self.open_online_create();
        if let Some(online) = &mut self.online
            && matches!(online.step, Step::Settings)
        {
            online.host_wanted = true;
        }
    }
}

impl Session {
    /// The hosting port could not be opened here.
    pub(super) fn online_port_taken(&self, port: u16) -> String {
        self.online_say(
            "OAG_ONLINE_HOST_PORT_TAKEN",
            "UDP PORT %s IS IN USE ON THIS MACHINE",
        )
        .replace("%s", &port.to_string())
    }

    /// The lobby's probe of the hosting port failed.
    pub(super) fn online_port_closed(&self, port: u16) -> String {
        self.online_say(
            "OAG_ONLINE_HOST_PORT_CLOSED",
            "THE LOBBY CANNOT REACH UDP PORT %s: OPEN OR FORWARD IT",
        )
        .replace("%s", &port.to_string())
    }
}

/// The lobby's reason for a room left, in the player's language where the table has it.
fn said_reason(why: &str, strings: Option<&StringTable>) -> String {
    strings
        .and_then(|strings| crate::online_screen::notes::reason(why, strings))
        .unwrap_or_else(|| why.to_uppercase())
}

/// The offer of a hosted room on its way: what waits for the router, a refused port check
/// tried again, and what the player is told only when nothing is left
/// (`docs/networking/online-lobby.md`, parts 18 and 19). The lobby checks only the address an
/// offer came from, so the other family's try has to come from the other one.
#[derive(Default)]
pub(super) struct Families {
    other: Option<OtherFamily>,
    /// The lobby's address on the link in use.
    lobby: Option<IpAddr>,
    offers: Offers,
    step: Option<Offering>,
    /// When the last offer went: the lobby takes one every [`HOST_ASK_INTERVAL`].
    pub(super) asked: Option<Instant>,
}

enum Offering {
    /// The router has not answered yet.
    Asking(RoomSettings, Instant),
    /// Said hello on the other family's link: the offer goes with the welcome.
    Welcoming(RoomSettings),
    /// Waiting for the lobby to take a second offer on this link.
    Cooling(RoomSettings, Instant),
    Dialing(Task<anyhow::Result<WtLink>>, RoomSettings),
    /// With the lobby, which is checking the port.
    Offered(RoomSettings),
}

impl Families {
    /// Over a link to the lobby at `lobby`, which can also be reached as `other`.
    pub(super) fn of(other: Option<OtherFamily>, lobby: IpAddr) -> Self {
        Self {
            other,
            lobby: Some(lobby),
            offers: Offers::over(lobby),
            step: None,
            asked: None,
        }
    }

    /// The lobby's address, this machine's own where no link has said.
    pub(super) fn lobby_ip(&self) -> IpAddr {
        self.lobby
            .unwrap_or_else(|| std::net::Ipv4Addr::LOCALHOST.into())
    }

    /// A room is to be offered: it goes once the router has answered, or has had its time.
    pub(super) fn offer(&mut self, settings: RoomSettings) {
        self.step = Some(Offering::Asking(settings, Instant::now()));
    }

    /// Whether an offer has gone that the lobby has not answered yet.
    fn unanswered(&self) -> bool {
        !matches!(
            self.step,
            Some(
                Offering::Asking(..)
                    | Offering::Cooling(..)
                    | Offering::Welcoming(..)
                    | Offering::Dialing(..)
            )
        )
    }

    fn may_ask(&self) -> bool {
        self.asked
            .is_none_or(|at| at.elapsed() >= HOST_ASK_INTERVAL + AGAIN_MARGIN)
    }
}

impl Online {
    /// Starts another try of the offer just refused; whether there is one.
    fn offer_again(&mut self) -> bool {
        let Some(local) = self.hosting.as_ref().map(crate::online::Hosting::port) else {
            return false;
        };
        let Some(Offering::Offered(settings)) = self.families.step.take() else {
            return false;
        };
        let next = self
            .families
            .offers
            .refused(local, self.families.other.is_some());
        self.follow(next, settings)
    }

    fn follow(&mut self, next: Next, settings: RoomSettings) -> bool {
        self.families.step = match (next, self.families.other.clone()) {
            (Next::OtherFamily, Some(other)) => {
                log::info!("online: the port check failed, trying over the lobby's other address");
                Some(Offering::Dialing(
                    Task::spawn("online-other-family", move || other.dial()),
                    settings,
                ))
            }
            (Next::ThisLink(at), _) => {
                log::debug!("online: the port check failed, trying this machine's own port");
                Some(Offering::Cooling(settings, at))
            }
            _ => None,
        };
        self.families.step.is_some()
    }

    /// Sends the offer of `settings` on the lobby link; the hosting port when it cannot.
    fn send_offer(&mut self, settings: RoomSettings) -> Option<u16> {
        let hosting = self.hosting.as_ref()?;
        let local = hosting.port();
        let (Some(lobby), Some(hash), Some(key)) = (&mut self.lobby, self.lobby_hash, &self.key)
        else {
            return Some(local);
        };
        let port = self.families.offers.port(local, hosting.mapped_port());
        let last = self
            .families
            .offers
            .punch(local, self.families.other.is_some());
        if let Err(e) = hosting.offer(lobby, &hash, key, settings.clone(), port, last) {
            log::warn!("online: cannot host: {e:#}");
            return Some(local);
        }
        self.families.asked = Some(Instant::now());
        self.families.step = Some(Offering::Offered(settings));
        None
    }

    /// Moves an offer on. The hosting port, when the lobby could not be reached any way.
    pub(super) fn offer_again_step(&mut self) -> Option<u16> {
        let step = self.families.step.take()?;
        if !matches!(self.step, Step::Room) {
            return None;
        }
        let port = self.hosting.as_ref()?.port();
        match step {
            // Not while an offer backed out of is unanswered: answers name no offer.
            Offering::Asking(settings, since)
                if !self.withdrawn
                    && self.families.may_ask()
                    && (!self.hosting.as_ref()?.router_pending()
                        || since.elapsed() >= ROUTER_WAIT) =>
            {
                return self.send_offer(settings);
            }
            Offering::Cooling(settings, at) if Instant::now() >= at => {
                return self.send_offer(settings);
            }
            Offering::Welcoming(settings) if self.lobby.as_ref().is_some_and(|l| l.welcomed()) => {
                return self.send_offer(settings);
            }
            Offering::Dialing(mut task, settings) if task.is_finished() => {
                let Some(Ok(link)) = task.join().and_then(Result::ok) else {
                    let next = self.families.offers.refused(port, true);
                    return (!self.follow(next, settings)).then_some(port);
                };
                let Some(key) = self.key.clone() else {
                    return Some(port);
                };
                let lobby = link.peer().ip();
                let name = self.flow.name();
                match crate::online::join_again(link, name, &self.editions, &key) {
                    Ok((client, hash)) => {
                        self.lobby = Some(client);
                        self.lobby_hash = Some(hash);
                        self.families.offers.moved(lobby);
                        self.families.lobby = Some(lobby);
                        self.families.other =
                            self.families.other.as_ref().map(OtherFamily::reversed);
                        self.families.step = Some(Offering::Welcoming(settings));
                    }
                    Err(e) => {
                        log::warn!("online: {e:#}");
                        return Some(port);
                    }
                }
            }
            waiting => self.families.step = Some(waiting),
        }
        None
    }

    /// BACK out of the room: leaves it, or, with the lobby still checking the port, withdraws
    /// the offer. The hosting port closes either way.
    pub(super) fn leave_room(&mut self) {
        let checking =
            self.hosting.is_some() && self.lobby.as_ref().is_some_and(|l| l.room.is_none());
        if checking {
            self.withdrawn |= self.families.unanswered();
        } else if let Some(lobby) = &mut self.lobby {
            self.leaving = lobby.room.as_ref().map(|room| room.id);
            lobby.leave();
        }
        self.hosting = None;
        self.families.step = None;
    }

    /// BACK from the room or the list: the ONLINE page, with nothing left to say of the page
    /// that was left.
    pub(super) fn back_to_hub(&mut self) {
        if matches!(self.step, Step::Room) {
            self.leave_room();
        }
        self.step = Step::Hub;
        self.notice = None;
    }

    /// Why the lobby link is gone, the first time it is: the dead lobby is dropped, so it is
    /// never said twice.
    pub(super) fn take_loss(&mut self) -> Option<String> {
        let why = self.lobby.as_mut()?.poll().err()?;
        self.lobby = None;
        Some(why)
    }

    /// The lobby's refusal to say, with the port this machine was offering to host on. One
    /// that answers a withdrawn offer is not said where it is the port check failing or the
    /// room joined since, or where another offer waits behind it. A refusal no offer gets
    /// leaves the withdrawn one waited for, and is not said to the offer made after it.
    pub(super) fn take_refusal(&mut self) -> Option<(Refusal, String, Option<u16>)> {
        let lobby = self.lobby.as_mut()?;
        let (code, text) = lobby.refused.take()?;
        let roomless = lobby.room.is_none();
        if !answers_an_offer(code, &text) {
            // The join, pick or start it answers was backed out of.
            if roomless && matches!(self.step, Step::Hub) {
                log::debug!("online: not said after backing out: {text}");
                return None;
            }
            if self.withdrawn && self.hosting.is_some() && roomless {
                log::debug!("online: not said to the game being hosted: {text}");
                return None;
            }
        } else if std::mem::take(&mut self.withdrawn)
            && (matches!(code, Refusal::Unreachable | Refusal::InRoom) || self.hosting.is_some())
        {
            log::debug!("online: the offer backed out of was refused: {text}");
            return None;
        }
        if code == Refusal::Unreachable && self.offer_again() {
            log::debug!("online: the lobby said {text}");
            return None;
        }
        let port = self.hosting.as_ref().map(crate::online::Hosting::port);
        Some((code, text, port))
    }

    /// Where a welcomed player lands after a refusal: a refused offer to host closes the
    /// hosting port and goes back to the ONLINE page, a refused join to the room list.
    pub(super) fn settle_refusal(&mut self) {
        let roomless = self.lobby.as_ref().is_some_and(|l| l.room.is_none());
        if matches!(self.step, Step::Room) && roomless {
            self.step = if self.hosting.take().is_some() {
                Step::Hub
            } else {
                Step::List
            };
        }
    }

    /// The lobby sent this person out of the room they were in: its reason on the ONLINE page,
    /// or `no_route` on the room list when the room's host is out of reach from here, which the
    /// lobby also says as a refusal, before or after.
    pub(super) fn sent_out(&mut self, no_route: &str, strings: Option<&StringTable>) {
        let Some(lobby) = &mut self.lobby else {
            return;
        };
        if !matches!(self.step, Step::Room) || lobby.room.is_some() {
            return;
        }
        let Some(reason) = lobby.left.take() else {
            return;
        };
        let (said, step) = if reason == oag_net::online::rooms::NO_PATH {
            (no_route.to_string(), Step::List)
        } else {
            (said_reason(&reason, strings), Step::Hub)
        };
        self.notice = Some((said, Instant::now()));
        self.step = step;
        // A host sent out has no room to hold the port for.
        self.hosting = None;
        self.families.step = None;
    }

    /// The race could not be dialled: what the player reads of it on the ONLINE page, the raw
    /// error (which may name an address) in the log.
    pub(super) fn race_dial_failed(
        &mut self,
        error: &anyhow::Error,
        punched: bool,
        strings: Option<&StringTable>,
        say: impl Fn(&str, &str) -> String,
    ) {
        log::warn!("online: cannot reach the race: {error:#}");
        let said = if punched || error.downcast_ref::<oag_net::wt::NoRoute>().is_some() {
            say(
                "OAG_ONLINE_HOST_NO_ROUTE",
                "CAN'T CONNECT TO THIS HOST: TRY ANOTHER ROOM",
            )
        } else {
            let (id, english) = crate::lan_list::NO_ANSWER;
            say(id, english)
        };
        self.race_unjoined(&said, strings);
    }

    /// The race was not joined for `error`, said as a player reads it: a link that closed
    /// names a player host that left, or a race server that does not answer.
    pub(super) fn race_refused(
        &mut self,
        error: &anyhow::Error,
        strings: Option<&StringTable>,
        say: impl Fn(&str, &str) -> String,
    ) {
        log::warn!("online: the race was not joined: {error:#}");
        let text = format!("{error:#}");
        let said = if oag_net::ended::host_gone(&text) {
            let (id, english) = if self.player_hosted_race {
                crate::lan_list::HOST_LEFT
            } else {
                crate::lan_list::NO_ANSWER
            };
            say(id, english)
        } else {
            strings.map_or(text, |strings| {
                crate::lan_list::failure_line(error, strings)
            })
        };
        self.race_unjoined(&said, strings);
    }

    /// The race could not be joined: `said` on the ONLINE page, or why the lobby closed the
    /// room under it, out of the room, which the lobby would otherwise hold this person in and
    /// refuse them another.
    pub(super) fn race_unjoined(&mut self, said: &str, strings: Option<&StringTable>) {
        let closed = self.lobby.as_mut().and_then(|lobby| lobby.left.take());
        let said = closed.map_or_else(|| said.to_uppercase(), |why| said_reason(&why, strings));
        self.notice = Some((said, Instant::now()));
        if self.lobby.as_ref().is_some_and(|l| l.room.is_some()) {
            self.leave_room();
        }
        self.hosting = None;
        self.step = Step::Hub;
    }

    /// Leaves a hosted room this machine owns and no longer hosts: the one a withdrawn offer
    /// made after all, even with a new offer waiting behind it.
    pub(super) fn leave_orphaned_room(&mut self) {
        if self.hosting.is_some() && !self.withdrawn {
            return;
        }
        let Some(lobby) = &mut self.lobby else {
            return;
        };
        let orphaned = lobby.room.as_ref().is_some_and(|room| {
            self.leaving != Some(room.id)
                && room.player_hosted
                && room
                    .members
                    .first()
                    .is_some_and(|m| m.owner && Some(&m.name) == lobby.name.as_ref())
        });
        if orphaned {
            self.leaving = lobby.room.as_ref().map(|room| room.id);
            lobby.leave();
            lobby.room = None;
            self.withdrawn = false;
        }
    }
    /// The menus are back from a race that was joined or hosted. A race this client had not
    /// finished was left: a host's race ends with it (ADR-0092 decision 5). One it had
    /// finished runs on to the server's `End`, and the link is held so the finish counts.
    pub(super) fn return_from_race(&mut self, left: Option<Box<NetPlay>>) {
        self.back_from_race = true;
        match left {
            Some(net) if net.awaiting_end() => self.parted = Some((net, Instant::now())),
            _ => {
                if let Some(hosting) = &self.hosting {
                    hosting.end_race();
                }
            }
        }
    }

    /// Lets go of a finished race's link once its time is up.
    pub(super) fn drop_parted(&mut self) {
        if self
            .parted
            .as_ref()
            .is_some_and(|(_, at)| at.elapsed() > PARTING)
        {
            self.parted = None;
        }
    }
}
