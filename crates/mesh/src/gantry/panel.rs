//! Which of the gantry's draws stand on the panel at a moment of its
//! timeline, for a title whose clock reaches the later board states.
//!
//! [`super::clip_to_panel`] answers this once, at load, across the panel's
//! width alone: right for Pulse, whose clock never leaves the countdown, and
//! for HD before the first line crossing. HD's race manager moves the clock
//! on to three later windows (`docs/ghidra/functions/ps3-hdfury-eu/gantry-clock.md`),
//! and in each a different set of nodes stands on the panel: the `FX-350`
//! art between laps, `FINAL LAP` on the lap before the last, the chequered
//! flag on the last. What has left the panel then has left it upwards as
//! well as sideways (the countdown glyph and its backdrop rise about ten
//! units at 6.000 s), so this tests both axes of the board's own plane.
//!
//! **Measured on the original**: with each window forced from the grid,
//! nothing shows beside or above the board (HD,
//! `docs/ghidra/functions/ps3-hdfury-eu/gantry-clock.md`, "The lap windows,
//! played"). Every draw here is keyed by its index
//! range's first index, [`key`], which is unique within one model.

use oag_core::math::{Mat4, Vec3};

use crate::mesh::{DrawCall, Model};

use super::is_fx350_texture;

/// The key a draw is named by in a hidden set: its index range's start.
#[must_use]
pub fn key(draw: &DrawCall) -> u32 {
    draw.range.start
}

/// Every draw of `model`, from all three lists.
fn all_draws(model: &Model) -> impl Iterator<Item = &DrawCall> {
    model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .chain(&model.transparent_draws)
}

/// The keys of every draw bound to [`is_fx350_texture`]: what
/// [`super::strip_fx350_art`] would remove, named instead of removed.
#[must_use]
pub fn fx350_draws(model: &Model) -> Vec<u32> {
    all_draws(model)
        .filter(|draw| {
            draw.texture
                .and_then(|slot| model.textures.get(slot)?.as_ref())
                .is_some_and(|t| is_fx350_texture(&t.label))
        })
        .map(key)
        .collect()
}

/// The midpoint of each draw's own extent in the board's plane (model `x`
/// and `y`), with its `Anim Transform` applied at `seconds`.
///
/// The extent's midpoint and not the vertex mean, for the reason
/// [`super::clip_to_panel`] gives: a board's glyphs crowd one end.
#[must_use]
pub fn midpoints(model: &Model, seconds: f32) -> Vec<(u32, [f32; 2])> {
    let matrices = model.sample_anim_nodes(seconds);
    all_draws(model)
        .filter_map(|draw| {
            let points = draw.range.clone().map(|i| {
                let v = model.vertices[model.indices[i as usize] as usize];
                let p = Vec3::from(v.position);
                match v
                    .xform
                    .checked_sub(1)
                    .and_then(|s| matrices.get(s as usize))
                {
                    Some(m) => Mat4::from_cols_array(m).transform_point3(p),
                    None => p,
                }
            });
            midpoint(points).map(|middle| (key(draw), middle))
        })
        .collect()
}

/// The middle of the box `points` span in `x` and `y`, `None` for none.
#[must_use]
pub fn midpoint(points: impl Iterator<Item = Vec3>) -> Option<[f32; 2]> {
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in points {
        lo = [lo[0].min(p.x), lo[1].min(p.y)];
        hi = [hi[0].max(p.x), hi[1].max(p.y)];
    }
    (lo[0] <= hi[0]).then(|| [0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1])])
}

/// The keys of the draws of `middles` whose midpoint is off a panel
/// `2 half_width` by `2 half_height` centred on the model's origin.
#[must_use]
pub fn off(middles: &[(u32, [f32; 2])], half_width: f32, half_height: f32) -> Vec<u32> {
    middles
        .iter()
        .filter(|(_, [x, y])| x.abs() > half_width || y.abs() > half_height)
        .map(|&(key, _)| key)
        .collect()
}

/// The keys of the draws of `middles` parked beside a panel `2 half_width`
/// wide, of a model of `total` draws.
///
/// **Parking every draw means the test is wrong, not the model**: across the
/// panel is model-space `x` only for a board in its own XY plane, so nothing is
/// named then.
#[must_use]
pub fn beside(middles: &[(u32, [f32; 2])], half_width: f32, total: usize) -> Vec<u32> {
    let keys: Vec<u32> = middles
        .iter()
        .filter(|(_, [x, _])| x.abs() > half_width)
        .map(|&(key, _)| key)
        .collect();
    if keys.len() == total {
        Vec::new()
    } else {
        keys
    }
}
