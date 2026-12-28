//! The track as a closed loop with a distance along it.
//!
//! # Why this exists
//!
//! Nothing in the original tells us where a lap begins. `gate` (`.vex` class
//! `0x3ca`) has no runtime class registration, and no lap or split logic was
//! found anywhere in the executable - see
//! `docs/formats/track.md#where-is-lap-counting`. The track file does carry a
//! `Start Position`, but that is a **grid slot**, not a start line: it sits 3.3
//! and 20.5 units off the spline's own centreline, and a real time trial was
//! measured starting 139.7 units away from it.
//!
//! So a lap is defined here rather than recovered, and this module is where that
//! definition lives. See `docs/gameplay/lap-counting.md` for the confidence score
//! and for what would retire it.
//!
//! # What is recovered
//!
//! The *shape* of the loop is not invented. `AiTrack` stores paths joined by
//! 2-in/2-out junctions, and the original's own traversal - recovered at
//! confidence 88, `docs/formats/track.md:365-381` - follows `next_primary` and
//! only takes `next_alternate` when an `excluded_path` argument says to:
//!
//! ```text
//! Path *next = path->exit->next_primary;
//! if (path->exit->next_alternate && index(next) == excluded_path)
//!     next = path->exit->next_alternate;   // branch selection
//! ```
//!
//! [`Course`] therefore walks the **primary** chain. Alternate paths are kept
//! beside it twice over: as [`Branch`]es, the narrow view a Repulser's fork
//! wave walks, and as [`Route`]s, every way from a ring fork back to the ring,
//! which is what an opponent drives (`docs/gameplay/ai.md`, "Branch choice at a
//! fork").
//!
//! **An alternate is a real detour, not a second line over the same stretch.**
//! That used to be written here of `05_Track`, and measured 2026-10-05
//! (`cargo run -p oag-game --example fork_survey`) it is wrong: Pulse's three
//! alternates (05, 07, 14) stray 63 to 241 units from the ring, and 2048's up
//! to 300 (`subway`). A craft that far out is beyond [`Course::locate`]'s
//! reacquire distance, so `locate` searches the routes near its hint as well
//! and reads progress off the ring span a route stands in for - see
//! [`Course::locate_on_route`].

use std::ops::Range;

use oag_core::math::Vec3;
use oag_vex::track::AiTrack;

pub mod branch;
mod landing;
pub mod route;
pub use branch::Branch;
pub use landing::RoadPoint;
pub use route::Route;

/// A track walked into a closed ring, with cumulative distance along it.
///
/// A flat `Vec` scanned in order, not a spatial index: the nearest-point
/// comparison feeds simulation state, so the order it happens in must not vary
/// between runs, and ties go to the earlier point. Same rule, and the same
/// reason, as `Spline::nearest` in the composition root. See
/// `docs/architecture/determinism.md`.
#[derive(Debug, Clone, PartialEq)]
pub struct Course {
    /// Ring points, in travel order.
    positions: Vec<Vec3>,
    /// Which path each point came from, parallel to [`Self::positions`].
    paths: Vec<u16>,
    /// Distance from `positions[0]` to each point, parallel to it and
    /// non-decreasing. Element 0 is always `0.0`.
    distance: Vec<f32>,
    /// The full way round, including the closing step from the last point back
    /// to the first.
    length: f32,
    /// How far the points of each run of [`Self::BLOCK`] ring points reach from the run's
    /// first, for [`Self::nearest_global`].
    block_reach: Vec<f32>,
    /// The point distance is measured from - the start line.
    start_index: usize,
    /// The widest half-width anywhere on the ring.
    max_half_width: f32,
    /// The midpoint of the track's two edges at each ring point, parallel to
    /// [`Self::positions`]: `pos - lateral * half_width_left` and
    /// `pos + lateral * half_width_right`, averaged. Where the original puts a
    /// Repulser wave (`Repulser_AdvanceWave`, `0x08876914`).
    centres: Vec<Vec3>,
    /// The AI corridor's width at each ring point, `ai_bound_right -
    /// ai_bound_left`, parallel to [`Self::positions`]. The lateral bound of a
    /// Repulser wave's sweep (`RepulserPool_SweepTargets`, `0x0886d5c8`).
    corridor_widths: Vec<f32>,
    /// The spline points' light scales blended at each ring point, parallel to
    /// [`Self::positions`] - what a craft's hull lights are scaled by there.
    light_scales: Vec<[u8; 4]>,
    /// What the light scales of each [`Self::STEPS_PER_SEGMENT`] ring points blend from.
    light_blends: Vec<branch::LightBlend>,
    /// The alternate paths off the ring - see [`branch`].
    branches: Vec<Branch>,
    /// Every way round every fork - see [`route`].
    routes: Vec<Route>,
}

/// Where a position sits on the course.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Located {
    /// Index of the nearest ring point.
    pub index: usize,
    /// Distance from the start line, in track units, in `0.0..length`.
    pub progress: f32,
    /// How far the position is from that ring point.
    ///
    /// A ship well inside this is on the track; a large value means the nearest
    /// point is not meaningful and the caller should not trust `progress`.
    pub offset: f32,
}

/// The sample a position was found on, before it is read as a place on the ring.
#[derive(Debug, Clone, Copy)]
enum Fix {
    /// A ring point.
    Ring { index: usize, offset: f32 },
    /// A sample of a route off the ring, `route` its index in [`Course::routes`].
    Route {
        route: usize,
        sample: usize,
        offset: f32,
    },
}

impl Fix {
    fn offset(self) -> f32 {
        match self {
            Self::Ring { offset, .. } | Self::Route { offset, .. } => offset,
        }
    }

    /// `other` when it is nearer, else this one.
    fn or_nearer(self, other: Option<Self>) -> Self {
        other
            .filter(|fix| fix.offset() < self.offset())
            .unwrap_or(self)
    }
}

impl Course {
    /// Samples per control-point interval.
    ///
    /// The same four `Spline::from_track` and `oag_render::track` use, so the
    /// ring, the locator table and the drawn ribbon all agree about where the
    /// track is.
    pub const STEPS_PER_SEGMENT: usize = 4;

    /// Ring points searched either side of the hint before giving up on it.
    ///
    /// At four samples per control-point interval and roughly six units between
    /// control points, 64 points is around 96 units of track either side - far
    /// more than a ship covers in one tick at any speed class, and still a
    /// hundredth of the scan a full pass costs.
    pub const WINDOW: usize = 64;

    /// Ring points in one block of a full scan ([`Self::nearest_global`]).
    const BLOCK: usize = 32;

    /// How far round the ring from the hint a route's sample may stand in for it and still be
    /// searched, in mean point spacings.
    ///
    /// Twice [`Self::WINDOW`]: a route's place on the ring is read by its share of the way, so it
    /// can be out of step with the ring beside it where the two meet, by 103 units on 2048's
    /// `mall`.
    const ROUTE_WINDOW: usize = 2 * Self::WINDOW;

    /// How many track half-widths past the nearest windowed point counts as
    /// "the window lost it", triggering a full scan.
    ///
    /// The scale comes from the track's own widest half-width rather than from a
    /// number somebody picked, so it travels between circuits.
    pub const REACQUIRE_HALF_WIDTHS: f32 = 4.0;

    /// How far ahead of the authored grid slot the start line is, in track
    /// units along the spline's tangent at the slot.
    ///
    /// **Recovered from the original, not measured.** `RaceManager_Construct`
    /// (`0x08829124`) locates the `Start Position` node on the spline, steps
    /// `154.0` units along that sample's tangent in a straight line, locates
    /// *that* point on the spline, and keeps its arc position as the line the
    /// lap counter compares against
    /// (`docs/ghidra/functions/psp-pulse-usa/race-progress.md`). The literal
    /// is `0x431a0000` in the binary and the same on every circuit, which is
    /// why the previous single-capture constant (137.9 units, fitted on
    /// Talon's Junction) happened to work on Moa Therma too: it was standing in
    /// for this.
    ///
    /// The two numbers are not the same quantity. 137.9 is where the original
    /// *spawns* the craft relative to the slot
    /// (`the_authored_slot_matches_the_captured_start`,
    /// `crates/game/tests/race_ground_truth.rs`); the line is a few units
    /// further on, so a craft starts behind it and its first crossing starts the
    /// race rather than counting a lap - the original's `started` flag, this
    /// crate's [`RaceState`]'s lap gate.
    ///
    /// # Which side of the engine/title seam this is on
    ///
    /// Pulse's code: a literal in `RaceManager_Construct`, like the force-law
    /// literals `oag_physics::params` files under the title. It stays here
    /// rather than in `oag-pulse` only because `Course` is the one place that
    /// can apply it; the number is the title's.
    pub const START_LINE_ADVANCE: f32 = 154.0;

    /// Walks a decoded spline graph into a closed ring.
    ///
    /// `start_near` is the track's authored `Start Position`, when it has one.
    /// The nearest ring point to it becomes distance zero. Pass `None` and the
    /// ring's own first point is used instead, which claims nothing beyond "the
    /// loop starts somewhere".
    ///
    /// Returns `None` when the primary chain does not close - an open track, or
    /// a graph this walk does not understand. `None` is deliberate rather than a
    /// best-effort ring: a lap counter running on a course that is not a loop
    /// would produce plausible, wrong numbers.
    #[must_use]
    pub fn from_track(ai: &AiTrack, start_near: Option<Vec3>) -> Option<Self> {
        let ring = primary_ring(ai)?;

        let mut positions = Vec::new();
        let mut paths = Vec::new();
        let mut centres = Vec::new();
        let mut corridor_widths = Vec::new();
        let mut light_scales = Vec::new();
        let mut light_blends = Vec::new();
        let mut max_half_width = 0.0f32;
        let mut first = vec![None; ai.paths.len()];
        for &path_index in &ring {
            let path = ai.paths.get(path_index)?;
            first[path_index] = Some(positions.len());
            light_blends.extend(branch::light_blends(path));
            for sample in branch::sample_path(path) {
                positions.push(sample.pos);
                centres.push(sample.centre);
                corridor_widths.push(sample.corridor_width);
                light_scales.push(sample.light_scale);
                paths.push(u16::try_from(path_index).unwrap_or(u16::MAX));
                max_half_width = max_half_width
                    .max(sample.half_widths.0)
                    .max(sample.half_widths.1);
            }
        }
        let branches = branch::branches(ai, &first);
        let routes = route::routes(ai, &ring, &first, &positions);
        if positions.len() < 2 {
            return None;
        }

        let mut distance = Vec::with_capacity(positions.len());
        let mut running = 0.0f32;
        distance.push(running);
        for pair in positions.windows(2) {
            running += (pair[1] - pair[0]).length();
            distance.push(running);
        }
        // The closing step back to the first point is part of the way round, but
        // is not a table entry: there is no point to attach it to.
        let last = positions.len() - 1;
        let length = running + (positions[0] - positions[last]).length();
        // Not `!(length > 0.0)`: written out so the NaN case is deliberate rather
        // than a side effect of negating a partial order. A degenerate track whose
        // points all coincide, or one carrying a NaN coordinate, has no course.
        if !length.is_finite() || length <= 0.0 {
            return None;
        }

        let block_reach = positions
            .chunks(Self::BLOCK)
            .map(|block| {
                let reach = block.iter().map(|point| point.distance(block[0]));
                reach.fold(0.0, f32::max)
            })
            .collect();

        let mut course = Self {
            positions,
            paths,
            distance,
            length,
            block_reach,
            start_index: 0,
            max_half_width,
            centres,
            corridor_widths,
            light_scales,
            light_blends,
            branches,
            routes,
        };
        if let Some(start) = start_near
            && let Some((slot, _)) = course.nearest_global(start)
            && let Some(tangent) = course.tangent(slot)
        {
            // The original's own rule: the slot projected onto the spline,
            // advanced [`Self::START_LINE_ADVANCE`] along that point's tangent in
            // a straight line, projected onto the spline again.
            let ahead = course.positions[slot] + tangent * Self::START_LINE_ADVANCE;
            if let Some((line, _)) = course.nearest_global(ahead) {
                course.start_index = line;
            }
        }
        let stand_ins: Vec<_> = course
            .routes
            .iter()
            .map(|route| course.stand_ins(route))
            .collect();
        for (route, stand_ins) in course.routes.iter_mut().zip(stand_ins) {
            route.stand_ins = stand_ins;
        }
        Some(course)
    }

    /// How many points the ring holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.positions.len()
    }

    /// Whether the ring is empty. Never true for a `Course` that exists -
    /// [`Self::from_track`] refuses one - but clippy asks for it beside `len`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// The full way round, in track units.
    #[must_use]
    pub fn length(&self) -> f32 {
        self.length
    }

    /// The shortest way round, taking at each fork whichever arm is shorter: [`Self::length`]
    /// where no arm is shorter than the ring it stands in for.
    #[must_use]
    pub fn shortest_length(&self) -> f32 {
        let span = |route: &Route| self.route_ring_span(route);
        let inside = |at: usize| {
            self.routes.iter().any(|route| {
                let along = self.within_a_lap(self.distance[at] - self.distance[route.split]);
                along > 0.0 && along < span(route)
            })
        };
        // Measure from a fork no other arm passes over.
        let Some(cut) = self.routes.iter().map(|r| r.split).find(|&at| !inside(at)) else {
            return self.length;
        };
        let from_cut = |at: usize| self.within_a_lap(self.distance[at] - self.distance[cut]);
        let arms: Vec<(f32, f32, f32)> = self
            .routes
            .iter()
            .map(|route| {
                let split = from_cut(route.split);
                let merge = from_cut(route.merge);
                let merge = if merge <= split { self.length } else { merge };
                (split, merge, route.length)
            })
            .collect();
        let mut stops: Vec<f32> = arms.iter().flat_map(|&(a, b, _)| [a, b]).collect();
        stops.extend([0.0, self.length]);
        stops.sort_by(f32::total_cmp);
        stops.dedup();
        let mut best: Vec<f32> = vec![0.0];
        for (i, &stop) in stops.iter().enumerate().skip(1) {
            let along = best[i - 1] + (stop - stops[i - 1]);
            let shortcut = arms
                .iter()
                .filter(|&&(_, merge, _)| merge == stop)
                .filter_map(|&(split, _, length)| {
                    let at = stops.iter().position(|&s| s == split)?;
                    Some(best.get(at)? + length)
                })
                .fold(along, f32::min);
            best.push(shortcut);
        }
        best.last().copied().unwrap_or(self.length)
    }

    /// The ring point distance is measured from.
    #[must_use]
    pub fn start_index(&self) -> usize {
        self.start_index
    }

    /// The widest half-width anywhere on the ring.
    #[must_use]
    pub fn max_half_width(&self) -> f32 {
        self.max_half_width
    }

    /// Which path the point at `index` came from.
    #[must_use]
    pub fn path_of(&self, index: usize) -> Option<u16> {
        self.paths.get(index).copied()
    }

    /// The ring point at `index`.
    #[must_use]
    pub fn position(&self, index: usize) -> Option<Vec3> {
        self.positions.get(index).copied()
    }

    /// The midpoint of the track's two edges at `index` - see [`Self::centres`].
    #[must_use]
    pub fn centre(&self, index: usize) -> Option<Vec3> {
        self.centres.get(index).copied()
    }

    /// The four light-scale bytes at `index` - see [`Self::light_scales`].
    ///
    /// The nearest ring point's blend, where the original blends at the craft's
    /// own spline parameter (`Spline_SampleSegment`): four samples to a
    /// control-point interval keeps the two within one interval's step.
    #[must_use]
    pub fn light_scale(&self, index: usize) -> Option<[u8; 4]> {
        self.light_scales.get(index).copied()
    }

    /// The four light-scale bytes at a craft's own place on the ring, `at`
    /// being its position and `index` the ring point nearest it.
    ///
    /// The original blends the scale at the craft's own spline parameter
    /// (`Spline_SampleSegment`, `docs/ghidra/functions/psp-pulse-usa/scene-light.md`,
    /// "The scales"), in integer arithmetic over the segment's four control
    /// points. The parameter taken here is the spline's nearest point to
    /// `at` within the two ring intervals either side of `index`, found on
    /// the spline itself (a chord is not the curve, and `t` is not arc
    /// length), and the same integer blend runs there. A run of `255` points
    /// reads `249` to `251` by `t`.
    #[must_use]
    pub fn light_scale_at(&self, index: usize, at: Vec3) -> Option<[u8; 4]> {
        let count = self.positions.len();
        let steps = Self::STEPS_PER_SEGMENT as f32;
        let mut best: Option<(f32, &branch::LightBlend, f32)> = None;
        for earlier in [index, (index + count - 1) % count] {
            let blend = self.light_blends.get(earlier / Self::STEPS_PER_SEGMENT)?;
            let from = (earlier % Self::STEPS_PER_SEGMENT) as f32 / steps;
            let distance = |t: f32| {
                let w = oag_vex::track::basis(t);
                let mut p = Vec3::ZERO;
                for (weight, c) in w.iter().zip(blend.positions) {
                    p += Vec3::from_array(c) * *weight;
                }
                p.distance_squared(at)
            };
            let span = 1.0 / steps;
            let top = 1.0 - f32::EPSILON;
            let mut low = from;
            let mut high = (from + span).min(top);
            for _ in 0..24 {
                let third = (high - low) / 3.0;
                let (m1, m2) = (low + third, high - third);
                if distance(m1) < distance(m2) {
                    high = m2;
                } else {
                    low = m1;
                }
            }
            let t = (low + high) * 0.5;
            let d = distance(t);
            if best.is_none_or(|(b, ..)| d < b) {
                best = Some((d, blend, t));
            }
        }
        let (_, blend, t) = best?;
        Some(oag_vex::track::blend_light_bytes(
            &oag_vex::track::basis(t),
            blend.controls,
        ))
    }

    /// The alternate paths off the ring, in junction order - see [`Branch`].
    #[must_use]
    pub fn branches(&self) -> &[Branch] {
        &self.branches
    }

    /// Every way round every fork, in ring order of the fork - see [`Route`].
    #[must_use]
    pub fn routes(&self) -> &[Route] {
        &self.routes
    }

    /// The AI corridor's width at `index` - see [`Self::corridor_widths`].
    #[must_use]
    pub fn corridor_width(&self, index: usize) -> Option<f32> {
        self.corridor_widths.get(index).copied()
    }

    /// The ring's own direction of travel at `index`: the normalised step to
    /// the next point, wrapping at the end back to the first.
    ///
    /// `None` for an out-of-range index or for the degenerate case of two
    /// coincident points - a ring built by [`Self::from_track`] never has
    /// either, but a caller holding a stale index from before a track swap
    /// could.
    #[must_use]
    pub fn tangent(&self, index: usize) -> Option<Vec3> {
        let count = self.positions.len();
        if count == 0 || index >= count {
            return None;
        }
        let next = self.positions[(index + 1) % count];
        (next - self.positions[index]).try_normalize()
    }

    /// Distance from the start line to the ring point at `index`.
    #[must_use]
    pub fn progress_at(&self, index: usize) -> Option<f32> {
        let raw = self.distance.get(index)?;
        let start = self.distance.get(self.start_index)?;
        Some((raw - start).rem_euclid(self.length))
    }

    /// The ring point `progress` has passed, and the part of the way on to the next one it has
    /// gone: [`Self::progress_at`] undone, wrapping.
    #[must_use]
    pub fn segment_at(&self, progress: f32) -> Option<(usize, f32)> {
        let raw = (progress + self.distance.get(self.start_index)?).rem_euclid(self.length);
        let index = self
            .distance
            .partition_point(|&d| d <= raw)
            .checked_sub(1)?;
        let from = self.distance[index];
        let to = self.distance.get(index + 1).copied().unwrap_or(self.length);
        let part = if to > from {
            ((raw - from) / (to - from)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Some((index, part))
    }

    /// Locates `position` on the ring.
    ///
    /// `hint` is the index this caller got last tick. The search starts there and
    /// widens to the whole ring only when the windowed answer is implausibly far
    /// away, which is what keeps a track that passes over itself from reading as
    /// a lap: the bridge above is hundreds of points away in the table but a few
    /// units away in space, and a global scan would happily jump to it.
    #[must_use]
    ///
    /// **A craft on a route off the ring is located on that route.** Near a
    /// fork the routes' samples near the hint are searched too, and when
    /// one is nearer than the ring its sample's progress is read off the ring
    /// span it stands in for - see [`Self::locate_on_route`]. Without it a
    /// craft on a detour that strays further than the reacquire distance loses
    /// its fix and a global scan can put it a lap away (`park` read 4,388
    /// units off; `branch_progress_ground_truth.rs`).
    pub fn locate(&self, position: Vec3, hint: Option<usize>) -> Option<Located> {
        self.fix(position, hint).map(|fix| self.located(fix))
    }

    /// The direction of travel of the road [`Self::locate`] puts `position` on: the step to
    /// the next sample of the ring, or of the route when the craft is on one.
    ///
    /// The hint is what makes it the craft's own road. Where a circuit passes over or beside
    /// itself the nearest sample of the whole track can belong to the other stretch, which
    /// often runs the other way.
    #[must_use]
    pub fn travel_direction(&self, position: Vec3, hint: Option<usize>) -> Option<Vec3> {
        match self.fix(position, hint)? {
            Fix::Ring { index, .. } => self.tangent(index),
            Fix::Route { route, sample, .. } => {
                let route = &self.routes[route];
                let next = match route.positions.get(sample + 1) {
                    Some(next) => *next,
                    None => self.position(route.merge)?,
                };
                (next - route.positions[sample]).try_normalize()
            }
        }
    }

    /// The search behind [`Self::locate`], before the fix is read as a place on the ring.
    fn fix(&self, position: Vec3, hint: Option<usize>) -> Option<Fix> {
        let ring = |(index, offset)| Fix::Ring { index, offset };
        let Some(hint) = hint.filter(|&hint| hint < self.positions.len()) else {
            return self.nearest_global(position).map(ring);
        };
        let on_ring = ring(self.nearest_within(position, hint));
        let near =
            on_ring.or_nearer(self.nearest_on_routes(position, Some(hint), on_ring.offset()));
        // A craft put back elsewhere is far from both, and is looked for everywhere.
        if near.offset() <= self.max_half_width * Self::REACQUIRE_HALF_WIDTHS {
            return Some(near);
        }
        self.fix_anywhere(position)
    }

    /// The nearest sample of the whole track, ring and routes, wherever a craft was before.
    fn fix_anywhere(&self, position: Vec3) -> Option<Fix> {
        let (index, offset) = self.nearest_global(position)?;
        let on_ring = Fix::Ring { index, offset };
        Some(on_ring.or_nearer(self.nearest_on_routes(position, None, offset)))
    }

    /// `fix` as a place on the ring: a route's sample reads the ring span its route stands
    /// in for ([`Self::locate_on_route`]).
    fn located(&self, fix: Fix) -> Located {
        let start = self.distance[self.start_index];
        match fix {
            Fix::Ring { index, offset } => Located {
                index,
                progress: self.within_a_lap(self.distance[index] - start),
                offset,
            },
            Fix::Route {
                route,
                sample,
                offset,
            } => {
                let route = &self.routes[route];
                let along = route.fraction(sample) * self.route_ring_span(route);
                Located {
                    index: route.stand_ins[sample] as usize,
                    progress: self.within_a_lap(self.distance[route.split] + along - start),
                    offset,
                }
            }
        }
    }

    /// [`Self::locate`]'s progress, carried on from the ring point along the segment `position`
    /// projects onto, for a caller comparing gaps finer than the ring's spacing.
    ///
    /// On a route off the ring it is the route sample's own progress, no finer: the ring's
    /// segment there does not run along the route.
    #[must_use]
    pub fn progress_between(&self, position: Vec3, hint: Option<usize>) -> Option<f32> {
        let located = self.locate(position, hint)?;
        let count = self.positions.len();
        let from = position - self.positions[located.index];
        if from.length() > located.offset {
            return Some(located.progress);
        }
        let along = |segment: usize| {
            let step = self.positions[(segment + 1) % count] - self.positions[segment];
            let span = step.length();
            if span > 0.0 {
                (from.dot(step) / span).clamp(-span, span)
            } else {
                0.0
            }
        };
        let ahead = along(located.index);
        let offset = if ahead >= 0.0 {
            ahead
        } else {
            along((located.index + count - 1) % count).min(0.0)
        };
        Some((located.progress + offset).rem_euclid(self.length))
    }

    /// The nearest sample on any route whose stretch `around` is in, located
    /// as a point on the ring.
    ///
    /// A route stands in for the ring from its `split` to its `merge`, so its
    /// sample at fraction `f` of its own length reads the ring's progress at
    /// fraction `f` of that span, and its index is the ring point there.
    /// Continuous at both ends by construction. **Chosen, not measured**: the
    /// original reads the point's own authored progress (`+0x40`) instead, a
    /// field this ring does not use (see `docs/gameplay/lap-counting.md`), so
    /// within a route the two can differ by how unevenly the artist spread it.
    ///
    /// Only the samples standing in for the ring within `ROUTE_WINDOW` mean point
    /// spacings of `around` are searched, so a hint still on the ring as the craft leaves
    /// it, or already back as it rejoins, finds the route, and a route that passes over or
    /// beside the road elsewhere along its stretch does not.
    #[must_use]
    pub fn locate_on_route(&self, position: Vec3, around: usize) -> Option<Located> {
        self.nearest_route_sample(position, Some(around))
            .map(|(_, located)| located)
    }

    /// The nearest sample on any route (with `around`, only the samples near it, as
    /// [`Self::locate_on_route`]; without, every one), as the route's index in
    /// [`Self::routes`] and the point located on the ring.
    #[must_use]
    pub fn nearest_route_sample(
        &self,
        position: Vec3,
        around: Option<usize>,
    ) -> Option<(usize, Located)> {
        let fix = self.nearest_on_routes(position, around, f32::INFINITY)?;
        let Fix::Route { route, .. } = fix else {
            return None;
        };
        Some((route, self.located(fix)))
    }

    /// The nearest sample on any route, the search behind [`Self::nearest_route_sample`].
    ///
    /// Only an answer nearer than `within` is meant: past it another sample, or none, may stand
    /// in for the nearest.
    fn nearest_on_routes(&self, position: Vec3, around: Option<usize>, within: f32) -> Option<Fix> {
        let spacing = self.length / self.positions.len() as f32;
        let reach = Self::ROUTE_WINDOW as f32 * spacing;
        let mut best: Option<(usize, usize, f32)> = None;
        for (r, route) in self.routes.iter().enumerate() {
            let span = self.route_ring_span(route);
            let past = around.map(|around| self.distance[around] - self.distance[route.split]);
            let in_window = |i| {
                past.is_none_or(|past| {
                    let apart = self.within_a_lap(route.fraction(i) * span - past);
                    apart.min(self.length - apart) <= reach
                })
            };
            let within = best.map_or(within, |(_, _, previous)| previous.min(within));
            let road = Road {
                points: &route.positions,
                along: &route.distance,
            };
            if let Some((i, distance)) =
                road.nearest(position, 0..route.positions.len(), within, in_window)
                && best.is_none_or(|(_, _, previous)| distance < previous)
            {
                best = Some((r, i, distance));
            }
        }
        best.map(|(route, sample, offset)| Fix::Route {
            route,
            sample,
            offset,
        })
    }

    /// `along.rem_euclid(self.length)`, without its division where `along` is under a lap
    /// either way.
    fn within_a_lap(&self, along: f32) -> f32 {
        if along.abs() < self.length {
            if along < 0.0 {
                along + self.length
            } else {
                along
            }
        } else {
            along.rem_euclid(self.length)
        }
    }

    /// The ring point each sample of `route` stands in for: [`Self::advance`] from the split by
    /// the sample's share of the ring's span.
    fn stand_ins(&self, route: &Route) -> Vec<u32> {
        let span = self.route_ring_span(route);
        let mut walk = Walk::from(route.split);
        (0..route.len())
            .map(|sample| self.advance_on(&mut walk, route.fraction(sample) * span) as u32)
            .collect()
    }

    /// Where an exit placed at `position` is: the ring point nearest it, and the route (its
    /// index in [`Self::routes`]) when a route's sample is nearer than the ring's, as a
    /// trigger standing on a detour is. The ring point is the route sample's ring stand-in
    /// then ([`Self::route_point`] maps it back). `None` for a course with no points.
    #[must_use]
    pub fn locate_exit(&self, position: Vec3) -> Option<(usize, Option<usize>)> {
        let ring = self.locate(position, None)?;
        Some(match self.nearest_route_sample(position, None) {
            Some((route, fix)) if fix.offset < ring.offset => (fix.index, Some(route)),
            _ => (ring.index, None),
        })
    }

    /// The ring distance a route stands in for, from its `split` to its `merge`.
    fn route_ring_span(&self, route: &Route) -> f32 {
        self.within_a_lap(self.distance[route.merge] - self.distance[route.split])
    }

    /// The point of route `route` (its index in [`Self::routes`]) that stands for ring
    /// point `ring_index`: the inverse of [`Self::locate_on_route`], so a point located on
    /// the route reads the same ring index back. `None` for an unknown route or a ring
    /// point outside the route's span.
    #[must_use]
    pub fn route_point(&self, route: usize, ring_index: usize) -> Option<Vec3> {
        let route = self.routes.get(route)?;
        let span = self.route_ring_span(route);
        let along =
            (self.distance.get(ring_index)? - self.distance[route.split]).rem_euclid(self.length);
        if span <= 0.0 || along > span {
            return None;
        }
        let at = along / span * route.length;
        let after = route.distance.partition_point(|&d| d <= at);
        let (from, to) = (
            after.saturating_sub(1),
            after.min(route.positions.len() - 1),
        );
        let (a, b) = (route.distance[from], route.distance[to]);
        let t = if b > a {
            ((at - a) / (b - a)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Some(route.positions[from].lerp(route.positions[to], t))
    }

    /// Ring indices where one path hands over to the next.
    ///
    /// **Was a lead on whether the start line is authored data; it is not.** A
    /// boundary landing on the visible start line across circuits would have let
    /// the single-capture constant this crate used before
    /// [`Self::START_LINE_ADVANCE`] was recovered be replaced by something at the
    /// traversal's own confidence 88.
    /// Checked on all 40 Pulse circuit files (2026-08-30): the nearest boundary to
    /// the true start line ranges 11.6 to 1878.4 units, median 648, with only 4 of
    /// 40 under 100 units. A path split is authored for its own reasons and is not
    /// evidence of a start line; see `docs/gameplay/lap-counting.md` for the sweep.
    /// Still reported in the load report because it costs nothing and is
    /// occasionally useful for reading a track's own split structure.
    #[must_use]
    pub fn path_boundaries(&self) -> Vec<usize> {
        let count = self.paths.len();
        (0..count)
            .filter(|&i| self.paths[i] != self.paths[(i + count - 1) % count])
            .collect()
    }

    /// The paths a lap drives, in the order it drives them.
    ///
    /// **Not the same as the track's paths, and that is the whole point of
    /// exposing it.** A split authors both branches as paths and the primary
    /// chain walks one of them, so on `05_Track`, `14_Track` and `07_Track` the
    /// file holds three paths and a lap drives paths 0 and 2. Anything that
    /// wants "the track, once round" - the line an opponent follows, say - has
    /// to ask this rather than walk the file, or it splices a stretch the lap
    /// never drives into the middle of the lap. See `docs/gameplay/ai.md`.
    ///
    /// Deduplicated by neighbour rather than by set, because the ring is
    /// contiguous per path by construction and a set would need an iteration
    /// order that simulation state must not depend on.
    #[must_use]
    pub fn path_order(&self) -> Vec<u16> {
        let mut order: Vec<u16> = Vec::new();
        for &path in &self.paths {
            if order.last() != Some(&path) {
                order.push(path);
            }
        }
        order
    }

    /// The ring point a forward move of `by` units from `from` lands on, for a
    /// relocation along the circuit (a mod's `transit`): `None` unless `0 < by` and it is
    /// under a lap ([`Self::max_jump`]). [`crate::Standing::jumped`] and
    /// [`crate::RaceState::jumped`] credit a crossing of the line in it.
    #[must_use]
    pub fn jump(&self, from: usize, by: f32) -> Option<usize> {
        let ok = by.is_finite() && by > 0.0 && by < self.length;
        (ok && !self.positions.is_empty()).then(|| self.advance(from, by))
    }

    /// The longest forward move [`Self::jump`] takes: just under a lap.
    #[must_use]
    pub fn max_jump(&self) -> f32 {
        self.length
    }

    /// The ring point nearest `progress` units from the start line, for a move to a fixed
    /// place on the lap: `None` outside `[0, length)` or on an empty ring.
    #[must_use]
    pub fn index_at_progress(&self, progress: f32) -> Option<usize> {
        if !(progress.is_finite() && (0.0..self.length).contains(&progress)) {
            return None;
        }
        let from = self.start_index;
        if progress == 0.0 {
            return Some(from);
        }
        self.jump(from, progress)
    }

    /// The ring point `by` units further along than `from`.
    ///
    /// Walks point to point rather than doing arithmetic on the cumulative table,
    /// because the table does not include the closing step back to point zero and
    /// a walk crosses it without a special case. Wraps, and stops early if it ever
    /// gets all the way round - a `by` longer than the lap is a caller bug, not a
    /// reason to loop forever.
    #[must_use]
    pub fn advance(&self, from: usize, by: f32) -> usize {
        let count = self.positions.len();
        if count == 0 {
            return from;
        }
        self.advance_on(&mut Walk::from(from % count), by)
    }

    /// [`Self::advance`], carried on from where `walk` stopped for a shorter `by`.
    fn advance_on(&self, walk: &mut Walk, by: f32) -> usize {
        let count = self.positions.len();
        while walk.steps < count {
            let next = (walk.index + 1) % count;
            let step = (self.positions[next] - self.positions[walk.index]).length();
            if walk.walked + step > by {
                // Whichever end of this segment lands nearer the target.
                return if by - walk.walked < walk.walked + step - by {
                    walk.index
                } else {
                    next
                };
            }
            walk.walked += step;
            walk.index = next;
            walk.steps += 1;
        }
        walk.index
    }

    /// The nearest ring point to `position`, on the whole ring.
    ///
    /// What [`nearest`] answers over every point, without looking at a block that no point of
    /// can be: one whose first point is further off than another block's first, by more than
    /// the block reaches.
    fn nearest_global(&self, position: Vec3) -> Option<(usize, f32)> {
        /// Far above the few roundings in a distance.
        const ROOM: f32 = 1e-3;
        let firsts = self.positions.iter().step_by(Self::BLOCK);
        let within = firsts
            .map(|first| first.distance_squared(position))
            .fold(f32::INFINITY, f32::min)
            .sqrt();
        let blocks = self.positions.chunks(Self::BLOCK).zip(&self.block_reach);
        let points = blocks
            .enumerate()
            .filter(|(_, (block, reach))| {
                let most = (within + **reach) * (1.0 + ROOM);
                // Said this way round so that a distance that is not a number rules nothing out.
                let ruled_out = block[0].distance_squared(position) > most * most;
                !ruled_out
            })
            .flat_map(|(at, (block, _))| (at * Self::BLOCK..).zip(block));
        nearest(position, points)
    }

    /// The nearest ring point within [`Self::WINDOW`] either side of `around`.
    ///
    /// The window **wraps**, because the ring does: a ship on the start line is a
    /// few points from both ends of the table.
    fn nearest_within(&self, position: Vec3, around: usize) -> (usize, f32) {
        let count = self.positions.len();
        let span = Self::WINDOW.min(count / 2);
        let first = (around + count - span) % count;
        // An even ring no longer than the window comes round to its first point again,
        // which cannot be strictly nearer than itself.
        let end = first + (span * 2 + 1).min(count);
        let road = Road {
            points: &self.positions,
            along: &self.distance,
        };
        // The hint is in the window, so nothing further off than it is the nearest.
        let within = self.positions[around].distance(position);
        let near = road.nearest(position, first..end.min(count), within, |_| true);
        let wrapped = road.nearest(position, 0..end.saturating_sub(count), within, |_| true);
        match (near, wrapped) {
            (Some(near), Some(wrapped)) if wrapped.1 < near.1 => wrapped,
            (Some(near), _) => near,
            (None, wrapped) => wrapped.unwrap_or((around, f32::INFINITY)),
        }
    }
}

/// How far [`Course::advance`] has walked round the ring.
struct Walk {
    index: usize,
    walked: f32,
    steps: usize,
}

impl Walk {
    fn from(index: usize) -> Self {
        Self {
            index,
            walked: 0.0,
            steps: 0,
        }
    }
}

/// Points in driving order with the distance along them.
struct Road<'a> {
    points: &'a [Vec3],
    along: &'a [f32],
}

impl Road<'_> {
    /// What [`nearest`] answers over the points of `run` that `counts` holds for, when that is
    /// nearer than `within`; else some point no nearer than that, or none.
    ///
    /// A point can be no nearer than one before it by more than the way between them, so one
    /// far off rules out all it would take too long to come back from.
    fn nearest(
        &self,
        position: Vec3,
        run: Range<usize>,
        within: f32,
        counts: impl Fn(usize) -> bool,
    ) -> Option<(usize, f32)> {
        /// Points stepped over at once.
        const STRIDE: usize = 8;
        /// Far above the few roundings in a distance.
        const ROOM: f32 = 1e-5;
        let (points, along) = (&self.points[..run.end], &self.along[..run.end]);
        // `along` is a running sum, rounded at every point.
        let rounded = along.last()? * f32::EPSILON * run.len() as f32;
        let mut best: Option<(usize, f32)> = None;
        let mut within = within;
        let mut at = run.start;
        while at < points.len() {
            let squared = (points[at] - position).length_squared();
            let far = squared.sqrt();
            let nearer = best.is_none_or(|(_, previous)| far < previous);
            if nearer && counts(at) {
                best = Some((at, far));
                within = within.min(far);
            }
            let clear = along[at] + (far - within) - far * ROOM - rounded;
            at += 1;
            while along.get(at + STRIDE - 1).is_some_and(|&way| way < clear) {
                at += STRIDE;
            }
            while along.get(at).is_some_and(|&way| way < clear) {
                at += 1;
            }
        }
        best
    }
}

/// The nearest of `points` to `position` and its distance; a tie keeps the earlier one.
///
/// Decided on the distances, whose roots are the dear part, and taken only where the squares
/// leave it open: a square that is not smaller has no smaller root, and one smaller by more
/// than a few roundings has.
fn nearest<'a, T>(position: Vec3, points: impl Iterator<Item = (T, &'a Vec3)>) -> Option<(T, f32)> {
    const CLEARLY: f32 = 1.0 - 1e-6;
    let mut best: Option<(T, f32)> = None;
    for (key, point) in points {
        let squared = (*point - position).length_squared();
        if best.as_ref().is_none_or(|(_, previous)| {
            squared < *previous
                && (squared < previous * CLEARLY || squared.sqrt() < previous.sqrt())
        }) {
            best = Some((key, squared));
        }
    }
    best.map(|(key, squared)| (key, squared.sqrt()))
}

/// The paths of the primary chain, in travel order, or `None` if it never closes.
///
/// Every path is tried as a starting point, in file order, because path 0 is not
/// guaranteed to be on the primary chain at all: on `05_Track` paths 0 and 1 are
/// the two sides of a split and only one of them is primary. Trying them in file
/// order keeps the answer the same on every run, which a `HashSet` walk would
/// not.
///
/// **The longest closing chain wins, not the first one found.** A malformed
/// graph can contain a short cycle that closes perfectly well while covering
/// almost none of the track - a path whose exit junction points back at itself
/// is a one-path ring, and taking the first hit would accept it and race on a
/// tenth of the circuit. Ties go to the lowest starting path, so the answer does
/// not depend on iteration luck.
fn primary_ring(ai: &AiTrack) -> Option<Vec<usize>> {
    // A single path with no junctions is the whole track and closes on itself.
    // Not a shipped case on Pulse, but a driveable-ribbon build is exactly this
    // and there is no reason for it to have no lap counter.
    if ai.paths.len() == 1 && ai.junctions.is_empty() {
        return Some(vec![0]);
    }

    let mut best: Option<Vec<usize>> = None;
    for start in 0..ai.paths.len() {
        let Some(ring) = walk_from(ai, start) else {
            continue;
        };
        if best.as_ref().is_none_or(|found| ring.len() > found.len()) {
            best = Some(ring);
        }
    }
    best
}

/// Follows `next_primary` from `start` until it returns there.
fn walk_from(ai: &AiTrack, start: usize) -> Option<Vec<usize>> {
    let mut seen = vec![false; ai.paths.len()];
    let mut ring = Vec::new();
    let mut current = start;
    loop {
        if seen.get(current).copied()? {
            // Back somewhere we have already been, and it is not the start: this
            // chain runs into a loop that does not include where we set off.
            return None;
        }
        seen[current] = true;
        ring.push(current);

        let exit = ai.paths.get(current)?.exit?;
        let next = ai.junctions.get(exit)?.next[0]?;
        if next == start {
            return Some(ring);
        }
        current = next;
    }
}

#[cfg(test)]
mod every_point;
#[cfg(test)]
mod tests;
