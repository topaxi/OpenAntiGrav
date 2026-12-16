//! The wake of 2048's own craft: two streams of hot air off the nozzles that bend the picture
//! behind them, Wipeout 2048's `TurbulenceTrail`.
//!
//! A craft of 2048's own roster lays no exhaust ribbon; it lays these. Each stream is a strip of
//! points 1/60 s apart, a second long, that faces the eye. The strip redraws the scene it covers
//! from the stream's own centre line, darkened towards blue, with a white glow that is gone in a
//! third of a second. The law is `docs/ghidra/functions/vita-2048-eu-v104/exhaust.md`, "The
//! turbulence trail".
//!
//! The original moves its points once a 30 Hz update. A point's motion and fade here are the
//! closed form of those updates at its real age, so the wake moves on every drawn frame.

pub mod pipeline;

use super::ribbon::{TrailHead, aged};
use oag_core::Rng;
use oag_core::math::Vec3;

/// Points in a stream: 61 drawn and the one the last takes its direction from.
pub const POINTS: usize = 62;
/// Streams a craft lays.
pub const STREAMS: usize = 2;
/// Vertices one stream can hold: three a point, with the extra point a frame between ticks adds.
pub const MAX_STREAM_VERTICES: usize = POINTS * 3;

/// Where a stream is laid, in the craft's scaled rows: behind, above and to either side.
const BEHIND: f32 = 4.5;
const ABOVE: f32 = 0.5;
const ASIDE: f32 = 0.8;
/// What a craft's speed (km/h) is worth in half width, and the width's bounds.
const WIDTH_PER_KMH: f32 = 0.01;
const WIDTH: (f32, f32) = (0.2, 0.8);
/// Below this half width a point's strength is drawn at random.
const STEADY_WIDTH: f32 = 0.5;
/// Units an update a point drifts back at full throttle, and up at no width at all.
const DRIFT: f32 = 0.1;
const RISE: f32 = 0.02;
/// What each update adds to a point's rise.
const LIFT: f32 = 0.001;
/// The most a point drifts sideways an update, along the world's X.
const JITTER: f32 = 0.01;
/// The brightest a point is born, and what each update leaves of it.
const GLOW: f32 = 2.0;
const GLOW_KEPT: f32 = 0.8;
/// The last drawn age, in ticks.
const LAST: f32 = 60.0;
/// The strip's width over its first points: a fifth, then this much more a point.
const FLARE: (f32, f32) = (0.2, 0.04);
/// How strongly the first points are drawn: the nozzle's own are not.
const START: [f32; 8] = [0.0, 0.0, 0.1, 0.2, 0.4, 0.6, 0.8, 1.0];

/// One vertex of a strip.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct WakeVertex {
    pub position: [f32; 3],
    /// The stream's centre line here, which the bent picture is read from.
    pub centre: [f32; 3],
    /// What multiplies the picture, and how much of the strip is drawn.
    pub colour: [f32; 4],
    /// The added glow and its strength.
    pub glow: [f32; 2],
}

/// The random draws of one update, each in `[0, 1)`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Draws {
    glow: f32,
    strength: f32,
    jitter: f32,
}

impl Draws {
    fn new(rng: &mut Rng) -> Self {
        Self {
            glow: rng.next_f32(),
            strength: rng.next_f32(),
            jitter: rng.next_f32(),
        }
    }

    fn halfway(self, to: Self) -> Self {
        let mid = |a: f32, b: f32| (a + b) * 0.5;
        Self {
            glow: mid(self.glow, to.glow),
            strength: mid(self.strength, to.strength),
            jitter: mid(self.jitter, to.jitter),
        }
    }
}

/// One point as it was born.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Point {
    position: Vec3,
    /// Units an update.
    velocity: Vec3,
    glow: f32,
    half_width: f32,
    strength: f32,
}

impl Point {
    /// Where the point is `age` ticks after it was born.
    fn at(&self, age: f32) -> Vec3 {
        let updates = age * 0.5;
        let lift = LIFT * 0.5 * updates * (updates - 1.0).max(0.0);
        self.position + self.velocity * updates + Vec3::Y * lift
    }

    fn lerp(a: Self, b: Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            position: a.position.lerp(b.position, t),
            velocity: a.velocity.lerp(b.velocity, t),
            glow: mix(a.glow, b.glow),
            half_width: mix(a.half_width, b.half_width),
            strength: mix(a.strength, b.strength),
        }
    }
}

/// The craft a tick's points are laid from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Craft {
    pub position: Vec3,
    /// The craft's axes carrying its scale, as the original's node holds them.
    pub right: Vec3,
    pub up: Vec3,
    pub forward: Vec3,
    pub speed_kmh: f32,
    /// How far the throttle is open, `0..=1`.
    pub throttle: f32,
    /// The craft is wrecked: the streams age out with nothing added.
    pub gone: bool,
}

/// One craft's two streams.
#[derive(Debug, Clone, PartialEq)]
pub struct Wake {
    streams: [[Point; POINTS]; STREAMS],
    dropped: [Option<Point>; STREAMS],
    /// Where the next point goes; the newest is the one before it.
    write: usize,
    /// Ticks since the streams were last empty. An empty stream is all its points in one place,
    /// and they set off from it together.
    since: Option<u32>,
    rng: Rng,
    /// The draws of the update being shown and of the next one: the tick between two updates
    /// lays their mean, as the original's midpoint does.
    draws: [[Draws; 2]; STREAMS],
    between: bool,
}

impl Wake {
    #[must_use]
    pub fn new(mut rng: Rng) -> Self {
        let draws = std::array::from_fn(|_| [Draws::new(&mut rng), Draws::new(&mut rng)]);
        Self {
            streams: [[Point::default(); POINTS]; STREAMS],
            dropped: [None; STREAMS],
            write: 0,
            since: None,
            rng,
            draws,
            between: false,
        }
    }

    /// Forgets the points: on the grid, where the original collapses the streams every update, and
    /// for a craft put back, which would draw a wake across the gap.
    pub fn clear(&mut self) {
        self.since = None;
    }

    /// Lays this tick's point on each stream.
    pub fn push(&mut self, craft: &Craft) {
        let half_width = (craft.speed_kmh * WIDTH_PER_KMH).clamp(WIDTH.0, WIDTH.1);
        let nozzle = craft.position - craft.forward * (BEHIND + craft.throttle) + craft.up * ABOVE;
        for (stream, side) in [1.0, -1.0].into_iter().enumerate() {
            let [now, next] = self.draws[stream];
            let draws = if self.between { now.halfway(next) } else { now };
            let velocity = craft.forward * (-DRIFT * craft.throttle)
                + Vec3::X * ((draws.jitter * 2.0 - 1.0) * JITTER)
                + Vec3::Y * (RISE * (1.0 - half_width));
            let point = Point {
                position: nozzle + craft.right * (ASIDE * side),
                velocity,
                glow: draws.glow * GLOW,
                half_width: if craft.gone { 0.0 } else { half_width },
                strength: match half_width {
                    _ if craft.gone => 0.0,
                    width if width < STEADY_WIDTH => draws.strength,
                    _ => 1.0,
                },
            };
            if self.since.is_none() {
                self.streams[stream] = [point; POINTS];
            }
            self.dropped[stream] = Some(self.streams[stream][self.write]);
            self.streams[stream][self.write] = point;
            if self.between {
                self.draws[stream] = [next, Draws::new(&mut self.rng)];
            }
        }
        self.between = !self.between;
        self.since = Some(self.since.map_or(0, |since| since.saturating_add(1)));
        self.write = (self.write + 1) % POINTS;
    }

    /// Appends each stream's strip for a camera at `eye`, `alpha` of the way from the tick before
    /// to this one, and returns how many points each strip holds: three vertices a point, one
    /// edge, the centre, the other edge.
    pub fn extend_vertices(
        &self,
        out: &mut Vec<WakeVertex>,
        eye: Vec3,
        alpha: f32,
    ) -> [usize; STREAMS] {
        let Some(since) = self.since else {
            return [0; STREAMS];
        };
        let moved = (since as f32 - 1.0 + alpha).max(0.0);
        std::array::from_fn(|stream| self.extend_stream(out, stream, eye, alpha, moved))
    }

    fn extend_stream(
        &self,
        out: &mut Vec<WakeVertex>,
        stream: usize,
        eye: Vec3,
        alpha: f32,
        moved: f32,
    ) -> usize {
        let newest_first: [Point; POINTS] =
            std::array::from_fn(|k| self.streams[stream][(self.write + POINTS - 1 - k) % POINTS]);
        // The newest point keeps its own place: it is not drawn, only aged from.
        let head = TrailHead {
            position: newest_first[0].position,
            alpha,
        };
        let mut points = [(Point::default(), 0.0); POINTS + 1];
        let count = aged(
            &newest_first,
            self.dropped[stream],
            Some(head),
            |point, _| point,
            Point::lerp,
            &mut points,
        );
        let points = &points[..count];
        for pair in points.windows(2) {
            let ((point, age), (next, next_age)) = (pair[0], pair[1]);
            let centre = point.at(age.min(moved));
            let across = (next.at(next_age.min(moved)) - centre)
                .cross(centre - eye)
                .normalize_or_zero();
            let flare = (FLARE.0 + FLARE.1 * age).min(1.0);
            let side = across * (point.half_width * flare);
            let spent = (age / LAST).min(1.0);
            let strength = point.strength * flare * (1.0 - spent * spent * spent) * start_at(age);
            let glow = point.glow * GLOW_KEPT.powf(age * 0.5);
            let vertex = |position: Vec3, colour, glow| WakeVertex {
                position: position.to_array(),
                centre: centre.to_array(),
                colour,
                glow,
            };
            let edge = [1.0, 1.0, 1.0, 0.0];
            out.extend_from_slice(&[
                vertex(centre - side, edge, [0.0, 0.0]),
                vertex(centre, [0.5, 0.5, 1.0, strength], [glow, strength]),
                vertex(centre + side, edge, [0.0, 0.0]),
            ]);
        }
        count - 1
    }
}

/// [`START`] at a fractional age.
fn start_at(age: f32) -> f32 {
    let k = age.max(0.0) as usize;
    let at = |k: usize| START.get(k).copied().unwrap_or(1.0);
    at(k) + (at(k + 1) - at(k)) * age.fract()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A craft at `position` heading along `+Z` with HD's and 2048's `0.75` in its rows.
    fn craft(position: Vec3, speed_kmh: f32, throttle: f32) -> Craft {
        Craft {
            position,
            right: Vec3::X * 0.75,
            up: Vec3::Y * 0.75,
            forward: Vec3::Z * 0.75,
            speed_kmh,
            throttle,
            gone: false,
        }
    }

    fn strip(wake: &Wake, eye: Vec3, alpha: f32) -> Vec<WakeVertex> {
        let mut out = Vec::new();
        let [points, _] = wake.extend_vertices(&mut out, eye, alpha);
        out.truncate(points * 3);
        out
    }

    /// A craft at 300 km/h: the stream starts 4.5 and the throttle behind it in the craft's own
    /// scaled rows, 0.8 to the side, and lasts a second.
    #[test]
    fn the_wake_is_laid_behind_the_nozzles_for_a_second() {
        let mut wake = Wake::new(Rng::new(1));
        let step = Vec3::Z * (300.0 / 3.6 / 60.0);
        for tick in 0..120 {
            wake.push(&craft(step * tick as f32, 300.0, 1.0));
        }
        let strip = strip(&wake, Vec3::new(0.0, 4.0, 0.0), 1.0);
        assert_eq!(strip.len(), (POINTS - 1) * 3);
        let newest = Vec3::from(strip[1].centre) - step * 119.0;
        let laid = Vec3::new(0.6, 0.375, -5.5 * 0.75);
        assert!((newest - laid).length() < 1e-3, "{newest:?}");
        // The nozzle's own two points are not drawn, the strip is whole at its eighth, and the
        // last is spent.
        let strength = |k: usize| strip[k * 3 + 1].colour[3];
        assert_eq!((strength(0), strength(1)), (0.0, 0.0));
        assert!((strength(30) - 0.875).abs() < 1e-3, "{}", strength(30));
        assert_eq!(strength(60), 0.0);
        // It darkens the picture towards blue on the centre line and leaves it alone at the edges.
        assert_eq!(strip[30 * 3].colour, [1.0, 1.0, 1.0, 0.0]);
        assert_eq!(strip[30 * 3 + 1].colour[..3], [0.5, 0.5, 1.0]);
        // Full width from the twentieth point, at the speed's ceiling of 0.8.
        let half = |k: usize| {
            (Vec3::from(strip[k * 3].position) - Vec3::from(strip[k * 3].centre)).length()
        };
        assert!((half(0) - 0.16).abs() < 1e-3 && (half(20) - 0.8).abs() < 1e-3);
    }

    /// At rest the points rise in a column, half a unit and more in a second, and the glow is
    /// gone long before the bend is.
    #[test]
    fn a_craft_at_rest_sends_the_wake_up() {
        let mut wake = Wake::new(Rng::new(1));
        for _ in 0..120 {
            wake.push(&craft(Vec3::ZERO, 0.0, 0.0));
        }
        let strip = strip(&wake, Vec3::new(0.0, 2.0, -8.0), 1.0);
        let rise = |k: usize| strip[k * 3 + 1].centre[1] - 0.375;
        // 0.016 an update and 0.001 more each: 0.915 after thirty.
        assert!((rise(60) - 0.915).abs() < 1e-3, "{}", rise(60));
        let glow = |k: usize| strip[k * 3 + 1].glow[0];
        assert!((0..4).any(|k| glow(k) > 0.2));
        assert!(glow(40) < GLOW * GLOW_KEPT.powi(20) * 1.001);
    }

    /// The strip drawn just after a tick continues the one drawn at that tick.
    #[test]
    fn the_wake_moves_between_ticks_without_a_jump() {
        let mut wake = Wake::new(Rng::new(1));
        let step = Vec3::Z * 1.4;
        for tick in 0..100 {
            wake.push(&craft(step * tick as f32, 300.0, 1.0));
        }
        let eye = Vec3::new(0.0, 4.0, 100.0);
        let before = strip(&wake, eye, 1.0);
        wake.push(&craft(step * 100.0, 300.0, 1.0));
        let after = strip(&wake, eye, 1e-4);
        for k in 1..POINTS - 2 {
            let (a, b) = (before[k * 3 + 1], after[(k + 1) * 3 + 1]);
            let moved = (Vec3::from(a.centre) - Vec3::from(b.centre)).length();
            assert!(moved < 1e-2, "point {k} jumped {moved}");
            assert!((a.colour[3] - b.colour[3]).abs() < 1e-2, "point {k}");
        }
    }

    /// An emptied stream is one point, and what was in it sets off together.
    #[test]
    fn an_emptied_wake_starts_from_one_point() {
        let mut wake = Wake::new(Rng::new(1));
        for _ in 0..80 {
            wake.push(&craft(Vec3::ZERO, 0.0, 0.0));
        }
        wake.clear();
        assert!(strip(&wake, Vec3::Y, 1.0).is_empty());
        let mut rise = [0.0; 2];
        for rise in &mut rise {
            wake.push(&craft(Vec3::ZERO, 0.0, 0.0));
            let strip = strip(&wake, Vec3::new(0.0, 2.0, -8.0), 1.0);
            *rise = strip[60 * 3 + 1].centre[1] - 0.375;
        }
        assert_eq!(rise[0], 0.0);
        assert!((rise[1] - 0.008).abs() < 1e-4, "{}", rise[1]);
    }

    /// A wrecked craft adds nothing: in a second its streams are gone.
    #[test]
    fn a_wreck_lets_the_wake_age_out() {
        let mut wake = Wake::new(Rng::new(1));
        let mut at = craft(Vec3::ZERO, 300.0, 1.0);
        for _ in 0..80 {
            wake.push(&at);
        }
        at.gone = true;
        for _ in 0..POINTS {
            wake.push(&at);
        }
        let strip = strip(&wake, Vec3::Y, 1.0);
        assert!(strip.iter().all(|vertex| vertex.colour[3] == 0.0));
    }
}
