//! Which of a PS4 model's draws are see-through, and how.
//!
//! Wipeout: Omega Collection authors Wipeout HD's own **state word** on every
//! material - the `u16` at header `+0x22`, see
//! [`oag_rcs::rcsmodel::psp2::material::Material::state`] - and the
//! executable reads it the way HD's reads its own: `FUN_015fa610`
//! (`/omega/eboot-ps4-omega-eu.bin`) turns it into a draw-order key, `8` for
//! bit 1 and bit 0 both clear, `0x10` for bit 1 (an alpha test), `0x18` for
//! bit 0 (a blend), less `(state >> 9) & 7`. Those three buckets are the
//! three lists [`Model`] already has: opaque, alpha-tested, blended.
//!
//! **What the file does not say is the equation.** HD authors a factor pair
//! beside the state word and neither Omega's header (zero on all 32,880
//! materials) nor 2048's carries one, and no material-pass call that programs a
//! per-material blend was found in either executable. So a blended draw takes
//! HD's own pair for a material of the **same name** where
//! [`oag_rcs::rcsmodel::psp2::lineage_blend`] holds one (inherited, not
//! measured here: `emissive_bloom`, `hd_enginetrail` and the light barriers are
//! `SRC_ALPHA`/`ONE` there), and alpha-over (`SRC_ALPHA`, `ONE_MINUS_SRC_ALPHA`)
//! for every other name, **chosen, not measured**. The alpha test's reference is
//! HD's `0.5` for the same reason (HD's `GL_GREATER`/`0.5` holds on every one of
//! its mode-2 materials).
//!
//! **The start-grid laser** is the one surface read off the original: on the Vita it
//! blends `SRC_ALPHA`, `ONE_MINUS_SRC_ALPHA` on colour and on alpha, and is drawn after
//! the blended draws that write depth and before the ones that do not. Captured on
//! `fc01_effects_vscroll_emissive_alpha_glow`; **inferred** (confidence 70) for the
//! material without `_glow` where it paints the same picture
//! (`docs/formats/2048-material-params.md`, "The start beam is unlit"). On Omega it
//! takes HD's `cf_startbeam_glow` pair `SRC_COLOUR`/`ONE` **by equivalence, not by
//! name** ([`oag_rcs::rcsmodel::psp2::lineage_blend::EQUIVALENT`]).
//!
//! Only a **textured** draw moves: the alpha a blend or a test reads is the
//! texture's, and an unpainted draw has nothing but the white placeholder's `1.0`.

use oag_rcs::rcsmodel::Factor;
use oag_rcs::rcsmodel::psp2::{self, lineage_blend, material::Mode};

use super::{Report, light_cone, vita_slots};
use crate::mesh::Model;
use crate::mesh::render_state::STATE_DEPTH_WRITE;

/// The alpha test's reference: HD's, `GL_GREATER` against `0.5` - chosen for
/// Omega, not measured.
const ALPHA_REF: f32 = 0.5;

/// Where a blended draw stands in the original's order on a circuit with the laser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    WritesDepth,
    StartLaser,
    Other,
}

/// Moves each textured draw of a model whose materials carry a state word into
/// the alpha-tested or the blended list. Draws and submeshes must still be
/// one-to-one, which is what [`super::build_planned`] guarantees at this point.
pub(super) fn route(
    decoded: &psp2::Model,
    cones: &light_cone::Plan,
    model: &mut Model,
    report: &mut Report,
    ps4: bool,
) {
    if decoded.materials.iter().all(|m| m.state.is_none()) {
        return;
    }
    let draws = std::mem::take(&mut model.draws);
    let mut blended = Vec::new();
    for (mut draw, submesh) in draws.into_iter().zip(&decoded.submeshes) {
        let material = submesh.material.and_then(|i| decoded.materials.get(i));
        let mode = material.and_then(|m| m.mode());
        match (mode, draw.texture) {
            (Some(Mode::Blended), Some(_)) => {
                let laser = !ps4 && material.is_some_and(vita_slots::is_start_grid_laser);
                let inherited = material
                    .filter(|_| !laser)
                    .and_then(|m| lineage_blend::inherited(&m.name));
                let cone = cones.of(submesh.material).is_some();
                draw.blend_state = Some(match inherited {
                    _ if cone => super::super::blend_state(Factor::SrcAlpha, Factor::One),
                    Some((src, dst)) => super::super::blend_state(src, dst),
                    // The capture's pair covers alpha too, unlike `Blend::ALPHA_OVER`.
                    None if laser => {
                        super::super::blend_state(Factor::SrcAlpha, Factor::OneMinusSrcAlpha)
                    }
                    None => crate::mesh::Blend::ALPHA_OVER,
                });
                report.inherited_blend_draws += usize::from(inherited.is_some());
                report.blended_draws += 1;
                let writes = material
                    .and_then(|m| m.state)
                    .is_some_and(|s| u32::from(s) & STATE_DEPTH_WRITE != 0);
                let place = match (laser, writes) {
                    (true, _) => Place::StartLaser,
                    (false, true) => Place::WritesDepth,
                    (false, false) => Place::Other,
                };
                blended.push((place, draw));
            }
            (Some(Mode::AlphaTest), Some(_)) => {
                report.cutout_draws += 1;
                model.alpha_test_ref = Some(ALPHA_REF);
                model.alpha_tested_draws.push(draw);
            }
            _ => model.draws.push(draw),
        }
    }
    if blended.iter().any(|(place, _)| *place == Place::StartLaser) {
        blended.sort_by_key(|(place, _)| *place);
    }
    model
        .transparent_draws
        .extend(blended.into_iter().map(|(_, draw)| draw));
}
