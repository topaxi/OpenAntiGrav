//! The weapons' flares, played on the particle stage off the race's own state. Plain effect
//! state (`oag_fx::psys`), so a renderer of its own draws what the desktop's does off the same
//! ticks: the view calls these with its own stage, and a race without the `view` feature holds
//! one ([`port`]) that a port arms with [`Race::set_weapon_effects`].
//!
//! **Nothing here is simulation state.** A port's particle positions are its own sample: the
//! stage draws every instance's jitter from one generator, and the desktop plays effects on its
//! stage that a port does not.

use oag_core::Rng;
use oag_core::math::{Mat4, Quat, Vec3};
use oag_fx::psys;
use oag_gameplay::MAX_SHIPS;
use oag_weapons::projectile::{MAX_PROJECTILES, Occupied};

use crate::handles::EffectHandles;
use crate::{Race, SimRace};

pub mod absorb;
pub(crate) mod blast;
pub mod bomb;
pub(crate) mod disruptor;
mod flares;
pub(crate) mod flash;
mod glow;
pub(crate) mod leach;
#[cfg(not(feature = "view"))]
pub mod placed;
pub mod plasma;
#[cfg(not(feature = "view"))]
pub(crate) mod port;
pub(crate) mod quake;
pub(crate) mod repulsor;
mod riding;
pub mod shield;
pub(crate) mod sparks;

pub(crate) use flares::*;
pub(crate) use glow::up_of;

/// What a title says about how its weapons' effects play.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WeaponFacts {
    /// `oag_title::Effects::plasma_head_unscaled`.
    pub(crate) plasma_head_unscaled: bool,
    /// `oag_title::Effects::bomb_effects`.
    pub(crate) bomb_effects: Option<oag_title::BombEffects>,
    /// `oag_title::Effects::mine_glow`.
    pub(crate) mine_glow: Option<oag_title::MineGlow>,
    /// Whether the Plasma's detonation is HD's lightning pair.
    pub(crate) plasma_lightning: bool,
    /// `oag_title::Effects::craft_blast_carry`.
    pub(crate) craft_blast_carry: bool,
    /// A struck craft's velocity a verification aid forced (`Race::force_struck_velocity`).
    pub(crate) forced_blast_velocity: Option<(usize, Vec3)>,
}

/// The stage a weapon effect plays on and what it plays, borrowed from whoever holds them.
pub(crate) struct WeaponStage<'a> {
    pub(crate) stage: &'a mut psys::Stage,
    /// The stage's generator, not the simulation's.
    pub(crate) rng: &'a mut Rng,
    pub(crate) handles: &'a EffectHandles,
    pub(crate) facts: WeaponFacts,
}

/// What the bounce and the blast read off the projectile pool before
/// `oag_weapons::projectile::step` runs.
pub(crate) struct BeforeProjectileStep {
    /// The slots in use. What the rest holds of a free one is `Projectile::default()`'s, as the
    /// slot itself does: whatever ends a projectile resets its slot.
    pub(crate) flying: Occupied,
    /// Each slot's bounce count, for the bounce burst and the two bounce cues: a bounce never
    /// stops a projectile, so it never reaches `impacts` and the only way to see one is to
    /// compare this counter before and after.
    pub(crate) bounces: [u8; MAX_PROJECTILES],
    /// Each slot's orientation, for the Bomb's blast: a detonated slot resets to
    /// `Projectile::default()` inside `step` (`Quat::IDENTITY`), so the frozen pose a laid Bomb
    /// detonated with has to be read before that happens. `impacts` is slot-indexed the same
    /// way. Read for every slot rather than gated on `kind == Bomb`, since nothing here is on
    /// the determinism-hashed path.
    pub(crate) orientations: [Quat; MAX_PROJECTILES],
}

impl BeforeProjectileStep {
    pub(crate) fn of(world: &oag_gameplay::World) -> Self {
        let flying = world.projectiles.occupied();
        let mut before = Self {
            flying,
            bounces: [0; MAX_PROJECTILES],
            orientations: [Quat::IDENTITY; MAX_PROJECTILES],
        };
        for slot in flying.slots() {
            let projectile = &world.projectiles.slots[slot];
            before.bounces[slot] = projectile.bounces;
            before.orientations[slot] = projectile.orientation;
        }
        before
    }
}

/// Each projectile slot's flare instances: the head's, and the second one (the Missile's
/// orbiting anchor, the Shuriken's trail).
pub(crate) struct Riders<'a> {
    pub(crate) head: &'a mut [Option<psys::Playing>; MAX_PROJECTILES],
    pub(crate) orbit: &'a mut [Option<psys::Playing>; MAX_PROJECTILES],
    /// A laid Mine's first glow, fading since the swap to the fast one.
    pub(crate) faded_mine: &'a mut [Option<psys::Playing>; MAX_PROJECTILES],
}

impl Riders<'_> {
    /// Whether `slot` still holds an instance, of a projectile that may be gone.
    pub(crate) fn holds(&self, slot: usize) -> bool {
        self.head[slot].is_some() || self.orbit[slot].is_some() || self.faded_mine[slot].is_some()
    }

    /// The slots [`Self::holds`] answers for.
    #[cfg(feature = "view")]
    pub(crate) fn held(&self) -> Occupied {
        let mut held = Occupied::default();
        for slot in 0..MAX_PROJECTILES {
            held.set(slot, self.holds(slot));
        }
        held
    }
}

/// What a flare's place takes from the picture rather than the simulation.
pub(crate) struct FlaresFrom {
    /// Each craft's `Ship Muzzle` locator in world space, filled for the owners of a charging
    /// bolt on a title whose head rides them ([`WeaponStage::head_rides_owner`]).
    pub(crate) muzzles: [Option<Vec3>; MAX_SHIPS],
    /// Whether the view hides the player's own hull (the cockpit): their charging bolt's head
    /// plays at half size.
    pub(crate) own_hull_hidden: bool,
}

/// The owners of a charging bolt in `flying`, whose muzzle [`FlaresFrom::muzzles`] takes.
pub(crate) fn charging_owners(
    core: &SimRace,
    flying: Occupied,
) -> impl Iterator<Item = usize> + '_ {
    core.sim
        .world
        .projectiles
        .among(flying)
        .filter(|p| p.kind == Some(oag_tables::weapons::Weapon::Plasma) && p.charge > 0.0)
        .map(|p| usize::from(p.owner))
}

/// The `+Y` the Plasma's head and wind-up effects emit about: the bolt's effect frame
/// keeps the firing craft's backward axis there, from the press to the detonation (the
/// live object's `+0xb0` rows, `docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "The bolt's
/// two frames"). The release effect rides the muzzle node's own matrix instead, whose `+Y`
/// is the craft's up.
pub(crate) fn effect_up(heading: Vec3) -> Vec3 {
    (-heading).try_normalize().unwrap_or(Vec3::Y)
}

impl Race {
    /// A weapon that went off at `point`, on to whichever draws it: the view's (or a network
    /// client's journal), or the port's stage.
    pub(crate) fn explode(
        &mut self,
        kind: oag_tables::weapons::Weapon,
        point: Vec3,
        struck: Option<usize>,
        orientation: Quat,
    ) {
        #[cfg(feature = "view")]
        crate::stage::stage!(self).note_blast(&self.core, kind, point, struck, orientation);
        #[cfg(not(feature = "view"))]
        if !self.quiet {
            self.fx
                .weapons
                .ignite_blast(&self.core, kind, point, struck, orientation);
        }
    }

    /// The pool the race's particle effects play in: a port draws every instance with one
    /// [`psys::Stage::extend_vertices`]. The vertices' UVs are into the library's sprite sheet,
    /// so a renderer that cannot bind it whole cuts out each emitter's `sheet_rect`.
    #[must_use]
    pub fn stage(&self) -> &psys::Stage {
        #[cfg(feature = "view")]
        return &self.view.stage;
        #[cfg(not(feature = "view"))]
        return self.fx.weapons.stage();
    }

    /// Each projectile slot's flare handles, head then second anchor, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn flare_handles_for_tests(&self) -> Vec<[Option<psys::Playing>; 2]> {
        #[cfg(feature = "view")]
        let (head, orbit) = (
            &self.view.projectile_flare,
            &self.view.projectile_flare_orbit,
        );
        #[cfg(not(feature = "view"))]
        let (head, orbit) = self.fx.weapons.handles();
        head.iter()
            .zip(orbit)
            .map(|(&head, &orbit)| [head, orbit])
            .collect()
    }

    /// The Quake fire's handles, one a front, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn quake_handles_for_tests(&self) -> [Option<psys::Playing>; 2] {
        #[cfg(feature = "view")]
        return self.view.quake_effect;
        #[cfg(not(feature = "view"))]
        return self.fx.weapons.quake_handles();
    }

    /// Each Repulsor's field model this tick: matrix, alpha and age.
    #[must_use]
    pub fn repulsor_field_draws(
        &self,
    ) -> [Option<(Mat4, f32, f32)>; oag_weapons::projectile::repulser::POOL_SIZE] {
        #[cfg(feature = "view")]
        return self.repulser_field_draws();
        #[cfg(not(feature = "view"))]
        return self.fx.weapons.repulsor_draws(&self.core);
    }

    /// Each Repulsor pool slot's effect instances, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn repulsor_handles_for_tests(
        &self,
    ) -> [[Option<psys::Playing>; 4]; oag_weapons::projectile::repulser::POOL_SIZE] {
        #[cfg(feature = "view")]
        return self.view.repulsors.effects;
        #[cfg(not(feature = "view"))]
        return self.fx.weapons.repulsor_handles();
    }

    /// Every locked LeachBeam's ribbon for this picture, one triangle strip, widened along the
    /// camera's `right` and `up` - see [`oag_fx::beam::build`].
    #[must_use]
    pub fn leach_ribbon_vertices(&self, right: Vec3, up: Vec3) -> Vec<oag_mesh::mesh::GpuVertex> {
        #[cfg(feature = "view")]
        return self.leach_beam_ribbon_vertices(right, up);
        #[cfg(not(feature = "view"))]
        return self.fx.weapons.leach_vertices(&self.core, right, up);
    }

    /// Each grid slot's charge effect, then each beam's energy effect, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn leach_handles_for_tests(&self) -> Vec<Option<psys::Playing>> {
        #[cfg(feature = "view")]
        let leeches = &self.view.leeches;
        #[cfg(not(feature = "view"))]
        let leeches = self.fx.weapons.leeches();
        leeches
            .charge
            .iter()
            .chain(&leeches.energy)
            .copied()
            .collect()
    }

    /// The screen wash this picture, if one runs: rgba, added over the picture.
    #[must_use]
    pub fn screen_flash_colour(&self) -> Option<[f32; 4]> {
        #[cfg(feature = "view")]
        return self.view.screen_flash.as_ref().and_then(|f| f.colour());
        #[cfg(not(feature = "view"))]
        return self.fx.weapons.flash_colour();
    }
}
