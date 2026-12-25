//! The per-tick half: the lobby's messages, the hand-off to a race and the way back.

use oag_net::wire::online::{Phase, Refusal};

use super::flow::{Failure, Flow};
use crate::app::overlay::Prompt;
use crate::online_screen::Viewer;

use super::*;

impl Session {
    /// Every tick, in every stage: reads the lobby, advances the connection and hand-off, and
    /// refreshes the screen.
    pub(crate) fn poll_online(&mut self) {
        let Some(mut online) = self.online.take() else {
            return;
        };
        online.drop_parted();
        let mut refused = None;
        // The transport's own words go to the log, not onto the screen.
        let lost = online.take_loss().map(|why| {
            warn!("online: the lobby link is lost: {why}");
            self.online_say("OAG_ONLINE_LOST", "LOBBY CONNECTION LOST")
        });
        if let Some(lobby) = &mut online.lobby {
            if lobby.through().is_none()
                && let Some(way) = &online.lobby_way
            {
                lobby.set_through(way.clone());
            }
            if let Some(hosting) = &mut online.hosting {
                let _ = hosting.pump(lobby);
            }
            // The room closed under a race that is being flown (its host left, or was banned):
            // the race ends with the lobby's reason, and the menus show it when they reopen.
            // A case against the race's host goes to the lobby, which judges it.
            if let (Some(net), Some(room)) = (&self.net, lobby.room.as_ref().map(|room| room.id))
                && let Some(proof) = net.take_report()
            {
                lobby.queue_report(room, &proof.encode());
            }
            if let (Some(net), Some(reason)) = (&self.net, &lobby.left)
                && matches!(online.step, Step::Waiting(_) | Step::Dialing(..))
            {
                net.lobby_closed(reason);
            }
            // Told each tick: a room that went back to waiting ends a race left with no server.
            if let (Some(net), Some(room)) = (&self.net, &lobby.room)
                && matches!(online.step, Step::Waiting(_))
            {
                net.hear_lobby_room(room.phase == Phase::Racing);
            }
            let strings = self.shell.as_ref().map(|shell| &shell.strings);
            let mods = (lobby.room_mods.take().zip(strings))
                .map(|(said, strings)| crate::lan_list::server_mods_line(&said, strings));
            if let Some((code, text, port)) = online.take_refusal() {
                warn!("online: the lobby refused: {text}");
                let said = match port {
                    Some(port) if code == Refusal::Unreachable => self.online_port_closed(port),
                    _ => crate::lan_list::refusal_line(code, text, mods, strings),
                };
                if matches!(online.step, Step::Hello) {
                    refused = Some(match code {
                        Refusal::Version => Failure::Versions,
                        Refusal::BadName => Failure::Name(said),
                        _ => Failure::Said(said),
                    });
                } else {
                    online.notice = Some((said.to_uppercase(), Instant::now()));
                    online.settle_refusal();
                }
            } else if let Some(mods) = mods {
                online.notice = Some((mods.to_uppercase(), Instant::now()));
            }
        }
        // A question or a screen of rows stands where the welcome would have led, or over a
        // lobby being left: either way the loss takes its place.
        let before_welcome = matches!(
            online.step,
            Step::Typing | Step::Choosing(_) | Step::Connecting(_) | Step::Hello
        );
        if let Some(why) =
            refused.or_else(|| lost.clone().filter(|_| before_welcome).map(Failure::Said))
        {
            online.lobby = None;
            self.online = Some(online);
            if let Some(stage) = self.stack.menus_mut() {
                stage.prompt = None;
            }
            self.online_flow(|flow| flow.failed(why));
            return;
        }
        if let Some(why) = lost {
            self.online = Some(online);
            self.online_notice(why);
            return;
        }
        let step = std::mem::replace(&mut online.step, Step::Hub);
        let mut probed = None;
        let mut gone = false;
        online.step = match step {
            Step::Probing(mut task) if task.is_finished() => {
                probed = Some(matches!(task.join(), Some(Ok(Ok(_)))));
                Step::Offered
            }
            Step::Connecting(mut task) if task.is_finished() => match task.join() {
                Some(Ok((Ok((link, other)), edition))) => {
                    online.editions = vec![edition];
                    online.families = host::Families::of(other, link.peer().ip());
                    online.lobby_hash = link.peer_cert_hash();
                    online.key = match crate::identity::load_or_create() {
                        Ok(key) => Some(std::sync::Arc::new(key)),
                        Err(e) => {
                            warn!(
                                "online: no player key, a player-hosted race will refuse this seat's inputs: {e:#}"
                            );
                            None
                        }
                    };
                    let (link, name) = (Box::new(link), online.flow.name());
                    online.lobby = Some(match &online.key {
                        Some(key) => {
                            LobbyClient::connect_signed(link, name, &online.editions, "", key)
                        }
                        None => LobbyClient::connect(link, name, &online.editions, ""),
                    });
                    Step::Hello
                }
                other => {
                    self.online = Some(online);
                    self.online_connect_failed(match other {
                        Some(Ok((Err(e), _))) => Some(e),
                        _ => None,
                    });
                    return;
                }
            },
            Step::Dialing(mut task, handoff) if task.is_finished() => match task.join() {
                Some(Ok(Ok(link))) => {
                    let rejoin = crate::net_play::rejoin::Rejoin {
                        addr: crate::online::race_addr(
                            &with_port(&online.address),
                            &handoff,
                            online.hosting.as_ref(),
                        ),
                        cert_hash: handoff.cert_hash,
                        room: online
                            .lobby
                            .as_ref()
                            .and_then(|lobby| lobby.room.as_ref())
                            .map_or(0, |room| room.id),
                        team: online.team.clone(),
                        livery: online.livery.clone(),
                        name: handoff.name.clone(),
                        token: handoff.token.clone(),
                        through: online.through.clone(),
                    };
                    let mut pending = Pending::new(
                        Box::new(link),
                        &handoff.name,
                        oag_net::wire::Pick {
                            flies: &[],
                            family: "",
                            title: "",
                            team: &online.team,
                            livery: &online.livery,
                            chooses: false,
                        },
                        &handoff.token,
                        self.net_bot,
                        "the online race",
                        Some((rejoin, None)),
                    );
                    pending.guard(handoff.params, handoff.host_key, online.key.clone());
                    Step::Waiting(Box::new(pending))
                }
                other => {
                    let error = match other {
                        Some(Ok(Err(e))) => e,
                        _ => anyhow::anyhow!("the connection thread stopped"),
                    };
                    if online.rejoining() {
                        warn!("online: the race to rejoin did not answer: {error:#}");
                        gone = true;
                        Step::Typing
                    } else {
                        let strings = self.shell.as_ref().map(|shell| &shell.strings);
                        online.race_dial_failed(&error, handoff.punched, strings, |id, english| {
                            self.online_say(id, english)
                        });
                        Step::Hub
                    }
                }
            },
            other => other,
        };
        self.online = Some(online);
        if let Some(answered) = probed {
            self.rejoin_probed(answered);
        }
        if gone {
            self.rejoin_gone();
        }
        self.advance_online();
    }

    /// A message on a screen of its own with only BACK; the connection is dropped when it is
    /// the lobby that is gone (BACK then ends online play).
    pub(super) fn online_notice(&mut self, text: String) {
        warn!("online: {text}");
        let Some(online) = &mut self.online else {
            return;
        };
        online.step = Step::Notice(text.clone());
        // A question standing over the menus is moot once the lobby is gone.
        if let Some(stage) = self.stack.menus_mut()
            && stage.prompt.as_ref().is_some_and(Prompt::is_online)
        {
            stage.prompt = None;
        }
        self.show_online_notice();
    }

    /// The notice of [`Step::Notice`], where the menus are up to hold it.
    fn show_online_notice(&mut self) {
        let Some(Online {
            step: Step::Notice(text),
            ..
        }) = &self.online
        else {
            return;
        };
        let text = text.to_uppercase();
        if self.stack.menus().is_some() {
            let screen = self.online_waiting_screen(String::new()).with_message(text);
            self.show_online_screen(screen);
        }
    }

    /// Moves the steps that wait on something on, and refreshes what the screen says.
    pub(super) fn advance_online(&mut self) {
        self.leave_room_settings_for_the_race();
        let Some(mut online) = self.online.take() else {
            return;
        };
        let mut hub = false;
        let mut launch = None;
        // The welcome opens the ONLINE page.
        if matches!(online.step, Step::Hello)
            && let Some(lobby) = &online.lobby
            && lobby.welcomed()
        {
            info!(
                "online: welcomed as {:?}, the server races {:?}",
                lobby.name, lobby.served
            );
            hub = true;
        }
        if let Some(port) = online.offer_again_step() {
            let said = self.online_port_closed(port);
            online.notice = Some((said.to_uppercase(), Instant::now()));
            online.settle_refusal();
        }
        // The hand-off dials the race.
        let mut dial = None;
        if let Some(lobby) = &mut online.lobby
            && lobby.has_handoff()
            && matches!(online.step, Step::Room)
            && let Some(handoff) = lobby.take_handoff()
        {
            dial = Some(handoff);
        }
        if let Some(handoff) = dial {
            online.player_hosted_race = online
                .lobby
                .as_ref()
                .and_then(|lobby| lobby.room.as_ref())
                .is_some_and(|room| room.player_hosted);
            online.seat_names = online
                .lobby
                .as_ref()
                .and_then(|lobby| lobby.room.as_ref())
                .map(|room| room.members.iter().map(|m| m.name.clone()).collect())
                .unwrap_or_default();
            let addr = crate::online::race_addr(
                &with_port(&online.address),
                &handoff,
                online.hosting.as_ref(),
            );
            let hash = handoff.cert_hash;
            online.through = online
                .lobby
                .as_ref()
                .and_then(|lobby| lobby.way_to(&handoff));
            let (through, token) = (online.through.clone(), handoff.token.clone());
            // A player host's address is not written where every guest keeps a log of it.
            info!("online: the race is on");
            log::debug!("online: the race is on {addr}");
            online.step = Step::Dialing(
                Task::spawn("online-race-connect", move || {
                    crate::net_play::rejoin::dial(&addr, hash, through.as_ref(), &token)
                }),
                handoff,
            );
        }
        if let Step::Waiting(pending) = &mut online.step {
            match pending.poll() {
                Ok(Some(net)) => {
                    net.set_names(online.seat_names.clone());
                    let mine = self.shell.as_ref().map_or("", |shell| shell.title.name);
                    match oag_net::race::check_title(net.params(), mine) {
                        Ok(()) => launch = Some(net),
                        Err(e) => {
                            let strings = self.shell.as_ref().map(|shell| &shell.strings);
                            online.race_refused(&e, strings, |id, english| {
                                self.online_say(id, english)
                            });
                        }
                    }
                }
                Ok(None) => {}
                Err(e) if online.rejoining() => {
                    warn!("online: the seat could not be taken back: {e:#}");
                    self.online = Some(online);
                    self.rejoin_gone();
                    return;
                }
                Err(e) => {
                    let strings = self.shell.as_ref().map(|shell| &shell.strings);
                    online.race_refused(&e, strings, |id, english| self.online_say(id, english));
                }
            }
        }
        // The pick is the ready, once in the room; an edit clears it and it goes again. It
        // carries the Pilot Assist level this person flies with if the room allows it.
        let held = self.online_held();
        let stored = self.stored_craft();
        if let Some(mode) = online.unshown_room().map(|room| room.settings.mode.clone()) {
            let offered = self.room_offers_ship(&mode);
            online.settle_default(&held, &stored, offered);
        }
        online.send_pick(&held, &stored, self.settings.controls.pilot_assist);
        // The list is asked for again now and then.
        if matches!(online.step, Step::List)
            && let Some(lobby) = &mut online.lobby
            && online.asked_list.is_none_or(|at| at.elapsed() > REFRESH)
        {
            lobby.list();
            online.asked_list = Some(Instant::now());
        }
        online.leave_orphaned_room();
        // The lobby sent this person out of the room.
        let no_route = self.online_say(
            "OAG_ONLINE_HOST_NO_ROUTE",
            "CAN'T CONNECT TO THIS HOST: TRY ANOTHER ROOM",
        );
        let strings = self.shell.as_ref().map(|shell| &shell.strings);
        online.sent_out(&no_route, strings);
        // What the screen shows.
        if online
            .notice
            .as_ref()
            .is_some_and(|(_, at)| at.elapsed() > NOTICE_FOR)
        {
            online.notice = None;
        }
        let mut notice = online.notice.as_ref().map(|(text, _)| text.clone());
        // An offer to host waits on the lobby's check of this machine's port.
        if notice.is_none()
            && matches!(online.step, Step::Room)
            && online.hosting.is_some()
            && online
                .lobby
                .as_ref()
                .is_some_and(|lobby| lobby.room.is_none())
        {
            notice = Some(self.online_say(
                "OAG_ONLINE_HOST_CHECKING",
                "CHECKING THAT THE LOBBY CAN REACH THIS MACHINE...",
            ));
        }
        let hub_notice = matches!(online.step, Step::Hub)
            .then(|| online.notice.take().map(|(text, _)| text))
            .flatten();
        let screen_rows = match &online.step {
            Step::List => online
                .lobby
                .as_ref()
                .map(|lobby| Rows::Rooms(lobby.rooms.clone())),
            Step::Room => online
                .room_view(&held, &stored)
                .map(|(room, viewer)| Rows::Room(Box::new(room), viewer)),
            _ => None,
        };
        let by_touch = self.by_touch();
        let to_hub = matches!(online.step, Step::Hub) && online.lobby.is_some();
        let own_team = online.craft(&held, &stored).0;
        let offered = match &screen_rows {
            Some(Rows::Room(room, _)) => self.room_offers_ship(&room.settings.mode),
            _ => false,
        };
        let unlacked =
            matches!(&screen_rows, Some(Rows::Room(_, viewer)) if viewer.lacks.is_none());
        let unpicked = self.online_say("OAG_ONLINE_PICK_SHIP", "PICK A SHIP FIRST");
        self.online = Some(online);
        let room_teams = self.room_teams();
        if hub {
            self.online_flow(Flow::welcomed);
        } else if let Some(text) = hub_notice {
            self.online_notice(text);
        } else if to_hub {
            self.online_leave_screens_for_hub();
        }
        if let Some(net) = launch {
            self.net = Some(Box::new(net));
            self.close_lan_screen();
            if let Err(e) = self.launch_race() {
                error!("cannot start the online race: {e:#}");
                // Its seat goes with it: kept, the menus would be a network race's.
                self.net = None;
                self.online_back_to_room();
            }
            return;
        }
        let track_labels: Vec<(String, String)> =
            self.shell.as_ref().map_or_else(Vec::new, |shell| {
                shell
                    .tracks
                    .iter()
                    .map(|(track, name)| (track.entry_name().to_string(), name.clone()))
                    .collect()
            });
        let (Some(shell), Some(StackScreen::Lan(screen))) =
            (self.shell.as_ref(), self.stack.screen_mut())
        else {
            return;
        };
        // A refused join leaves the room form on screen over the list: the form follows the step.
        let wrong_form = match &screen_rows {
            Some(Rows::Rooms(_)) => !screen.is_list(),
            Some(Rows::Room(..)) => screen.is_list(),
            None => false,
        };
        if wrong_form {
            *screen = match &screen_rows {
                Some(Rows::Rooms(_)) => {
                    Join::new(Labels::read_online_list(&shell.strings), 16).as_list()
                }
                _ => crate::online_screen::room_form(&shell.strings),
            };
        }
        {
            match screen_rows {
                Some(Rows::Rooms(mut rooms)) => {
                    for room in &mut rooms {
                        room.settings.track = held.own_track(
                            &room.settings.title,
                            (&room.family, &room.circuit),
                            &room.settings.track,
                        );
                    }
                    crate::online_screen::fill_list(
                        screen,
                        &rooms,
                        &shell.strings,
                        &|entry| {
                            track_labels
                                .iter()
                                .find(|(known, _)| known == entry)
                                .map(|(_, name)| name.clone())
                        },
                        Some(&held),
                    );
                    if let Some(notice) = notice {
                        screen.set_hint(notice);
                    }
                }
                Some(Rows::Room(mut room, viewer)) => {
                    // Between a mixed Tournament's races another title's room names the next
                    // circuit as this install does, which `circuit` already is.
                    if room.leg > 0 && held.is_foreign(&room.settings.title) {
                        room.settings.legs.clear();
                    }
                    room.settings.track = held.own_track(
                        &room.settings.title,
                        (&room.family, &room.circuit),
                        &room.settings.track,
                    );
                    let label = crate::online_screen::craft_label(&own_team, &room_teams);
                    crate::online_screen::fill_room(
                        screen,
                        &room,
                        Viewer { by_touch, ..viewer },
                        &shell.strings,
                        &|entry| {
                            track_labels
                                .iter()
                                .find(|(known, _)| known == entry)
                                .map(|(_, name)| name.clone())
                        },
                    );
                    // A Tournament under way keeps the first race's teams.
                    screen.set_ship((offered && room.leg == 0).then_some(label));
                    if offered && own_team.is_empty() && unlacked {
                        screen.set_hint(unpicked);
                    }
                    if let Some(only) = crate::app::session::family::footnote(
                        held.half(),
                        !room.family.is_empty(),
                        &shell.strings,
                    ) {
                        screen.extend_footnote(only);
                    }
                    // A title with Ship Select showed the ship when it was picked.
                    if shell.ship_select.is_none()
                        && let Some(ship) = crate::online_screen::own_ship_line(
                            &shell.teams,
                            &own_team,
                            &shell.strings,
                        )
                    {
                        screen.extend_footnote(ship);
                    }
                    if let Some(notice) = notice {
                        screen.set_hint(notice);
                    }
                }
                None => {
                    if let Some(notice) = notice {
                        screen.set_hint(notice);
                    }
                }
            }
        }
    }

    /// Out of a room or list back to the ONLINE page, with the notice on its subtitle line.
    pub(super) fn online_leave_screens_for_hub(&mut self) {
        self.close_lan_screen();
    }

    /// Called as the menus reopen: a race that ended (or was left) lands back in the room.
    /// `left` is the race link the menus took over.
    pub(crate) fn online_menus_opened(&mut self, left: Option<Box<crate::net_play::NetPlay>>) {
        let Some(online) = &mut self.online else {
            return;
        };
        if !matches!(
            online.step,
            Step::Waiting(_) | Step::Dialing(..) | Step::Room
        ) {
            // The lobby was lost while the race ran: say so now there is a screen for it.
            if matches!(online.step, Step::Notice(_)) {
                if let Some(stage) = self.stack.menus_mut() {
                    stage.menu.push("multiplayer");
                }
                self.show_online_notice();
            }
            return;
        }
        if online.rejoining() {
            // Nothing to be back in: the lobby was never dialled.
            self.end_online();
            return;
        }
        online.return_from_race(left);
        online.step = Step::Room;
        online.pick_sent = None;
        if let Some(stage) = self.stack.menus_mut() {
            stage.menu.push("multiplayer");
            stage.menu.push("online");
        }
        self.show_room_screen();
    }

    /// Says in the room why its race ended early; whether online play had a place for it. A
    /// lobby that is gone, or a room that closed, says its own reason.
    pub(crate) fn online_race_ended(&mut self, said: &str) -> bool {
        let Some(online) = &mut self.online else {
            return false;
        };
        if matches!(online.step, Step::Room) && online.notice.is_none() {
            online.notice = Some((said.to_string(), Instant::now()));
        }
        true
    }

    /// ROOM SETTINGS does not outlast what it edits: a rematch can start, or the room can close,
    /// while its owner is on those pages. Without this the others wait for the owner's craft.
    fn leave_room_settings_for_the_race(&mut self) {
        let over = self.online.as_ref().is_some_and(|online| {
            matches!(online.step, Step::Editing)
                && online
                    .lobby
                    .as_ref()
                    .is_some_and(|lobby| lobby.has_handoff() || lobby.room.is_none())
        });
        if over && self.online_unwind_to_page() {
            self.online_back_to_room();
        }
    }

    pub(super) fn online_back_to_room(&mut self) {
        if let Some(online) = &mut self.online {
            online.step = Step::Room;
        }
        self.show_room_screen();
    }
}

enum Rows {
    Rooms(Vec<oag_net::wire::online::RoomInfo>),
    Room(Box<oag_net::wire::online::Snapshot>, Viewer),
}
