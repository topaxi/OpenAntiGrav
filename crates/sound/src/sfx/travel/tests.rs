use std::sync::Arc;

use oag_audio::Sound;

use super::super::{Limits, Loaded, copies};
use super::*;

const RADIUS: f32 = 600.0;

/// `~ROCKETTVL` as one looping waveform under `limits`.
fn banks(limits: Limits) -> Banks {
    let hum = Arc::new(Sound::new(vec![1_000; 4_000], 1, 48_000).expect("a sound"));
    let loaded = Loaded {
        waveforms: vec![(hum, true)],
        limits,
    };
    Banks {
        sounds: [(Cue::RocketTravel, loaded)].into_iter().collect(),
        ..Banks::default()
    }
}

/// The limit `Weapons_NGP.bnk` gives `~ROCKETTVL`: three copies, the oldest cut.
fn three() -> Limits {
    copies::one(78, 3, false, true)
}

struct Flight {
    mixer: Mixer,
    banks: Banks,
    voices: TravelVoices,
    reach: Reach,
}

impl Flight {
    fn new(limits: Limits) -> Self {
        Self {
            mixer: Mixer::new(48_000),
            banks: banks(limits),
            voices: TravelVoices::new(),
            reach: Reach::Radius(RADIUS),
        }
    }

    /// One tick with a rocket `at` units from the listener in each slot, and which slots sound.
    fn tick(&mut self, at: &[Option<f32>]) -> Vec<bool> {
        for (slot, at) in at.iter().enumerate() {
            self.voices.follow(
                slot,
                at.map(|x| Vec3::new(x, 0.0, 0.0)),
                &mut self.mixer,
                &self.banks,
                &mut Rng::new(1),
                &Listener::at_origin(),
                Cue::RocketTravel,
                self.reach,
            );
        }
        self.mixer.render_tick(60, &mut Vec::new());
        let sounds = |slot: &Slot| slot.voices.iter().any(|v| self.mixer.is_playing(v.id));
        self.voices.slots[..at.len()].iter().map(sounds).collect()
    }
}

/// A loop cut for a newer one stays cut: starting it again would cut the next oldest, round and
/// round, for as long as more rockets fly than may sound.
#[test]
fn the_fourth_rocket_takes_the_first_ones_loop_and_keeps_it() {
    let mut flight = Flight::new(three());
    let near = Some(10.0);
    assert_eq!(flight.tick(&[near, near, near]), [true; 3]);
    for _ in 0..30 {
        let sounding = flight.tick(&[near; 4]);
        assert_eq!(sounding, [false, true, true, true]);
    }
    // The slot's next rocket is a start of its own.
    flight.tick(&[None, near, near, None]);
    assert_eq!(
        flight.tick(&[near, near, near, None]),
        [true, true, true, false]
    );
}

#[test]
fn a_rocket_out_of_range_leaves_its_copy_to_one_that_is_heard() {
    let mut flight = Flight::new(three());
    let (near, far) = (Some(10.0), Some(RADIUS * 2.0));
    flight.tick(&[near, near, near]);
    let sounding = flight.tick(&[near, far, near, near]);
    assert_eq!(sounding, [true, false, true, true]);
    // Back in range it starts over, which cuts the oldest of the rest.
    let sounding = flight.tick(&[near, near, near, near]);
    assert_eq!(sounding, [false, true, true, true]);
}

#[test]
fn a_cue_with_no_limit_sounds_for_every_rocket() {
    let mut flight = Flight::new(Limits::default());
    assert_eq!(flight.tick(&[Some(10.0); 6]), [true; 6]);
    let far = [Some(10.0), Some(RADIUS * 2.0)];
    assert_eq!(flight.tick(&far), [true; 2], "held at no gain");
}

/// An authored range ends a loop at its outer distance, limited or not, and starts it over.
#[test]
fn a_loop_with_an_authored_range_ends_at_it_and_starts_over() {
    let mut flight = Flight::new(Limits::default());
    flight.reach = Reach::Authored(crate::sfx::Range::new(
        oag_title::EmitterRange {
            inner: 25.0,
            outer: 300.0,
        },
        1.0,
    ));
    assert_eq!(flight.tick(&[Some(299.0)]), [true]);
    assert_eq!(flight.tick(&[Some(300.0)]), [false]);
    assert_eq!(flight.tick(&[Some(100.0)]), [true], "back in range");
}

/// What the slots nobody looks at would have to say: a rocket that ends in one of the last
/// slots is stopped on that tick, and one that starts there is heard.
#[test]
fn a_tick_over_the_occupied_slots_starts_and_stops_every_one() {
    use oag_tables::weapons::Weapon;
    let mut flight = Flight::new(Limits::default());
    let mut projectiles = Projectiles::new();
    let mut tick = |projectiles: &Projectiles| {
        flight.voices.tick(
            &mut flight.mixer,
            &flight.banks,
            &mut Rng::new(1),
            &Listener::at_origin(),
            (projectiles, projectiles.occupied()),
            Cue::RocketTravel,
            flight.reach,
            |p| p.kind == Some(Weapon::Rocket),
            |p| Some(p.position),
        );
        flight.mixer.render_tick(60, &mut Vec::new());
        let sounds = |s: &Slot| s.voices.iter().any(|v| flight.mixer.is_playing(v.id));
        (flight.voices.slots.iter().enumerate())
            .filter_map(|(at, slot)| sounds(slot).then_some(at))
            .collect::<Vec<_>>()
    };
    projectiles.slots[3].kind = Some(Weapon::Rocket);
    projectiles.slots[126].kind = Some(Weapon::Rocket);
    projectiles.slots[40].kind = Some(Weapon::Mine);
    assert_eq!(tick(&projectiles), [3, 126]);
    projectiles.slots[126].kind = None;
    assert_eq!(tick(&projectiles), [3]);
    projectiles.slots[3].kind = Some(Weapon::Mine);
    projectiles.slots[40].kind = Some(Weapon::Rocket);
    assert_eq!(tick(&projectiles), [40]);
    projectiles.slots[40].kind = None;
    assert!(tick(&projectiles).is_empty());
}
