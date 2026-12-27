//! The test words that force a moment of a race for a still, read by both consoles' test
//! files: `hit@<tick>` (a weapon hit on the person's craft), `wreck@<tick>` (the nearest craft
//! ahead destroyed), `wreck-own@<tick>` (the person's destroyed) and `cockpit` (the cockpit
//! view).

use crate::field::Field;

#[derive(Default)]
pub struct Forced {
    hit: Option<u64>,
    wreck_ahead: Option<u64>,
    wreck_own: Option<u64>,
    /// The race is watched from the cockpit view; the port sets it, with its other views.
    pub cockpit: bool,
}

impl Forced {
    /// Takes `word` if it is one of these.
    pub fn take(&mut self, word: &str) -> bool {
        let at = |prefix| word.strip_prefix(prefix).and_then(|tick: &str| tick.parse().ok());
        if word == "cockpit" {
            self.cockpit = true;
        } else if let Some(tick) = at("hit@") {
            self.hit = Some(tick);
        } else if let Some(tick) = at("wreck@") {
            self.wreck_ahead = Some(tick);
        } else if let Some(tick) = at("wreck-own@") {
            self.wreck_own = Some(tick);
        } else {
            return false;
        }
        true
    }

    /// Whether any word forces a moment: the race is then a test's.
    #[must_use]
    pub fn any(&self) -> bool {
        self.hit.is_some() || self.wreck_ahead.is_some() || self.wreck_own.is_some()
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
    }
}
