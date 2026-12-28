//! Omega's glowing weapon bodies: which of the unlit glow programs a `.rcsmaterial` holds.
//!
//! The Plasma bolt's head, the LeachBeam's and the Missile's ball, the Bomb's fireball, shockwaves,
//! bloom disc and halo, the Plasma explosion's ring and halo and the Missile explosion's core, rays
//! and rings each have a pixel program of their own. A program is recognised by what it computes: the constants it declares besides the fog's,
//! how often it samples its one picture, and the numbers it multiplies by. Each one's arithmetic is
//! on `docs/rendering/hd-unlit-programs.md`, "The weapon glows on Omega".
//!
//! The `_1`/`_2` files beside each material are the PS4 Pro's compiles, which no model names. Some
//! carry their literals in half-precision mixes and are refused; the rest read as the plain file.

use super::isa::Encoding;
use super::{Program, Stage};

/// The clock a bloom disc's ramp is read at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RampClock {
    /// `time`, the scene's.
    Scene,
    /// `V_Anim`, the model's own.
    Model,
}

/// One of the weapon-glow programs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WeaponGlow {
    /// `PlasmaSphere_subtractive_GLOW`: the Plasma bolt's head.
    PlasmaHead,
    /// `HD_Leachbeam_ball_GLOW`: the LeachBeam's and the Missile's ball.
    Ball,
    /// `HD_BombFire_GLOW`: the Bomb's fireball and its core.
    BombFire,
    /// `HD_BombFire_Shockwaves_GLOW`: the Bomb's rings.
    BombShock,
    /// `HD_bomb_halo`: the laid Bomb's shell.
    BombHalo,
    /// `HD_BombFire_BloomRing`, `HD_Leachbeam_bloomring` and `LeechBeam_Halo`: a disc that reads a
    /// ramp at a clock.
    Ramp(RampClock),
    /// `HD_plasmaring_GLOW`: the Plasma explosion's ring.
    PlasmaRing,
    /// `HD_plasmahalo_GLOW`: the Plasma explosion's halo.
    PlasmaHalo,
    /// `HD_Missile_Explosion_Core_GLOW`: the Missile explosion's core.
    MissileCore,
    /// `HD_Missile_Explosion_Lightrays_GLOW` in `Data/Weapons2048`: its rays and its bloom disc.
    /// The file of that name in `Data/Weapons` lost its colour to the patch and is refused.
    MissileRays,
    /// `HD_Missile_Explosion_Shockwaves_GLOW`: its rings.
    MissileShock,
}

/// The fog's constants, which every fogged program declares.
const FOG: [&str; 2] = ["fogColour", "fadeResCoeffs"];

/// Literals that belong to no program's own arithmetic: the motion vector's `1/16` and `1/4`, the
/// epsilon `normalize` holds its length above, and the floor two compiles hold a divisor or a
/// logarithm's argument above. `1/4` is also the fireball's alpha scale in some compiles, where
/// `0.75` beside it identifies the program.
const SHARED: [f32; 4] = [0.0625, 0.25, 0.000_100_016_594, 0.001];

/// What one program looks like: its own constants, its taps, and its literals in ascending order.
struct Shape {
    glow: WeaponGlow,
    constants: &'static [&'static str],
    taps: usize,
    literals: &'static [f32],
    sampler: &'static str,
}

const PICTURE: &str = "Texture1Sampler";

const SHAPES: [Shape; 11] = [
    Shape {
        glow: WeaponGlow::PlasmaHead,
        constants: &["Constant1", "time"],
        taps: 2,
        literals: &[0.0004, 0.2, 0.2, 0.4, 0.4, 1000.0],
        sampler: PICTURE,
    },
    Shape {
        glow: WeaponGlow::Ball,
        constants: &["time"],
        taps: 2,
        literals: &[0.0004, 0.1, 0.2, 0.2, 0.4, 0.4, 0.9],
        sampler: PICTURE,
    },
    Shape {
        glow: WeaponGlow::BombFire,
        constants: &["AlphaAnim", "Constant1", "time"],
        taps: 3,
        literals: &[
            0.04, 0.14, 0.15, 0.75, 0.86, 6.0, 6.0, 20.0, 20.0, 20.0, 100.0, 100.0,
        ],
        sampler: PICTURE,
    },
    Shape {
        glow: WeaponGlow::BombShock,
        constants: &["Shockwave_scalar"],
        taps: 3,
        literals: &[0.04, 0.05, 0.45],
        sampler: PICTURE,
    },
    Shape {
        glow: WeaponGlow::BombHalo,
        constants: &[],
        taps: 1,
        literals: &[5.0, 10.0],
        sampler: "Emissive_TextureSampler",
    },
    Shape {
        glow: WeaponGlow::Ramp(RampClock::Model),
        constants: &["V_Anim"],
        taps: 1,
        literals: &[],
        sampler: PICTURE,
    },
    Shape {
        glow: WeaponGlow::Ramp(RampClock::Scene),
        constants: &["time"],
        taps: 1,
        literals: &[],
        sampler: PICTURE,
    },
    Shape {
        glow: WeaponGlow::PlasmaRing,
        constants: &["UV_offset"],
        taps: 2,
        literals: &[0.04, 0.1, 0.1, 0.15, 0.15],
        sampler: PICTURE,
    },
    Shape {
        glow: WeaponGlow::PlasmaHalo,
        constants: &["UV_offset"],
        taps: 2,
        literals: &[0.04, 0.1, 0.1, 0.1, 0.333_33, 0.4],
        sampler: PICTURE,
    },
    Shape {
        glow: WeaponGlow::MissileCore,
        constants: &[],
        taps: 1,
        literals: &[],
        sampler: PICTURE,
    },
    // `0.9 rim^5 + 0.1`, the rim law of the ball's program, over one picture.
    Shape {
        glow: WeaponGlow::MissileRays,
        constants: &["UV_offset"],
        taps: 1,
        literals: &[0.1, 0.9],
        sampler: PICTURE,
    },
];

/// A compiler's rounding of one literal: the printed constants above carry four or more digits.
fn same(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.0e-5 * b.abs().max(1.0e-3)
}

impl Program {
    /// The weapon glow this pixel program computes, `None` for any other program.
    #[must_use]
    pub fn weapon_glow(&self) -> Option<WeaponGlow> {
        if self.stage != Stage::Pixel {
            return None;
        }
        let reflection = self.reflection.as_ref().ok()?;
        let fogged = |name: &str| FOG.contains(&name);
        let declares = |wanted: &str| reflection.constants.iter().any(|c| c.name == wanted);
        FOG.iter().all(|name| declares(name)).then_some(())?;
        let mut constants: Vec<&str> = reflection
            .constants
            .iter()
            .map(|c| c.name.as_str())
            .filter(|name| !fogged(name))
            .collect();
        constants.sort_unstable();
        let [sampler] = reflection.samplers.as_slice() else {
            return None;
        };
        let taps = self
            .instructions
            .iter()
            .filter(|i| {
                i.encoding == Encoding::Mimg && i.name.is_some_and(|n| n.contains("sample"))
            })
            .count();
        let vector = |name: Option<&str>| name.is_some_and(|n| n.starts_with("v_"));
        let mut literals: Vec<f32> = self
            .instructions
            .iter()
            .filter(|i| vector(i.name) && i.name != Some("v_and_b32"))
            .filter_map(|i| i.literal().map(f32::from_bits))
            .filter(|v| !SHARED.iter().any(|s| same(*v, *s)))
            .collect();
        literals.sort_unstable_by(f32::total_cmp);
        // A ramp's coordinate is the clock as it comes: any sum before the tap is another program.
        let moved_before_tap = || {
            self.instructions
                .iter()
                .take_while(|i| i.encoding != Encoding::Mimg)
                .any(|i| {
                    vector(i.name)
                        && i.name
                            .is_some_and(|n| !n.starts_with("v_interp") && !n.starts_with("v_mov"))
                })
        };
        let shape = SHAPES.iter().find(|s| {
            s.constants == constants
                && s.sampler == sampler.name
                && s.taps == taps
                && s.literals.len() == literals.len()
                && s.literals.iter().zip(&literals).all(|(a, b)| same(*b, *a))
        })?;
        // The core's alpha is times 4 by an output modifier, which is no literal: any other
        // picture times the vertex colour has none.
        let quadruples = || self.instructions.iter().any(|i| i.omod == 2);
        // The Missile explosion's shockwaves multiply by the same three numbers in another sum, with
        // the scroll reversed, and fade by `1 - Shockwave_scalar`; the Bomb's rings subtract nothing.
        let fades = || {
            self.instructions
                .iter()
                .any(|i| i.name.is_some_and(|n| n.starts_with("v_sub")))
        };
        match shape.glow {
            WeaponGlow::Ramp(_) | WeaponGlow::MissileRays if moved_before_tap() => None,
            WeaponGlow::BombShock if fades() => Some(WeaponGlow::MissileShock),
            WeaponGlow::MissileCore if !quadruples() => None,
            glow => Some(glow),
        }
    }
}

/// The weapon glow of a `.rcsmaterial` file: what every fogged pixel program of it computes.
/// `None` for a file with no such program, or with one that computes anything else. The core's
/// scroll is its vertex programs', so its file must hold one that declares `UV_offset`.
#[must_use]
pub fn weapon_glow(file: &[u8]) -> Option<WeaponGlow> {
    let mut found = None;
    let mut vertex_scroll = false;
    for (_, program) in super::scan(file).iter() {
        let Ok(program) = program else { continue };
        let declares = |name: &str| {
            let reflection = program.reflection.as_ref();
            reflection.is_ok_and(|r| r.constants.iter().any(|c| c.name == name))
        };
        vertex_scroll |= program.stage == Stage::Vertex && declares("UV_offset");
        if program.stage != Stage::Pixel || !declares(FOG[0]) {
            continue;
        }
        let read = program.weapon_glow()?;
        if found.is_some_and(|f| f != read) {
            return None;
        }
        found = Some(read);
    }
    found.filter(|glow| *glow != WeaponGlow::MissileCore || vertex_scroll)
}
