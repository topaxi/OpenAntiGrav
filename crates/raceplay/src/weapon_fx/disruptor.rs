//! Pure's Disruptor effects that are drawn as models, for every view of a race: the halo where a
//! bolt ended and the effect worn by a disrupted craft, both aged and eased here
//! (`docs/ghidra/functions/psp-pure-usa/weapon-effects.md`, "Disruptor"). The meshes are each
//! renderer's own (`crate::blast_models`, the ports).
//!
//! **View state only**: no determinism hash sees them.

use oag_core::math::{Mat4, Vec3};
use oag_gameplay::MAX_SHIPS;
use oag_title::weapons::{DisruptorCraftFx, DisruptorHalo};

use super::plasma::{PLASMA_BLAST_SLOTS, pulse_halo_frame};
use crate::SimRace;

/// One live Disruptor explosion halo: where the bolt ended, how long ago, and the eased scale so
/// far (`DisruptorExplo_Update`, `0x0885a5bc`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HaloBlast {
    pub(crate) position: Vec3,
    pub(crate) age: f32,
    pub(crate) ease: f32,
}

/// One craft's live on-craft Disruptor effect: the eased value `DisruptorFx`'s update keeps at
/// `+0x1a4` and the target it eases towards (`+0x1a0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CraftBlast {
    pub(crate) cur: f32,
    pub(crate) target: f32,
}

/// The two effects' laws, `None` where the title authors none, and what is live of each.
#[derive(Debug, Clone)]
pub(crate) struct DisruptorFx {
    pub(crate) halo_law: Option<DisruptorHalo>,
    /// One slot per Plasma blast slot.
    pub(crate) halos: [Option<HaloBlast>; PLASMA_BLAST_SLOTS],
    pub(crate) craft_law: Option<DisruptorCraftFx>,
    pub(crate) craft: [Option<CraftBlast>; MAX_SHIPS],
}

impl Default for DisruptorFx {
    fn default() -> Self {
        Self {
            halo_law: None,
            halos: [None; PLASMA_BLAST_SLOTS],
            craft_law: None,
            craft: [None; MAX_SHIPS],
        }
    }
}

impl DisruptorFx {
    pub(crate) fn new(
        halo_law: Option<DisruptorHalo>,
        craft_law: Option<DisruptorCraftFx>,
    ) -> Self {
        Self {
            halo_law,
            craft_law,
            ..Self::default()
        }
    }

    /// Starts a halo at `position`, in the first free slot, when the title authors one; dropped
    /// when the pool is full.
    pub(crate) fn spawn_halo(&mut self, position: Vec3) {
        if self.halo_law.is_none() {
            return;
        }
        if let Some(slot) = self.halos.iter().position(Option::is_none) {
            self.halos[slot] = Some(HaloBlast {
                position,
                age: 0.0,
                ease: 0.0,
            });
        }
    }

    /// One tick of both.
    pub(crate) fn advance(&mut self, core: &SimRace, dt: f32) {
        self.advance_halos(dt);
        self.advance_craft(core);
    }

    /// Ages every live halo one tick, steps its scale ease and retires it at its law's life.
    fn advance_halos(&mut self, dt: f32) {
        let Some(law) = self.halo_law else {
            return;
        };
        for slot in &mut self.halos {
            let Some(halo) = slot else { continue };
            halo.age += dt;
            halo.ease += (law.target - halo.ease) * law.rate;
            if halo.age >= law.life {
                *slot = None;
            }
        }
    }

    /// Runs the on-craft effect's lifecycle one tick: built (`cur` `0`, target `target`) when a
    /// craft becomes disrupted, eased towards its target every tick, its target dropped to `0`
    /// when the disruption ends and freed once `cur` is under the law's floor
    /// (`Disruptor_ApplyEffect` builds it, `Ship_UpdateWeapons` ends it, `0x0885a010` eases it).
    pub(crate) fn advance_craft(&mut self, core: &SimRace) {
        let Some(law) = self.craft_law else {
            return;
        };
        for (slot, fx) in self.craft.iter_mut().enumerate() {
            let disrupted = core.sim.world.ships[slot].disruption.active();
            if disrupted && fx.is_none() {
                *fx = Some(CraftBlast {
                    cur: 0.0,
                    target: law.target,
                });
            }
            let Some(live) = fx else { continue };
            if !disrupted {
                live.target = 0.0;
            }
            live.cur += (live.target - live.cur) * law.rate;
            if !disrupted && live.cur < law.retire_below {
                *fx = None;
            }
        }
    }

    /// The grey `slot`'s craft effect is tinted with, `None` while it wears none.
    pub(crate) fn craft_grey(&self, slot: usize) -> Option<f32> {
        self.craft[slot].map(|live| live.cur.clamp(0.0, 1.0))
    }

    /// Each live halo's slot, matrix (the camera-facing frame the Plasma halo takes, at the
    /// bolt's end, scaled by the ease), grey tint `1 - age / life` and the age its textures play
    /// at, in slot order.
    pub(crate) fn halo_draws(
        &self,
        camera: Mat4,
    ) -> impl Iterator<Item = (usize, (Mat4, f32, f32))> + '_ {
        let law = self.halo_law;
        self.halos
            .iter()
            .enumerate()
            .filter_map(move |(slot, halo)| {
                let (halo, law) = (halo.as_ref()?, law.as_ref()?);
                let matrix = pulse_halo_frame(halo.position, camera)
                    * Mat4::from_scale(Vec3::splat(halo.ease));
                let tint = (1.0 - halo.age / law.life).clamp(0.0, 1.0);
                Some((slot, (matrix, tint, halo.age)))
            })
    }
}
