//! The attach loop per beam, driven through [`Audio::race_tick`] with an in-memory
//! bank, so dropping the wiring fails here as well as dropping the bookkeeping.

use std::sync::Arc;

use oag_audio::{Bus, Play, Sound, VoiceId};
use oag_core::math::Vec3;
use oag_weapons::projectile::leach_beam::{Beam, Kind, POOL_SIZE};

use super::super::{Banks, Cue, CueTables, Loaded, layers};
use crate::Audio;
use crate::sfx::RaceFrame;
use crate::tests::psp_boot_fixture;

fn sound(frames: usize) -> Arc<Sound> {
    Arc::new(Sound::new(vec![0; frames], 1, 44_100).expect("a sound"))
}

fn layer(sound: Arc<Sound>, looping: bool) -> layers::Layer {
    layers::Layer {
        sound,
        looping,
        delay: 0.0,
        angle: 0,
        rear: layers::RearPan::Front,
        bend: None,
        limits: Default::default(),
        handler: 0,
    }
}

/// `~LEACHATTACH` as Pulse draws it (a one-shot beside a loop), or with no loop,
/// the shape Omega's event authors. The one-shot is three ticks long.
fn banks(looping: bool) -> Banks {
    let mut voices = vec![layer(sound(2_000), false)];
    if looping {
        voices.push(layer(sound(100), true));
    }
    Banks {
        // `race_tick` returns early on banks with no sounds.
        sounds: [(
            Cue::LeachAttach,
            Loaded {
                waveforms: vec![(sound(100), looping)],
                limits: Default::default(),
            },
        )]
        .into_iter()
        .collect(),
        timelines: [(
            Cue::LeachAttach,
            vec![layers::Timeline {
                layers: voices,
                bends: Vec::new(),
                modulated: Vec::new(),
            }],
        )]
        .into_iter()
        .collect(),
        ..Default::default()
    }
}

fn beam(owner: u8, target: u8, age: f32) -> Beam {
    Beam {
        owner,
        target,
        kind: Kind::Locked,
        age,
        disconnected_at: None,
        first_drain: true,
        first_repair: true,
        damage: 0.0,
        repair: 0.0,
        range: 1_000.0,
        active_time: 100.0,
        energy_multiplier: 1.0,
        slow_ship_factor: 1.0,
        trip: None,
    }
}

struct Race {
    audio: Audio,
    banks: Banks,
    beams: [Option<Beam>; POOL_SIZE],
    craft: [Option<(Vec3, f32)>; oag_gameplay::MAX_SHIPS],
    /// What was sounding before any beam.
    idle: usize,
}

impl Race {
    fn new(looping: bool) -> Self {
        let (audio, ..) = psp_boot_fixture();
        let mut race = Self {
            audio,
            banks: banks(looping),
            beams: [None; POOL_SIZE],
            craft: std::array::from_fn(|slot| Some((Vec3::new(slot as f32, 0.0, 0.0), 0.0))),
            idle: 0,
        };
        race.tick();
        race.idle = race.sounding();
        race
    }

    /// One race tick and one tick of the mixer.
    fn tick(&mut self) {
        let emitters = Default::default();
        let announcer = Default::default();
        let class_announcer = Default::default();
        let craft = self.craft;
        self.audio.race_tick(RaceFrame {
            banks: &self.banks,
            emitters: &emitters,
            announcer: &announcer,
            class_announcer: &class_announcer,
            cues: Vec::new(),
            mod_sounds: Vec::new(),
            mod_loops: Vec::new(),
            announcements: Vec::new(),
            class_announcements: Vec::new(),
            listener: oag_audio::Listener::at_origin(),
            craft,
            mod_craft: craft,
            slot_teams: [None; oag_gameplay::MAX_SHIPS],
            player_slot: 0,
            local_seats: Default::default(),
            throttle: 0.0,
            thrusts: Default::default(),
            leans: Default::default(),
            zones: [0; oag_gameplay::MAX_SHIPS],
            reversing: false,
            ground_heights: [4.0; oag_gameplay::MAX_SHIPS],
            landing_cue: true,
            speed_class: None,
            internal_view: false,
            projectiles: &const { oag_weapons::projectile::Projectiles::new() },
            running: true,
            shielded: Default::default(),
            exploding: false,
            energy: 100.0,
            air_brakes: Default::default(),
            autopilot_active: false,
            thrust_gated: false,
            sight: oag_race::sight::State::Absent,
            quake_points: [None; 2],
            leach_beams: self.beams,
        });
        self.audio.tick();
    }

    /// Ticks past the one-shot, ageing the live beams.
    fn run(&mut self, ticks: usize) {
        for _ in 0..ticks {
            for beam in self.beams.iter_mut().flatten() {
                beam.age += 1.0 / 60.0;
            }
            self.tick();
        }
    }

    fn sounding(&self) -> usize {
        self.audio
            .output()
            .with_mixer(|mixer| mixer.active_voices())
    }

    fn held(&self, entry: usize) -> Option<VoiceId> {
        self.audio.sfx.as_ref().expect("a race").leach.entries[entry].held
    }

    fn alive(&self, id: VoiceId) -> bool {
        self.audio.output().with_mixer(|mixer| mixer.is_playing(id))
    }
}

#[test]
fn two_overlapping_beams_hold_two_loops_and_each_stops_with_its_own_beam() {
    let mut race = Race::new(true);
    race.beams[0] = Some(beam(0, 1, 0.0));
    race.run(10);
    assert_eq!(race.audio.leach_attach_voices(), 1);
    race.beams[1] = Some(beam(2, 3, 0.0));
    race.run(10);
    assert_eq!(race.audio.leach_attach_voices(), 2);
    let (first, second) = (race.held(0).expect("first"), race.held(1).expect("second"));
    assert_ne!(first, second);

    race.beams[0] = None;
    race.tick();
    assert!(!race.alive(first), "the loop outlived its beam");
    assert!(
        race.alive(second),
        "one beam ending stopped the other's loop"
    );
    assert_eq!(race.audio.leach_attach_voices(), 1);

    race.beams[1] = None;
    race.tick();
    assert!(!race.alive(second));
    assert_eq!(race.audio.leach_attach_voices(), 0);
    race.run(10);
    assert_eq!(race.sounding(), race.idle, "a voice outlived the last beam");
}

#[test]
fn a_beam_after_a_gap_starts_a_fresh_loop_with_its_one_shot() {
    let mut race = Race::new(true);
    race.beams[0] = Some(beam(0, 1, 0.0));
    race.run(10);
    let first = race.held(0).expect("first");
    race.beams[0] = None;
    race.run(5);
    assert_eq!(race.audio.leach_attach_voices(), 0);

    race.beams[0] = Some(beam(0, 1, 0.0));
    race.tick();
    let second = race.held(0).expect("second");
    assert_ne!(first, second);
    assert_eq!(race.sounding(), race.idle + 2, "the loop and the one-shot");
}

#[test]
fn a_beam_replacing_another_in_one_entry_starts_again_without_a_gap() {
    let mut race = Race::new(true);
    race.beams[0] = Some(beam(0, 1, 2.0));
    race.run(10);
    let first = race.held(0).expect("first");

    // Another pair.
    race.beams[0] = Some(beam(4, 5, 0.0));
    race.tick();
    let second = race.held(0).expect("second");
    assert!(!race.alive(first) && race.alive(second));
    assert_eq!(race.audio.leach_attach_voices(), 1);

    // The same pair, much younger.
    race.run(90);
    race.beams[0] = Some(beam(4, 5, 0.0));
    race.tick();
    let third = race.held(0).expect("third");
    assert!(!race.alive(second) && race.alive(third));

    // A few ticks younger is the same beam (a network correction).
    race.run(20);
    race.beams[0] = Some(beam(4, 5, race.beams[0].expect("a beam").age - 0.05));
    race.tick();
    assert_eq!(race.held(0), Some(third));
}

#[test]
fn an_unlocked_beam_holds_no_loop() {
    let mut race = Race::new(true);
    race.beams[0] = Some(Beam {
        kind: Kind::Unlocked,
        ..beam(0, 0, 0.0)
    });
    race.run(5);
    assert_eq!(race.audio.leach_attach_voices(), 0);
    assert_eq!(race.sounding(), race.idle);
}

#[test]
fn loopless_beams_each_play_once_and_are_not_restarted() {
    let mut race = Race::new(false);
    race.beams[0] = Some(beam(0, 1, 0.0));
    race.beams[1] = Some(beam(2, 3, 0.0));
    race.tick();
    assert_eq!(race.sounding(), race.idle + 2, "each beam plays its own");
    race.run(30);
    assert_eq!(race.sounding(), race.idle, "a loopless event was restarted");

    // A beam retiring does not re-arm the other's latch.
    race.beams[0] = None;
    race.run(10);
    assert_eq!(race.sounding(), race.idle);
    race.beams[0] = Some(beam(0, 1, 0.0));
    race.tick();
    assert_eq!(race.sounding(), race.idle + 1, "a new beam plays again");
}

#[test]
fn leaving_the_race_releases_every_loop() {
    let mut race = Race::new(true);
    race.beams[0] = Some(beam(0, 1, 0.0));
    race.beams[1] = Some(beam(2, 3, 0.0));
    race.tick();
    let held = [race.held(0).expect("first"), race.held(1).expect("second")];
    race.audio.stop_race_sfx();
    assert!(!held.iter().any(|&id| race.alive(id)));
}

#[test]
fn a_full_pool_gives_the_loop_the_first_free_slot_and_the_one_shot_fires_once() {
    let mut race = Race::new(true);
    // Leave one slot free, with sounds that outlast the test.
    let fill = sound(2);
    let held: Vec<VoiceId> = race.audio.output().with_mixer(|mixer| {
        std::iter::from_fn(|| mixer.play(Play::looping(Arc::clone(&fill), Bus::Sfx))).collect()
    });
    race.audio.output().with_mixer(|mixer| mixer.stop(held[0]));
    race.run(2);

    race.beams[0] = Some(beam(0, 1, 0.0));
    race.tick();
    assert_eq!(
        race.audio.leach_attach_voices(),
        1,
        "the loop is held at once"
    );

    // Free one more slot: nothing else is left to fire.
    let sounding = race.sounding();
    race.audio.output().with_mixer(|mixer| mixer.stop(held[1]));
    race.run(5);
    assert_eq!(
        race.sounding(),
        sounding - 1,
        "the one-shot was fired again"
    );
}

#[test]
fn the_loop_is_heard_from_where_the_title_puts_it() {
    use oag_audio::{Emitter, Listener};
    use oag_title::LeachAttachEmitter;

    // The owner close by, the target far off, and the listener at the origin.
    let (owner, target) = (Vec3::new(40.0, 0.0, -10.0), Vec3::new(500.0, 0.0, -10.0));
    let heard = |emitter| {
        let mut race = Race::new(true);
        race.banks.leach_attach = emitter;
        race.craft[1] = Some((owner, 0.0));
        race.craft[2] = Some((target, 0.0));
        race.beams[0] = Some(beam(1, 2, 0.0));
        race.tick();
        let held = race.held(0).expect("the loop");
        race.audio.output().with_mixer(|mixer| mixer.gain(held))
    };
    let gain = |position: Vec3, radius: f32| {
        Emitter {
            position: position.to_array(),
            radius,
            cone: None,
        }
        .place(&Listener::at_origin(), 1.0)
        .map_or(0.0, |placed| placed.gain)
    };

    let owners = gain(owner, Emitter::CRAFT_RADIUS);
    let midpoint = gain((owner + target) * 0.5, Cue::LeachAttach.radius());
    assert!(owners > midpoint, "{owners} against {midpoint}");
    assert_eq!(heard(LeachAttachEmitter::OwnerCraft), Some(owners));
    assert_eq!(heard(LeachAttachEmitter::BeamMidpoint), Some(midpoint));
}

/// A loop the cue's limit has cut stays silent for the rest of its beam, and a beam after it
/// starts one of its own.
#[test]
fn a_loop_cut_by_its_cues_limit_is_not_started_again_under_the_same_beam() {
    let mut race = Race::new(true);
    let limits = super::super::copies::one(1, 1, false, true);
    for timeline in race.banks.timelines.get_mut(&Cue::LeachAttach).unwrap() {
        for layer in &mut timeline.layers {
            layer.limits = limits.clone();
        }
    }
    race.banks.sounds.get_mut(&Cue::LeachAttach).unwrap().limits = limits;
    race.beams[0] = Some(beam(0, 1, 0.0));
    race.run(5);
    let first = race.held(0).expect("the first beam's loop");
    race.beams[1] = Some(beam(2, 3, 0.0));
    race.run(1);
    let second = race.held(1).expect("the second beam's loop");
    assert!(!race.alive(first));
    race.run(30);
    assert_eq!((race.held(0), race.held(1)), (None, Some(second)));
    race.beams[0] = None;
    race.run(1);
    race.beams[0] = Some(beam(0, 1, 0.0));
    race.run(2);
    assert!(race.held(0).is_some_and(|id| race.alive(id)));
}

/// On the builds older than 2048 a rival's loop holding the whole limit leaves the player's own
/// beam sounding, and a rival's beam on the player; where the rule is not the title's (2048), the limit binds the player too.
#[test]
fn a_rivals_loop_never_silences_a_beam_of_or_on_the_player_under_the_older_rule() {
    for older in [true, false] {
        let mut race = Race::new(true);
        // One copy, no victim: the second start is refused.
        let limits = super::super::copies::one(1, 1, false, false);
        for timeline in race.banks.timelines.get_mut(&Cue::LeachAttach).unwrap() {
            for layer in &mut timeline.layers {
                layer.limits = limits.clone();
            }
        }
        race.banks.sounds.get_mut(&Cue::LeachAttach).unwrap().limits = limits;
        race.banks.weapon_limits = older.then_some(crate::sfx::banks::WeaponLimits {
            entry: "",
            rule: oag_formats::sblk::LimitRule::VITA,
            also: &[],
        });
        race.beams[1] = Some(beam(2, 3, 0.0));
        race.run(5);
        race.beams[0] = Some(beam(0, 1, 0.0));
        race.run(5);
        assert!(race.held(1).is_some_and(|id| race.alive(id)), "the rival's");
        assert_eq!(
            race.held(0).is_some_and(|id| race.alive(id)),
            older,
            "the player's, older rule {older}"
        );
        race.beams[2] = Some(beam(4, 0, 0.0));
        race.run(5);
        assert_eq!(
            race.held(2).is_some_and(|id| race.alive(id)),
            older,
            "a rival's on the player, older rule {older}"
        );
    }
}
