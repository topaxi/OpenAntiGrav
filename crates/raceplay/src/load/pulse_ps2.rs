//! What Pulse on the PS2 draws that the other sources do not: the bloom's glow
//! mask, measured off GS dumps of the original on PCSX2 - see
//! `docs/rendering/ps2-bloom.md`.

use super::Loaded;

/// Whether this race is Pulse off a PS2 disc.
pub(super) fn is_pulse_ps2(title: &oag_title::Title, archives: &oag_assets::Archives) -> bool {
    title.looks.ps2_glow_mask.applies(archives.layout.platform)
}

/// Marks every `.vex` model the race draws as stamping the mask by the PS2's
/// rule, and wires the PS2's VU1 hull lighting onto ship hulls. A no-op when
/// `pulse_ps2` is false.
pub(super) fn finish(loaded: &mut Loaded, pulse_ps2: bool) {
    if !pulse_ps2 {
        return;
    }
    super::glow_mask::stamp_models(loaded, true);
    loaded.report.push(
        "glow mask: PS2's rule - a batch with the glow bits stamps its fragments' own alpha \
         (texel times vertex colour), every other batch stamps nothing; the bloom runs the PS2's \
         own chain"
            .into(),
    );
    if loaded.light.hull.enabled() {
        // `FUN_001dd260` overwrites `Gu_Ambient` (`0x002db960`) with
        // `((0xffffffff & 0xfefefefe) >> 1)` (`0x7f7f7f7f`) after
        // `SceneLight_BuildLightingList` (`FUN_0013f250`), so the hull's
        // ambient is fixed at `127/255` (`floor(128 * 255 / 256) / 255`) rather
        // than the circuit's `AmbientLight * ambient_scale`.
        loaded.light.hull.ambient = [128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 1.0];
        loaded.view.hull_ambient_fixed = true;
        for livery in &mut loaded.liveries {
            for v in &mut livery.hull.vertices {
                v.lit = 1.0;
            }
            if let Some(wreck) = &mut livery.wreck {
                for v in &mut wreck.model.vertices {
                    v.lit = 1.0;
                }
            }
        }
        loaded.report.push(
            "hull lights: PS2 VU1 rig enabled on ship hulls (127/255 ambient floor, circuit \
             directionals and wopoint/wospot scaled by spline)"
                .into(),
        );
    }
}
