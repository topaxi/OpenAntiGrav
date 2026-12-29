//! A network race on a track file with classed weapon pads (`docs/formats/track-file.md`, "Pads
//! per race mode"): a server and two clients in one process, each loading the file for itself, stay
//! on the server's state while the pads hand out weapons. A network room offers no track file, so
//! the two sides load it here as the game's race loader would.
//!
//! **`#[ignore]`d and never run in CI**: it needs a disc image (ADR-0006).

use oag_net::client::Client;
use oag_net::host::Host;
use oag_net::link::{Clock, Conditions, Link, Loopback, Shim};
use oag_net::wire::RaceParams;
use oag_raceplay::{Race, ViewSetup};
use oag_vex::pads::{PadClass, PadSet, PadVolume};

use crate::loopback::{Pace, Pilot, drive_observed, params};

const IMAGE: &str = "pulse-psp-eu.chd";

/// The oval with an offensive and a defensive pad across the road a few line points past the grid,
/// so the whole field crosses them.
fn circuit() -> oag_trackfile::Track {
    let mut track = oag_trackfile::fixture::oval();
    let grid = oag_core::math::Vec3::from(track.start.position);
    let line = &track.ai.paths[0].points;
    let away = |at: usize| oag_core::math::Vec3::from(line[at].pos).distance(grid);
    let nearest = (0..line.len())
        .min_by(|&a, &b| away(a).total_cmp(&away(b)))
        .expect("a line");
    let template = track.weapon_pads[0];
    track.weapon_pads = [(3, PadClass::Offensive), (9, PadClass::Defensive)]
        .map(|(ahead, class)| {
            let mut to_world = [0.0; 16];
            for axis in 0..4 {
                to_world[axis * 5] = 1.0;
            }
            to_world[12..15].copy_from_slice(&line[(nearest + ahead) % line.len()].pos);
            PadVolume {
                to_world,
                min: [-30.0, -10.0, -4.0],
                max: [30.0, 10.0, 4.0],
                set: PadSet {
                    class,
                    elimination: false,
                },
                ..template
            }
        })
        .to_vec();
    track
}

fn race(params: &RaceParams, source: &str, manifest: &std::path::Path) -> Box<Race> {
    let mut options = oag_net::race::options(params, source).expect("options");
    options.track = None;
    options.foreign_track = Some(manifest.to_path_buf());
    let loaded = oag_raceplay::load_sim(&options).expect("loads");
    assert_eq!(
        loaded.setup.weapon_pad_sets,
        Some(oag_title::weapon_pad::WeaponPadSets::AUTHORED)
    );
    let view = ViewSetup::headless_on(&options, &loaded.circuit);
    let mut race = Box::new(Race::start(loaded.setup, view, loaded.modules));
    oag_net::race::prepare(&mut race, params).expect("prepares");
    race
}

#[test]
#[ignore = "needs a disc image"]
fn a_network_race_agrees_on_what_classed_pads_hand_out() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let dir = oag_testdata::scratch::dir("net-pad-classes");
    let manifest = dir.child("t.track.toml");
    oag_trackfile::write(&circuit(), &manifest).expect("writable");

    let mut params = params(2);
    params.class = "VENOM".into();
    params.opponents = true;
    params.weapons = true;
    let clock = Clock::default();
    let mut host = Host::new(race(&params, &source, &manifest), params.clone());
    let mut clients: Vec<_> = (0..2u32)
        .map(|n| {
            let raced = race(&params, &source, &manifest);
            let (server_end, client_end) = Loopback::pair();
            host.join(Box::new(server_end));
            let link: Box<dyn Link> = Box::new(Shim::with_clock(
                client_end,
                Conditions {
                    one_way: web_time::Duration::from_millis(50),
                    ..Conditions::default()
                },
                clock.clone(),
            ));
            let mut client = Client::connect(link, &format!("bot {n}"));
            client.set_weapon_trigger(true);
            let pilot: Pilot = Box::new(|client, race| client.bot_input(race));
            (client, raced, pilot)
        })
        .collect();
    let mut held = std::collections::BTreeSet::new();
    let totals = drive_observed(
        &mut host,
        &mut clients,
        1500,
        &Pace::Virtual(clock, std::time::Duration::from_micros(16_667)),
        |host| {
            let ships = &host.race().core.sim.world.ships;
            held.extend(ships.iter().filter_map(|ship| ship.pickup.weapon));
        },
    );
    assert!(held.len() > 3, "the pads handed out {held:?}");
    for (n, total) in totals.iter().enumerate() {
        assert_eq!(total.hash_mismatches, 0, "client {n}: {total:?}");
        assert!(total.hash_matches > 1000, "client {n}: {total:?}");
    }
}
