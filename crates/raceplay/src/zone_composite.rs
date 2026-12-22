//! What a Zone race feeds 2048's composite (`docs/rendering/2048-zone-composite.md`). On one of
//! 2048's own circuits, the stage's outline colour and the bloom's gate, which opens in a burst
//! as the zone steps; on a circuit ported from HD, the title's constants.

use oag_post::wo_composite::{Zone, ZoneProgram};
use oag_tables::effectsettings::EffectSettings;

/// `Bloom.Bloom Factor` and `Bloom.Bloom Gate` as `Zone_InitStageState` (`0x81044280`) leaves
/// them; no shipped table authors either key.
const BLOOM_FACTOR: f32 = 0.5;
const BLOOM_GATE: f32 = 0.75;

/// What a burst loses each frame, and the fraction of the way the gate follows it.
const BURST_STEP: f32 = 0.01;
const GATE_FOLLOW: f32 = 0.3;

/// `Zone_UpdateStage` runs once a drawn frame, and the Vita draws one for two of these ticks.
const TICKS_PER_FRAME: u32 = 2;

/// The last step of the zone the bloom answered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Burst {
    /// 1 for a stage's wave, 0.5 for a pulse.
    pub(crate) energy: f32,
    /// Ticks since.
    pub(crate) ticks: u32,
}

/// The composite's constants for the stage `current` at `weight` over `previous`, or `None`
/// where the table authors no `Edge Colour` (every HD table).
pub(crate) fn constants(
    table: &EffectSettings,
    (previous, current): (u32, u32),
    weight: f32,
    burst: Option<Burst>,
) -> Option<Zone> {
    let new = table.zone_edge(current)?;
    let old = table.zone_edge(previous).unwrap_or(new);
    Some(Zone {
        program: ZoneProgram::Native {
            edge: std::array::from_fn(|i| new[i] * weight + old[i] * (1.0 - weight)),
        },
        luminance: table.zone_luminance()?,
        bloom_factor: BLOOM_FACTOR,
        bloom_gate: burst.map_or(BLOOM_GATE, gate),
    })
}

/// The composite's constants on a circuit graded by the title's fallback. No stage moves them.
pub(crate) fn lineage(composite: oag_title::ZoneFallbackComposite) -> Zone {
    Zone {
        program: ZoneProgram::HdLineage {
            uv_scale: composite.uv_scale,
        },
        luminance: composite.luminance,
        bloom_factor: composite.bloom_factor,
        bloom_gate: composite.bloom_gate,
    }
}

/// The gate this long into a burst: each frame the energy falls by a hundredth and the gate
/// follows `0.75 * (1 - energy)`.
fn gate(burst: Burst) -> f32 {
    // Both have settled well before this many frames.
    const SETTLED: u32 = 200;
    let (mut energy, mut gate) = (burst.energy, BLOOM_GATE);
    for _ in 0..(burst.ticks / TICKS_PER_FRAME).min(SETTLED) {
        if energy > 0.0 {
            energy -= BURST_STEP;
        }
        gate += (BLOOM_GATE - energy * BLOOM_GATE - gate) * GATE_FOLLOW;
    }
    gate
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stage step opens the gate within a few frames and it closes over the next three
    /// seconds, to the 0.7575 the original reads live between steps.
    #[test]
    fn a_stage_step_opens_the_gate_and_it_closes_again() {
        let at = |energy, ticks| gate(Burst { energy, ticks });
        assert_eq!(at(1.0, 0), 0.75);
        assert!(at(1.0, 20) < 0.1, "open: {}", at(1.0, 20));
        assert!(at(1.0, 100) > at(1.0, 20));
        assert!((at(1.0, 600) - 0.7575).abs() < 1e-4, "{}", at(1.0, 600));
        assert!(at(0.5, 20) > at(1.0, 20), "a pulse opens it half as far");
    }
}
