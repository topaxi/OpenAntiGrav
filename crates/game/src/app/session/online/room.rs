//! The room: making one, editing it, its rows, and joining another's.

use super::*;
use crate::online_screen::{Held, Viewer};
use oag_net::wire::online::{Phase, Snapshot};

impl Session {
    /// Opens the hosting port and offers it to the lobby as the host of a room with `settings`,
    /// signed with this profile's key. The lobby answers with the room, or a refusal that says
    /// why (the port is closed, a ban).
    pub(super) fn online_offer_host(
        online: &mut Online,
        settings: RoomSettings,
        source: &str,
        port: u16,
        mods: crate::settings::Mods,
    ) -> Result<()> {
        if online.lobby_hash.is_none() {
            anyhow::bail!("the lobby's certificate is not known");
        }
        if online.lobby.is_none() {
            anyhow::bail!("not connected to a lobby");
        }
        let key = match &online.key {
            Some(key) => key.clone(),
            None => std::sync::Arc::new(crate::identity::load_or_create()?),
        };
        let mut hosting = crate::online::Hosting::open(source, port, mods)?;
        hosting.sign_with(key.clone());
        info!("online: hosting on UDP port {}", hosting.port());
        hosting.ask_router(online.families.lobby_ip());
        online.hosting = Some(hosting);
        online.key = Some(key);
        online.families.offer(settings);
        Ok(())
    }

    /// The team a person goes into a room with: the settings' own, or - when a title with no
    /// Ship Select does not offer the stored one (2048 has no `Assegai`) - the title's own
    /// default, so a joiner who never saw a picker still has a pick to send as the ready.
    pub(super) fn online_team(&self, options: &oag_raceplay::Options) -> String {
        let Some(shell) = self.shell.as_ref() else {
            return options.team.clone().unwrap_or_default();
        };
        crate::online_screen::room_team(
            options.team.as_deref(),
            shell.title.race.team,
            &self.native_teams(),
        )
    }

    /// The RACE page's choices as a room's settings, `max_players` seats.
    pub(super) fn room_settings_from(
        &self,
        options: &oag_raceplay::Options,
        max_players: u8,
    ) -> Option<RoomSettings> {
        let shell = self.shell.as_ref()?;
        // The RACE page's RULES, TARGET and KILLS picks, which the launch path put on `options`.
        let picks = oag_net::race::eliminator_picks(options);
        let mode = if shell.network_modes_withheld.contains(&options.mode) {
            oag_race::Mode::SingleRace
        } else {
            oag_net::race::network_mode(options.mode)
        };
        let track = options.track.clone().unwrap_or_default();
        let legs = self.tournament_legs(mode == oag_race::Mode::SingleRace, &track);
        let mode = if legs.is_empty() {
            mode
        } else {
            oag_race::Mode::Tournament
        };
        Some(RoomSettings {
            legs,
            title: shell.title.name.to_string(),
            track,
            class: options.class.clone(),
            // A stored Head to Head or Detonator, or a mode whose package is not mounted,
            // is a Single Race here.
            mode: mode.name().to_string(),
            max_players,
            opponents: options.opponents,
            laps: options
                .laps_override
                .map_or(0, |laps| u8::try_from(laps).unwrap_or(u8::MAX)),
            // The room-only rows (`crate::online_screen::setting_rows`): a new room has
            // rolls on, the assist allowed (chosen: Omega's list names On first) and Omega's
            // own default zone target in Zone.
            no_barrel_rolls: false,
            pilot_assist: true,
            weapons: oag_net::race::network_weapons(options),
            zone_target: match options.mode {
                oag_race::Mode::Zone => crate::online_screen::DEFAULT_ZONE_TARGET,
                // The RACE page's ZONE TARGET pick, `0` for the title's default.
                oag_race::Mode::ZoneBattle => options
                    .zone_battle_target
                    .map_or(0, |target| u8::try_from(target).unwrap_or(u8::MAX)),
                _ => 0,
            },
            eliminator_rules: picks.rules,
            eliminator_score_target: picks.score_target,
            eliminator_kill_target: picks.kill_target,
        })
    }

    /// The RACE page's launch while online: CREATE GAME's choices become a room, or the owner's
    /// ROOM SETTINGS become an edit of the room they are in.
    pub(crate) fn open_online_room_from_settings(&mut self) {
        let Some(options) = self.race_options.clone() else {
            return;
        };
        let editing = matches!(
            &self.online,
            Some(Online {
                step: Step::Editing,
                ..
            })
        );
        let max_players = self
            .online
            .as_ref()
            .and_then(|online| online.lobby.as_ref())
            .and_then(|lobby| lobby.room.as_ref())
            .filter(|_| editing)
            .map_or(oag_net::wire::online::MAX_PLAYERS, |room| {
                room.settings.max_players
            });
        let Some(mut settings) = self.room_settings_from(&options, max_players) else {
            return;
        };
        // The RACE page has none of the room-only rows (laps, barrel rolls, Pilot Assist, the
        // zone target): an edit keeps the room's own, which the room screen's rows set. WEAPONS
        // is on both where the page has the row, seeded with the room's (`open_online_edit`).
        if editing
            && let Some(room) = self
                .online
                .as_ref()
                .and_then(|online| online.lobby.as_ref())
                .and_then(|lobby| lobby.room.as_ref())
        {
            settings.laps = room.settings.laps;
            settings.no_barrel_rolls = room.settings.no_barrel_rolls;
            settings.pilot_assist = room.settings.pilot_assist;
            if let Some(shell) = &self.shell {
                settings.weapons = crate::rules_row::edited_weapons(
                    &shell.weapons,
                    room.settings.mode == settings.mode,
                    room.settings.weapons,
                    settings.weapons,
                );
            }
            // Changing the mode to Zone starts from Omega's default; Zone to Zone keeps the
            // room's choice, including none.
            if room.settings.mode == settings.mode && options.mode == oag_race::Mode::Zone {
                settings.zone_target = room.settings.zone_target;
            }
        }
        let team = self.online_team(&options);
        let livery = options.livery.clone().unwrap_or_default();
        let host_port = crate::online::hosting_port(self.settings.online.host_port);
        let mods = self.settings.mods.clone();
        if !editing && self.server_room_unstartable(&team) {
            let strings = self.shell.as_ref().map(|shell| &shell.strings);
            let why = crate::lan_list::refusal_line(
                oag_net::wire::online::Refusal::FamilyOnly,
                String::new(),
                None,
                strings,
            );
            self.online_notice(why);
            return;
        }
        let Some(online) = &mut self.online else {
            return;
        };
        if online.lobby.is_none() {
            return;
        }
        // An edit keeps the pick the owner made in the room.
        if !editing {
            online.team = team;
            online.livery = livery;
            online.unshown = true;
        }
        online.pick_sent = None;
        let mut failed = false;
        if !editing && online.host_wanted {
            if let Err(e) =
                Self::online_offer_host(online, settings, &options.source, host_port, mods)
            {
                warn!("online: cannot host: {e:#}");
                failed = true;
            }
        } else if let Some(lobby) = &mut online.lobby {
            if editing {
                lobby.edit(settings);
            } else {
                lobby.create(settings);
            }
        }
        online.step = Step::Room;
        // The room stands over the ONLINE page, not over the RACE page it was made on, so
        // BACK from the room lands on the page the player chose CREATE GAME from.
        if let Some(stage) = self.stack.menus_mut() {
            for _ in 0..4 {
                if stage.menu.page().id == "online" {
                    break;
                }
                stage.menu.back();
            }
            let _ = stage.menu.take_nav();
        }
        if failed {
            let why = self.online_port_taken(host_port);
            self.online_notice(why);
        } else {
            self.show_room_screen();
        }
    }

    /// Whether a room made now, flying `team`, could never be started by its own maker: the
    /// server races it on the family's other title alone (it has no disc of this one), and no
    /// such race takes a craft outside the family. A player-hosted room runs on this machine.
    fn server_room_unstartable(&self, team: &str) -> bool {
        let (Some(shell), Some(online)) = (self.shell.as_ref(), self.online.as_ref()) else {
            return false;
        };
        let (Some(half), Some(lobby)) = (shell.half, online.lobby.as_ref()) else {
            return false;
        };
        !online.host_wanted
            && !lobby.served.iter().any(|served| served == shell.title.name)
            && !half.flies(team)
    }

    /// ROOM SETTINGS: the RACE page again, showing the room's own mode, class and circuit; START
    /// sends the owner's changes as an edit.
    pub(super) fn open_online_edit(&mut self) {
        let Some(room) = self
            .online
            .as_ref()
            .and_then(|online| online.lobby.as_ref())
            .and_then(|lobby| lobby.room.clone())
        else {
            return;
        };
        let track_id = self.shell.as_ref().and_then(|shell| {
            shell
                .tracks
                .iter()
                .find(|(track, _)| track.entry_name() == room.settings.track)
                .map(|(track, _)| track.id.clone())
        });
        let seeded = crate::settings::take_room(&mut self.settings.race, &room.settings);
        if let Some(id) = &track_id {
            self.settings.race.track = id.clone();
        }
        self.close_lan_screen();
        if !self
            .stack
            .menus_mut()
            .is_some_and(|stage| stage.menu.push("race"))
        {
            return;
        }
        // The rows first: which of RULES, KILLS and TARGET stand follows the room's picks.
        self.resupply_eliminator_rules();
        if let Some(stage) = self.stack.menus_mut() {
            use oag_ui::menu::Value;
            for (key, value) in seeded {
                stage.menu.seed(key, &Value::Text(value));
            }
            if let Some(id) = track_id {
                stage.menu.seed("race.track", &Value::Text(id));
            }
        }
        if let Some(online) = &mut self.online {
            online.step = Step::Editing;
        }
        self.resupply_race_modes();
        self.resupply_teams();
    }

    /// One of the owner's rows on the room screen (laps, barrel rolls, Pilot Assist, the zone
    /// target) stepped by `by`, sent as an edit like MAX PLAYERS.
    pub(super) fn online_step_setting(&mut self, setting: oag_ui_screens::join::Setting, by: i32) {
        let Some(lobby) = self
            .online
            .as_mut()
            .and_then(|online| online.lobby.as_mut())
        else {
            return;
        };
        let Some(room) = lobby.room.as_ref() else {
            return;
        };
        let mut settings = room.settings.clone();
        crate::online_screen::step_setting(&mut settings, setting, by);
        lobby.edit(settings);
    }

    /// MAX PLAYERS on the room screen: one more or fewer seat (`by`), never fewer than the people
    /// already seated, wrapping round at the ends. The server holds the number and tells everyone.
    pub(super) fn online_step_max_players(&mut self, by: i32) {
        let Some(lobby) = self
            .online
            .as_mut()
            .and_then(|online| online.lobby.as_mut())
        else {
            return;
        };
        let Some(room) = lobby.room.as_ref() else {
            return;
        };
        let fewest = i32::try_from(room.members.len())
            .unwrap_or(0)
            .max(i32::from(oag_net::wire::online::MIN_PLAYERS));
        let most = i32::from(oag_net::wire::online::MAX_PLAYERS);
        let next = crate::online_screen::step_max_players(
            i32::from(room.settings.max_players),
            by,
            fewest,
            most,
        );
        let mut settings = room.settings.clone();
        settings.max_players = u8::try_from(next).unwrap_or(settings.max_players);
        lobby.edit(settings);
    }

    /// What this install holds, to answer whether it can load a room's race.
    pub(super) fn online_held(&self) -> crate::online_screen::Held {
        self.shell
            .as_ref()
            .map(super::super::Shell::held)
            .unwrap_or_default()
    }

    /// The lobby's list of rooms.
    pub(crate) fn open_online_list(&mut self) {
        let Some(online) = &mut self.online else {
            return;
        };
        online.step = Step::List;
        online.asked_list = None;
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let screen = Join::new(Labels::read_online_list(&shell.strings), 16).as_list();
        self.show_online_screen(screen);
    }

    /// The room's SHIP row: `by` steps the team, `0` opens Ship Select where the title has one
    /// and steps on where it has not.
    pub(super) fn online_ship_row(&mut self, by: i32) {
        let mode = self
            .online
            .as_ref()
            .filter(|online| matches!(online.step, Step::Room))
            .and_then(|online| online.lobby.as_ref())
            .and_then(|lobby| lobby.room.as_ref())
            .filter(|room| room.phase == Phase::Open && room.leg == 0)
            .map(|room| room.settings.mode.clone());
        if !mode.is_some_and(|mode| self.room_offers_ship(&mode)) {
            return;
        }
        if by == 0 {
            if let Some(online) = &mut self.online {
                online.step = Step::RoomShip;
            }
            self.close_lan_screen();
            if self.open_ship_picker() {
                self.play_navs(Some(Nav::Accept));
                return;
            }
            if let Some(online) = &mut self.online {
                online.step = Step::Room;
            }
            self.show_room_screen();
        }
        let held = self.online_held();
        let stored = self.stored_craft();
        let Some(online) = &self.online else {
            return;
        };
        let (craft, _) = online.craft(&held, &stored);
        let flies = self.online_room_flies();
        let Some((team, craft)) = self.next_room_team(&flies, &craft, by.signum().max(0) * 2 - 1)
        else {
            return;
        };
        self.settings.race.pick_team(&team);
        if let Some(online) = &mut self.online {
            online.team = craft;
            online.livery.clear();
            online.pick_sent = None;
            online.repick = true;
        }
        self.play_navs(Some(Nav::Accept));
    }

    /// The craft every member of the room this person is in can fly.
    pub(crate) fn online_room_flies(&self) -> Vec<String> {
        self.online
            .as_ref()
            .and_then(|online| online.lobby.as_ref())
            .and_then(|lobby| lobby.room.as_ref())
            .map_or_else(Vec::new, |room| room.flies.clone())
    }

    /// Keeps the lobby read behind the Ship Select of a room, and brings the room back once
    /// BACK has left it, or takes it down once the room has gone.
    pub(super) fn sync_online_ship_pick(&mut self) {
        if self.stack.pickers().is_none() {
            if let Some(online) = &mut self.online {
                online.step = Step::Room;
                online.pick_sent = None;
            }
            self.show_room_screen();
        }
        self.advance_online();
        let still_picking = matches!(
            &self.online,
            Some(Online {
                step: Step::RoomShip,
                ..
            })
        );
        if !still_picking && self.stack.pickers().is_some() {
            self.pop_screen();
        }
    }

    /// Ship Select confirmed: the room takes the pick.
    pub(crate) fn online_ship_picked(&mut self) {
        let team = self
            .race_options
            .as_ref()
            .map(|options| self.online_team(options))
            .unwrap_or_default();
        let livery = self
            .race_options
            .as_ref()
            .and_then(|options| options.livery.clone())
            .unwrap_or_default();
        let Some(online) = &mut self.online else {
            return;
        };
        online.team = team;
        online.livery = livery;
        online.step = Step::Room;
        online.pick_sent = None;
        // A room that started meanwhile takes it when it is open again.
        online.repick = true;
        self.show_room_screen();
    }

    pub(super) fn show_room_screen(&mut self) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let screen = crate::online_screen::room_form(&shell.strings);
        self.show_online_screen(screen);
    }

    /// RACE AGAIN on an online race's end screen: asks the room for another race with the same
    /// settings (see `oag_net::wire::online::Message::Rematch`). The room is where the menus come
    /// back to either way; this is what tells it this person wants another.
    pub(crate) fn online_rematch(&mut self) {
        let held = self.online_held();
        let stored = self.stored_craft();
        if let Some(online) = &mut self.online {
            online.rematch(&held, &stored);
        }
    }

    /// The owner's confirm or click on another person's seat asks whether to remove them. A seat
    /// that is not another person's does nothing.
    pub(super) fn online_ask_kick(&mut self, seat: usize) {
        let Some(name) = self
            .online
            .as_ref()
            .and_then(|online| online.kickable(seat))
        else {
            return;
        };
        let confirm = super::host::notice(oag_ui_screens::prompt::ConfirmLabels {
            title: name.to_uppercase(),
            message: self.online_say("OAG_ONLINE_KICK_ASK", "REMOVE THIS PLAYER FROM THE ROOM?"),
            yes: self.online_say("OAG_ONLINE_KICK_YES", "REMOVE"),
            no: self.online_say("OAG_ONLINE_HOST_NOTICE_NO", "CANCEL"),
        });
        if let Some(stage) = self.stack.menus_mut() {
            stage.prompt = Some(crate::app::overlay::Prompt::asking(
                crate::app::overlay::Purpose::KickPlayer { name },
                confirm,
            ));
            self.play_navs(Some(Nav::Accept));
        }
    }

    /// The answer to [`Self::online_ask_kick`]. The person may have left, or the race begun, since
    /// the question; the server checks the owner again.
    pub(crate) fn kick_answered(&mut self, name: &str, yes: bool) {
        let Some(online) = &mut self.online else {
            return;
        };
        let there = (1..usize::from(oag_net::wire::online::MAX_PLAYERS))
            .any(|seat| online.kickable(seat).as_deref() == Some(name));
        if let (true, true, Some(lobby)) = (yes, there, &mut online.lobby) {
            lobby.kick(name);
        }
    }

    pub(super) fn online_list_to_create(&mut self) {
        self.close_lan_screen();
        self.open_online_create();
    }

    pub(super) fn online_join_room(&mut self, chosen: usize) {
        let held = self.online_held();
        let Some(online) = &mut self.online else {
            return;
        };
        let Some(lobby) = &mut online.lobby else {
            return;
        };
        let Some(room) = lobby.rooms.get(chosen) else {
            return;
        };
        let lacks = held.lacks_room(
            &room.settings.title,
            (&room.family, &room.circuit),
            &room.settings.track,
            std::iter::once(""),
        );
        if !room.joinable || lacks.is_some() {
            self.play_navs(Some(Nav::Decline));
            return;
        }
        let id = room.id;
        let (team, livery) = self.room_default_craft();
        let Some(online) = &mut self.online else {
            return;
        };
        let Some(lobby) = &mut online.lobby else {
            return;
        };
        lobby.join(id);
        online.team = team;
        online.livery = livery;
        online.unshown = true;
        online.pick_sent = None;
        online.step = Step::Room;
        self.play_navs(Some(Nav::Accept));
        self.close_lan_screen();
        self.show_room_screen();
    }
}

impl Online {
    /// Who sits on `seat`, where this person may remove them: the owner, in an open room, and
    /// not themselves.
    fn kickable(&self, seat: usize) -> Option<String> {
        let lobby = self.lobby.as_ref()?;
        let room = lobby.room.as_ref()?;
        let owner = room.members.first().map(|m| &m.name) == lobby.name.as_ref();
        (matches!(self.step, Step::Room) && owner && seat > 0 && room.phase == Phase::Open)
            .then(|| room.members.get(seat).map(|m| m.name.clone()))
            .flatten()
    }

    /// The room as this person reads it, `None` outside one.
    pub(super) fn room_view(
        &mut self,
        held: &Held,
        stored: &(String, String),
    ) -> Option<(Snapshot, Viewer)> {
        let (team, _) = self.craft(held, stored);
        let lobby = self.lobby.as_ref()?;
        let room = lobby.room.as_ref()?;
        // The race they came back from is over: the next one starts for them too.
        if room.phase != Phase::Racing {
            self.back_from_race = false;
        }
        let owner = room.members.first().is_some_and(|m| m.owner)
            && room.members.first().map(|m| &m.name) == lobby.name.as_ref();
        let viewer = Viewer {
            owner,
            lacks: held.lacks(room, &team),
            back_from_race: self.back_from_race,
            by_touch: false,
        };
        Some((room.clone(), viewer))
    }

    /// Sends the pick as the ready while in an open room, and takes a ready back while this
    /// machine lacks what the room picked: the lobby starts no race with a member who is not
    /// ready.
    pub(super) fn send_pick(
        &mut self,
        held: &Held,
        stored: &(String, String),
        assist: oag_physics::pilot_assist::Level,
    ) {
        if !matches!(self.step, Step::Room | Step::RoomShip) {
            return;
        }
        let picking = matches!(self.step, Step::RoomShip);
        let (team, livery) = self.craft(held, stored);
        let Some(lobby) = &mut self.lobby else {
            return;
        };
        let me = lobby.name.clone();
        let Some(room) = &lobby.room else {
            self.pick_sent = None;
            return;
        };
        let Some(member) = room.members.iter().find(|m| Some(&m.name) == me.as_ref()) else {
            return;
        };
        // A ready standing when the ship was stepped is said again, once: a room may keep the
        // ship it had (a Tournament under way), so the room's team is no guide.
        let mine = member.ready && !(self.repick && held.lacks(room, &team).is_none());
        // Shown and cleared again by an edit in one update: it goes again.
        if lobby.ready_shown() {
            self.pick_sent = None;
        }
        // A pick is only taken while the room is open: one sent into a room whose race is
        // still running is refused, and would never be sent again.
        // Nobody is ready while they choose: the room cannot start over an unmade pick.
        let wanted = if picking {
            (mine && room.phase == Phase::Open).then_some(false)
        } else {
            crate::online_screen::pick_to_send(mine, held.lacks(room, &team), room.phase)
        };
        match wanted {
            // One send of each answer until the room shows what became of it: one update
            // may carry both that and another person's change.
            Some(ready) if self.pick_sent != Some(ready) && !team.is_empty() => {
                let pick = oag_net::wire::Pick {
                    flies: &[],
                    family: "",
                    title: "",
                    team: &team,
                    livery: &livery,
                    chooses: false,
                };
                lobby.ready(pick, ready, assist);
                self.pick_sent = Some(ready);
                self.repick = false;
            }
            Some(_) => {}
            None => self.pick_sent = None,
        }
    }

    /// RACE AGAIN, unless this machine lacks what the room now picked: a rematch readies on
    /// the server, past [`Self::send_pick`].
    pub(super) fn rematch(&mut self, held: &Held, stored: &(String, String)) {
        let (team, _) = self.craft(held, stored);
        if let Some(lobby) = &mut self.lobby
            && lobby
                .room
                .as_ref()
                .is_none_or(|room| held.lacks(room, &team).is_none())
        {
            lobby.rematch();
        }
    }

    /// The room this person is on the way into, once it names them.
    pub(super) fn unshown_room(&self) -> Option<&Snapshot> {
        let lobby = self.lobby.as_ref().filter(|_| self.unshown)?;
        let room = lobby.room.as_ref()?;
        room.members
            .iter()
            .any(|m| Some(&m.name) == lobby.name.as_ref())
            .then_some(room)
    }

    /// Takes the default pick back where the room has a TEAM row and somebody in it cannot
    /// fly it: nobody is ready with a ship they were not shown.
    pub(super) fn settle_default(&mut self, held: &Held, stored: &(String, String), offered: bool) {
        let Some(room) = self.unshown_room() else {
            return;
        };
        let (craft, _) = self.craft(held, stored);
        if !crate::online_screen::pick_stands(offered && room.leg == 0, &room.flies, &craft) {
            self.team.clear();
            self.livery.clear();
        }
        self.unshown = false;
    }

    /// [`crate::online_screen::room_craft`] for the room this person is in.
    pub(super) fn craft(&self, held: &Held, stored: &(String, String)) -> (String, String) {
        let picked = (self.team.clone(), self.livery.clone());
        match self.lobby.as_ref().and_then(|lobby| lobby.room.as_ref()) {
            Some(room) => crate::online_screen::room_craft(held, room, picked, stored.clone()),
            None => picked,
        }
    }
}
