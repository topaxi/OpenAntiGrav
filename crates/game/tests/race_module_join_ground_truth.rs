//! A LAN race whose host has a mod that runs code on: the host's thread, the host's own seat, a
//! joiner with the mod installed and off, and one that has no copy and is sent the host's all
//! run the module, and every confirmed tick's hash agrees
//! (`docs/architecture/adr/0121-a-network-race-runs-its-mods-code-and-online-play-leaves-it-out.md`).
//!
//! The mod is the example Gusts under a name of its own place: it takes thrust from every craft
//! at random moments out of the module's own random stream, so a machine that ran it
//! differently, or not at all, would fly every craft otherwise.
#![cfg(feature = "extensions")]

use std::path::Path;
use std::time::{Duration, Instant};

use oag_game::mods::Mods;
use oag_game::mods::build_limits::BuildLimits;
use oag_game::net_play::{NetPlay, Pending};
use oag_game::settings;
use oag_gameplay::InputSnapshot;
use oag_net::discovery::Browser;
use oag_net::lan::{Config, Hosted};
use oag_net::mod_share::Shelf;
use oag_net::venue::Venue;
use oag_raceplay::Race;

use super::race_mod_join_ground_truth::{
    IMAGE, TITLE, found, free_udp_port, hosting, load, take_the_hosts_mods, welcome,
};

const ID: &str = "oag.gusts";
/// 20 s: ten rolls of every craft.
const TICKS: u64 = 1_200;

/// A mods folder that holds the example Gusts and nothing else. Not the examples folder itself,
/// whose mods no network race lists.
fn gusts_base(tag: &str) -> Option<oag_testdata::scratch::TempDir> {
    let manifest = oag_testdata::exact("assets/mods/examples/gusts/oag-mod.toml")?;
    let from = manifest.parent().expect("a folder");
    let dir = oag_testdata::scratch::dir(&format!("race-module-join-{tag}"));
    std::fs::create_dir_all(dir.join("gusts/ext")).unwrap();
    for file in ["oag-mod.toml", "ext/gusts.wasm"] {
        std::fs::copy(from.join(file), dir.join("gusts").join(file)).unwrap();
    }
    Some(dir)
}

/// The mods under `base`, Gusts (which ships off) on when `on`.
fn mods(base: &Path, on: bool) -> Mods {
    let mut switches = settings::Mods::default();
    if on {
        switches.enabled.insert(ID.to_string());
    }
    Mods::load_from(&[base.to_path_buf()], &switches).unwrap()
}

fn hosting_gusts(host_mods: &Mods, source: &str, discovery: u16) -> Config {
    let mut config = hosting(host_mods, source, discovery);
    config.params.mode = "single_race".to_string();
    config.params.eliminator_kill_target = 0;
    config.share = Some(Shelf::new(
        config.params.mods.clone(),
        host_mods.installed_race_mods(TITLE),
    ));
    config
}

/// The modules `race` runs, each with whether it has run and whether it faulted.
fn modules(race: &Race) -> Vec<(String, bool, bool)> {
    race.core
        .sim
        .extension_reports()
        .into_iter()
        .map(|r| (r.mod_id, r.fuel_used > 0, r.faulted.is_some()))
        .collect()
}

#[test]
#[ignore = "needs a disc image and the example mods"]
fn the_hosts_module_runs_on_every_machine_of_a_lan_race_the_one_it_was_sent_to_included() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let Some(base) = gusts_base("installed") else {
        return;
    };
    let nothing = oag_testdata::scratch::dir("race-module-join-none");
    let source = image.display().to_string();
    let host_mods = mods(&base, true);
    let off_mods = mods(&base, false);
    let no_mods = mods(&nothing, false);
    assert!(off_mods.is_disabled(ID), "the second has it off");

    let discovery = free_udp_port();
    let (hosted, own) =
        Hosted::spawn(hosting_gusts(&host_mods, &source, discovery)).expect("hosts the race");
    let mut browser = Browser::on(discovery).expect("browser");
    let advert = found(&mut browser).advert;
    assert_eq!(advert.mods.len(), 1);

    let mut host = Pending::new(Box::new(own), "ada", "", "", true, "host", None).at(Venue::Lan);
    let until = Instant::now() + Duration::from_secs(30);
    let mut seated = |hosted: &Hosted, pending: &mut [&mut Pending], names: usize| {
        while hosted.status().names.len() < names {
            for p in pending.iter_mut() {
                let _ = p.poll();
            }
            assert!(Instant::now() < until, "{names} in the lobby");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let link = oag_net::wt::connect(&format!("127.0.0.1:{}", hosted.port()), advert.hash)
        .expect("connects");
    let mut off = Pending::new(Box::new(link), "bob", "", "", true, "off", None).at(Venue::Lan);
    seated(&hosted, &mut [&mut host, &mut off], 2);
    let (link, received) = take_the_hosts_mods(&hosted, &advert, &no_mods);
    let mut sent = Pending::new(Box::new(link), "cyd", "", "", true, "sent", None)
        .at(Venue::Lan)
        .with_received(received);
    seated(&hosted, &mut [&mut host, &mut off, &mut sent], 3);
    hosted.start();

    let until = Instant::now() + Duration::from_secs(180);
    let mut machines: Vec<(&str, NetPlay, &Mods)> = vec![
        ("host", welcome(&mut host, until), &host_mods),
        ("off", welcome(&mut off, until), &off_mods),
        ("sent", welcome(&mut sent, until), &no_mods),
    ];
    let mut races: Vec<Box<Race>> = machines
        .iter()
        .map(|(_, net, mods)| load(net, mods, &source))
        .collect();
    for (race, (who, ..)) in races.iter().zip(&machines) {
        assert_eq!(
            modules(race),
            [(ID.to_string(), false, false)],
            "{who}: mounted, not run yet"
        );
    }
    while !machines
        .iter_mut()
        .map(|(_, net, _)| net.poll_start().expect("starts"))
        .fold(true, |all, up| all & up)
    {
        assert!(Instant::now() < until, "all start");
        std::thread::sleep(Duration::from_millis(5));
    }
    let dt = Duration::from_secs_f64(1.0 / 60.0);
    let mut due = Instant::now();
    while races[0].core.sim.world.tick < TICKS {
        assert!(
            machines.iter().all(|(_, net, _)| net.over().is_none()),
            "the race ended early"
        );
        due += dt;
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
        for ((_, net, _), race) in machines.iter().zip(&mut races) {
            net.step(race, InputSnapshot::default());
        }
    }
    for ((who, net, _), race) in machines.iter().zip(&races) {
        let (ok, bad) = net.hashes();
        eprintln!("{who}: hash ok {ok} bad {bad}, {:?}", modules(race));
        assert_eq!(bad, 0, "{who}");
        assert!(u64::from(ok) > TICKS * 3 / 4, "{who}: only {ok} compared");
        assert_eq!(modules(race), [(ID.to_string(), true, false)], "{who}");
        assert!(
            race.core
                .sim
                .extension_state(0)
                .is_some_and(|blob| blob.iter().any(|&b| b != 0)),
            "{who}: the module's state moved"
        );
    }
    assert!(
        mods(&nothing, false)
            .race_facts(TITLE, &Default::default())
            .installed
            .is_empty()
    );
}

/// The same room joined as an online race mounts no module, and a build without the module host
/// is told by name that it cannot run the host's.
#[test]
#[ignore = "needs a disc image and the example mods"]
fn a_race_that_came_from_a_lobby_mounts_no_module_and_a_build_without_the_host_is_refused() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let Some(base) = gusts_base("online") else {
        return;
    };
    let source = image.display().to_string();
    let host_mods = mods(&base, true);
    let (hosted, own) =
        Hosted::spawn(hosting_gusts(&host_mods, &source, free_udp_port())).expect("hosts");
    let until = Instant::now() + Duration::from_secs(60);
    let mut pending = Pending::new(Box::new(own), "ada", "", "", true, "host", None);
    hosted.start();
    let online = welcome(&mut pending, until);
    let options = |net: &NetPlay, mods: &Mods| {
        net.race_options(oag_raceplay::Options::default(), mods, &Default::default())
    };
    let mounted = options(&online, &host_mods).expect("the race's options");
    assert!(
        mounted.find_extensions.is_none(),
        "a connection nobody calls a LAN one runs no code"
    );
    drop(online);

    let (hosted, own) =
        Hosted::spawn(hosting_gusts(&host_mods, &source, free_udp_port())).expect("hosts");
    let mut pending = Pending::new(Box::new(own), "ada", "", "", true, "host", None).at(Venue::Lan);
    hosted.start();
    let lan = welcome(&mut pending, until);
    let found = options(&lan, &host_mods)
        .expect("the race's options")
        .find_extensions
        .expect("a LAN race runs the module");
    let sources = (found.0)().expect("the sources");
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].mod_id, ID);

    let without = mods(&base, true).with_limits(BuildLimits {
        one_disc: false,
        extensions: false,
    });
    let refused = options(&lan, &without)
        .expect_err("this build cannot run it")
        .to_string();
    assert!(refused.contains("cannot run mod code"), "{refused}");
    assert!(refused.contains("Gusts (oag.gusts)"), "{refused}");
    let facts = without.lan_facts(TITLE, &Default::default());
    assert!(facts.mods.is_empty(), "nor does it list one it would host");
    assert_eq!(facts.cannot_run.len(), 1);
}
