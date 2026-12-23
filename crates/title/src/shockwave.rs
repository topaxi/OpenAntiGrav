//! The shockwave rings a title draws: flat rings facing the camera that show the scene behind them
//! displaced (`docs/ghidra/functions/vita-2048-eu-v104/bomb-and-hit-effects.md`, "The shockwave
//! ring").

use crate::Origin;

/// What a ring is at one end of its life.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// How far the two samples of the scene are pushed toward the ring's centre, in widths of the
    /// view times the ring's nearness.
    pub dist: [f32; 2],
    /// The four circles' radii in world units, from the innermost out.
    pub radii: [f32; 4],
    pub colour: [f32; 3],
}

/// One ring's parameter block: it grows from `from` to `to` over `life`, each of the three
/// quantities along `t` to the power `1 / ease`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shockwave {
    pub from: Shape,
    pub to: Shape,
    /// Seconds from the event to the ring's first frame.
    pub delay: f32,
    pub life: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    /// The alpha between the two fades.
    pub alpha: f32,
    pub ease_radii: f32,
    pub ease_dist: f32,
    pub ease_colour: f32,
    /// What its depth is moved by, times its nearness: `-1` draws it over everything.
    pub depth_bias: f32,
}

/// What raises a ring on a title, and which. A `None` is a ring whose block the title has not had
/// read, and nothing is drawn for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shockwaves {
    /// Every Bomb blast, at the blast.
    pub bomb: &'static [Shockwave],
    /// A Plasma's hit, at the hit: every ring it raises there.
    pub plasma_hit: &'static [Shockwave],
    /// A Plasma's charge starting, riding the bolt: the first seen from outside the craft, the
    /// second from inside it.
    pub plasma_launch: [Shockwave; 2],
    /// A Quake, while its wave travels.
    pub quake: Option<QuakeRings>,
    /// Each `WO_WEAPON_ABSORB` burst as it starts, riding it.
    pub absorb: Option<Shockwave>,
    /// The player's craft coming apart at the end of a Zone or a Detonator race, riding it.
    pub craft_end: Option<Shockwave>,
    /// Where this came from.
    pub origin: Origin,
}

/// A ring every `every` seconds, `height` over a random point of the line across the road where
/// the wave is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuakeRings {
    pub ring: Shockwave,
    pub every: f32,
    pub height: f32,
}

/// How a ring looks at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    pub shape: Shape,
    pub alpha: f32,
}

impl Shockwave {
    /// The ring `elapsed` seconds after its event, `None` before its delay is over and once its
    /// life is (`Shockwave_Update`, `0x81031b48`).
    #[must_use]
    pub fn at(&self, elapsed: f32) -> Option<Moment> {
        let shown = elapsed - self.delay;
        let left = self.life - shown;
        if shown < 0.0 || left <= 0.0 {
            return None;
        }
        let t = 1.0 - left / self.life;
        let along = |ease: f32| t.powf(1.0 / ease.max(0.01));
        let (dist, radii, colour) = (
            along(self.ease_dist),
            along(self.ease_radii),
            along(self.ease_colour),
        );
        let alpha = if left < self.fade_out {
            self.alpha * left / self.fade_out
        } else if shown < self.fade_in {
            self.alpha * shown / self.fade_in
        } else {
            self.alpha
        };
        Some(Moment {
            shape: Shape {
                dist: mix(self.from.dist, self.to.dist, dist),
                radii: mix(self.from.radii, self.to.radii, radii),
                colour: mix(self.from.colour, self.to.colour, colour),
            },
            alpha,
        })
    }
}

fn mix<const N: usize>(from: [f32; N], to: [f32; N], k: f32) -> [f32; N] {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * k)
}

/// One ripple ring's parameter block: a ring that draws no colour and writes an offset into the
/// composite's distortion buffer, `strength * e^(damping dt) (wave cos(wave dt) + damping
/// sin(wave dt))` deep across its own width, `dt` the phase less how far out the pixel is
/// (`docs/ghidra/functions/ps4-omega-eu/shockwave.md`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ripple {
    /// The strength at the start and at the end.
    pub strength: [f32; 2],
    /// The four circles' radii in world units, from the innermost out, at the start and end.
    pub from: [f32; 4],
    pub to: [f32; 4],
    /// Seconds from the event to the ring's first frame.
    pub delay: f32,
    pub life: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    /// The alpha between the two fades, which scales the offset.
    pub alpha: f32,
    pub ease_radii: f32,
    pub ease_strength: f32,
    /// How far nearer than itself a surface may be and still be bent, in world units, negated.
    pub depth_bias: f32,
    /// Ripple periods over the life.
    pub frequency: f32,
    pub wave: f32,
    pub damping: f32,
}

/// What raises a ripple ring on a title, and which.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ripples {
    pub bomb: &'static [Ripple],
    /// A Plasma's hit, at the hit.
    pub plasma_hit: &'static [Ripple],
    /// A Plasma's charge starting, riding the bolt: seen from outside the craft, then inside.
    pub plasma_launch: [Ripple; 2],
    /// A Mine's explosion.
    pub mine: &'static [Ripple],
    /// A Rocket's explosion.
    pub rocket: &'static [Ripple],
    /// A Missile's explosion.
    pub missile: &'static [Ripple],
    /// A Missile glancing off a wall.
    pub missile_bounce: &'static [Ripple],
    /// Each `WO_WEAPON_ABSORB` burst as it starts, riding it.
    pub absorb: Option<Ripple>,
    /// The player's craft coming apart, riding it.
    pub craft_end: Option<Ripple>,
    /// Where this came from.
    pub origin: Origin,
}

/// How a ripple ring looks at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RippleMoment {
    pub radii: [f32; 4],
    pub strength: f32,
    pub alpha: f32,
    /// How far out the wave has run, against a radial coordinate of `0` at the innermost circle
    /// and `1` at the outermost.
    pub phase: f32,
}

/// The original's update step, which the wave's phase counts from the first frame shown.
const SHOWN_STEP: f32 = 1.0 / 60.0;

/// The gap kept between a circle's radius and the one inside it.
const RADIUS_STEP: f32 = 1.0e-4;

impl Ripple {
    /// The ring `elapsed` seconds after its event, `None` before its delay is over and once its
    /// life is (`Shockwave_Update`, `0x016d3280`).
    #[must_use]
    pub fn at(&self, elapsed: f32) -> Option<RippleMoment> {
        let shown = elapsed - self.delay;
        let left = self.life - shown;
        if shown < 0.0 || left <= 0.0 {
            return None;
        }
        let t = 1.0 - left / self.life;
        let along = |ease: f32| t.powf(1.0 / ease.max(0.01));
        let alpha = if left < self.fade_out {
            self.alpha * left / self.fade_out
        } else if shown < self.fade_in {
            self.alpha * shown / self.fade_in
        } else {
            self.alpha
        };
        let mut radii = mix(self.from, self.to, along(self.ease_radii));
        let mut inner = 0.0;
        for radius in &mut radii {
            *radius = radius.max(inner + RADIUS_STEP);
            inner = *radius;
        }
        let [from, to] = self.strength;
        Some(RippleMoment {
            radii,
            strength: from + (to - from) * along(self.ease_strength),
            alpha,
            phase: std::f32::consts::TAU * self.frequency * (shown + SHOWN_STEP) / self.life,
        })
    }
}
