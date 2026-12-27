//! The LeachBeam's pulse: the tick its cursor wraps, where `LeachBeam_Advance` sounds
//! `LEACHENERGY` and re-spawns the energy effect (`docs/ghidra/functions/psp-pulse-usa/
//! cannon-quake-leachbeam.md`). The race steps the cursor, so a build without the picture raises
//! the cue a drawn race does; the ribbon reads the same step.

use oag_core::math::Vec3;
use oag_fx::beam::Chain;
use oag_gameplay::cue::{Cue, CueEvent};

use crate::Race;

pub(crate) const POOL: usize = oag_weapons::projectile::leach_beam::POOL_SIZE;

/// One locked beam's step this tick.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LeachPulse {
    pub(crate) chain: Chain,
    /// Whether this tick ran the pulse block.
    pub(crate) pulsed: bool,
    /// Where the energy sits, `None` past the end of the chain. Without a picture, found on a
    /// pulse only.
    pub(crate) point: Option<Vec3>,
}

impl Race {
    /// Steps each pool entry's chain and raises `Cue::LeachEnergy` on a pulse. An entry with no
    /// locked beam forgets its chain, so the next beam pulses on its first tick.
    pub(crate) fn advance_leach_pulses(&mut self) -> [Option<LeachPulse>; POOL] {
        #[cfg(feature = "view")]
        let pictured = true;
        #[cfg(not(feature = "view"))]
        let pictured = self.fx.weapons.armed();
        std::array::from_fn(|at| {
            let locked = self.core.sim.world.leach_beams[at]
                .filter(|beam| beam.kind == oag_weapons::projectile::leach_beam::Kind::Locked);
            let Some(beam) = locked else {
                self.leach_chains[at] = None;
                return None;
            };
            let ships = &self.core.sim.world.ships;
            let owner = ships[beam.owner as usize].physics.body.position;
            let target = ships[beam.target as usize].physics.body.position;
            let chain = self.leach_chains[at].get_or_insert_default();
            let pulsed = chain.step((target - owner).length(), beam.range);
            let chain = *chain;
            let spline = &self.core.sim.spline;
            // The effect follows the point every tick; the cue needs it on a pulse only, and
            // each link of the chain is a search of the spline.
            let point = (pictured || pulsed)
                .then(|| chain.energy_point(owner, target, beam.range, &|p| spline.tube_frame(p)))
                .flatten();
            if pulsed && let Some(point) = point {
                let cue = CueEvent::at_point(Cue::LeachEnergy, point);
                self.core.sim.cues.push(cue);
            }
            Some(LeachPulse {
                chain,
                pulsed,
                point,
            })
        })
    }
}
