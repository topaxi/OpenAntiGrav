//! The part of a race's state one machine can hand another that loaded the same race from
//! another title's files (`docs/architecture/adr/0130-a-mixed-room-sends-the-servers-state.md`).
//!
//! Two copies of a circuit that differ in rounding part within a tick, so a mixed room's client
//! cannot re-run its way to the server's state: it runs the server's inputs and then takes this.
//! What is sent is every craft (pose, speeds, timers, pickup, standing), every person's race
//! state, every shot, beam and wave, the pads still cooling down, and a Zone Battle's whole
//! field (zones, bars, standings, target, barriers, and each AI's bar, which draws from the
//! sent generator).
//!
//! What stays each machine's own, because it is read off that machine's own files or restated
//! every tick: a craft's handling, muzzle and segment, its contact with its own collision, its
//! AI driver's memory, the pad and wall dwell caches, and the respawn trail. All of it feeds
//! only what the craft does until the next state.
//!
//! **Detonator's fields are not sent**, so it may not run in a mixed room.

mod words;

use oag_core::math::{Quat, Vec3};
use oag_core::rng::Rng;
use oag_gameplay::ZoneBattleField;
use oag_gameplay::weapon_shield::WeaponShield;
use oag_gameplay::world::{Ship, World};
use oag_gameplay::{MAX_PLAYERS, MAX_SHIPS};
use oag_physics::barrel_roll::TapDirection;
use oag_physics::flip::Flip;
use oag_physics::launch::{Grade, LaunchState};
use oag_physics::{Body, CraftState, ShipState};
use oag_race::zone_battle::{RACERS, Racer, STAGE_MAX, ZoneBattle, ai::AiBar};
use oag_race::{LapGate, RaceState, Standing};
use oag_tables::weapons::{DisruptorEffectKind, Weapon};
use oag_weapons::disruption::Disruption;
use oag_weapons::light_barrier::{Barrier, POOL_SIZE, Pool};
use oag_weapons::pickup::Held;
use oag_weapons::projectile::leach_beam::{Beam, Kind};
use oag_weapons::projectile::quake::Wave;
use oag_weapons::projectile::quake::fronts::{Cursor, Fronts};
use oag_weapons::projectile::repulser::{Front, Repulser};
use oag_weapons::projectile::{MAX_PROJECTILES, Projectile, Projectiles};

use crate::RaceSim;
pub use words::StateError;
use words::{In, Out};

/// More laps than any race runs; past it a lap number is a stranger's.
const MOST_LAPS: u32 = 1_000;

/// A value a state carries: written whole, and read over what the race holds, so that what a
/// type keeps for itself stays.
trait Carried {
    fn put(&self, out: &mut Out);
    fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError>;
}

/// A struct's fields by whether the state carries them. Both patterns are exhaustive: a new
/// field does not compile until it is named here.
macro_rules! carried {
    ($type:ty { $($sent:ident),* $(,)? } keeps { $($kept:ident),* $(,)? }) => {
        impl Carried for $type {
            fn put(&self, out: &mut Out) {
                let Self { $($sent,)* $($kept: _,)* } = self;
                $($sent.put(out);)*
            }
            fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError> {
                let Self { $($sent,)* $($kept: _,)* } = self;
                $($sent.read(from)?;)*
                Ok(())
            }
        }
    };
}

/// An enum as its place in `$all`.
macro_rules! one_of {
    ($type:ty, $what:literal, $all:expr) => {
        impl Carried for $type {
            fn put(&self, out: &mut Out) {
                let at = $all.iter().position(|one| one == self).unwrap_or(0);
                out.word(u32::try_from(at).unwrap_or(0));
            }
            fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError> {
                *self = $all[from.below($all.len(), $what)?];
                Ok(())
            }
        }
    };
}

/// A whole number no wider than a word.
macro_rules! whole {
    ($($type:ty),*) => {$(
        impl Carried for $type {
            fn put(&self, out: &mut Out) {
                out.word(u32::from(*self));
            }
            fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError> {
                *self = from.word()?.try_into().map_err(|_| StateError::Range("count"))?;
                Ok(())
            }
        }
    )*};
}
whole!(u8, u16, u32);

one_of!(bool, "flag", [false, true]);
one_of!(
    TapDirection,
    "side",
    [TapDirection::Left, TapDirection::Right]
);
one_of!(
    Grade,
    "launch grade",
    [Grade::Normal, Grade::Stall, Grade::Perfect]
);
one_of!(
    CraftState,
    "craft state",
    [
        CraftState::Racing,
        CraftState::Destroyed,
        CraftState::Eliminated
    ]
);
one_of!(
    LapGate,
    "lap gate",
    [
        LapGate::NeedsNearHalf,
        LapGate::NeedsFarHalf,
        LapGate::Ready
    ]
);
one_of!(Kind, "beam", [Kind::Locked, Kind::Unlocked]);
one_of!(Weapon, "weapon", Weapon::ALL);
one_of!(DisruptorEffectKind, "disruption", DisruptorEffectKind::ALL);

impl Carried for f32 {
    fn put(&self, out: &mut Out) {
        out.word(self.to_bits());
    }
    fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError> {
        *self = from.float()?;
        Ok(())
    }
}

impl Carried for i32 {
    fn put(&self, out: &mut Out) {
        out.word(self.cast_unsigned());
    }
    fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError> {
        *self = from.word()?.cast_signed();
        Ok(())
    }
}

/// A tick: a race is far shorter than a word of them.
impl Carried for u64 {
    fn put(&self, out: &mut Out) {
        out.word(u32::try_from(*self).unwrap_or(u32::MAX));
    }
    fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError> {
        *self = u64::from(from.word()?);
        Ok(())
    }
}

impl Carried for Vec3 {
    fn put(&self, out: &mut Out) {
        self.to_array().put(out);
    }
    fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError> {
        let mut parts = [0.0; 3];
        parts.read(from)?;
        *self = Self::from_array(parts);
        Ok(())
    }
}

impl<T: Carried, const N: usize> Carried for [T; N] {
    fn put(&self, out: &mut Out) {
        self.iter().for_each(|one| one.put(out));
    }
    fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError> {
        self.iter_mut().try_for_each(|one| one.read(from))
    }
}

/// The value a missing one is read over.
trait Blank {
    const BLANK: Self;
}

macro_rules! blank {
    ($($type:ty = $blank:expr;)*) => {$(impl Blank for $type { const BLANK: Self = $blank; })*};
}
blank! {
    f32 = 0.0;
    u8 = 0;
    u32 = 0;
    u64 = 0;
    TapDirection = TapDirection::Left;
    Weapon = Weapon::Rocket;
    DisruptorEffectKind = DisruptorEffectKind::ALL[0];
    [Front; 2] = [Front { index: 0, point: Vec3::ZERO, previous: Vec3::ZERO }; 2];
    Wave = Wave {
        owner: 0,
        progress: 0.0,
        direction: 0.0,
        damage: 0.0,
        slowdown_time: 0.0,
        hit: [false; MAX_SHIPS],
        age: 0.0,
        fronts: None,
    };
    Fronts = Fronts {
        lead: Cursor::BLANK,
        second: None,
    };
    Cursor = Cursor {
        path: 0,
        node: 0,
        past: 0.0,
    };
    Beam = Beam {
        owner: 0,
        target: 0,
        kind: Kind::Locked,
        age: 0.0,
        disconnected_at: None,
        first_drain: false,
        first_repair: false,
        damage: 0.0,
        repair: 0.0,
        range: 0.0,
        active_time: 0.0,
        energy_multiplier: 0.0,
        slow_ship_factor: 0.0,
        trip: None,
    };
    Repulser = Repulser {
        owner: 0,
        age: 0.0,
        damage: 0.0,
        force: 0.0,
        slowdown_time: 0.0,
        blast_time: 0.0,
        wave_time: 0.0,
        fronts: None,
        hit: [false; MAX_SHIPS],
        fork: None,
    };
}

impl<T: Carried + Blank> Carried for Option<T> {
    fn put(&self, out: &mut Out) {
        self.is_some().put(out);
        if let Some(value) = self {
            value.put(out);
        }
    }
    fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError> {
        let mut there = false;
        there.read(from)?;
        if there {
            self.get_or_insert(T::BLANK).read(from)
        } else {
            *self = None;
            Ok(())
        }
    }
}

impl Carried for Body {
    fn put(&self, out: &mut Out) {
        let Self {
            position,
            orientation,
            linear_velocity,
            angular_velocity,
            // Gathered afresh by every tick.
            force: _,
            torque: _,
            // The craft's own handling.
            mass: _,
            inertia: _,
        } = self;
        position.put(out);
        orientation.to_array().put(out);
        linear_velocity.put(out);
        angular_velocity.put(out);
    }
    fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError> {
        self.position.read(from)?;
        let mut turn = [0.0; 4];
        turn.read(from)?;
        let turn = Quat::from_array(turn);
        if (turn.length_squared() - 1.0).abs() > 0.01 {
            return Err(StateError::Range("orientation"));
        }
        self.orientation = turn;
        self.linear_velocity.read(from)?;
        self.angular_velocity.read(from)
    }
}

carried!(Flip { active, angle, rate, forward } keeps {});
carried!(LaunchState { multiplier, grade, latched, ticks } keeps {});
carried!(ShipState {
    body, airbrake_left, airbrake_right, thrust, brake, steer, reverse_controls, stun_timer,
    wall_contact_prev, pending_impulse, wall_torque, slowdown_timer, grounded, grounded_prev,
    sideshift_timers, shift_tap_windows, shift_armed, shift_lockout, roll_taps, roll_tap_timer,
    roll_phase, roll_target, roll_armed, roll_payout_timer, roll_axis_zone, flip, launch,
    time_since_landing, time_airborne, mag_lock_blend, pad_timer, pad_direction, shield,
    craft_state, state_timer, turbo_timer, pad_fade_clock, shield_pickup_timer,
} keeps {
    // The drawn leans and the contact with this machine's own magstrips.
    camera_lean_follower, camera_lean, steer_lean_follower, steer_lean, mag_contact,
    // Restated every tick from the clock, the mode and the rules.
    on_grid, released, wrong_way_kill, four_corner, hover_cap, hover_rig, steer_ramp_clamped,
    air_pitch_bias, pitch_gate, sideshift_grid_gate, turbo_running_laws, inertia_frame,
    // Off for everybody in a mixed room.
    pilot_assist,
    // Omega's opening clip; a mixed room races HD's laws, where it stays at its default.
    clip,
});
carried!(Held {
    weapon, last, dropping, drop_reload, cannon_rounds, cannon_reload, quake_armed,
} keeps {});
carried!(WeaponShield { seconds, heard } keeps {});
carried!(Disruption { kind, timer } keeps {});
carried!(Standing {
    lap, gate, reversed, progress, course_index, finish_tick, lap_start_tick, best_lap_ticks,
    lap_splits, kills, score, deaths,
} keeps {});
carried!(Ship {
    physics, pickup, gift_timer, standing, autopilot_timer, pending_slowdown,
    pending_thrust_scale, quake_lift, disruption, active, weapon_shield,
} keeps {
    // This machine's own files.
    handling, armament, muzzle, segment, track_up,
    // Only 2048's prototypes have one, and a mixed room races HD's roster alone.
    pad_meter,
    // Who flies it: the tick's record says which seats are away.
    driver, weapon_ai, handback,
    // A custom circuit's portals.
    transit,
});
carried!(RaceState {
    lap, progress, lap_start_tick, best_lap_ticks, lap_splits, score, lap_gate, reversed,
    finished, course_index,
} keeps {
    mode, laps_target,
    zone, zone_target, zone_timer, zone_dirty, lap_dirty, laps_cleared, perfect_laps,
});
/// Its fields one by one, not [`carried!`]: a charge laid with no fuse has an infinite
/// `lifetime` (`oag_weapons::projectile::mine::NO_FUSE`), which no other number may.
impl Carried for Projectile {
    fn put(&self, out: &mut Out) {
        let Self {
            kind,
            position,
            velocity,
            surface,
            owner,
            lifetime,
            age,
            target,
            bounces,
            launch_speed_kmh,
            charge,
            effect,
            orientation: _,
        } = self;
        kind.put(out);
        position.put(out);
        velocity.put(out);
        surface.put(out);
        owner.put(out);
        lifetime.put(out);
        age.put(out);
        target.put(out);
        bounces.put(out);
        launch_speed_kmh.put(out);
        charge.put(out);
        effect.put(out);
    }
    fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError> {
        self.kind.read(from)?;
        self.position.read(from)?;
        self.velocity.read(from)?;
        self.surface.read(from)?;
        self.owner.read(from)?;
        self.lifetime = from.fuse()?;
        self.age.read(from)?;
        self.target.read(from)?;
        self.bounces.read(from)?;
        self.launch_speed_kmh.read(from)?;
        self.charge.read(from)?;
        self.effect.read(from)
    }
}
carried!(Wave { owner, progress, direction, damage, slowdown_time, hit, age, fronts } keeps {});
carried!(Fronts { lead, second } keeps {});
carried!(Cursor { path, node, past } keeps {});
carried!(Beam {
    owner, target, kind, age, disconnected_at, first_drain, first_repair, damage, repair, range,
    active_time, energy_multiplier, slow_ship_factor, trip,
} keeps {});
carried!(Front { index, point, previous } keeps {});
carried!(Repulser {
    owner, age, damage, force, slowdown_time, blast_time, wave_time, fronts, hit,
} keeps {
    // Which way this machine's own course splits.
    fork,
});

carried!(Racer {
    zone, bar, passive_timer, last_whole, perfect_zones, voided,
} keeps {});
carried!(ZoneBattle {
    racers, order, count, race_time, count_down_at, step_timer, target, start_target, stage,
    stage_at,
} keeps {});
carried!(Barrier { position, forward, up, owner, age, consumed, blast_age } keeps {});
carried!(AiBar { timer, threshold, last_bar } keeps {});
carried!(ZoneBattleField {
    rules, barriers, energy, lap_dirty, lap, down, ai,
} keeps {});

impl Carried for Pool {
    /// The live entries behind their number; the rest of the pool holds nothing a race reads.
    fn put(&self, out: &mut Out) {
        let Self { barriers, count } = self;
        count.put(out);
        for barrier in &barriers[..usize::from(*count).min(POOL_SIZE)] {
            barrier.put(out);
        }
    }
    fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError> {
        let count = from.below(POOL_SIZE + 1, "barrier")?;
        for barrier in &mut self.barriers[..count] {
            barrier.read(from)?;
        }
        self.barriers[count..].fill(Barrier::default());
        self.count = u8::try_from(count).map_err(|_| StateError::Range("barrier"))?;
        Ok(())
    }
}

impl Carried for Projectiles {
    /// The live slots, each behind its number plus one; a zero ends them.
    fn put(&self, out: &mut Out) {
        for (at, shot) in (1u32..).zip(&self.slots) {
            if shot.kind.is_some() {
                out.word(at);
                shot.put(out);
            }
        }
        out.word(0);
    }
    fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError> {
        let mut seen = [false; MAX_PROJECTILES];
        loop {
            let at = from.below(MAX_PROJECTILES + 1, "shot")?;
            let Some(at) = at.checked_sub(1) else { break };
            self.slots[at].read(from)?;
            seen[at] = true;
        }
        let empty = Self::new().slots;
        for ((slot, seen), empty) in self.slots.iter_mut().zip(seen).zip(empty) {
            if !seen {
                *slot = empty;
            }
        }
        Ok(())
    }
}

impl Carried for World {
    fn put(&self, out: &mut Out) {
        let Self {
            tick,
            rng,
            ships,
            ship_count,
            race,
            controllers: _,
            projectiles,
            quake,
            leach_beams,
            repulsers,
            detonator: _,
            zone_battle,
        } = self;
        tick.put(out);
        ship_count.put(out);
        rng.snapshot().put(out);
        for ship in &ships[..usize::from(*ship_count).min(MAX_SHIPS)] {
            ship.put(out);
        }
        for person in &race[..usize::from(*ship_count).min(MAX_PLAYERS)] {
            person.put(out);
        }
        projectiles.put(out);
        quake.put(out);
        leach_beams.put(out);
        repulsers.put(out);
        // Both copies loaded the same mode, so both or neither has a field.
        if let Some(field) = zone_battle {
            field.put(out);
        }
    }
    fn read(&mut self, from: &mut In<'_>) -> Result<(), StateError> {
        let (mut tick, mut craft) = (0u64, 0u8);
        tick.read(from)?;
        craft.read(from)?;
        if (tick, craft) != (self.tick, self.ship_count) {
            return Err(StateError::OtherRace);
        }
        let mut stands = [0; 4];
        stands.read(from)?;
        self.rng = Rng::resume(stands).ok_or(StateError::Range("generator"))?;
        for ship in &mut self.ships[..usize::from(craft).min(MAX_SHIPS)] {
            ship.read(from)?;
        }
        for person in &mut self.race[..usize::from(craft).min(MAX_PLAYERS)] {
            person.read(from)?;
        }
        self.projectiles.read(from)?;
        self.quake.read(from)?;
        self.leach_beams.read(from)?;
        for repulser in &mut self.repulsers {
            let fired = |repulser: &Option<Repulser>| {
                repulser
                    .as_ref()
                    .map(|wave| (wave.owner, wave.damage.to_bits()))
            };
            let before = fired(repulser);
            repulser.read(from)?;
            // Another craft's wave in the slot has not met a split yet.
            if fired(repulser) != before
                && let Some(wave) = repulser
            {
                wave.fork = None;
            }
        }
        if let Some(field) = &mut self.zone_battle {
            field.read(from)?;
        }
        Ok(())
    }
}

/// Whether a Zone Battle's slot numbers, stage and target are ones its rules can hold: they
/// are indexed and divided with unasked.
fn zone_field_holds(field: &ZoneBattleField) -> bool {
    let rules = &field.rules;
    usize::from(rules.count) <= RACERS
        && rules.order.iter().all(|&slot| usize::from(slot) < RACERS)
        && rules.stage <= STAGE_MAX
        && rules.target >= 1
        && field
            .barriers
            .live()
            .iter()
            .all(|barrier| usize::from(barrier.owner) < MAX_SHIPS)
}

/// Whether every slot number and every course index of `world` is one this race has, on a
/// course of `samples` points. The rest of the simulation indexes with them unasked.
fn indices_hold(world: &World, samples: usize) -> bool {
    let craft = |slot: u8| usize::from(slot) < MAX_SHIPS;
    let on_course = |index: Option<u32>| index.is_none_or(|index| (index as usize) < samples);
    let laps = |lap: u32| lap <= MOST_LAPS;
    let ships = world
        .ships
        .iter()
        .all(|ship| on_course(ship.standing.course_index) && laps(ship.standing.lap));
    let people = world
        .race
        .iter()
        .all(|race| on_course(race.course_index) && laps(race.lap));
    let shots = world
        .projectiles
        .slots
        .iter()
        .all(|shot| craft(shot.owner) && shot.target.is_none_or(craft));
    let beams = world
        .leach_beams
        .iter()
        .flatten()
        .all(|beam| craft(beam.owner) && craft(beam.target));
    let waves = world.quake.is_none_or(|wave| craft(wave.owner))
        && world.repulsers.iter().flatten().all(|wave| {
            craft(wave.owner)
                && wave
                    .fronts
                    .iter()
                    .flatten()
                    .all(|front| on_course(Some(front.index)))
        });
    ships
        && people
        && shots
        && beams
        && waves
        && world.zone_battle.as_ref().is_none_or(zone_field_holds)
}

impl RaceSim {
    /// The state a client of a mixed room takes after running this same tick: the module docs
    /// say what is in it.
    #[must_use]
    pub fn server_state(&self) -> Vec<u8> {
        let mut out = Out::default();
        self.world.put(&mut out);
        self.respawn_delay.put(&mut out);
        self.last_damager.put(&mut out);
        // By place, not by number: the two titles list one circuit's pads in different orders.
        for (pad, left) in self.weapon_pads.iter().zip(&self.weapon_pad_refresh_left) {
            if *left > 0.0 {
                true.put(&mut out);
                pad.centre().put(&mut out);
                left.put(&mut out);
            }
        }
        false.put(&mut out);
        if self.movers.any_triggered() {
            self.extensions.inside_beacons().put(&mut out);
        }
        // How many there are is the circuit's, which both copies have.
        for start in self.movers.starts() {
            start.put(&mut out);
        }
        out.finish()
    }

    /// Takes `state`, another machine's [`Self::server_state`] of the tick this race is at.
    ///
    /// # Errors
    ///
    /// A state of another tick or another field, one cut short, or one holding a value no race
    /// can: the race is left as it was.
    pub fn adopt_server_state(&mut self, state: &[u8]) -> Result<(), StateError> {
        let mut from = In::new(state);
        let mut world = self.world.clone();
        world.read(&mut from)?;
        let samples = self.course.as_ref().map_or(0, |course| course.len());
        if !indices_hold(&world, samples) {
            return Err(StateError::Range("index"));
        }
        let mut respawn_delay = self.respawn_delay;
        respawn_delay.read(&mut from)?;
        let mut last_damager = self.last_damager;
        last_damager.read(&mut from)?;
        if last_damager
            .iter()
            .flatten()
            .any(|&slot| usize::from(slot) >= MAX_SHIPS)
        {
            return Err(StateError::Range("slot"));
        }
        let mut refresh = vec![0.0; self.weapon_pads.len()];
        for _ in 0..=self.weapon_pads.len() {
            let mut another = false;
            another.read(&mut from)?;
            if !another {
                break;
            }
            let (mut centre, mut left) = (Vec3::ZERO, 0.0f32);
            centre.read(&mut from)?;
            left.read(&mut from)?;
            if let Some(index) = self.pad_nearest(centre, &refresh) {
                refresh[index] = left;
            }
        }
        let mut inside = self.extensions.inside_beacons();
        if self.movers.any_triggered() {
            inside.read(&mut from)?;
        }
        let mut starts = self.movers.starts().to_vec();
        for start in &mut starts {
            start.read(&mut from)?;
        }
        if starts.iter().flatten().any(|&start| start > world.tick + 1) {
            return Err(StateError::Range("start"));
        }
        from.finish()?;
        self.world = world;
        self.respawn_delay = respawn_delay;
        self.last_damager = last_damager;
        self.weapon_pad_refresh_left = refresh;
        if self.movers.any_triggered() {
            self.extensions.adopt_beacons(inside, self.world.tick);
        }
        self.adopt_starts(starts);
        Ok(())
    }

    /// The weapon pad nearest `centre` that `refresh` leaves armed.
    fn pad_nearest(&self, centre: Vec3, refresh: &[f32]) -> Option<usize> {
        self.weapon_pads
            .iter()
            .enumerate()
            .filter(|(index, _)| refresh[*index] == 0.0)
            .map(|(index, pad)| (index, Vec3::from(pad.centre()).distance_squared(centre)))
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(index, _)| index)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Race, RaceSim, SimSetup, ViewSetup};

    fn sim() -> RaceSim {
        let setup = SimSetup::headless(oag_race::Mode::SingleRace, 7);
        let modules = crate::extensions::Prepared::default();
        let mut race = Box::new(Race::start(setup, ViewSetup::headless(), modules));
        for _ in 0..300 {
            race.tick_sim_only(&oag_gameplay::PlayerInputs::none());
        }
        race.core.sim.clone()
    }

    #[test]
    fn a_race_takes_a_state_of_its_own_tick_and_no_other() {
        let mut ours = sim();
        let state = ours.server_state();
        let hash = ours.state_hash();
        assert_eq!(ours.adopt_server_state(&state), Ok(()));
        assert_eq!(ours.state_hash(), hash);
        ours.world.tick += 1;
        assert!(ours.adopt_server_state(&state).is_err());
    }

    /// Pure's Bomb is laid with no fuse, an infinity no other number of a state may be.
    #[test]
    fn a_state_with_a_charge_that_has_no_fuse_is_taken() {
        let mut ours = sim();
        let laid = ours.world.projectiles.lay(
            oag_tables::weapons::Weapon::Bomb,
            oag_core::math::Vec3::ZERO,
            0,
            oag_weapons::projectile::mine::NO_FUSE,
            oag_core::math::Quat::IDENTITY,
        );
        assert!(laid);
        let state = ours.server_state();
        let hash = ours.state_hash();
        assert_eq!(ours.adopt_server_state(&state), Ok(()));
        assert_eq!(ours.state_hash(), hash);
    }

    /// The bytes are a stranger's: whatever they hold, they are taken as a state in range or
    /// refused with the race left as it was, and the race runs on either way.
    #[test]
    fn no_bytes_break_the_race() {
        let ours = sim();
        let state = ours.server_state();
        let hash = ours.state_hash();
        for cut in 0..state.len() {
            let mut race = ours.clone();
            assert!(race.adopt_server_state(&state[..cut]).is_err(), "{cut}");
            assert_eq!(race.state_hash(), hash, "{cut}");
        }
        let mut rng = oag_core::rng::Rng::new(3);
        for round in 0..4_000 {
            let mut bent = state.clone();
            for _ in 0..=rng.next_u32() % 3 {
                let at = rng.next_u32() as usize % bent.len();
                bent[at] = rng.next_u32().to_le_bytes()[0];
            }
            let mut race = ours.clone();
            if race.adopt_server_state(&bent).is_err() {
                assert_eq!(race.state_hash(), hash, "round {round}");
            }
            let setup = SimSetup::headless(oag_race::Mode::SingleRace, 7);
            if round % 40 == 0 {
                let modules = crate::extensions::Prepared::default();
                let mut whole = Box::new(Race::start(setup, ViewSetup::headless(), modules));
                whole.core.sim = race;
                for _ in 0..5 {
                    whole.tick_sim_only(&oag_gameplay::PlayerInputs::none());
                }
            }
        }
    }
}
