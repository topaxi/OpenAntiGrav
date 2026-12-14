//! A stand-in for `oag_gameplay::Ship` and `World`, for this crate's own tests.
//!
//! The real ones live in a crate above this one, which cannot be a
//! dev-dependency without compiling this crate twice. These carry the same
//! field names and defaults as the parts of `Ship` and `World` a weapon reads,
//! so a test reads the way it did when it named the real ones.

use oag_core::math::Vec3;
use oag_physics::params::Dimensions;
use oag_physics::{Handling, ShipState};

use crate::disruption::Disruption;
use crate::projectile::Projectiles;
use crate::{Craft, MAX_SHIPS};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ship {
    pub physics: ShipState,
    pub handling: Handling,
    pub standing: oag_race::Standing,
    pub pending_slowdown: f32,
    pub pending_thrust_scale: f32,
    pub quake_lift: f32,
    pub disruption: Disruption,
    pub muzzle: Option<Vec3>,
    pub track_up: Option<Vec3>,
    pub heavy_cannon: bool,
    pub damage_multiplier: f32,
    pub slow_down_multiplier: f32,
    pub blast_force_multiplier: f32,
    pub active: bool,
}

impl Default for Ship {
    fn default() -> Self {
        Self {
            physics: ShipState::default(),
            handling: Handling::ZERO,
            standing: oag_race::Standing::default(),
            pending_slowdown: 0.0,
            pending_thrust_scale: 1.0,
            quake_lift: 0.0,
            disruption: Disruption::default(),
            muzzle: None,
            track_up: None,
            heavy_cannon: false,
            damage_multiplier: 1.0,
            slow_down_multiplier: 1.0,
            blast_force_multiplier: 1.0,
            active: false,
        }
    }
}

impl Craft for Ship {
    fn active(&self) -> bool {
        self.active
    }
    fn heavy_cannon(&self) -> bool {
        self.heavy_cannon
    }
    fn damage_multiplier(&self) -> f32 {
        self.damage_multiplier
    }

    fn slow_down_multiplier(&self) -> f32 {
        self.slow_down_multiplier
    }

    fn blast_force_multiplier(&self) -> f32 {
        self.blast_force_multiplier
    }
    fn physics(&self) -> &ShipState {
        &self.physics
    }
    fn physics_mut(&mut self) -> &mut ShipState {
        &mut self.physics
    }
    fn dimensions(&self) -> Dimensions {
        self.handling.dimensions
    }
    fn pending_slowdown(&self) -> f32 {
        self.pending_slowdown
    }
    fn pending_slowdown_mut(&mut self) -> &mut f32 {
        &mut self.pending_slowdown
    }
    fn quake_lift(&self) -> f32 {
        self.quake_lift
    }
    fn quake_lift_mut(&mut self) -> &mut f32 {
        &mut self.quake_lift
    }
    fn pending_thrust_scale_mut(&mut self) -> &mut f32 {
        &mut self.pending_thrust_scale
    }
    fn disruption(&self) -> &Disruption {
        &self.disruption
    }
    fn disruption_mut(&mut self) -> &mut Disruption {
        &mut self.disruption
    }
    fn muzzle(&self) -> Option<Vec3> {
        self.muzzle
    }
    fn progress(&self) -> Option<f32> {
        self.standing.progress
    }
    fn track_up(&self) -> Option<Vec3> {
        self.track_up
    }
    fn course_index(&self) -> Option<u32> {
        self.standing.course_index
    }
}

/// The field and the projectile pool, as `oag_gameplay::World` holds them.
pub(crate) struct World {
    pub ship_count: u8,
    pub ships: [Ship; MAX_SHIPS],
    pub projectiles: Projectiles,
}

impl World {
    pub fn new(_seed: u64) -> Self {
        Self {
            ship_count: 0,
            ships: [Ship::default(); MAX_SHIPS],
            projectiles: Projectiles::new(),
        }
    }
}
