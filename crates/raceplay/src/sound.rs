//! What the sound of a race is told each tick, and the loading of what it plays: the simulation
//! half, without a camera or a device. A port gives the camera, reticle and Quake point as
//! [`Ears`]; the desktop's are in `oag-game`'s `sound`.

use oag_core::math::Vec3;
use oag_sound::sfx::RaceFrame;

use crate::SimRace;

/// The banks a race's cues are played from, borrowed.
#[derive(Debug, Clone, Copy)]
pub struct SoundRefs<'a> {
    pub banks: &'a oag_sound::sfx::Banks,
    pub emitters: &'a oag_sound::sfx::TrackEmitters,
    pub announcer: &'a oag_sound::sfx::Announcer,
    pub class_announcer: &'a oag_sound::sfx::ClassAnnouncer,
}

/// The banks a race loaded, for a caller that owns them ([`load_race_sounds`]).
#[derive(Debug)]
pub struct RaceSounds {
    pub banks: oag_sound::sfx::Banks,
    pub emitters: oag_sound::sfx::TrackEmitters,
    pub announcer: oag_sound::sfx::Announcer,
    pub class_announcer: oag_sound::sfx::ClassAnnouncer,
    /// Whether the title builds a magstrip wake, and so raises its sound.
    pub magstrip: bool,
}

impl RaceSounds {
    #[must_use]
    pub fn refs(&self) -> SoundRefs<'_> {
        SoundRefs {
            banks: &self.banks,
            emitters: &self.emitters,
            announcer: &self.announcer,
            class_announcer: &self.class_announcer,
        }
    }
}

/// What the race does not know about how it is seen.
#[derive(Debug)]
pub struct Ears {
    pub listener: oag_audio::Listener,
    /// The player's view is the internal one.
    pub internal_view: bool,
    /// What the reticle does, which `~ROCKLOCK` plays off.
    pub sight: oag_race::sight::State,
    /// Where the Quake wave is heard from, while one travels.
    pub quake_points: [Option<Vec3>; 2],
}

/// What a tick queued, drained from the simulation by the caller.
#[derive(Debug, Default)]
pub struct Queued {
    pub cues: Vec<oag_gameplay::cue::CueEvent>,
    pub mod_sounds: Vec<oag_gameplay::cue::ModSoundEvent>,
    pub announcements: Vec<u16>,
    pub class_announcements: Vec<u32>,
}

/// What a race is loaded with, for [`load_race_sounds`].
#[derive(Debug)]
pub struct SoundRequest<'a> {
    pub title: &'static oag_title::Title,
    pub mode: oag_race::Mode,
    pub track: &'a str,
    /// What the circuit's `.vex` authors of its own ([`oag_sound::sfx::TrackEmitters::parse`]),
    /// so the file itself need not be held while the banks are read.
    pub emitters: oag_sound::sfx::TrackEmitters,
    pub slot_teams: &'a [String],
    /// The player's language: the folder streamed announcer lines are read from.
    pub language: Option<&'a str>,
}

/// The banks, announcers and circuit emitters of a race, decoded. A cue that cannot be read is a
/// line in `report` and silence.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
pub fn load_race_sounds(
    archives: &mut oag_assets::Archives,
    request: &SoundRequest,
    report: &mut Vec<String>,
) -> RaceSounds {
    let vr_fx = crate::load::audio::circuit_vr_fx(archives, request.track, request.mode);
    let (banks, announcer, class_announcer) = oag_sound::sfx::pcm_memo::scoped(|| {
        crate::load::audio::banks_and_announcers(
            archives,
            request.title,
            request.mode,
            vr_fx,
            (request.slot_teams, request.language, None),
            false,
            report,
        )
    });
    let emitters =
        request
            .emitters
            .clone()
            .resolve(archives, request.title.race.sounds, request.track);
    report.extend(emitters.report.iter().cloned());
    let models = request.title.weapon_models;
    RaceSounds {
        magstrip: models.magstrip_wake.is_some() || models.magstrip_pob,
        banks,
        emitters,
        announcer,
        class_announcer,
    }
}

/// One tick of the race as the sound effects see it, with what the caller drained.
#[must_use]
pub fn frame_of<'a>(
    core: &'a SimRace,
    sounds: SoundRefs<'a>,
    ears: Ears,
    queued: Queued,
) -> RaceFrame<'a> {
    let Queued {
        cues,
        mod_sounds,
        announcements,
        class_announcements,
    } = queued;
    RaceFrame {
        banks: sounds.banks,
        emitters: sounds.emitters,
        announcer: sounds.announcer,
        class_announcer: sounds.class_announcer,
        cues,
        mod_sounds,
        mod_loops: core.sim.mod_sound_loops(),
        announcements,
        class_announcements,
        listener: ears.listener,
        craft: craft_positions(core, false),
        mod_craft: craft_positions(core, true),
        slot_teams: std::array::from_fn(|slot| core.slot_team(slot)),
        player_slot: core.player_slot(),
        local_seats: std::array::from_fn(|slot| {
            core.sim.world.person_flown(slot) && core.heard_here(slot)
        }),
        // The local player's throttle, `0..=100`: what
        // `Ship_UpdateEngineCrossfade` reads as `ctrl[+4]` for the craft whose
        // role is zero.
        throttle: core
            .sim
            .world
            .ships
            .get(core.player_slot())
            .map_or(0.0, |ship| ship.physics.thrust),
        thrusts: std::array::from_fn(|slot| {
            core.sim
                .world
                .ships
                .get(slot)
                .map_or(0.0, |ship| ship.physics.thrust)
        }),
        leans: std::array::from_fn(|slot| {
            core.sim
                .world
                .ships
                .get(slot)
                .map_or(0.0, |ship| ship.physics.steer_lean_follower)
        }),
        zones: std::array::from_fn(|slot| core.sim.world.race.get(slot).map_or(0, |r| r.zone)),
        reversing: core
            .sim
            .world
            .ships
            .get(core.player_slot())
            .is_some_and(|ship| {
                let body = &ship.physics.body;
                body.linear_velocity.dot(body.forward()) < oag_sound::sfx::REVERSE_SPEED
            }),
        ground_heights: ground_heights(sounds.banks, core),
        landing_cue: posts_landing(core),
        speed_class: core.sim.speed_class(),
        internal_view: ears.internal_view,
        // Read after `Race::tick` has already run, so a bolt that ended this
        // tick is already back to `Projectile::default()` here.
        projectiles: &core.sim.world.projectiles,
        running: !core.sim.finished(),
        shielded: std::array::from_fn(|slot| core.shield_is_up(slot)),
        exploding: core.craft_is_exploding(),
        energy: core
            .sim
            .world
            .ships
            .get(core.player_slot())
            .map_or(0.0, |ship| {
                ship.physics.shield * 100.0 / ship.handling.dimensions.shield.max(f32::MIN_POSITIVE)
            }),
        autopilot_active: core.autopilot_is_active(),
        air_brakes: core.sounding_air_brakes(),
        thrust_gated: oag_race::RaceState::thrust_gated(core.sim.world.tick),
        sight: ears.sight,
        quake_points: ears.quake_points,
        leach_beams: core.sim.world.leach_beams,
    }
}

/// Whether the race posts 2048's landing cue: the original skips it in Detonator
/// (`FUN_810018d4`) and in its attract demo (`FUN_810016e8`).
fn posts_landing(core: &SimRace) -> bool {
    let world = &core.sim.world;
    let demo = matches!(
        world.controllers.get(core.player_slot()),
        Some(oag_gameplay::Controller::Ai | oag_gameplay::Controller::Watched)
    );
    world.mode() != oag_race::Mode::Detonator && !demo
}

/// Each craft's height over the ground, cast only for a race whose banks have a gearbox to
/// read it.
fn ground_heights(banks: &oag_sound::sfx::Banks, core: &SimRace) -> [f32; oag_gameplay::MAX_SHIPS] {
    if banks.gearbox().is_empty() {
        return [crate::GROUND_REACH; oag_gameplay::MAX_SHIPS];
    }
    std::array::from_fn(|slot| core.sim.ground_height(slot))
}

/// The listener, off the camera the frame is drawn from, given its world-to-camera matrix. A right-handed camera looks
/// down its own `-Z`, so the forward axis is the negated third column.
pub fn listener_of_view(view: oag_core::math::Mat4) -> oag_audio::Listener {
    let camera = view.inverse();
    oag_audio::Listener {
        position: camera.w_axis.truncate().to_array(),
        right: camera.x_axis.truncate().normalize_or_zero().to_array(),
        forward: (-camera.z_axis.truncate()).normalize_or_zero().to_array(),
    }
}

/// Every live craft's world position and speed, indexed by grid slot.
///
/// [`None`] for a slot the race did not field. Read once per tick rather than
/// per cue, because eight cues from one craft must all agree on where it was.
fn craft_positions(
    core: &SimRace,
    in_transit: bool,
) -> [Option<(Vec3, f32)>; oag_gameplay::MAX_SHIPS] {
    std::array::from_fn(|slot| {
        let ship = core.sim.world.ships.get(slot)?;
        (slot < core.sim.ship_count() as usize && (ship.in_world() || in_transit && ship.active))
            .then(|| {
                (
                    ship.physics.body.position,
                    ship.physics.body.linear_velocity.length(),
                )
            })
    })
}

#[cfg(test)]
mod tests {
    use super::listener_of_view;

    /// The chase camera sits behind and above its craft, so the craft is ahead
    /// of the listener and a point at the camera's back is behind it. Fails if
    /// the forward axis takes the wrong sign of the camera's third column.
    #[test]
    fn the_listener_faces_the_way_the_chase_camera_looks() {
        use oag_core::math::{Vec3, camera};
        let eye = Vec3::new(0.0, 5.0, 10.0);
        let view = camera::look_at(eye, Vec3::ZERO, Vec3::Y);
        let ears = listener_of_view(view);
        let toward = |p: Vec3| {
            let d = (p - eye).normalize();
            d.dot(Vec3::from(ears.forward))
        };
        assert!(toward(Vec3::ZERO) > 0.9, "the craft is ahead of the camera");
        assert!(
            toward(Vec3::new(0.0, 8.0, 20.0)) < -0.5,
            "behind the camera"
        );
        assert!((Vec3::from(ears.forward).length() - 1.0).abs() < 1e-5);
        assert!(Vec3::from(ears.forward).dot(Vec3::from(ears.right)).abs() < 1e-5);
    }
}
