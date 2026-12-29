//! The control point a craft's cage search starts from changes how long it takes and nothing
//! else: over a lap of the whole field, and through jumps no race makes.

use std::cell::Cell;

use super::*;
use oag_core::rng::Rng;
use oag_gameplay::PlayerInputs;
use oag_gameplay::cage::{CageTrack, ControlPoint};
use oag_vex::track::{AiTrack, CAGE_VERSION, Path};

/// What a race is told instead of the control point under a craft, by the tick.
type Instead = fn(u64) -> Option<ControlPoint>;

thread_local! {
    /// Set for the race ticking on this thread; `None` leaves it its own.
    pub(crate) static INSTEAD: Cell<Option<Instead>> = const { Cell::new(None) };
}

/// The countdown and a lap of Venom.
const TICKS: usize = 4_000;
/// How long the three races of [`same_hashes`] go on.
const HASHED: usize = 2_000;

enum Circuit {
    /// The circuit whose location holds this, on this image.
    Disc(&'static str, &'static str),
    /// This entry of 2048.
    Vita(&'static str),
    /// A track file of ours, on Pulse.
    Own(&'static str),
}

/// A race of the whole field, one craft a slot.
fn start(circuit: &Circuit) -> Option<Race> {
    let mut options = crate::Options {
        class: "VENOM".to_string(),
        mode: Mode::SingleRace,
        no_effects: true,
        opponents: true,
        seed: Some(1),
        ..crate::Options::default()
    };
    let image = match circuit {
        Circuit::Disc(image, _) => oag_testdata::image(image)?,
        Circuit::Vita(_) => oag_testdata::exact("data/extracted/vita/PCSF00007")?,
        Circuit::Own(_) => oag_testdata::image("data/images/pulse-psp-eu.chd")?,
    };
    options.source = image.display().to_string();
    match circuit {
        Circuit::Disc(name, location) => {
            options.track = Some(entry(&options.source, name.contains("pure-"), location));
        }
        Circuit::Vita(entry) => options.track = Some((*entry).to_string()),
        Circuit::Own(file) => {
            let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/mods/examples")
                .join(file);
            if !file.exists() {
                println!("skipping: the submodule assets/mods/examples is not checked out");
                return None;
            }
            options.foreign_track = Some(file);
        }
    }
    let loaded = crate::load_sim(&options).expect("loading the race");
    let race = Race::start(loaded.setup, ViewSetup::headless(), loaded.modules);
    assert!(race.core.sim.world.ship_count >= 8, "a full field");
    Some(race)
}

fn entry(source: &str, pure: bool, location: &str) -> String {
    let xml = if pure {
        let mut archives = oag_pure::open(source).expect("Pure opens");
        let blob = archives
            .read_name(oag_pure::names::GAME_PLUGIN_DEFINITION)
            .expect("the game plugin definition");
        oag_tables::fexml::text(&blob).expect("its XML").to_string()
    } else {
        let mut archives = oag_pulse::open(source).expect("Pulse opens");
        let blob = archives
            .read_name(oag_pulse::names::GAME_PLUGIN_DEFINITION)
            .expect("the game plugin definition");
        oag_tables::fexml::expand(&blob).expect("expanding it")
    };
    let tracks = crate::catalogue::tracks(&xml);
    tracks
        .iter()
        .find(|track| track.location.ends_with(location))
        .unwrap_or_else(|| {
            let all: Vec<_> = tracks.iter().map(|t| &t.location).collect();
            panic!("no {location} in {all:?}")
        })
        .entry_name()
}

/// The circuit's own cage, or one round its control points where the title runs none.
fn cage(sim: &RaceSim) -> CageTrack {
    if let Some(cage) = sim.spline.cage() {
        return cage.clone();
    }
    let paths = (0..)
        .map(|path| (path, sim.spline.control_count(path)))
        .take_while(|&(_, count)| count > 0)
        .map(|(path, count)| Path {
            points: (0..count)
                .filter_map(|point| sim.spline.control(path, point).cloned())
                .collect(),
            max_spacing: 0.0,
            entry: None,
            exit: None,
        })
        .collect();
    let track = AiTrack {
        version: CAGE_VERSION,
        paths,
        junctions: Vec::new(),
    };
    CageTrack::new(&track, true).expect("a cage")
}

/// Every craft of every tick, and places it is thrown to: over another craft, on another
/// level, and anywhere on the circuit, each searched from where the craft was.
fn same_places(circuit: &Circuit) {
    let Some(mut race) = start(circuit) else {
        return;
    };
    let cage = cage(&race.core.sim);
    let mut rng = Rng::new(3);
    let samples = race.core.sim.spline.len() as u32;
    let (mut seen, mut another_path) = (0usize, 0usize);
    for _ in 0..TICKS {
        race.tick(&PlayerInputs::none());
        let sim = &race.core.sim;
        let at: Vec<Vec3> = (0..8)
            .map(|slot| sim.world.ships[slot].physics.body.position)
            .collect();
        for slot in 0..8 {
            let index = sim.world.ships[slot].driver.index as usize;
            let own = if slot == 0 {
                sim.spline.nearest(at[0]).map(|(index, _, _)| index)
            } else {
                sim.sample_index_for(slot, index)
            };
            let own = sim.control_near(own);
            let thrown = rng.below(samples) as usize;
            let thrown = sim.spline.position(thrown).expect("a sample");
            let level = Vec3::Y * (rng.next_f32() * 400.0 - 200.0);
            let other = at[(slot + 1 + rng.below(7) as usize) % 8];
            for (place, near) in [
                (at[slot], own),
                (at[slot] + level, own),
                (other, own),
                (thrown, own),
                (thrown + level, own),
                (
                    at[slot],
                    sim.control_near(Some(rng.below(samples) as usize)),
                ),
            ] {
                let plain = cage.locate(place);
                assert_eq!(
                    cage.locate_from(place, near),
                    plain,
                    "{place} from {near:?}"
                );
                seen += 1;
                let landed = sim.spline.nearest(place).map(|(index, _, _)| index);
                let landed = sim.control_near(landed);
                another_path += usize::from(landed.map(|c| c.path) != near.map(|c| c.path));
            }
        }
    }
    assert_eq!(seen, TICKS * 8 * 6);
    let paths = (0..).take_while(|&p| race.core.sim.spline.control_count(p) > 0);
    if paths.count() > 1 {
        assert!(another_path > 1_000, "{another_path} jumps between paths");
    }
}

/// Lifts one craft after another and throws it aside. Whether that put it outside the cage.
fn throw(race: &mut Race, tick: usize) -> bool {
    if tick < 300 || !tick.is_multiple_of(20) {
        return false;
    }
    let body = &mut race.core.sim.world.ships[tick / 20 % 8].physics.body;
    let aside = body.right() * if tick.is_multiple_of(40) { 1.0 } else { -1.0 };
    body.position += Vec3::Y * 12.0 + aside * 14.0;
    body.linear_velocity += aside * 120.0;
    let at = body.position;
    let cage = race.core.sim.spline.cage().expect("a caged circuit");
    cage.locate(at).is_some_and(|l| l.outside(at).is_some())
}

/// The race as it is, one told nothing and one told wrong, all with the same craft thrown at
/// the cage: the same state every tick.
fn same_hashes(circuit: &Circuit) {
    let nothing: Instead = |_| None;
    let wrong: Instead = |tick| {
        Some(ControlPoint {
            path: (tick % 4) as u16,
            point: (tick * 37 % 700) as usize,
        })
    };
    let mut races = Vec::new();
    for instead in [None, Some(nothing), Some(wrong)] {
        let Some(race) = start(circuit) else {
            return;
        };
        races.push((instead, race));
    }
    let mut outside = 0;
    for tick in 0..HASHED {
        let hashes: Vec<u64> = races
            .iter_mut()
            .map(|(instead, race)| {
                outside += usize::from(throw(race, tick));
                INSTEAD.set(*instead);
                race.tick(&PlayerInputs::none());
                INSTEAD.set(None);
                race.core.sim.state_hash()
            })
            .collect();
        assert_eq!(hashes[0], hashes[1], "told nothing, tick {tick}");
        assert_eq!(hashes[0], hashes[2], "told wrong, tick {tick}");
    }
    assert!(
        outside >= 3 * 8,
        "only {outside} throws in three races left the cage"
    );
}

const PULSE: &str = "data/images/pulse-psp-eu.chd";

macro_rules! circuits {
    ($check:ident: $($name:ident $circuit:expr,)*) => {$(
        #[test]
        #[ignore = "needs a disc image or the 2048 package"]
        fn $name() {
            $check(&$circuit);
        }
    )*};
}

circuits! { same_places:
    the_field_is_located_alike_on_pulse_03 Circuit::Disc(PULSE, "03_Track"),
    the_field_is_located_alike_on_pulse_07_with_its_fork Circuit::Disc(PULSE, "07_Track"),
    the_field_is_located_alike_on_pulse_16 Circuit::Disc(PULSE, "16_Track"),
    the_field_is_located_alike_on_pulse_05_with_its_fork Circuit::Disc(PULSE, "05_Track"),
    the_field_is_located_alike_on_pures_sol_2 Circuit::Disc("data/images/pure-psp-usa.chd", "Sol_2"),
    the_field_is_located_alike_on_2048s_subway
        Circuit::Vita(r"data\art\published\environments\subway\track.vex"),
    the_field_is_located_alike_on_our_circuit_with_a_pit_lane
        Circuit::Own("checkpoint-circuit/tracks/checkpoint-circuit.track.toml"),
}

circuits! { same_hashes:
    a_race_does_not_depend_on_what_it_is_told_on_pulse_03 Circuit::Disc(PULSE, "03_Track"),
    a_race_does_not_depend_on_what_it_is_told_on_pulse_07 Circuit::Disc(PULSE, "07_Track"),
    a_race_does_not_depend_on_what_it_is_told_on_pulse_16 Circuit::Disc(PULSE, "16_Track"),
    a_race_does_not_depend_on_what_it_is_told_on_pulse_05 Circuit::Disc(PULSE, "05_Track"),
}
