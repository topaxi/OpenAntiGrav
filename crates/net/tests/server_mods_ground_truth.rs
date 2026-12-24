//! The real `oag-server lobby` with `--mods` on the official mods: a room races what its
//! creator has on, one of them shipping off included, a joiner with them installed races it
//! with no bad state hash, and a person without them is refused by name
//! (`docs/architecture/adr/0120-a-server-room-races-the-mods-its-creator-has-on.md`).
//!
//! The clients mount through `oag_raceplay::race_mods::mounting`, which is what the game's own
//! load mounts through.

use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use oag_net::client::Phase;
use oag_net::link::Link;
use oag_net::online::client::LobbyClient;
use oag_net::race_mods::overall_hash;
use oag_net::server_mods::ServerMods;
use oag_net::wire::RaceParams;
use oag_net::wire::online::{Edition, Phase as RoomPhase, Refusal, RoomSettings};
use oag_raceplay::Race;
use oag_raceplay::race_mods::mounting::{entry, race_candidates, race_layering, whole_hash};
use oag_tables::weapons::Weapon;

use crate::online::{Racer, step_racers};

const IMAGE: &str = "pulse-psp-eu.chd";
const TITLE: &str = "Wipeout Pulse";
const TRACK: &str = "Data\\Environments\\01_Track\\track.vex";
const REBALANCE: &str = "oag.rebalance";
/// LeachBeam `damage`, `active_time`, `slowShipFactor` and Shield `time` with Rebalance, and
/// on the disc.
const REBALANCED: [f32; 4] = [0.2, 5.0, 0.6, 2.5];
const DISC: [f32; 4] = [0.5, 10.0, 0.5, 1.0];
/// How many passes in a row both seats must see a changed weapon at work (a seat's world is its
/// own prediction, which a confirmed tick can take back), and how long the race runs past it.
const HELD: u32 = 30;
const AFTER_USE: u32 = 240;

/// A running `oag-server lobby`, killed on drop.
struct Server {
    child: Child,
    addr: SocketAddr,
    hash: [u8; 32],
    log: Arc<Mutex<String>>,
    _state: oag_testdata::scratch::TempDir,
    /// The copy of the program the lobby starts its races with.
    _binary: oag_testdata::scratch::TempDir,
}

impl Drop for Server {
    fn drop(&mut self) {
        // The race child stops by itself when its standard input closes with the lobby.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    /// Starts the lobby on `image`, with `--mods` when given and `OAG_MODS` set to `env_mods`
    /// when given.
    fn start(
        image: &str,
        mods: Option<&PathBuf>,
        env_mods: Option<&PathBuf>,
        max_ticks: u32,
    ) -> Self {
        let state = oag_testdata::scratch::dir("server-mods-state");
        let binary = crate::net_ground_truth::server_copy("server-mods");
        let mut command = Command::new(binary.path());
        command
            .args(["lobby", "--image", image])
            .args(["--listen", "127.0.0.1:0", "--race-listen", "127.0.0.1:0"])
            .args(["--countdown-ms", "100", "--seed", "1"])
            .args(["--max-ticks", &max_ticks.to_string()])
            .env("XDG_STATE_HOME", state.join("state"))
            .env("XDG_DATA_HOME", state.join("data"))
            .env("XDG_CONFIG_HOME", state.join("config"))
            .env_remove("OAG_MODS")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(mods) = mods {
            command.arg("--mods").arg(mods);
        }
        if let Some(env_mods) = env_mods {
            command.env("OAG_MODS", env_mods);
        }
        let mut child = command.spawn().expect("starts oag-server");
        let log = Arc::new(Mutex::new(String::new()));
        let (stderr, sink) = (child.stderr.take().expect("piped"), log.clone());
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let mut text = sink.lock().expect("log");
                text.push_str(&line);
                text.push('\n');
            }
        });
        let (tx, lines) = mpsc::channel();
        let stdout = child.stdout.take().expect("piped");
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let _ = tx.send(line);
            }
        });
        let (mut addr, mut hash) = (None, None);
        while addr.is_none() || hash.is_none() {
            let line = lines
                .recv_timeout(Duration::from_secs(60))
                .unwrap_or_else(|e| panic!("no lobby: {e}: {}", log.lock().expect("log")));
            if let Some(text) = line.strip_prefix("lobby listening on ") {
                addr = text.parse().ok();
            } else if let Some(hex) = line.strip_prefix("lobby cert-hash ") {
                hash = oag_net::wt::parse_hash(hex).ok();
            }
        }
        Self {
            child,
            addr: addr.expect("an address"),
            hash: hash.expect("a hash"),
            log,
            _state: state,
            _binary: binary,
        }
    }
}

/// One player's machine: the mods it has installed and those it has on.
#[derive(Clone)]
struct Machine {
    mods: Vec<oag_mod::Mod>,
    switched_off: &'static [&'static str],
    /// Mods that ship off, turned on.
    switched_on: &'static [&'static str],
    source: String,
}

impl Machine {
    /// The mods of `folder` (none when `None`), at their default switches but for
    /// `switched_off`.
    fn new(source: &str, folder: Option<&PathBuf>, switched_off: &'static [&'static str]) -> Self {
        let version = semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("a version");
        let mods = folder.map_or_else(Vec::new, |folder| {
            oag_mod::load(std::slice::from_ref(folder), &version).mods
        });
        Self {
            mods,
            switched_off,
            switched_on: &[],
            source: source.to_string(),
        }
    }

    fn on(&self, m: &oag_mod::Mod) -> bool {
        let id = m.manifest.id.as_str();
        (m.manifest.default_enabled || self.switched_on.contains(&id))
            && !self.switched_off.contains(&id)
    }

    fn edition(&self) -> Edition {
        let candidates = race_candidates(self.mods.iter(), "wipeout-pulse");
        let listed: Vec<_> = candidates
            .iter()
            .filter(|m| self.on(m))
            .map(|m| entry(m, Vec::new()))
            .collect();
        Edition {
            flies: Vec::new(),
            family: String::new(),
            title: TITLE.to_string(),
            platform: "PSP".to_string(),
            content: overall_hash(&listed),
            installed: candidates
                .iter()
                .map(|m| oag_net::race_mods::Installed {
                    id: m.manifest.id.clone(),
                    whole: whole_hash(m),
                })
                .collect(),
            mods: listed,
            runs_code: Vec::new(),
            build: oag_net::BUILD_VERSION.to_string(),
        }
    }

    /// The race the welcome names, mounted as the game mounts it.
    fn load(&self, params: &RaceParams) -> Box<Race> {
        let candidates = race_candidates(self.mods.iter(), "wipeout-pulse");
        let others = self
            .mods
            .iter()
            .filter(|m| self.on(m) && !candidates.iter().any(|c| c.manifest.id == m.manifest.id));
        let layering = race_layering(&candidates, &params.mods, others).expect("has the mods");
        oag_net::race::load_with(
            params,
            &self.source,
            Some(oag_raceplay::race_mods::mounting::Mount {
                layering,
                modules: None,
            }),
        )
        .expect("loads")
        .0
    }
}

/// Lobby clients pumped from one thread.
struct People(Vec<LobbyClient>);

impl People {
    fn join(server: &Server, names: &[(&str, &Machine)]) -> Self {
        let clients = names
            .iter()
            .map(|(name, machine)| {
                let link = oag_net::wt::connect(&server.addr.to_string(), server.hash)
                    .expect("connects to the lobby");
                LobbyClient::connect(
                    Box::new(link) as Box<dyn Link>,
                    name,
                    &[machine.edition()],
                    "",
                )
            })
            .collect();
        let mut people = Self(clients);
        people.until("the welcomes", |p| p.iter().all(LobbyClient::welcomed));
        people
    }

    fn pump(&mut self) {
        for person in &mut self.0 {
            let _ = person.poll();
        }
    }

    fn until(&mut self, what: &str, done: impl Fn(&[LobbyClient]) -> bool) {
        let started = Instant::now();
        while !done(&self.0) {
            assert!(
                started.elapsed() < Duration::from_secs(120),
                "timed out waiting for {what}: {:?}, {:?}",
                self.0.iter().map(|p| p.refused.clone()).collect::<Vec<_>>(),
                self.0.iter().map(|p| p.room.clone()).collect::<Vec<_>>()
            );
            self.pump();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// The first makes a room, the second joins it, both ready, the first starts: the racers.
    fn race(
        &mut self,
        server: &Server,
        settings: RoomSettings,
        machines: [&Machine; 2],
    ) -> Vec<Racer> {
        self.0[0].create(settings);
        self.until("the room", |p| p[0].room.is_some());
        let room = self.0[0].room.as_ref().expect("room").id;
        self.0[1].join(room);
        self.until("the join", |p| {
            p[1].room.as_ref().is_some_and(|r| r.members.len() == 2)
        });
        for (who, team) in ["Feisar", "Qirex"].into_iter().enumerate() {
            self.0[who].ready(team, true, oag_physics::pilot_assist::Level::Off);
        }
        self.until("both ready", |p| {
            p[0].room
                .as_ref()
                .is_some_and(|r| r.members.iter().all(|m| m.ready))
        });
        self.0[0].start();
        self.until("the hand-offs", |p| p.iter().all(LobbyClient::has_handoff));
        (0..2)
            .map(|who| {
                let handoff = self.0[who].take_handoff().expect("handed off");
                let mut racer = Racer::dial_at(who, server.addr.ip(), &handoff);
                let machine = machines[who].clone();
                racer.load = Arc::new(move |params| machine.load(params));
                racer
            })
            .collect()
    }
}

fn settings(mode: &str) -> RoomSettings {
    RoomSettings {
        legs: Vec::new(),
        title: TITLE.to_string(),
        track: TRACK.to_string(),
        class: "VENOM".to_string(),
        mode: mode.to_string(),
        max_players: 2,
        opponents: true,
        laps: if mode == "single_race" { 1 } else { 0 },
        no_barrel_rolls: false,
        pilot_assist: false,
        weapons: true,
        zone_target: 0,
        eliminator_rules: String::new(),
        eliminator_score_target: 0,
        // Out of reach: the race is stopped by the test, not by its kills.
        eliminator_kill_target: if mode == "eliminator" { 25 } else { 0 },
    }
}

/// LeachBeam `damage`, `active_time`, `slowShipFactor` and Shield `time` as `race` holds them.
fn four(race: &Race) -> [f32; 4] {
    let stats = race.core.sim.weapon_stats().expect("a weapon table");
    let beam = stats.leach_beam().expect("a LeachBeam");
    let shield = stats.simple(Weapon::Shield).expect("a Shield");
    [
        beam.damage,
        beam.active_time,
        beam.slow_ship_factor,
        shield.time,
    ]
}

/// Whether a Shield pickup is running or a LeachBeam is slowing a craft: the two weapons whose
/// numbers Rebalance changes, at work.
fn uses_a_changed_weapon(racer: &Racer) -> bool {
    racer.race.as_ref().is_some_and(|race| {
        race.core
            .sim
            .world
            .ships
            .iter()
            .any(|ship| ship.physics.shield_pickup_timer > 0.0 || ship.pending_thrust_scale != 1.0)
    })
}

fn image() -> Option<String> {
    oag_testdata::image(IMAGE).map(|p| p.display().to_string())
}

/// The official mods' folder, `None` when the submodule is not checked out.
fn official() -> Option<PathBuf> {
    let manifest = oag_testdata::exact("assets/mods/official/rebalance/oag-mod.toml")?;
    Some(manifest.parent()?.parent()?.to_path_buf())
}

#[test]
#[ignore = "needs a disc image and the official mods"]
fn a_single_race_on_a_modded_server_is_flown_to_its_end_with_no_bad_hash() {
    let (Some(image), Some(folder)) = (image(), official()) else {
        return;
    };
    let server = Server::start(&image, Some(&folder), None, 60 * 240);
    let fresh = Machine::new(&image, Some(&folder), &[]);
    let off = Machine::new(&image, Some(&folder), &[REBALANCE]);
    assert!(off.edition().mods.is_empty() && !off.edition().installed.is_empty());
    let mut people = People::join(&server, &[("fresh", &fresh), ("off", &off)]);
    let mut racers = people.race(&server, settings("single_race"), [&fresh, &off]);
    let started = Instant::now();
    while !racers
        .iter()
        .all(|r| matches!(r.client.phase(), Phase::Over(_)))
    {
        assert!(started.elapsed() < Duration::from_secs(270), "never ended");
        people.pump();
        step_racers(&mut racers);
    }
    for racer in &racers {
        assert_eq!(racer.mismatches, 0, "racer {}", racer.who);
        assert!(
            racer.matches > 600,
            "racer {}: {}",
            racer.who,
            racer.matches
        );
    }
    people.until("the room back open", |p| {
        p[0].room
            .as_ref()
            .is_some_and(|r| r.phase == RoomPhase::Open)
    });
    let note = people.0[0].room.as_ref().expect("room").note.clone();
    assert!(
        !note.contains("max-ticks"),
        "the race ran out of ticks: {note}"
    );
    let log = server.log.lock().expect("log").clone();
    assert!(
        log.contains("Slipstream (oag.slipstream) runs code"),
        "{log}"
    );
}

#[test]
#[ignore = "needs a disc image and the official mods"]
fn an_eliminator_on_a_modded_server_runs_rebalances_numbers() {
    let (Some(image), Some(folder)) = (image(), official()) else {
        return;
    };
    let server = Server::start(&image, Some(&folder), None, 60 * 240);
    let fresh = Machine::new(&image, Some(&folder), &[]);
    let off = Machine::new(&image, Some(&folder), &[REBALANCE]);
    let mut people = People::join(&server, &[("fresh", &fresh), ("off", &off)]);
    let mut racers = people.race(&server, settings("eliminator"), [&fresh, &off]);
    let started = Instant::now();
    let (mut held, mut past) = (0, 0);
    while past < AFTER_USE {
        assert!(
            started.elapsed() < Duration::from_secs(230),
            "no changed weapon was used: {:?}",
            racers.iter().map(|r| r.mismatches).collect::<Vec<_>>()
        );
        assert!(
            racers
                .iter()
                .all(|r| !matches!(r.client.phase(), Phase::Over(_))),
            "ended early"
        );
        people.pump();
        step_racers(&mut racers);
        held = if racers.iter().all(uses_a_changed_weapon) {
            held + 1
        } else {
            0
        };
        past += u32::from(past > 0 || held >= HELD);
    }
    for racer in &racers {
        let race = racer.race.as_ref().expect("loaded");
        assert_eq!(four(race), REBALANCED, "racer {}", racer.who);
        assert_eq!(racer.mismatches, 0, "racer {}", racer.who);
        assert!(
            racer.matches > 300,
            "racer {}: {}",
            racer.who,
            racer.matches
        );
    }
}

/// Every file under `dir` with its bytes.
fn contents(dir: &std::path::Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            out.extend(contents(&path));
        } else {
            out.push((path.clone(), std::fs::read(&path).expect("reads")));
        }
    }
    out.sort();
    out
}

/// Rebalance as a mod that ships off, alone in a folder of its own.
fn shipped_off(official: &std::path::Path) -> oag_testdata::scratch::TempDir {
    let root = oag_testdata::scratch::dir("server-mods-off");
    let out = root.join("rebalance");
    std::fs::create_dir_all(&out).expect("a folder");
    for (path, bytes) in contents(&official.join("rebalance")) {
        let name = path.file_name().expect("a flat mod");
        std::fs::write(out.join(name), bytes).expect("copies");
    }
    let manifest = out.join("oag-mod.toml");
    let text = std::fs::read_to_string(&manifest).expect("reads");
    let off = text.replacen("[mod]\n", "[mod]\ndefault-enabled = false\n", 1);
    assert_ne!(off, text);
    std::fs::write(manifest, off).expect("writes");
    root
}

#[test]
#[ignore = "needs a disc image and the official mods"]
fn a_mod_that_ships_off_is_raced_when_the_creator_turns_it_on() {
    let (Some(image), Some(official)) = (image(), official()) else {
        return;
    };
    let folder = shipped_off(&official);
    let folder = folder.to_path_buf();
    let before = contents(&folder);
    let server = Server::start(&image, Some(&folder), None, 60 * 240);
    let mut maker = Machine::new(&image, Some(&folder), &[]);
    maker.switched_on = &[REBALANCE];
    let off = Machine::new(&image, Some(&folder), &[]);
    assert_eq!(maker.edition().mods.len(), 1);
    assert!(off.edition().mods.is_empty() && !off.edition().installed.is_empty());
    let mut people = People::join(&server, &[("maker", &maker), ("off", &off)]);
    let mut racers = people.race(&server, settings("eliminator"), [&maker, &off]);
    let started = Instant::now();
    while racers.iter().any(|r| r.matches < 300) {
        assert!(started.elapsed() < Duration::from_secs(120), "no race");
        people.pump();
        step_racers(&mut racers);
    }
    for racer in &racers {
        let race = racer.race.as_ref().expect("loaded");
        assert_eq!(four(race), REBALANCED, "racer {}", racer.who);
        assert_eq!(racer.mismatches, 0, "racer {}", racer.who);
    }
    assert_eq!(
        contents(&folder),
        before,
        "the server's folder is untouched"
    );
}

/// The load the race child and the referee make ([`ServerMods::load_race`]) mounts the room's
/// set, not what the folder has on by default.
#[test]
#[ignore = "needs a disc image and the official mods"]
fn the_servers_race_load_mounts_the_rooms_set_and_no_default() {
    let (Some(image), Some(folder)) = (image(), official()) else {
        return;
    };
    let (mods, _) =
        ServerMods::load(&folder, oag_net::venue::Venue::Online.modules()).expect("the folder");
    let rebalance = mods
        .race_mods(TITLE)
        .into_iter()
        .find(|m| m.id == REBALANCE)
        .expect("Rebalance");
    let mut params = RaceParams {
        series: None,
        family: String::new(),
        liveries: Vec::new(),
        title: TITLE.to_string(),
        track: TRACK.to_string(),
        team: "Feisar".into(),
        teams: vec!["Feisar".into(), "Qirex".into()],
        class: "VENOM".into(),
        mode: "eliminator".into(),
        difficulty: "elite".into(),
        scheme: "veteran".into(),
        seed: 1,
        people: 2,
        opponents: true,
        weapons: true,
        laps: 0,
        no_barrel_rolls: false,
        assists: vec![0, 0],
        zone_target: 0,
        eliminator_rules: String::new(),
        eliminator_score_target: 0,
        eliminator_kill_target: 0,
        mods: Vec::new(),
    };
    let (bare, _) = mods.load_race(&params, &image).expect("loads");
    assert_eq!(four(&bare), DISC);
    params.mods = vec![rebalance];
    let (modded, _) = mods.load_race(&params, &image).expect("loads");
    assert_eq!(four(&modded), REBALANCED);
}

#[test]
#[ignore = "needs a disc image and the official mods"]
fn a_person_without_the_rooms_mods_is_refused_with_them_named() {
    let (Some(image), Some(folder)) = (image(), official()) else {
        return;
    };
    let server = Server::start(&image, Some(&folder), None, 600);
    let fresh = Machine::new(&image, Some(&folder), &[]);
    let bare = Machine::new(&image, None, &[]);
    let mut people = People::join(&server, &[("fresh", &fresh), ("bare", &bare)]);
    people.0[0].create(settings("single_race"));
    people.until("the room", |p| p[0].room.is_some());
    let room = people.0[0].room.as_ref().expect("room").id;
    people.0[1].join(room);
    people.until("the refusal", |p| p[1].refused.is_some());
    let (code, text) = people.0[1].refused.clone().expect("refused");
    assert_eq!(code, Refusal::Content);
    assert!(text.contains("Rebalance (oag.rebalance)"), "{text}");
    assert!(!text.contains("oag.slipstream"), "{text}");
}

#[test]
#[ignore = "needs a disc image and the official mods"]
fn a_server_without_a_mods_folder_refuses_a_modded_creator_and_races_a_modded_joiner_bare() {
    let (Some(image), Some(folder)) = (image(), official()) else {
        return;
    };
    // `OAG_MODS` is the game's search path, not the server's.
    let server = Server::start(&image, None, Some(&folder), 60 * 60);
    let fresh = Machine::new(&image, Some(&folder), &[]);
    let bare = Machine::new(&image, None, &[]);
    assert!(!fresh.edition().mods.is_empty(), "it has Rebalance on");
    let mut people = People::join(&server, &[("bare", &bare), ("fresh", &fresh)]);
    people.0[1].create(settings("eliminator"));
    people.until("the refusal", |p| p[1].refused.is_some());
    let (_, text) = people.0[1].refused.take().expect("refused");
    assert!(
        text.starts_with("the server does not have your mods: Rebalance (oag.rebalance)"),
        "{text}"
    );
    assert!(people.0[1].room.is_none());
    let mut racers = people.race(&server, settings("eliminator"), [&bare, &fresh]);
    let started = Instant::now();
    while racers.iter().any(|r| r.matches < 300) {
        assert!(started.elapsed() < Duration::from_secs(120), "no race");
        people.pump();
        step_racers(&mut racers);
    }
    for racer in &racers {
        let race = racer.race.as_ref().expect("loaded");
        assert_eq!(four(race), DISC, "racer {}", racer.who);
        assert_eq!(racer.mismatches, 0, "racer {}", racer.who);
    }
}
