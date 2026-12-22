use super::MOST_UNHEARD_TICKS;
use crate::{Race, SimSetup, ViewSetup};
use oag_gameplay::PlayerInputs;
use oag_replay::Header;

fn race() -> Box<Race> {
    let setup = SimSetup::headless(oag_race::Mode::SingleRace, 7);
    let modules = crate::extensions::Prepared::default();
    Box::new(Race::start(setup, ViewSetup::headless(), modules))
}

/// A client and, in step with it, a server whose copy is the client's own.
struct Pair {
    client: Box<Race>,
    server: Box<Race>,
}

impl Pair {
    /// Runs `ticks` unheard, the server's hash being the client's own or (`apart`) another's.
    fn run(&mut self, ticks: u32, apart: bool) {
        let none = PlayerInputs::none();
        for _ in 0..ticks {
            self.server.tick_sim_only(&none);
            let hash = self.server.core.sim.state_hash() ^ u64::from(apart);
            self.client.tick_adopting(&none, None, hash).unwrap();
        }
    }
}

/// A client that drops out and rejoins runs the ticks between on its own copy. A copy that is
/// not the server's stops recording there; the server's own copy goes on, since what it ran is
/// the race.
#[test]
fn a_recording_ends_where_its_copy_ran_apart_too_long() {
    let mut pair = Pair {
        client: race(),
        server: race(),
    };
    pair.client
        .start_recording(Header::new("t", "c", "single_race", "venom", "f", 7));
    pair.run(100, false);
    assert_eq!(pair.client.recorded().unwrap().ticks(), 100);
    // A short stretch unheard is a lossy link's, and the recording goes on after it.
    pair.run(MOST_UNHEARD_TICKS, true);
    pair.run(1, false);
    assert!(!pair.client.recording_cut());
    let held = 101 + u64::from(MOST_UNHEARD_TICKS);
    pair.run(MOST_UNHEARD_TICKS + 1, true);
    assert!(pair.client.recording_cut());
    pair.run(100, false);
    let file = pair.client.recorded().unwrap();
    assert_eq!(
        file.ticks(),
        held,
        "it ends where it last stood with the server"
    );
    assert!(file.states.is_empty());
}
