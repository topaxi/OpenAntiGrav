//! A LAN joiner with the host's race mod installed and off joins, the race mounts it for
//! that race only and the recording replays on that machine
//! (`docs/architecture/adr/0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md`).
//!
//! The host is the real `oag_net::lan::Hosted` on this machine, found by the real discovery
//! browser; its own seat and the joiner's are the game's `NetPlay`, each loading with the
//! options `NetPlay::race_options` gives, which is where the mods are mounted. The host has
//! the official `oag.rebalance` on (it ships on) and the joiner has it installed and off. The race is a
//! Pulse Eliminator (the patched table is the Eliminator's; the LAN page's own HOST GAME is a
//! Single Race, so the room is built here).
//!
//! A joiner with no copy, or with another version of the mod, takes the host's for that one
//! race, and its own copy is left as it was
//! (`docs/architecture/adr/0119-a-network-race-takes-only-the-same-mod-and-keeps-none-it-was-sent.md`).

use std::net::UdpSocket;
use std::path::Path;
use std::time::{Duration, Instant};

use oag_game::mods::Mods;
use oag_game::mods::race_mods::NetMount;
use oag_game::net_play::{NetPlay, Pending};
use oag_game::settings;
use oag_gameplay::InputSnapshot;
use oag_net::discovery::{Browser, Compat, Local, compat};
use oag_net::lan::{Config, Hosted, Phase};
use oag_net::mod_share::{Progress, Shelf, ask, receive};
use oag_net::race_mods::lacking;
use oag_net::venue::Venue;
use oag_net::wire::RaceParams;
use oag_raceplay::Race;
use oag_replay::verify::Desync;
use oag_replay::{Replay, Verifier};
use oag_tables::weapons::Weapon;
use oag_ui::language::StringTable;

pub(crate) const IMAGE: &str = "pulse-psp-eu.chd";
pub(crate) const TITLE: &str = "Wipeout Pulse";
const TRACK: &str = "Data\\Environments\\01_Track\\track.vex";
const ID: &str = "oag.rebalance";
/// The least the race runs. Both seats are bot-flown from each client's own prediction, which
/// the network timing moves, so no two runs are the same race: the loop goes on past this until
/// a LeachBeam or a Shield, whose values the mod changes, has taken effect.
const TICKS: u64 = 1_500;
/// How many ticks in a row both seats must see the use before it counts. A seat's world is its own
/// prediction, which the server's next confirmed tick can take back; one that both seats have held
/// this long was confirmed.
const HELD: u32 = 30;
/// How far past such a use the race runs, so the use is well inside the joiner's
/// recording, which holds only the server's confirmed ticks.
const AFTER_USE: u64 = 180;

/// A mods folder that holds `oag.rebalance` and nothing else, `None` when the official-mods
/// submodule is not checked out.
fn rebalance_base(tag: &str) -> Option<oag_testdata::scratch::TempDir> {
    let manifest = oag_testdata::exact("assets/mods/official/rebalance/oag-mod.toml")?;
    let dir = oag_testdata::scratch::dir(&format!("race-mod-join-{tag}"));
    std::fs::create_dir_all(dir.join("rebalance")).unwrap();
    std::fs::copy(manifest, dir.join("rebalance/oag-mod.toml")).unwrap();
    Some(dir)
}

/// The mods under `base`, `oag.rebalance` (which ships on) turned off unless `on`.
fn mods(base: &Path, on: bool) -> Mods {
    let mut switches = settings::Mods::default();
    if !on {
        switches.disabled.insert(ID.to_string());
    }
    Mods::load_from(&[base.to_path_buf()], &switches).unwrap()
}

pub(crate) fn free_udp_port() -> u16 {
    UdpSocket::bind(("127.0.0.1", 0))
        .expect("a free port")
        .local_addr()
        .expect("bound")
        .port()
}

/// What `lan.rs` hands `Hosted`, for an Eliminator.
pub(crate) fn hosting(host_mods: &Mods, source: &str, discovery_port: u16) -> Config {
    let facts = host_mods.race_facts(TITLE, &Default::default());
    let params = RaceParams {
        title: TITLE.to_string(),
        track: TRACK.to_string(),
        class: "VENOM".to_string(),
        mode: "eliminator".to_string(),
        difficulty: "elite".to_string(),
        scheme: "veteran".to_string(),
        seed: 0xEA7,
        people: 1,
        opponents: true,
        weapons: true,
        // Out of reach: the default five kills can end an Eliminator inside `TICKS`, and
        // nothing here is about how the race ends.
        eliminator_kill_target: u8::MAX,
        mods: facts.mods.clone(),
        ..RaceParams::default()
    };
    let mount = host_mods
        .race_mount(&NetMount {
            title: TITLE,
            listed: &params.mods,
            received: &[],
            modules: Venue::Lan.modules(),
            picks: &Default::default(),
        })
        .expect("the host has its own mods");
    Config {
        half: None,
        source: source.to_string(),
        params,
        name: "ada".to_string(),
        track_label: "Talon's Junction".to_string(),
        port: 0,
        platform: "PSP".to_string(),
        build: oag_net::BUILD_VERSION.to_string(),
        content: facts.content(),
        mount: Some(mount),
        discovery_port,
        absent_ships: Vec::new(),
        legs: Vec::new(),
        share: None,
    }
}

pub(crate) fn found(browser: &mut Browser) -> oag_net::discovery::Found {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(host) = browser.poll().into_iter().next() {
            return host;
        }
        assert!(Instant::now() < until, "the host answers discovery");
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub(crate) fn welcome(pending: &mut Pending, until: Instant) -> NetPlay {
    loop {
        if let Some(net) = pending.poll().expect("welcomed") {
            return net;
        }
        assert!(Instant::now() < until, "no welcome");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Loads as the game's launch does (`NetPlay::race_options`) and says it is ready.
pub(crate) fn load(net: &NetPlay, mods: &Mods, source: &str) -> Box<Race> {
    let options = oag_raceplay::Options {
        source: source.to_string(),
        no_effects: true,
        ..oag_raceplay::Options::default()
    };
    let options = net
        .race_options(options, mods, &Default::default())
        .expect("the race's options");
    let loaded = oag_raceplay::load_sim(&options).expect("loads");
    let mut view = oag_raceplay::ViewSetup::headless_on(&options, &loaded.circuit);
    view.active_mods = loaded.active_mods;
    view.race_mods = loaded.race_mods;
    let title = loaded.title.name;
    let mut race = Box::new(Race::start(loaded.setup, view, loaded.modules));
    net.begin_join(&mut race, title).expect("the same race");
    race
}

/// LeachBeam `damage`, `active_time`, `slowShipFactor` and Shield `time`.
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

#[test]
#[ignore = "needs a disc image"]
fn a_joiner_with_the_hosts_mod_off_races_it_with_the_hosts_values_and_keeps_it_off() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let Some(base) = rebalance_base("on-off") else {
        return;
    };
    let source = image.display().to_string();
    let host_mods = mods(&base, true);
    let joiner_mods = mods(&base, false);
    assert!(joiner_mods.is_disabled(ID), "the joiner has it off");
    // What the joiner's game registers at start: nothing of the mod, being off.
    joiner_mods.for_loads().register();
    the_host_thread_loads_the_listed_mods_and_a_server_refuses_them(&host_mods, &source);

    let discovery = free_udp_port();
    let (hosted, own) =
        Hosted::spawn(hosting(&host_mods, &source, discovery)).expect("hosts the race");
    let mut host_pending =
        Pending::new(Box::new(own), "ada", "", "", true, "host", None).at(Venue::Lan);

    // The LAN list's check, from the real advert.
    let mut browser = Browser::on(discovery).expect("browser");
    let advert = found(&mut browser).advert;
    assert_eq!(
        advert
            .mods
            .iter()
            .map(|m| m.id.as_str())
            .collect::<Vec<_>>(),
        [ID]
    );
    let facts = joiner_mods.race_facts(TITLE, &Default::default());
    assert!(facts.mods.is_empty() && facts.installed.len() == 1);
    let local = Local {
        family: "",
        protocol: oag_net::wire::PROTOCOL,
        build: oag_net::BUILD_VERSION,
        title: TITLE,
        platform: "PSP",
        content: facts.content(),
        installed: &facts.installed,
    };
    assert_ne!(advert.content, facts.content());
    assert_eq!(compat(&local, &advert), Compat::Joinable);

    let link = oag_net::wt::connect(&format!("127.0.0.1:{}", hosted.port()), advert.hash)
        .expect("connects");
    let mut joiner_pending =
        Pending::new(Box::new(link), "bob", "", "", true, "joiner", None).at(Venue::Lan);
    let until = Instant::now() + Duration::from_secs(20);
    while hosted.status().names.len() < 2 {
        let _ = host_pending.poll();
        let _ = joiner_pending.poll();
        assert!(Instant::now() < until, "both in the lobby");
        std::thread::sleep(Duration::from_millis(5));
    }
    hosted.start();
    let until = Instant::now() + Duration::from_secs(180);
    let host = welcome(&mut host_pending, until);
    let joiner = welcome(&mut joiner_pending, until);
    let mut host_race = load(&host, &host_mods, &source);
    let mut joiner_race = load(&joiner, &joiner_mods, &source);
    assert_eq!(four(&joiner_race), [0.2, 5.0, 0.6, 2.5], "the host's mod");
    assert_eq!(four(&host_race), four(&joiner_race));
    for race in [&host_race, &joiner_race] {
        assert_eq!(race.core.sim.eliminator_target(), u32::from(u8::MAX));
    }

    // The recording the joiner's session arms after the join (`session::load`).
    let mut header = oag_replay::Header::new(TITLE, TRACK, "eliminator", "VENOM", "", 0xEA7);
    header.options = joiner.replay_options().expect("the room's options");
    joiner_race.start_recording(header);

    while !(host.poll_start().expect("host") & joiner.poll_start().expect("joiner")) {
        assert!(Instant::now() < until, "both start");
        std::thread::sleep(Duration::from_millis(5));
    }
    let dt = Duration::from_secs_f64(1.0 / 60.0);
    let end = Instant::now() + Duration::from_secs(120);
    let mut due = Instant::now();
    let mut used_at = None;
    let mut held = 0;
    let mut until_tick = TICKS;
    while used_at.is_none()
        || host_race.core.sim.world.tick < until_tick
        || joiner_race.core.sim.world.tick < until_tick
    {
        assert!(
            host.over().is_none() && joiner.over().is_none(),
            "ended early at ticks {}/{}: host {:?}, joiner {:?}",
            host_race.core.sim.world.tick,
            joiner_race.core.sim.world.tick,
            host.over(),
            joiner.over()
        );
        assert!(Instant::now() < end, "the race runs");
        due += dt;
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
        host.step(&mut host_race, InputSnapshot::default());
        joiner.step(&mut joiner_race, InputSnapshot::default());
        let used = uses_a_changed_weapon(&host_race) && uses_a_changed_weapon(&joiner_race);
        held = if used { held + 1 } else { 0 };
        if used_at.is_none() && held >= HELD {
            used_at = Some(host_race.core.sim.world.tick);
            until_tick = TICKS.max(host_race.core.sim.world.tick + AFTER_USE);
        }
    }
    // Every confirmed tick's state hash was the host's, on both.
    for (who, net) in [("host", &host), ("joiner", &joiner)] {
        let (ok, bad) = net.hashes();
        assert_eq!(bad, 0, "{who}");
        assert!(u64::from(ok) > TICKS * 3 / 4, "{who}: only {ok} compared");
    }
    // Read while both seats have just stepped: a host that hears nothing for
    // `oag_net::serve::SILENCE` retires the seat, and with every seat retired the race is over.
    assert_eq!(hosted.status().phase, Phase::Racing);

    // The joiner's recording replays on the joiner's machine, where the mod is still off.
    let recorded = joiner_race.recorded().expect("the race was recorded");
    assert_eq!(
        recorded
            .header
            .race_mods
            .iter()
            .map(|m| m.id.as_str())
            .collect::<Vec<_>>(),
        [ID]
    );
    let read = Replay::from_bytes(&recorded.to_bytes()).expect("reads back");
    // A recording keeps the content hash, not the whole-mod one.
    let mut listed = host_mods.race_facts(TITLE, &Default::default()).mods;
    listed.iter_mut().for_each(|m| m.whole = Default::default());
    assert_eq!(read.header.race_mods, listed);
    let (race, hashes) = resimulate(&read, Some(&joiner_mods), &source);
    assert_eq!(hashes, Ok(read.ticks()), "bit-exact with the mod mounted");
    assert_eq!(four(&race), [0.2, 5.0, 0.6, 2.5], "the recorded values");
    assert_eq!(race.core.sim.eliminator_target(), u32::from(u8::MAX));
    let (bare, without) = resimulate(&read, None, &source);
    // Left to the watcher's switches, the same file stops reproducing.
    assert_eq!(four(&bare), [0.5, 10.0, 0.5, 1.0], "the disc's own");
    assert!(
        without.is_err(),
        "the mount is what keeps it in step: {without:?}"
    );
    let absent = mods(
        &oag_testdata::scratch::dir("race-mod-join-replay-none"),
        true,
    )
    .replay_layering(&read.header.race_mods, &read.header.active_mods, true)
    .expect_err("a watcher without the mod is refused");
    assert!(absent.to_string().contains("(oag.rebalance)"), "{absent}");

    // For that race only: neither the switches nor what every other load mounts moved.
    assert!(joiner_mods.is_disabled(ID));
    assert!(
        oag_source::layers::Layering::player()
            .enabled
            .iter()
            .all(|m| m.id != ID),
        "the joiner's own loads still leave it out"
    );
}

/// Whether a Shield pickup is running or a LeachBeam is slowing a craft. A beam that drains nobody
/// (a miss, a shielded victim) runs the same with either table, so a beam in flight is not enough.
fn uses_a_changed_weapon(race: &Race) -> bool {
    race.core
        .sim
        .world
        .ships
        .iter()
        .any(|ship| ship.physics.shield_pickup_timer > 0.0 || ship.pending_thrust_scale != 1.0)
}

/// `replay` rebuilt as the viewer does it and run to its end: the race and the ticks that
/// agreed. `watcher`'s mount is the game's (`Mods::replay_layering`); `None` builds from the
/// watcher's own switches.
fn resimulate(
    replay: &Replay,
    watcher: Option<&Mods>,
    source: &str,
) -> (Box<Race>, Result<u64, Desync>) {
    let mut options = oag_raceplay::Options::for_replay(&replay.header, source).expect("rebuilds");
    options.no_effects = true;
    if let Some(watcher) = watcher {
        options.race_layering = Some(
            watcher
                .replay_layering(
                    &replay.header.race_mods,
                    &replay.header.active_mods,
                    options.network,
                )
                .expect("the watcher has the mods"),
        );
    }
    run(replay, &options)
}

/// [`resimulate`]'s run, from options already made.
fn run(replay: &Replay, options: &oag_raceplay::Options) -> (Box<Race>, Result<u64, Desync>) {
    let loaded = oag_raceplay::load_sim(options).expect("loads");
    let view = oag_raceplay::ViewSetup::headless_on(options, &loaded.circuit);
    let mut race = Box::new(
        oag_raceplay::replay::start_recorded(loaded.setup, view, loaded.modules, &replay.header)
            .expect("starts"),
    );
    let initial = race.core.sim.state_hash();
    let agreed = Verifier::run(replay, initial, |events, inputs| {
        for event in events {
            race.core.sim.apply_event(event).expect("applies");
        }
        race.tick(inputs);
        race.core.sim.drain_cues();
        race.core.sim.state_hash()
    });
    (race, agreed)
}

/// The load the LAN host's thread makes (`oag_net::race::load_with`) mounts what the params
/// list, and the path with no mods of its own (`oag-server`, the lobby's referee) refuses them.
fn the_host_thread_loads_the_listed_mods_and_a_server_refuses_them(host_mods: &Mods, source: &str) {
    let config = hosting(host_mods, source, 0);
    let (race, _) = oag_net::race::load_with(&config.params, source, config.mount)
        .expect("the host thread's load");
    assert_eq!(four(&race), [0.2, 5.0, 0.6, 2.5]);
    let refused = oag_net::race::load(&config.params, source)
        .map(|_| ())
        .expect_err("holds no mods")
        .to_string();
    assert!(refused.contains("(oag.rebalance)"), "{refused}");
}

#[test]
#[ignore = "needs a disc image"]
fn a_joiner_without_the_hosts_mod_is_told_its_name() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let Some(base) = rebalance_base("lacks") else {
        return;
    };
    let none = oag_testdata::scratch::dir("race-mod-join-none");
    let source = image.display().to_string();
    let host_mods = mods(&base, true);
    let joiner_mods = mods(&none, false);

    let discovery = free_udp_port();
    let (hosted, own) =
        Hosted::spawn(hosting(&host_mods, &source, discovery)).expect("hosts the race");
    let mut host_pending =
        Pending::new(Box::new(own), "ada", "", "", true, "host", None).at(Venue::Lan);
    let mut browser = Browser::on(discovery).expect("browser");
    let advert = found(&mut browser).advert;

    // The LAN list: the row cannot be joined, and its line names the mod.
    let facts = joiner_mods.race_facts(TITLE, &Default::default());
    let local = Local {
        family: "",
        protocol: oag_net::wire::PROTOCOL,
        build: oag_net::BUILD_VERSION,
        title: TITLE,
        platform: "PSP",
        content: facts.content(),
        installed: &facts.installed,
    };
    assert_eq!(compat(&local, &advert), Compat::OtherContent);
    // The row can still be chosen: the host may send what is missing.
    assert!(oag_game::lan_list::fetchable(&local, &advert));
    let lacked = lacking(&advert.mods, &facts.installed);
    let strings = StringTable::from_xml("<Strings/>");
    let line = oag_game::lan_list::reason(Compat::OtherContent, &lacked, &strings).unwrap();
    assert_eq!(line, "YOU LACK THE MOD: REBALANCE (OAG.REBALANCE)");

    // A joiner that connects anyway (`--connect`) is refused by name at the welcome.
    let link = oag_net::wt::connect(&format!("127.0.0.1:{}", hosted.port()), advert.hash)
        .expect("connects");
    let mut pending =
        Pending::new(Box::new(link), "bob", "", "", true, "joiner", None).at(Venue::Lan);
    let until = Instant::now() + Duration::from_secs(20);
    while hosted.status().names.len() < 2 {
        let _ = host_pending.poll();
        let _ = pending.poll();
        assert!(Instant::now() < until, "both in the lobby");
        std::thread::sleep(Duration::from_millis(5));
    }
    hosted.start();
    let joiner = welcome(&mut pending, Instant::now() + Duration::from_secs(180));
    let why = joiner
        .race_options(
            oag_raceplay::Options::default(),
            &joiner_mods,
            &Default::default(),
        )
        .expect_err("refused")
        .to_string();
    assert!(why.contains("(oag.rebalance)"), "{why}");
}

/// Asks the host for what `joiner_mods` cannot mount and takes it, as the JOIN GAME screen
/// does once the player has said yes.
pub(crate) fn take_the_hosts_mods(
    hosted: &Hosted,
    advert: &oag_net::discovery::Advert,
    joiner_mods: &Mods,
) -> (oag_net::wt::WtLink, Vec<oag_mod::Mod>) {
    let facts = joiner_mods.race_facts(TITLE, &Default::default());
    let wanted = lacking(&advert.mods, &facts.installed).wanted();
    assert_eq!(
        wanted.len(),
        1,
        "it has none of the host's mods as they are"
    );
    let mut link = oag_net::wt::connect(&format!("127.0.0.1:{}", hosted.port()), advert.hash)
        .expect("connects");
    let progress = Progress::default();
    let offers = ask(&mut link, &wanted, &progress).expect("offered");
    let got = receive(&mut link, &wanted, &offers, &progress).expect("received");
    (link, got)
}

/// The most ticks the race to one kill may take.
const WHOLE: u64 = 60 * 60 * 5;

/// Every file under `dir`, by path, with its bytes.
fn files_of(dir: &Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                found.push((path.clone(), std::fs::read(path).unwrap()));
            }
        }
    }
    found.sort();
    found
}

/// Another version of the host's `oag.rebalance` under `base`: another number and a LeachBeam
/// that drains more, so a race that mounted it would not be the host's.
fn other_version(base: &Path) {
    let manifest = base.join("rebalance/oag-mod.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let version = text
        .lines()
        .find(|line| line.starts_with("version = "))
        .expect("a version");
    let edited = text
        .replace(&format!("\n{version}\n"), "\nversion = \"0.9.0\"\n")
        .replace("damage = 0.2", "damage = 0.35");
    assert!(
        edited.contains("damage = 0.35"),
        "the manifest's patch moved"
    );
    std::fs::write(manifest, edited).unwrap();
}

/// A whole Eliminator with the host's `oag.rebalance` sent to a joiner whose own set is
/// `joiner_base`, on: refused without the transfer, raced with it, and the joiner's folder
/// left byte for byte as it was. Returns the joiner's recording rebuilt as `REPLAYS` would.
fn race_with_the_hosts_copy(joiner_base: &Path, expected_line: &str) {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let Some(base) = rebalance_base("share-host") else {
        return;
    };
    let source = image.display().to_string();
    let host_mods = mods(&base, true);
    let joiner_mods = mods(joiner_base, true);
    joiner_mods.for_loads().register();
    let before = files_of(joiner_base);

    let discovery = free_udp_port();
    let mut config = hosting(&host_mods, &source, discovery);
    // Three kills end it, so this is a whole race.
    config.params.eliminator_kill_target = 3;
    config.share = Some(Shelf::new(
        config.params.mods.clone(),
        host_mods.installed_race_mods(TITLE),
    ));
    let (hosted, own) = Hosted::spawn(config).expect("hosts the race");
    let mut host_pending =
        Pending::new(Box::new(own), "ada", "", "", true, "host", None).at(Venue::Lan);
    let mut browser = Browser::on(discovery).expect("browser");
    let advert = found(&mut browser).advert;

    let facts = joiner_mods.race_facts(TITLE, &Default::default());
    let lacked = lacking(&advert.mods, &facts.installed);
    let strings = StringTable::from_xml("<Strings/>");
    assert_eq!(
        oag_game::lan_list::missing_line(&lacked, &strings),
        expected_line.replace("{version}", &advert.mods[0].version)
    );
    assert!(
        joiner_mods.race_layering(TITLE, &advert.mods).is_err(),
        "refused without the transfer"
    );

    let (link, received) = take_the_hosts_mods(&hosted, &advert, &joiner_mods);
    assert_eq!(
        received
            .iter()
            .map(|m| m.manifest.id.as_str())
            .collect::<Vec<_>>(),
        [ID]
    );
    let mut joiner_pending = Pending::new(Box::new(link), "bob", "", "", true, "joiner", None)
        .at(Venue::Lan)
        .with_received(received);
    let until = Instant::now() + Duration::from_secs(20);
    while hosted.status().names.len() < 2 {
        let _ = host_pending.poll();
        let _ = joiner_pending.poll();
        assert!(Instant::now() < until, "both in the lobby");
        std::thread::sleep(Duration::from_millis(5));
    }
    hosted.start();
    let until = Instant::now() + Duration::from_secs(180);
    let host = welcome(&mut host_pending, until);
    let joiner = welcome(&mut joiner_pending, until);
    let mut host_race = load(&host, &host_mods, &source);
    let mut joiner_race = load(&joiner, &joiner_mods, &source);
    assert_eq!(four(&joiner_race), [0.2, 5.0, 0.6, 2.5], "the host's mod");
    assert_eq!(four(&host_race), [0.2, 5.0, 0.6, 2.5]);
    let mut header = oag_replay::Header::new(TITLE, TRACK, "eliminator", "VENOM", "", 0xEA7);
    header.options = joiner.replay_options().expect("the room's options");
    joiner_race.start_recording(header);
    while !(host.poll_start().expect("host") & joiner.poll_start().expect("joiner")) {
        assert!(Instant::now() < until, "both start");
        std::thread::sleep(Duration::from_millis(5));
    }
    let dt = Duration::from_secs_f64(1.0 / 60.0);
    let mut due = Instant::now();
    while host.over().is_none() || joiner.over().is_none() {
        assert!(
            host_race.core.sim.world.tick < WHOLE,
            "no winner in {WHOLE} ticks"
        );
        due += dt;
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
        host.step(&mut host_race, InputSnapshot::default());
        joiner.step(&mut joiner_race, InputSnapshot::default());
    }
    // A reload of this race, in this process, still has the received mod.
    let reloaded = joiner
        .race_options(
            oag_raceplay::Options::default(),
            &joiner_mods,
            &Default::default(),
        )
        .expect("the connection still holds what it was sent");
    assert!(reloaded.race_layering.is_some());
    eprintln!(
        "the race ran {} ticks, {:?}",
        host_race.core.sim.world.tick,
        joiner.over()
    );
    for (who, net) in [("host", &host), ("joiner", &joiner)] {
        let (ok, bad) = net.hashes();
        assert_eq!(bad, 0, "{who}");
        assert!(
            u64::from(ok) > host_race.core.sim.world.tick * 3 / 4,
            "{who}: only {ok} compared"
        );
    }

    // The received mod is gone with the race, so the joiner's recording does not rebuild here
    // and says which mod it needs.
    let recorded = joiner_race.recorded().expect("the race was recorded");
    let read = Replay::from_bytes(&recorded.to_bytes()).expect("reads back");
    assert!(
        read.pose_track.as_ref().is_some_and(|t| t.last_tick() > 0),
        "a joined race's recording has poses, for POSE VIEW"
    );
    let header = &read.header;
    let why = joiner_mods
        .replay_layering(&header.race_mods, &header.active_mods, true)
        .expect_err("the race's version is not installed")
        .to_string();
    assert!(why.contains("(oag.rebalance)"), "{why}");
    drop(joiner);

    // The joiner's copy was not touched, switched or mounted, and no search of the player's
    // folders sees the host's.
    assert_eq!(files_of(joiner_base), before);
    assert!(
        oag_source::layers::Layering::player()
            .enabled
            .iter()
            .all(|m| m.id != ID || m.version != advert.mods[0].version)
    );
    // Another race asks again: nothing was kept.
    let facts = joiner_mods.race_facts(TITLE, &Default::default());
    assert!(!lacking(&advert.mods, &facts.installed).is_empty());
}

#[test]
#[ignore = "needs a disc image"]
fn a_joiner_without_the_hosts_mod_takes_it_and_races_to_the_end_with_the_hosts_values() {
    let none = oag_testdata::scratch::dir("race-mod-join-share-none");
    race_with_the_hosts_copy(&none, "YOU LACK THE MOD: REBALANCE (OAG.REBALANCE)");
}

#[test]
#[ignore = "needs a disc image"]
fn a_joiner_with_another_version_takes_the_hosts_for_one_race_and_keeps_its_own() {
    let Some(base) = rebalance_base("share-other") else {
        return;
    };
    other_version(&base);
    race_with_the_hosts_copy(
        &base,
        "YOU HAVE ANOTHER VERSION OF: REBALANCE (OAG.REBALANCE) {version}",
    );
}
