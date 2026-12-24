//! LAN play from the menus: HOST GAME and JOIN GAME on the LAN page (**ours, chosen, not
//! measured**; the protocol is `oag-net`'s, `docs/networking/README.md`, "LAN play").
//!
//! **Host.** HOST GAME walks the RACE page, Track Select and Ship Select as a single-player
//! race does, then [`Session::open_lan_lobby`] starts an `oag_net::lan::Hosted` in this
//! process (the same authoritative host `oag-server` runs, on a thread, answering discovery)
//! and shows the lobby: the people waiting, the host first. The host plays as a client of its
//! own server over an in-process link, the one path a joiner takes, so it is seat 0 by
//! construction. START fixes the head count, the host thread loads the race and welcomes
//! everybody, and from the welcome on the race is the same as a `--connect` one.
//!
//! **Join.** JOIN GAME lists the hosts discovery finds (`oag_net::discovery`), with TYPE AN
//! ADDRESS for a host the broadcast does not reach (it asks that address directly, so the host
//! still answers with its certificate hash and nothing is typed but the address). Choosing a
//! host connects (off the frame thread), says hello and waits for the host's START. A host
//! that plays another title is refused by name before anything connects.
//!
//! **One local person per machine** in this cut: no split screen on a LAN client, and every
//! person flies the host's ship (the wire carries one team per race). A Single Race takes the RACE
//! page's WEAPONS pick, every other mode its own rule, our AI
//! flies the opponents and the host's race is the RACE page's mode where a network race can run
//! it, else a Single Race (`docs/networking/README.md`, "LAN play"). Everything runs on the same [`oag_ui_screens::join`]
//! screen the LOCAL MULTIPLAYER join step uses, in its list form.

use crate::net_play::Pending;
use log::{error, info, warn};
use oag_gameplay::input::Button;
use oag_net::discovery::{Browser, Found};
use oag_net::lan::{Config, Hosted, Phase};
use oag_net::race_mods::{Installed, lacking};
use oag_thread::Task;
use oag_ui::menu::nav::Nav;
use oag_ui_screens::join::{Event, Join, Labels};
use oag_ui_screens::prompt;

use crate::app::overlay::{Prompt, Purpose};

use crate::app::screen_stage::Screen as StackScreen;

use super::{Session, family};

mod next_leg;
mod share;

/// Where LAN play is. Lives on the session because the host and the connection outlive the
/// menu stage: the race, and the end screens after it, run while they do.
pub(crate) struct Lan {
    step: Step,
}

enum Step {
    /// The Ship Select for the game chosen on the host list; the pick travels in the hello.
    ShipPick { browser: Browser, to: Found },
    /// HOST GAME walking the RACE page, Track Select and Ship Select; nothing runs yet.
    Settings,
    /// Reading the host's mods (off the frame thread) before the lobby opens.
    Preparing {
        task: Task<anyhow::Result<share::Prepared>>,
    },
    /// The lobby: the host runs, and this machine is its first client.
    Lobby {
        hosted: Hosted,
        own: Box<Pending>,
        started: bool,
    },
    /// The host list.
    Browse { browser: Browser, found: Vec<Found> },
    /// Connecting to the chosen host and, for a mod this machine lacks, asking what it
    /// would send (off the frame thread).
    Connecting {
        browser: Browser,
        task: Task<anyhow::Result<share::Connected>>,
        progress: std::sync::Arc<oag_net::mod_share::Progress>,
        to: Found,
    },
    /// The player is asked whether to take the host's mods; nothing has been sent.
    Asking {
        browser: Browser,
        asked: Box<share::Connected>,
        to: Found,
    },
    /// Taking the host's mods (off the frame thread).
    Receiving {
        browser: Browser,
        task: Task<anyhow::Result<share::Connected>>,
        progress: std::sync::Arc<oag_net::mod_share::Progress>,
        to: Found,
    },
    /// Dialling a Tournament's host again for its next leg (off the frame thread).
    Redialing {
        browser: Browser,
        task: Task<anyhow::Result<oag_net::wt::WtLink>>,
        received: Vec<oag_mod::Mod>,
        seat: usize,
        to: Found,
    },
    /// Joined, waiting for the host's START.
    Waiting {
        browser: Browser,
        pending: Box<Pending>,
        to: Found,
    },
}

/// What discovery compares a host against: the title, its platform and the race mods.
pub(crate) struct LanFacts {
    title: String,
    platform: String,
    content: u64,
    race: crate::mods::race_mods::RaceFacts,
    /// The circuits and ships of the install.
    pub(super) held: crate::online_screen::Held,
}

impl LanFacts {
    fn here(&self) -> crate::lan_list::Here<'_> {
        crate::lan_list::Here {
            local: self.local(),
            cannot_run: &self.race.cannot_run,
            held: &self.held,
        }
    }

    fn local(&self) -> oag_net::discovery::Local<'_> {
        oag_net::discovery::Local {
            protocol: oag_net::wire::PROTOCOL,
            build: oag_net::BUILD_VERSION,
            title: &self.title,
            platform: &self.platform,
            content: self.content,
            installed: &self.race.installed,
            family: self.held.family(),
        }
    }
}

/// How many hosts the list holds before TYPE AN ADDRESS stops showing. **Chosen.**
pub(crate) const HOSTS_SHOWN: usize = 16;

/// The login name, else "player": who a player with no stored name is. **Chosen.**
pub(super) fn login_name() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .ok()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "player".into())
}

impl Session {
    /// Who the others in a LAN game see: the player's one name.
    fn lan_name(&self) -> String {
        self.settings
            .player
            .name()
            .map_or_else(login_name, str::to_string)
    }

    fn lan_say(&self, id: &str, english: &str) -> String {
        self.shell
            .as_ref()
            .and_then(|shell| shell.strings.get(id))
            .unwrap_or(english)
            .to_string()
    }

    /// HOST GAME: the RACE page, pushed over the LAN page so BACK returns there.
    pub(crate) fn open_lan_host(&mut self) {
        let Some(stage) = self.stack.menus_mut() else {
            return;
        };
        if !stage.menu.push("race") {
            warn!("lan: the menu has no RACE page to open");
            return;
        }
        self.lan = Some(Lan {
            step: Step::Settings,
        });
        self.resupply_race_modes();
        self.resupply_teams();
        self.resupply_eliminator_rules();
    }

    /// Whether the RACE page is HOST GAME's settings step, whose launch opens the lobby
    /// instead of a race.
    pub(crate) fn lan_hosting_settings(&self) -> bool {
        matches!(
            self.lan,
            Some(Lan {
                step: Step::Settings
            })
        )
    }

    /// Whether Ship Select is up for a game chosen on the host list.
    pub(crate) fn lan_picking_ship(&self) -> bool {
        matches!(
            self.lan,
            Some(Lan {
                step: Step::ShipPick { .. }
            })
        )
    }

    /// Ends the settings step once the menu has left the page it belongs to by BACK (and no
    /// Track or Ship Select is open over it). BACK from a chosen game's Ship Select is the list.
    pub(crate) fn sync_lan(&mut self) {
        let picking = self.lan_picking_ship();
        if !self.lan_hosting_settings() && !picking {
            return;
        }
        let Some(stage) = self.stack.menus() else {
            return;
        };
        if (picking || stage.menu.page().id != "race")
            && self.stack.pickers().is_none()
            && self.stack.lan_screen().is_none()
        {
            if let Some(Lan {
                step: Step::ShipPick { browser, .. },
            }) = self.lan.take()
            {
                self.browse_lan(browser, None);
                return;
            }
            self.resupply_race_modes();
            self.resupply_teams();
            self.resupply_eliminator_rules();
        }
    }

    /// Starts gathering [`LanFacts`] on a worker: it reads the mods, and hashes their files.
    fn gather_lan_facts(&self) -> Task<LanFacts> {
        let shell = self.shell.as_ref();
        let title = shell.map_or("", |s| s.title.name).to_string();
        let platform = shell.map_or_else(String::new, |s| s.platform.to_string());
        let switches = self.settings.mods.clone();
        let picks = self.settings.mod_settings.clone();
        let held = shell.map(super::Shell::held).unwrap_or_default();
        Task::spawn("lan-facts", move || {
            let race = crate::mods::Mods::load(&switches)
                .map(|mods| mods.lan_facts(&title, &picks))
                .unwrap_or_default();
            LanFacts {
                content: race.content(),
                title,
                platform,
                race,
                held,
            }
        })
    }

    /// The host's launch: `self.race_options` is the race the pages describe. Reads the host's
    /// mods on a worker, then [`Self::open_lan_lobby_with`] opens the lobby.
    pub(crate) fn open_lan_lobby(&mut self) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let title = shell.title.name.to_string();
        let platform = shell.platform.to_string();
        let switches = self.settings.mods.clone();
        let picks = self.settings.mod_settings.clone();
        let task = Task::spawn("lan-host-mods", move || {
            share::prepare(title, platform, &switches, &picks)
        });
        self.lan = Some(Lan {
            step: Step::Preparing { task },
        });
        self.show_waiting_screen(self.lan_say("OAG_LAN_STARTING", "STARTING..."));
    }

    /// Starts the host and opens the lobby.
    fn open_lan_lobby_with(&mut self, prepared: share::Prepared) {
        let Some(mut options) = self.race_options.clone() else {
            return;
        };
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let title = shell.title.name.to_string();
        let track_label = options
            .track
            .as_deref()
            .and_then(|entry| {
                shell
                    .tracks
                    .iter()
                    .find(|(track, _)| track.entry_name() == entry)
                    .map(|(_, name)| name.clone())
            })
            .unwrap_or_default();
        // A stored mode the MODE row no longer offers is a Single Race.
        if shell.network_modes_withheld.contains(&options.mode) {
            options.mode = oag_race::Mode::SingleRace;
        }
        if oag_net::race::network_mode(options.mode) != options.mode {
            warn!(
                "lan: a hosted race cannot be a {}; it is a Single Race",
                options.mode.name()
            );
        }
        let mut params = lan_params(&title, &options, self.scheme, seed());
        if self.host_aids.laps > 0 {
            params.laps = self.host_aids.laps;
        }
        let legs = self.tournament_legs(
            params.mode == oag_race::Mode::SingleRace.name(),
            &params.track,
        );
        if !legs.is_empty() {
            params.mode = oag_race::Mode::Tournament.name().to_string();
        }
        let name = self.lan_name();
        let share::Prepared {
            facts,
            mount,
            installed,
        } = prepared;
        params.mods = facts.race.mods.clone();
        let shelf = share::shelf(&facts.race.mods, installed);
        self.lan_facts = Some(LanFacts {
            held: shell.held(),
            ..facts
        });
        let facts = self.lan_facts.as_ref().expect("set just above");
        self.lan_team = options.team.clone().unwrap_or_default();
        self.lan_livery = options.livery.clone().unwrap_or_default();
        let config = Config {
            source: options.source.clone(),
            params,
            name: name.clone(),
            track_label,
            platform: facts.platform.clone(),
            build: oag_net::BUILD_VERSION.to_string(),
            content: facts.content,
            mount: Some(mount),
            port: self.host_aids.port.unwrap_or(oag_net::lan::DEFAULT_PORT),
            discovery_port: oag_net::discovery::PORT,
            absent_ships: shell.absent_ships.clone(),
            half: shell.half,
            legs,
            share: Some(shelf),
        };
        let shared = config.shared().is_some();
        let (hosted, own_link) = match Hosted::spawn(config) {
            Ok(started) => started,
            Err(e) => {
                error!("lan: cannot host: {e:#}");
                self.lan = None;
                return;
            }
        };
        info!(
            "lan: hosting on port {} (cert {}), discovery {}",
            hosted.port(),
            oag_net::wt::hex(&hosted.hash()),
            if hosted.announcing() { "on" } else { "off" }
        );
        let (team, livery) = self.lan_craft(shared);
        let own = Pending::new(
            Box::new(own_link),
            &name,
            self.lan_pick(&team, &livery),
            "",
            self.net_bot,
            "this machine",
            None,
        )
        .at(oag_net::venue::Venue::Lan);
        self.lan = Some(Lan {
            step: Step::Lobby {
                hosted,
                own: Box::new(own),
                started: false,
            },
        });
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        self.show_lan_screen(family::host_screen(shell.half, shared, &shell.strings));
    }

    /// The ship is picked for the game chosen on the list: it is joined, unless its host's
    /// install lacks that ship.
    pub(crate) fn lan_ship_picked(&mut self) {
        let Some(Lan {
            step: Step::ShipPick { browser, to },
        }) = self.lan.take()
        else {
            return;
        };
        self.lan_team = self
            .race_options
            .as_ref()
            .and_then(|options| options.team.clone())
            .unwrap_or_default();
        self.lan_livery = self
            .race_options
            .as_ref()
            .and_then(|options| options.livery.clone())
            .unwrap_or_default();
        info!(
            "lan: flying {:?} in {:?} (the ship picked for the hello)",
            self.lan_team, self.lan_livery
        );
        let (team, _) = self.lan_craft(family::open_to_family(&to.advert));
        let lack = self
            .lan_facts
            .as_ref()
            .and_then(|facts| crate::lan_list::lack_of(&facts.here(), &to.advert, &team));
        if let (Some(lack), Some(shell)) = (lack, self.shell.as_ref()) {
            let why = lack.line(&shell.strings);
            self.back_to_browse(browser, &why);
            return;
        }
        self.connect_lan_host(browser, to);
    }

    /// JOIN GAME: starts looking and shows the host list. Ship Select follows for the game
    /// chosen there, because its mode and circuit decide which ship suits it.
    pub(crate) fn open_lan_join(&mut self) {
        let browser = match Browser::new() {
            Ok(browser) => browser,
            Err(e) => {
                // Android without the INTERNET permission refuses the socket here.
                error!("lan: cannot look for games: {e}");
                self.lan = None;
                self.play_navs(Some(Nav::Decline));
                return;
            }
        };
        self.lan_facts = None;
        self.lan_gathering = Some(self.gather_lan_facts());
        self.browse_lan(browser, None);
    }

    fn browse_lan(&mut self, browser: Browser, hint: Option<String>) {
        self.lan = Some(Lan {
            step: Step::Browse {
                browser,
                found: Vec::new(),
            },
        });
        self.show_browse_screen(hint);
    }

    fn show_browse_screen(&mut self, hint: Option<String>) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let labels = Labels::read_lan_list(&shell.strings);
        let mut screen = Join::new(labels, HOSTS_SHOWN).as_list();
        if let Some(hint) = hint {
            screen.set_hint(hint);
        }
        self.show_lan_screen(screen);
    }

    /// The screen while connecting and waiting for the host: the list's title and `hint`, and
    /// nothing to choose but BACK.
    fn show_waiting_screen(&mut self, hint: String) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let mut screen = Join::new(Labels::read_lan_list(&shell.strings), 0).as_list();
        screen.set_hint(hint);
        self.show_lan_screen(screen);
    }

    fn show_lan_screen(&mut self, screen: Join) {
        self.show_lan(screen);
    }

    /// Leaves LAN play altogether: the host stops, the connection closes, the screen goes.
    pub(crate) fn end_lan(&mut self) {
        self.cancel_lan_transfer();
        self.close_lan_prompt();
        self.lan = None;
        self.lan_gathering = None;
        self.net = None;
        self.close_lan_screen();
        self.resupply_race_modes();
    }

    /// One tick of the open LAN screen: the pad and keys move and confirm, the pointer
    /// answers the same, then the state behind the screen advances.
    pub(crate) fn tick_lan(&mut self, pointer: &oag_ui::pointer::Pointer) {
        let presses: u32 = self
            .controls
            .device_presses()
            .iter()
            .fold(0, |all, press| all | press.buttons);
        let back = self.roles().back;
        let Some((StackScreen::Lan(screen), stage)) = self.stack.screen_and_menus_mut() else {
            return;
        };
        let skin = &stage.skin;
        let mut events: Vec<Event> = Vec::new();
        if presses & Button::Down.bit() != 0 {
            screen.step(1);
        }
        if presses & Button::Up.bit() != 0 {
            screen.step(-1);
        }
        if presses & Button::Cross.bit() != 0 {
            events.extend(screen.confirm());
        }
        // START is START in the lobby wherever the cursor is, and a confirm in the list.
        if presses & Button::Start.bit() != 0 {
            if screen.is_list() {
                events.extend(screen.confirm());
            } else if screen.can_start() {
                events.push(Event::Start);
            }
        }
        if presses & back.bit() != 0 {
            events.push(Event::Back);
        }
        events.extend(screen.pointer(pointer, skin));
        for event in events {
            if !self.stack.lan_screen().is_some() {
                break;
            }
            self.handle_lan(event);
        }
        self.advance_lan();
    }

    /// Escape on the open LAN screen is BACK.
    pub(crate) fn escape_lan(&mut self) {
        self.handle_lan(Event::Back);
    }

    fn handle_lan(&mut self, event: Event) {
        match event {
            Event::Moved
            | Event::Settings
            | Event::MaxPlayers(_)
            | Event::Setting(..)
            | Event::Action(_) => {}
            Event::Back => {
                self.end_lan();
                self.play_navs(Some(Nav::Decline));
            }
            Event::Start => {
                if let Some(Lan {
                    step:
                        Step::Lobby {
                            hosted, started, ..
                        },
                }) = &mut self.lan
                    && !*started
                {
                    *started = true;
                    hosted.start();
                    let starting = self.lan_say("OAG_LAN_STARTING", "STARTING...");
                    self.play_navs(Some(Nav::Accept));
                    if let Some(screen) = self.stack.lan_screen_mut() {
                        screen.set_hint(starting);
                    }
                }
            }
            Event::Join => {
                if matches!(
                    self.lan,
                    Some(Lan {
                        step: Step::Browse { .. }
                    })
                ) {
                    self.open_lan_address_prompt();
                }
            }
            Event::Leave(chosen) => self.choose_lan_host(chosen),
        }
    }

    fn open_lan_address_prompt(&mut self) {
        let labels = prompt::Labels {
            title: self.lan_say("OAG_LAN_ADDRESS_TITLE", "HOST ADDRESS"),
            delete: self.lan_say("OAG_KEYBOARD_DELETE", "DEL"),
            accept: self.lan_say("OAG_KEYBOARD_ACCEPT", "OK"),
            hint: self.lan_say(
                "OAG_LAN_ADDRESS_HINT",
                "THE HOST COMPUTER'S ADDRESS, e.g. 192.168.1.20",
            ),
        };
        if let Some(stage) = self.stack.menus_mut() {
            stage.prompt = Some(Prompt::typing(
                Purpose::LanAddress,
                prompt::Keyboard::with_keys(labels, "", 45, prompt::ADDRESS_KEYS),
            ));
        }
    }

    /// The typed address was accepted: the browser asks it directly from now on, and the host
    /// appears in the list when it answers.
    pub(crate) fn lan_address_entered(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let resolved = std::net::ToSocketAddrs::to_socket_addrs(&(text, 0))
            .ok()
            .and_then(|mut found| found.next());
        let Some(Lan {
            step: Step::Browse { browser, .. },
        }) = &mut self.lan
        else {
            return;
        };
        match resolved {
            Some(address) => {
                info!("lan: asking {} for a game", address.ip());
                browser.ask_also(address.ip());
            }
            None => {
                let hint = format!(
                    "{} {text}",
                    self.lan_say("OAG_LAN_FAILED", "COULD NOT JOIN")
                );
                if let Some(screen) = self.stack.lan_screen_mut() {
                    screen.set_hint(hint);
                }
            }
        }
    }

    /// The line naming the mods a race lists that this machine has neither installed nor
    /// from the host, `None` when it has them all.
    fn lan_missing_mods(
        &self,
        params: &oag_net::wire::RaceParams,
        received: &[Installed],
    ) -> Option<String> {
        let shell = self.shell.as_ref()?;
        let facts = self.lan_facts.as_ref()?;
        let mut installed = facts.race.installed.clone();
        installed.extend_from_slice(received);
        let lacked = lacking(&params.mods, &installed);
        (!lacked.is_empty()).then(|| crate::lan_list::missing_line(&lacked, &shell.strings))
    }

    /// A host row was chosen: refused by name when it plays another title, else connected to.
    fn choose_lan_host(&mut self, chosen: usize) {
        let Some(Lan {
            step: Step::Browse { found, .. },
        }) = &self.lan
        else {
            return;
        };
        let Some(host) = found.get(chosen).cloned() else {
            return;
        };
        let state = self
            .lan_facts
            .as_ref()
            .map_or(oag_net::discovery::Compat::Joinable, |facts| {
                oag_net::discovery::compat(&facts.local(), &host.advert)
            });
        let fetchable = self
            .lan_facts
            .as_ref()
            .is_some_and(|facts| crate::lan_list::fetchable(&facts.local(), &host.advert));
        let unrunnable = self.lan_facts.as_ref().and_then(|facts| {
            let strings = &self.shell.as_ref()?.strings;
            crate::lan_list::unrunnable(&facts.here(), &host.advert, strings)
        });
        if unrunnable.is_some() || (state != oag_net::discovery::Compat::Joinable && !fetchable) {
            // The row is unselectable already; this is the same answer for a stale list.
            let hint = unrunnable
                .or_else(|| {
                    let strings = &self.shell.as_ref()?.strings;
                    let facts = self.lan_facts.as_ref()?;
                    crate::lan_list::reason_here(&facts.here(), &host.advert, state, strings)
                })
                .unwrap_or_default();
            if let Some(screen) = self.stack.lan_screen_mut() {
                screen.set_hint(hint);
            }
            self.play_navs(Some(Nav::Decline));
            return;
        }
        let Some(Lan {
            step: Step::Browse { .. },
        }) = &self.lan
        else {
            return;
        };
        let Some(Lan { step }) = self.lan.take() else {
            return;
        };
        let Step::Browse { browser, .. } = step else {
            return;
        };
        self.lan = Some(Lan {
            step: Step::ShipPick { browser, to: host },
        });
        self.play_navs(Some(Nav::Accept));
        self.close_lan_screen();
        if !self.open_ship_picker() {
            // A title with no Ship Select: the settings' team stands.
            self.launch_from_settings();
        }
    }

    /// Moves the state behind the screen on one step and refreshes what the screen says.
    fn advance_lan(&mut self) {
        let Some(Lan { step }) = self.lan.take() else {
            return;
        };
        let you = self.lan_say("OAG_LAN_YOU", "YOU");
        let (step, rows, hint) = match step {
            Step::Lobby {
                hosted,
                mut own,
                started,
            } => {
                let status = hosted.status();
                let mut names = status.names.clone();
                if let Some(first) = names.first_mut() {
                    first.push_str(&format!(" ({you})"));
                }
                match own.poll() {
                    Ok(Some(mut net)) => {
                        if let Some(facts) = &self.lan_facts {
                            net.find_circuit(&facts.held);
                        }
                        // The host's welcome has come: START was pressed and the race loaded.
                        self.net = Some(Box::new(net));
                        self.lan = Some(Lan {
                            step: Step::Lobby {
                                hosted,
                                own,
                                started,
                            },
                        });
                        self.launch_lan_race();
                        return;
                    }
                    Ok(None) => {}
                    Err(e) => {
                        error!("lan: {e:#}");
                        self.end_lan();
                        return;
                    }
                }
                if let Phase::Failed(why) = &status.phase {
                    error!("lan: the host stopped: {why}");
                    self.end_lan();
                    return;
                }
                let hint = started.then(|| self.lan_say("OAG_LAN_STARTING", "STARTING..."));
                (
                    Step::Lobby {
                        hosted,
                        own,
                        started,
                    },
                    Rows::Seats(names),
                    hint,
                )
            }
            Step::Preparing { mut task } => {
                if !task.is_finished() {
                    (Step::Preparing { task }, Rows::Seats(Vec::new()), None)
                } else {
                    match task.join() {
                        Some(Ok(Ok(prepared))) => self.open_lan_lobby_with(prepared),
                        Some(Ok(Err(e))) => {
                            error!("lan: cannot host: {e:#}");
                            self.end_lan();
                        }
                        _ => {
                            error!("lan: cannot host: reading the mods stopped");
                            self.end_lan();
                        }
                    }
                    return;
                }
            }
            Step::Browse {
                mut browser,
                found: _,
            } => {
                if let Some(task) = &mut self.lan_gathering
                    && task.is_finished()
                {
                    self.lan_facts = task.join().and_then(Result::ok);
                    self.lan_gathering = None;
                }
                let found = browser.poll();
                let rows = Rows::Hosts(found.clone());
                (Step::Browse { browser, found }, rows, None)
            }
            Step::Connecting {
                browser,
                mut task,
                progress,
                to,
            } => {
                if !task.is_finished() {
                    (
                        Step::Connecting {
                            browser,
                            task,
                            progress,
                            to,
                        },
                        Rows::Seats(Vec::new()),
                        None,
                    )
                } else {
                    self.lan_connected(browser, task.join(), to);
                    return;
                }
            }
            // The question holds the input while it is up (`Screen::yields_to_prompt`), so
            // nothing steps here until it is answered.
            step @ Step::Asking { .. } => {
                self.lan = Some(Lan { step });
                return;
            }
            Step::Receiving {
                browser,
                mut task,
                progress,
                to,
            } => {
                if !task.is_finished() {
                    let hint = format!(
                        "{} {}%",
                        self.lan_say("OAG_LAN_MODS_GET", "RECEIVING MODS"),
                        progress.percent()
                    );
                    (
                        Step::Receiving {
                            browser,
                            task,
                            progress,
                            to,
                        },
                        Rows::Seats(Vec::new()),
                        Some(hint),
                    )
                } else {
                    self.lan_connected(browser, task.join(), to);
                    return;
                }
            }
            Step::Waiting {
                browser,
                mut pending,
                to,
            } => match pending.poll() {
                Ok(Some(mut net)) => {
                    let mine = self.shell.as_ref().map_or("", |shell| shell.title.name);
                    if let Err(e) = oag_net::race::check_title(net.params(), mine) {
                        self.back_to_browse(browser, &format!("{e:#}"));
                        return;
                    }
                    // What another joiner picked is only known now.
                    let lack = self.lan_facts.as_ref().and_then(|facts| {
                        let params = net.params();
                        let ships = params.teams.iter().map(String::as_str);
                        if params.family.is_empty() {
                            facts.held.lacks_race(&params.track, ships)
                        } else {
                            facts
                                .held
                                .lacks_family_race((&params.family, &params.track), ships)
                        }
                    });
                    if let (Some(lack), Some(shell)) = (lack, self.shell.as_ref()) {
                        let why = lack.line(&shell.strings);
                        self.back_to_browse(browser, &why);
                        return;
                    }
                    // The host's race lists its mods; the advert may be older than the list.
                    if let Some(why) = self.lan_missing_mods(net.params(), pending.received()) {
                        self.back_to_browse(browser, &why);
                        return;
                    }
                    if let Some(facts) = &self.lan_facts {
                        net.find_circuit(&facts.held);
                    }
                    self.net = Some(Box::new(net));
                    self.lan = Some(Lan {
                        step: Step::Waiting {
                            browser,
                            pending,
                            to,
                        },
                    });
                    self.launch_lan_race();
                    return;
                }
                Ok(None) => (
                    Step::Waiting {
                        browser,
                        pending,
                        to,
                    },
                    Rows::Seats(Vec::new()),
                    Some(self.lan_say(
                        "OAG_LAN_WAIT_HINT",
                        "WAITING FOR THE HOST TO START THE RACE",
                    )),
                ),
                Err(e) => {
                    let why = self.shell.as_ref().map_or_else(
                        || format!("{e:#}"),
                        |shell| crate::lan_list::failure_line(&e, &shell.strings),
                    );
                    self.back_to_browse(browser, &why);
                    return;
                }
            },
            Step::Redialing {
                browser,
                mut task,
                received,
                seat,
                to,
            } => {
                if !task.is_finished() {
                    (
                        Step::Redialing {
                            browser,
                            task,
                            received,
                            seat,
                            to,
                        },
                        Rows::Seats(Vec::new()),
                        None,
                    )
                } else {
                    self.lan_redialled(browser, task.join(), received, seat, to);
                    return;
                }
            }
            step @ (Step::Settings | Step::ShipPick { .. }) => {
                self.lan = Some(Lan { step });
                return;
            }
        };
        let hosting = matches!(step, Step::Lobby { .. });
        self.lan = Some(Lan { step });
        if let Some(screen) = self.stack.lan_screen_mut() {
            match rows {
                Rows::Seats(names) => {
                    if hosting {
                        screen.hide_start(names.is_empty());
                    }
                    screen.set_seats(names);
                }
                Rows::Hosts(found) => {
                    if let (Some(facts), Some(shell)) = (&self.lan_facts, &self.shell) {
                        let adverts: Vec<_> =
                            found.iter().map(|host| host.advert.clone()).collect();
                        crate::lan_list::fill(screen, &adverts, &facts.here(), &shell.strings);
                    }
                }
            }
            if let Some(hint) = hint {
                screen.set_hint(hint);
            }
        }
    }

    /// A dial of a LAN host failed: the list again, the raw error in the log.
    pub(super) fn lan_dial_failed(&mut self, browser: Browser, error: &anyhow::Error) {
        warn!("lan: the dial failed: {error:#}");
        let why = self.shell.as_ref().map_or_else(
            || format!("{error:#}"),
            |shell| crate::lan_list::failure_line(error, &shell.strings),
        );
        self.back_to_browse(browser, &why);
    }

    fn back_to_browse(&mut self, browser: Browser, why: &str) {
        warn!("lan: could not join: {why}");
        let why = self.shell.as_ref().map_or_else(
            || why.to_string(),
            |shell| crate::lan_list::said_or_as_is(why, &shell.strings),
        );
        let hint = format!(
            "{} - {why}",
            self.lan_say("OAG_LAN_FAILED", "COULD NOT JOIN")
        );
        self.browse_lan(browser, Some(hint));
    }

    /// The welcome has come: this machine's `self.net` is the race, and the launch is the
    /// ordinary one with the server's options (`Session::launch_race`).
    fn launch_lan_race(&mut self) {
        self.close_lan_screen();
        if let Err(e) = self.launch_race() {
            error!("cannot start the LAN race: {e:#}");
            self.end_lan();
        }
    }
}

/// What the screen's rows hold after a step.
enum Rows {
    Seats(Vec<String>),
    Hosts(Vec<Found>),
}

/// A seed for the race, from the clock: it is outside the simulation, which only ever
/// sees it as a number the host chose. **Chosen.**
fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |since| since.as_nanos() as u64 & 0xFFFF_FFFF)
}

/// The race a LAN host offers, from the pages' options: the title's own name (what a joiner's
/// disc is checked against), the circuit, ship and mode picked (a Single Race for a mode a
/// network race cannot run), with an Eliminator's RULES and TARGET picks, a Single Race's WEAPONS
/// pick and every other mode's own weapons rule, the host
/// alone until START fixes the head count.
pub(super) fn lan_params(
    title: &str,
    options: &oag_raceplay::Options,
    scheme: oag_gameplay::ControlScheme,
    seed: u64,
) -> oag_net::wire::RaceParams {
    let mode = oag_net::race::network_mode(options.mode);
    let picks = oag_net::race::eliminator_picks(options);
    oag_net::wire::RaceParams {
        series: None,
        title: title.to_string(),
        // A LAN host names the family at START, when somebody brought another title of it.
        family: String::new(),
        track: options.track.clone().unwrap_or_default(),
        team: options.team.clone().unwrap_or_default(),
        teams: Vec::new(),
        liveries: Vec::new(),
        class: options.class.clone(),
        mode: mode.name().to_string(),
        difficulty: options.difficulty.name().to_string(),
        scheme: scheme.name().to_string(),
        seed,
        people: 1,
        opponents: options.opponents,
        weapons: oag_net::race::network_weapons(options),
        laps: options
            .laps_override
            .map_or(0, |laps| u8::try_from(laps).unwrap_or(u8::MAX)),
        // LAN hosts keep the originals' race: rolls on, no assist, Zone's own ending.
        no_barrel_rolls: false,
        assists: Vec::new(),
        // A Zone Battle's ZONE TARGET pick; `0` races the title's default, and Zone keeps the
        // originals' own ending.
        zone_target: options
            .zone_battle_target
            .filter(|_| mode == oag_race::Mode::ZoneBattle)
            .map_or(0, |target| u8::try_from(target).unwrap_or(u8::MAX)),
        eliminator_rules: picks.rules,
        eliminator_score_target: picks.score_target,
        eliminator_kill_target: picks.kill_target,
        // Filled with the host's race mods when the lobby opens.
        mods: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hosted_race_is_named_for_the_title_and_arms_only_a_mode_with_weapons() {
        let options = oag_raceplay::Options {
            mode: oag_race::Mode::TimeTrial,
            track: Some("circuit".into()),
            team: Some("assegai".into()),
            ..oag_raceplay::Options::default()
        };
        let params = lan_params(
            "Wipeout Pulse",
            &options,
            oag_gameplay::ControlScheme::Veteran,
            9,
        );
        assert_eq!(params.title, "Wipeout Pulse");
        assert_eq!(params.mode, "time_trial", "the pages' mode is the race's");
        assert!(!params.weapons, "a Time Trial has none");
        assert_eq!(
            (params.track.as_str(), params.team.as_str()),
            ("circuit", "assegai")
        );
        assert_eq!((params.people, params.seed), (1, 9));
        assert_eq!(params.eliminator_rules, "");
    }

    /// Every mode online play offers is a LAN host's too, and only an Eliminator carries the
    /// RULES and TARGET picks.
    #[test]
    fn a_hosted_race_runs_every_network_mode_and_only_an_eliminator_carries_the_picks() {
        for mode in oag_race::Mode::ALL {
            let options = oag_raceplay::Options {
                mode,
                eliminator_rules: oag_title::eliminator::RuleSet::Fury,
                eliminator_score_target: Some(400),
                eliminator_kill_target: Some(15),
                ..oag_raceplay::Options::default()
            };
            let params = lan_params("t", &options, oag_gameplay::ControlScheme::Veteran, 1);
            let runs = match mode {
                oag_race::Mode::Head2Head | oag_race::Mode::Detonator => oag_race::Mode::SingleRace,
                mode => mode,
            };
            assert_eq!(params.mode, runs.name(), "{mode:?}");
            let armed = matches!(
                runs,
                oag_race::Mode::SingleRace | oag_race::Mode::Eliminator
            );
            assert_eq!(params.weapons, armed, "{mode:?}");
            let carried = (
                params.eliminator_rules.as_str(),
                params.eliminator_score_target,
            );
            let want = if mode == oag_race::Mode::Eliminator {
                ("fury", 400)
            } else {
                ("", 0)
            };
            assert_eq!(carried, want, "{mode:?}");
            assert_eq!(
                params.eliminator_kill_target, 0,
                "FURY ends on points: {mode:?}"
            );
        }
    }

    /// Only a Zone Battle's LAN race carries the ZONE TARGET pick; untouched sends none.
    #[test]
    fn a_hosted_zone_battle_carries_its_target() {
        let target = |mode, zone_battle_target| {
            let options = oag_raceplay::Options {
                mode,
                zone_battle_target,
                ..oag_raceplay::Options::default()
            };
            lan_params("t", &options, oag_gameplay::ControlScheme::Veteran, 1).zone_target
        };
        assert_eq!(target(oag_race::Mode::ZoneBattle, Some(45)), 45);
        assert_eq!(target(oag_race::Mode::ZoneBattle, None), 0);
        assert_eq!(target(oag_race::Mode::SingleRace, Some(45)), 0);
    }

    /// A Single Race takes the WEAPONS pick, on while untouched; no other mode does.
    #[test]
    fn only_a_hosted_single_race_takes_the_weapons_pick() {
        let weapons = |mode, weapons_override| {
            let options = oag_raceplay::Options {
                mode,
                weapons_override,
                ..oag_raceplay::Options::default()
            };
            lan_params("t", &options, oag_gameplay::ControlScheme::Veteran, 1).weapons
        };
        let single = oag_race::Mode::SingleRace;
        assert!(weapons(single, None), "on by default");
        assert!(weapons(single, Some(true)));
        assert!(!weapons(single, Some(false)));
        assert!(!weapons(oag_race::Mode::TimeTrial, Some(true)));
        assert!(weapons(oag_race::Mode::Eliminator, Some(false)));
    }

    #[test]
    fn a_hosted_kill_eliminator_carries_the_kills_pick() {
        let options = oag_raceplay::Options {
            mode: oag_race::Mode::Eliminator,
            eliminator_kill_target: Some(15),
            ..oag_raceplay::Options::default()
        };
        let params = lan_params("t", &options, oag_gameplay::ControlScheme::Veteran, 1);
        assert_eq!(params.eliminator_kill_target, 15);
        assert_eq!(params.eliminator_rules, "");
    }

    /// What the LAN host builds from a RACE page on Eliminator (FURY, 400) or Time Trial starts a
    /// race for the host and a joiner over the real transport, both on the picked rules. The
    /// host and the joiner's loads agreeing at tick 0 is `begin_join`'s own check.
    #[test]
    #[ignore = "needs a disc image"]
    fn a_lan_hosted_eliminator_and_time_trial_start_for_the_host_and_a_joiner() {
        use crate::net_play::{NetPlay, Pending};
        use oag_net::lan::{Config, Hosted};
        use std::time::{Duration, Instant};

        let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
            return;
        };
        let source = image.display().to_string();
        let mods = crate::mods::Mods::extras_only().expect("the built-in extras");
        let welcome = |pending: &mut Pending, until: Instant| -> NetPlay {
            loop {
                if let Some(net) = pending.poll().expect("welcomed") {
                    return net;
                }
                assert!(Instant::now() < until, "no welcome");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let native = oag_title::eliminator::RuleSet::Native;
        for (mode, rules, target, weapons_override) in [
            (
                oag_race::Mode::Eliminator,
                oag_title::eliminator::RuleSet::Fury,
                Some(400),
                None,
            ),
            (oag_race::Mode::TimeTrial, native, None, None),
            (oag_race::Mode::SingleRace, native, None, Some(false)),
            (oag_race::Mode::ZoneBattle, native, None, None),
        ] {
            let zone = (mode == oag_race::Mode::ZoneBattle).then_some(45);
            let options = oag_raceplay::Options {
                mode,
                eliminator_rules: rules,
                eliminator_score_target: target,
                zone_battle_target: zone,
                weapons_override,
                track: Some("Data\\Environments\\16_Track\\track.vex".into()),
                class: "VENOM".into(),
                ..oag_raceplay::Options::default()
            };
            let mut params = lan_params(
                "Wipeout Pulse",
                &options,
                oag_gameplay::ControlScheme::Veteran,
                0x5EED,
            );
            let facts = mods.race_facts("Wipeout Pulse", &Default::default());
            params.mods = facts.mods.clone();
            let discovery = std::net::UdpSocket::bind(("127.0.0.1", 0))
                .expect("a free port")
                .local_addr()
                .expect("bound")
                .port();
            let (hosted, own_link) = Hosted::spawn(Config {
                half: None,
                source: source.clone(),
                mount: Some(oag_raceplay::race_mods::mounting::Mount {
                    layering: mods
                        .race_layering("Wipeout Pulse", &params.mods)
                        .expect("the host has its own mods"),
                    modules: None,
                }),
                content: facts.content(),
                params,
                name: "ada".into(),
                track_label: "16".into(),
                platform: "PSP".into(),
                build: oag_net::BUILD_VERSION.to_string(),
                port: 0,
                discovery_port: discovery,
                absent_ships: Vec::new(),
                legs: Vec::new(),
                share: None,
            })
            .expect("hosts");
            let pick = |livery| oag_net::wire::Pick {
                lacks: &[],
                family: "",
                title: "",
                team: "assegai",
                livery,
            };
            let own_link = Box::new(own_link);
            let mut host = Pending::new(own_link, "ada", pick("one"), "", true, "host", None);
            let link = oag_net::wt::connect(&format!("127.0.0.1:{}", hosted.port()), hosted.hash())
                .expect("connects");
            let link = Box::new(link);
            let mut joiner = Pending::new(link, "bob", pick("two"), "", true, "joiner", None);
            let until = Instant::now() + Duration::from_secs(60);
            while hosted.status().names.len() < 2 {
                let _ = host.poll();
                let _ = joiner.poll();
                assert!(Instant::now() < until, "both in the lobby");
                std::thread::sleep(Duration::from_millis(5));
            }
            hosted.start();
            let until = Instant::now() + Duration::from_secs(180);
            let nets = [welcome(&mut host, until), welcome(&mut joiner, until)];
            let races: Vec<_> = nets
                .iter()
                .map(|net| {
                    let options = oag_raceplay::Options {
                        source: source.clone(),
                        no_effects: true,
                        livery: Some("mine".into()),
                        ..oag_raceplay::Options::default()
                    };
                    let options = net
                        .race_options(options, &mods, &Default::default())
                        .expect("the options");
                    // Slot 0 wears the host's pick and slot 1 the joiner's on both machines,
                    // whatever this machine's own options held.
                    assert_eq!(options.livery.as_deref(), Some("one"), "{}", net.seat());
                    assert_eq!(options.seat_picks[0].livery.as_deref(), Some("two"));
                    assert_eq!(options.mode, mode);
                    assert_eq!(options.eliminator_rules, rules);
                    assert_eq!(options.eliminator_score_target, target);
                    assert_eq!(options.zone_battle_target, zone, "{}", net.seat());
                    let armed = mode == oag_race::Mode::Eliminator;
                    assert_eq!(options.weapons_override, Some(armed), "{mode:?}");
                    let loaded = oag_raceplay::load_sim(&options).expect("loads");
                    let mut view = oag_raceplay::ViewSetup::headless_on(&options, &loaded.circuit);
                    view.active_mods = loaded.active_mods;
                    view.race_mods = loaded.race_mods;
                    let title = loaded.title.name;
                    let mut race = Box::new(oag_raceplay::Race::start(
                        loaded.setup,
                        view,
                        loaded.modules,
                    ));
                    net.begin_join(&mut race, title).expect("the same race");
                    race
                })
                .collect();
            let until = Instant::now() + Duration::from_secs(60);
            for net in &nets {
                while !net.poll_start().expect("started") {
                    assert!(Instant::now() < until, "{mode:?} never started");
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            if let Some(target) = target {
                for race in &races {
                    assert_eq!(race.core.sim.eliminator_target(), target);
                }
            }
        }
    }
}
