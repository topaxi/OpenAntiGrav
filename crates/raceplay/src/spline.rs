//! The track's centre line as a flat table, and the AI racing line derived from
//! it: [`Spline`], the path order it is walked in, and the corridor the drivers
//! are allowed to stray into.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. Its tests are
//! `race/tests/spline.rs`.

use super::*;
use crate::spline_table::Positions;
use oag_vex::track::SplinePoint;

pub(crate) mod roads;

/// The mask bit of an authored section, [`oag_vex::pvs::ALL_VISIBLE`] for one a mask cannot hold
/// (an unnamed section included).
pub(crate) fn section_bit(section: u8) -> u64 {
    if usize::from(section) >= oag_vex::pvs::MAX_SECTIONS {
        oag_vex::pvs::ALL_VISIBLE
    } else {
        1u64 << section
    }
}

/// The authored racing line and the corridor around it, one entry per spline
/// sample.
///
/// Five things the disc carries and this reads: the sample position, the
/// `HOVER_LIFT` the loader applies to it, `racing_line` - the lateral offset the
/// artists authored, in the sample's own `lateral` axis - and the two bounds
/// `ai_bound_left` and `ai_bound_right` that fence the AI corridor in the same
/// axis. See `docs/formats/track.md`.
///
/// **The bounds are rebased onto the line.** The disc stores all three as
/// offsets from the sample's own centre; a driver only ever asks how far it may
/// stray from the line it is driving, so what it gets is the difference. Left
/// comes out at most zero and right at least zero, which the shipped data
/// guarantees - the loader clamps the bounds to straddle the racing line by at
/// least 0.1 and all 34,261 control points already satisfy it.
///
/// The corridor is what an opponent's [`oag_ai::Personality`] spends on not
/// driving the ideal line, so how far the field spreads is the track's own
/// property and narrows where the artists narrowed it. See
/// `docs/gameplay/ai.md`.
///
/// Index-parallel to [`ai_order`] on purpose - see [`RaceSim::racing_line`].
#[must_use]
pub(super) fn racing_line(
    spline: &Spline,
    order: &[u32],
    collision: &oag_physics::CollisionWorld,
    reach: f32,
    pads: &[oag_vex::pads::PadVolume],
) -> oag_ai::Line {
    let samples: Vec<_> = order
        .iter()
        .filter_map(|&index| spline.sample(index as usize))
        .collect();
    let mut points: Vec<Vec3> = samples
        .iter()
        .map(|sample| {
            let down = Vec3::from_array(sample.down);
            let lateral = Vec3::from_array(sample.lateral);
            Vec3::from_array(sample.pos) - oag_vex::track::HOVER_LIFT * down
                + sample.racing_line * lateral
        })
        .collect();
    let mut corridor: Vec<oag_ai::Frame> = samples
        .iter()
        .map(|sample| oag_ai::Frame {
            // Already unit length: checked on all 34,261 control points, and
            // the B-spline blend of four unit vectors is not, which is why
            // this renormalises rather than trusting the sample.
            lateral: Vec3::from_array(sample.lateral).normalize_or_zero(),
            left: (sample.ai_bound_left - sample.racing_line).min(0.0),
            right: (sample.ai_bound_right - sample.racing_line).max(0.0),
        })
        .collect();
    // Where the track has no surface under the line, cast down the sample's
    // own normal from one probe reach above the line to one below it - what a
    // craft's hover probes reach, and the cast `race_ground_truth`'s "nothing
    // under the line" table makes. See `oag_ai::Line::with_unsupported` for
    // what a driver does with it and why (chosen, not measured).
    let ups: Vec<Vec3> = samples
        .iter()
        .map(|sample| (-Vec3::from_array(sample.down)).normalize_or_zero())
        .collect();
    //
    // The cast reaches down from the circuit's own road height, not from the
    // lifted line: see [`line_seat`].
    let seat = line_seat(&points, &ups, collision);
    if seat > 0.0 {
        log::debug!("ai line: sits {seat:.2} above its road beyond the lift");
    }
    let unsupported_under = |points: &[Vec3]| -> Vec<bool> {
        points
            .iter()
            .zip(&ups)
            .map(|(&point, &up)| {
                oag_physics::Raycaster::raycast(
                    collision,
                    oag_physics::Ray::new(point + up * reach, -up, reach * 2.0 + seat),
                    None,
                    false,
                )
                .is_none()
            })
            .collect()
    };
    let unsupported = unsupported_under(&points);
    // Off a magstrip on the run-up to a jump: see `takeoff_line`. The gaps are
    // re-read under the moved line, which is the one a craft flies.
    let takeoff: Vec<bool> = {
        let probe = oag_ai::Line::new(points.clone()).with_unsupported(unsupported.clone());
        (0..points.len()).map(|i| probe.is_takeoff(i)).collect()
    };
    let moved = super::takeoff_line::off_magstrips(
        &mut points,
        &mut corridor,
        &ups,
        &takeoff,
        collision,
        reach,
    );
    let count = moved.iter().filter(|&&m| m).count();
    if count > 0 {
        log::debug!("ai line: {count} takeoff run-up sample(s) moved off a magstrip");
    }
    let beside = super::takeoff_line::between_pads(&mut points, &mut corridor, &takeoff, pads);
    if beside > 0 {
        log::debug!("ai line: {beside} takeoff run-up sample(s) moved between two speed pads");
    }
    let unsupported = if count > 0 || beside > 0 {
        unsupported_under(&points)
    } else {
        unsupported
    };
    oag_ai::Line::with_corridor(points, corridor)
        .with_unsupported(unsupported)
        .with_off_strip(if count > 0 { moved } else { Vec::new() })
        .with_strides(oag_ai::Tuning::default().curvature_span)
}

/// How far a circuit's lifted line sits above its road beyond
/// [`oag_vex::track::HOVER_LIFT`]: the median, over every sample, of the first road
/// within [`oag_race::recovery::BENEATH_LINE`] under the line point along the
/// sample's own up, less the lift, and never below zero.
///
/// The disc's control points sit on the road (`docs/formats/track.md`), so the
/// lifted line rides `HOVER_LIFT` above it and this is zero, give or take a few
/// hundredths, on every layout of the five titles but one: Wipeout Pure's Blue
/// Ridge authors its points 4.5 units above its road, where a cast reaching only
/// the craft's probe reach under the line finds no road under any sample. The
/// median is the circuit's own height, so a real gap (a few hundred samples at
/// most) does not move it. See `docs/gameplay/ai.md`,
/// "Blue Ridge's line sits above its road".
fn line_seat(points: &[Vec3], ups: &[Vec3], collision: &oag_physics::CollisionWorld) -> f32 {
    let window = oag_race::recovery::BENEATH_LINE;
    let mut depths: Vec<f32> = points
        .iter()
        .zip(ups)
        .filter_map(|(&point, &up)| {
            oag_physics::Raycaster::raycast(
                collision,
                oag_physics::Ray::new(point, -up, window),
                None,
                false,
            )
            .map(|hit| hit.distance)
        })
        .collect();
    if depths.is_empty() {
        return 0.0;
    }
    depths.sort_by(f32::total_cmp);
    (depths[depths.len() / 2] - oag_vex::track::HOVER_LIFT).max(0.0)
}

/// Which spline samples the AI line is made of, in the order a lap drives them.
///
/// **The one place the two index spaces are related**, and the reason there are
/// two. [`Spline`] is every path the track authors, concatenated in *file*
/// order, because the hover hold and the culler have to be able to locate a
/// craft wherever it physically is - including on the branch of a split that
/// this lap does not use. A driver wants the opposite: the circuit, once round,
/// with nothing in it that a lap does not drive.
///
/// On nine of the disc's twelve circuits those are the same list and this is the
/// identity permutation. On `05_Track`, `14_Track` and `07_Track` the file holds
/// three paths and the lap ring walks two; the third is the other side of a
/// split, and file order dropped a thousand samples of it into the middle of the
/// lap, pointing the wrong way. A driver reaching the end of path 0 found its
/// next samples a kilometre away, its 48-sample window could not follow, and the
/// index stuck - those three circuits were exactly the three a lone craft never
/// got a second lap out of. See `docs/gameplay/ai.md`.
///
/// Falls back to the whole table in file order when the track has no closed
/// ring. A driveable ribbon with no lap counter still wants a line, and "every
/// sample there is" is the honest answer when nothing knows which way round is
/// forward.
#[must_use]
pub(super) fn ai_order(spline: &Spline, course: Option<&Course>) -> Vec<u32> {
    let every = || (0..spline.len() as u32).collect::<Vec<_>>();
    let Some(course) = course else {
        return every();
    };
    let mut order = Vec::with_capacity(spline.len());
    for path in course.path_order() {
        // The samples of one path, which the table holds contiguously. Scanning
        // rather than assuming the two crates resample identically: `Course` and
        // `Spline` each carry their own `STEPS_PER_SEGMENT` and a mapping built
        // on them being equal would break silently if either moved.
        order.extend(
            (0..spline.len() as u32).filter(|&index| spline.path_of(index as usize) == Some(path)),
        );
    }
    if order.is_empty() { every() } else { order }
}

/// The spline resampled into a flat table, for locating a ship on the track.
///
/// A `Vec` walked in order rather than any kind of spatial index: the nearest-sample
/// comparison feeds simulation state, so the order it happens in must not be able to
/// vary between runs, and ties go to the earlier sample. See
/// `docs/architecture/determinism.md`.
#[derive(Debug, Clone, PartialEq)]
pub struct Spline {
    samples: Vec<Sample>,
    /// Each sample's position, parallel to [`Self::samples`], for [`Self::nearest`].
    positions: Positions,
    /// Which path each sample came from, parallel to [`Self::samples`].
    paths: Vec<u16>,
    /// The AI bytes of the control point each sample was evaluated from,
    /// parallel to [`Self::samples`]: the original's driver reads them off the
    /// craft's current point. See [`PointAi`].
    point_ai: Vec<PointAi>,
    /// The paths' control points, which [`Self::project`] blends a located record from.
    controls: Vec<oag_vex::track::Path>,
    /// The table index of each path's first sample.
    starts: Vec<usize>,
    /// Where paths meet, as the track file joins them.
    junctions: Vec<oag_vex::track::Junction>,
    /// The collision cage over the same track, where the original runs one
    /// ([`crate::cage`]). `None` from [`Self::from_track`]; the loader sets it.
    cage: Option<oag_gameplay::cage::CageTrack>,
    /// What the title's record fill multiplies every located record by, in the grid walk
    /// and in [`Self::project`] alike: one function fills both
    /// (`docs/ghidra/functions/vita-2048-eu-v104/ai-locate.md`, "The record's weights are
    /// a whole sixth"). Pulse PSP's from [`Self::from_track`].
    record_scale: f32,
}

/// A control point's `unk_0x5c`/`unk_0x5d` (the lane exclusion band) and
/// `unk_0x66` (the opponent speed floor), as `oag_vex::track::SplinePoint`
/// carries them. Read only by the campaign's original driver
/// (`oag_ai::original`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PointAi {
    /// `(unk_0x5c, unk_0x5d)`, `None` where the record has no band bytes.
    pub band: Option<(u8, u8)>,
    /// `unk_0x66`.
    pub speed_floor: Option<u8>,
}

impl Spline {
    /// Samples per control-point interval.
    ///
    /// The same four `oag_render::track` draws the ribbon with, so the table and the
    /// picture agree about where the track is.
    pub const STEPS_PER_SEGMENT: usize = 4;

    /// Resamples every path of a decoded spline graph.
    #[must_use]
    pub fn from_track(ai: &AiTrack) -> Self {
        let mut samples = Vec::new();
        let mut paths = Vec::new();
        let mut point_ai = Vec::new();
        let mut starts = Vec::with_capacity(ai.paths.len());
        for (index, path) in ai.paths.iter().enumerate() {
            starts.push(samples.len());
            for (segment, point) in path.points.iter().enumerate() {
                let ai = PointAi {
                    band: point.unk_0x5c.zip(point.unk_0x5d),
                    speed_floor: point.unk_0x66,
                };
                for step in 0..Self::STEPS_PER_SEGMENT {
                    let t = step as f32 / Self::STEPS_PER_SEGMENT as f32;
                    if let Some(sample) = path.sample(segment, t) {
                        samples.push(sample);
                        paths.push(index as u16);
                        point_ai.push(ai);
                    }
                }
            }
        }
        Self {
            positions: Positions::new(samples.iter().map(|s| Vec3::from_array(s.pos)).collect()),
            samples,
            paths,
            point_ai,
            controls: ai.paths.clone(),
            starts,
            junctions: ai.junctions.clone(),
            cage: None,
            record_scale: oag_gameplay::grid_walk::RECORD_SCALE,
        }
    }

    /// This table with its located records blended at `record_scale`:
    /// [`oag_gameplay::grid_walk::EXACT_RECORD_SCALE`] for 2048.
    #[must_use]
    pub fn with_record_scale(mut self, record_scale: f32) -> Self {
        self.record_scale = record_scale;
        self
    }

    /// What every located record on this track is multiplied by.
    #[must_use]
    pub fn record_scale(&self) -> f32 {
        self.record_scale
    }

    /// This table with the track's collision cage.
    #[must_use]
    pub fn with_cage(mut self, cage: Option<oag_gameplay::cage::CageTrack>) -> Self {
        self.cage = cage;
        self
    }

    /// The track's collision cage, if the original runs one here.
    #[must_use]
    pub fn cage(&self) -> Option<&oag_gameplay::cage::CageTrack> {
        self.cage.as_ref()
    }

    /// How many samples the table holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Whether the track produced no samples at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// The first sample of the first path: where a ship is put.
    ///
    /// Not a grid slot. How the original assigns one is an open question that
    /// `oag_gameplay::spawn` deliberately leaves alone, so this is the start of the
    /// track and claims nothing more than that.
    #[must_use]
    pub fn start(&self) -> Option<&Sample> {
        self.samples.first()
    }

    /// The sample as [`oag_physics::maglock`] wants it: **lifted**, with its axis.
    ///
    /// Two conversions happen here and both are the format side's business rather
    /// than the simulation's:
    ///
    /// - `Sample::pos` is the *unlifted* disc value and the running game holds the
    ///   lifted one, because `AiTrack_LoadPathPoints` does `pos -= 3.0 * down` at
    ///   load. The hold subtracts that same lift back off to recover the surface
    ///   point, so it has to be handed the lifted form or it lands three units low.
    ///   Blending is linear, so lifting an interpolated sample and interpolating
    ///   lifted points are the same thing.
    /// - `down` is passed **raw**. The hold normalises it where it needs an axis
    ///   and reads it unnormalised where the original does, which is the mag
    ///   probe's direction.
    #[must_use]
    pub fn track_sample(sample: &Sample) -> oag_physics::TrackSample {
        let down = Vec3::from_array(sample.down);
        oag_physics::TrackSample {
            position: Vec3::from_array(sample.pos) - down * oag_vex::track::HOVER_LIFT,
            down,
        }
    }

    /// The nearest sample to `position`: its index, itself, and its distance.
    #[must_use]
    pub fn nearest(&self, position: Vec3) -> Option<(usize, &Sample, f32)> {
        let (index, distance) = self.positions.nearest(position)?;
        Some((index, &self.samples[index], distance))
    }

    /// The nearest sample to `position` with its distance and path, skipping the
    /// path `exclude` names: Pilot Assist's located record and its fork sibling.
    #[must_use]
    pub fn nearest_with_path(
        &self,
        position: Vec3,
        exclude: Option<u16>,
    ) -> Option<(&Sample, f32, u16)> {
        let mut best: Option<(usize, f32)> = None;
        for (index, sample) in self.samples.iter().enumerate() {
            if exclude == Some(self.paths[index]) {
                continue;
            }
            let distance = (Vec3::from_array(sample.pos) - position).length();
            if best.is_none_or(|(_, previous)| distance < previous) {
                best = Some((index, distance));
            }
        }
        best.map(|(index, distance)| (&self.samples[index], distance, self.paths[index]))
    }

    /// The nearest sample to `position`, searching only `window` samples either
    /// side of `around` in table order.
    ///
    /// **A local search whose failure mode is safe.** [`Self::nearest`] walks
    /// every sample - ~3,400 on a real track - which is affordable once a tick
    /// inside the simulation and not twice more per *frame* on top. The camera
    /// is a chase spring a few units behind the craft, so it is a few samples
    /// away in this table, and a window finds it.
    ///
    /// When it does not - the window straddles a junction, or the camera really
    /// has left the track - the answer is a sample that is too far away, which
    /// the caller turns into [`UNPLACED`] and therefore into *draw everything*.
    /// A local search that misses costs a frame of culling, never a frame of
    /// missing geometry, which is why this is allowed to be approximate.
    #[must_use]
    pub fn nearest_within(
        &self,
        position: Vec3,
        around: usize,
        window: usize,
    ) -> Option<(usize, &Sample, f32)> {
        let last = self.samples.len().checked_sub(1)?;
        let from = around.saturating_sub(window);
        let to = around.saturating_add(window).min(last);
        let mut best: Option<(usize, f32)> = None;
        for (index, at) in self.positions.of(from..to + 1) {
            let distance = (at - position).length();
            if best.is_none_or(|(_, previous)| distance < previous) {
                best = Some((index, distance));
            }
        }
        best.map(|(index, distance)| (index, &self.samples[index], distance))
    }

    #[cfg(feature = "fx")]
    /// What `AiTrack_LocatePosition(100.0, track, &frame, position, ...)` hands
    /// `LeachBeam_KeepInTrack`: the nearest sample's frame, in the running
    /// game's **lifted** form (`pos -= 3.0 * down`, see [`Self::track_sample`]),
    /// or `None` when nothing lies within `100.0`.
    ///
    /// **Chosen, not measured:** `100.0` is the call's first argument, read as
    /// a search radius, and the frame is the nearest of four samples a segment
    /// rather than the original's own interpolation along the segment.
    #[must_use]
    pub fn tube_frame(&self, position: Vec3) -> Option<oag_fx::beam::TubeFrame> {
        /// `AiTrack_LocatePosition`'s first argument in `LeachBeam_KeepInTrack`.
        const LOCATE_RADIUS: f32 = 100.0;
        let (_, sample, distance) = self.nearest(position)?;
        if distance > LOCATE_RADIUS {
            return None;
        }
        let track = Self::track_sample(sample);
        Some(oag_fx::beam::TubeFrame {
            pos: track.position,
            down: track.down,
            lateral: Vec3::from_array(sample.lateral),
            half_width_left: sample.half_width_left,
            half_width_right: sample.half_width_right,
        })
    }

    /// Distance from `position` to the nearest sample, or `None` on an empty track.
    ///
    /// Distance to a *sample*, not to the curve: at four samples per segment the two
    /// differ by a fraction of a control-point interval, far below anything worth
    /// asserting on.
    #[must_use]
    pub fn distance_to(&self, position: Vec3) -> Option<f32> {
        self.nearest(position).map(|(_, _, distance)| distance)
    }

    /// The authored sections of the samples within `radius` of `centre`, one bit each, and
    /// [`oag_vex::pvs::ALL_VISIBLE`] where one of them names none (or one a mask cannot hold):
    /// the sections a sphere on the road reaches.
    #[must_use]
    pub fn sections_within(&self, centre: Vec3, radius: f32) -> u64 {
        let reach = radius * radius;
        let mut sections = 0u64;
        for sample in &self.samples {
            if (Vec3::from_array(sample.pos) - centre).length_squared() > reach {
                continue;
            }
            sections |= section_bit(sample.section_id);
        }
        sections
    }

    /// The sample at `index`, in table order.
    #[must_use]
    pub fn sample(&self, index: usize) -> Option<&Sample> {
        self.samples.get(index)
    }

    /// Where the sample at `index` is: [`Self::sample`]'s position, without reading the rest of it.
    #[must_use]
    pub fn position(&self, index: usize) -> Option<Vec3> {
        self.positions.at(index)
    }

    /// The AI bytes of the control point sample `index` was evaluated from.
    #[must_use]
    pub fn point_ai(&self, index: usize) -> PointAi {
        self.point_ai.get(index).copied().unwrap_or_default()
    }

    /// The path and control point the sample at `index` was evaluated from.
    #[must_use]
    pub fn control_of(&self, index: usize) -> Option<(u16, usize)> {
        let path = *self.paths.get(index)?;
        let start = *self.starts.get(usize::from(path))?;
        Some((path, (index - start) / Self::STEPS_PER_SEGMENT))
    }

    /// Control point `point` of path `path`, as the running game holds it (its
    /// position lifted by [`SplinePoint::lifted_pos`]).
    #[must_use]
    pub fn control(&self, path: u16, point: usize) -> Option<&SplinePoint> {
        self.controls.get(usize::from(path))?.points.get(point)
    }

    /// The table index of the sample at control point `point` of path `path` (`t = 0`).
    #[must_use]
    pub fn sample_at_control(&self, path: u16, point: usize) -> Option<usize> {
        let start = *self.starts.get(usize::from(path))?;
        let index = start + point * Self::STEPS_PER_SEGMENT;
        (self.paths.get(index) == Some(&path)).then_some(index)
    }

    /// `AiTrack_LocatePosition`'s record of `position` on the path of sample `index`,
    /// and the control point its cursor holds: from the control point `index` was
    /// evaluated from, the walk to the nearest one in 3D
    /// (`AiTrack_DescendToNearestPoint`, `0x0887d6c8`), then the projection
    /// ([`oag_gameplay::grid_walk::project`]).
    #[must_use]
    pub fn project(
        &self,
        index: usize,
        position: Vec3,
    ) -> Option<(oag_gameplay::grid_walk::Located, usize)> {
        let (path, seed) = self.control_of(index)?;
        let path = self.controls.get(usize::from(path))?;
        let nearest = descend(&path.points, seed, position)?;
        Some((
            oag_gameplay::grid_walk::project(path, nearest, position, self.record_scale),
            nearest,
        ))
    }

    /// How many control points path `path` has.
    #[must_use]
    pub fn control_count(&self, path: u16) -> usize {
        self.controls
            .get(usize::from(path))
            .map_or(0, |p| p.points.len())
    }

    /// Where the road of each path can be, for [`Self::on_road`].
    pub(crate) fn roads(&self) -> roads::Roads {
        roads::Roads::of(&self.controls)
    }

    /// Whether `position` stands on the road of `path`: across it, within its authored edges,
    /// and near its height. `roads` are this spline's own ([`Self::roads`]).
    pub(crate) fn on_road(&self, roads: &roads::Roads, path: u16, position: Vec3) -> bool {
        self.controls
            .get(usize::from(path))
            .is_some_and(|road| roads.hold(path, &road.points, position))
    }

    /// Whether any junction splits into two routes.
    #[must_use]
    pub fn has_forks(&self) -> bool {
        self.junctions
            .iter()
            .any(|j| j.next[1].is_some() && j.next[1] != j.next[0])
    }

    /// The two paths leaving the junction `path` leaves from.
    pub(crate) fn next_of_before(&self, path: u16) -> [Option<u16>; 2] {
        Self::slots(self.junction_before(path).map(|j| j.next))
    }

    /// The two paths arriving at the junction `path` arrives at.
    pub(crate) fn prev_of_after(&self, path: u16) -> [Option<u16>; 2] {
        Self::slots(self.junction_after(path).map(|j| j.prev))
    }

    /// A junction's two slots as path ids.
    pub(crate) fn slots(slots: Option<[Option<usize>; 2]>) -> [Option<u16>; 2] {
        slots
            .unwrap_or_default()
            .map(|slot| slot.and_then(|path| u16::try_from(path).ok()))
    }

    /// The junction path `path` arrives at (`path[4]` in the original).
    #[must_use]
    pub fn junction_after(&self, path: u16) -> Option<&oag_vex::track::Junction> {
        self.junctions
            .get(self.controls.get(usize::from(path))?.exit?)
    }

    /// The junction path `path` leaves from (`path[3]`).
    #[must_use]
    pub fn junction_before(&self, path: u16) -> Option<&oag_vex::track::Junction> {
        self.junctions
            .get(self.controls.get(usize::from(path))?.entry?)
    }

    /// Which path the sample at `index` belongs to.
    #[must_use]
    pub fn path_of(&self, index: usize) -> Option<u16> {
        self.paths.get(index).copied()
    }

    /// The widest half-width anywhere on the track, either side.
    ///
    /// A scale for "still roughly on the track" that comes from the track itself
    /// rather than from a number somebody picked.
    #[must_use]
    pub fn max_half_width(&self) -> f32 {
        self.samples.iter().fold(0.0f32, |widest, sample| {
            widest
                .max(sample.half_width_left)
                .max(sample.half_width_right)
        })
    }
}

/// The circuit's own length in world units: the lap
/// [`oag_race::course::Course`] walks - every authored path in ring order,
/// resampled, closed back to the start.
///
/// **Not** what `Track Creation`'s `Distance(m)` row prints on Pulse: the original reads that
/// from the circuit's authored `<Physical Length>` (`stats.xml`; `TrackStats_ParseElement`
/// `0x088c46f8` into the definition's `+0xdc`, printed `%d`), which [`crate::authored_length`]
/// reads. This is the lap this build measures off the circuit's own spline, one world unit
/// being one metre (the HUD's `speed * 3.6` km/h factor says so). Pulse's circuits author the
/// lap as **two open paths joined at two junctions**, so a single path is two thirds of a lap
/// and the ring is what is summed; on the three fresh-profile circuits that is `5094`, `5228`
/// and `4330` against the authored `5178`, `5350` and `4419` (1.7 to 2.3 per cent short, and
/// not by sampling). It stays the Distance row's fallback where a title prints a length and
/// the circuit's `stats.xml` gives none,.
///
/// See `crates/raceplay/tests/circuit_length_ground_truth.rs`.
///
/// # Errors
///
/// A blob that is not a `.vex`, has no `WO Track` node, whose node does not
/// parse, or whose paths do not close into a ring.
pub fn circuit_length(blob: &[u8]) -> anyhow::Result<f32> {
    use anyhow::Context;
    anyhow::ensure!(
        oag_vex::vex::has_magic(blob),
        "not a .vex file (no VEXX magic)"
    );
    let nodes = oag_vex::vex::nodes(blob).context("walking the node tree")?;
    let node = oag_vex::track::find_node(blob, &nodes).context("no WO Track node")?;
    let payload = blob
        .get(node.payload())
        .context("the WO Track payload runs past the end of the file")?;
    let ai = oag_vex::track::parse(payload).map_err(|e| anyhow::anyhow!("{e}"))?;
    let course = oag_race::course::Course::from_track(&ai, None)
        .context("the authored paths do not close into a lap")?;
    Ok(course.length())
}

/// `AiTrack_DescendToNearestPoint` (`0x0887d6c8`): from `seed`, clamped to
/// `count - 2`, step toward whichever neighbour is nearer in 3D squared distance
/// (lifted positions) until neither is nearer.
fn descend(points: &[SplinePoint], seed: usize, position: Vec3) -> Option<usize> {
    let last = points.len().checked_sub(1)?;
    let distance =
        |i: usize| (Vec3::from_array(points[i].lifted_pos()) - position).length_squared();
    let mut at = seed.min(last.saturating_sub(1));
    let mut best = distance(at);
    loop {
        let previous = at.checked_sub(1).map(|i| (i, distance(i)));
        let next = (at < last).then(|| (at + 1, distance(at + 1)));
        let step = match (previous, next) {
            (Some(p), Some(n)) => {
                if n.1 < p.1 {
                    n
                } else {
                    p
                }
            }
            (Some(p), None) => p,
            (None, Some(n)) => n,
            (None, None) => return Some(at),
        };
        if step.1 < best {
            (at, best) = step;
        } else {
            return Some(at);
        }
    }
}
