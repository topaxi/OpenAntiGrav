//! Which of the weapon effects' models stand in this picture, where, and in what colour.

use oag_core::math::{Mat4, Vec3};
use oag_core::tick::TickRate;

use crate::Race;
use crate::port_arming::EffectModel;
use crate::weapon_fx::shield::Shell;

/// Which model a [`Standing`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Effect(EffectModel),
    /// The shell shaped on the hull of the craft in this grid slot.
    Shell(usize),
}

/// One model of one blast or shield.
#[derive(Debug, Clone, Copy)]
pub struct Standing {
    pub which: Which,
    /// Its model matrix, its scale included.
    pub place: Mat4,
    /// The seconds its texture and node tracks play at.
    pub clock: f32,
    /// What its own colours and alpha are multiplied by, `None` for as they are.
    pub colour: Option<[f32; 4]>,
}

/// Every model that stands this picture, seen from the camera at `camera` (its world
/// transform), live ones alone. A part its blast has scaled to nothing is left out.
pub fn standing(race: &Race, camera: Mat4) -> impl Iterator<Item = Standing> + '_ {
    let eye = camera.w_axis.truncate();
    let effect = |model, place, clock, colour| Standing {
        which: Which::Effect(model),
        place,
        clock,
        colour,
    };
    let repulsor =
        race.repulsor_field_draws()
            .into_iter()
            .flatten()
            .map(move |(place, alpha, age)| {
                effect(
                    EffectModel::Repulsor,
                    place,
                    age,
                    Some([1.0, 1.0, 1.0, alpha]),
                )
            });
    let plasma =
        race.live_plasma_blasts(camera).flat_map(move |draw| {
            let parts = [
                EffectModel::PlasmaHalo,
                EffectModel::PlasmaOuter,
                EffectModel::PlasmaInner,
            ];
            parts.into_iter().zip(draw.matrices).zip(draw.tints).map(
                move |((model, place), tint)| {
                    effect(model, place, draw.clock, Some([tint, tint, tint, 1.0]))
                },
            )
        });
    let bomb = race.live_bomb_blasts(eye).flat_map(move |draw| {
        let hemisphere = draw.hemisphere_visible.then(|| {
            effect(
                EffectModel::BombHemisphere,
                draw.hemisphere_matrix,
                draw.age,
                None,
            )
        });
        let shockwave = draw.shockwave_visible.then(|| {
            effect(
                EffectModel::BombShockwave,
                draw.shockwave_matrix,
                draw.age,
                Some([1.0, 1.0, 1.0, draw.shockwave_alpha]),
            )
        });
        hemisphere.into_iter().chain(shockwave)
    });
    repulsor
        .chain(plasma)
        .chain(bomb)
        .chain(disruptor(race, camera))
        .chain(shells(race))
        .filter(|standing| stretch(standing.place) > 0.0)
}

/// The Disruptor's halos, and its effect on every craft that wears it. The person's own craft
/// wears none while its camera is inside the hull.
fn disruptor(race: &Race, camera: Mat4) -> impl Iterator<Item = Standing> + '_ {
    let world = &race.core.sim.world;
    let seconds = world.tick as f32 * TickRate::DEFAULT.dt();
    let standing = |model, place, clock, grey| Standing {
        which: Which::Effect(model),
        place,
        clock,
        colour: Some([grey, grey, grey, 1.0]),
    };
    let halos = race
        .fx
        .weapons
        .disruptor
        .halo_draws(camera)
        .into_iter()
        .flatten()
        .map(move |(place, grey, age)| standing(EffectModel::DisruptorHalo, place, age, grey));
    let craft = (0..usize::from(world.ship_count)).filter_map(move |slot| {
        let grey = race.fx.weapons.disruptor.craft_grey(slot)?;
        if slot == race.core.player_slot() && race.fx.weapons.own_hull_hidden {
            return None;
        }
        let place = crate::hull_pose::model_matrix_of(&world.ships[slot]);
        Some(standing(EffectModel::DisruptorCraft, place, seconds, grey))
    });
    halos.chain(craft)
}

/// The shell of every craft that wears one (`Race::shield_worn`).
fn shells(race: &Race) -> impl Iterator<Item = Standing> + '_ {
    let world = &race.core.sim.world;
    let seconds = world.tick as f32 * TickRate::DEFAULT.dt();
    (0..usize::from(world.ship_count)).filter_map(move |slot| {
        let worn = race.shield_worn(slot)?;
        let shield = race.shield_of(slot);
        let (which, scale, colour) = match worn {
            Shell::Hull => (Which::Shell(slot), shield.scale(), shield.shell_colour()),
            Shell::Cockpit => (
                Which::Effect(EffectModel::CockpitShield),
                shield.cockpit_scale(),
                shield.colour(),
            ),
        };
        let place = crate::hull_pose::model_matrix_of(&world.ships[slot])
            * Mat4::from_scale(Vec3::splat(scale));
        Some(Standing {
            which,
            place,
            clock: seconds,
            colour: Some(colour),
        })
    })
}

/// The most `place` scales a model along any of its axes.
#[must_use]
pub fn stretch(place: Mat4) -> f32 {
    [place.x_axis, place.y_axis, place.z_axis]
        .map(|axis| axis.truncate().length())
        .into_iter()
        .fold(0.0, f32::max)
}
