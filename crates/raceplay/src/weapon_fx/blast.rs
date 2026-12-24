//! Which explosion a weapon that went off plays, where, and how: the law the view and a race
//! with no view both call. The screen flash, the rings, the lights and the Plasma's, HD Bomb's
//! and HD Missile's own models are the view's.

use super::{WeaponStage, play_bounce_burst};
use crate::SimRace;
use crate::weapon_fx::{WeaponFacts, bounce_effect_for, up_of};
use oag_core::math::{Quat, Vec3};
use oag_fx::psys;
use oag_title::{BombEffects, Trigger};

/// `Start`'s camera frame: `z` the camera's back axis, `y` the bomb's up with
/// `z` removed, `x = y x z` (`0x00151538`).
pub(crate) fn camera_frame(up: Vec3, back: Vec3) -> [Vec3; 3] {
    let z = back.normalize_or_zero();
    let y = (up - z * up.dot(z)).normalize_or_zero();
    if y == Vec3::ZERO || z == Vec3::ZERO {
        let any = z.try_normalize().unwrap_or(Vec3::Z);
        let y = any.any_orthonormal_vector();
        return [y.cross(any), y, any];
    }
    [y.cross(z), y, z]
}

/// Which explosion a hit plays and where, or `None` for a weapon with no
/// recovered detonation effect - split out so the recovered part can be asserted without a disc to load the effect
/// from.
///
/// - **`Rocket`**: [`Trigger::TrackBlast`] from `Rocket_Update`'s
///   (`0x0885d2a8`) two collision branches, [`Trigger::CraftBlast`] from
///   `Rocket_SpawnCraftExplosion_q` (`0x0886ed34`) on the craft-hit path.
///   A craft hit is drawn at the *struck craft's* own position dropped by
///   [`oag_title::engine_effects::CRAFT_BLAST_DROP`], not at the rocket's impact point; a craft that
///   has since gone inactive falls back to the impact point rather than
///   reading a stale pose.
/// - **`Missile`**: [`Trigger::MissileExplo`] always, whatever it struck -
///   see that constant's doc comment for why there is one file and no
///   drop offset, unlike the Rocket's.
/// - **`Mine`**: [`Trigger::MineExplo`] always, whatever it struck, the
///   same shape as the Missile's - see that constant's doc comment for
///   `Mine_SpawnExplosion`.
/// - **`Cannon`**: [`Trigger::CannonSparks`] when `struck` is `None` - a
///   wall or track hit - and nothing when it is `Some`. `Cannon_UpdateRound`
///   (`0x0886593c`) only calls `Psys_Spawn_q` off its own world-collision
///   raycast; the separate craft-proximity test that produces a `Some`
///   `struck` here (`FUN_088579a8`/`FUN_08857f2c`) applies damage and a
///   sound cue but never spawns a particle effect. See
///   `oag_weapons::projectile::cannon`'s module doc for the full read.
/// - **`Plasma`**: [`Trigger::PlasmaBlast`] always, whatever it struck, the
///   same shape as the Missile's and the Mine's. `Plasmas_Update`
///   (`0x0886b490`) runs one teardown pass over every bolt carrying the
///   destroy bit and calls `Plasma_SpawnDetonation` (`0x0886ac88`) with the
///   bolt's own position for each - a wall hit and a timed-out bolt reach
///   it identically, so there is no split to mirror. **On HD,
///   [`Trigger::PlasmaLightningExpand`] instead** - a different
///   executable's own file; see that constant's doc
///   comment.
/// - **`Bomb`**: [`Trigger::BombSmokering`] always, whatever it struck -
///   `Bomb_Detonate` (`0x088640c8`) calls `BombBlast_Construct`
///   unconditionally on `play_visual`, which every caller in this
///   engine's own fuse/trip paths sets. That is one third of the
///   detonation: the other two are `explosion_hemisphere.vex` and
///   `Bomb_Shockwave.vex`, their own `.vex` models this function cannot
///   carry - the ignition's own Bomb branch spawns those into
///   the [`super::bomb`] pool alongside this effect. See
///   `docs/ghidra/functions/psp-pulse-usa/mine.md` ("the blast's own per-tick animator").
/// - **Everything else**: `None`. Guessing here - playing the Mine's
///   file, or the Rocket's, is exactly the invention `CLAUDE.md` forbids.
pub(crate) fn blast_for(
    core: &SimRace,
    plasma_lightning: bool,
    kind: oag_tables::weapons::Weapon,
    point: Vec3,
    struck: Option<usize>,
) -> Option<(Trigger, Vec3)> {
    match kind {
        oag_tables::weapons::Weapon::Rocket => Some(match struck {
            Some(slot) if core.sim.world.ships[slot].active => (
                Trigger::CraftBlast,
                core.sim.world.ships[slot].physics.body.position
                    - Vec3::Y * oag_title::engine_effects::CRAFT_BLAST_DROP,
            ),
            // A craft that has gone inactive since the hit falls back to
            // the impact point rather than reading a stale pose - still
            // its own effect, because what was struck is what chose the
            // file.
            Some(_) => (Trigger::CraftBlast, point),
            None => (Trigger::TrackBlast, point),
        }),
        oag_tables::weapons::Weapon::Missile => Some((Trigger::MissileExplo, point)),
        oag_tables::weapons::Weapon::Mine => Some((Trigger::MineExplo, point)),
        oag_tables::weapons::Weapon::Bomb => Some((Trigger::BombSmokering, point)),
        // `DisruptorExplo_Construct` (`0x0885a2c8`) at the hit matrix, at a hit and at the
        // bolt's timeout alike (`psp-pure-usa/weapon-effects.md`). A title whose table
        // answers no such trigger plays nothing.
        oag_tables::weapons::Weapon::Disruptor => Some((Trigger::DisruptorExplo, point)),
        // `FUN_08870c78`, the blade's teardown: a fuse running out and a
        // craft hit both reach it.
        oag_tables::weapons::Weapon::Shuriken => Some((Trigger::ShurikenExpire, point)),
        oag_tables::weapons::Weapon::Cannon if struck.is_none() => {
            Some((Trigger::CannonSparks, point))
        }
        // HD plays its own file, `WO_PLASMA_LIGHTNING_EXPAND` -
        // `WeaponExplosions_Start`, not `Plasma_SpawnDetonation`'s
        // `WO_PLASMA_FLASH`. `WO_PLASMA_LIGHTNING_COLLAPSE`, the other
        // half of HD's pair, fires later and is not from here - see
        // the view's `advance_plasma_blast_models`.
        oag_tables::weapons::Weapon::Plasma => Some((
            if plasma_lightning {
                Trigger::PlasmaLightningExpand
            } else {
                Trigger::PlasmaBlast
            },
            point,
        )),
        _ => None,
    }
}

/// The velocity a craft blast is handed as it spawns: the struck craft's own, on a title
/// whose spawn writes it (`oag_title::Effects::craft_blast_carry`). The blast stays where
/// it was spawned; each particle carries this times its emitter's `+0x4d0`, so the cloud
/// travels with the craft and, under its drag, falls behind it
/// (`docs/ghidra/functions/ps3-hdfury-eu/rocket-craft-blast.md`).
pub(crate) fn craft_blast_velocity(
    core: &SimRace,
    facts: WeaponFacts,
    trigger: Trigger,
    struck: Option<usize>,
) -> Option<Vec3> {
    if !facts.craft_blast_carry || trigger != Trigger::CraftBlast {
        return None;
    }
    let slot = struck?;
    let ship = &core.sim.world.ships[slot];
    let own = ship.physics.body.linear_velocity;
    let forced = facts.forced_blast_velocity.filter(|&(at, _)| at == slot);
    ship.active
        .then_some(forced.map_or(own, |(_, velocity)| velocity))
}

impl WeaponStage<'_> {
    /// A detonation's effect at `at`, carrying `carried`. Nothing when it did not load.
    pub(crate) fn play_blast(
        &mut self,
        trigger: Trigger,
        at: Vec3,
        carried: Option<Vec3>,
    ) -> Option<psys::Playing> {
        let effect = self.handles.get(trigger).cloned()?;
        // Neutral severity: the field the collision sparks derive from an
        // impulse is the *hull's*, and nothing on the rocket path has been
        // read as feeding it. See `oag_fx::sparks::severity`.
        match carried {
            Some(velocity) => self.stage.play_carried(&effect, at, 1.0, velocity),
            None => self.stage.play(&effect, at, 1.0),
        }
    }

    /// The wall burst of a projectile that bounced this tick. Looked up per projectile because
    /// two weapons bounce and they play different files (see [`bounce_effect_for`]); one whose
    /// file did not load plays nothing and does not fall back to the other's.
    pub(crate) fn play_bounce(&mut self, projectile: &oag_weapons::projectile::Projectile) {
        let Some(effect) = bounce_effect_for(projectile.kind)
            .and_then(|trigger| self.handles.get(trigger))
            .cloned()
        else {
            return;
        };
        play_bounce_burst(self.stage, &effect, projectile);
    }

    /// A detonation at `at`: the smoke ring, [`BombEffects::ring_drop`] under it and square to
    /// the road, and the rays at the blast itself, in the frame that faces the camera (`back` is the camera's back axis). Returns
    /// the ring; `age_ticks` is how long ago it went off, which the rays are aged by here and
    /// the ring by the caller.
    pub(crate) fn play_bomb_blast(
        &mut self,
        core: &SimRace,
        law: BombEffects,
        at: Vec3,
        orientation: Quat,
        age_ticks: u32,
        back: Vec3,
    ) -> Option<psys::Playing> {
        let up = up_of(orientation);
        if let Some(effect) = self.handles.get(Trigger::BombRays).cloned()
            && let Some(rays) = self.stage.play(&effect, at, 1.0)
        {
            let [_, facing, _] = camera_frame(up, back);
            self.stage.orient_surface(rays, facing);
            self.stage.pre_age(rays, age_ticks, core.sim.dt, self.rng);
        }
        let effect = self.handles.get(Trigger::BombSmokering).cloned()?;
        let ring = self.stage.play(&effect, at - up * law.ring_drop, 1.0)?;
        self.stage.orient_surface(ring, up);
        Some(ring)
    }
}
