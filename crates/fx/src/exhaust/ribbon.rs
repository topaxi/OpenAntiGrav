//! The engine trails drawn between two ticks: a ring read at fractional ages.
//!
//! A trail records one sample a tick, newest first, and draws sample `k` at age
//! `k`: its stretch, taper, fade and texture coordinate are functions of that
//! age. Between two ticks a frame shows the state `1 - alpha` of a tick before
//! the newest, so the nozzle is drawn where the hull is ([`TrailHead`]) at age
//! 0, and every older sample `k` at age `k - 1 + alpha`. At `alpha = 1` that is
//! age `k` exactly, the ring as recorded; at `alpha` just above 0 the ring has
//! shifted one place and reads the same ages as the frame drawn just before
//! the tick, so the ribbon is continuous across the tick.
//!
//! The ring's oldest sample then sits at age `n - 2 + alpha`, short of the
//! tail's `n - 1`, so a frame between ticks adds one point: the sample that
//! fell off the ring at the last push, met at the tail's age by a lerp. The
//! ring itself, and with it every query of it (the HD trail-hit test reads
//! `Tube::nearest`), is unchanged. The extra segment is why the vertex budgets,
//! [`super::TRAIL_MAX_VERTICES_PER_CRAFT`] (the ribbon at its longest) and
//! [`super::hd::MAX_VERTICES_PER_CRAFT`], count one segment more than the ring
//! holds.

use oag_core::math::Vec3;

use super::{
    Exhaust, LAYER_COLOUR, LAYER_SCROLL_U, LAYER_SCROLL_V, LAYER_TEX_SCALE_U, LAYER_WIDTH, LAYERS,
    PS2_FIRST_LAYER, PS2_GS_COLOUR_SCALE, SCROLL_U_GAIN, SUBSTEP_DT, TEXCOORD_U16_GAIN,
    TRAIL_CAPACITY, TRAIL_FADE_STEP, TRAIL_FINS, TRAIL_SAMPLES, TRAIL_WIDTH_BASE, TRAIL_WIDTH_GAIN,
    TrailLaw, TrailVertex, rib_vertex, trail_fade_at, trail_stencil, trail_stretch_at,
    trail_taper_at,
};

/// Where a frame drawn between two ticks puts a trail's nozzle, and how far
/// between the ticks it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrailHead {
    /// The nozzle as this draw places the hull.
    pub position: Vec3,
    /// `1.0` at the tick (the ring drawn as recorded, only the head moved),
    /// below it between two ticks whose second pushed a sample.
    pub alpha: f32,
}

/// The ring's points at their ages, newest first, into `out`; returns how many.
///
/// `samples` is the ring newest first, `dropped` the sample the last push
/// pushed off it (`None` while there is none), `head` the drawn nozzle (`None`
/// draws the ring as recorded). `with_position` puts a position on a sample,
/// `lerp` blends two. `out` holds at least `samples.len() + 1`.
pub(crate) fn aged<T: Copy>(
    samples: &[T],
    dropped: Option<T>,
    head: Option<TrailHead>,
    with_position: impl Fn(T, Vec3) -> T,
    lerp: impl Fn(T, T, f32) -> T,
    out: &mut [(T, f32)],
) -> usize {
    let n = samples.len();
    for (k, sample) in samples.iter().enumerate() {
        out[k] = (*sample, k as f32);
    }
    let Some(head) = head else {
        return n;
    };
    if n == 0 {
        return 0;
    }
    out[0].0 = with_position(samples[0], head.position);
    if head.alpha >= 1.0 {
        return n;
    }
    for (k, point) in out.iter_mut().enumerate().take(n).skip(1) {
        point.1 = (k - 1) as f32 + head.alpha;
    }
    match dropped {
        Some(dropped) => {
            out[n] = (
                lerp(samples[n - 1], dropped, 1.0 - head.alpha),
                (n - 1) as f32,
            );
            n + 1
        }
        None => n,
    }
}

/// A PSP ribbon point: where it was laid down and the exhaust direction then.
type RibbonPoint = (Vec3, Vec3);

/// The tube's cross section at one point of one layer, [`Ribbon::rings`]. Two rings that
/// follow each other are a segment.
#[derive(Debug, Clone, Copy)]
pub struct TrailRing {
    /// The rim in `Trail_DrawRibbon`'s own order; the last entry is the first again, at the
    /// texture's other end.
    pub rim: [Vec3; TRAIL_FINS + 1],
    pub colour: [f32; 3],
    /// The texture coordinate along the ribbon, and the one around it at each rim entry.
    pub u: f32,
    pub v: [f32; TRAIL_FINS + 1],
    /// The glow mask of the segment that starts here, constant over it.
    pub glow: f32,
}

/// A trail as one frame draws it, [`Exhaust::ribbon`]: its layers' rings, for a renderer with
/// a vertex of its own that shares them between segments.
#[derive(Debug)]
pub struct Ribbon {
    points: [Shaped; TRAIL_CAPACITY + 1],
    count: usize,
    sides: [Vec3; TRAIL_FINS + 1],
    first_layer: usize,
    ramps: [f32; LAYERS],
    width_scale: f32,
    /// The texture's place in each layer.
    scroll: [[f32; 2]; LAYERS],
}

impl Default for Ribbon {
    /// One with no points, for [`Exhaust::ribbon_into`].
    fn default() -> Self {
        Self {
            points: [Shaped::default(); TRAIL_CAPACITY + 1],
            count: 0,
            sides: [Vec3::ZERO; TRAIL_FINS + 1],
            first_layer: 0,
            ramps: [0.0; LAYERS],
            width_scale: 0.0,
            scroll: [[0.0; 2]; LAYERS],
        }
    }
}

impl Ribbon {
    /// The layers this ribbon draws, in their order.
    pub fn layers(&self) -> std::ops::Range<usize> {
        self.first_layer..LAYERS
    }

    /// One layer's rings, newest point first.
    pub fn rings(&self, layer: usize) -> impl ExactSizeIterator<Item = TrailRing> + '_ {
        let ramp = self.ramps[layer];
        let base_width = LAYER_WIDTH[layer] * self.width_scale;
        let colour = LAYER_COLOUR[layer];
        // The texture scale and scroll are baked into the texcoords rather
        // than set as pipeline state, because all three layers share one
        // draw. `sceGuTexScale(su, 1.0)` plus `sceGuTexOffset(u, v)` is the
        // same thing: tile `su` times along the ribbon, shifted. The bake
        // steps `u` by `TRAIL_FADE_STEP` per sample, not by `1/(n-1)`.
        let su = LAYER_TEX_SCALE_U[layer];
        let [ou, ov] = self.scroll[layer];
        let v = std::array::from_fn(|fin| fin as f32 * 0.25 * TEXCOORD_U16_GAIN + ov);
        self.points[..self.count].iter().map(move |point| {
            let width = base_width * point.taper;
            let fade = ramp * point.fade;
            TrailRing {
                rim: self.sides.map(|side| point.position + side * width),
                colour: [colour[0] * fade, colour[1] * fade, colour[2] * fade],
                u: point.age * TRAIL_FADE_STEP * TEXCOORD_U16_GAIN * su + ou,
                v,
                glow: point.glow,
            }
        })
    }
}

/// What a point's age gives it, the same in every layer.
#[derive(Debug, Clone, Copy, Default)]
struct Shaped {
    position: Vec3,
    age: f32,
    taper: f32,
    fade: f32,
    glow: f32,
}

impl Exhaust {
    /// [`Self::trail_vertices`], appended to a list the caller owns.
    ///
    /// The form the renderer uses, because a fixed 648 vertices per craft
    /// returned by value is a 36 KiB allocation per craft per frame - eight of
    /// them on a full grid, and none of them living past the upload. See
    /// `race::Scene::scratch`.
    ///
    /// `head`, when given, is the nozzle where a frame drawn between two ticks
    /// puts it, and every older sample is drawn at its fractional age (the
    /// module doc), so the whole ribbon moves on every frame. `None` draws the
    /// samples as recorded.
    pub fn extend_trail_vertices(
        &self,
        out: &mut Vec<TrailVertex>,
        head: Option<TrailHead>,
        right: Vec3,
        up: Vec3,
        law: TrailLaw,
    ) {
        let Some(ribbon) = self.ribbon(head, right, up, law) else {
            return;
        };
        out.reserve(self.max_vertices());
        for layer in ribbon.layers() {
            let mut rings = ribbon.rings(layer);
            let Some(mut a) = rings.next() else {
                continue;
            };
            for b in rings {
                for fin in 0..TRAIL_FINS {
                    // The glow is the segment's, so its first ring's at both ends.
                    let of = |ring: &TrailRing, at: usize| {
                        rib_vertex(ring.rim[at], ring.colour, ring.u, ring.v[at], a.glow)
                    };
                    let (a0, a1) = (of(&a, fin), of(&a, fin + 1));
                    let (b0, b1) = (of(&b, fin), of(&b, fin + 1));
                    out.extend_from_slice(&[a0, a1, b0, a1, b1, b0]);
                }
                a = b;
            }
        }
    }

    /// The ribbon of [`Self::extend_trail_vertices`], before it is cut into triangles.
    /// `None` until [`Exhaust::trail_ready`].
    #[must_use]
    pub fn ribbon(
        &self,
        head: Option<TrailHead>,
        right: Vec3,
        up: Vec3,
        law: TrailLaw,
    ) -> Option<Ribbon> {
        let mut ribbon = Ribbon::default();
        self.ribbon_into(&mut ribbon, head, right, up, law)
            .then_some(ribbon)
    }

    /// [`Self::ribbon`] over one a caller keeps, which so is not copied about: whether there
    /// is one. Without, `ribbon` stays as it was.
    #[must_use]
    pub fn ribbon_into(
        &self,
        ribbon: &mut Ribbon,
        head: Option<TrailHead>,
        right: Vec3,
        up: Vec3,
        law: TrailLaw,
    ) -> bool {
        if !self.trail_ready() {
            return false;
        }
        let (ramps, first_layer, glow_stamp) = match law {
            TrailLaw::Ramped => (self.layer_alphas(), 0, true),
            TrailLaw::Baked => ([PS2_GS_COLOUR_SCALE; LAYERS], PS2_FIRST_LAYER, false),
        };
        let mut ring = [(Vec3::ZERO, Vec3::ZERO); TRAIL_CAPACITY];
        for (slot, sample) in ring.iter_mut().zip(self.trail_samples()) {
            *slot = sample;
        }
        let mut aged_points = [((Vec3::ZERO, Vec3::ZERO), 0.0); TRAIL_CAPACITY + 1];
        let count = aged::<RibbonPoint>(
            &ring[..self.trail_cap],
            self.trail_dropped,
            head,
            |(_, back), position| (position, back),
            |(a, back_a), (b, back_b), t| (a.lerp(b, t), back_a.lerp(back_b, t)),
            &mut aged_points,
        );
        for (to, &((position, back), age)) in ribbon.points.iter_mut().zip(&aged_points[..count]) {
            *to = self.shaped(position, back, age, glow_stamp);
        }
        // Between ticks the scroll is a share of its last step back, the
        // step [`Exhaust::advance`] takes each tick at the fixed `dt`.
        let mut scroll = self.scroll;
        if let Some(head) = head.filter(|head| head.alpha < 1.0) {
            let back_by = 1.0 - head.alpha;
            for (layer, [u, v]) in scroll.iter_mut().enumerate() {
                *u = (*u - LAYER_SCROLL_U[layer] * SUBSTEP_DT * SCROLL_U_GAIN * back_by)
                    .rem_euclid(1.0);
                *v = (*v - LAYER_SCROLL_V[layer] * SUBSTEP_DT * back_by).rem_euclid(1.0);
            }
        }
        ribbon.count = count;
        // The rim, in `Trail_DrawRibbon`'s own order. The fifth entry closes
        // the tube; `v` runs 0..1 once around it in quarters.
        ribbon.sides = [up, right, -up, -right, up];
        ribbon.first_layer = first_layer;
        ribbon.ramps = ramps;
        ribbon.width_scale = self.intensity * TRAIL_WIDTH_GAIN + TRAIL_WIDTH_BASE;
        ribbon.scroll = scroll;
        true
    }

    /// The preset's laws at a point laid down at `position`, facing `back`.
    fn shaped(&self, position: Vec3, back: Vec3, age: f32, glow_stamp: bool) -> Shaped {
        // The laws read the age scaled to the preset's ten samples, so a longer ring stretches
        // them rather than running them out ([`Exhaust::shape_age`]).
        let shape = self.shape_age(age);
        // One stencil byte per segment, not interpolated across it: [`trail_stencil`], read at
        // the segment's start age so the mask slides with the ribbon between ticks (at a tick
        // the age is the segment index and the byte is the recorded one).
        let glow = if glow_stamp {
            let last = (TRAIL_SAMPLES - 2) as f32;
            let at = shape.min(last);
            let whole = at.floor();
            let low = trail_stencil(self.intensity, whole as usize);
            let high = trail_stencil(self.intensity, (whole + 1.0).min(last) as usize);
            low + (high - low) * (at - whole)
        } else {
            0.0
        };
        Shaped {
            position: position + back * trail_stretch_at(shape),
            age,
            taper: trail_taper_at(shape),
            fade: trail_fade_at(shape),
            glow,
        }
    }
}

#[cfg(test)]
mod tests;
