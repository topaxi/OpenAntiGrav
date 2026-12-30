//! The road the Quake's wave lifts, for a console that holds its own copy of the circuit's
//! vertices: which vertex stands how far up this tick. The bump and the spans are the
//! desktop's (`oag_raceplay::quake_ripple`); a port only moves what is named here.

use oag_raceplay::{Race, Ripples};

/// One lift: the class (0 the road, 1 the speed pads, 2 the weapon pads), the vertex's
/// number there as the file's batches walk to it, and what to add to its authored position.
/// A vertex two spans share is named twice.
pub type Lift = (u8, u32, [f32; 3]);

/// The circuit's ripple and the lifts of the tick; lifts nothing where the title's road
/// does not ripple.
#[derive(Default)]
pub struct Road {
    ripples: Ripples,
    lifts: Vec<Lift>,
}

impl Road {
    pub(crate) fn new(ripples: Ripples) -> Self {
        Self {
            ripples,
            lifts: Vec::new(),
        }
    }

    /// Whether any span of the circuit was placed.
    #[must_use]
    pub fn ripples(&self) -> bool {
        let Ripples {
            track,
            pads,
            weapon_pads,
        } = &self.ripples;
        track.is_some() || pads.is_some() || weapon_pads.is_some()
    }

    /// Every vertex that stands off its authored place as the race stands now.
    pub fn lifts(&mut self, race: &Race) -> &[Lift] {
        let wave = oag_raceplay::quake_ripple::wave_now(&race.core);
        self.lifts.clear();
        let Ripples {
            track,
            pads,
            weapon_pads,
        } = &mut self.ripples;
        for (class, ripple) in (0..).zip([track, pads, weapon_pads]) {
            if let Some(ripple) = ripple {
                ripple.move_to(wave, |_, moved| {
                    self.lifts
                        .extend(moved.iter().map(|&(index, lift)| (class, index, lift)));
                });
            }
        }
        &self.lifts
    }
}
