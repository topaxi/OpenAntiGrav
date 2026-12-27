use super::*;
use crate::weapon_fx::bomb::{
    BOMB_BLAST_SLOTS, BlastKind, BombBlast, BombBlastDraw, GASEOUS_SCALE, HEMISPHERE_SCALE,
    SHIP_SHOCKWAVE_ALPHA, SHIP_SHOCKWAVE_SCALE,
};

/// The two `.vex` files the blast's own detonation loads, grouped into one
/// field the same way [`blast_models::PlasmaBlastModels`] groups its own
/// three.
#[derive(Debug, Clone, Default)]
pub struct BombBlastModels {
    /// `Data\Weapons\explosion_hemisphere.vex`.
    pub hemisphere: Option<Model>,
    /// `Data\Weapons\Bomb_Shockwave.vex`.
    pub shockwave: Option<Model>,
    /// The Repulser's field model, `Data\Weapons\pulse_repulsorwave.vex` - not
    /// the Bomb's, but the same kind of thing (an eased, faded, view-side ring),
    /// and it rides this container rather than a seventh element of every
    /// weapon tuple from `load.rs` to `Scene::new`, all of which sit at their
    /// line ceilings. Played by [`super::repulser_field`].
    pub repulser_field: Option<Model>,
    /// A destroyed craft's gaseous flash (`oag_title::destroyed::DestroyedCraft::gaseous_flash`):
    /// the same kind of eased, faded, view-side object, in the same pool.
    pub gaseous: Option<Model>,
    /// The magstrip effect's two models, `[MagEffect1, MagEffect2]` - riding
    /// this container for the Repulser field's own reason above. Played by
    /// [`super::mag_floor_fx`].
    pub mag_floor: [Option<Model>; 2],
    /// HD's blast set, riding this container for the Repulser field's reason:
    /// a fireball and its white core, the bloom disc and one ring, in
    /// [`oag_title::weapons::HdBombBlast`]'s order, then the laid bomb's halo,
    /// then the Missile's explosion (`missile_blast`, which has no container of
    /// its own for the same reason). Played by [`hd`] and `missile_blast`.
    pub hd: [Option<Model>; 6],
    /// The laid Mine's halo, riding this container for the same reason. Played by
    /// [`super::mine_halo`].
    pub mine_halo: Option<Model>,
    /// Detonator's own object parts, riding this container for the same reason. Drawn by
    /// [`super::detonator_models`].
    pub detonator: super::detonator_models::DetonatorModels,
    /// Zone Battle's Light Barrier models, riding this container for the same reason. Drawn by
    /// [`super::light_barrier_models`].
    pub light_barrier: super::light_barrier_models::LightBarrierModels,
}

/// The drawable pools [`Scene`] builds from a [`BombBlastModels`].
#[derive(Debug)]
pub(crate) struct BombBlastDrawables {
    pub(crate) hemisphere: Vec<Drawable>,
    pub(crate) shockwave: Vec<Drawable>,
    /// One per pool slot - see [`BombBlastModels::repulser_field`].
    pub(crate) repulser_field: Vec<Drawable>,
    /// One per pool slot - see [`BombBlastModels::gaseous`].
    pub(crate) gaseous: Vec<Drawable>,
    /// One per ship slot - see [`BombBlastModels::mag_floor`].
    pub(crate) mag_floor: [Vec<Drawable>; 2],
    /// HD's blast: one drawable per pool slot for each of the first three
    /// models, and [`hd::RIPPLES`] + 1 of the ring's per slot (the first ring
    /// and the seven ripples), in slot order. See [`hd`].
    pub(crate) hd: HdDrawables,
    /// Detonator's object parts, see [`BombBlastModels::detonator`].
    pub(crate) detonator: super::detonator_models::DetonatorDrawables,
    /// Zone Battle's Light Barriers, see [`BombBlastModels::light_barrier`].
    pub(crate) light_barrier: super::light_barrier_models::LightBarrierDrawables,
}

/// [`BombBlastDrawables::hd`]'s pools.
#[derive(Debug)]
pub(crate) struct HdDrawables {
    pub(crate) fireball: Vec<Drawable>,
    pub(crate) core: Vec<Drawable>,
    pub(crate) bloom: Vec<Drawable>,
    /// `hd::SLOTS * (hd::RIPPLES + 1)`: a blast's rings are indices
    /// `slot * 8 ..`, the first ring at `+ 0`.
    pub(crate) rings: Vec<Drawable>,
    /// One per projectile slot: a laid bomb's halo, drawn while it waits.
    pub(crate) halo: Vec<Drawable>,
    /// One per projectile slot: a laid mine's halo, `mine_halo`.
    pub(crate) mine_halo: Vec<Drawable>,
    /// One per `missile_blast::SLOTS`: the Missile's explosion, each with its
    /// own node clock.
    pub(crate) missile: Vec<Drawable>,
}

impl BombBlastDrawables {
    /// Builds both pools with `build_one` - `Scene::new`'s own
    /// `weapon_drawables` closure, reused so this pool is built exactly like
    /// the Rocket's, the Mine's, the Bomb's own body and the Cannon round's.
    pub(crate) fn build(
        models: BombBlastModels,
        mut build_one: impl FnMut(Option<Model>) -> Result<Vec<Drawable>>,
        mut build_sized: impl FnMut(Option<Model>, usize) -> Result<Vec<Drawable>>,
    ) -> Result<Self> {
        Ok(Self {
            light_barrier: super::light_barrier_models::LightBarrierDrawables::build(
                models.light_barrier,
                &mut build_sized,
            )?,
            detonator: super::detonator_models::DetonatorDrawables::build(
                models.detonator,
                build_sized,
            )?,
            hemisphere: build_one(models.hemisphere)?,
            shockwave: build_one(models.shockwave)?,
            repulser_field: build_one(models.repulser_field)?,
            gaseous: build_one(models.gaseous)?,
            mag_floor: {
                let [first, second] = models.mag_floor;
                // A pool per ship, not per projectile: every craft builds one
                // effect and nothing else does.
                let mut per_ship = |model| {
                    build_one(model).map(|mut pool: Vec<Drawable>| {
                        pool.truncate(oag_weapons::MAX_SHIPS);
                        pool
                    })
                };
                [per_ship(first)?, per_ship(second)?]
            },
            hd: {
                let [fireball, core, bloom, ring, halo, missile] = models.hd;
                let mut pool = |model, count: usize| {
                    build_one(model).map(|mut pool: Vec<Drawable>| {
                        pool.truncate(count);
                        pool
                    })
                };
                HdDrawables {
                    fireball: pool(fireball, hd::SLOTS)?,
                    core: pool(core, hd::SLOTS)?,
                    bloom: pool(bloom, hd::SLOTS)?,
                    rings: pool(ring, hd::SLOTS * (hd::RIPPLES + 1))?,
                    halo: pool(halo, usize::MAX)?,
                    mine_halo: pool(models.mine_halo, usize::MAX)?,
                    missile: pool(missile, missile_blast::SLOTS)?,
                }
            },
        })
    }
}

impl Race {
    /// Where each laid Bomb's halo sits and how large it is, for HD only (empty
    /// elsewhere): the bomb's own model, scaled by [`hd::halo_scale`] of the
    /// seconds the bomb has sat.
    #[must_use]
    pub(crate) fn hd_bomb_halo_matrices(&self) -> Vec<Mat4> {
        if !self.view.hd_bomb_blast {
            return Vec::new();
        }
        self.core
            .sim
            .world
            .projectiles
            .slots
            .iter()
            .filter(|p| p.kind == Some(oag_tables::weapons::Weapon::Bomb))
            .map(|p| {
                Mat4::from_translation(p.position)
                    * Mat4::from_scale(Vec3::splat(hd::halo_scale(p.age)))
            })
            .collect()
    }

    /// What every live HD blast shows this frame, in slot order - `None` for a
    /// slot with nothing live. The camera decides the fireball's and the bloom
    /// disc's frames; see [`hd`].
    #[must_use]
    pub(crate) fn hd_bomb_blast_draws(&self) -> [Option<hd::Pieces>; hd::SLOTS] {
        let view = self.view.view(&self.core).inverse();
        let (eye, back) = (view.w_axis.truncate(), view.z_axis.truncate());
        std::array::from_fn(|slot| {
            self.view.hd_bomb_blasts[slot].map(|blast| blast.pieces(eye, back))
        })
    }
}

impl Race {
    /// This frame's transform and visibility for every render-side blast slot, seen by the
    /// view's camera.
    #[must_use]
    pub(crate) fn bomb_blast_draws(&self) -> [Option<BombBlastDraw>; BOMB_BLAST_SLOTS] {
        let eye = self.view.view(&self.core).inverse().w_axis.truncate();
        self.bomb_blast_draws_seen_from(eye)
    }
}

pub(super) mod hd;

#[cfg(test)]
mod tests;

#[cfg(feature = "view")]
impl RaceView {
    /// Starts a render-side blast at `position`, oriented by `orientation` -
    /// dropped silently if all [`BOMB_BLAST_SLOTS`] are already live, the
    /// same "no evicting a running effect" rule
    /// [`crate::weapon_fx::plasma::PlasmaBlasts::spawn`] takes.
    ///
    /// Called from [`crate::RaceView::ignite_blast`] for every Bomb detonation.
    pub(crate) fn spawn_bomb_blast_model(&mut self, position: Vec3, orientation: Quat) {
        // HD's blast is its own object with its own pool - see [`hd`].
        if self.hd_bomb_blast {
            let up = orientation * Vec3::Y;
            log::debug!("HD bomb blast starts at {position:?}");
            if let Some(slot) = self.hd_bomb_blasts.iter().position(Option::is_none) {
                self.hd_bomb_blasts[slot] = Some(hd::HdBlast::new(position, up));
            }
            return;
        }
        crate::weapon_fx::bomb::spawn(&mut self.bomb_blasts, position, orientation);
    }
}

#[cfg(feature = "view")]
impl RaceView {
    /// Starts a ship explosion's shockwave at `position` (the craft's own, not the explosion
    /// effect's dropped one) with the craft's up as `dir` - see this module's doc comment.
    /// Dropped silently when every slot is live, like [`Self::spawn_bomb_blast_model`].
    pub(crate) fn spawn_ship_shockwave(&mut self, position: Vec3, up: Vec3) {
        let Some(slot) = self.bomb_blasts.iter().position(Option::is_none) else {
            return;
        };
        self.bomb_blasts[slot] = Some(BombBlast {
            kind: BlastKind::ShipExplosion,
            position,
            dir: up.try_normalize().unwrap_or(Vec3::Y),
            age: 0.0,
            hemisphere_scale: HEMISPHERE_SCALE.start,
            shockwave_scale: SHIP_SHOCKWAVE_SCALE.start,
            shockwave_alpha: SHIP_SHOCKWAVE_ALPHA.start,
        });
    }

    /// Starts a destroyed craft's gaseous flash at `position` (`ShipGaseousFlash_Construct`).
    /// Dropped silently when every slot is live.
    pub(crate) fn spawn_gaseous_flash(&mut self, position: Vec3) {
        let Some(slot) = self.bomb_blasts.iter().position(Option::is_none) else {
            return;
        };
        self.bomb_blasts[slot] = Some(BombBlast {
            kind: BlastKind::Gaseous,
            position,
            dir: Vec3::Y,
            age: 0.0,
            hemisphere_scale: HEMISPHERE_SCALE.start,
            shockwave_scale: GASEOUS_SCALE.start,
            shockwave_alpha: 1.0,
        });
    }

    /// How many gaseous flashes are live, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn live_gaseous_flashes_for_tests(&self) -> usize {
        self.bomb_blasts
            .iter()
            .flatten()
            .filter(|blast| blast.kind == BlastKind::Gaseous)
            .count()
    }

    /// Ages every live blast one tick, steps its three eases and retires
    /// whichever just crossed [`LIFETIME_SECONDS`].
    ///
    /// Called from [`Race::tick`], after the impacts loop that can spawn a
    /// new one this same tick - the same one-tick order
    /// [`crate::RaceView::advance_plasma_blast_models`] already runs a freshly-spawned
    /// blast in.
    pub(crate) fn advance_bomb_blast_models(&mut self, dt: f32) {
        self.advance_light_flashes(dt);
        self.advance_hd_bomb_blasts(dt);
        self.advance_hd_missile_blasts(dt);
        crate::weapon_fx::bomb::advance(&mut self.bomb_blasts, self.bomb_shockwave_fades, dt);
    }

    /// Ages every live HD blast one tick, plays `WO_BOMB_RAYS` at the one that
    /// just crossed half a second, and frees whichever outlived three. Called
    /// from [`Self::advance_bomb_blast_models`].
    fn advance_hd_bomb_blasts(&mut self, dt: f32) {
        let rays = self.handles.get(Trigger::BombRays).cloned();
        let mut played = Vec::new();
        for slot in &mut self.hd_bomb_blasts {
            let Some(blast) = slot else { continue };
            let step = blast.step(dt);
            if step.rays {
                played.push(blast.position);
            }
            if step.retire {
                *slot = None;
            }
        }
        if let Some(effect) = rays {
            for position in played {
                self.stage.play(&effect, position, 1.0);
            }
        }
    }
}
