//! The weapon lights of a title whose table says its own
//! ([`oag_title::weapon_lights::WeaponLights`]): every record linear, with no exponent.
//!
//! A light that lasts is read each frame off what is flying. One that starts at an event and
//! runs its own clock is a [`Flash`], started where the event is and aged once a tick.
//!
//! # What is chosen, not measured
//!
//! - **The per-draw cap.** These are appended after the engines' and are never dropped by the
//!   six-light selection, where the original puts them in the same candidate list in an
//!   unread order.
//! - **A one-submission light lasts one tick.** Whether the original's reaches a drawn frame is
//!   unread.

use oag_core::math::Vec3;
use oag_mesh_render::mesh_render::SpuLight;
use oag_tables::weapons::Weapon;
use oag_title::weapon_lights::{BombEnvelope, Light, Timed, WeaponLights};

use super::record;
use crate::{Race, RaceView, SimRace};

/// Timed lights alive at once. More are dropped.
pub(crate) const FLASHES: usize = 16;

/// What started a [`Flash`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlashKind {
    Bomb,
    RocketWall,
    RocketCraft,
    PlasmaLaunch,
    PlasmaBlast,
}

/// A light with its own clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Flash {
    pub(crate) kind: FlashKind,
    pub(crate) position: Vec3,
    pub(crate) age: f32,
}

/// The falloff exponent of every record here: linear.
const LINEAR: f32 = 1.0;

fn linear(position: Vec3, light: Light, range: f32) -> SpuLight {
    record(position, light.colour, range, LINEAR)
}

fn steady(position: Vec3, light: Light) -> SpuLight {
    linear(position, light, light.range)
}

/// `(1 - t / seconds)^2`, `0.0` once the life is over.
fn squared_fade(age: f32, seconds: f32) -> f32 {
    let left = (1.0 - age / seconds).max(0.0);
    left * left
}

/// The blast's two lights at `age`, none once it is over.
pub(crate) fn bomb_records(
    table: &WeaponLights,
    position: Vec3,
    age: f32,
) -> Option<[SpuLight; 2]> {
    let bomb = table.bomb;
    let (x, s) = match bomb.envelope {
        BombEnvelope::Squared { seconds } => {
            let s = squared_fade(age, seconds);
            (s, s)
        }
        BombEnvelope::HdPhases => super::bomb_envelope(age),
    };
    if s <= 0.0 {
        return None;
    }
    let mut near = bomb.near;
    near.colour[1] += bomb.green_rise * x;
    Some([
        linear(position, near, near.range * s),
        linear(position, bomb.far, bomb.far.range * s),
    ])
}

/// A blast whose range is `range * (1 - t / seconds)^2`.
pub(crate) fn fading_record(position: Vec3, timed: Timed, age: f32) -> Option<SpuLight> {
    let f = squared_fade(age, timed.seconds);
    (f > 0.0).then(|| linear(position, timed.light, timed.light.range * f))
}

/// A blast whose range is `range * (1 - (t / seconds)^2)`.
pub(crate) fn plasma_blast_record(position: Vec3, timed: Timed, age: f32) -> Option<SpuLight> {
    let p = age / timed.seconds;
    (p < 1.0).then(|| linear(position, timed.light, timed.light.range * (1.0 - p * p)))
}

/// The two Quake lights for a wave whose ends are `left` and `right` and whose road faces `up`.
pub(crate) fn quake_records(
    table: &WeaponLights,
    left: Vec3,
    right: Vec3,
    up: Vec3,
) -> [SpuLight; 2] {
    let quake = table.quake;
    let centre = (left + right) * 0.5;
    let forward = (right - left).cross(up).normalize_or_zero();
    [
        steady(centre + up * quake.lift, quake.high),
        steady(centre + forward * quake.back, quake.trailing),
    ]
}

/// The record of one flash, none once it is over.
fn flash_records(table: &WeaponLights, flash: Flash) -> [Option<SpuLight>; 2] {
    let at = flash.position;
    match flash.kind {
        FlashKind::Bomb => match bomb_records(table, at, flash.age) {
            Some([near, far]) => [Some(near), Some(far)],
            None => [None, None],
        },
        FlashKind::RocketWall => [fading_record(at, table.rocket_wall, flash.age), None],
        FlashKind::RocketCraft => [Some(steady(at, table.rocket_craft)), None],
        FlashKind::PlasmaLaunch => [Some(steady(at, table.plasma_launch)), None],
        FlashKind::PlasmaBlast => [plasma_blast_record(at, table.plasma_blast, flash.age), None],
    }
}

impl RaceView {
    /// Starts the timed light of a detonation, on a title whose table has one.
    pub(crate) fn raise_blast_lights(
        &mut self,
        core: &SimRace,
        kind: Weapon,
        at: Vec3,
        struck: Option<usize>,
        age_ticks: u32,
    ) {
        let flash = match (kind, struck) {
            (Weapon::Bomb, _) => FlashKind::Bomb,
            (Weapon::Rocket, None) => FlashKind::RocketWall,
            (Weapon::Rocket, Some(_)) => FlashKind::RocketCraft,
            (Weapon::Plasma, _) => FlashKind::PlasmaBlast,
            _ => return,
        };
        #[expect(clippy::cast_precision_loss, reason = "at most a few seconds of ticks")]
        let age = age_ticks as f32 * core.sim.dt;
        self.start_light_flash(flash, at, age);
    }

    /// Starts a flash, `age` seconds in. Nothing on a title with no table, past [`FLASHES`], or
    /// past the track blast's own pool.
    pub(crate) fn start_light_flash(&mut self, kind: FlashKind, position: Vec3, age: f32) {
        let Some(table) = self.weapon_lights else {
            return;
        };
        if kind == FlashKind::RocketWall {
            let alive = self.light_flashes.iter().flatten();
            if alive.filter(|flash| flash.kind == kind).count() >= table.rocket_walls {
                return;
            }
        }
        if let Some(free) = self.light_flashes.iter_mut().find(|slot| slot.is_none()) {
            *free = Some(Flash {
                kind,
                position,
                age,
            });
        }
    }

    /// Ages every flash one tick and frees the spent ones. A one-submission light is drawn by
    /// the one tick that started it.
    pub(crate) fn advance_light_flashes(&mut self, dt: f32) {
        let Some(table) = self.weapon_lights else {
            return;
        };
        for slot in &mut self.light_flashes {
            let Some(flash) = slot else { continue };
            flash.age += dt;
            let life = match flash.kind {
                FlashKind::Bomb => match table.bomb.envelope {
                    BombEnvelope::Squared { seconds } => seconds,
                    BombEnvelope::HdPhases => super::BOMB_HD_SECONDS,
                },
                FlashKind::RocketWall => table.rocket_wall.seconds,
                FlashKind::RocketCraft | FlashKind::PlasmaLaunch => dt,
                FlashKind::PlasmaBlast => table.plasma_blast.seconds,
            };
            if flash.age > life + dt * 0.5 {
                *slot = None;
            }
        }
    }
}

impl Race {
    /// Where a Plasma's ball is this frame: on its craft's weapon node while it charges, on the
    /// bolt after.
    pub(super) fn plasma_ball_at(
        &self,
        slot: usize,
        projectile: &oag_weapons::projectile::Projectile,
    ) -> Vec3 {
        (projectile.charge > 0.0)
            .then(|| {
                self.view
                    .muzzle_of(&self.core, usize::from(projectile.owner))
            })
            .flatten()
            .unwrap_or_else(|| self.projectile_position_between(slot, projectile))
    }

    /// Whether `slot`'s shield shell is drawn: raised, and not seen from inside the hull, where the
    /// cockpit sphere stands in for it and raises no light.
    fn draws_shield_shell(&self, slot: usize) -> bool {
        self.shield_of(slot).visible() && !self.view.hides_hull_of(&self.core, slot)
    }

    /// Every weapon light of a title with a table, but the Cannon muzzle's, which needs the
    /// hulls ([`Self::cannon_muzzle_lights`]).
    pub(super) fn table_weapon_lights(&self, table: &WeaponLights) -> Vec<SpuLight> {
        let mut lights = Vec::new();
        let projectiles = &self.core.sim.world.projectiles.slots;
        for (slot, projectile) in projectiles.iter().enumerate() {
            let at = || self.projectile_position_between(slot, projectile);
            match projectile.kind {
                Some(Weapon::Rocket) => lights.push(steady(at(), table.rocket_flight)),
                Some(Weapon::Missile) => lights.extend(
                    self.missile_head_points(projectile, at())
                        .map(|head| steady(head, table.missile_head)),
                ),
                Some(Weapon::Plasma) => {
                    lights.push(steady(
                        self.plasma_ball_at(slot, projectile),
                        table.plasma_ball,
                    ));
                }
                Some(Weapon::Cannon) => lights.push(steady(at(), table.cannon_round)),
                _ => {}
            }
        }
        lights.extend(
            self.view
                .hd_missile_blasts
                .iter()
                .flatten()
                .filter_map(|blast| fading_record(blast.position, table.missile_blast, blast.age)),
        );
        lights.extend(
            self.leach_drain_points()
                .map(|at| steady(at, table.leach_beam)),
        );
        if self.core.sim.zone_battle().is_none() {
            lights.extend(
                (0..usize::from(self.core.sim.ship_count()))
                    .filter(|&slot| {
                        self.core.sim.ship_active(slot) && self.draws_shield_shell(slot)
                    })
                    .map(|slot| {
                        let craft = self.view.ship_model_matrix_of(&self.core, slot);
                        let up = craft.y_axis.truncate().normalize_or_zero();
                        steady(
                            craft.w_axis.truncate() + up * table.shield_lift,
                            table.shield,
                        )
                    }),
            );
        }
        if self.core.sim.world.quake.is_some() {
            for wave in self.view.quake_surface_drawn(&self.core) {
                let point = |v: [f32; 4]| Vec3::new(v[0], v[1], v[2]);
                let (left, right) = (point(wave.point_a), point(wave.point_b));
                if left != right {
                    lights.extend(quake_records(table, left, right, point(wave.up)));
                }
            }
        }
        lights.extend(
            self.view
                .light_flashes
                .iter()
                .flatten()
                .flat_map(|&flash| flash_records(table, flash))
                .flatten(),
        );
        lights
    }

    /// The light at the muzzle of each Cannon round inside the flash window, for a title with a
    /// table. Empty under the switches that silence every weapon light.
    #[must_use]
    pub(crate) fn cannon_muzzle_lights(&self, draw: &crate::weapons::CannonDraw) -> Vec<SpuLight> {
        let Some(table) = self.view.weapon_lights.filter(|_| self.weapon_lights_on()) else {
            return Vec::new();
        };
        self.core
            .sim
            .flashing_cannon_rounds()
            .filter_map(|(_, projectile)| {
                let (position, axes) = self.cannon_muzzle_matrix(draw, projectile)?;
                Some(steady(
                    position + axes[1] * table.muzzle_ahead,
                    table.cannon_muzzle,
                ))
            })
            .collect()
    }
}
