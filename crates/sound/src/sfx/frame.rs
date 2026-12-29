//! One tick of a race, as the sound effects see it: a plain-data snapshot the
//! host builds after `Race::tick` (cue queues already drained), so the sound
//! crate does not depend on the composition root. Values or borrows of decoded
//! sound data only; nothing here can step the simulation.

use oag_core::math::Vec3;
use oag_tables::handling::SpeedClass;
use oag_weapons::projectile::Projectiles;
use oag_weapons::projectile::leach_beam::Beam;

use super::{Announcer, Banks, ClassAnnouncer, CueEvent, TrackEmitters};

/// What the effects need to know about one tick of a race.
#[derive(Debug)]
pub struct RaceFrame<'a> {
    /// The race's decoded effect banks.
    pub banks: &'a Banks,
    /// The circuit's authored ambience emitters.
    pub emitters: &'a TrackEmitters,
    /// The Zone milestone announcer.
    pub announcer: &'a Announcer,
    /// The Zone speed-class announcer.
    pub class_announcer: &'a ClassAnnouncer,
    /// The cues the race raised this tick, drained.
    pub cues: Vec<CueEvent>,
    /// The mods' own sounds the race asked for this tick, drained.
    pub mod_sounds: Vec<oag_gameplay::cue::ModSoundEvent>,
    /// The loops of the mods' own sounds the race wants now, whatever events were heard.
    pub mod_loops: Vec<oag_gameplay::cue::ModSoundLoop>,
    /// The Zone milestones raised this tick, drained.
    pub announcements: Vec<u16>,
    /// The Zone speed-class stages raised this tick, drained.
    pub class_announcements: Vec<u32>,
    /// The ears, off the camera the frame is drawn from.
    pub listener: oag_audio::Listener,
    /// Every live craft's position and speed by grid slot; [`None`] for a slot
    /// the race did not field.
    pub craft: [Option<(Vec3, f32)>; oag_gameplay::MAX_SHIPS],
    /// [`Self::craft`] with the craft out of the world in a `transit` kept where it left:
    /// a mod's sound from one still comes from there.
    pub mod_craft: [Option<(Vec3, f32)>; oag_gameplay::MAX_SHIPS],
    /// Each grid slot's team name, for HD's crossfaded engine table.
    pub slot_teams: [Option<&'a str>; oag_gameplay::MAX_SHIPS],
    /// The grid slot this machine's speakers are for (`SimRace::player_slot`): its
    /// own craft's cues play dry, its engine is the player's, and the other
    /// slots are heard positionally.
    pub player_slot: usize,
    /// The craft a person at this machine flies besides [`Self::player_slot`]'s, in a split
    /// screen or one window per seat.
    pub local_seats: [bool; oag_gameplay::MAX_SHIPS],
    /// The local player's throttle, `0..=100`.
    pub throttle: f32,
    /// Every grid slot's throttle, `0..=100`: 2048's gearbox runs for each craft.
    pub thrusts: [f32; oag_gameplay::MAX_SHIPS],
    /// Every grid slot's steer lean (`oag_physics::ShipState::steer_lean_follower`): 2048's
    /// engine follows it.
    pub leans: [f32; oag_gameplay::MAX_SHIPS],
    /// Every grid slot's zone number in a Zone race.
    pub zones: [u16; oag_gameplay::MAX_SHIPS],
    /// Whether the player's craft moves backwards faster than
    /// [`super::gearbox::REVERSE_SPEED`] along its own forward axis: 2048's gearbox then reads
    /// its pedal as up.
    pub reversing: bool,
    /// Every grid slot's centre over the ground, `10` where nothing is under it: 2048's
    /// gearbox watches it ([`super::gearbox_landing`]).
    pub ground_heights: [f32; oag_gameplay::MAX_SHIPS],
    /// Whether the race's mode posts the landing cue.
    pub landing_cue: bool,
    /// The race's speed class, `None` where the race has none (Zone) or the title's name for
    /// it is not one [`SpeedClass`] knows.
    pub speed_class: Option<SpeedClass>,
    /// Whether the player's view is the internal one.
    pub internal_view: bool,
    /// Every projectile slot, read after the tick has run.
    pub projectiles: &'a Projectiles,
    /// Whether the race is still being run, which is false once it finishes.
    pub running: bool,
    /// Whether each grid slot's shield pickup is up.
    pub shielded: [bool; oag_gameplay::MAX_SHIPS],
    /// Whether the player's craft is mid-explosion.
    pub exploding: bool,
    /// The local player's energy, in percent of the craft's maximum.
    pub energy: f32,
    /// Whether the player's own Autopilot pickup is active.
    pub autopilot_active: bool,
    /// Each slot's held air brakes, left then right: the angle its sound was started at, `None`
    /// for one that makes none. Only a person at this machine has any.
    pub air_brakes: [[Option<i32>; 2]; oag_gameplay::MAX_SHIPS],
    /// Whether the grid is still held on the countdown (thrust gated).
    pub thrust_gated: bool,
    /// What the lock-on reticle is doing.
    pub sight: oag_race::sight::State,
    /// Each quake front's road midpoint, while it travels.
    pub quake_points: [Option<Vec3>; 2],
    /// The world's LeachBeam pool (`oag_gameplay::World::leach_beams`).
    pub leach_beams: [Option<Beam>; oag_weapons::projectile::leach_beam::POOL_SIZE],
}
