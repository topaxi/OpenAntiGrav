//! A LAN game's room: the pick each person makes in it, the SHIP row and its Ship Select, and
//! the screen, which is the online room's (`docs/networking/README.md`, "LAN play").

use oag_gameplay::MAX_PLAYERS;
use oag_net::wire::online::{Phase, Snapshot};
use oag_ui::menu::nav::Nav;
use oag_ui_screens::join::{Join, Labels};

use super::{Lan, Step};
use crate::app::session::{Session, family};
use crate::online_screen::{Viewer, craft_label, fill_room, pick_stands, room_craft};

impl Session {
    /// Whether Ship Select is up for the room this person is in.
    pub(crate) fn lan_picking_ship(&self) -> bool {
        self.lan_picking && self.lan.is_some()
    }

    /// The craft this install can fly, the hello's list.
    pub(super) fn flyable_craft(&self) -> Vec<String> {
        self.shell.as_ref().map_or_else(Vec::new, |shell| {
            shell.held().craft_ids().map(str::to_string).collect()
        })
    }

    /// A room is about to be entered: the pick is the ship last flown, until the room says
    /// somebody in it cannot fly that.
    pub(super) fn lan_default_craft(&mut self) {
        let (team, livery) = self.room_default_craft();
        self.lan_team = team;
        self.lan_livery = livery;
        self.lan_picking = false;
        self.lan_sent = None;
    }

    /// The room this person waits in, once the host has told it.
    pub(in crate::app::session) fn lan_room(&self) -> Option<&Snapshot> {
        match &self.lan.as_ref()?.step {
            Step::Lobby { own, .. } => own.room(),
            Step::Waiting { pending, .. } => pending.room(),
            _ => None,
        }
    }

    /// START on the host's screen. The lobby refuses it, with a note, while somebody is not
    /// ready, so only a room that shows everyone ready says it is starting.
    pub(super) fn lan_start(&mut self) {
        let ready = self
            .lan_room()
            .is_none_or(|room| room.members.iter().all(|m| m.ready));
        let Some(Lan {
            step: Step::Lobby {
                hosted, started, ..
            },
        }) = &mut self.lan
        else {
            return;
        };
        if *started {
            return;
        }
        *started = ready;
        hosted.start();
        self.play_navs(Some(Nav::Accept));
    }

    /// The SHIP row: `by` steps the team, `0` opens Ship Select where the title has one and
    /// steps on where it has not.
    pub(super) fn lan_ship_row(&mut self, by: i32) {
        let starting = matches!(
            self.lan,
            Some(Lan {
                step: Step::Lobby { started: true, .. }
            })
        );
        let offered = self.lan_room().is_some_and(|room| {
            room.phase == Phase::Open && self.room_offers_ship(&room.settings.mode)
        });
        if starting || !offered {
            return;
        }
        if by == 0 {
            self.lan_picking = true;
            self.close_lan_screen();
            if self.open_ship_picker() {
                self.play_navs(Some(Nav::Accept));
                return;
            }
            self.lan_picking = false;
        }
        self.lan_step_team(by.signum().max(0) * 2 - 1);
        self.lan_show_room();
    }

    fn lan_step_team(&mut self, by: i32) {
        let Some(flies) = self.lan_room().map(|room| room.flies.clone()) else {
            return;
        };
        let Some((team, craft)) = self.next_room_team(&flies, &self.lan_team, by) else {
            return;
        };
        self.settings.race.pick_team(&team);
        self.lan_team = craft;
        self.lan_livery.clear();
        self.play_navs(Some(Nav::Accept));
    }

    /// Ship Select confirmed: the pick is the room's next.
    pub(crate) fn lan_ship_picked(&mut self) {
        let options = self.race_options.as_ref();
        self.lan_team = options
            .and_then(|options| options.team.clone())
            .unwrap_or_default();
        self.lan_livery = options
            .and_then(|options| options.livery.clone())
            .unwrap_or_default();
        log::info!("lan: flying {:?} in {:?}", self.lan_team, self.lan_livery);
        self.lan_picking = false;
        self.lan_show_room();
    }

    /// Keeps the connection read behind Ship Select, and brings the room back once BACK has
    /// left it.
    pub(super) fn sync_lan_ship_pick(&mut self) {
        if self.stack.pickers().is_none() {
            self.lan_picking = false;
        }
        self.advance_lan();
    }

    /// Takes Ship Select down when the room under it is gone or racing.
    pub(super) fn close_lan_ship_pick(&mut self) {
        if std::mem::take(&mut self.lan_picking) && self.stack.pickers().is_some() {
            self.pop_screen();
        }
    }

    /// Sends the pick the room calls for and shows the room; `false` outside a room that has
    /// told its people.
    pub(super) fn lan_show_room(&mut self) -> bool {
        let Some(room) = self.lan_room().cloned() else {
            return false;
        };
        let Some(shell) = self.shell.as_ref() else {
            return false;
        };
        let held = shell.held();
        let offered = self.room_offers_ship(&room.settings.mode);
        let picked = (self.lan_team.clone(), self.lan_livery.clone());
        let (mut team, mut livery) = room_craft(&held, &room, picked, self.stored_craft());
        // On the way in, a default somebody here cannot fly is no pick.
        if self.lan_sent.is_none() && !pick_stands(offered, &room.flies, &team) {
            self.lan_team.clear();
            self.lan_livery.clear();
            team.clear();
            livery.clear();
        }
        let lack = held.lacks(&room, &team);
        let ready =
            lack.is_none() && !self.lan_picking && !team.is_empty() && room.phase == Phase::Open;
        let wanted = (team.clone(), livery.clone(), ready);
        // A starting room takes no pick: the link is the race's by then.
        if room.phase == Phase::Open && self.lan_sent.as_ref() != Some(&wanted) {
            let pick = oag_net::wire::Pick {
                team: &team,
                livery: &livery,
                ..oag_net::wire::Pick::default()
            };
            match self.lan.as_mut().map(|lan| &mut lan.step) {
                Some(Step::Lobby { own, .. }) => own.pick(pick, ready),
                Some(Step::Waiting { pending, .. }) => pending.pick(pick, ready),
                _ => {}
            }
            self.lan_sent = Some(wanted);
        }
        if !self.lan_picking {
            self.lan_fill_room(&room, &held, &team, lack);
        }
        // A START the lobby refused: the person who pressed it may press again.
        if room.members.iter().any(|member| !member.ready)
            && let Some(Lan {
                step: Step::Lobby { started, .. },
            }) = &mut self.lan
        {
            *started = false;
        }
        true
    }

    fn lan_fill_room(
        &mut self,
        room: &Snapshot,
        held: &crate::online_screen::Held,
        team: &str,
        lacks: Option<crate::online_screen::Lack>,
    ) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let strings = &shell.strings;
        let open = !room.family.is_empty();
        let footnote = family::footnote(shell.half, open, strings);
        let by_touch = self.by_touch();
        let viewer = Viewer {
            // The host is seat 0, and the lobby tells each person their own seat.
            owner: room.id == 0,
            lacks,
            back_from_race: false,
            by_touch,
        };
        let mut shown = room.clone();
        shown.settings.track = held.own_track(
            &room.settings.title,
            (&room.family, &room.circuit),
            &room.settings.track,
        );
        let label = craft_label(team, &self.room_teams());
        let offered = self.room_offers_ship(&room.settings.mode);
        let unpicked = (offered && team.is_empty() && lacks.is_none())
            .then(|| self.lan_say("OAG_ONLINE_PICK_SHIP", "PICK A SHIP FIRST"));
        let starting = matches!(
            self.lan,
            Some(Lan {
                step: Step::Lobby { started: true, .. }
            })
        )
        .then(|| self.lan_say("OAG_LAN_STARTING", "STARTING..."));
        if self.stack.lan_screen().is_none_or(Join::is_list) {
            let screen = Join::new(Labels::read_lan_lobby(&shell.strings), MAX_PLAYERS);
            self.show_lan_screen(screen);
        }
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let Some(screen) = self.stack.lan_screen_mut() else {
            return;
        };
        fill_room(screen, &shown, viewer, &shell.strings, &|entry| {
            shell
                .tracks
                .iter()
                .find(|(track, _)| track.entry_name() == entry)
                .map(|(_, name)| name.clone())
        });
        // A LAN room's race is what the host picked before opening it.
        screen.set_owner(None);
        screen.set_settings(Vec::new());
        screen.set_notes(Vec::new(), Vec::new());
        screen.set_ship((offered && room.phase == Phase::Open).then_some(label));
        if let Some(unpicked) = unpicked {
            screen.set_hint(unpicked);
        }
        if let Some(footnote) = footnote {
            screen.extend_footnote(footnote);
        }
        if let Some(starting) = starting {
            screen.set_hint(starting);
        }
    }
}
