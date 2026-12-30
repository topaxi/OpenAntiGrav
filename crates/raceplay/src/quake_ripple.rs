//! The Quake's ripple: the road itself rising into a bump that rolls along the
//! track.
//!
//! # What the original does
//!
//! `Quake_UpdateSpan` (`0x0891cab8`, Pulse USA) rewrites the road's own packed
//! vertex positions every frame the wave is alive. Read at instruction level
//! (`docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`, "the ripple
//! itself"), each vertex of a road span moves along the span's own up axis by
//!
//! ```text
//! height(d) = amplitude(age) * (1 + cos(pi * d / half_width(age))) / 2,  |d| < half_width
//! ```
//!
//! where `d` is its distance along the track from the wave's centre - a
//! raised-cosine bump, `PEAK_AMPLITUDE` tall at `RISE_SECONDS`, fading to
//! nothing at `LIFETIME_SECONDS`, `half_width` growing from 25 to 75
//! units. Confidence 95: the static read, then matched live on PPSSPP to the
//! short on every vertex of every armed span. **The craft does not ride it**:
//! the floor the hover probes cast against is a separate collision soup
//! nothing here touches, and a stationary craft stayed put while the road
//! under it rose 10.8 units (confidence 92, same page) - so this is drawing,
//! which the desktop and the console ports each do with their own vertices.
//!
//! # What this draws, and what is chosen
//!
//! The original arms span records one at a time and propagates the bump from
//! each into its neighbours. Because every neighbour link is distance-exact to
//! 0.01 units on all 24 circuit files (`oag-vex`'s `quake_ground_truth.rs`),
//! that machine is one bump at one distance drawn into every span it overlaps,
//! and this draws exactly that: [`Ripple`] places each span at a distance round
//! the course once, at load, and every frame displaces whichever spans the bump
//! overlaps. **Chosen, not measured**: the original's update order can leave a
//! span a frame ahead of or behind its neighbours (a 4.5-unit step at 270 units
//! a second); this draws none of that, and whether the original shows it is
//! unmeasured.

use std::ops::Range;

use oag_vex::quake::Span;
use oag_weapons::projectile::quake::{LAUNCH_LEAD, amplitude, half_width};

use oag_mesh::mesh::{BatchPlacement, GpuVertex};

/// The raised-cosine profile: how far a vertex `offset` units from the bump's
/// centre rises.
#[must_use]
pub fn height(offset: f32, amplitude: f32, half_width: f32) -> f32 {
    if half_width <= 0.0 || offset.abs() >= half_width {
        return 0.0;
    }
    amplitude * 0.5 * (1.0 + (std::f32::consts::PI * offset / half_width).cos())
}

/// One frame's bump.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wave {
    /// Where its centre is, in the course's own distance.
    pub centre: f32,
    /// [`amplitude`] this frame.
    pub amplitude: f32,
    /// [`half_width`] this frame.
    pub half_width: f32,
    /// The AiTrack path whose spans this bump leaves alone: the route beside the only front of
    /// a wave at a fork.
    pub barred: Option<u16>,
}

impl Wave {
    /// The bump of a wave `age` seconds old whose travelling point is at
    /// `progress` along the course, moving in `direction` (`1.0` or `-1.0`).
    ///
    /// `progress` is the simulation's own wave position, which starts at the
    /// firing craft; the bump sits [`LAUNCH_LEAD`] ahead of it, as the
    /// original's launch span does. **The profile is evaluated one tick late on
    /// purpose**: both of the original's helpers are handed `age + dt` after
    /// `age` has already been advanced.
    #[must_use]
    pub fn at(progress: f32, direction: f32, age: f32) -> Self {
        let lagged = age + 1.0 / 60.0;
        Self {
            centre: progress + direction * LAUNCH_LEAD,
            amplitude: amplitude(lagged),
            half_width: half_width(lagged),
            barred: None,
        }
    }
}

/// The bump of the wave in flight as the race stands now, `None` with none: [`Wave::at`] of
/// the simulation's wave, with the route beside a lone front at a fork barred. A port draws
/// at this; the desktop blends between two ticks of it.
#[must_use]
pub fn wave_now(core: &crate::SimRace) -> Option<Wave> {
    let wave = core.sim.world.quake?;
    Some(Wave {
        barred: core.sim.quake_barred_route(&wave),
        ..Wave::at(wave.progress, wave.direction, wave.age)
    })
}

/// One vertex the ripple moves.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Movable {
    /// Index into the model's vertices.
    index: u32,
    /// Course units from its owner's origin, signed: a span's distance runs
    /// through the course's own mapping, not linearly in its parameter.
    along: f32,
    /// World-space direction it rises along, unnormalised, as the original's
    /// `-lerp(A, B, p)` is.
    up: [f32; 3],
}

/// One span's claim on a batch: where it puts the batch's vertices along the
/// course, and which of them it moves.
#[derive(Debug, Clone, PartialEq)]
struct Owner {
    /// The span's AiTrack path.
    path: i16,
    origin: f32,
    /// The nearest and farthest movable vertex from `origin`.
    reach: (f32, f32),
    /// Its vertices in [`Ripple::movable`], sorted by vertex index.
    movable: Range<usize>,
}

/// One GE batch the ripple moves, and every span that moves it.
///
/// **Usually one span, but not always, and the difference is visible.** Where
/// paths meet, one batch belongs to two or three span records - six such pairs
/// on `16_Track` - and the original adds their displacements on the same
/// vertices: measured live on PPSSPP, every vertex matches the *sum* over its
/// owners to the short. So owners are summed here, never picked between.
#[derive(Debug, Clone, PartialEq)]
struct PlacedBatch {
    /// The batch's vertices in the model.
    vertices: Range<u32>,
    owners: Vec<Owner>,
}

/// The road batches of one model, placed on the course, and which of them the
/// last frame displaced.
#[derive(Debug, Clone, PartialEq)]
pub struct Ripple {
    /// Sorted by their vertex range, so a vertex finds its batch by search.
    batches: Vec<PlacedBatch>,
    /// Every owner's vertices in one list: a list apiece costs a console's heap up to half
    /// as much again, in rounding and holes.
    movable: Vec<Movable>,
    /// The course's full length, for wrapping.
    ring: f32,
    /// Indices into `batches` last written displaced.
    shown: Vec<usize>,
    /// The bump last written.
    wave: Option<Wave>,
}

/// What [`Ripple::build`] found, for a load report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Built {
    /// Spans whose batch is in this model and which the course could place.
    pub placed: usize,
    /// Spans whose batch is in this model but which had no place on the course.
    pub unplaced: usize,
    /// Vertices the ripple can move, counted once per owning span.
    pub vertices: usize,
}

impl Ripple {
    /// Places every span whose batch is in the model `placements` describes.
    ///
    /// `place(i, p)` gives the course distance of span `i`'s parameter `p`, or
    /// `None` for a span with no place; spans of another model are skipped
    /// without asking. `ring` is the course's length.
    #[must_use]
    pub fn build(
        spans: &[Span],
        placements: &[BatchPlacement],
        ring: f32,
        place: impl Fn(usize, f32) -> Option<f32>,
    ) -> (Self, Built) {
        let mut built = Built::default();
        let mut batches: Vec<PlacedBatch> = Vec::new();
        let room = spans
            .iter()
            .filter_map(|span| {
                let batch = placements.iter().find(|p| p.header == span.batch)?;
                Some(span_vertices(span, batch).count())
            })
            .sum();
        let mut movable: Vec<Movable> = Vec::with_capacity(room);
        for (i, span) in spans.iter().enumerate() {
            let Some(batch) = placements.iter().find(|p| p.header == span.batch) else {
                continue;
            };
            let Some(origin) = place(i, 0.0) else {
                built.unplaced += 1;
                continue;
            };
            let wrap = |d: f32| {
                if ring > 0.0 {
                    (d - origin + ring * 0.5).rem_euclid(ring) - ring * 0.5
                } else {
                    d - origin
                }
            };
            let first = movable.len();
            movable.extend(span_vertices(span, batch).filter_map(|(index, p)| {
                Some(Movable {
                    index,
                    along: wrap(place(i, p)?),
                    up: rotate(&batch.to_world, lerp_negated(span, p)),
                })
            }));
            let found = &movable[first..];
            if found.is_empty() {
                continue;
            }
            let reach = found.iter().fold((f32::MAX, f32::MIN), |(lo, hi), m| {
                (lo.min(m.along), hi.max(m.along))
            });
            built.placed += 1;
            built.vertices += found.len();
            let owner = Owner {
                path: span.path,
                origin,
                reach,
                movable: first..movable.len(),
            };
            match batches.iter_mut().find(|b| b.vertices == batch.vertices) {
                Some(shared) => shared.owners.push(owner),
                None => batches.push(PlacedBatch {
                    vertices: batch.vertices.clone(),
                    owners: vec![owner],
                }),
            }
        }
        batches.sort_by_key(|b| b.vertices.start);
        let ripple = Self {
            batches,
            movable,
            ring,
            shown: Vec::new(),
            wave: None,
        };
        (ripple, built)
    }

    /// How many batches this model's ripple can move.
    #[must_use]
    pub fn len(&self) -> usize {
        self.batches.len()
    }

    /// Whether it can move none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.batches.is_empty()
    }

    /// Signed course distance from `centre` to `at`, wrapped into half a lap
    /// either way.
    fn offset(&self, at: f32, centre: f32) -> f32 {
        if self.ring > 0.0 {
            (at - centre + self.ring * 0.5).rem_euclid(self.ring) - self.ring * 0.5
        } else {
            at - centre
        }
    }

    /// Whether any movable vertex of `owner` is inside the bump.
    fn overlaps(&self, owner: &Owner, wave: &Wave) -> bool {
        let near = self.offset(owner.origin + owner.reach.0, wave.centre);
        let far = near + (owner.reach.1 - owner.reach.0);
        let barred = wave
            .barred
            .is_some_and(|path| i32::from(path) == i32::from(owner.path));
        !barred && wave.amplitude > 0.0 && far > -wave.half_width && near < wave.half_width
    }

    /// The displacement of `movable` under `wave`.
    fn lift(&self, origin: f32, movable: &Movable, wave: &Wave) -> [f32; 3] {
        let h = height(
            self.offset(origin + movable.along, wave.centre),
            wave.amplitude,
            wave.half_width,
        );
        [movable.up[0] * h, movable.up[1] * h, movable.up[2] * h]
    }

    /// Moves to `wave` - `None` once the Quake is gone - and hands `rewrite` every vertex
    /// range whose picture changed, with what to add to its authored positions: one entry
    /// per vertex and owning span, to be added in turn, none for a range settling back.
    ///
    /// A batch displaced last frame and clear of the bump now is handed over empty, which is
    /// how the road settles back exactly: the original cancels its own previous write bit for
    /// bit, so the authored position is the only place a vertex ever returns to.
    pub fn move_to(
        &mut self,
        wave: Option<Wave>,
        mut rewrite: impl FnMut(Range<u32>, &[(u32, [f32; 3])]),
    ) {
        let now: Vec<usize> = match &wave {
            Some(w) => (0..self.batches.len())
                .filter(|&i| self.batches[i].owners.iter().any(|o| self.overlaps(o, w)))
                .collect(),
            None => Vec::new(),
        };
        self.wave = wave;
        let mut dirty: Vec<usize> = self.shown.iter().chain(&now).copied().collect();
        dirty.sort_unstable();
        dirty.dedup();
        let mut lifts = Vec::new();
        for i in dirty {
            let batch = &self.batches[i];
            lifts.clear();
            if let Some(w) = wave.as_ref().filter(|_| now.binary_search(&i).is_ok()) {
                for owner in batch.owners.iter().filter(|o| self.overlaps(o, w)) {
                    lifts.extend(
                        self.movable[owner.movable.clone()]
                            .iter()
                            .map(|m| (m.index, self.lift(owner.origin, m, w))),
                    );
                }
            }
            rewrite(batch.vertices.clone(), &lifts);
        }
        self.shown = now;
    }

    /// [`Self::move_to`] over a model's vertices: each changed range is rebuilt in `scratch`
    /// from `base` and handed to `upload`. `scratch` is refilled per range and owned by the
    /// caller.
    pub fn update(
        &mut self,
        wave: Option<Wave>,
        base: &[GpuVertex],
        scratch: &mut Vec<GpuVertex>,
        mut upload: impl FnMut(u32, &[GpuVertex]),
    ) {
        self.move_to(wave, |vertices, lifts| {
            let Some(authored) = base.get(vertices.start as usize..vertices.end as usize) else {
                return;
            };
            scratch.clear();
            scratch.extend_from_slice(authored);
            for &(index, lift) in lifts {
                let v = &mut scratch[(index - vertices.start) as usize];
                for (axis, by) in v.position.iter_mut().zip(lift) {
                    *axis += by;
                }
            }
            upload(vertices.start, scratch);
        });
    }

    /// Adds this frame's displacement to `vertex`, the model's vertex `index`,
    /// for a caller that rewrites vertices of its own after [`Self::update`]:
    /// a weapon pad's tint rebuilds its whole node from the authored vertices
    /// every frame, and would otherwise flatten a pad the bump is passing
    /// over.
    pub fn displace(&self, index: u32, vertex: &mut GpuVertex) {
        let Some(wave) = &self.wave else {
            return;
        };
        let at = self.batches.partition_point(|b| b.vertices.end <= index);
        let Some(batch) = self.batches.get(at).filter(|b| b.vertices.contains(&index)) else {
            return;
        };
        for owner in batch.owners.iter().filter(|o| self.overlaps(o, wave)) {
            let movable = &self.movable[owner.movable.clone()];
            if let Ok(k) = movable.binary_search_by_key(&index, |m| m.index) {
                let lift = self.lift(owner.origin, &movable[k], wave);
                for (axis, by) in vertex.position.iter_mut().zip(lift) {
                    *axis += by;
                }
            }
        }
    }
}

/// The vertices of `batch` that `span` can move, each with its parameter along the span.
pub(crate) fn span_vertices<'a>(
    span: &'a Span,
    batch: &'a BatchPlacement,
) -> impl Iterator<Item = (u32, f32)> + 'a {
    span.parameters.iter().enumerate().filter_map(|(k, p)| {
        let index = batch.vertices.start + u32::try_from(k).ok()?;
        (index < batch.vertices.end).then_some((index, (*p)?))
    })
}

/// `-lerp(down_start, down_end, p)`: the span's up axis at parameter `p`, in
/// the batch's own space.
fn lerp_negated(span: &Span, p: f32) -> [f32; 3] {
    let a = span.down_start;
    let b = span.down_end;
    [
        -(a[0] + (b[0] - a[0]) * p),
        -(a[1] + (b[1] - a[1]) * p),
        -(a[2] + (b[2] - a[2]) * p),
    ]
}

/// A direction through `matrix`'s linear part - row-major, translation in row
/// 3, row vectors, as every `.vex` matrix is (see `vex::transform_point`).
fn rotate(matrix: &[f32; 16], v: [f32; 3]) -> [f32; 3] {
    [
        v[0] * matrix[0] + v[1] * matrix[4] + v[2] * matrix[8],
        v[0] * matrix[1] + v[1] * matrix[5] + v[2] * matrix[9],
        v[0] * matrix[2] + v[1] * matrix[6] + v[2] * matrix[10],
    ]
}

#[cfg(test)]
mod tests;
