//! Places the circuit's Quake road spans on the course, so the renderer can
//! ripple the road where the simulation's wave is.
//!
//! A span knows where it lies as a fraction of its own AiTrack path
//! (`oag_vex::quake::Span::t_start`); the wave knows where it is as a distance
//! round [`Course`]. This is the one place that holds both, so the mapping is
//! built here, once, and handed to `crate::quake_ripple` as plain numbers.
//!
//! # How a vertex is placed
//!
//! - **On a path the lap drives**, through its own `t`: a vertex at parameter
//!   `p` of a span sits at `t = t_start + p * (t_end - t_start)` of the path,
//!   and `t` is the path's control points' authored `progress`, normalised
//!   over the path - the quantity `Quake_Init` computes for the firing craft.
//!   Each control point's `t` is matched to the ring sample `Course` took for
//!   it, and a vertex between two is interpolated. **Every vertex goes through
//!   that one function of `t`**, whichever span owns it, which is what keeps
//!   neighbouring spans seamless: the table's own links agree with `t` to 0.01
//!   units (`oag-vex`'s `quake_ground_truth.rs`), so two spans meeting at the
//!   same `t` meet at the same distance. Mapping each span linearly between
//!   its own two ends instead left steps of up to 26 units at seams inside long
//!   curved spans.
//! - **On a path the lap does not drive** - the other branch of a split on
//!   05, 07 and 14 - by the same rule, one function of `t` for the whole path,
//!   `anchor + t * length`, pinned at both ends by the table's own links to
//!   the fork and the merge. The course has no distance of its own for a
//!   branch it does not walk, so the links are the only placement the data
//!   offers. Placing each branch span linearly from whichever neighbour reached
//!   it first - the per-span trap again - left 38-unit steps inside
//!   `07_Track`'s branch, and anchoring the fork alone left 18 at `05_Track`'s
//!   merge. **Chosen, not measured**: whether both branches ripple together in
//!   play is unobserved.
//!
//! `quake_ripple_ground_truth.rs` holds the result against where each vertex
//! actually is on the course, and against every seam in the table.

use crate::quake_ripple::{Built, Ripple};
use oag_mesh::mesh::{self, BatchPlacement, Model};
use std::collections::BTreeMap;
use oag_race::course::Course;
use oag_vex::quake::{self, Span};
use oag_vex::track::AiTrack;
use oag_vex::vex;

/// One ripple per model the spans can land in. Every `None` is a model with no
/// span in it, or a race with no ripple at all.
#[derive(Debug, Clone, Default)]
pub struct Ripples {
    /// The road.
    pub track: Option<Ripple>,
    /// The speedup pads - `16_Track` sets 51 of its spans on them.
    pub pads: Option<Ripple>,
    /// The weapon pads - 27 on `16_Track`.
    pub weapon_pads: Option<Ripple>,
}

/// Where every span of one circuit sits on its course.
#[derive(Debug, Clone)]
pub struct SpanPlaces {
    ring: f32,
    profiles: Vec<Profile>,
    places: Vec<Option<Place>>,
}

#[derive(Debug, Clone, Copy)]
enum Place {
    /// On a driven path: `profiles[profile]` maps its `t` to distance.
    Driven {
        profile: usize,
        t_start: f32,
        t_end: f32,
    },
    /// On a branch the lap does not drive: `anchor + t * path_length`, one
    /// anchor for the whole path.
    Branch {
        anchor: f32,
        path_length: f32,
        t_start: f32,
        t_end: f32,
    },
}

impl SpanPlaces {
    /// Places `spans` on `course`.
    #[must_use]
    pub fn new(spans: &[Span], ai: &AiTrack, course: &Course) -> Self {
        let mut profiles: Vec<Profile> = course
            .path_order()
            .into_iter()
            .filter_map(|path| Profile::of(ai, course, path))
            .collect();
        // **A path's `t = 1` is the next path's `t = 0`.** The table's links
        // across a junction say so - the last span of one path ends exactly
        // where the first of the next begins - but the course keeps sampling
        // one more segment of the path past its last control point before the
        // next path's first sample, about 8 units. Pinning the last knot to the
        // next path's start takes that step out of the seam.
        let ring = course.length();
        let starts: Vec<f32> = profiles.iter().map(|p| p.start).collect();
        for (k, profile) in profiles.iter_mut().enumerate() {
            let next = starts[(k + 1) % starts.len()];
            let whole = if starts.len() == 1 {
                ring
            } else {
                (next - profile.start).rem_euclid(ring)
            };
            if let Some(last) = profile.knots.last_mut() {
                last.1 = whole;
            }
        }
        let places = spans
            .iter()
            .map(|span| {
                let profile = profiles
                    .iter()
                    .position(|p| i32::from(p.path) == i32::from(span.path))?;
                Some(Place::Driven {
                    profile,
                    t_start: span.t_start,
                    t_end: span.t_end,
                })
            })
            .collect();
        let mut out = Self {
            ring: course.length(),
            profiles,
            places,
        };
        out.place_through_links(spans);
        out
    }

    /// Each branch the lap does not drive, pinned at both ends to the driven
    /// paths it leaves and rejoins.
    ///
    /// Every link between a branch span and a driven one names one point both
    /// share: a `t` on the branch and a course distance on the driven side. The
    /// lowest-`t` and highest-`t` of those - the fork and the merge - fix
    /// `anchor + t * length` for the whole branch, so it meets the ring without
    /// a step at either end. A branch with one such point takes its own
    /// authored length instead. Links between two branch spans are exact in
    /// `t` already and need nothing.
    fn place_through_links(&mut self, spans: &[Span]) {
        let real = |s: &Span| s.t_end > s.t_start && s.length > 0.0;
        // Where along its own span a link lands, as a fraction of that span.
        let at_fraction = |s: &Span, at: f32| at / s.length;
        let t_of = |s: &Span, fraction: f32| s.t_start + fraction * (s.t_end - s.t_start);
        let mut branches: Vec<i16> = spans
            .iter()
            .enumerate()
            .filter(|(i, _)| self.places[*i].is_none())
            .map(|(_, s)| s.path)
            .collect();
        branches.sort_unstable();
        branches.dedup();
        for path in branches {
            // (t on the branch, course distance) at every fork or merge seam.
            let mut shared: Vec<(f32, f32)> = Vec::new();
            for (i, span) in spans.iter().enumerate() {
                if !real(span) {
                    continue;
                }
                let links = span
                    .forward
                    .iter()
                    .flatten()
                    .map(|&(n, at)| (n, at, 0.0))
                    .chain(
                        span.backward
                            .iter()
                            .flatten()
                            .map(|&(n, gap)| (n, span.length + gap, 1.0)),
                    );
                for (n, at, seam) in links {
                    let Some(other) = spans.get(usize::from(n)) else {
                        continue;
                    };
                    if !real(other) {
                        continue;
                    }
                    let n = usize::from(n);
                    let here = at_fraction(span, at);
                    // A link leaving the branch for a placed span, or one
                    // arriving on it from one.
                    let point = if span.path == path && other.path != path {
                        self.distance(n, seam).map(|d| (t_of(span, here), d))
                    } else if other.path == path && span.path != path {
                        self.distance(i, here).map(|d| (t_of(other, seam), d))
                    } else {
                        None
                    };
                    shared.extend(point);
                }
            }
            let Some(own) = spans
                .iter()
                .find(|s| s.path == path && real(s))
                .map(|s| s.length / (s.t_end - s.t_start))
            else {
                continue;
            };
            shared.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (Some(&(t0, d0)), Some(&(t1, d1))) = (shared.first(), shared.last()) else {
                continue;
            };
            let path_length = if t1 - t0 > 0.5 {
                (d1 - d0).rem_euclid(self.ring) / (t1 - t0)
            } else {
                own
            };
            let anchor = d0 - t0 * path_length;
            for (k, span) in spans.iter().enumerate() {
                if span.path == path && self.places[k].is_none() {
                    self.places[k] = Some(Place::Branch {
                        anchor,
                        path_length,
                        t_start: span.t_start,
                        t_end: span.t_end,
                    });
                }
            }
        }
    }

    /// Course distance of span `span`'s parameter `p`, or `None` for a span
    /// with no place. `p` may run past `0..=1`, as a link's does.
    #[must_use]
    pub fn distance(&self, span: usize, p: f32) -> Option<f32> {
        let at = match (*self.places.get(span)?)? {
            Place::Driven {
                profile,
                t_start,
                t_end,
            } => {
                let profile = &self.profiles[profile];
                profile.start + profile.distance(t_start + p * (t_end - t_start))
            }
            Place::Branch {
                anchor,
                path_length,
                t_start,
                t_end,
            } => anchor + (t_start + p * (t_end - t_start)) * path_length,
        };
        Some(at.rem_euclid(self.ring))
    }

    /// How many spans have no place at all.
    #[must_use]
    pub fn unplaced(&self) -> usize {
        self.places.iter().filter(|p| p.is_none()).count()
    }
}

#[cfg(feature = "view")]
/// Builds the ripples for a Pulse PSP circuit, reporting what it placed.
///
/// A circuit with no `Quake` node, no closed course or a table that will not
/// read gets no ripple and says so - the road stays still rather than moving
/// somewhere invented.
pub(super) fn build(
    track_blob: &[u8],
    ai: &AiTrack,
    course: Option<&Course>,
    models: [Option<&Model>; 3],
    report: &mut Vec<String>,
) -> Ripples {
    let held = models.map(|model| model.map_or(Held::Nothing, Held::Model));
    build_over(track_blob, ai, course, held, report)
}

/// The road, the speed pads and the weapon pads: the three classes a span's batch can be in.
const PICKS: [fn(vex::classes::Classes) -> Option<u32>; 3] =
    [|c| c.mesh, |c| c.speedup_pad, |c| c.weapon_pad];

/// The vertices of each of the three classes that some span can move, sorted, numbered as the
/// class's batches walk to them, each with its group: two vertices of one group are moved by
/// the same spans at the same places, so every wave lifts them alike. A port that packs and
/// merges its own vertices merges within a group only.
///
/// # Errors
///
/// Why the file's spans or batches do not read.
pub fn movable_vertices(track_blob: &[u8]) -> Result<[Vec<(u32, u32)>; 3], String> {
    let spans = read_spans(track_blob)?;
    let mut groups: BTreeMap<Vec<(usize, u32)>, u32> = BTreeMap::new();
    let mut out: [Vec<(u32, u32)>; 3] = Default::default();
    for (found, pick) in out.iter_mut().zip(PICKS) {
        let placements =
            mesh::batch_placements(track_blob, pick).map_err(|e| format!("{e:#}"))?;
        let mut moved: BTreeMap<u32, Vec<(usize, u32)>> = BTreeMap::new();
        for (i, span) in spans.iter().enumerate() {
            if let Some(batch) = placements.iter().find(|p| p.header == span.batch) {
                for (vertex, p) in crate::quake_ripple::span_vertices(span, batch) {
                    moved.entry(vertex).or_default().push((i, p.to_bits()));
                }
            }
        }
        for (vertex, by) in moved {
            let next = groups.len() as u32;
            found.push((vertex, *groups.entry(by).or_insert(next)));
        }
    }
    Ok(out)
}

/// Where one batch a wave can lift stands in the track file, for a port that draws the
/// file's own vertex blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MovableBatch {
    /// The first of the batch's vertices, numbered as its class's batches walk to them.
    pub first: u32,
    pub count: u32,
    /// Where vertex 0 starts in the file.
    pub at: u32,
    /// Bytes per vertex, and where in one its three `i16` position components are.
    pub stride: u16,
    pub position: u16,
}

/// The batches of each of the three classes that some span can move, sorted by their first
/// vertex.
///
/// # Errors
///
/// Why the file's spans or batches do not read.
pub fn movable_batches(track_blob: &[u8]) -> Result<[Vec<MovableBatch>; 3], String> {
    let text = |e: vex::Error| e.to_string();
    let spans = read_spans(track_blob)?;
    let classes = vex::classes_of(track_blob).map_err(text)?;
    let nodes = vex::nodes(track_blob).map_err(text)?;
    let mut out: [Vec<MovableBatch>; 3] = Default::default();
    for (found, pick) in out.iter_mut().zip(PICKS) {
        let Some(class) = pick(classes) else {
            continue;
        };
        let mut next = 0_u32;
        for node in nodes.iter().filter(|n| n.class_id == class) {
            let payload = &track_blob[node.payload()];
            for list in [0_u8, 1] {
                let headers = quake::batch_offsets(payload, list);
                let drawn = vex::mesh_batch_spans(payload, list).map_err(text)?;
                for (span, header) in drawn.iter().zip(headers) {
                    let layout = vex::VertexLayout::from_vertex_type(span.batch.vertex_type)
                        .map_err(text)?;
                    let count = u32::try_from(span.vertex_count).map_err(|e| e.to_string())?;
                    let header = node.payload().start + header;
                    if spans.iter().any(|s| s.batch == header) {
                        found.push(MovableBatch {
                            first: next,
                            count,
                            at: (node.payload().start + span.vertex_bytes.start) as u32,
                            stride: layout.stride as u16,
                            position: layout.position as u16,
                        });
                    }
                    next += count;
                }
            }
        }
    }
    Ok(out)
}

/// What a caller draws of one of the three models a span can land in.
#[derive(Debug, Clone, Copy)]
pub enum Held<'a> {
    /// Nothing, so nothing of it ripples.
    Nothing,
    /// The batches as the file holds them, which a port that draws them from the file
    /// does not have to check.
    File,
    /// A decoded model, which must hold as many vertices as its batches walk to.
    Model(&'a Model),
}

/// [`build`] for a caller that says what it holds of the road, the speed pads and the
/// weapon pads, in that order.
pub fn build_over(
    track_blob: &[u8],
    ai: &AiTrack,
    course: Option<&Course>,
    held: [Held<'_>; 3],
    report: &mut Vec<String>,
) -> Ripples {
    let spans = match read_spans(track_blob) {
        Ok(spans) => spans,
        Err(why) => {
            report.push(format!("quake ripple: {why}; the road will not ripple"));
            return Ripples::default();
        }
    };
    let Some(course) = course else {
        report.push("quake ripple: no closed course to place the road spans on".into());
        return Ripples::default();
    };
    let places = SpanPlaces::new(&spans, ai, course);
    let mut built = [None, None, None];
    let mut totals = Built::default();
    for ((slot, held), pick) in built.iter_mut().zip(held).zip(PICKS) {
        if matches!(held, Held::Nothing) {
            continue;
        }
        let placements: Vec<BatchPlacement> = match mesh::batch_placements(track_blob, pick) {
            Ok(p) => p,
            Err(why) => {
                report.push(format!("quake ripple: {why:#}"));
                continue;
            }
        };
        // A model this walk does not describe - one rebuilt from elsewhere -
        // would ripple the wrong vertices, so it gets none.
        let walked = placements.last().map_or(0, |p| p.vertices.end as usize);
        if let Held::Model(model) = held
            && walked != model.vertices.len()
        {
            report.push(format!(
                "quake ripple: {} holds {} vertices where its batches walk to {walked}; not rippled",
                model.label,
                model.vertices.len()
            ));
            continue;
        }
        let (ripple, counts) = Ripple::build(&spans, &placements, course.length(), |i, p| {
            places.distance(i, p)
        });
        totals.placed += counts.placed;
        totals.unplaced += counts.unplaced;
        totals.vertices += counts.vertices;
        *slot = (!ripple.is_empty()).then_some(ripple);
    }
    report.push(format!(
        "quake ripple: {} of {} road span(s) placed on the course ({} unplaced), {} vertices can move",
        totals.placed,
        spans.len(),
        totals.unplaced,
        totals.vertices
    ));
    let [track, pads, weapon_pads] = built;
    Ripples {
        track,
        pads,
        weapon_pads,
    }
}

/// QUAKE LIFTS SHIPS (`Options::quake_fx`), drawn only, over a loaded race: HD's lift
/// of the circuit's own road spans in place of the title's road ripple, and
/// the view flag for the cameras and hulls that ride it. A road that cannot be marked
/// keeps its ripple.
#[cfg(feature = "view")]
pub(super) fn dress_quake_fx(loaded: &mut super::Loaded, track_blob: &[u8]) {
    loaded.view.scenery_fx.quake_fx = true;
    // A foreign track has no `.vex` to read a table from.
    if track_blob.is_empty() {
        return;
    }
    let marked = mark_lifted(
        track_blob,
        [
            Some(&mut loaded.track_model),
            loaded.pad_model.as_mut(),
            loaded.weapon_pad_model.as_mut(),
        ],
        &mut loaded.report,
    );
    if marked > 0 {
        loaded.ripples = Ripples::default();
    }
}

#[cfg(feature = "view")]
/// QUAKE LIFTS SHIPS: marks the road vertices the circuit's own span table can move
/// with [`oag_mesh::mesh::GpuVertex::quake`], so HD's lift program
/// (`quake.wesl`) raises them, in the three models a span can land in. Pinned
/// vertices and everything the table does not name stay unmarked, as the
/// ripple leaves them.
///
/// A circuit with no table, or one that will not read, lifts nothing and says so.
/// Returns how many vertices were marked.
fn mark_lifted(
    track_blob: &[u8],
    models: [Option<&mut Model>; 3],
    report: &mut Vec<String>,
) -> usize {
    let batches = match read_lift_batches(track_blob) {
        Ok(batches) => batches,
        Err(why) => {
            report.push(format!("quake fx: {why}; the road will not lift"));
            return 0;
        }
    };
    let mut marked = 0usize;
    for (model, pick) in models.into_iter().zip(PICKS) {
        let Some(model) = model else {
            continue;
        };
        let placements: Vec<BatchPlacement> = match mesh::batch_placements(track_blob, pick) {
            Ok(p) => p,
            Err(why) => {
                report.push(format!("quake fx: {why:#}"));
                continue;
            }
        };
        // Pure's track model carries its open sea behind the mesh batches
        // (`oag_mesh::mesh::vex_sea`), so the walk is a prefix; fewer vertices than it
        // walks to is a model it does not describe.
        let walked = placements.last().map_or(0, |p| p.vertices.end as usize);
        if walked > model.vertices.len() {
            report.push(format!(
                "quake fx: {} holds {} vertices where its batches walk to {walked}; not lifted",
                model.label,
                model.vertices.len()
            ));
            continue;
        }
        for lift in &batches {
            let Some(placed) = placements.iter().find(|p| p.header == lift.batch) else {
                continue;
            };
            for (k, _) in lift
                .movable
                .iter()
                .enumerate()
                .filter(|(_, movable)| **movable)
            {
                let at = placed.vertices.start as usize + k;
                if at < placed.vertices.end as usize
                    && let Some(vertex) = model.vertices.get_mut(at)
                {
                    marked += 1;
                    vertex.quake = 1.0;
                }
            }
        }
    }
    report.push(format!(
        "quake fx: HD's road lift drawn over {} road span(s), {marked} vertex marks",
        batches.len()
    ));
    marked
}

#[cfg(feature = "view")]
/// The circuit's lift batches, or why there are none.
fn read_lift_batches(track_blob: &[u8]) -> Result<Vec<quake::LiftBatch>, String> {
    let classes = vex::classes_of(track_blob).map_err(|e| e.to_string())?;
    let class = classes
        .quake
        .ok_or("no Quake class id for this .vex version")?;
    let nodes = vex::nodes(track_blob).map_err(|e| e.to_string())?;
    let node = vex::nodes_by_class(&nodes, class)
        .next()
        .ok_or("the circuit authors no Quake node")?;
    quake::lift_batches(track_blob, node).map_err(|e| e.to_string())
}

/// The circuit's span table, or why there is none.
fn read_spans(track_blob: &[u8]) -> Result<Vec<Span>, String> {
    let classes = vex::classes_of(track_blob).map_err(|e| e.to_string())?;
    let class = classes
        .quake
        .ok_or("no Quake class id for this .vex version")?;
    let nodes = vex::nodes(track_blob).map_err(|e| e.to_string())?;
    let node = vex::nodes_by_class(&nodes, class)
        .next()
        .ok_or("the circuit authors no Quake node")?;
    quake::spans(track_blob, node).map_err(|e| e.to_string())
}

/// One driven path's `t` against the course's own distance along it.
///
/// Each control point's `t` is matched to the ring sample `Course` took at
/// the start of its segment: `Course::from_track` samples every path at
/// [`Course::STEPS_PER_SEGMENT`] a control point, contiguously and without
/// gaps.
#[derive(Debug, Clone)]
struct Profile {
    path: u16,
    /// Course distance of the path's first ring sample.
    start: f32,
    /// `(t, distance from start)`, one per control point, both rising.
    knots: Vec<(f32, f32)>,
}

impl Profile {
    fn of(ai: &AiTrack, course: &Course, path: u16) -> Option<Self> {
        let points = &ai.paths.get(usize::from(path))?.points;
        let first = (0..course.len()).find(|&i| course.path_of(i) == Some(path))?;
        let start = course.progress_at(first)?;
        // Progress wraps from just under 1.0 to 0.0 once round the circuit,
        // which can fall inside a path; unwrapped, it only rises.
        let mut lift = 0.0f32;
        let mut previous = f32::MIN;
        let unwrapped: Vec<f32> = points
            .iter()
            .map(|p| {
                if p.progress + lift < previous - 0.5 {
                    lift += 1.0;
                }
                previous = p.progress + lift;
                previous
            })
            .collect();
        let (&low, &high) = (unwrapped.first()?, unwrapped.last()?);
        if high <= low || unwrapped.len() < 2 {
            return None;
        }
        let ring = course.length();
        let knots = unwrapped
            .iter()
            .enumerate()
            .filter_map(|(k, &progress)| {
                let at = course.progress_at(first + k * Course::STEPS_PER_SEGMENT)?;
                Some((
                    (progress - low) / (high - low),
                    (at - start).rem_euclid(ring),
                ))
            })
            .collect();
        Some(Self { path, start, knots })
    }

    /// Course distance from the path's start to `t`: linear between control
    /// points, and continued along the end segments' own slope past either
    /// end, which is where a link onto the next path lands.
    fn distance(&self, t: f32) -> f32 {
        let n = self.knots.len();
        let at = self.knots.partition_point(|&(k, _)| k <= t).clamp(1, n - 1);
        let (t0, d0) = self.knots[at - 1];
        let (t1, d1) = self.knots[at];
        if t1 > t0 {
            d0 + (d1 - d0) * (t - t0) / (t1 - t0)
        } else {
            d0
        }
    }
}
