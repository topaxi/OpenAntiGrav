//! 2048's downloadable circuits' seas, read off their fragment programs
//! (`docs/rendering/water.md`, "2048's Vineta K").
//!
//! HD's `dc_seawater` family compiled for the Vita: `DiffuseTexture` and `DiffuseTexture1` are the
//! wave normal map, never a picture, and the colour is the uniform `ColourConstant`. The shore
//! (`reflectplane_dc_seawateredging`) is a picture and a normal map scrolled together, faded by a
//! gradient's alpha.
//!
//! Told by the declared interface and by the literals of the programs, which are exact bit
//! patterns: a file whose lit programs disagree, or that lacks the literal its `time` is
//! multiplied by, is refused.

use super::operands::tables;
use super::two_taps::tapped;
use super::{Category, Program, programs, sampler_use};

/// The literals the programs multiply `time` and the second tap's coordinate by.
const SEA_SCROLL: f32 = 0.05;
const SHORE_SCROLL: f32 = 0.2;
const SECOND_SCALE: f32 = 1.15;

/// What a sea's lit programs compute.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DcSea {
    /// `(ambient + sun N.L) * ColourConstant`, over the summed normals of its taps.
    Open {
        /// The rate and the second tap's scale, `(u + rate t, v)` and `scale (rate t - u, v)`;
        /// `None` for the one still tap at `(u, v)`.
        taps: Option<(f32, f32)>,
        /// `SpecularColour * sat(R.L)^SpecularPower` is added.
        highlight: bool,
        /// `Reflectivity` times the planar reflection target is added.
        planar: bool,
    },
    /// `DiffuseTexture^2` times the light plus the highlight, both maps at `(u, v + rate t)`,
    /// the alpha `GradientTexture.a` at the still coordinate.
    Shore { rate: f32 },
}

fn declares(program: &Program, category: Category, name: &str) -> bool {
    program
        .parameters
        .iter()
        .any(|p| p.category == category && p.name == name)
}

fn is_lit(program: &Program) -> bool {
    program.is_fragment()
        && program
            .parameters
            .iter()
            .any(|p| p.name.starts_with("liveLighting"))
        && !program
            .parameters
            .iter()
            .any(|p| p.name.starts_with("zone"))
}

/// One lit program's reading.
fn read(own: &[u8], program: &Program, shore: bool) -> Option<DcSea> {
    let literals = tables(own)?.literals;
    let literal = |value: f32| {
        literals
            .iter()
            .any(|&(_, bits)| bits == value.to_bits())
            .then_some(value)
    };
    let uniform = |name| declares(program, Category::Uniform, name);
    if shore {
        let whole = ["NormalMapTexture", "GradientTexture", "DiffuseTexture"]
            .iter()
            .all(|s| declares(program, Category::Sampler, s))
            && ["time", "SpecularColour", "SpecularPower"]
                .iter()
                .all(|u| uniform(u));
        return Some(DcSea::Shore {
            rate: whole.then(|| literal(SHORE_SCROLL)).flatten()?,
        });
    }
    let taps = if uniform("time") {
        let waves = tapped(own, program)?
            .iter()
            .filter(|s| s.starts_with("DiffuseTexture"))
            .count();
        if waves != 2 {
            return None;
        }
        Some((literal(SEA_SCROLL)?, literal(SECOND_SCALE).unwrap_or(1.0)))
    } else {
        None
    };
    Some(DcSea::Open {
        taps,
        highlight: uniform("SpecularPower") && uniform("SpecularColour"),
        planar: declares(program, Category::Sampler, "screenSpaceReflectionTex"),
    })
}

/// The law of `data`, a whole `.rcsmaterial` file, where it is one of these seas.
#[must_use]
pub fn dc_sea(data: &[u8]) -> Option<DcSea> {
    let uses = sampler_use::sampler_use(data)?;
    let open = uses.colourless()
        && uses.colour_uniform.as_deref() == Some("ColourConstant")
        && uses.lighting_only.iter().any(|s| s == "DiffuseTexture")
        && uses
            .lighting_only
            .iter()
            .all(|s| s == "DiffuseTexture" || s == "DiffuseTexture1");
    let shore = uses.ambient_samplers == ["DiffuseTexture", "GradientTexture"]
        && uses.lighting_only == ["NormalMapTexture"];
    if !open && !shore {
        return None;
    }
    let mut law = None;
    for (start, program) in programs(data) {
        let program = program.ok()?;
        if !is_lit(&program) {
            continue;
        }
        let own = data.get(start..start + program.size)?;
        let one = read(own, &program, shore)?;
        if law.is_some_and(|seen| seen != one) {
            return None;
        }
        law = Some(one);
    }
    law
}
