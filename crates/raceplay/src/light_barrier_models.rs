//! Zone Battle's Light Barrier, drawn: the barrier model on every live barrier and the
//! shockwave model on every consumed one while its blast runs.
//!
//! Both models are the disc's own (`oag_title::zone_battle::ZoneBattle::barrier_models`:
//! `lightbarrier_new.vex` and `lightbarrier_new_shockwave.vex` on HD, their `LightBarrier_New`
//! spellings on 2048 and Omega). The container rides [`super::bomb_blast::BombBlastModels`] for
//! the Detonator parts' reason (`super::detonator_models`).
//!
//! **Chosen, not measured:** a barrier stands where it was dropped, facing the dropping craft's
//! forward with its up (`oag_weapons::light_barrier`), and the shockwave takes the same pose
//! (`docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md`, "Light Barriers").

use super::*;

/// The two Light Barrier models; both `None` outside a Zone Battle race.
#[derive(Debug, Clone, Default)]
pub struct LightBarrierModels {
    /// The barrier standing on the track.
    pub barrier: Option<Model>,
    /// The shockwave a consumed barrier plays.
    pub shockwave: Option<Model>,
}

/// The drawable pools [`Scene`] builds from a [`LightBarrierModels`], one slot per pool entry.
#[derive(Debug, Default)]
pub(crate) struct LightBarrierDrawables {
    pub(crate) barrier: Vec<Drawable>,
    pub(crate) shockwave: Vec<Drawable>,
}

impl LightBarrierDrawables {
    /// Builds each pool with `build`: the model and how many slots it needs.
    pub(crate) fn build(
        models: LightBarrierModels,
        mut build: impl FnMut(Option<Model>, usize) -> Result<Vec<Drawable>>,
    ) -> Result<Self> {
        let slots = oag_weapons::light_barrier::POOL_SIZE;
        Ok(Self {
            barrier: build(models.barrier, slots)?,
            shockwave: build(models.shockwave, slots)?,
        })
    }

    /// Both pools, for the passes that treat the weapon pools alike.
    pub(crate) fn pools_mut(&mut self) -> [&mut Vec<Drawable>; 2] {
        [&mut self.barrier, &mut self.shockwave]
    }
}

/// A barrier's pose: at its position, its up the dropping craft's, facing that craft's forward.
fn pose(barrier: &oag_weapons::light_barrier::Barrier) -> Mat4 {
    let up = barrier.up.normalize_or_zero();
    let up = if up == Vec3::ZERO { Vec3::Y } else { up };
    let forward = (barrier.forward - up * barrier.forward.dot(up)).normalize_or_zero();
    let forward = if forward == Vec3::ZERO {
        up.any_orthonormal_vector()
    } else {
        forward
    };
    let right = up.cross(forward);
    Mat4::from_cols(
        right.extend(0.0),
        up.extend(0.0),
        forward.extend(0.0),
        barrier.position.extend(1.0),
    )
}

#[cfg(feature = "view")]
impl crate::Race {
    /// Every live barrier's matrix and every consumed one's whose shockwave still runs, in the
    /// pool's order: `(barriers, shockwaves)`. Both empty outside a Zone Battle race.
    #[must_use]
    pub fn light_barrier_matrices(&self) -> (Vec<Mat4>, Vec<Mat4>) {
        let Some(field) = self.core.sim.zone_battle() else {
            return (Vec::new(), Vec::new());
        };
        let live = field.barriers.live();
        let standing = live.iter().filter(|b| !b.consumed).map(pose).collect();
        let blasting = live
            .iter()
            .filter(|b| b.consumed && b.blast_age < oag_weapons::light_barrier::BLAST_SECONDS)
            .map(pose)
            .collect();
        (standing, blasting)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pose stands the model on the dropping craft's up and faces its forward.
    #[test]
    fn a_barrier_stands_on_its_up_and_faces_its_forward() {
        let barrier = oag_weapons::light_barrier::Barrier {
            position: Vec3::new(1.0, 2.0, 3.0),
            forward: Vec3::X,
            up: Vec3::Y,
            ..Default::default()
        };
        let m = pose(&barrier);
        assert_eq!(m.transform_point3(Vec3::ZERO), Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(m.transform_vector3(Vec3::Z), Vec3::X);
        assert_eq!(m.transform_vector3(Vec3::Y), Vec3::Y);
    }
}
