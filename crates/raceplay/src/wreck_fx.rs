//! What a craft throws as it goes out of the race: an explosion and a spray of
//! death sparks at each of its wreck's `Ship Collision Fx` locators.
//!
//! # Recovered and captured (Pulse, PSP)
//!
//! `Ship_SetState`'s case 5 swaps the wreck in and calls `FUN_0883e064`
//! (`Ship_SpawnExplosionSmall`, `docs/ghidra/functions/psp-pulse-usa/screen-flash-callers.md`).
//! After the flash, the shake (the player's own) and `EXPLSMALL` it walks the ten
//! nodes `Ship_GatherCollisionFxNodes` collected off the **wreck**, which is now
//! the live model, and for each spawns `WO_SHIP_FXNODE_EXPLO` and then
//! `WO_SHIP_DEATH_SPARKS` through `Psys_Spawn_q`, parented to the node.
//!
//! **The big explosion.** `Ship_UpdateDestroyed` calls `FUN_088407b0`
//! (`Ship_SpawnExplosionBig`) as state 5 times out, 1.5 s later. It copies the
//! live model's world matrix (`FUN_089451dc`: `node+0x3c`, `+0x40`), subtracts
//! `DAT_08ab0de8` times the matrix's own second row from its translation
//! (read 4.0, statically and live), and calls `Psys_Spawn_q(world_root,
//! "WO_SHIP_EXPLOSION", 'EXPL', &matrix, 0, 0)`: flags `0` copy the matrix into
//! the instance and the parent is the particle world root `DAT_08ab2248`, so
//! the blast is placed in the world and does not ride the craft. Read live on
//! PPSSPP (Talon's Junction, Venom, the player's craft put into state 4): the
//! matrix's rows were 0.75 long (the craft model scale), its translation was
//! the craft's node position moved 2.9995 units along `-up`, i.e. `4.0 * 0.7499`.
//!
//! Read live on PPSSPP (Talon's Junction, `Ship_SetState(entity, 4)`
//! called on a grid opponent, a Piranha): at the state 5 edge, 7 pairs of those
//! two names in a row, one pair per node, each parented to a distinct node;
//! Piranha's `shipwreck.vex` authors 7 `Ship Collision Fx` locators. 1.5 s later
//! `WO_SHIP_EXPLOSION` follows (state 6), which this port does not play: the
//! matrix `FUN_088407b0` places it with is unread.
//!
//! # What this port does
//!
//! The edge is `Destroyed` to `Eliminated` ([`super::craft_flash`] already keys
//! on it), and each effect rides its locator on the craft's model matrix, the
//! way the hit sparks ride theirs ([`super::hit_sparks`]) - the original
//! parents them to the node. **Chosen, not measured:** the severity is `1.0`
//! (`Psys_Spawn_q`'s trailing arguments are zero and no wreck call passes one) and
//! the effects are let go once their emitters stop. **Measured:** the
//! instance matrix has rows of `0.75` (the craft's model scale, read off every
//! one of the explosion's and the nodes' instances), which scales each root
//! emitter's spawn offset and velocity by `0.75` and not a particle's size - the
//! smoke ring, the fireball's spread and rise and the debris's rise all read
//! `0.75` of the unscaled law's (`psys::System::set_frame_scale`, `particle-system.md`).
//!
//! # Titles
//!
//! Read on Pulse (PSP). Pure runs the same node loop, read in its own `Ship_SetState`
//! (`docs/ghidra/functions/psp-pure-usa/ship-destroy.md`, row 15). Its big blast is its own and read
//! (`docs/ghidra/functions/psp-pure-usa/wreck-big-blast.md`): `WO_SHIP_FXNODE_BIGEXPLO` on up to
//! eight locators, `WO_SHIP_EXPLOSION_DEBRIS` and `WO_SHIP_EXPLO_SMOKE` at the model matrix, no
//! `WO_SHIP_EXPLOSION` and no shockwave. HD names neither node effect
//! (`docs/ghidra/functions/ps3-hdfury-eu/particle-triggers.md`): it throws `WO_SHIP_EXPLOSION` on
//! entering state 4, at the same offset, with no shockwave, handed twice the wreck's velocity
//! (`docs/formats/pob.md`, "The blast carries the wreck's velocity"), and its death plume on entering
//! state 5 (`ship-destroy.md`, rows 2 and 10; `race::damage_fx`). 2048 and Omega draw no wreck
//! effect yet.

use super::*;
use crate::handles::EffectHandles;
use oag_fx::psys;
use oag_mesh::locators::SparkAnchor;
use oag_title::Trigger;

/// How far below the craft's model origin the big blast is placed, in the
/// model's own rows: `FUN_088407b0` subtracts `DAT_08ab0de8` (`4.0`, read in
/// `.data` and live) times the world matrix's second row, which is `0.75`
/// long, so about three world units.
pub const EXPLOSION_DROP: f32 = 4.0;

/// The loop bound `FUN_0883e064` and `Ship_GatherCollisionFxNodes` share.
const MAX_NODES: usize = 10;

/// The loop bound of Pure's big blast, `FUN_089258b8`'s `iVar7 < 8`.
const BIG_BLAST_NODES: usize = 8;

/// Each slot's wreck locators, empty for a slot with no wreck and on every
/// title whose wreck is not read.
#[cfg(feature = "view")]
pub(super) fn anchors(
    title: &oag_title::Title,
    liveries: &[oag_livery::Livery],
) -> Vec<Vec<SparkAnchor>> {
    // The slot's wreck is what the blast is placed by, and the locators are what the node
    // effects ride, so either effect gives the title a wreck to track.
    if title.effect_on(oag_title::Trigger::WreckNode).is_none()
        && title
            .effect_on(oag_title::Trigger::WreckExplosion)
            .is_none()
    {
        return Vec::new();
    }
    liveries
        .iter()
        .map(|livery| {
            livery
                .wreck
                .as_ref()
                .map(|wreck| wreck.fx.iter().take(MAX_NODES).copied().collect())
                .unwrap_or_default()
        })
        .collect()
}

/// Whether `title` throws the ship shockwave with its big blast: Pulse's goes with its blast,
/// HD's is thrown on a different edge and its shockwave is unread.
pub(super) fn shockwave(title: &oag_title::Title) -> bool {
    title.effect_on(Trigger::WreckExplosion).is_some()
        && title.destroyed.value.blast_at == oag_title::destroyed::BlastAt::DwellEnd
}

#[derive(Debug, Clone, Copy)]
struct Riding {
    slot: usize,
    node: usize,
    playing: psys::Playing,
}

/// The wreck effects' own state: the locators and the instances riding them.
#[derive(Debug, Clone, Default)]
pub(super) struct WreckFx {
    anchors: Vec<Vec<SparkAnchor>>,
    riding: Vec<Riding>,
    /// How many have started, ever - for tests.
    started: u32,
    /// Where the big blast last went, for tests.
    last_explosion_at: Option<Vec3>,
    /// Whether the title throws the big blast and its shockwave at all.
    shockwave: bool,
    /// How many times the wreck's velocity the big blast's particles carry, if the title's
    /// spawn hands it any.
    blast_carry: Option<f32>,
}

impl WreckFx {
    pub(super) fn new(anchors: Vec<Vec<SparkAnchor>>) -> Self {
        Self {
            anchors,
            riding: Vec::new(),
            started: 0,
            last_explosion_at: None,
            shockwave: true,
            blast_carry: None,
        }
    }

    /// The state for `title`'s own blast: the desktop's and a port's.
    #[cfg(not(feature = "view"))]
    pub(super) fn for_title(title: &oag_title::Title, anchors: Vec<Vec<SparkAnchor>>) -> Self {
        let anchors = anchors
            .into_iter()
            .map(|nodes| nodes.into_iter().take(MAX_NODES).collect())
            .collect();
        Self::new(anchors)
            .with_shockwave(shockwave(title))
            .with_blast_carry(title.effects.wreck_blast_carry.map(|carry| carry.factor))
    }

    /// Whether the big blast is thrown when a wreck's state times out.
    pub(super) fn with_shockwave(mut self, on: bool) -> Self {
        self.shockwave = on;
        self
    }

    /// The share of a wreck's velocity its big blast carries.
    pub(super) fn with_blast_carry(mut self, factor: Option<f32>) -> Self {
        self.blast_carry = factor;
        self
    }
}

#[cfg(feature = "view")]
impl Race {
    /// How many are still riding a locator, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn wreck_fx_riding_for_tests(&self) -> usize {
        self.view.wreck_fx.riding.len()
    }

    /// Where the big blast last went, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn wreck_explosion_at_for_tests(&self) -> Option<Vec3> {
        self.view.wreck_fx.last_explosion_at
    }

    /// How many wreck effects have ever started, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn wreck_fx_started_for_tests(&self) -> u32 {
        self.view.wreck_fx.started
    }
}

impl WreckFx {
    /// `FUN_0883e064`'s node loop for `slot`, on the tick it reaches state 5.
    pub(super) fn throw_nodes(
        &mut self,
        stage: &mut psys::Stage,
        handles: &EffectHandles,
        core: &SimRace,
        slot: usize,
    ) {
        // The explosion first and the sparks second, per node, as the
        // original's loop spawns them.
        self.ride_nodes(
            stage,
            handles,
            core,
            slot,
            &[Trigger::WreckNode, Trigger::WreckSparks],
            MAX_NODES,
        );
    }

    /// Each of `triggers` at the first `cap` wreck locators of `slot`, node by node.
    fn ride_nodes(
        &mut self,
        stage: &mut psys::Stage,
        handles: &EffectHandles,
        core: &SimRace,
        slot: usize,
        triggers: &[Trigger],
        cap: usize,
    ) {
        let nodes = self.anchors.get(slot).map_or(0, Vec::len);
        let model = model_matrix_of(&core.sim.world.ships[slot]);
        for node in 0..nodes.min(cap) {
            for &trigger in triggers {
                let Some(effect) = handles.get(trigger).cloned() else {
                    continue;
                };
                let anchor = self.anchors[slot][node];
                let at = model.transform_point3(anchor.position);
                let up = model.transform_vector3(anchor.up).normalize_or(Vec3::Y);
                let Some(playing) = stage.play_riding(&effect, at, 1.0) else {
                    continue;
                };
                stage.orient(playing, up);
                stage.set_frame_scale(playing, oag_fx::exhaust::CRAFT_ROW_SCALE);
                self.riding.push(Riding {
                    slot,
                    node,
                    playing,
                });
                self.started += 1;
            }
        }
    }

    /// What the wreck throws when its state times out, `model` being the matrix the craft was
    /// wrecked with (a wreck lies still, so it is the one the original reads 1.5 s on; a craft
    /// put back on the track in between is not where the blast goes). A source with no wreck
    /// read throws nothing. Returns where the ship shockwave starts and its up, if it has one.
    ///
    /// Pulse (`FUN_088407b0`): `WO_SHIP_EXPLOSION` in the world, `EXPLOSION_DROP` rows below the
    /// origin, and the ship shockwave. Pure (`FUN_089258b8`): the big blast at each of the first
    /// eight locators, and the debris and smoke at the matrix itself, no drop and no shockwave
    /// read. Each is thrown when its title's table names it.
    pub(super) fn explode(
        &mut self,
        stage: &mut psys::Stage,
        handles: &EffectHandles,
        core: &SimRace,
        slot: usize,
        model: Mat4,
    ) -> Option<(Vec3, Vec3)> {
        self.anchors.get(slot)?;
        // The shockwave is built from the matrix before its translation is moved, and is
        // its own `.vex`, so it does not wait on the particle effect having loaded.
        let up = model.transform_vector3(Vec3::Y).normalize_or(Vec3::Y);
        let shockwave = self.shockwave.then(|| (model.w_axis.truncate(), up));
        let zone = (core.sim.world.mode() == oag_race::Mode::Zone)
            .then(|| handles.get(Trigger::ZoneWreckExplosion))
            .flatten();
        let blast = zone.or_else(|| handles.get(Trigger::WreckExplosion));
        if let Some(effect) = blast.cloned() {
            let at = model.transform_point3(Vec3::new(0.0, -EXPLOSION_DROP, 0.0));
            // Chosen, not measured: scale `1.0`, as for the node effects.
            if let Some(playing) = self.play_world(stage, &effect, at, up) {
                self.last_explosion_at = Some(at);
                if let Some(factor) = self.blast_carry {
                    let velocity = core.sim.world.ships[slot].physics.body.linear_velocity;
                    stage.carry(playing, &effect, velocity * factor);
                }
            }
        }
        self.ride_nodes(
            stage,
            handles,
            core,
            slot,
            &[Trigger::WreckBigNode],
            BIG_BLAST_NODES,
        );
        for trigger in [Trigger::WreckDebris, Trigger::WreckSmoke] {
            if let Some(effect) = handles.get(trigger).cloned() {
                self.play_world(stage, &effect, model.w_axis.truncate(), up);
            }
        }
        shockwave
    }

    /// One wreck effect placed in the world and let go, and the instance if it started.
    fn play_world(
        &mut self,
        stage: &mut psys::Stage,
        effect: &std::sync::Arc<psys::Effect>,
        at: Vec3,
        up: Vec3,
    ) -> Option<psys::Playing> {
        let playing = stage.play(effect, at, 1.0)?;
        stage.orient(playing, up);
        stage.set_frame_scale(playing, oag_fx::exhaust::CRAFT_ROW_SCALE);
        self.started += 1;
        Some(playing)
    }

    /// Keeps every emitting wreck effect on its locator, letting go once it
    /// stops emitting. Before `Stage::advance`, like the hit sparks.
    pub(super) fn advance(&mut self, stage: &mut psys::Stage, core: &SimRace) {
        let mut riding = std::mem::take(&mut self.riding);
        riding.retain(|fx| {
            let ship = &core.sim.world.ships[fx.slot];
            if !ship.active || !stage.is_emitting(fx.playing) {
                stage.detach(fx.playing);
                return false;
            }
            let anchor = self.anchors[fx.slot][fx.node];
            let model = model_matrix_of(ship);
            stage.follow(fx.playing, model.transform_point3(anchor.position));
            stage.orient(
                fx.playing,
                model.transform_vector3(anchor.up).normalize_or(Vec3::Y),
            );
            true
        });
        self.riding = riding;
    }
}

#[cfg(feature = "view")]
impl RaceView {
    pub(super) fn throw_wreck_fx(&mut self, core: &SimRace, slot: usize) {
        self.wreck_fx
            .throw_nodes(&mut self.stage, &self.handles, core, slot);
    }

    /// See [`WreckFx::explode`].
    pub(super) fn throw_wreck_explosion(&mut self, core: &SimRace, slot: usize, model: Mat4) {
        if let Some((position, up)) =
            self.wreck_fx
                .explode(&mut self.stage, &self.handles, core, slot, model)
        {
            self.spawn_ship_shockwave(position, up);
        }
    }

    pub(super) fn advance_wreck_fx(&mut self, core: &SimRace) {
        self.wreck_fx.advance(&mut self.stage, core);
    }
}
