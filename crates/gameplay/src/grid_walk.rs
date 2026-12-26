//! Pulse PSP's grid walk: where `Race_ComputeGridLayout` puts each of the eight
//! slots, and which way each one faces.
//!
//! **Recovered from the original and checked against it three times over**
//! (2026-10-02, `docs/ghidra/functions/psp-pulse-usa/grid.md`): `Race_ComputeGridLayout`
//! (`0x0882b3b0`) locates the authored node on the track's spline, lays slot 8 on it, and
//! then, for each further slot, steps `19.8` units along the **located record's own
//! tangent** and locates again - `p(k+1) = locate(p(k) + tangent(k) * 19.8)` - so the
//! slots follow the curve and are not on a fixed spacing of samples. The heading is
//! `FUN_0882663c`'s: not the tangent but the unit sum of the left-edge and right-edge
//! chords over the next 20 units. Two properties of the original's locate matter more than
//! the rest, and both were fitted wrongly by earlier attempts before being read:
//!
//! - **It is a projection onto the curve, not a nearest sample.** `AiTrack_LocatePosition`
//!   takes the nearest control point, picks the segment between it and its nearer
//!   neighbour, and runs three Gauss-Newton steps from `t = 0.5` on the uniform cubic
//!   B-spline of the **lifted** control points (`pos - 3 * down`), clamping `t` to
//!   `0..=1` last (`FUN_0887c340`, `FUN_0887c1e0`). Resampling the spline at four samples a
//!   segment, as the rest of this project does, is where the old walk's 1.5-unit sawtooth
//!   came from.
//! - **The record it writes is scaled by `0.999756`.** `FUN_0887c7e8` blends the record
//!   with weights it multiplies by `vfim.s 0x3155`, a half-float immediate - `0.16662598`,
//!   where `1/6` is `0.16666667` - so every field of the located record (position,
//!   tangent, down, lateral, widths, the `w` lane) is `8190/8192` of the true blend. Read
//!   live: the `w` lane of every record on Metropia is exactly `0.999755859375`. The
//!   original's position scales toward the **world origin**, which is `0.00024` of the
//!   coordinate - 0.17 units at `x = -721` - and the step along the shortened tangent
//!   loses `0.00024` of 19.8. Both feed the chain, and dropping them is what put
//!   `01_Track`'s slots up to 0.5 units from the original's instead of 0.001.
//!
//! Measured against the original's eight craft on three circuits (xz, units): `01_Track`
//! 0.001 (it was 1.73), `16_Track` 0.043 (0.62), Metropia reversed 0.070 (1.13); headings
//! to 0.001 degrees on `16_Track` and `01_Track`, where the tangent was 0.045 out and the
//! `01_Track` slot-1 kink (0.22 degrees) was unexplained. See
//! `crates/raceplay/tests/grid_walk_ground_truth.rs`.

use oag_core::math::{Quat, Vec3};
use oag_vex::track::{AiTrack, Path, SplinePoint, basis};

use crate::spawn::{GRID_COLUMN_OFFSET, GRID_ROW_PITCH, GRID_SLOTS, Pose, orientation_from_axes};

/// What Pulse PSP's `FUN_0887c7e8` multiplies every field of a located record by:
/// `6 * 0x3155`, the weights' own `vfim.s` half-float immediate (`0.1666259765625`) in
/// place of `1/6`. Exact in `f32`, `8190 / 8192`. Pass it as `record_scale` for Pulse.
pub const RECORD_SCALE: f32 = 8190.0 / 8192.0;

/// The `record_scale` of a build whose blend weights are a whole `1/6`: 2048's Vita
/// eboot loads `0x3e2aaaab` (`docs/ghidra/functions/vita-2048-eu-v104/ai-locate.md`,
/// "The record's weights are a whole sixth").
pub const EXACT_RECORD_SCALE: f32 = 1.0;

/// How far ahead of a slot the heading looks: the `20.0` (`0x41a00000`) in `FUN_0882663c`.
pub const HEADING_LOOKAHEAD: f32 = 20.0;

/// The most the authored node may sit off its located centreline sample along the
/// sample's own down axis before the walk is not trusted.
///
/// **Chosen, not measured.** Twenty-three of the twenty-four circuit-directions put the
/// node 0.3 to 4.4 units off (it is a lateral stagger, not a height), and
/// `25_Track` reversed puts it 25.9 off: its nearest control point is on the ramp above.
/// What the original does there was not captured, so the caller keeps the node-anchored
/// grid on it.
pub const MAX_NODE_HEIGHT_OFFSET: f32 = 12.0;

/// A located spline sample, in the running game's form: the record
/// `AiTrack_LocatePosition` writes, which is what the walk reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Located {
    /// The centreline point, **lifted** (`pos - 3 * down`) and scaled by [`RECORD_SCALE`].
    pub position: Vec3,
    /// The interpolated tangent, scaled and not renormalised.
    pub tangent: Vec3,
    /// The interpolated down axis (into the surface), scaled.
    pub down: Vec3,
    /// The interpolated lateral axis (to the driver's right), scaled.
    pub lateral: Vec3,
    /// Half-width to the left of the centreline, scaled.
    pub half_width_left: f32,
    /// Half-width to the right, scaled.
    pub half_width_right: f32,
}

impl Located {
    /// The track's left edge at this sample.
    #[must_use]
    pub fn left_edge(&self) -> Vec3 {
        self.position - self.lateral * self.half_width_left
    }

    /// The track's right edge at this sample.
    #[must_use]
    pub fn right_edge(&self) -> Vec3 {
        self.position + self.lateral * self.half_width_right
    }
}

fn lifted(point: &SplinePoint) -> Vec3 {
    Vec3::from_array(point.lifted_pos())
}

fn control(path: &Path, index: isize) -> &SplinePoint {
    let last = path.points.len().saturating_sub(1) as isize;
    &path.points[index.clamp(0, last) as usize]
}

fn window(path: &Path, segment: isize) -> [&SplinePoint; 4] {
    [
        control(path, segment - 1),
        control(path, segment),
        control(path, segment + 1),
        control(path, segment + 2),
    ]
}

/// Three Gauss-Newton steps on the squared distance from t = 0.5, unclamped
/// (`FUN_0887c340` clamps once after them).
fn fit(window: [&SplinePoint; 4], position: Vec3) -> f32 {
    let corners = window.map(lifted);
    let mut t = 0.5f32;
    for _ in 0..3 {
        let weights = basis(t);
        let slope = basis_derivative(t);
        let mut point = Vec3::ZERO;
        let mut derivative = Vec3::ZERO;
        for k in 0..4 {
            point += corners[k] * weights[k];
            derivative += corners[k] * slope[k];
        }
        let speed = derivative.dot(derivative);
        if speed <= 0.0 {
            break;
        }
        t -= (point - position).dot(derivative) / speed;
        if !(0.0..=1.0).contains(&t) {
            break;
        }
    }
    t
}

/// The uniform cubic B-spline's derivative weights, the second polynomial
/// `FUN_0887c1e0` evaluates.
fn basis_derivative(t: f32) -> [f32; 4] {
    let t2 = t * t;
    let sixth = 1.0 / 6.0;
    [
        (-3.0 * t2 + 6.0 * t - 3.0) * sixth,
        (9.0 * t2 - 12.0 * t) * sixth,
        (-9.0 * t2 + 6.0 * t + 3.0) * sixth,
        3.0 * t2 * sixth,
    ]
}

/// How many paths the original's candidate scan keeps (`FUN_81214150` on 2048 keeps the
/// three nearest per cell).
const CANDIDATE_PATHS: usize = 3;

/// The squared distance from `position` to the road's cross-section at control point
/// `index`: the segment through the lifted control point along its lateral axis, from the
/// left half-width to the right (`FUN_81213e76` on 2048).
fn cross_section_distance_squared(point: &SplinePoint, position: Vec3) -> f32 {
    let lateral = Vec3::from_array(point.lateral);
    let offset = position - lifted(point);
    let along = offset
        .dot(lateral)
        .clamp(-point.half_width_left, point.half_width_right);
    (offset - lateral * along).length_squared()
}

/// The `(path, control point)` a query belongs to: each path's nearest control point, the
/// three nearest paths kept, and of those the one whose road cross-section the query is
/// nearest to. Where two roads overlap the nearest centreline is not the answer
/// (`docs/ghidra/functions/vita-2048-eu-v104/ai-locate.md`, "What the choice measures").
fn choose_candidate(ai: &AiTrack, position: Vec3) -> Option<(usize, usize)> {
    let mut nearest: Vec<(f32, usize, usize)> = Vec::new();
    for (path_index, path) in ai.paths.iter().enumerate() {
        let mut best: Option<(f32, usize)> = None;
        for (index, point) in path.points.iter().enumerate() {
            let distance = (lifted(point) - position).length_squared();
            // Strictly nearer, so a tie keeps the earlier point.
            if best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, index));
            }
        }
        if let Some((distance, index)) = best {
            nearest.push((distance, path_index, index));
        }
    }
    nearest.sort_by(|a, b| a.0.total_cmp(&b.0));
    nearest.truncate(CANDIDATE_PATHS);
    let mut chosen: Option<(f32, usize, usize)> = None;
    for &(_, path_index, index) in &nearest {
        let distance =
            cross_section_distance_squared(&ai.paths[path_index].points[index], position);
        if chosen.is_none_or(|(best, _, _)| distance < best) {
            chosen = Some((distance, path_index, index));
        }
    }
    chosen.map(|(_, path, index)| (path, index))
}

/// `AiTrack_LocatePosition(100.0, track, &record, position, 0, -1, 0)` on a fresh cursor:
/// the record of the curve's nearest point to `position`.
///
/// `None` when the track has no control points.
///
/// The window of four control points the projection runs on crosses a junction where the path
/// ends under it ([`project_across`]).
///
/// **Not ported: the hash cache.** The original seeds its search from a spatial hash; this
/// scans every control point.
#[must_use]
pub fn locate(ai: &AiTrack, position: Vec3, record_scale: f32) -> Option<Located> {
    let (path, point) = choose_candidate(ai, position)?;
    Some(project_across(
        ai,
        Cursor { path, point },
        position,
        record_scale,
    ))
}

/// A place among a track's control points that steps across junctions, as the original's does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cursor {
    path: usize,
    point: usize,
}

impl Cursor {
    fn of(self, ai: &AiTrack) -> &SplinePoint {
        &ai.paths[self.path].points[self.point]
    }

    /// The control point after this one: at a path's end, the first of the junction's primary
    /// way on. `None` where nothing follows. The alternate way is taken only by a caller that
    /// names a path to avoid, and the grid names none.
    fn next(self, ai: &AiTrack) -> Option<Self> {
        let path = &ai.paths[self.path];
        if self.point + 1 < path.points.len() {
            return Some(Self {
                point: self.point + 1,
                ..self
            });
        }
        let onward = ai.junctions.get(path.exit?)?.next[0]?;
        (!ai.paths.get(onward)?.points.is_empty()).then_some(Self {
            path: onward,
            point: 0,
        })
    }

    /// The control point before this one: at a path's start, the last of the junction's
    /// primary way in.
    fn previous(self, ai: &AiTrack) -> Option<Self> {
        if self.point > 0 {
            return Some(Self {
                point: self.point - 1,
                ..self
            });
        }
        let inward = ai.junctions.get(ai.paths[self.path].entry?)?.prev[0]?;
        Some(Self {
            path: inward,
            point: ai.paths.get(inward)?.points.len().checked_sub(1)?,
        })
    }
}

/// [`project`] with the window carried across the junctions at a path's ends (Omega's
/// `AiTrack_ProjectPosition`, `docs/ghidra/functions/ps4-omega-eu/grid-layout.md`).
///
/// The original steps its cursor two points on and then back past the nearest one, so where
/// the way on came from a side path the points behind are the primary path's. Where a path
/// ends in nothing the window clamps, as in [`project`].
fn project_across(ai: &AiTrack, nearest: Cursor, position: Vec3, record_scale: f32) -> Located {
    let ahead = nearest.next(ai).and_then(|one| Some((one, one.next(ai)?)));
    let behind = match ahead {
        Some((_, two)) => two
            .previous(ai)
            .and_then(|at| at.previous(ai))
            .and_then(|at| at.previous(ai)),
        None => nearest.previous(ai),
    };
    let (Some((next, after)), Some(previous)) = (ahead, behind) else {
        return project(
            &ai.paths[nearest.path],
            nearest.point,
            position,
            record_scale,
        );
    };
    let away = |at: Cursor| (lifted(at.of(ai)) - position).length_squared();
    let window = if away(next) > away(previous) {
        let before = previous.previous(ai).unwrap_or(previous);
        [before, previous, nearest, next]
    } else {
        [previous, nearest, next, after]
    }
    .map(|at| at.of(ai));
    blend(window, fit(window, position), record_scale)
}

/// The projection half of `AiTrack_LocatePosition` once it holds a path and the
/// control point `nearest` to `position` on it: the segment between that point and
/// its nearer neighbour, three Gauss-Newton steps from `t = 0.5`, `t` clamped to
/// `0..=1`, and the record blended there (`docs/formats/track.md`, "Locating a ship
/// on the track"). At a path's ends the window clamps onto the end point;
/// [`locate`]'s crosses the junction.
///
/// # Panics
///
/// When `path` has no control points.
#[must_use]
pub fn project(path: &Path, nearest: usize, position: Vec3, record_scale: f32) -> Located {
    let at = nearest as isize;

    // The segment between the nearest control point and whichever neighbour is nearer.
    let previous = (lifted(control(path, at - 1)) - position).length_squared();
    let next = (lifted(control(path, at + 1)) - position).length_squared();
    let mut segment = if next < previous { at } else { (at - 1).max(0) };
    let mut t = fit(window(path, segment), position);
    // At the last control point `at + 1` clamps back onto the point itself, so `next`
    // always wins and the segment is the end-clamped one that spans only the final
    // sixth of a spacing on a straight. A query that lies behind that stub belongs to the segment
    // before it.
    if segment == at && at > 0 && at + 1 >= path.points.len() as isize && t < 0.0 {
        segment = at - 1;
        t = fit(window(path, segment), position);
    }
    blend(window(path, segment), t, record_scale)
}

/// The record at `t` of a window, clamped into it and blended with the build's own weights
/// (`record_scale`).
fn blend(window: [&SplinePoint; 4], t: f32, record_scale: f32) -> Located {
    let weights = basis(t.clamp(0.0, 1.0)).map(|w| w * record_scale);
    let vector = |field: fn(&SplinePoint) -> Vec3| {
        let mut out = Vec3::ZERO;
        for k in 0..4 {
            out += field(window[k]) * weights[k];
        }
        out
    };
    let scalar = |field: fn(&SplinePoint) -> f32| {
        let mut out = 0.0;
        for k in 0..4 {
            out += field(window[k]) * weights[k];
        }
        out
    };
    Located {
        position: vector(lifted),
        tangent: vector(|p| Vec3::from_array(p.tangent)),
        down: vector(|p| Vec3::from_array(p.down)),
        lateral: vector(|p| Vec3::from_array(p.lateral)),
        half_width_left: scalar(|p| p.half_width_left),
        half_width_right: scalar(|p| p.half_width_right),
    }
}

/// `FUN_0882663c`: the heading at a located point.
///
/// Locates the point again, steps [`HEADING_LOOKAHEAD`] along its tangent, locates that,
/// and returns the unit sum of the unit chord of the left edge and the unit chord of the
/// right edge between the two. Forward is therefore the direction the *track's edges*
/// run, which on a widening or bending straight is not the centreline's tangent.
fn heading(ai: &AiTrack, at: Vec3, record_scale: f32) -> Option<Vec3> {
    let here = locate(ai, at, record_scale)?;
    let ahead = locate(
        ai,
        here.position + here.tangent * HEADING_LOOKAHEAD,
        record_scale,
    )?;
    let left = (ahead.left_edge() - here.left_edge()).normalize_or_zero();
    let right = (ahead.right_edge() - here.right_edge()).normalize_or_zero();
    Some((left + right).normalize_or_zero())
}

/// One slot of the walk, before it is dropped onto the road.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WalkedSlot {
    /// The slot on the lifted curve, and the way it faces.
    pub pose: Pose,
    /// The located record's down axis: the pose's own is squared up against its heading.
    pub down: Vec3,
}

/// The eight slots of a grid, slot 1 first.
///
/// Positions are the **lifted centreline walk plus the lateral stagger**: the world
/// height is the located sample's, three units above its surface line, and callers drop
/// it onto the collision under it as the original's own raycasts do. The orientation is
/// [`heading`] with the sample's up.
///
/// `node` is the authored `Start Position`'s position. `None` when the track has no
/// control points, or when the node is further than [`MAX_NODE_HEIGHT_OFFSET`] from the
/// sample it locates along that sample's down axis.
///
/// Always steps **forward** along the located tangent, never the decompile's
/// reversed branch (`-19.8`, slot order flipped): Metropia reversed is laid out forward,
/// measured, and no Pulse circuit-direction's node faces against its spline.
#[must_use]
pub fn walk(
    ai: &AiTrack,
    node: Vec3,
    record_scale: f32,
) -> Option<[WalkedSlot; GRID_SLOTS as usize]> {
    let mut at = locate(ai, node, record_scale)?;
    let down = at.down.normalize_or_zero();
    if (node - at.position).dot(down).abs() > MAX_NODE_HEIGHT_OFFSET {
        return None;
    }
    // Which edge the node is nearer sets the side of the first `10.0`, and the sides
    // alternate from there.
    let half = 0.5 * GRID_COLUMN_OFFSET;
    let mut sign = if (node - at.left_edge()).length() < (node - at.right_edge()).length() {
        -half
    } else {
        half
    };

    let mut slots = [WalkedSlot {
        pose: Pose {
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
        },
        down: Vec3::ZERO,
    }; GRID_SLOTS as usize];
    for index in (0..GRID_SLOTS as usize).rev() {
        // The midpoint of the two edges, and the unit direction from it to the right edge.
        let left = at.left_edge();
        let right = at.right_edge();
        let middle = 0.5 * (left + right);
        let across = right - middle;
        let across = if across.length_squared() > 1e-4 {
            across.normalize_or_zero()
        } else {
            across
        };
        let forward = heading(ai, at.position, record_scale)?;
        slots[index] = WalkedSlot {
            pose: Pose {
                position: middle + across * sign,
                orientation: orientation_from_axes(forward, -at.down),
            },
            down: at.down,
        };
        if index > 0 {
            at = locate(ai, at.position + at.tangent * GRID_ROW_PITCH, record_scale)?;
            sign = -sign;
        }
    }
    Some(slots)
}

#[cfg(test)]
mod tests;
