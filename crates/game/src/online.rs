//! `--online`: this game as a client of an online lobby (`oag-server lobby`), a screen-less
//! first path. It connects to the lobby, makes or joins a room, picks a ship, waits for START
//! (pressing it itself when it made the room), and returns the [`Connect`] for the race the
//! lobby hands it to, which goes the way `--connect` does: the lobby's host, the race port,
//! the pinned certificate and the seat token.
//!
//! The menus' ONLINE screens (Omega's `OnlineMainMenu`, `Game List`, `MP Select`,
//! `GameLobby`) are open work; `docs/networking/online-lobby.md` has their order.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};

use anyhow::{Result, anyhow, bail};
use oag_net::link::Link;
use oag_net::online::client::{Handoff, LobbyClient};
use oag_net::online::player_host::{Event, PlayerHost};
use oag_net::wire::online::{Edition, Phase, Refusal, RoomSettings};
use oag_net::wt::{OtherFamily, WtLink};
use web_time::{Duration, Instant};

use crate::net_play::Connect;

pub(crate) mod offers;
use offers::{Next, Offers};

/// What passes between the thread that keeps the lobby link and the race
/// ([`crate::net_play::NetPlay`]) in a `--online` run.
#[derive(Debug, Default)]
pub struct LobbyLine {
    /// The lobby closed the room under this person (its host left, was caught cheating, or was
    /// banned), and why: said from outside the race, it ends the race.
    pub closed: Mutex<Option<String>>,
    /// This machine hosts the race and has not yet told the lobby how it ended: a process
    /// that is about to exit waits a moment for this, so the room gets its board.
    pub unreported: std::sync::atomic::AtomicBool,
    /// Cases against the race's host the race found, for the lobby to judge.
    pub reports: Mutex<Vec<oag_net::fair::Proof>>,
}

/// A [`LobbyLine`] as its two ends hold it.
pub type LobbyWord = Arc<LobbyLine>;

/// This machine as the race host of a room it owns on a lobby: the listener the lobby probed,
/// the thread that runs each race the lobby sends, and what the lobby is told about it
/// (`docs/architecture/adr/0092-a-player-hosted-race-is-a-room-whose-owner-runs-the-race-host.md`).
#[derive(Debug)]
pub struct Hosting {
    host: PlayerHost,
    /// The title's disc image or folder, as this game opened it: what a hosted race loads.
    source: String,
    /// The mod switches: a hosted race mounts the mods its job lists, out of those they see.
    mods: crate::settings::Mods,
    /// The room whose race is up, and when the lobby was last told so.
    up: Option<(u32, Instant)>,
    /// The port asked of the home router ([`Hosting::ask_router`]), closed with this.
    mapping: Option<oag_portmap::Mapping>,
    /// The one address listened on, or unspecified for every address of this machine.
    listen: IpAddr,
}

impl Hosting {
    /// Opens the hosting port (`port`; 0 lets the system pick one, which only a test on one
    /// machine can use) on every interface of **both address families**, so it answers
    /// whichever one the lobby link uses, or moves to
    /// (`docs/networking/online-lobby.md`, part 18).
    ///
    /// # Errors
    ///
    /// The port could not be bound.
    pub fn open(source: &str, port: u16, mods: crate::settings::Mods) -> Result<Self> {
        if let Some(only) = oag_net::wt::test_host_listen() {
            return Self::open_on(source, SocketAddr::new(only, port), mods);
        }
        let any: IpAddr = if UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0)).is_ok() {
            Ipv6Addr::UNSPECIFIED.into()
        } else {
            Ipv4Addr::UNSPECIFIED.into()
        };
        Self::open_on(source, SocketAddr::new(any, port), mods)
    }

    /// [`Self::open`] on the one address `listen`, which a test uses to answer on one family.
    ///
    /// # Errors
    ///
    /// The port could not be bound.
    pub(crate) fn open_on(
        source: &str,
        listen: SocketAddr,
        mods: crate::settings::Mods,
    ) -> Result<Self> {
        let host = PlayerHost::bind(listen, oag_net::online::race_proc::Limits::default())?;
        Ok(Self {
            host,
            source: source.to_string(),
            mods,
            up: None,
            mapping: None,
            listen: listen.ip(),
        })
    }

    /// Signs each hosted race's checkpoints with the profile's `key`, and takes a seat's inputs
    /// only signed by its own player's key.
    pub fn sign_with(&mut self, key: Arc<oag_net::online::hostkey::PlayerKey>) {
        self.host.sign_with(key);
    }

    /// The port the listener is on.
    #[must_use]
    pub fn port(&self) -> u16 {
        self.host.port()
    }

    /// Where this machine's own seat dials the listener: the loopback, or the one address
    /// listened on.
    #[must_use]
    pub fn own_addr(&self) -> SocketAddr {
        let ip = if self.listen.is_unspecified() {
            Ipv4Addr::LOCALHOST.into()
        } else {
            self.listen
        };
        SocketAddr::new(ip, self.port())
    }

    /// Asks the home router to forward the hosting port, where the lobby at `lobby` is out on
    /// the internet. Returns at once; the offer waits for [`Hosting::router_pending`].
    pub fn ask_router(&mut self, lobby: IpAddr) {
        let port = self.port();
        let fake = oag_portmap::test_router();
        if fake.is_some() || offers::beyond_the_router(lobby) {
            self.mapping = Some(oag_portmap::Mapping::start(port, fake));
        }
    }

    /// Whether the router has been asked and has not answered.
    #[must_use]
    pub fn router_pending(&self) -> bool {
        self.mapping
            .as_ref()
            .is_some_and(|m| m.state() == oag_portmap::State::Asking)
    }

    /// The router's port that leads to this one, where it opened one.
    #[must_use]
    pub fn mapped_port(&self) -> Option<u16> {
        match self.mapping.as_ref()?.state() {
            oag_portmap::State::Open { external_port, .. } => Some(external_port),
            _ => None,
        }
    }

    /// Offers this listener to `lobby` as the host of a new room with `settings`, signed with
    /// the profile's key for the lobby whose certificate hashes to `lobby_hash`. With `punch`,
    /// the lobby tries a way through this machine's router when `port` does not answer.
    ///
    /// # Errors
    ///
    /// The lobby has not welcomed this client yet.
    pub fn offer(
        &self,
        lobby: &mut LobbyClient,
        lobby_hash: &[u8; 32],
        key: &oag_net::online::hostkey::PlayerKey,
        settings: RoomSettings,
        port: u16,
        punch: bool,
    ) -> Result<()> {
        let token = lobby
            .token
            .clone()
            .ok_or_else(|| anyhow!("the lobby has not welcomed this machine"))?;
        let offer = key.offer(lobby_hash, &token, port, self.host.hash());
        lobby.host_room(settings, offer, punch);
        Ok(())
    }

    /// Every tick: a race the lobby sent is started, the lobby is told when it is up (and once a
    /// second after, the sign of life it expects) and when it is over. Whether an end was
    /// reported in this call.
    pub fn pump(&mut self, lobby: &mut LobbyClient) -> bool {
        let mut reported = false;
        // This machine's port does not answer: show the lobby the way through the router.
        if let Some(ticket) = lobby.take_open_path()
            && let Some(through) = lobby.through().cloned()
        {
            self.host.open_path(through, ticket);
        }
        if let Some((room, job)) = lobby.take_launch() {
            log::debug!("online: hosting room {room}'s race: {:?}", job.params);
            let source = self.source.clone();
            let mods = self.mods.clone();
            self.host.launch(
                room,
                job,
                Arc::new(move |params| {
                    let modules = oag_net::venue::Venue::Online.modules();
                    let mount = crate::mods::race_mods::hosted_mount(&mods, params, modules)?;
                    oag_net::race::load_with(params, &source, Some(mount)).map(|(race, _)| race)
                }),
            );
        }
        // The lobby's challenges: the signed datagram behind an input a seat says it never sent.
        for (room, seat, tick) in lobby.take_challenges() {
            let datagram = self.host.show_input(seat, tick);
            log::debug!(
                "online: the lobby asks for seat {seat}'s input of tick {tick}: {}",
                if datagram.is_empty() {
                    "none kept"
                } else {
                    "shown"
                }
            );
            lobby.show_input(room, seat, tick, datagram);
        }
        while let Some(event) = self.host.poll() {
            match event {
                Event::Up(room) => {
                    lobby.host_up(room);
                    self.up = Some((room, Instant::now()));
                }
                Event::Over(room, ended) => {
                    println!("online: the hosted race is over: {}", ended.reason);
                    lobby.host_over(room, &ended.reason, ended.board);
                    self.up = None;
                    reported = true;
                }
            }
        }
        if let Some((room, told)) = &mut self.up
            && told.elapsed() >= Duration::from_secs(1)
        {
            lobby.host_up(*room);
            *told = Instant::now();
        }
        reported
    }

    /// The host's player left the race: its seats are told and the race ends.
    pub fn end_race(&self) {
        self.host.end_race();
    }
}

/// The UDP port HOST GAME listens on for the `[online] host_port` setting: the setting, or the
/// game's own when it is unset (0). Never 0: the port a player opens or forwards is a fixed one.
#[must_use]
pub fn hosting_port(setting: u16) -> u16 {
    match setting {
        0 => oag_net::lan::DEFAULT_PORT,
        port => port,
    }
}

/// Where the race of `handoff` is dialled: this machine's own listener when it hosts the race,
/// else the address the hand-off names (a player host's), else the lobby's own host.
#[must_use]
pub fn race_addr(lobby_addr: &str, handoff: &Handoff, hosting: Option<&Hosting>) -> String {
    // The hand-off names the port that was offered, which a router may have made its own.
    if let Some(hosting) = hosting {
        return hosting.own_addr().to_string();
    }
    let host = if handoff.host.is_empty() {
        lobby_addr
            .rsplit_once(':')
            .map_or(lobby_addr, |(host, _)| host)
    } else {
        handoff.host.as_str()
    };
    format!("{host}:{}", handoff.port)
}

/// A second link to the same lobby, said hello on under the same name and key: the lobby
/// drops the first one's session, which was in no room. Returns it with the certificate it
/// showed.
///
/// # Errors
///
/// The lobby showed no certificate.
pub(crate) fn join_again(
    link: WtLink,
    name: &str,
    titles: &[Edition],
    key: &oag_net::online::hostkey::PlayerKey,
) -> Result<(LobbyClient, [u8; 32])> {
    let hash = link
        .peer_cert_hash()
        .ok_or_else(|| anyhow!("the lobby showed no certificate"))?;
    let lobby = LobbyClient::connect_signed(Box::new(link), name, titles, "", key);
    Ok((lobby, hash))
}

/// How long the whole lobby flow may take before it gives up (a room that never fills).
/// Chosen.
const GIVE_UP: Duration = Duration::from_secs(600);

/// What to do in the lobby.
#[derive(Debug, Clone)]
pub enum Action {
    /// Make a room with these settings and press START when [`Plan::start_at`] are ready.
    Create(RoomSettings),
    /// Join this room, or the first joinable one.
    Join(Option<u32>),
}

/// What `--online` asked for.
#[derive(Debug, Clone)]
pub struct Plan {
    /// The lobby, `host:port`.
    pub addr: String,
    /// How the lobby's certificate is judged.
    pub trust: oag_net::wt::Trust,
    /// The name to go by.
    pub name: String,
    /// What this machine can race: its title, the image's platform and its mods' fingerprint,
    /// which the lobby compares with the server's to show it only rooms it can join.
    pub titles: Vec<Edition>,
    /// Make a room or join one.
    pub action: Action,
    /// The team to fly, `--team`'s spelling.
    pub team: String,
    /// The Pilot Assist level to fly with, where the room allows it.
    pub assist: oag_physics::pilot_assist::Level,
    /// The owner presses START when this many are ready.
    pub start_at: usize,
    /// With [`Action::Create`]: this machine hosts the room's race. The title's source and the
    /// UDP port to listen on (0: the system picks).
    pub host: Option<(String, u16)>,
}

/// Runs the lobby flow to the hand-off.
///
/// # Errors
///
/// The lobby refused something (it names why), the link closed, or nothing happened in ten
/// minutes.
pub fn run(plan: &Plan) -> Result<Connect> {
    let link = oag_net::wt::connect_trusting(&plan.addr, &plan.trust)?;
    let mut other = OtherFamily::of(&link, &plan.addr, &plan.trust);
    let mut lobby_ip = link.peer().ip();
    let mut offers = Offers::over(lobby_ip);
    let mut not_before = None::<Instant>;
    let mut lobby_hash = link
        .peer_cert_hash()
        .ok_or_else(|| anyhow!("the lobby showed no certificate"))?;
    let mut hosting = None::<Hosting>;
    // Every online player has a key: a player-hosted race takes only signed inputs.
    let key = Arc::new(crate::identity::load_or_create()?);
    let mut lobby = LobbyClient::connect_signed(
        Box::new(link) as Box<dyn Link>,
        &plan.name,
        &plan.titles,
        "",
        &key,
    );
    let started = Instant::now();
    let mut stage = 0;
    let mut asked_list = None::<Instant>;
    let mut seen = String::new();
    let mut pick_sent = false;
    let mut start_sent = false;
    loop {
        if lobby.through().is_none() {
            lobby.set_through(oag_net::wt::Through {
                addr: plan.addr.clone(),
                trust: plan.trust.clone(),
            });
        }
        lobby
            .poll()
            .map_err(|why| anyhow!("the lobby closed: {why}"))?;
        if let Some((code, text)) = lobby.refused.take() {
            // The port check failed: try what else there is to offer before giving up.
            let next = match &hosting {
                Some(hosting) if code == Refusal::Unreachable => {
                    offers.refused(hosting.port(), other.is_some())
                }
                _ => Next::GiveUp,
            };
            let mut next = next;
            if next == Next::OtherFamily {
                match other.as_ref().map(OtherFamily::dial) {
                    Some(Ok(link)) => {
                        println!(
                            "online: the port check failed, trying over the lobby's other address"
                        );
                        lobby_ip = link.peer().ip();
                        offers.moved(lobby_ip);
                        other = other.as_ref().map(OtherFamily::reversed);
                        (lobby, lobby_hash) = join_again(link, &plan.name, &plan.titles, &key)?;
                        stage = 0;
                        continue;
                    }
                    _ => {
                        next = offers.refused(hosting.as_ref().map_or(0, Hosting::port), true);
                    }
                }
            }
            let Next::ThisLink(at) = next else {
                bail!("the lobby refused: {code:?}: {text}");
            };
            println!("online: the port check failed, trying this machine's own port");
            not_before = Some(at);
            stage = 0;
        }
        if let Some(said) = lobby.room_mods.take() {
            println!("online: {said}");
        }
        if started.elapsed() > GIVE_UP {
            bail!("no race within {GIVE_UP:?}");
        }
        if let Some(hosting) = &mut hosting {
            let _ = hosting.pump(&mut lobby);
        }
        if let Some(handoff) = lobby.take_handoff() {
            let addr = race_addr(&plan.addr, &handoff, hosting.as_ref());
            println!("online: the race is on {addr}");
            let word = LobbyWord::default();
            word.unreported
                .store(hosting.is_some(), std::sync::atomic::Ordering::Relaxed);
            let through = lobby.way_to(&handoff);
            keep_lobby_open(lobby, hosting, word.clone());
            return Ok(Connect {
                addr,
                cert_hash: handoff.cert_hash,
                shim: None,
                bot: false,
                name: handoff.name,
                token: handoff.token,
                through,
                lobby: Some(word),
                params: handoff.params,
                host_key: handoff.host_key,
                signer: Some(key),
            });
        }
        let waiting = not_before.is_some_and(|at| Instant::now() < at);
        if stage == 0 && lobby.welcomed() && !waiting {
            println!(
                "online: welcomed as {:?}, the server races {:?}",
                lobby.name, lobby.served
            );
            stage = 1;
            match (&plan.action, &plan.host) {
                (Action::Create(settings), Some((source, port))) => {
                    let opened = match hosting.take() {
                        Some(opened) => opened,
                        None => {
                            let switches = crate::settings::load().unwrap_or_default().mods;
                            let mut opened = Hosting::open(source, *port, switches)?;
                            opened.sign_with(key.clone());
                            opened.ask_router(lobby_ip);
                            let asked = Instant::now();
                            while opened.router_pending() && asked.elapsed() < offers::ROUTER_WAIT {
                                std::thread::sleep(Duration::from_millis(20));
                            }
                            opened
                        }
                    };
                    let offered = offers.port(opened.port(), opened.mapped_port());
                    println!(
                        "online: hosting on UDP port {}, asking the lobby to check port {offered}",
                        opened.port()
                    );
                    let last = offers.punch(opened.port(), other.is_some());
                    opened.offer(
                        &mut lobby,
                        &lobby_hash,
                        &key,
                        settings.clone(),
                        offered,
                        last,
                    )?;
                    hosting = Some(opened);
                    stage = 2;
                }
                (Action::Create(settings), None) => {
                    lobby.create(settings.clone());
                    stage = 2;
                }
                (Action::Join(Some(room)), _) => {
                    lobby.join(*room);
                    stage = 2;
                }
                (Action::Join(None), _) => {}
            }
        }
        if stage == 1 {
            // Join the first room that will have us.
            if asked_list.is_none_or(|at| at.elapsed() > Duration::from_millis(500)) {
                lobby.list();
                asked_list = Some(Instant::now());
            }
            if let Some(room) = lobby.rooms.iter().find(|r| r.joinable) {
                lobby.join(room.id);
                stage = 2;
            }
        }
        if let Some(room) = lobby.room.clone() {
            let line = format!(
                "room {}{}: {} in it, {:?}{}",
                room.id,
                if room.player_hosted {
                    " (player-hosted)"
                } else {
                    ""
                },
                room.members.len(),
                room.phase,
                if room.note.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", room.note)
                }
            );
            if line != seen {
                println!("online: {line}");
                seen = line;
            }
            if !pick_sent {
                // `TEAM@LIVERY`, as `--seat-team` spells a skin.
                let (team, livery) = oag_title::race::split_livery(&plan.team);
                let pick = oag_net::wire::Pick {
                    flies: &[],
                    family: "",
                    title: "",
                    team,
                    livery: livery.unwrap_or_default(),
                    chooses: false,
                };
                lobby.ready(pick, true, plan.assist);
                pick_sent = true;
            }
            let ready = room.members.iter().filter(|m| m.ready).count();
            let owner = room.members.first().is_some_and(|m| m.owner)
                && room.members.first().map(|m| &m.name) == lobby.name.as_ref();
            if owner
                && matches!(plan.action, Action::Create(_))
                && !start_sent
                && ready >= plan.start_at
                && ready == room.members.len()
                && room.phase == Phase::Open
            {
                lobby.start();
                start_sent = true;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The lobby link stays open for the whole race (the lobby pushes the end of the race on it,
/// and a closed link would have the lobby drop this person from their room): a thread polls
/// it until the process exits and says when the room is open again. A race this machine hosts
/// is reported to the lobby from here, and a room that closes under the race is `word`.
fn keep_lobby_open(mut lobby: LobbyClient, mut hosting: Option<Hosting>, word: LobbyWord) {
    let spawned = std::thread::Builder::new()
        .name("oag-lobby".into())
        .spawn(move || {
            let mut note = String::new();
            while lobby.poll().is_ok() {
                if let Some(hosting) = &mut hosting
                    && hosting.pump(&mut lobby)
                {
                    word.unreported
                        .store(false, std::sync::atomic::Ordering::Relaxed);
                }
                let reports = std::mem::take(
                    &mut *word
                        .reports
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner),
                );
                if let Some(room) = lobby.room.as_ref().map(|room| room.id) {
                    for proof in reports {
                        println!("online: reporting the host to the lobby: {:?}", proof.claim);
                        lobby.queue_report(room, &proof.encode());
                    }
                }
                if let Some(reason) = lobby.left.take() {
                    println!("online: the lobby closed the room: {reason}");
                    *word
                        .closed
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(reason);
                }
                if let Some(room) = &lobby.room
                    && room.phase == Phase::Open
                    && room.note != note
                {
                    println!("online: back in the room: {}", room.note);
                    note.clone_from(&room.note);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
    if let Err(e) = spawned {
        log::warn!("online: the lobby link is not kept open: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn handoff(host: &str) -> Handoff {
        Handoff {
            host: host.into(),
            port: 4435,
            cert_hash: [0; 32],
            token: String::new(),
            name: String::new(),
            params: [0; 32],
            host_key: [0; 32],
            punched: false,
        }
    }

    #[test]
    fn host_game_listens_on_the_set_port_or_the_games_own_never_a_random_one() {
        assert_eq!(hosting_port(0), oag_net::lan::DEFAULT_PORT);
        assert_ne!(hosting_port(0), 0);
        assert_eq!(hosting_port(50_123), 50_123);
    }

    #[test]
    fn a_race_is_dialled_on_the_lobbys_host_unless_the_handoff_names_a_players() {
        assert_eq!(
            race_addr("race.example.org:60000", &handoff(""), None),
            "race.example.org:4435"
        );
        assert_eq!(
            race_addr("race.example.org:60000", &handoff("192.0.2.7"), None),
            "192.0.2.7:4435"
        );
        assert_eq!(
            race_addr("[2001:db8::1]:60000", &handoff("[2001:db8::7]"), None),
            "[2001:db8::7]:4435"
        );
    }

    /// One listener for both families: the lobby's probe and a guest reach it on whichever the
    /// lobby link uses, and this machine's own seat dials it on the loopback.
    #[test]
    fn a_hosting_port_answers_on_both_families_and_its_own_seat_dials_the_loopback() {
        let hosting = Hosting::open("unused", 0, Default::default()).expect("a port");
        let mut named = handoff("203.0.113.9");
        // A port a router gave, not the one listened on.
        named.port = hosting.port().wrapping_add(1);
        assert_eq!(
            race_addr("race.example.org:60000", &named, Some(&hosting)),
            format!("127.0.0.1:{}", hosting.port()),
            "never the public address: a router rarely loops it back"
        );
        let hash = hosting.host.hash();
        for ip in ["127.0.0.1", "[::1]"] {
            oag_net::wt::connect(&format!("{ip}:{}", hosting.port()), hash)
                .unwrap_or_else(|e| panic!("{ip}: {e:#}"));
        }
    }
}
