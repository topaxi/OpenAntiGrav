//! The collision cage's track half: which control point a craft is over, and the sibling
//! path's at a fork. The geometry and the push are `oag_physics::cage`.
//!
//! `FUN_08831aa4` locates the box collider's centre with `AiTrack_UpdateCursor(500.0, ..)`
//! and builds the located **control point's** cross-section, not an interpolated sample.
//! The cursor is a three-nearest scan refined by a walk to each candidate's best point
//! (`docs/formats/track.md`, "Locating a ship on the track"), so the nearest control point
//! over every path is what it settles on; this scans for it directly, no cursor kept.
//! Ties go to the first in file order.
//!
//! **Built only where the original runs it**: the header flag `FUN_0887d36c` reads
//! (`oag_vex::track::cage_flag`), on a spline version that carries the eight cage bytes.
//! See `docs/ghidra/functions/psp-pulse-usa/collision-cage.md`.

use oag_core::math::Vec3;
use oag_physics::cage::{Containment, Located, Section};
use oag_vex::track::{AiTrack, CAGE_VERSION, SHORT_POINT_VERSION, SplinePoint};

/// One path's control points as the cage reads them.
#[derive(Debug, Clone, PartialEq)]
struct CagePath {
    /// Lifted positions, what the locate measures to.
    points: Vec<Vec3>,
    /// Each point's cross-section.
    sections: Vec<Section>,
    /// `AiTrack_LocateOnSiblingPath` (`0x0887d4d4`): the other successor of this path's
    /// entry junction, else another predecessor of its exit junction.
    sibling: Option<usize>,
    /// The box around each run of [`RUN`] points, so that the search can pass over a run.
    boxes: Vec<Bounds>,
    /// The box around each stretch of [`STRETCH`] of these.
    stretches: Vec<Bounds>,
}

/// The lowest and the highest corner of a box.
type Bounds = (Vec3, Vec3);

/// How many consecutive points share one box.
const RUN: usize = 16;

/// How many consecutive boxes share one of their own.
const STRETCH: usize = 8;

impl CagePath {
    fn new(points: Vec<Vec3>, sections: Vec<Section>, sibling: Option<usize>) -> Self {
        let around = |lo: Vec3, hi: Vec3, (a, b): Bounds| (lo.min(a), hi.max(b));
        let boxes: Vec<Bounds> = points
            .chunks(RUN)
            .map(|run| {
                run.iter()
                    .fold((run[0], run[0]), |(lo, hi), &p| around(lo, hi, (p, p)))
            })
            .collect();
        let stretches = boxes
            .chunks(STRETCH)
            .map(|run| run.iter().fold(run[0], |(lo, hi), &b| around(lo, hi, b)))
            .collect();
        Self {
            points,
            sections,
            sibling,
            boxes,
            stretches,
        }
    }
}

/// A track's cage, ready to locate against.
#[derive(Debug, Clone, PartialEq)]
pub struct CageTrack {
    paths: Vec<CagePath>,
}

impl CageTrack {
    /// The cage of `ai`, or `None` when the original would not run one on it: the header
    /// flag clear (`flag`, `oag_vex::track::cage_flag` of the same payload), or a spline
    /// version without the cage bytes (before [`CAGE_VERSION`], or the short points of
    /// [`SHORT_POINT_VERSION`] onwards).
    #[must_use]
    pub fn new(ai: &AiTrack, flag: bool) -> Option<Self> {
        let authored = (CAGE_VERSION..SHORT_POINT_VERSION).contains(&ai.version);
        if !flag || !authored {
            return None;
        }
        let paths = ai
            .paths
            .iter()
            .enumerate()
            .map(|(index, path)| {
                CagePath::new(
                    path.points.iter().map(lifted).collect(),
                    path.points.iter().map(section).collect(),
                    sibling(ai, index),
                )
            })
            .collect();
        Some(Self { paths })
    }

    /// How many control points the cage covers.
    #[must_use]
    pub fn point_count(&self) -> usize {
        self.paths.iter().map(|p| p.points.len()).sum()
    }

    /// Where the cage looks for a box centred at `centre`.
    #[must_use]
    pub fn locate(&self, centre: Vec3) -> Option<Located> {
        self.locate_from(centre, None)
    }

    /// [`Self::locate`], told a control point thought to be near `centre`.
    ///
    /// **`near` only bounds the search, so it never changes the answer**: no point farther
    /// than it can be the nearest, wherever it is. A wrong one costs time, and one that names
    /// no point is not used.
    #[must_use]
    pub fn locate_from(&self, centre: Vec3, near: Option<ControlPoint>) -> Option<Located> {
        let near = near.map(|near| (usize::from(near.path), near.point));
        let (path, index) = nearest(
            self.paths.iter().enumerate(),
            centre,
            self.bound(near, centre),
        )?;
        let at = &self.paths[path];
        let point = at.points[index];
        // `AiTrack_UpdateCursor(500.0, .., only = sibling)` from the located point's own
        // position, not the craft's.
        let sibling = at.sibling.and_then(|other| {
            let beside = &self.paths[other];
            // The arms of a fork run side by side, so the same share of the way is close.
            let along = index * beside.points.len() / at.points.len();
            let bound = self.bound(Some((other, along)), point);
            let (_, index) = nearest(std::iter::once((other, beside)), point, bound)?;
            Some(beside.sections[index])
        });
        Some(Located {
            point,
            section: at.sections[index],
            sibling,
        })
    }

    /// The squared distance from `to` to the point `near` names or to the one after it,
    /// whichever is less.
    fn bound(&self, near: Option<(usize, usize)>, to: Vec3) -> Option<f32> {
        let (path, index) = near?;
        let pair = self.paths.get(path)?.points.get(index..)?.iter().take(2);
        pair.map(|&point| (point - to).length_squared())
            .reduce(f32::min)
    }
}

/// A control point by its path and its place on it, both in the track file's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlPoint {
    pub path: u16,
    pub point: usize,
}

impl Containment for CageTrack {
    fn outside(&self, point: Vec3) -> Option<(Vec3, Vec3)> {
        self.locate(point)?.outside(point)
    }
}

/// The cage's pass on one craft, right after its `oag_physics::step`: where the original
/// runs it, in the ship entity update after `Body_StepWorld` (`FUN_088418e0`, `0x08842384`),
/// for the human (`entity+0x368 == 0`) and every AI craft (`2`) alike.
///
/// Corners and locate from the pose the hull was tested at, impulses on the body as the
/// hull left it (`oag_physics::cage::resolve`). A track with no cage does nothing.
///
/// The response's `reset` is the original's `Ship_SetState(3)`; the caller turns it
/// into a reset.
///
/// **A craft in state 6 is skipped**, as the original's cage block gates on
/// `entity+0x8c != 6` (`0x08842328`-`0x08842364`): outside the Eliminator that is a wreck
/// 1.5 s after it finished exploding ([`oag_physics::damage::in_state_6`];
/// `eliminator_route` is the mode fact). A wreck still exploding, in state 4 or 5, is
/// caged. **Not ported:** the original's finished player, which also reads `6`.
///
/// `near` is a control point thought to be near the craft ([`CageTrack::locate_from`]).
pub fn pass(
    cage: Option<&CageTrack>,
    near: Option<ControlPoint>,
    state: &mut oag_physics::ShipState,
    handling: &oag_physics::Handling,
    wall: &oag_physics::WallResponse,
    eliminator_route: bool,
) -> oag_physics::cage::CageResponse {
    let Some(cage) = cage else {
        return oag_physics::cage::CageResponse::default();
    };
    if oag_physics::damage::in_state_6(state, eliminator_route) {
        return oag_physics::cage::CageResponse::default();
    }
    let located = cage.locate_from(wall.synced_position, near);
    oag_physics::cage::resolve(
        state,
        handling,
        wall.synced_position,
        wall.synced_orientation,
        located.as_ref(),
    )
}

/// The squared distance from `to` to the nearest face of a box: no point in it is nearer,
/// rounding included, as every step of a squared distance keeps the order.
fn nearest_in((lo, hi): Bounds, to: Vec3) -> f32 {
    (to.max(lo).min(hi) - to).length_squared()
}

/// The squared distance from `to` to the farthest corner of a box: no point in it is farther,
/// as in [`nearest_in`].
fn farthest_in((lo, hi): Bounds, to: Vec3) -> f32 {
    (lo - to).abs().max((hi - to).abs()).length_squared()
}

/// A squared distance that some point over `paths` is within, read off the boxes alone.
#[cold]
#[inline(never)]
fn bound_of_boxes<'a>(paths: impl Iterator<Item = (usize, &'a CagePath)> + Clone, to: Vec3) -> f32 {
    let far = |&bounds: &Bounds| farthest_in(bounds, to);
    let mut within = paths
        .clone()
        .flat_map(|(_, at)| at.stretches.iter().map(far))
        .fold(f32::INFINITY, f32::min);
    for (_, at) in paths {
        for (&stretch, boxes) in at.stretches.iter().zip(at.boxes.chunks(STRETCH)) {
            if nearest_in(stretch, to) <= within {
                within = boxes.iter().map(far).fold(within, f32::min);
            }
        }
    }
    within
}

/// The nearest point over `paths`, the first of equally near ones.
///
/// `within` is the squared distance to any one of these points, where the caller knows one:
/// what is farther is passed over.
fn nearest<'a>(
    paths: impl Iterator<Item = (usize, &'a CagePath)> + Clone,
    to: Vec3,
    within: Option<f32>,
) -> Option<(usize, usize)> {
    let near = |&bounds: &Bounds| nearest_in(bounds, to);
    let within = within.unwrap_or_else(|| bound_of_boxes(paths.clone(), to));
    let mut best: Option<(usize, usize, f32)> = None;
    for (path, at) in paths {
        for (stretch, bounds) in at.stretches.iter().enumerate() {
            let ruled_out = |bound: f32, best: &Option<(usize, usize, f32)>| {
                bound > within || best.is_some_and(|(_, _, b)| bound >= b)
            };
            if ruled_out(near(bounds), &best) {
                continue;
            }
            let first = stretch * STRETCH;
            for (run, bounds) in at.boxes[first..].iter().take(STRETCH).enumerate() {
                if ruled_out(near(bounds), &best) {
                    continue;
                }
                let first = (first + run) * RUN;
                for (index, point) in at.points[first..].iter().take(RUN).enumerate() {
                    let d = (*point - to).length_squared();
                    if best.is_none_or(|(_, _, b)| d < b) {
                        best = Some((path, first + index, d));
                    }
                }
            }
        }
    }
    best.map(|(path, index, _)| (path, index))
}

fn lifted(point: &SplinePoint) -> Vec3 {
    Vec3::from_array(point.lifted_pos())
}

fn section(point: &SplinePoint) -> Section {
    Section::new(
        lifted(point),
        Vec3::from_array(point.tangent),
        Vec3::from_array(point.down),
        Vec3::from_array(point.lateral),
        point.cage,
    )
}

/// `AiTrack_LocateOnSiblingPath`'s pick, read at `0x0887d4d4`: the entry junction's other
/// successor (`+0x08`, else `+0x0c` when `+0x08` is this path), else the exit junction's
/// first predecessor that is not this path (`+0x00`, then `+0x04`).
fn sibling(ai: &AiTrack, path: usize) -> Option<usize> {
    let this = &ai.paths[path];
    let from_entry = this.entry.and_then(|j| {
        let next = ai.junctions[j].next;
        if next[0] == Some(path) {
            next[1]
        } else {
            next[0]
        }
    });
    from_entry.or_else(|| {
        let prev = ai.junctions[this.exit?].prev;
        prev.into_iter().flatten().find(|&p| p != path)
    })
}

#[cfg(test)]
mod tests;
