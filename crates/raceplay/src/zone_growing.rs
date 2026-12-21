//! The palettes of 2048's growing Zone surface: what paints the road and the scenery of a
//! native circuit, at rest, in a pulse and in a stage wave.
//!
//! `Zone_UpdateStage`'s tail (`0x81044a4a`) rebuilds two 32-texel ramps every frame, the
//! scenery's from `Background.Diffuse Colour` and the road's from `Track Paint.Primary Colour`,
//! and the surface program looks them up by distance to the craft less the front's radius: texel
//! 0 paints everything inside the front, texel 31 everything ahead of it
//! (`docs/rendering/2048-zone-growing.md`).

use oag_tables::effectsettings::{EffectSettings, ZonePaint};

/// Texels in one ramp.
const TEXELS: usize = 32;

/// World units the ramp spans, the front's width: `0x8151c700`, and `zoneGrowingTextureFactors.x`
/// is the radius less it.
const FRONT_WIDTH: f32 = 100.0;

/// What a growing surface is doing this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Front {
    /// One paint everywhere.
    Rest,
    /// A pulse at this radius, with this much of itself left.
    Pulse {
        /// World units from the craft.
        radius: f32,
        /// `clamp((1000 - radius) / 1000, 0, 1)`.
        strength: f32,
    },
    /// A stage wave at this radius, out of the stage `previous`.
    Wave {
        /// World units from the craft.
        radius: f32,
        /// The stage ahead of the front.
        previous: u32,
    },
}

/// What the surface program reads this frame.
pub(crate) struct Growing {
    /// `mesh_render::Zone::growing_palette`.
    pub(crate) palette: [[[f32; 4]; TEXELS]; 2],
    /// `mesh_render::Zone::growing`.
    pub(crate) factors: [f32; 4],
    /// `mesh_render::Zone::fin`.
    pub(crate) fin: [f32; 4],
}

/// The growing surface for the stage `current`, or `None` where the table
/// authors no paint. `last` is the table's last stage, which a pulse's ramp does not pass.
pub(crate) fn surface(
    table: &EffectSettings,
    current: u32,
    last: u32,
    front: Front,
) -> Option<Growing> {
    let here = table.zone_paint(current)?;
    let (scene, track, radius) = match front {
        Front::Rest => (flat(here.scene), flat(here.track), 0.0),
        Front::Pulse { radius, strength } => {
            let next = table.zone_paint((current + 1).min(last)).unwrap_or(here);
            (
                pulse(here.scene, next.scene, strength),
                pulse(here.track, next.track, strength),
                radius,
            )
        }
        Front::Wave { radius, previous } => {
            let old = table.zone_paint(previous).unwrap_or(here);
            let half = here.scene.map(|c| c * 0.5);
            (
                wave(here.scene, half, old.scene),
                wave(here.track, here.track_secondary, old.track),
                radius,
            )
        }
    };
    let palette = [scene, track].map(|ramp| ramp.map(|[r, g, b]| [r, g, b, 1.0]));
    let ZonePaint {
        uv_scale: [u, v], ..
    } = here;
    Some(Growing {
        palette,
        factors: [u, v, radius - FRONT_WIDTH, 1.0 / FRONT_WIDTH],
        fin: fins(front),
    })
}

/// `zoneFinDisplaceParams.w` (`docs/ghidra/functions/vita-2048-eu-v104/zone-paint.md`,
/// "`zoneFinDisplaceParams`").
const FIN_SCALE: f32 = 0.005;

/// `zoneFinDisplaceParams.x` while a wave runs, and a pulse's amplitude at full strength.
const FIN_AMPLITUDE: f32 = 50.0;

/// What lifts the fins ([`mesh_render::Zone::fin`]): the amplitude, the tent's centre (the
/// front's radius less its width), one over its half width and the rise's scale, as
/// `Zone_BuildGrowingPalettes` writes them (`zone-paint.md`, "`zoneFinDisplaceParams`"). A wave
/// holds the amplitude; a pulse's falls with its strength; at rest it is zero and the tent
/// infinitely far away.
fn fins(front: Front) -> [f32; 4] {
    let (amplitude, centre) = match front {
        Front::Rest => (0.0, -1.0e6),
        Front::Pulse { radius, strength } => (FIN_AMPLITUDE * strength, radius - FRONT_WIDTH),
        Front::Wave { radius, .. } => (FIN_AMPLITUDE, radius - FRONT_WIDTH),
    };
    [amplitude, centre, 1.0 / FRONT_WIDTH, FIN_SCALE]
}

type Ramp = [[f32; 3]; TEXELS];

fn flat(colour: [f32; 3]) -> Ramp {
    [colour; TEXELS]
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] * (1.0 - t) + b[i] * t)
}

/// `0x81044662`: the stage's paint at both ends, rising to the next stage's in the middle, by
/// what is left of the pulse.
fn pulse(here: [f32; 3], next: [f32; 3], strength: f32) -> Ramp {
    std::array::from_fn(|i| {
        let towards = match i {
            0 | 31 => return here,
            1..=15 => i as f32 / 16.0,
            _ => 1.0 - (i - 16) as f32 / 16.0,
        };
        mix(here, mix(here, next, towards), strength)
    })
}

/// `0x8104473c`: the new stage's paint behind the front, through the mean of it and `far` to
/// `far`, four white texels, then the old stage's ahead.
fn wave(new: [f32; 3], far: [f32; 3], old: [f32; 3]) -> Ramp {
    let middle = mix(new, far, 0.5);
    std::array::from_fn(|i| match i {
        0 => new,
        1..=14 => mix(new, middle, (i - 1) as f32 / 14.0),
        15..=26 => mix(middle, far, (i - 15) as f32 / 14.0),
        27..=30 => [1.0; 3],
        _ => old,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: [f32; 3] = [0.2, 0.4, 0.6];
    const B: [f32; 3] = [1.0, 0.0, 0.2];

    #[test]
    fn a_pulse_returns_to_the_stages_paint_at_both_ends_and_dies_out() {
        let ramp = pulse(A, B, 1.0);
        assert_eq!((ramp[0], ramp[31]), (A, A));
        assert_eq!(ramp[16], B);
        assert_eq!(ramp[8], mix(A, B, 0.5));
        assert_eq!(pulse(A, B, 0.0)[16], A);
    }

    /// The read law, not a fade: a wave keeps 50 past the 1,000 units a pulse dies over, and
    /// the tent sits on the front's trailing edge.
    #[test]
    fn a_fins_tent_and_amplitude_are_the_originals() {
        let wave = |radius| {
            fins(Front::Wave {
                radius,
                previous: 0,
            })
        };
        assert_eq!(wave(300.0), [50.0, 200.0, 0.01, 0.005]);
        assert_eq!(wave(2000.0), [50.0, 1900.0, 0.01, 0.005]);
        let pulse = fins(Front::Pulse {
            radius: 300.0,
            strength: 0.5,
        });
        assert_eq!(pulse, [25.0, 200.0, 0.01, 0.005]);
        assert_eq!(fins(Front::Rest)[0], 0.0);
    }

    #[test]
    fn a_wave_is_the_new_paint_behind_a_white_front_and_the_old_one_ahead() {
        let ramp = wave(A, B, [0.0; 3]);
        assert_eq!((ramp[0], ramp[1]), (A, A));
        assert_eq!(ramp[15], mix(A, B, 0.5));
        assert!(ramp[27..=30].iter().all(|&c| c == [1.0; 3]));
        assert_eq!(ramp[31], [0.0; 3]);
    }
}
