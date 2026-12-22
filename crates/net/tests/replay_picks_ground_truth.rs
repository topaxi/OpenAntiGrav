//! A joiner's replay of a one-title network race shows every seat's team and skin and follows
//! the joiner.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use oag_net::client::Client;
use oag_net::host::Host;
use oag_net::link::{Link, Loopback};

use crate::loopback::{Pace, Pilot, drive};
use crate::net_ground_truth::params;

/// A hash of the texels of every texture each slot's hull binds.
fn paint(loaded: &oag_raceplay::Loaded) -> Vec<u64> {
    loaded
        .liveries
        .iter()
        .map(|livery| {
            let mut hasher = DefaultHasher::new();
            for texture in livery.hull.textures.iter().flatten() {
                texture.to_rgba().expect("decodes").hash(&mut hasher);
            }
            hasher.finish()
        })
        .collect()
}

#[test]
#[ignore = "needs a disc image"]
fn a_joiners_replay_wears_every_seats_pick_and_follows_the_joiner() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let source = image.display().to_string();
    let mut params = params();
    params.track = String::new();
    params.teams = vec!["Feisar".into(), "Qirex".into()];
    params.liveries = vec!["livery2".into(), "livery3".into()];
    let (race, title) = oag_net::race::load(&params, &source).expect("loads");
    params.title = title.to_string();
    let mut host = Host::new(race, params.clone());
    let races: Vec<_> = (0..2)
        .map(|_| oag_net::race::load(&params, &source).expect("loads").0)
        .collect();
    let mut clients: Vec<_> = races
        .into_iter()
        .map(|race| {
            let (server_end, client_end) = Loopback::pair();
            host.join(Box::new(server_end));
            let client = Client::connect(Box::new(client_end) as Box<dyn Link>, "bot");
            let mut header = oag_replay::Header::new(
                &params.title,
                &params.track,
                &params.mode,
                &params.class,
                "",
                params.seed,
            );
            header.options = oag_net::race::replay_options(&params).expect("options");
            let pilot: Pilot = Box::new(move |client, race| {
                if race.recorded_ticks().is_none() {
                    race.start_recording(header.clone());
                }
                client.bot_input(race)
            });
            (client, race, pilot)
        })
        .collect();
    drive(&mut host, &mut clients, 600, &Pace::Virtual(Default::default(), std::time::Duration::from_micros(16_667)));
    let joiner = &clients[1].1;
    let replay = joiner.recorded().expect("records");
    let lived = paint(&oag_raceplay::load(&oag_net::race::options(&params, &source).unwrap()).unwrap());
    let recorded = oag_raceplay::replay::load_recorded(&replay.header, &source).expect("loads");
    println!("header seat {} setup {:?}", replay.header.seat, replay.header.setup);
    println!("live paint {lived:x?}\nreplay paint {:x?}", paint(&recorded));
    let rebuilt = oag_raceplay::replay::rebuild(&replay.header, &source).expect("rebuilds");
    println!(
        "live teams {:?} seat {}\nreplay teams {:?} seat {}",
        joiner.core.slot_teams(),
        joiner.core.player_slot(),
        rebuilt.core.slot_teams(),
        rebuilt.core.player_slot()
    );
    println!(
        "initial hash {:x} rebuilt {:x}",
        replay.initial_hash,
        rebuilt.core.sim.state_hash()
    );
    let mut again = rebuilt;
    let found = oag_replay::Verifier::run(&replay, again.core.sim.state_hash(), |_, inputs| {
        again.tick_sim_only(inputs);
        again.core.sim.state_hash()
    });
    println!("verify {found:?} of {}", replay.ticks());
    assert_eq!(paint(&recorded), lived, "a seat does not wear its pick");
    assert_eq!(rebuilt_teams(&again), joiner.core.slot_teams());
    assert_eq!(again.core.player_slot(), 1, "the replay follows the joiner");
}

fn rebuilt_teams(race: &oag_raceplay::Race) -> &[String] {
    race.core.slot_teams()
}
