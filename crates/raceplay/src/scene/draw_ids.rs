//! Names for the drawables a view's scene pass draws, and the table that turns a name back into
//! the drawable while the pass records.
//!
//! A view decides what it draws as a list of [`DrawId`]s (`record.rs`, [`super::record::ViewPass`]):
//! a pool and a place in it, plain values. [`Drawables`] is the recorder's side: references to
//! every pool, made once a frame, which [`Drawables::get`] looks an id up in. A place a pool
//! has no drawable at (a title with no plume, a slot past a short pool) resolves to `None` and
//! is not drawn, which is what the decision used to check before naming it.

use crate::drawable::Drawable;

/// One of the scene's drawable pools: a `Vec`, an `Option` or one field of a weapon's set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pool {
    Pads,
    WeaponPads,
    Gantry,
    /// One hull per grid slot.
    Ship,
    Wreck,
    ZoneShell,
    ZoneDebris,
    ShipDebris,
    Rocket,
    Mine,
    Bomb,
    MineSpike,
    MineVisualiser,
    BombEqualiser,
    BombGlowEdge,
    DetonatorBolt,
    DetonatorFlash,
    DetonatorPad,
    LightBarrier,
    LightBarrierShockwave,
    CannonRound,
    PlasmaBall,
    Shuriken,
    MissileHead,
    PlasmaHalo,
    PlasmaHemisphere2,
    PlasmaHemisphere1,
    DisruptorHalo,
    DisruptorCraft,
    BombFireball,
    BombCore,
    BombBloom,
    BombRings,
    BombHalo,
    MineHalo,
    BombMissile,
    MagFloorFirst,
    MagFloorSecond,
    RepulserField,
    BombHemisphere,
    BombGaseous,
    BombShockwave,
    LeachBall,
    Flare,
    Boost,
    Shield,
    ShieldCockpit,
    AbsorbOverlay,
    LeachOverlay,
    AbsorbShell,
    Shine,
    Collision,
}

/// A drawable by pool and place in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DrawId {
    pub(crate) pool: Pool,
    pub(crate) index: u16,
}

impl DrawId {
    pub(crate) fn new(pool: Pool, index: usize) -> Self {
        Self {
            pool,
            index: u16::try_from(index).unwrap_or(u16::MAX),
        }
    }

    /// The only drawable of a pool that holds one.
    pub(crate) fn only(pool: Pool) -> Self {
        Self::new(pool, 0)
    }
}

/// Every pool a view draws from, borrowed for one frame.
pub(super) struct Drawables<'a> {
    pub(super) pads: Option<&'a Drawable>,
    pub(super) weapon_pads: Option<&'a Drawable>,
    pub(super) gantry: Option<&'a Drawable>,
    pub(super) ships: &'a [Drawable],
    pub(super) wrecks: &'a [Option<Drawable>],
    pub(super) zone_shell: Option<&'a Drawable>,
    pub(super) zone_debris: Option<&'a Drawable>,
    pub(super) ship_debris: Option<&'a Drawable>,
    pub(super) rockets: &'a [Drawable],
    pub(super) mines: &'a [Drawable],
    pub(super) bombs: &'a [Drawable],
    pub(super) detonator: &'a super::detonator_models::DetonatorDrawables,
    pub(super) cannon_rounds: &'a [Drawable],
    pub(super) plasma: &'a super::blast_models::PlasmaBlastDrawables,
    pub(super) bomb_blast: &'a super::bomb_blast::BombBlastDrawables,
    pub(super) leach_balls: &'a [Drawable],
    pub(super) flares: &'a [Option<Drawable>],
    pub(super) flare_spikes: &'a [Vec<super::boost_flare::SpikeDrawable>],
    pub(super) boost: &'a [Option<Drawable>],
    pub(super) shield: &'a [Option<Drawable>],
    pub(super) shield_cockpit: Option<&'a Drawable>,
    pub(super) absorb_overlay: &'a [Vec<Option<Drawable>>; 2],
    pub(super) absorb_shell: &'a [Option<Drawable>],
    pub(super) shine: &'a [Option<Drawable>],
    pub(super) collision: Option<&'a Drawable>,
}

fn at(pool: &[Drawable], index: usize) -> Option<&Drawable> {
    pool.get(index)
}

fn at_slot(pool: &[Option<Drawable>], index: usize) -> Option<&Drawable> {
    pool.get(index)?.as_ref()
}

impl<'a> Drawables<'a> {
    /// The drawable `id` names, or `None` where its pool holds none.
    pub(super) fn get(&self, id: DrawId) -> Option<&'a Drawable> {
        let index = usize::from(id.index);
        let blast = self.plasma;
        let bomb = self.bomb_blast;
        let parts = self.detonator;
        match id.pool {
            Pool::Pads => self.pads,
            Pool::WeaponPads => self.weapon_pads,
            Pool::Gantry => self.gantry,
            Pool::Ship => at(self.ships, index),
            Pool::Wreck => at_slot(self.wrecks, index),
            Pool::ZoneShell => self.zone_shell,
            Pool::ZoneDebris => self.zone_debris,
            Pool::ShipDebris => self.ship_debris,
            Pool::Rocket => at(self.rockets, index),
            Pool::Mine => at(self.mines, index),
            Pool::Bomb => at(self.bombs, index),
            Pool::MineSpike => at(&parts.mine_spikes, index),
            Pool::MineVisualiser => at(&parts.mine_visualiser, index),
            Pool::BombEqualiser => at(&parts.bomb_equalisers, index),
            Pool::BombGlowEdge => at(&parts.bomb_glow_edges, index),
            Pool::DetonatorBolt => at(&parts.cannon_bolt, index),
            Pool::DetonatorFlash => at(&parts.muzzle_flash, index),
            Pool::DetonatorPad => at(&parts.pad, index),
            Pool::LightBarrier => at(&bomb.light_barrier.barrier, index),
            Pool::LightBarrierShockwave => at(&bomb.light_barrier.shockwave, index),
            Pool::CannonRound => at(self.cannon_rounds, index),
            Pool::PlasmaBall => at(&blast.ball, index),
            Pool::Shuriken => at(&blast.shuriken, index),
            Pool::MissileHead => at(&blast.missile_head, index),
            Pool::PlasmaHalo => at(&blast.halo, index),
            Pool::PlasmaHemisphere2 => at(&blast.hemisphere2, index),
            Pool::PlasmaHemisphere1 => at(&blast.hemisphere1, index),
            Pool::DisruptorHalo => at(&blast.disruptor_halo, index),
            Pool::DisruptorCraft => at(&blast.disruptor_craft, index),
            Pool::BombFireball => at(&bomb.hd.fireball, index),
            Pool::BombCore => at(&bomb.hd.core, index),
            Pool::BombBloom => at(&bomb.hd.bloom, index),
            Pool::BombRings => at(&bomb.hd.rings, index),
            Pool::BombHalo => at(&bomb.hd.halo, index),
            Pool::MineHalo => at(&bomb.hd.mine_halo, index),
            Pool::BombMissile => at(&bomb.hd.missile, index),
            Pool::MagFloorFirst => at(&bomb.mag_floor[0], index),
            Pool::MagFloorSecond => at(&bomb.mag_floor[1], index),
            Pool::RepulserField => at(&bomb.repulser_field, index),
            Pool::BombHemisphere => at(&bomb.hemisphere, index),
            Pool::BombGaseous => at(&bomb.gaseous, index),
            Pool::BombShockwave => at(&bomb.shockwave, index),
            Pool::LeachBall => at(self.leach_balls, index),
            Pool::Flare => at_slot(self.flares, index),
            Pool::Boost => at_slot(self.boost, index),
            Pool::Shield => at_slot(self.shield, index),
            Pool::ShieldCockpit => self.shield_cockpit,
            Pool::AbsorbOverlay => at_slot(&self.absorb_overlay[0], index),
            Pool::LeachOverlay => at_slot(&self.absorb_overlay[1], index),
            Pool::AbsorbShell => at_slot(self.absorb_shell, index),
            Pool::Shine => at_slot(self.shine, index),
            Pool::Collision => self.collision,
        }
    }

    /// The flame spikes of craft `slot`: the boost ones only when `boost`.
    pub(super) fn spikes(
        &self,
        slot: usize,
        boost: bool,
    ) -> impl Iterator<Item = &'a Drawable> + use<'a, '_> {
        self.flare_spikes
            .get(slot)
            .into_iter()
            .flatten()
            .filter(move |spike| boost || !spike.boost)
            .map(|spike| &spike.drawable)
    }
}
