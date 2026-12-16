//! Moving the AI line on the run-up to a jump: off a magstrip ([`off_magstrips`]),
//! and to the middle of the road between two speed pads ([`between_pads`]).
//!
//! # Off a magstrip
//!
//! **Ours, chosen, not measured.** `05_Track`'s first jump (samples 162-210 of
//! the line are over a gap) is climbed on a ramp whose left two thirds are
//! `Mag Floor Collision`, and the authored racing line runs up it on the
//! magstrip. `oag_physics::maglock` holds a craft to the surface it is over by
//! projecting the normal component out of its velocity, so a craft riding the
//! strip over the convex top of the ramp leaves it along the road rather than
//! with the climb it carried: measured in our own physics, full throttle at
//! VENOM, 78 units/s of climb at the lip on the line against 87 for the race's
//! lone Ace six units to the right on plain floor, which clears where the line
//! falls short and drops into the pit under the upper road. See
//! `docs/gameplay/ai.md`, "de Konstruct Black: the first jump is a magstrip".
//!
//! The rule reads only the track's own collision: on every sample the line
//! marks as a takeoff run-up (`oag_ai::Line::is_takeoff`), cast down at the
//! line; where that lands on a magstrip, find the nearest lateral offset inside
//! the corridor whose surface, and the surface [`CLEARANCE`] either side of it,
//! is hoverable and not a magstrip, and move the line there. A run-up with no
//! such room is left alone.
//!
//! # Between two pads
//!
//! 2048's and Omega's `sol` lay two speed pads abreast just before the lip at
//! line sample 1118, and the authored line runs between them 0.5 units from the
//! right one. The speed plan's lap takes neither, so nothing it learned holds for a
//! craft that clips one: it leaves the lip 30 units/s quicker, flies past the
//! landing and runs out of road at the corner after it, and the reset puts it back
//! before the same pads (`docs/gameplay/ai.md`, "The line between two pads"). The
//! rule reads only the track: where a run-up sample has a pad on both sides and one
//! of them within [`CLEARANCE`] of the line, the line and its corridor move to the
//! middle.

use oag_core::math::Vec3;
use oag_physics::{CollisionWorld, Ray, Raycaster, Surface};
use oag_vex::pads::PadVolume;

/// How far either side of the chosen offset must also be plain floor: about a
/// hull's half-width plus a little. **Chosen, not measured.**
const CLEARANCE: f32 = 2.5;

/// Lateral search step. **Chosen.**
const STEP: f32 = 0.5;

/// Travel over which the move eases in before the first marked sample and out
/// after the last, so the line's heading changes gently. **Chosen, not
/// measured.**
const EASE: f32 = 120.0;

/// The surface straight under `point + lateral * offset`, along `-up`, within
/// `reach` either side.
fn surface_at(
    collision: &CollisionWorld,
    point: Vec3,
    up: Vec3,
    lateral: Vec3,
    offset: f32,
    reach: f32,
) -> Option<Surface> {
    let origin = point + lateral * offset + up * reach;
    collision
        .raycast(Ray::new(origin, -up, reach * 2.0), None, false)
        .map(|hit| hit.surface)
}

fn plain(surface: Option<Surface>) -> bool {
    surface == Some(Surface::Floor)
}

/// Moves `points` off magstrips on every takeoff run-up, rebasing `corridor`.
/// Returns which samples moved, easing included (`oag_ai::Line::with_off_strip`).
pub(super) fn off_magstrips(
    points: &mut [Vec3],
    corridor: &mut [oag_ai::Frame],
    ups: &[Vec3],
    takeoff: &[bool],
    collision: &CollisionWorld,
    reach: f32,
) -> Vec<bool> {
    let n = points.len();
    let mut moved_at = vec![false; n];
    if corridor.len() != n || ups.len() != n || takeoff.len() != n {
        return moved_at;
    }
    let mut targets = Vec::new();
    for i in (0..n).filter(|&i| takeoff[i]) {
        let frame = corridor[i];
        let probe =
            |offset: f32| surface_at(collision, points[i], ups[i], frame.lateral, offset, reach);
        if probe(0.0) != Some(Surface::MagFloor) {
            continue;
        }
        let fits = |offset: f32| {
            offset - CLEARANCE >= frame.left
                && offset + CLEARANCE <= frame.right
                && plain(probe(offset))
                && plain(probe(offset - CLEARANCE))
                && plain(probe(offset + CLEARANCE))
        };
        let reach_out = frame.right.max(-frame.left);
        let mut k = 1;
        let found = loop {
            let d = STEP * k as f32;
            if d > reach_out {
                break None;
            }
            // Right first on a tie, deterministically.
            if fits(d) {
                break Some(d);
            }
            if fits(-d) {
                break Some(-d);
            }
            k += 1;
        };
        if let Some(offset) = found {
            targets.push(oag_ai::line_shift::Target { index: i, offset });
        }
    }
    let before = points.to_vec();
    oag_ai::line_shift::toward(points, corridor, &targets, 0.0, EASE, 0.0);
    // And the room a driver may stray into stops short of the strip, on every
    // sample the move reached: a pilot's own line, or one handed back in
    // traffic, otherwise wanders straight back onto it. Measured: in a field
    // of Aces at VENOM the craft that still fell were the ones a rival had
    // pushed back across, at -5 to -8 units, on the run-up.
    for i in 0..n {
        let moved = (points[i] - before[i]).dot(corridor[i].lateral);
        if moved == 0.0 {
            continue;
        }
        moved_at[i] = true;
        let frame = corridor[i];
        let probe =
            |offset: f32| surface_at(collision, points[i], ups[i], frame.lateral, offset, reach);
        // The strip lies the way the line came from.
        let toward_strip = -moved.signum();
        let room = if toward_strip < 0.0 {
            -frame.left
        } else {
            frame.right
        };
        let mut edge = room;
        let mut d = 0.0;
        while d <= room {
            if probe(toward_strip * d) == Some(Surface::MagFloor) {
                edge = (d - CLEARANCE).max(0.0);
                break;
            }
            d += STEP;
        }
        if toward_strip < 0.0 {
            corridor[i].left = corridor[i].left.max(-edge);
        } else {
            corridor[i].right = corridor[i].right.min(edge);
        }
    }
    moved_at
}

/// How far either side of the line a pad is looked for. **Chosen.**
const PAD_REACH: f32 = 20.0;

/// How far inside the pads' edges the corridor stops, so a pilot's own line keeps its
/// craft's centre, which is what a pad tests, off them. **Chosen, not measured.**
const PAD_MARGIN: f32 = 0.5;

/// The lateral search step for a pad's edge. **Chosen.**
const PAD_STEP: f32 = 0.125;

/// The offsets of the nearest pad edge left and right of `point`, where there is a pad on
/// both sides and one is within [`CLEARANCE`]. `None` on a pad: a line that takes it has
/// a plan that takes it.
fn channel(point: Vec3, lateral: Vec3, pads: &[PadVolume]) -> Option<(f32, f32)> {
    // Most samples are near no pad at all. A box's nearest point is no nearer than this.
    let near: Vec<&PadVolume> = pads
        .iter()
        .filter(|pad| pad.distance(point.to_array()) <= PAD_REACH)
        .collect();
    if near.len() < 2 {
        return None;
    }
    let on_pad = |offset: f32| {
        near.iter()
            .any(|pad| pad.contains((point + lateral * offset).to_array()))
    };
    if on_pad(0.0) {
        return None;
    }
    let edge = |side: f32| {
        (1..=(PAD_REACH / PAD_STEP) as u32)
            .map(|step| side * PAD_STEP * step as f32)
            .find(|&offset| on_pad(offset))
    };
    let (left, right) = (edge(-1.0)?, edge(1.0)?);
    (right.min(-left) < CLEARANCE).then_some((left, right))
}

/// Moves `points` to the middle of the road between two speed pads on every takeoff run-up
/// that has such a pair, and narrows `corridor` to it. The move holds from the pair
/// back to the run-up's start, or to the pair before it, so the craft is settled on it by
/// the pads. Returns how many samples have a pair beside them.
pub(super) fn between_pads(
    points: &mut [Vec3],
    corridor: &mut [oag_ai::Frame],
    takeoff: &[bool],
    pads: &[PadVolume],
) -> usize {
    let n = points.len();
    if corridor.len() != n || takeoff.len() != n || pads.len() < 2 {
        return 0;
    }
    let found: Vec<Option<(f32, f32)>> = (0..n)
        .map(|i| {
            takeoff[i]
                .then(|| channel(points[i], corridor[i].lateral, pads))
                .flatten()
        })
        .collect();
    let count = found.iter().flatten().count();
    if count == 0 {
        return 0;
    }
    let mut held = found.clone();
    // Twice round, so a run-up that wraps past sample zero carries its pair too.
    for i in (0..2 * n).rev().map(|i| i % n) {
        if takeoff[i] && held[i].is_none() {
            let next = (i + 1) % n;
            held[i] = takeoff[next].then_some(held[next]).flatten();
        }
    }
    let targets: Vec<_> = held
        .iter()
        .enumerate()
        .filter_map(|(index, pair)| {
            pair.map(|(left, right)| oag_ai::line_shift::Target {
                index,
                offset: (left + right) * 0.5,
            })
        })
        .collect();
    let before = points.to_vec();
    oag_ai::line_shift::toward(points, corridor, &targets, 0.0, EASE, 0.0);
    for i in 0..n {
        let Some((left, right)) = held[i] else {
            continue;
        };
        let moved = (points[i] - before[i]).dot(corridor[i].lateral);
        let frame = &mut corridor[i];
        frame.left = frame.left.max((left - moved + PAD_MARGIN).min(0.0));
        frame.right = frame.right.min((right - moved - PAD_MARGIN).max(0.0));
    }
    count
}

#[cfg(test)]
mod tests;
