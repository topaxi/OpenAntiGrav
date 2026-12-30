//! The desktop's meshes for the Plasma's detonation and Pure's Disruptor effects. The
//! Plasma's blasts themselves (when, where, how big, what tint) are
//! [`crate::weapon_fx::plasma`] and the two Disruptor effects [`crate::weapon_fx::disruptor`],
//! both shared with the ports; here are the models they are drawn with.

use super::*;
use crate::weapon_fx::plasma::PLASMA_BLAST_SLOTS;

/// The three `.vex` files the blast's own detonation loads, grouped into
/// one field on [`options::Loaded`] and one parameter of [`Scene::new`]
/// rather than three of each - the line budget `race/load.rs` and
/// `race/scene.rs` had left for a fifth weapon-model kind was exactly zero.
///
/// **`ball` rides along for the same reason, not because it is a blast
/// model.** It is the bolt's own head - live for the whole flight, not just
/// the detonation - but a true fourth top-level field or parameter on
/// `Scene`/`Scene::new` is exactly the zero-headroom case the paragraph
/// above already describes, and this container already threads through
/// [`options::Loaded`] and [`Scene::new`] as one value. See
/// [`oag_title::weapons::WeaponModels::plasma_ball`].
///
/// **Field names are Pulse's on both titles, by ordinal position rather than
/// by name.** On Wipeout HD, `halo` holds `HD_plasma_ring`, `hemisphere2`
/// holds `HD_plasma_sphere` and `hemisphere1` holds `HD_plasma_halo` - the
/// load order `WeaponExplosions_Start` (`0x00127cd0`) uses, matching
/// `HD_BLAST_TARGETS`/`HD_BLAST_RATES`'s own ordering. Left unrenamed
/// deliberately: which ease algorithm a loaded trio plays is decided at draw
/// time from the pool's `hd`, never from which field a model
/// sits in, and `load/weapon_models.rs` is shared with a concurrent pass on
/// the Cannon's own textures - renaming this struct's fields would turn an
/// append-append merge into a semantic one for no reading gained. See
/// `oag_title::weapons::HdPlasmaBlast`'s own doc comment for the same
/// ordinal note on the title-table side.
#[derive(Debug, Clone, Default)]
pub struct PlasmaBlastModels {
    pub halo: Option<Model>,
    pub hemisphere2: Option<Model>,
    pub hemisphere1: Option<Model>,
    /// The bolt's own head - see this struct's own doc comment for why it
    /// is here.
    pub ball: Option<Model>,
    /// The Shuriken's blade, which rides here for the same reason.
    pub shuriken: Option<Model>,
    /// The flying Missile's head, which rides here for the same reason.
    pub missile_head: Option<Model>,
    /// Pure's Disruptor explosion halo, which rides here for the same reason.
    pub disruptor_halo: Option<Model>,
    /// Pure's on-craft Disruptor effect, which rides here for the same reason.
    pub disruptor_craft: Option<Model>,
}

/// The drawable pools [`Scene`] builds from a [`PlasmaBlastModels`] -
/// grouped for the same reason that is, [`Self::ball`] included.
#[derive(Debug)]
pub(crate) struct PlasmaBlastDrawables {
    pub(crate) halo: Vec<Drawable>,
    pub(crate) hemisphere2: Vec<Drawable>,
    pub(crate) hemisphere1: Vec<Drawable>,
    /// The bolt's own head, one per projectile slot - not one of the
    /// blast's three, see [`PlasmaBlastModels`]'s own doc comment.
    pub(crate) ball: Vec<Drawable>,
    /// The Shuriken's blade, one per projectile slot.
    pub(crate) shuriken: Vec<Drawable>,
    /// The flying Missile's head, one per projectile slot.
    pub(crate) missile_head: Vec<Drawable>,
    /// The Disruptor's explosion halo, one per Plasma blast slot.
    pub(crate) disruptor_halo: Vec<Drawable>,
    /// The on-craft Disruptor effect, one per ship slot.
    pub(crate) disruptor_craft: Vec<Drawable>,
}

impl PlasmaBlastDrawables {
    /// Builds every pool with `build_one` - `Scene::new`'s own
    /// `weapon_drawables` closure, reused rather than duplicated so this
    /// pool is built exactly like the Rocket's, the Mine's, the Bomb's and
    /// the Cannon round's.
    pub(crate) fn build(
        models: PlasmaBlastModels,
        mut build_one: impl FnMut(Option<Model>) -> Result<Vec<Drawable>>,
    ) -> Result<Self> {
        Ok(Self {
            halo: build_one(models.halo)?,
            hemisphere2: build_one(models.hemisphere2)?,
            hemisphere1: build_one(models.hemisphere1)?,
            ball: build_one(models.ball)?,
            shuriken: build_one(models.shuriken)?,
            missile_head: build_one(models.missile_head)?,
            disruptor_halo: build_one(models.disruptor_halo)?,
            disruptor_craft: build_one(models.disruptor_craft)?,
        })
    }
}

impl Race {
    /// Each live on-craft Disruptor effect's matrix (the craft's own drawn matrix) and the grey
    /// tint the eased value gives, by ship slot.
    ///
    /// The player's own craft draws none while its camera is inside the hull: the original
    /// shows `disruptor_cockpit.vex` there (`*(craft+0xe5)`), which is not read.
    #[must_use]
    pub(crate) fn disruptor_craft_draws(&self) -> [Option<(Mat4, f32)>; MAX_SHIPS] {
        std::array::from_fn(|slot| {
            let grey = self.view.disruptor.craft_grey(slot)?;
            if self.view.hides_hull_of(&self.core, slot) {
                return None;
            }
            Some((self.view.ship_model_matrix_of(&self.core, slot), grey))
        })
    }

    /// The live Disruptor halos ([`crate::weapon_fx::disruptor::DisruptorFx::halo_draws`]).
    #[must_use]
    pub(crate) fn disruptor_halo_draws(
        &self,
        camera: Mat4,
    ) -> [Option<(Mat4, f32, f32)>; PLASMA_BLAST_SLOTS] {
        self.view.disruptor.halo_draws(camera)
    }
}

#[cfg(test)]
mod tests;

#[cfg(feature = "view")]
impl RaceView {
    /// Whether a Plasma bolt ends in `WO_PLASMA_LIGHTNING_EXPAND` rather than Pulse's flash: on HD
    /// and Omega, whose three shells stand in it, and in 2048's own events, which raise the effect
    /// alone (`docs/ghidra/functions/vita-2048-eu-v104/weapon-models.md`, "The Plasma's
    /// detonation").
    pub(crate) fn plasma_ends_in_lightning(&self) -> bool {
        self.plasma.ends_in_lightning()
    }

    /// Ages every live blast one tick (the Disruptor's effects with it) and, on HD, plays
    /// `WO_PLASMA_LIGHTNING_COLLAPSE` where a blast collapsed
    /// (`WeaponExplosions_Collapse`'s own trigger).
    ///
    /// Called from [`Race::tick`], after the impacts loop that can spawn a new one this same
    /// tick - a blast spawned this tick draws at `age == 0.0` for the rest of the frame before
    /// its first advance, the order [`crate::RaceView::advance_projectile_flares`] runs a
    /// freshly-placed flare in.
    pub(crate) fn advance_plasma_blast_models(&mut self, core: &SimRace, dt: f32) {
        self.disruptor.advance(core, dt);
        let collapse_effect = self
            .plasma
            .hd
            .then(|| self.handles.get(Trigger::PlasmaLightningCollapse).cloned())
            .flatten();
        let collapsed_at = self.plasma.advance(dt);
        if let Some(effect) = collapse_effect {
            for position in collapsed_at {
                self.stage.play(&effect, position, 1.0);
            }
        }
    }
}
