//! The line an opponent drives, as plain world-space points, and the corridor
//! it is allowed to drift inside.

use crate::driver::planned::RUN_UP_REACH;
use oag_core::math::Vec3;

mod flight;
pub mod shift;

pub use flight::Gravity;

/// How much road before a gap counts as the run-up to a takeoff, in units.
///
/// **Chosen, not measured**, no confidence score. `05_Track`'s first jump has a
/// crest bend (curvature 0.0126, target 124 against a 127 craft) 20 to 30
/// samples before the first unsupported one; a driver that reads it as a corner
/// coasts off and leaves the ground 1 to 5 units a second short of the clearing
/// speed. 75 covers that crest, the one gap this was looked at on.
pub const TAKEOFF_RUNUP: f32 = 75.0;

/// The fewest unsupported samples in a row that make a takeoff rather than a
/// seam or lip the craft skims over.
///
/// **Chosen, not measured.** Marking every gap cost 20 to 40 wall-contact ticks
/// a lap on the 5-sample gap on `06_Track` and the 12-sample one on `01_Track`;
/// the jumps that matter are 50 samples and up.
pub const TAKEOFF_MIN_RUN: usize = 40;

/// How steeply the road must fall over a takeoff's run-up, as the world-Y of
/// its direction, for the driver to hold the nose up into the gap
/// ([`Line::is_diving_takeoff`]).
///
/// **Chosen, not measured.** 2048's and Omega's `sol` leave two lips down a
/// descent of -0.67 and -0.69; the steepest run-up on any other layout of the
/// five titles is far short of it (`docs/gameplay/ai.md`, "A lip on a
/// descent is taken nose up").
pub const DIVING_TAKEOFF: f32 = -0.5;

/// How much room a craft has either side of the line, and which way "aside" is.
///
/// **Both bounds are relative to the line**, so `left` is at most zero and
/// `right` at least zero. The disc stores absolute offsets in the sample's
/// lateral axis alongside the racing line's own offset; the caller subtracts.
/// See `docs/formats/track.md`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Frame {
    /// Unit vector across the line, pointing to the driver's **right**.
    pub lateral: Vec3,
    /// How far left of the line the corridor reaches. Zero or negative.
    pub left: f32,
    /// How far right of the line the corridor reaches. Zero or positive.
    pub right: f32,
}

/// How far past the corridor's edge a craft must be before the rescue for a road
/// under the line counts it as having left the corridor. The rises measured on
/// `arena` are all under 1.2 units, craft hugging the lower wall where the
/// corridor narrows (`docs/gameplay/arena-beneath-census.md`); this is **ours,
/// chosen**.
pub const WIDE_MARGIN: f32 = 2.0;

impl Frame {
    /// How much room there is on the side `offset` points to, as a positive
    /// distance. Zero when there is no corridor that way.
    #[must_use]
    pub fn room(&self, offset: f32) -> f32 {
        if offset >= 0.0 {
            self.right
        } else {
            -self.left
        }
        .max(0.0)
    }

    /// `offset` cut down to what the corridor allows.
    #[must_use]
    pub fn clamp(&self, offset: f32) -> f32 {
        offset.clamp(self.left.min(0.0), self.right.max(0.0))
    }
}

/// A point on the line to aim at, and the room around it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aim {
    /// Index of the sample the point sits on or just after.
    pub index: usize,
    pub point: Vec3,
    /// How far along the line it actually is: the *travelled* distance, which
    /// differs from the one asked for once the line curves.
    pub travelled: f32,
    pub corridor: Option<Frame>,
}

/// A closed run of world-space points, in driving order.
///
/// **The caller builds it**: on a real track the authored racing line, each
/// spline sample's `pos - HOVER_LIFT * down + racing_line * lateral`. Nothing
/// here knows that, which keeps this crate free of asset types and testable
/// against a circle (`docs/gameplay/ai.md`). Closed, so index arithmetic wraps.
///
/// A line may carry the **corridor** around it, one [`Frame`] per point: what a
/// driver spends on not driving the ideal line (see [`crate::Personality`]).
/// Without one every craft drives the same line; `Line::new` is that case.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    points: Vec<Vec3>,
    /// Parallel to [`Self::points`], or empty; [`Line::with_corridor`] drops a
    /// mismatched one rather than half-using it.
    corridor: Vec<Frame>,
    /// Parallel to [`Self::points`], or empty: `true` where the track has no
    /// surface under the line. See [`Self::with_unsupported`].
    unsupported: Vec<bool>,
    /// Parallel to [`Self::points`], or empty: `true` on the [`TAKEOFF_RUNUP`]
    /// of road before each run of unsupported samples. See [`Self::is_takeoff`].
    takeoff: Vec<bool>,
    /// Parallel to [`Self::points`], or empty: the [`Self::takeoff`] samples
    /// whose road dives into the gap. See [`Self::is_diving_takeoff`].
    diving: Vec<bool>,
    /// Parallel to [`Self::points`], or empty: the [`Self::diving`] samples
    /// and the [`RUN_UP_REACH`] of line before them. See
    /// [`Self::is_diving_approach`].
    diving_approach: Vec<bool>,
    /// Parallel to [`Self::points`], or empty: the [`TAKEOFF_RUNUP`] of road
    /// before each run of unsupported samples, whatever its length.
    /// See [`Self::is_gap_approach`].
    gap_approach: Vec<bool>,
    /// Parallel to [`Self::points`], or empty: `true` where the caller moved the
    /// line off a magstrip. See [`Self::with_off_strip`].
    off_strip: Vec<bool>,
    /// Empty, or [`Self::max_curvature_stepped`]'s answers for one span. See
    /// [`Self::with_strides`].
    strides: Strides,
}

/// One sample's reading and step for one span: what
/// [`Line::max_curvature_stepped`] would compute there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stride {
    curvature: f32,
    next: u32,
    stepped: f32,
}

/// [`Stride`]s for one span, one per point, and [`Line::takeoff_within`] at the one reach a
/// driver asks for, one per point.
#[derive(Debug, Clone, PartialEq, Default)]
struct Strides {
    span: f32,
    at: Vec<Stride>,
    run_up: Vec<bool>,
}

impl Line {
    /// Wraps a list of points. Order is driving order. No corridor.
    #[must_use]
    pub fn new(points: Vec<Vec3>) -> Self {
        Self {
            points,
            corridor: Vec::new(),
            unsupported: Vec::new(),
            takeoff: Vec::new(),
            diving: Vec::new(),
            diving_approach: Vec::new(),
            gap_approach: Vec::new(),
            off_strip: Vec::new(),
            strides: Strides::default(),
        }
    }

    /// Wraps a list of points and the corridor around them. A corridor of the
    /// wrong length is **dropped**, not truncated: a short one would silently
    /// give the back of the track no room.
    #[must_use]
    pub fn with_corridor(points: Vec<Vec3>, corridor: Vec<Frame>) -> Self {
        let corridor = if corridor.len() == points.len() {
            corridor
        } else {
            Vec::new()
        };
        Self {
            points,
            corridor,
            unsupported: Vec::new(),
            takeoff: Vec::new(),
            diving: Vec::new(),
            diving_approach: Vec::new(),
            gap_approach: Vec::new(),
            off_strip: Vec::new(),
            strides: Strides::default(),
        }
    }

    /// Marks the points with no track surface under them.
    ///
    /// # Chosen, not measured (maintainer decision, 2026-09-29)
    ///
    /// [`Self::curvature`] reads a chord touching one as straight: a craft over a
    /// gap is airborne and steers nothing. At `01_Track`'s lip (samples 31-42)
    /// the pitch read as a 0.075 rad/unit bend and our Ace braked from 127 u/s to
    /// about 20; the original's field crossed it 21 times of 21 at 69-111 u/s.
    /// The original's AI is not copied: opponents obey the player's physics and
    /// drive smarter. Narrowed to gaps because discounting *every* pitch change
    /// killed three more `ai_clean_lap_gate` rows
    /// (`docs/gameplay/leaving-the-track.md`). A mask of the wrong length is
    /// dropped, like [`Self::with_corridor`]'s.
    #[must_use]
    pub fn with_unsupported(mut self, unsupported: Vec<bool>) -> Self {
        self.unsupported = if unsupported.len() == self.points.len() {
            unsupported
        } else {
            Vec::new()
        };
        (self.takeoff, self.diving, self.diving_approach) = self.takeoff_runups();
        self.gap_approach = self.gap_approaches();
        self.strides = Strides::default();
        self
    }

    /// Marks the points the caller moved off a magstrip onto plain floor, on the
    /// run-up to a gap, so a craft carries its climb off the lip
    /// (`oag_raceplay`'s `takeoff_line`; `docs/gameplay/ai.md`, "de Konstruct
    /// Black: the first jump is a magstrip"). A mask of the wrong length is
    /// dropped, like [`Self::with_corridor`]'s.
    #[must_use]
    pub fn with_off_strip(mut self, off_strip: Vec<bool>) -> Self {
        self.off_strip = if off_strip.len() == self.points.len() {
            off_strip
        } else {
            Vec::new()
        };
        self
    }

    /// Whether `index` is on a takeoff run-up ([`Self::is_takeoff`]) whose line
    /// was moved off a magstrip ([`Self::with_off_strip`]): where the climb the
    /// line carries lifts a craft too slow to clear into the far side's face.
    #[must_use]
    pub fn is_off_strip_run_up(&self, index: usize) -> bool {
        !self.off_strip.is_empty()
            && self.off_strip[index % self.off_strip.len()]
            && self.is_takeoff(index)
    }

    /// Tabulates [`Self::max_curvature_stepped`]'s per-sample work for `span`,
    /// the chord and step a driver above walking pace asks for every tick
    /// ([`crate::Tuning::curvature_span`]). Purely an acceleration: each entry
    /// is what the walk computes at that sample, so every answer is the same to
    /// the bit, and any other span walks as before. `None` tabulates nothing.
    ///
    /// Call last: it reads everything a curvature reads.
    #[must_use]
    pub fn with_strides(mut self, span: Option<f32>) -> Self {
        let Some(span) = span.filter(|span| *span > 0.0) else {
            return self;
        };
        if self.points.len() < 3 {
            return self;
        }
        let at = (0..self.points.len())
            .map(|index| {
                let (next, _, stepped) = self.ahead(index, span);
                Stride {
                    curvature: self.curvature(index, span),
                    next: next as u32,
                    stepped,
                }
            })
            .collect();
        let run_up = if self.takeoff.is_empty() {
            Vec::new()
        } else {
            (0..self.points.len())
                .map(|index| self.takeoff_within(index, RUN_UP_REACH))
                .collect()
        };
        self.strides = Strides { span, at, run_up };
        self
    }

    /// [`Self::gap_approach`]: walked back from the first sample of each run of
    /// unsupported samples, the [`TAKEOFF_RUNUP`] of road before it, summing segment
    /// lengths as [`Self::takeoff_runups`] does. Wraps.
    fn gap_approaches(&self) -> Vec<bool> {
        let n = self.points.len();
        if self.unsupported.is_empty() {
            return Vec::new();
        }
        let mut marked = vec![false; n];
        for start in 0..n {
            let previous = (start + n - 1) % n;
            if !self.unsupported[start] || self.unsupported[previous] {
                continue;
            }
            let mut at = start;
            let mut walked = 0.0;
            while walked < TAKEOFF_RUNUP {
                let back = (at + n - 1) % n;
                if back == start || self.unsupported[back] {
                    break;
                }
                walked += (self.points[at] - self.points[back]).length();
                marked[back] = true;
                at = back;
            }
        }
        marked
    }

    /// The [`TAKEOFF_RUNUP`] of road before each run of unsupported samples.
    ///
    /// Walked backwards from the run's first sample summing segment lengths (a
    /// distance, since samples are unevenly spaced). Wraps.
    ///
    /// The second mask is the run-ups whose road falls at least as steeply as
    /// [`DIVING_TAKEOFF`], end to end; the third adds the [`RUN_UP_REACH`] of
    /// line before each of those.
    fn takeoff_runups(&self) -> (Vec<bool>, Vec<bool>, Vec<bool>) {
        let n = self.points.len();
        let mut marked = vec![false; if self.unsupported.is_empty() { 0 } else { n }];
        let mut diving = marked.clone();
        let mut approach = marked.clone();
        for start in 0..marked.len() {
            let previous = (start + n - 1) % n;
            if !self.unsupported[start] || self.unsupported[previous] {
                continue;
            }
            let run = (0..n)
                .take_while(|step| self.unsupported[(start + step) % n])
                .count();
            if run < TAKEOFF_MIN_RUN {
                continue;
            }
            let mut at = start;
            let mut walked = 0.0;
            while walked < TAKEOFF_RUNUP {
                let back = (at + n - 1) % n;
                if back == start || self.unsupported[back] {
                    break;
                }
                walked += (self.points[at] - self.points[back]).length();
                marked[back] = true;
                at = back;
            }
            // `at` is the run-up's first sample, `previous` its last.
            let fall = (self.points[previous] - self.points[at])
                .normalize_or_zero()
                .y;
            if at != start && fall <= DIVING_TAKEOFF {
                let mut back = previous;
                loop {
                    diving[back] = true;
                    approach[back] = true;
                    if back == at {
                        break;
                    }
                    back = (back + n - 1) % n;
                }
                let mut reached = 0.0;
                while reached < RUN_UP_REACH {
                    let before = (back + n - 1) % n;
                    if before == start {
                        break;
                    }
                    reached += (self.points[back] - self.points[before]).length();
                    approach[before] = true;
                    back = before;
                }
            }
        }
        (marked, diving, approach)
    }

    /// Whether `index` lies on the way into a gap the road dives into: on
    /// its run-up ([`Self::is_diving_takeoff`]) or within [`RUN_UP_REACH`]
    /// before it. Clearing such a gap leaves no room for a level's share of
    /// the pace or a pilot's own line.
    #[must_use]
    pub fn is_diving_approach(&self, index: usize) -> bool {
        !self.diving_approach.is_empty() && self.diving_approach[index % self.diving_approach.len()]
    }

    /// Whether `index` lies on the [`TAKEOFF_RUNUP`] of road before a gap of any
    /// length: what a craft carries off the lip is all it has to reach the far
    /// side with. Unlike [`Self::is_takeoff`],
    /// no [`TAKEOFF_MIN_RUN`]: Manor Top's 22-sample gap (Wipeout Pure, samples
    /// 376-397) is one a craft below the plan's pace falls into
    /// (`docs/gameplay/ai.md`, "A gap is approached at the plan's pace").
    #[must_use]
    pub fn is_gap_approach(&self, index: usize) -> bool {
        !self.gap_approach.is_empty() && self.gap_approach[index % self.gap_approach.len()]
    }

    /// Whether `index` lies on the run-up to a gap the road dives into: a
    /// takeoff run-up ([`Self::is_takeoff`]) falling at least as steeply as
    /// [`DIVING_TAKEOFF`]. A craft that follows such a road off its lip leaves
    /// already sinking; the driver holds the nose up over it.
    #[must_use]
    pub fn is_diving_takeoff(&self, index: usize) -> bool {
        !self.diving.is_empty() && self.diving[index % self.diving.len()]
    }

    /// Whether `index` lies on the run-up to a gap: the road a craft is still
    /// on before it leaves the ground, wrapping.
    #[must_use]
    pub fn is_takeoff(&self, index: usize) -> bool {
        !self.takeoff.is_empty() && self.takeoff[index % self.takeoff.len()]
    }

    /// Whether a takeoff run-up ([`Self::is_takeoff`]) starts within
    /// `distance` of travel ahead of `index`, `index` itself included.
    #[must_use]
    pub fn takeoff_within(&self, index: usize, distance: f32) -> bool {
        let n = self.takeoff.len();
        if n == 0 {
            return false;
        }
        if distance == RUN_UP_REACH && !self.strides.run_up.is_empty() {
            return self.strides.run_up[index % n];
        }
        let mut at = index % n;
        let mut travelled = 0.0;
        for _ in 0..n {
            if self.takeoff[at] {
                return true;
            }
            let next = (at + 1) % n;
            travelled += (self.points[next] - self.points[at]).length();
            if travelled > distance {
                return false;
            }
            at = next;
        }
        false
    }

    /// Whether the track has no surface under the line at `index`, wrapping.
    #[must_use]
    pub fn is_unsupported(&self, index: usize) -> bool {
        !self.unsupported.is_empty() && self.unsupported[index % self.unsupported.len()]
    }

    /// Whether any sample from `from` to `to`, both included, walking forward
    /// and wrapping, has no road under it ([`Self::is_unsupported`]).
    #[must_use]
    pub fn unsupported_between(&self, from: usize, to: usize) -> bool {
        let n = self.unsupported.len();
        if n == 0 {
            return false;
        }
        let (mut at, to) = (from % n, to % n);
        loop {
            if self.unsupported[at] {
                return true;
            }
            if at == to {
                return false;
            }
            at = (at + 1) % n;
        }
    }

    /// Whether this line knows how much room there is around it.
    #[must_use]
    pub fn has_corridor(&self) -> bool {
        !self.corridor.is_empty()
    }

    /// How many points the line holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// Whether there is no line at all - a track with no spline, or a default.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// The point at `index`, wrapping; the origin on an empty line rather than a
    /// panic, so a track with no samples leaves an opponent sitting still.
    #[must_use]
    pub fn point(&self, index: usize) -> Vec3 {
        if self.points.is_empty() {
            return Vec3::ZERO;
        }
        self.points[index % self.points.len()]
    }

    /// The nearest point to `position`, searched only near `around`.
    ///
    /// Windowed, for the reason `Spline::nearest_windowed` gives: a track passes
    /// near itself, so a global search lets the progress index jump between
    /// stacked sections (and costs the whole table per craft per tick). The
    /// window reaches further forward than back. Ties go to the earlier
    /// candidate, so the result cannot depend on iteration order.
    #[must_use]
    pub fn nearest(&self, position: Vec3, around: usize, window: usize) -> usize {
        let count = self.points.len();
        if count == 0 {
            return 0;
        }
        let back = window / 4;
        let mut best = around % count;
        let mut best_distance = f32::INFINITY;
        for step in 0..(back + window) {
            let index = (around + count + step - back) % count;
            let distance = self.points[index].distance_squared(position);
            // Strictly nearer, so a tie keeps the earlier candidate.
            if distance < best_distance {
                best_distance = distance;
                best = index;
            }
        }
        best
    }

    /// The point `distance` further along the line: its index, itself, and how
    /// far along the line it actually is.
    ///
    /// **Interpolated onto the final segment**, not snapped: samples are about
    /// 2.5 units apart, and a snapped aim point steps by that each time the walk
    /// crosses one, which is a step in the commanded turn rate. The returned
    /// distance is the *travelled* one, which a caller converting an offset into
    /// a curvature must divide by. Gives up after one lap, so coincident points
    /// cannot spin forever.
    #[must_use]
    pub fn ahead(&self, index: usize, distance: f32) -> (usize, Vec3, f32) {
        let (at, _, _, point, travelled) = self.walk(index, distance);
        (at, point, travelled)
    }

    /// [`Self::ahead`], plus the corridor at the point it lands on.
    ///
    /// **Interpolated onto the same fraction of the same segment**, for
    /// [`Self::ahead`]'s reason: a stepping bound goes straight into the
    /// commanded turn rate.
    #[must_use]
    pub fn aim(&self, index: usize, distance: f32) -> Aim {
        let (at, next, fraction, point, travelled) = self.walk(index, distance);
        Aim {
            index: at,
            point,
            travelled,
            corridor: self.frame(at, next, fraction),
        }
    }

    /// The corridor `fraction` of the way from `at` to `next`.
    fn frame(&self, at: usize, next: usize, fraction: f32) -> Option<Frame> {
        if self.corridor.is_empty() {
            return None;
        }
        let here = self.corridor[at];
        let there = self.corridor[next];
        Some(Frame {
            // Renormalised: the blend shortens a vector wherever the track turns.
            lateral: (here.lateral + (there.lateral - here.lateral) * fraction).normalize_or_zero(),
            left: here.left + (there.left - here.left) * fraction,
            right: here.right + (there.right - here.right) * fraction,
        })
    }

    /// The corridor at sample `index`, wrapping; `None` on a line without one.
    #[must_use]
    pub fn corridor_at(&self, index: usize) -> Option<Frame> {
        let count = self.corridor.len();
        (count > 0).then(|| self.corridor[index % count])
    }

    /// Whether `position` is further across the line at `index` than the
    /// corridor there reaches; never on a line with no corridor. The test a
    /// rescue for a road under the line asks before it counts a craft as on
    /// another road (`docs/gameplay/ai.md`, "A road under the line is a
    /// failure").
    ///
    /// Further than [`WIDE_MARGIN`] past the edge: a craft hugging a wall where
    /// the corridor narrows reads as inside it.
    #[must_use]
    pub fn outside_the_corridor(&self, index: usize, position: Vec3) -> bool {
        self.aim(index, 0.0).corridor.is_some_and(|frame| {
            let offset = (position - self.point(index)).dot(frame.lateral);
            offset < frame.left - WIDE_MARGIN || offset > frame.right + WIDE_MARGIN
        })
    }

    /// Walks `distance` along the line from `index`.
    ///
    /// Returns the segment it ended on (`at`, `next`), the `fraction` along it,
    /// the interpolated point, and the *travelled* distance (see
    /// [`Self::ahead`]). Gives up after one lap.
    fn walk(&self, index: usize, distance: f32) -> (usize, usize, f32, Vec3, f32) {
        let count = self.points.len();
        if count == 0 {
            return (0, 0, 0.0, Vec3::ZERO, 0.0);
        }
        let mut at = index % count;
        let mut travelled = 0.0;
        for _ in 0..count {
            let next = (at + 1) % count;
            let step = self.points[at].distance(self.points[next]);
            if travelled + step >= distance {
                if step <= f32::EPSILON {
                    break;
                }
                let fraction = ((distance - travelled) / step).clamp(0.0, 1.0);
                let point = self.points[at] + (self.points[next] - self.points[at]) * fraction;
                return (at, next, fraction, point, travelled + step * fraction);
            }
            travelled += step;
            at = next;
        }
        (at, at, 0.0, self.points[at], travelled)
    }

    /// The sharpest bend anywhere within `distance` ahead of `index`.
    ///
    /// A target from the curvature at *one* point brakes only once that sample
    /// is inside the corner, too late on a long entry; the worst case over the
    /// window slows for the tightest thing in sight.
    #[must_use]
    pub fn max_curvature(&self, index: usize, distance: f32, span: f32) -> f32 {
        self.max_curvature_stepped(index, distance, span, span)
    }

    /// [`Self::max_curvature`] with the **chord** and the **walk step**
    /// separated.
    ///
    /// There they are one number: `curvature(at, span)` then advance `span`, so
    /// one constant sets both each reading's **resolution** and the window's
    /// **sampling density**, and the two effects cannot be told apart. The value
    /// axis is exhausted (`11` still best, `8` turns a field floor red:
    /// `docs/gameplay/ai.md`, "Tuning sweep tables"); **a shorter chord resolves
    /// the apex better and costs more than it buys**. This entry point lets the
    /// halves be measured apart; see `oag_ai::Tuning::curvature_chord`.
    ///
    /// Passing the same value for `chord` and `step` is exactly
    /// [`Self::max_curvature`].
    #[must_use]
    pub fn max_curvature_stepped(&self, index: usize, distance: f32, chord: f32, step: f32) -> f32 {
        if self.points.len() < 3 || chord <= 0.0 || step <= 0.0 {
            return 0.0;
        }
        let mut worst = 0.0f32;
        let mut at = index;
        let mut travelled = 0.0;
        if !self.strides.at.is_empty() && chord == self.strides.span && step == chord {
            at %= self.strides.at.len();
            while travelled < distance {
                let stride = self.strides.at[at];
                worst = worst.max(stride.curvature);
                if stride.stepped <= f32::EPSILON {
                    break;
                }
                travelled += stride.stepped;
                at = stride.next as usize;
            }
            return worst;
        }
        while travelled < distance {
            worst = worst.max(self.curvature(at, chord));
            let (next, _, stepped) = self.ahead(at, step);
            if stepped <= f32::EPSILON {
                break;
            }
            travelled += stepped;
            at = next;
        }
        worst
    }

    /// How sharply the line bends `span` ahead of `index`, in radians per unit.
    ///
    /// Three points (here, `span` ahead, `span` past that) give a turned angle
    /// over a travelled distance, measured *ahead* because a corner has to be
    /// seen before it is entered. Zero on a straight, a degenerate line, or fewer
    /// than three points.
    ///
    /// # A valley is not a corner
    ///
    /// **The bend is the turn a craft steers plus the crest it may leave the
    /// ground over**, not any pitch change ([`bend_angle`]): a concave line
    /// presses the craft into the road, and braking for it only costs speed.
    /// `05_Track`'s 70 units/s crest lip follows such a bend, and a craft that
    /// braked 7 units/s at the foot arrived at 69 and clipped it (71 cleared).
    ///
    /// **Chosen, not measured**, board in `docs/gameplay/ai.md` ("A valley is
    /// not a corner"). It revisits `64da876e` (discounted *every* pitch change,
    /// narrowed to gaps in `2c1a3d4f` because it took crests faster everywhere);
    /// keeping the convex half is what that lacked.
    #[must_use]
    pub fn curvature(&self, index: usize, span: f32) -> f32 {
        if self.points.len() < 3 {
            return 0.0;
        }
        // **All three walks run from `index`, not from each other's landing
        // index.** [`Self::ahead`] returns the index of the *segment* landed in,
        // so chaining restarts at that segment's start; where a segment is longer
        // than `span` all three land in it, the second and third points coincide
        // and the zero outgoing chord would make `acos(0)` a right-angle turn.
        // `06_Track` has a 14.78-unit segment where two authored paths meet, and
        // chaining read that straight seam as 25.9 radians per unit; the AI held
        // 1.2 units/s and never recovered. Pinned by
        // `a_long_segment_is_still_straight`.
        let (at_a, a, _) = self.ahead(index, span);
        let (at_b, b, _) = self.ahead(index, span * 2.0);
        let (at_c, c, _) = self.ahead(index, span * 3.0);
        // Over a gap the craft is flying, not steering: see
        if self.is_unsupported(at_a) || self.is_unsupported(at_b) || self.is_unsupported(at_c) {
            return 0.0;
        }
        // On the run-up to a gap the crest is the launch ramp: only yaw counts.
        let launches = self.is_takeoff(at_a) || self.is_takeoff(at_b) || self.is_takeoff(at_c);
        let into = b - a;
        let out_of = c - b;
        // A chord of no length has no direction: `normalize_or_zero` would hand
        // `acos` a dot of zero, a right angle from nothing. Every circuit has a
        // pair of samples 0.11 units apart.
        if into.length() <= f32::EPSILON || out_of.length() <= f32::EPSILON {
            return 0.0;
        }
        // **The turn happens over the distance between the chords' midpoints,
        // half their total length.** Dividing by all of it reads a circle as half
        // as curved and lets every craft into every corner at 1.41 times the
        // speed it can hold. Pinned by `curvature_approximates_one_over_the_radius`.
        let travelled = (into.length() + out_of.length()) * 0.5;
        if travelled <= f32::EPSILON {
            return 0.0;
        }
        let into = into.normalize_or_zero();
        let out_of = out_of.normalize_or_zero();
        // `oag_core::math::acos`, not `f32::acos`: this angle reaches the world
        // hash and the platform's own `acos` need not be correctly rounded. The
        // clamp is ours: a dot of unit vectors can leave `-1..=1` by rounding and
        // `acos(1.0000001)` is `NaN`.
        bend_angle(into, out_of, !launches) / travelled
    }

    /// Which way the line bends over `span`, positive toward `lateral`.
    ///
    /// **Direction, not curvature** ([`Line::curvature`] is the magnitude): the
    /// chord turn projected across the line, with no `acos`.
    #[must_use]
    pub fn bend(&self, index: usize, span: f32, lateral: Vec3) -> f32 {
        if self.points.len() < 3 {
            return 0.0;
        }
        // All three walks from the same origin, so the chords are `span` apart
        // even where one segment is longer than `span`.
        let (_, a, _) = self.ahead(index, span);
        let (_, b, _) = self.ahead(index, span * 2.0);
        let (_, c, _) = self.ahead(index, span * 3.0);
        let into = (b - a).normalize_or_zero();
        let out_of = (c - b).normalize_or_zero();
        (out_of - into).dot(lateral)
    }
}

/// How far the line turns between two unit chords, in radians: the yaw a craft
/// has to steer plus the **convex** pitch it may leave the road over.
///
/// `hypot(yaw, crest)`: `yaw` is the angle between the chords flattened onto the
/// ground plane (world Y up), `crest` how far the climb angle *falls* from the
/// first chord to the second. Concave pitch contributes nothing; see
/// [`Line::curvature`]. A chord steeper than sixty degrees has no ground heading
/// worth reading, so it falls back to the plain angle between the chords.
fn bend_angle(into: Vec3, out_of: Vec3, crest_counts: bool) -> f32 {
    let flat_in = Vec3::new(into.x, 0.0, into.z);
    let flat_out = Vec3::new(out_of.x, 0.0, out_of.z);
    if flat_in.length() <= 0.5 || flat_out.length() <= 0.5 {
        // `oag_core::math::acos` and not `f32::acos`: see [`Line::curvature`].
        return oag_core::math::acos(into.dot(out_of).clamp(-1.0, 1.0));
    }
    let yaw = oag_core::math::acos(
        flat_in
            .normalize_or_zero()
            .dot(flat_out.normalize_or_zero())
            .clamp(-1.0, 1.0),
    );
    // The climb angle of a unit chord is `pi/2 - acos(y)`; the `pi/2` cancels.
    let climb_in = -oag_core::math::acos(into.y.clamp(-1.0, 1.0));
    let climb_out = -oag_core::math::acos(out_of.y.clamp(-1.0, 1.0));
    let crest = if crest_counts {
        (climb_in - climb_out).max(0.0)
    } else {
        0.0
    };
    (yaw * yaw + crest * crest).sqrt()
}

#[cfg(test)]
mod tests;
