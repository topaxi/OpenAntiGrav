//! A game hosting a LAN race in its own process: the same authoritative host
//! `oag-server` runs ([`crate::host::Host`], [`crate::serve::run`]), on a thread of its
//! own, with a lobby in front of it.
//!
//! [`Hosted::spawn`] binds the game port on every interface, starts answering discovery
//! queries ([`crate::discovery`]) and returns, with the **host's own end of a
//! [`Loopback`] link already waiting first in the lobby**: the host plays as a client of
//! its own server over that link, through the same [`crate::client::Client`] a joiner
//! uses, so there is one path to the race and the host is seat 0 by construction (a
//! WebTransport connection to itself would be the same code with TLS in the way, and
//! could be beaten to seat 0 by a fast joiner).
//!
//! The lobby holds every welcome until the host presses START ([`Hosted::start`]), because
//! the welcome carries the race and its head count. Then the thread loads the race
//! (`oag_net::race::load`, the server's path), seats the waiting links in arrival order,
//! waits for every seat to report the same tick-0 hash and runs the race.
//!
//! **Chosen, not measured:** START is allowed with the host alone (a race against the
//! AI over the network code is still a valid race), the load timeout, the port. The
//! host's machine is trusted (decision 3 of `docs/networking/README.md`): the certificate
//! hash goes out in the discovery answer.

use crate::sentences;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use anyhow::{Context, Result};
use oag_title::cross_play::Half;
use web_time::{Duration, Instant};

use crate::discovery::{Advert, Responder};
use crate::link::Loopback;
use crate::lobby::{Lobby, Titles};
use crate::wire::online::{MAX_PLAYERS, RoomSettings};
use crate::wire::{PROTOCOL, RaceParams};
use crate::wt::{Identity, Listener};

pub mod series;

/// The port the game listens on unless asked otherwise. Chosen; `oag-server` uses 4433.
pub const DEFAULT_PORT: u16 = 4435;

/// How long a seat may take to load the race and report ready. Chosen.
const LOAD_TIMEOUT: Duration = Duration::from_secs(180);

/// What a host is told to race and how to present itself.
#[derive(Debug, Clone)]
pub struct Config {
    /// The title's disc image or folder, as the host's game opened it.
    pub source: String,
    /// The race, with `title` filled in. `people` is replaced by the head count at START.
    pub params: RaceParams,
    /// What the host calls itself in the discovery answer.
    pub name: String,
    /// The circuit as a joiner's list should show it.
    pub track_label: String,
    /// The game port; 0 lets the system pick.
    pub port: u16,
    /// What discovery says of this host besides the race: the platform of the title's image,
    /// the build and the content fingerprint (`Advert`'s fields of those names).
    pub platform: String,
    /// The host's build.
    pub build: String,
    /// The overall hash of `params.mods`.
    pub content: u64,
    /// What the race mounts: what `params.mods` names, of the host's installed mods, with the
    /// modules a LAN race runs ([`crate::venue::Venue::Lan`]).
    pub mount: Option<oag_raceplay::race_mods::mounting::Mount>,
    /// The UDP port discovery queries are answered on; [`crate::discovery::PORT`] for a game.
    pub discovery_port: u16,
    /// The host title's half of its family, when its source holds the family's content: people
    /// with the family's other titles may then join a race the family shares ([`Self::shared`]).
    pub half: Option<Half>,
    /// A Tournament's circuits after [`RaceParams::track`]; empty, and unread, for every
    /// other mode.
    pub legs: Vec<String>,
    /// What a joiner that lacks one of `params.mods` is sent; `None` sends nothing.
    #[cfg(feature = "mod-share")]
    pub share: Option<crate::mod_share::Shelf>,
}

impl Config {
    /// The family's half and its name for the circuit, when this race is one the family's
    /// other titles can join: a circuit, mode and class they share, and no race mods, which are
    /// made for one title. The host's craft decides it too ([`Lobby::open_to_family`]).
    #[must_use]
    pub fn shared(&self) -> Option<(Half, String)> {
        let half = self.half?;
        let race = &self.params;
        if !race.mods.is_empty() {
            return None;
        }
        let circuit = half.shares(&race.track, &race.mode, &race.class)?;
        // A Tournament's later circuits must be shared too.
        self.legs
            .iter()
            .all(|leg| half.shares(leg, &race.mode, &race.class).is_some())
            .then_some((half, circuit))
    }

    /// The race for the people waiting in `lobby`: the head count, the ship and skin each asked
    /// for in the order they are seated ([`RaceParams::team`] stands for anyone who asked for
    /// none), and, where one of them has another title open, the mixed room's race.
    #[must_use]
    pub fn race_of(&self, lobby: &Lobby) -> RaceParams {
        let mut params = self.params.clone();
        params.people = u8::try_from(lobby.len().clamp(1, oag_gameplay::MAX_PLAYERS)).unwrap_or(1);
        params.teams = lobby.teams();
        params.liveries = lobby.liveries();
        if lobby.mixed()
            && let Some((half, circuit)) = self.shared()
        {
            params.family = half.play().family.to_string();
            params.track = circuit;
        }
        params
    }

    /// Which titles this host's lobby takes in.
    #[must_use]
    pub fn titles(&self) -> Titles {
        let shared = self.shared();
        Titles {
            host: self.params.title.clone(),
            half: shared.as_ref().map(|(half, _)| *half),
            circuit: shared.map_or_else(String::new, |(_, circuit)| circuit),
        }
    }

    /// The race as the room shows it.
    #[must_use]
    pub fn room_settings(&self) -> RoomSettings {
        let race = &self.params;
        RoomSettings {
            title: race.title.clone(),
            track: race.track.clone(),
            class: race.class.clone(),
            mode: race.mode.clone(),
            max_players: MAX_PLAYERS,
            opponents: race.opponents,
            laps: race.laps,
            no_barrel_rolls: race.no_barrel_rolls,
            pilot_assist: false,
            weapons: race.weapons,
            zone_target: race.zone_target,
            eliminator_rules: race.eliminator_rules.clone(),
            eliminator_score_target: race.eliminator_score_target,
            eliminator_kill_target: race.eliminator_kill_target,
            legs: self.legs.clone(),
        }
    }
}

/// Where a hosted race is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// Collecting people.
    Lobby,
    /// START pressed: the race is loading, the seats are loading it.
    Loading,
    /// Ticking.
    Racing,
    /// Over, and why.
    Over(String),
    /// Could not go on, and why.
    Failed(String),
}

/// What the thread reports to the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// Where the race is.
    pub phase: Phase,
    /// The names waiting, the host's own first.
    pub names: Vec<String>,
}

/// A race hosted by this process.
pub struct Hosted {
    /// The host player's end of each later leg's link.
    own: std::sync::mpsc::Sender<Loopback>,
    status: Arc<Mutex<Status>>,
    go: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    port: u16,
    hash: [u8; 32],
    announcing: bool,
}

impl Hosted {
    /// Starts hosting. Returns the host and the host player's own end of the lobby link.
    ///
    /// # Errors
    ///
    /// The certificate could not be made or the game port could not be bound. Discovery
    /// not binding (another host on this machine) is not an error: the game still
    /// listens, and [`Self::announcing`] says it cannot be found.
    pub fn spawn(config: Config) -> Result<(Self, Loopback)> {
        let identity = Identity::self_signed(&[])?;
        let listener = Listener::bind(
            SocketAddr::new(Ipv4Addr::UNSPECIFIED.into(), config.port),
            &identity,
            crate::wt::LinkLimits::RACE,
        )
        .context("binding the game port")?;
        let port = listener.local_addr().port();
        let responder = match Responder::on(config.discovery_port) {
            Ok(responder) => Some(responder),
            Err(e) => {
                log::warn!("lan: cannot answer discovery ({e}); joiners must type this address");
                None
            }
        };
        let announcing = responder.is_some();
        let (mine, theirs) = Loopback::pair();
        let status = Arc::new(Mutex::new(Status {
            phase: Phase::Lobby,
            names: Vec::new(),
        }));
        let go = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let hash = identity.hash();
        let (own, own_rx) = std::sync::mpsc::channel();
        let thread = {
            let shared = (status.clone(), go.clone(), stop.clone());
            std::thread::Builder::new()
                .name("lan-host".into())
                .spawn(move || {
                    let end = run(config, listener, responder, hash, (theirs, own_rx), &shared);
                    let mut status = shared.0.lock().unwrap_or_else(|e| e.into_inner());
                    match end {
                        Ok(why) => status.phase = Phase::Over(why),
                        Err(e) => {
                            log::error!("lan: {e:#}");
                            status.phase = Phase::Failed(format!("{e:#}"));
                        }
                    }
                })
                .context("starting the host thread")?
        };
        Ok((
            Self {
                own,
                status,
                go,
                stop,
                thread: Some(thread),
                port,
                hash,
                announcing,
            },
            mine,
        ))
    }

    /// The game port actually bound.
    #[must_use]
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The certificate hash joiners pin.
    #[must_use]
    pub fn hash(&self) -> [u8; 32] {
        self.hash
    }

    /// Whether discovery queries are being answered.
    #[must_use]
    pub fn announcing(&self) -> bool {
        self.announcing
    }

    /// Where the race is and who waits.
    #[must_use]
    pub fn status(&self) -> Status {
        self.status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// The host player's link for the next leg of a Tournament: say hello on it with the
    /// seat token [`series::seat_token`] of the seat this leg gave them.
    #[must_use]
    pub fn next_leg(&self) -> Loopback {
        let (mine, theirs) = Loopback::pair();
        // A host that has stopped holds no receiver: the link just stays silent.
        let _ = self.own.send(theirs);
        mine
    }

    /// START: fixes the head count at whoever has said hello and loads the race, once everyone
    /// has picked a ship all of them can fly.
    pub fn start(&self) {
        self.go.store(true, Ordering::Relaxed);
    }
}

impl Drop for Hosted {
    /// Stops hosting. The thread is joined when it is quick to leave (the lobby, a running
    /// race) so the port is free for the next host; a race that is still loading is left
    /// to finish and exit on its own.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let waited = Instant::now();
        while let Some(thread) = self.thread.take() {
            if thread.is_finished() {
                let _ = thread.join();
                break;
            }
            if waited.elapsed() > Duration::from_secs(2) {
                break;
            }
            self.thread = Some(thread);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

type Shared = (Arc<Mutex<Status>>, Arc<AtomicBool>, Arc<AtomicBool>);

fn set(shared: &Shared, phase: Option<Phase>, names: Option<Vec<String>>) {
    let mut status = shared.0.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(phase) = phase {
        status.phase = phase;
    }
    if let Some(names) = names {
        status.names = names;
    }
}

fn run(
    config: Config,
    mut listener: Listener,
    responder: Option<Responder>,
    hash: [u8; 32],
    (own, later): (Loopback, std::sync::mpsc::Receiver<Loopback>),
    shared: &Shared,
) -> Result<String> {
    let stopped = || shared.2.load(Ordering::Relaxed);
    let mut lobby = Lobby::new();
    lobby.describe(config.room_settings());
    let offer = config.shared();
    lobby.take_titles(config.titles());
    #[cfg(feature = "mod-share")]
    if let Some(shelf) = config.share.clone() {
        lobby.share(shelf);
    }
    lobby.join(Box::new(own));
    loop {
        if stopped() {
            return Ok("the host left the lobby".into());
        }
        while let Some(link) = listener.accept() {
            log::info!("lan: connection from {}", link.peer());
            lobby.join(Box::new(link));
        }
        lobby.poll();
        // START waits for every pick: the person who pressed it reads who on the room's line.
        // Checked after the poll, and nothing is read between the check and the load, so no
        // pick changes a race that is starting. A START pressed before the host's own hello has
        // arrived stands until it has: an empty room would start without its host.
        if !lobby.is_empty() && shared.1.swap(false, Ordering::Relaxed) {
            if lobby.waiting_for().is_empty() {
                break;
            }
            lobby.note_waiting();
        }
        let names = lobby.names();
        let open = offer.as_ref().filter(|_| lobby.open_to_family());
        if let Some(responder) = &responder {
            responder.answer(&Advert {
                protocol: PROTOCOL,
                port: listener.local_addr().port(),
                hash,
                name: config.name.clone(),
                title: config.params.title.clone(),
                platform: config.platform.clone(),
                build: config.build.clone(),
                content: config.content,
                mods: config.params.mods.clone(),
                mode: config.params.mode.clone(),
                max: u8::try_from(oag_gameplay::MAX_PLAYERS).unwrap_or(8),
                track: config.track_label.clone(),
                people: u8::try_from(names.len()).unwrap_or(u8::MAX),
                circuit: config.params.track.clone(),
                // Everybody picks in the room, so no ship of the host's keeps anybody out.
                ship: String::new(),
                family: open.map_or_else(String::new, |(half, _)| half.play().family.to_string()),
                shared_circuit: open.map_or_else(String::new, |(_, circuit)| circuit.clone()),
            });
        }
        set(shared, None, Some(names));
        std::thread::sleep(Duration::from_millis(5));
    }
    // The people who said hello by now are the race's people; a latecomer is refused.
    drop(responder);
    set(shared, Some(Phase::Loading), None);
    lobby.turn_away(sentences::HOST_STARTED);
    lobby.start_taken();
    let params = config.race_of(&lobby);
    let seats = lobby
        .take()
        .into_iter()
        .enumerate()
        .map(|(seat, (name, link))| (seat, name, link))
        .collect();
    series::run(&config, &mut listener, &later, params, seats, shared)
}

impl std::fmt::Debug for Hosted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hosted").finish_non_exhaustive()
    }
}
