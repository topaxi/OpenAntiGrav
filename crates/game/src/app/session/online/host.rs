//! Hosting from the menus: the notice that comes before anything is offered, and what a host's
//! return from a race does to the race it runs.

use oag_net::wire::online::Refusal;
use oag_ui_screens::prompt;

use crate::app::overlay::{Prompt, Purpose};
use crate::net_play::NetPlay;

use super::{Instant, Online, Session, Step};

/// How long a finished race's link is held after the menus take it, for the server to confirm
/// the finish this client predicted. **Chosen**: the lead is under a second on any link the
/// race can be flown over.
const PARTING: web_time::Duration = web_time::Duration::from_secs(3);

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

impl Online {
    /// BACK out of the room: leaves it, or, with the lobby still checking the port, withdraws
    /// the offer. The hosting port closes either way.
    pub(super) fn leave_room(&mut self) {
        let checking =
            self.hosting.is_some() && self.lobby.as_ref().is_some_and(|l| l.room.is_none());
        if checking {
            self.withdrawn = true;
        } else if let Some(lobby) = &mut self.lobby {
            lobby.leave();
        }
        self.hosting = None;
    }

    /// Why the lobby link is gone, the first time it is: the dead lobby is dropped, so it is
    /// never said twice.
    pub(super) fn take_loss(&mut self) -> Option<String> {
        let why = self.lobby.as_mut()?.poll().err()?;
        self.lobby = None;
        Some(why)
    }

    /// The lobby's refusal to say, with the port this machine was offering to host on. The one
    /// a withdrawn offer was still waiting for, its port check failing, is not said.
    pub(super) fn take_refusal(&mut self) -> Option<(Refusal, String, Option<u16>)> {
        let (code, text) = self.lobby.as_mut()?.refused.take()?;
        if code == Refusal::Unreachable && std::mem::take(&mut self.withdrawn) {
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

    /// Leaves a hosted room this machine owns and no longer hosts: the one a withdrawn offer
    /// made after all.
    pub(super) fn leave_orphaned_room(&mut self) {
        if self.hosting.is_some() {
            return;
        }
        let Some(lobby) = &mut self.lobby else {
            return;
        };
        let orphaned = lobby.room.as_ref().is_some_and(|room| {
            room.player_hosted
                && room
                    .members
                    .first()
                    .is_some_and(|m| m.owner && Some(&m.name) == lobby.name.as_ref())
        });
        if orphaned {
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
