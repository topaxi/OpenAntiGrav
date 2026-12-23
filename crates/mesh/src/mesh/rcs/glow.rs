//! The glow mask a material's own fragment program writes.
//!
//! Wipeout HD's scene target is `A8R8G8B8` and the bloom's gate multiplies the
//! frame's colour by its alpha, so every fragment program decides how much of
//! its surface blooms: `MOV H0.w, 1` on a neon sign, `MOV H0.w, 0` on lit
//! road, `MOV H0.w, H1` (a texture's alpha) on the emissive pads and lights.
//! [`oag_rcs::rcsmaterial::fragment::Program::output_alpha`] reads which, and
//! this turns it into the one float `GpuVertex::glow` carries under
//! `mesh_render::GlowMask::StampedByProgram`.

use oag_rcs::rcsmaterial::fragment::{Lane, Program};
use oag_rcs::rcsmodel;

use super::Report;
use crate::mesh::material::{Glow, GlowSource};

/// The [`Glow`] one material's program writes.
///
/// `routed` is the `(unit, channel)` the material's coverage actually samples
/// (`slots`' alpha routing); `first` and `second` are the texture units the
/// material's two bindings reach. **Only a read the renderer can reproduce is
/// acted on**: a texel expression with a bias or from a unit nothing is bound
/// to draws no glow and is counted in [`Report::glow_unread`] - nothing is
/// invented where the program was not followed.
pub(super) fn glow_of(
    program: Option<&Program>,
    material: &rcsmodel::Material,
    routed: (u8, u8),
    units: (u32, u32),
    report: &mut Report,
) -> Glow {
    let Some(program) = program else {
        return Glow::NONE;
    };
    let lane = program.output_alpha(|hash| {
        material
            .parameters
            .iter()
            .find(|p| p.hash == hash)
            .map(|p| p.value)
    });
    match lane {
        // The register's `w` was never written; the hardware leaves whatever the
        // register held, which is the cleared `0` of a fresh one.
        Lane::Unwritten => Glow::NONE,
        Lane::Constant(v) => Glow::Constant(v.clamp(0.0, 1.0)),
        Lane::Texel { scale: 0.0, .. } => Glow::NONE,
        Lane::Texel {
            unit,
            channel,
            scale,
            bias,
        } if bias == 0.0 && scale > 0.0 && scale < 8.0 => {
            // A two-pair sign's moving picture leaves the albedo for the third binding
            // (`super::cap_scroll`), so a mask off it is read there.
            if super::cap_scroll::is_sign_family(material) && u32::from(unit) == units.0 {
                Glow::Texel {
                    source: GlowSource::PadMask,
                    channel,
                    scale,
                }
            } else if (unit, channel) == routed {
                Glow::Texel {
                    source: GlowSource::Coverage,
                    channel,
                    scale,
                }
            } else if u32::from(unit) == units.1 {
                Glow::Texel {
                    source: GlowSource::Second,
                    channel,
                    scale,
                }
            } else if u32::from(unit) == units.0 {
                Glow::Texel {
                    source: GlowSource::First,
                    channel,
                    scale,
                }
            } else {
                report.glow_unread += 1;
                Glow::NONE
            }
        }
        Lane::Texel { .. } | Lane::Other => {
            report.glow_unread += 1;
            Glow::NONE
        }
    }
}
