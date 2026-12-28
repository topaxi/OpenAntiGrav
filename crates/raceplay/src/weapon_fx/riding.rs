//! Each live projectile's own flare, moved with it once a tick: the view's and a port's.

use super::{FlaresFrom, Riders, WeaponStage, advance_one_flare, effect_up, ride, scales};
use crate::SimRace;
use crate::weapon_poses::missile_flare_anchors;
use oag_core::math::Vec3;
use oag_title::Trigger;
use oag_weapons::projectile::Occupied;

impl WeaponStage<'_> {
    /// Whether the title's Plasma head rides its owner's frame, so a charging bolt's head sits
    /// on the craft's weapon node ([`FlaresFrom::muzzles`]).
    pub(crate) fn head_rides_owner(&self) -> bool {
        self.handles
            .get(Trigger::PlasmaFlare)
            .is_some_and(|effect| effect.rides_owner_frame)
    }

    /// Keeps each live projectile's own flare instance riding it - the
    /// Rocket's [`Trigger::RocketFlare`], the Missile's [`Trigger::MissileFlare`]
    /// - and takes it off the ones that are gone.
    ///
    /// **Recovered, one weapon at a time; see [`flare_effect_for`] for the
    /// map.** `Rocket_Init` (`0x0885cdb8`) and `Missile_Init` (`0x0885a160`)
    /// each attach their own file at launch and ride it for the whole
    /// flight; every emitter involved is [`oag_pob::flags::LOOPING`],
    /// so the authored duration is not a countdown and the effect does not
    /// need re-triggering to outlast it.
    ///
    /// **Gated on the weapon specifically, not on "any live projectile".**
    /// Matching on `kind.is_none()` alone would attach the Rocket's looping
    /// flare to a mine or a bomb the instant it was laid.
    ///
    /// A projectile that stops riding a flare **releases** it, not kills it
    /// (`Psys_ReleaseHandle` with `now != 0`, which `RocketPool_Update`,
    /// `MissilePool_Update` and `Plasmas_Update` all call):
    /// emission stops and the template particles go at once - the missile's
    /// `glow` lives 3600 ticks and the plasma head's 65535 - while the
    /// particles the emitters already put out finish their own lives, so the
    /// smoke outlives the weapon the way it does in the original. That is also the bug the invented rocket trail could not
    /// avoid - it had to drop the whole streak the instant the slot vacated,
    /// or the next projectile to take that slot would have inherited it.
    ///
    /// **A slot's own instance is always detached before that slot can be
    /// reused by a different weapon**, which is what lets one `Option`
    /// stand for either effect without recording which: `place` (`spawn`,
    /// `spawn_guided`, `lay`) only ever takes a slot whose `kind` is already
    /// `None`, and `kind` only turns `None` inside `projectile::step`, which
    /// this method always runs after in the same tick - so a freed slot has
    /// already passed through a `None` tick of its own before it can be
    /// reused, and this method detaches on exactly that tick.
    ///
    /// **Called after `projectile::step`**, so a flare is anchored where its
    /// weapon ended the tick.
    ///
    /// `visit` is every slot with a projectile or a rider ([`Riders::holds`]), walked in slot
    /// order: any other has nothing to attach, move or let go.
    pub(crate) fn advance_projectile_flares(
        &mut self,
        core: &SimRace,
        riders: Riders<'_>,
        from: &FlaresFrom,
        visit: Occupied,
    ) {
        let head_rides_owner = self.head_rides_owner();
        for slot in visit.slots() {
            let projectile = &core.sim.world.projectiles.slots[slot];
            let name = self.flare_due(
                projectile,
                &mut riders.head[slot],
                &mut riders.faded_mine[slot],
            );
            let (primary, orbiting) = match projectile.kind {
                Some(oag_tables::weapons::Weapon::Missile) => {
                    let age = oag_weapons::projectile::MAX_FLIGHT_SECONDS - projectile.lifetime;
                    let (a, b) =
                        missile_flare_anchors(projectile.position, projectile.velocity, age);
                    (a, Some(b))
                }
                // The blade's trail rides the same point as its head, on its
                // own quarter-turned frame - see `Trigger::ShurikenTrail`.
                Some(oag_tables::weapons::Weapon::Shuriken) => {
                    (projectile.position, Some(projectile.position))
                }
                // A charging head sits on the craft's weapon node, its hull's `Ship
                // Muzzle` locator, through the drawn hull's matrix (display roll and
                // lean included), on the source whose head rides its owner's frame
                // (Pulse's PSP file): `plasma.md`, "the head's matrix and node". The
                // bolt itself charges and is released on the same node in the
                // simulation (`oag_weapons::projectile::plasma::muzzle`), so a released
                // head draws where the bolt is, as the original's draws through the
                // bolt's own matrix (`plasma.md`, "the head after the release").
                Some(oag_tables::weapons::Weapon::Plasma)
                    if head_rides_owner && projectile.charge > 0.0 =>
                {
                    (
                        from.muzzles
                            .get(usize::from(projectile.owner))
                            .copied()
                            .flatten()
                            .unwrap_or(projectile.position),
                        None,
                    )
                }
                _ => (projectile.position, None),
            };
            let (orbiting, second) = match projectile.kind {
                Some(oag_tables::weapons::Weapon::Shuriken) => {
                    (orbiting, Some(Trigger::ShurikenTrail))
                }
                // HD's wind-up effect is started beside the head, on the bolt's own
                // matrix (`Plasma_Init`); a title without the trigger rides nothing.
                Some(oag_tables::weapons::Weapon::Plasma) => {
                    (Some(primary), Some(Trigger::PlasmaCharging))
                }
                _ => (orbiting, name),
            };
            // Only the primary anchor ever carries a non-neutral scale - see
            // `plasma_flare_scale`. The Missile's orbiting anchor rides at
            // the stage's own neutral `1.0`, the same as a Rocket or a
            // Shuriken.
            //
            // **The halving condition, worked out from two sites.** `craft+0x6d`
            // is only ever written for the *player's* own craft - camera.md's
            // SELECT-view cycle sets it on "the player craft" alone - so a
            // charging opponent's bolt reads the byte at its own, forever-zero
            // `+0x6d` and never halves; only a *player-owned* charging bolt can.
            // `FlaresFrom::own_hull_hidden` is this engine's own reading of that same
            // byte (`oag_display::CameraView::draws_own_ship`, confidence 82 -
            // raised from 70 once `shield-pickup.md` found a second, independent
            // consumer), inverted (`craft+0x6d == 1` means *hide* the ship, which
            // is `draws_own_ship() == false`) and race-wide rather than per-craft
            // because only the player's own camera can be internal at all.
            let cockpit = projectile.owner == 0 && from.own_hull_hidden;
            let bare_head = self.facts.plasma_head_unscaled
                && projectile.kind == Some(oag_tables::weapons::Weapon::Plasma);
            let (scale, ride_scale) =
                scales(projectile.kind, projectile.charge, cockpit, bare_head);
            // A shot first drawn mid-flight (a network client learns of another person's
            // fire late) is given its effect where it was fired from, and the effect is aged
            // along the flight below: `docs/networking/README.md`, "A fire seen late".
            let late = self.facts.late_flare(projectile, core.sim.dt);
            let back = late.map_or(Vec3::ZERO, |(_, back)| back);
            let fresh = riders.head[slot].is_none();
            let fresh_orbit = riders.orbit[slot].is_none();
            advance_one_flare(
                self.stage,
                self.handles,
                name,
                if fresh { primary - back } else { primary },
                scale,
                &mut riders.head[slot],
            );
            // The rows of the matrix a Plasma's local-space arcs draw through.
            if let Some(instance) = riders.head[slot] {
                ride(self.stage, instance, ride_scale, bare_head && fresh);
            }
            self.pose_laid_glow(projectile, riders.head[slot]);
            // The Rocket's flare frame is its own basis turned `-pi/2` about
            // row 0, so the emitter's `+Y` is the velocity - measured live,
            // `rocket-visuals.md`. Every other rider
            // keeps world up: none of their frames was read.
            if let (Some(oag_tables::weapons::Weapon::Rocket), Some(instance)) =
                (projectile.kind, riders.head[slot])
            {
                let up = projectile.velocity.try_normalize().unwrap_or(Vec3::Y);
                self.stage.orient(instance, up);
            }
            // The blade's head frame is its basis unrotated, so the emitter's
            // `+Y` is the surface normal it rides; its trail frame is turned
            // `-pi/2` about row 0, which puts `+Y` along the velocity, the
            // Rocket's measured case. `Shuriken_Update` `0x08877bdc`.
            if let (Some(oag_tables::weapons::Weapon::Shuriken), Some(instance)) =
                (projectile.kind, riders.head[slot])
            {
                self.stage.orient(
                    instance,
                    projectile.surface.try_normalize().unwrap_or(Vec3::Y),
                );
            }
            // The second anchor: the Missile's orbiting one (see
            // `missile_flare_anchors`) or the Shuriken's trail. `orbiting` is
            // `None` for every other kind, so this rides nothing and only ever
            // tears down a leftover instance from a slot that held one.
            advance_one_flare(
                self.stage,
                self.handles,
                orbiting.and(second),
                orbiting.unwrap_or(primary) - if fresh_orbit { back } else { Vec3::ZERO },
                1.0,
                &mut riders.orbit[slot],
            );
            if let (Some(oag_tables::weapons::Weapon::Shuriken), Some(instance)) =
                (projectile.kind, riders.orbit[slot])
            {
                let up = projectile.velocity.try_normalize().unwrap_or(Vec3::Y);
                self.stage.orient(instance, up);
            }
            // HD's head and wind-up effects emit about the bolt's effect frame, whose
            // `+Y` is the firing craft's backward axis; Pulse's head keeps world up.
            if projectile.kind == Some(oag_tables::weapons::Weapon::Plasma)
                && self.handles.get(Trigger::PlasmaCharging).is_some()
            {
                let up = effect_up(projectile.velocity);
                for instance in [riders.head[slot], riders.orbit[slot]]
                    .into_iter()
                    .flatten()
                {
                    self.stage.orient(instance, up);
                }
            }
            if let Some((ticks, _)) = late {
                let dt = core.sim.dt;
                let riders = [
                    (fresh, riders.head[slot], primary),
                    (fresh_orbit, riders.orbit[slot], orbiting.unwrap_or(primary)),
                ];
                for (fresh, instance, to) in riders {
                    if let (true, Some(instance)) = (fresh, instance) {
                        self.stage.pre_age_riding(instance, ticks, dt, to, self.rng);
                    }
                }
            }
        }
    }
}
