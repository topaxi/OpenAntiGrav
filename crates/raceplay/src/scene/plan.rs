//! What one view's scene pass draws and in what order, decided from plain values: a [`Race`],
//! what the scene's pools hold ([`Roster`]) and how many of each weapon the frame's uploads
//! wrote ([`Live`]). It names a drawable by [`DrawId`], never holds one, so it runs with no
//! device and a test can list a view's draws (`tests::plan`).
//!
//! The order is the original's queue order where one is recovered (`docs/rendering/draw-order.md`),
//! and each stretch says why it sits where it does. A pool that holds no drawable at an id is
//! skipped by the recorder, so a title without a plume or a wreck needs no case here.

use super::draw_ids::{DrawId, Pool};
use super::frame::craft::{cockpit_shield_visible, shell_visible, spike_boost_visible};
use super::view_pass::{Draw, DrawList};
use super::weapon_models::BlastsActive;
use super::*;
use crate::weapon_fx::plasma::PLASMA_BLAST_SLOTS;
use oag_gameplay::MAX_SHIPS;

/// What the scene's pools hold, as far as a view's decisions read it.
#[derive(Debug, Clone, Default)]
pub(super) struct Roster {
    /// Each hull's bounding sphere, centre and radius in model space; `None` past the pool.
    pub(super) ship_bound: [Option<(Vec3, f32)>; MAX_SHIPS],
    /// Whether the slot has a wreck model.
    pub(super) wreck: [bool; MAX_SHIPS],
    /// Whether the slot has an engine flare.
    pub(super) flare: [bool; MAX_SHIPS],
    /// Whether the slot has a boost plume.
    pub(super) boost: [bool; MAX_SHIPS],
    /// Whether the slot has a shield shell.
    pub(super) shield: [bool; MAX_SHIPS],
    /// How many slots have a flame-spike list.
    pub(super) spike_slots: usize,
}

/// How many of each weapon's drawables the frame's uploads wrote: the first `n` of a pool, or
/// the slots flagged live.
pub(super) struct Live<'a> {
    pub(super) rockets: usize,
    pub(super) mines: usize,
    pub(super) bombs: usize,
    pub(super) cannon_rounds: usize,
    pub(super) plasma_balls: usize,
    pub(super) shurikens: usize,
    pub(super) missile_heads: usize,
    pub(super) leach_balls: usize,
    pub(super) detonator_flashes: usize,
    /// How many pads the detonator's pad pool holds: every one is drawn.
    pub(super) detonator_pads: usize,
    pub(super) plasma_blasts: &'a [bool; PLASMA_BLAST_SLOTS],
    pub(super) disruptor_halos: &'a [bool; PLASMA_BLAST_SLOTS],
    pub(super) disruptor_craft: &'a [bool; MAX_SHIPS],
    pub(super) bomb_blasts: &'a BlastsActive,
}

/// Everything [`plan_draws`] reads.
pub(super) struct ViewFacts<'a> {
    pub(super) race: &'a Race,
    pub(super) frustum: Option<&'a Frustum>,
    pub(super) roster: &'a Roster,
    pub(super) live: Live<'a>,
    /// [`Race::ribbons_first`].
    pub(super) ribbon_first: bool,
    /// [`Race::blended_after_craft`].
    pub(super) blended_after_craft: bool,
}

impl Roster {
    /// Whether `slot` shows its wreck instead of its hull.
    pub(super) fn is_wrecked(&self, race: &Race, slot: usize) -> bool {
        crate::craft_edges::wrecked(
            self.wreck.get(slot).copied().unwrap_or(false),
            &race.core.sim,
            slot,
        )
    }

    fn hull_skipped(&self, race: &Race, slot: usize) -> bool {
        race.view.hides_hull_of(&race.core, slot) || self.is_wrecked(race, slot)
    }

    /// [`Scene::hull_seen`] over the roster's bounds.
    fn hull_seen(&self, race: &Race, slot: usize, frustum: Option<&Frustum>) -> bool {
        super::craft_cull::hull_seen(
            frustum,
            race,
            slot,
            self.is_wrecked(race, slot),
            self.ship_bound.get(slot).copied().flatten(),
        )
    }
}

fn id(pool: Pool, index: usize) -> DrawId {
    DrawId::new(pool, index)
}

/// The draws of one view, in the order the pass draws them. The sky draws inside the track,
/// between the circuit's solid and blended lists (`Recorder::draw_track`).
pub(super) fn plan_draws(facts: &ViewFacts<'_>) -> DrawList {
    let ViewFacts {
        race,
        frustum,
        roster,
        ref live,
        ribbon_first,
        blended_after_craft,
    } = *facts;
    let drawn = usize::from(race.core.sim.ship_count()).min(MAX_SHIPS);
    let mut draws = DrawList(Vec::with_capacity(64));
    draws.push(Draw::Track);
    // After the track, so a pad sitting flush on the surface wins the depth
    // test rather than z-fighting whatever it was authored on top of.
    // Frustum culling applies; the PVS does not, because a pad carries no
    // `section` id to look up - the same exemption the sky takes, for a
    // different reason.
    draws.mark("pads, gantry, shadow");
    draws.culled(DrawId::only(Pool::Pads));
    draws.culled(DrawId::only(Pool::WeaponPads));
    // With the track and before the hulls: scenery a craft passes under.
    draws.culled(DrawId::only(Pool::Gantry));
    // A track file's shaded surfaces lie on the circuit's own, so they go with it: before the
    // shadow, which then darkens them as it does the material.
    if !race.track_surfaces().is_empty() {
        draws.push(Draw::ModSurfaces);
    }
    // After the track and the pads, before the hulls: the road's depth has
    // to be in the buffer for the quad to be occluded by the geometry in
    // front of it, and the hulls are opaque and write depth, so a craft
    // drawn afterwards covers its own shadow where the two overlap. Draws
    // nothing at all while `graphics.shadows` is `off`. **Where in the frame this
    // sits is ours**: the original's own draw-order key has no layer for a blob, because no
    // title in the lineage draws one. See `docs/rendering/draw-order.md`.
    draws.push(Draw::Shadow);
    // A mod's backdrop: over the circuit and before the hulls, so the view's own craft is
    // drawn in front of it. Nothing with no such fill.
    draws.push(Draw::Backdrop);
    // Skipped outright in the cockpit view rather than moved or scaled away:
    // the original sets one flag on the craft and draws no hull, and a draw
    // call not issued is the only version of that with no chance of a stray
    // polygon across the middle of the screen. See `RaceView::draws_own_ship`.
    // Only the *player's* hull is skipped in the cockpit view. The opponents
    // in front are exactly what a cockpit view is for.
    draws.mark("craft, weapons, shields");
    for index in 0..drawn {
        let Some((centre, radius)) = roster.ship_bound[index] else {
            continue;
        };
        if roster.hull_skipped(race, index) || !race.ship_drawn(index) {
            continue;
        }
        if super::craft_cull::hull_in_view(
            frustum,
            race.view.ship_model_matrix_of(&race.core, index),
            centre,
            radius,
        ) {
            draws.flown(race.ship_flown_in_view(index), |draws| {
                draws.mesh(id(Pool::Ship, index));
            });
        }
    }
    // The circuit's blended list after the pads and the hulls: a list-B mesh (a tree) writes
    // no depth, so what is drawn after it lies over it whatever the distance, and the
    // original draws the pads and hulls first (`docs/rendering/draw-order.md`). With the
    // ribbons first they go down before it: the original's queue order
    // (`Recorder::draw_ribbons`), after the hulls so their depth is in the buffer for the
    // ribbon to be occluded by; the weapon bodies, wrecks and flares keep their place after
    // the blended list, as before. `trail_order = "over-floors"` moves the ribbons alone, to
    // the effects after the list (chosen, not measured). HD's tube keeps the circuit whole:
    // its queue key is unread.
    draws.blended_after_craft(ribbon_first, blended_after_craft);
    draws.mark("wrecks, weapon bodies");
    wrecks(&mut draws, facts);
    zone_end(&mut draws, race);
    if race.view.ship_debris_thrown() {
        draws.mesh(DrawId::only(Pool::ShipDebris));
    }
    // Every weapon's own body: opaque painted models, bounded by how many
    // matrices were written this frame, same as the plumes below.
    first(&mut draws, Pool::Rocket, live.rockets);
    first(&mut draws, Pool::Mine, live.mines);
    first(&mut draws, Pool::Bomb, live.bombs);
    detonator_parts(&mut draws, facts);
    first(&mut draws, Pool::CannonRound, live.cannon_rounds);
    first(&mut draws, Pool::PlasmaBall, live.plasma_balls);
    first(&mut draws, Pool::Shuriken, live.shurikens);
    first(&mut draws, Pool::MissileHead, live.missile_heads);
    plasma_blasts(&mut draws, live.plasma_blasts);
    flagged(&mut draws, Pool::DisruptorHalo, live.disruptor_halos);
    flagged(&mut draws, Pool::DisruptorCraft, live.disruptor_craft);
    bomb_blasts(&mut draws, live.bomb_blasts);
    first(&mut draws, Pool::LeachBall, live.leach_balls);
    // After the ships, so the hulls' depth is already in the buffer: a
    // plume's own blend pipeline writes no depth, the same reasoning as
    // the flares below. One draw per boosting craft, gated on the same
    // craft's plume the write above was gated on - a plume drawn from a
    // uniform buffer that was not written this frame would be last frame's
    // pose.
    //
    // **Gated on the craft being in the race and nothing else.** The flame
    // is authored as a permanent part of the craft - `EF_Main` carries no
    // reveal condition and the file's every transform is the identity - so
    // a throttle or speed gate here would be this project's invention
    // rather than the asset's. See docs/rendering/trail-ribbon.md.
    draws.mark("engine flares");
    for (slot, &present) in roster.flare.iter().enumerate().take(drawn) {
        if !present || !race.flame_drawn(slot) {
            continue;
        }
        // `mesh`, not `additive`: every batch of this model already carries its material's own
        // factor pair, so the ordinary path routes it through the authored pipeline.
        draws.flown(race.ship_flown_in_view(slot), |draws| {
            draws.mesh(id(Pool::Flare, slot));
        });
    }
    for slot in 0..drawn.min(roster.spike_slots) {
        if !race.flame_drawn(slot) {
            continue;
        }
        draws.flown(race.ship_flown_in_view(slot), |draws| {
            draws.push(Draw::Spikes {
                slot: u8::try_from(slot).unwrap_or(u8::MAX),
                boost: spike_boost_visible(race, slot),
            });
        });
    }
    draws.mark("boost plumes");
    for (slot, &present) in roster.boost.iter().enumerate().take(drawn) {
        if !present || !race.core.sim.ship_active(slot) || !race.exhaust_of(slot).plume_visible() {
            continue;
        }
        // Additive for every list, not just the transparent one - see
        // `Drawable::draw_additive`.
        draws.additive(id(Pool::Boost, slot));
    }
    // With the plumes, and after the hulls for the same reason: the shell
    // wraps a craft whose depth has to already be in the buffer, or the far
    // side of the shell draws over the near side of the ship inside it.
    draws.mark("shield shells");
    for (slot, &present) in roster.shield.iter().enumerate().take(drawn) {
        if !present || !race.core.sim.ship_active(slot) || !shell_visible(race, slot) {
            continue;
        }
        draws.mesh(id(Pool::Shield, slot));
    }
    if cockpit_shield_visible(race) {
        draws.mesh(DrawId::only(Pool::ShieldCockpit));
    }
    absorb_overlays(&mut draws, facts, drawn);
    for slot in 0..drawn {
        if race.core.sim.ship_active(slot)
            && !race.view.hides_hull_of(&race.core, slot)
            && race.absorb_shell_fader(slot).is_some()
        {
            draws.mesh(id(Pool::AbsorbShell, slot));
        }
    }
    draws.mesh(DrawId::only(Pool::Collision));
    // Last, and that ordering is load-bearing: the flare tests depth but does
    // not write it, so the hull's depth has to already be in the buffer for the
    // flare to be occluded by it. Sparks are the same kind of blended,
    // depth-tested-not-written geometry, so they follow right after for the
    // same reason.
    draws.push(Draw::Effects);
    draws
}

/// The first `count` of `pool`.
fn first(draws: &mut DrawList, pool: Pool, count: usize) {
    for index in 0..count {
        draws.mesh(id(pool, index));
    }
}

/// The places of `pool` whose flag is set.
fn flagged(draws: &mut DrawList, pool: Pool, live: &[bool]) {
    for (index, _) in live.iter().enumerate().filter(|(_, live)| **live) {
        draws.mesh(id(pool, index));
    }
}

/// Every live wreck, where the hulls are drawn.
fn wrecks(draws: &mut DrawList, facts: &ViewFacts<'_>) {
    let (race, roster) = (facts.race, facts.roster);
    for slot in 0..usize::from(race.core.sim.ship_count()) {
        if !roster.is_wrecked(race, slot)
            || race.view.wreck_gone(slot)
            || race.view.hides_hull_of(&race.core, slot)
        {
            continue;
        }
        draws.mesh(id(Pool::Wreck, slot));
    }
}

/// The shell while it plays and the debris once it is thrown, where the wrecks are.
fn zone_end(draws: &mut DrawList, race: &Race) {
    if race.view.zone_end_draws_shell(&race.core) {
        draws.mesh(DrawId::only(Pool::ZoneShell));
    }
    if race.view.zone_end_thrown() {
        draws.mesh(DrawId::only(Pool::ZoneDebris));
    }
}

/// What the detonator's parts wrote: the parts of the laid mines and bombs, every pad, and Zone
/// Battle's Light Barriers.
fn detonator_parts(draws: &mut DrawList, facts: &ViewFacts<'_>) {
    let (race, live) = (facts.race, &facts.live);
    first(draws, Pool::MineSpike, live.mines);
    let rings = race
        .mine_visualiser_matrices(race.view.camera_position(&race.core))
        .len();
    first(draws, Pool::MineVisualiser, rings);
    first(draws, Pool::BombEqualiser, live.bombs);
    first(draws, Pool::BombGlowEdge, live.bombs);
    first(
        draws,
        Pool::DetonatorBolt,
        race.detonator_round_matrices().len(),
    );
    first(draws, Pool::DetonatorFlash, live.detonator_flashes);
    first(draws, Pool::DetonatorPad, live.detonator_pads);
    let (standing, blasting) = race.light_barrier_matrices();
    first(draws, Pool::LightBarrier, standing.len());
    first(draws, Pool::LightBarrierShockwave, blasting.len());
}

/// Every live Plasma blast's three models, sparse by slot.
fn plasma_blasts(draws: &mut DrawList, active: &[bool; PLASMA_BLAST_SLOTS]) {
    for (slot, _) in active.iter().enumerate().filter(|(_, live)| **live) {
        for pool in [
            Pool::PlasmaHalo,
            Pool::PlasmaHemisphere2,
            Pool::PlasmaHemisphere1,
        ] {
            draws.mesh(id(pool, slot));
        }
    }
}

/// Every live Bomb blast's models, then the magstrip and Repulser effects that ride with them.
fn bomb_blasts(draws: &mut DrawList, active: &BlastsActive) {
    for (slot, pieces) in active.hd.iter().enumerate() {
        let Some(pieces) = pieces else { continue };
        let mut shown = |pool: Pool, index: usize, shown: bool| {
            if shown {
                draws.mesh(id(pool, index));
            }
        };
        shown(Pool::BombFireball, slot, pieces.fireball.is_some());
        shown(Pool::BombCore, slot, pieces.core.is_some());
        shown(Pool::BombBloom, slot, pieces.bloom.is_some());
        let first = slot * (super::bomb_blast::hd::RIPPLES + 1);
        shown(Pool::BombRings, first, pieces.ring.is_some());
        for (k, ripple) in pieces.ripples.iter().enumerate() {
            shown(Pool::BombRings, first + 1 + k, ripple.is_some());
        }
    }
    first(draws, Pool::BombHalo, active.halos);
    first(draws, Pool::MineHalo, active.mine_halos);
    for (slot, _) in active.missiles.iter().enumerate().filter(|(_, l)| **l) {
        draws.mesh(id(Pool::BombMissile, slot));
    }
    for (slot, _) in active.mag_floor.iter().enumerate().filter(|(_, l)| **l) {
        draws.mesh(id(Pool::MagFloorFirst, slot));
        draws.mesh(id(Pool::MagFloorSecond, slot));
    }
    flagged(draws, Pool::RepulserField, &active.repulser_field);
    flagged(draws, Pool::BombHemisphere, &active.hemisphere);
    flagged(draws, Pool::BombGaseous, &active.gaseous);
    flagged(draws, Pool::BombShockwave, &active.shockwave);
}

/// Every craft's shine pass and live overlay, after the hulls so their depth is in the buffer
/// the passes test against.
fn absorb_overlays(draws: &mut DrawList, facts: &ViewFacts<'_>, drawn: usize) {
    let (race, roster, frustum) = (facts.race, facts.roster, facts.frustum);
    for slot in 0..drawn {
        if race.core.sim.ship_active(slot)
            && !roster.hull_skipped(race, slot)
            && roster.hull_seen(race, slot, frustum)
        {
            draws.overlay(id(Pool::Shine, slot));
        }
    }
    for (pool, pulse) in [
        (
            Pool::AbsorbOverlay,
            Race::absorb_overlay_pulse as fn(&Race, usize) -> Option<f32>,
        ),
        (Pool::LeachOverlay, Race::leach_overlay_pulse),
    ] {
        for slot in 0..drawn {
            if race.core.sim.ship_active(slot)
                && !race.view.hides_hull_of(&race.core, slot)
                && pulse(race, slot).is_some()
            {
                draws.overlay(id(pool, slot));
            }
        }
    }
}

#[cfg(test)]
mod tests;
