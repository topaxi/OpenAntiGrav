//! `fire-mod-effect-at`, `blast-push` and `stun`: what a guest's own projectile needs once its
//! flight, kept in the guest's state blob, reaches a point or a craft
//! (`docs/architecture/wasm-extensions/world-point.md`).

use oag_ext_abi::Command;

use crate::extension_effects::Fired;
use crate::sim::RaceSim;

/// Applies one of the three for module `index`. A craft out of the world (in a `transit`) or
/// not racing takes no push and no stun; a running Shield refuses the stun here and the push
/// at the drain, as it does a weapon's.
pub(super) fn apply(sim: &mut RaceSim, index: usize, command: Command) {
    match command {
        Command::FireModEffectAt { slot, effect, at } => {
            let on = &mut sim.extensions.on;
            if let Some(own) = on.slots[index].names.effect(effect.as_str()) {
                let mod_id = on.slots[index].mod_id.clone();
                on.effects.push((
                    slot.index(),
                    Fired::OwnPoint {
                        mod_id,
                        index: own,
                        at: oag_core::math::Vec3::from_array(at.to_array()),
                    },
                ));
            }
        }
        Command::BlastPush {
            slot,
            from,
            radius,
            power,
        } => {
            if !in_world(sim, slot.index()) {
                return;
            }
            let state = &mut sim.world.ships[slot.index()].physics;
            let from = state.body.position + oag_core::math::Vec3::from_array(from.offset(radius));
            // The posting's own falloff turns into a pull past the radius; a weapon's blast is
            // never posted there either.
            if (oag_physics::wall::nose_point(state) - from).length() < radius {
                oag_physics::wall::post_blast_impulse(state, from, radius, power);
            }
        }
        Command::Stun { slot, seconds } => {
            if !in_world(sim, slot.index()) {
                return;
            }
            let state = &mut sim.world.ships[slot.index()].physics;
            if state.shield_pickup_timer <= 0.0 {
                state.stun_timer += seconds;
            }
        }
        _ => {}
    }
}

fn in_world(sim: &RaceSim, slot: usize) -> bool {
    sim.may_use_pickup(slot) && sim.world.ships[slot].transit.is_none()
}
