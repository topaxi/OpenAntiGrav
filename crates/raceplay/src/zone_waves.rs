//! When a Zone race's stage wave and pulse start, for the cues posted beside them: the edges
//! [`crate::zone_grade::ZoneGrade::follow`] draws
//! (`docs/rendering/2048-zone-growing.md`, "When the front runs").

use oag_gameplay::cue::Cue;

/// The law a race posts its wave and pulse cues by.
#[derive(Debug, Clone, Copy)]
pub struct ZoneWaves {
    /// The zone-to-stage ladder.
    pub stages: &'static oag_title::ZoneStages,
    /// The last stage the circuit's table names, which the ladder does not pass.
    pub last_stage: u32,
    /// The pulse's period.
    pub pulse: oag_title::ZonePulse,
}

impl ZoneWaves {
    fn stage(&self, zone: u16) -> Option<u32> {
        Some(self.stages.stage_for(zone)?.min(self.last_stage))
    }

    /// The cue a tick starts, from the zone number and zone clock before and after it.
    ///
    /// A stage step starts a wave. A pulse starts at every step of the clock's count and at each
    /// zone step, except through the zone a wave runs in.
    #[must_use]
    pub fn started(&self, before: (u16, f32), after: (u16, f32)) -> Option<Cue> {
        let (zone, seconds) = after;
        let stage = self.stage(zone);
        if stage != self.stage(before.0) {
            return Some(Cue::ZoneWave);
        }
        let waving = zone > 0 && stage != self.stage(zone - 1);
        let stepped = zone != before.0 || self.pulse.count(seconds) != self.pulse.count(before.1);
        (stepped && !waving).then_some(Cue::ZonePulse)
    }
}
