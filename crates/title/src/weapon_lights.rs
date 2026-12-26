//! The vertex lights a title's weapons raise, where they are not HD's own.
//!
//! An axis ([ADR-0022]) because the answers differ in law as well as in number: 2048 and Omega
//! submit `(range, position, colour)` with a linear falloff and no exponent, over their own
//! ranges, colours and lives (`docs/ghidra/functions/vita-2048-eu-v104/weapon-lights.md`).
//! HD's records carry an exponent and follow laws of their own, which
//! `oag_raceplay::weapon_light` holds, so HD's `Title::weapon_lights` is `None`.
//!
//! Every colour is the raw value handed to the producer (they exceed `1` on purpose), every
//! length in world units, every time in seconds.
//!
//! [ADR-0022]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0022-title-packages.md

/// A light of fixed colour and range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light {
    /// Linear colour.
    pub colour: [f32; 3],
    /// Where the falloff reaches zero.
    pub range: f32,
}

/// A light over its own life. `seconds` is when it is gone; how its range shrinks before then
/// is the field's own law, stated on the field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timed {
    /// The colour and the range at the start.
    pub light: Light,
    /// Its life.
    pub seconds: f32,
}

/// How the Bomb blast's two lights run over time, as the pair `(x, s)`: `near` has range
/// `near.range * s` and green `near.colour[1] + green_rise * x`; `far` has range `far.range * s`.
/// Both sit at the blast's translation. The executable picks the law by the game mode's lineage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BombEnvelope {
    /// 2048's own events: `x = s = (1 - t / seconds)^2`, gone at `seconds`.
    Squared {
        /// The blast's life.
        seconds: f32,
    },
    /// The HD-lineage events: HD's phases, `oag_raceplay::weapon_light`'s own.
    HdPhases,
}

/// The Bomb blast's two lights.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bomb {
    /// The first light.
    pub near: Light,
    /// What the green of `near` gains at `x = 1`.
    pub green_rise: f32,
    /// The second light.
    pub far: Light,
    /// The time law.
    pub envelope: BombEnvelope,
}

/// The two lights of a Quake wave.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quake {
    /// The light `lift` above the wave's centre, along the track's up.
    pub high: Light,
    /// How far above.
    pub lift: f32,
    /// The light `back` along the wave's forward axis, `lateral x up`, which is against the
    /// track tangent whichever way the wave travels.
    pub trailing: Light,
    /// How far along that axis.
    pub back: f32,
}

/// Every light a title's weapons raise. A light with no place or trigger here is not listed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponLights {
    /// The Rocket in flight.
    pub rocket_flight: Light,
    /// The Rocket's blast on the track: range `range * f`, `f = (1 - t / seconds)^2`.
    pub rocket_wall: Timed,
    /// How many of those burn at once.
    pub rocket_walls: usize,
    /// The Rocket's hit on a craft, one submission, at the point the craft blast is drawn.
    pub rocket_craft: Light,
    /// Each of the flying Missile's two heads.
    pub missile_head: Light,
    /// The Missile explosion: range `range * f`, `f = (1 - t / seconds)^2`.
    pub missile_blast: Timed,
    /// The Plasma at its release, one submission.
    pub plasma_launch: Light,
    /// The Plasma's ball, winding up and in flight.
    pub plasma_ball: Light,
    /// The Plasma's detonation: range `range * (1 - (t / seconds)^2)`, colour constant.
    pub plasma_blast: Timed,
    /// Every Cannon round.
    pub cannon_round: Light,
    /// The muzzle of a round younger than the flash window.
    pub cannon_muzzle: Light,
    /// How far along the muzzle's second axis that light sits.
    pub muzzle_ahead: f32,
    /// The Leach Beam's travelling point.
    pub leach_beam: Light,
    /// A raised Shield's shell, in every mode but Zone Battle.
    pub shield: Light,
    /// How far above the craft that light sits, along the craft's own up.
    pub shield_lift: f32,
    /// The Quake's wave.
    pub quake: Quake,
    /// The Bomb's blast.
    pub bomb: Bomb,
}
