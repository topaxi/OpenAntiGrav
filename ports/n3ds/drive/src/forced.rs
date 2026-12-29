//! The test words that force a moment of a race for a still, read by both consoles' test
//! files: `hit@<tick>` (a weapon hit on the person's craft), `wreck@<tick>` (the nearest craft
//! ahead destroyed), `force-absorb@<tick>:<slot>` (the absorb feedback on a craft),
//! `force-leach@<tick>:<target>` (the person's LeachBeam locked on a craft), `wreck-own@<tick>` (the person's destroyed) and `cockpit` (the cockpit
//! view). `pack=<rivals>` measures the race of someone who does not lead: its autopilot eases
//! off and catches up to stay behind that many rivals ([`Forced::follow`]).

use crate::field::Field;

#[derive(Default)]
pub struct Forced {
    hit: Option<u64>,
    wreck_ahead: Option<u64>,
    wreck_own: Option<u64>,
    absorb: Option<(u64, usize)>,
    leach: Option<(u64, u8)>,
    /// The race is watched from the cockpit view; the port sets it, with its other views.
    pub cockpit: bool,
    /// How many rivals the person's craft lets go ahead.
    pack: Option<usize>,
}

/// How far behind the last of the rivals ahead the person's craft wants to be, in the
/// circuit's units.
const BEHIND: f32 = 25.0;

impl Forced {
    /// Takes `word` if it is one of these.
    pub fn take(&mut self, word: &str) -> bool {
        let at = |prefix| word.strip_prefix(prefix).and_then(|tick: &str| tick.parse().ok());
        if let Some((tick, slot)) = word
            .strip_prefix("force-absorb@")
            .and_then(|w| w.split_once(':'))
        {
            self.absorb = tick.parse().ok().zip(slot.parse().ok());
        } else if let Some((tick, target)) = word
            .strip_prefix("force-leach@")
            .and_then(|w| w.split_once(':'))
        {
            self.leach = tick.parse().ok().zip(target.parse().ok());
        } else if word == "cockpit" {
            self.cockpit = true;
        } else if let Some(tick) = at("hit@") {
            self.hit = Some(tick);
        } else if let Some(tick) = at("wreck@") {
            self.wreck_ahead = Some(tick);
        } else if let Some(tick) = at("wreck-own@") {
            self.wreck_own = Some(tick);
        } else if let Some(rivals) = word.strip_prefix("pack=") {
            self.pack = rivals.parse().ok();
        } else {
            return false;
        }
        true
    }

    /// Whether any word forces a moment: the race is then a test's.
    #[must_use]
    pub fn any(&self) -> bool {
        self.hit.is_some()
            || self.wreck_ahead.is_some()
            || self.wreck_own.is_some()
            || self.pack.is_some()
            || self.absorb.is_some()
            || self.leach.is_some()
    }

    /// Forces what is asked at `tick`.
    pub fn apply(&self, field: &mut Field, tick: u64) {
        if self.hit == Some(tick) {
            field.hit_own();
        }
        if self.wreck_ahead == Some(tick) {
            field.wreck_ahead();
        }
        if self.wreck_own == Some(tick) {
            field.wreck_own();
        }
        if let Some((at, slot)) = self.absorb
            && at == tick
        {
            field.race.force_absorb(slot);
        }
        if let Some((at, target)) = self.leach
            && at == tick
        {
            field.race.core.sim.force_leach_lock(0, target);
        }
        if let Some(rivals) = self.pack {
            Self::follow(field, rivals);
        }
    }

    /// Scales the thrust of the person's craft for this tick by how far it is from its place
    /// behind the `rivals` craft furthest round the course. The rivals fly as they always do.
    fn follow(field: &mut Field, rivals: usize) {
        let sim = &mut field.race.core.sim;
        let player = sim.world.primary_slot();
        let Some(course) = sim.course() else {
            return;
        };
        let mut ahead: Vec<f32> = (0..usize::from(sim.world.ship_count))
            .filter(|&slot| slot != player && sim.world.ships[slot].in_world())
            .map(|slot| sim.world.ships[slot].standing.distance(course))
            .collect();
        ahead.sort_by(|a, b| b.total_cmp(a));
        let Some(last) = rivals.checked_sub(1).and_then(|at| ahead.get(at)) else {
            return;
        };
        let short = last - BEHIND - sim.world.ships[player].standing.distance(course);
        sim.world.ships[player].pending_thrust_scale *= (1.0 + short * 0.01).clamp(0.3, 1.3);
    }
}
