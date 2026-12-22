use std::sync::Arc;

use oag_audio::Sound;
use oag_tables::weapons::Weapon;
use oag_title::EmitterRange;

use super::super::copies;
use super::*;

const NEAR: f32 = 10.0;

fn range(inner: f32, outer: f32) -> Range {
    Range::new(EmitterRange { inner, outer }, 1.0)
}

fn rocket() -> Carrier {
    Carrier::Shot(ShotRanges {
        charging: range(0.0, 200.0),
        flying: range(25.0, 300.0),
        ended: range(150.0, 800.0),
    })
}

/// A race of sounds alone: what the one-shots ride, and a mixer.
struct Stage {
    mixer: Mixer,
    shots: Shots,
    craft: [Option<(Vec3, f32)>; 2],
    projectiles: Box<[Projectile; MAX_PROJECTILES]>,
    listener: Listener,
}

fn east(x: f32) -> Vec3 {
    Vec3::new(x, 0.0, 0.0)
}

impl Stage {
    fn new() -> Self {
        Self {
            mixer: Mixer::new(48_000),
            shots: Shots::default(),
            craft: [Some((Vec3::ZERO, 0.0)), Some((east(NEAR), 0.0))],
            projectiles: Box::new(oag_weapons::projectile::Projectiles::new().slots),
            listener: Listener::at_origin(),
        }
    }

    fn fly(&mut self, slot: usize, x: f32, lifetime: f32) {
        let shot = &mut self.projectiles[slot];
        shot.kind = Some(Weapon::Rocket);
        shot.owner = 1;
        shot.position = east(x);
        shot.lifetime = lifetime;
    }

    /// Posts `cue` from slot 1, four seconds long, and gives its voice.
    fn post(&mut self, cue: Cue, carrier: Carrier, limits: copies::Limits) -> Option<VoiceId> {
        let sound = Arc::new(Sound::new(vec![1_000; 192_000], 1, 48_000).expect("a sound"));
        let voices = [CueVoice::plain(sound, false).limited(&limits)];
        let start = Start {
            event: CueEvent::new(cue, 1),
            voices: &voices,
            bus: Bus::Sfx,
            volume: 1.0,
        };
        let before = self.shots.live.len();
        let scene = Scene {
            listener: &self.listener,
            craft: &self.craft,
            projectiles: &self.projectiles,
            ship_exponent: None,
        };
        self.shots.start(&mut self.mixer, &start, carrier, &scene);
        (self.shots.live.len() > before)
            .then(|| self.shots.live.last().expect("started").ringing.voices[0].id)
    }

    fn tick(&mut self) {
        let scene = Scene {
            listener: &self.listener,
            craft: &self.craft,
            projectiles: &self.projectiles,
            ship_exponent: None,
        };
        self.shots.follow(&mut self.mixer, &scene);
        self.mixer.render_tick(60, &mut Vec::new());
    }

    fn gain(&self, id: VoiceId) -> Option<f32> {
        self.mixer.is_playing(id).then(|| self.mixer.gain(id))?
    }
}

#[test]
fn a_launch_shot_flies_off_with_its_rocket_and_ends_at_the_outer_distance_for_good() {
    let mut stage = Stage::new();
    stage.fly(3, NEAR, 10.0);
    let id = stage
        .post(Cue::Rocket, rocket(), Default::default())
        .expect("in range");
    let full = stage.gain(id).expect("sounds");
    stage.fly(3, 162.5, 9.5);
    stage.tick();
    let half = stage.gain(id).expect("still in range") / full;
    assert!((half - 127.0 / 255.0).abs() < 1e-5, "{half}");
    stage.fly(3, 301.0, 9.0);
    stage.tick();
    assert_eq!(stage.gain(id), None, "rings on out of range");
    stage.fly(3, NEAR, 8.5);
    stage.tick();
    assert_eq!(stage.gain(id), None, "came back");
    assert!(stage.shots.live.is_empty());
}

#[test]
fn a_launch_shot_stays_where_its_rocket_ended_under_the_range_of_the_end() {
    let mut stage = Stage::new();
    stage.fly(3, NEAR, 10.0);
    let id = stage
        .post(Cue::Rocket, rocket(), Default::default())
        .expect("in range");
    let full = stage.gain(id).expect("sounds");
    stage.fly(3, 250.0, 9.0);
    stage.tick();
    assert!(stage.gain(id).expect("in range") < full * 0.2);
    // Another craft's rocket takes the slot in the same tick: it is not this one's.
    stage.fly(3, 5.0, 10.0);
    stage.tick();
    let ended = stage.gain(id).expect("the hit range reaches 800") / full;
    let want = range(150.0, 800.0).level(250.0, 1.0).unwrap();
    assert!((ended - want).abs() < 1e-5, "{ended} {want}");
    stage.listener.position = [-560.0, 0.0, 0.0];
    stage.tick();
    assert_eq!(stage.gain(id), None, "the listener left it behind");
}

#[test]
fn a_craft_that_drives_off_takes_its_shot_along_and_one_that_stays_keeps_it() {
    let carrier = Carrier::Craft(range(35.0, 125.0));
    let mut stage = Stage::new();
    let id = stage
        .post(Cue::Cannon, carrier, Default::default())
        .expect("in range");
    let full = stage.gain(id).expect("sounds");
    for _ in 0..30 {
        stage.tick();
    }
    assert_eq!(stage.gain(id), Some(full));
    stage.craft[1] = Some((east(80.0), 0.0));
    stage.tick();
    let half = stage.gain(id).expect("in range") / full;
    assert!((half - 127.0 / 255.0).abs() < 1e-5, "{half}");
    stage.craft[1] = Some((east(125.0), 0.0));
    stage.tick();
    assert_eq!(stage.gain(id), None);
}

/// Unread on the original, so it keeps what it had.
#[test]
fn a_craft_that_is_gone_leaves_its_shot_ringing() {
    let mut stage = Stage::new();
    let carrier = Carrier::Craft(range(35.0, 125.0));
    let id = stage
        .post(Cue::Cannon, carrier, Default::default())
        .expect("in range");
    let full = stage.gain(id);
    stage.craft[1] = None;
    stage.tick();
    assert_eq!(stage.gain(id), full);
}

#[test]
fn nothing_starts_out_of_range() {
    let mut stage = Stage::new();
    stage.craft[1] = Some((east(125.0), 0.0));
    let carrier = Carrier::Craft(range(35.0, 125.0));
    assert!(
        stage
            .post(Cue::Cannon, carrier, Default::default())
            .is_none()
    );
}

/// The quietest copy is judged on what it is heard at now, and one its range ended is no copy.
#[test]
fn the_copy_limit_reads_the_followed_level_and_forgets_what_the_range_ended() {
    let two = || copies::one(9, 2, true, false);
    let mut stage = Stage::new();
    stage.fly(0, 20.0, 10.0);
    let gone = stage.post(Cue::Rocket, rocket(), two()).expect("starts");
    stage.fly(0, 200.0, 9.0);
    stage.fly(1, 30.0, 10.0);
    stage.tick();
    let stays = stage.post(Cue::Rocket, rocket(), two()).expect("starts");
    // Started the louder, and the quieter by now.
    stage.fly(2, 20.0, 10.0);
    let third = stage.post(Cue::Rocket, rocket(), two()).expect("starts");
    assert_eq!(stage.gain(gone), None, "the far one gives way");
    assert!(stage.gain(stays).is_some() && stage.gain(third).is_some());
    stage.fly(2, 400.0, 9.0);
    stage.tick();
    assert_eq!(stage.mixer.copies_of(9), 1);
}
