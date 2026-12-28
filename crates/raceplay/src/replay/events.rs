//! The changes a race takes outside `Race::tick`, as `EVNT` entries: one method per writer that
//! both makes the change and records it, and the applier a re-drive calls between the same two
//! ticks (ADR-0087, decision 7).
//!
//! **A writer that bypasses these is invisible to a replay.** ADR-0055's rule, now with a place
//! to be recorded: a new out-of-tick writer gets a [`Kind`] and a method here.

use crate::RaceSim;
use oag_gameplay::ControlScheme;
use oag_physics::pilot_assist::Level;
use oag_replay::{Event, Kind};
use oag_tables::weapons::{ModKind, Weapon};

use crate::Race;

/// How long a returning person's craft is flown for them before they have it back, in seconds.
/// Chosen, not measured: inside the 2 to 3 s range (`docs/networking/server-roadmap.md`, decision 2), long enough to read and to
/// reach for the cancel, short enough that the driver's pace is not worth waiting for.
pub const HAND_BACK_SECONDS: f32 = 2.5;

/// Why an event could not be applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ApplyError {
    /// A kind this build does not implement.
    #[error("replay event of kind {0} is not one this build applies")]
    UnknownKind(u8),
    /// A value outside the kind's range.
    #[error("replay event of kind {kind} carries the value {value}, which names nothing")]
    BadValue {
        /// The kind.
        kind: u8,
        /// The value.
        value: u32,
    },
    /// A mixed race's recorded state is not one this race can take.
    #[error("replay state: {0}")]
    State(#[from] crate::server_state::StateError),
}

/// A weapon's stored index in a `give` event: [`Weapon::ALL`] in order, then one index per mod
/// pickup kind, so a mod's kind `k` is `MOD_BASE + k` and index 14 stays the first kind.
const MOD_BASE: usize = Weapon::ALL.len();

/// The weapon a `give` event's index names, if it names one.
fn stored_weapon(index: usize) -> Option<Weapon> {
    match index.checked_sub(MOD_BASE) {
        None => Weapon::ALL.get(index).copied(),
        Some(kind) => ModKind::new(kind).map(Weapon::Extension),
    }
}

#[cfg(feature = "view")]
/// The index a `give` event stores `weapon` by; the inverse of [`stored_weapon`].
fn stored_index(weapon: Weapon) -> u32 {
    let at = match weapon {
        Weapon::Extension(kind) => MOD_BASE + kind.index(),
        other => Weapon::ALL
            .iter()
            .position(|candidate| *candidate == other)
            .expect("every built-in weapon is in Weapon::ALL"),
    };
    u32::try_from(at).expect("an index of a few dozen fits")
}

impl Race {
    #[cfg(feature = "camera")]
    /// Switches Pilot Assist to `level` for every seat, as the pause menu does, and records it
    /// for each person-flown seat so the recording reproduces: the level changes the player's
    /// physics, so a recording that did not hear of the change would desync at the next hash.
    pub fn change_pilot_assist(&mut self, level: Level) {
        self.core.sim.set_pilot_assist(level);
        let seats: Vec<usize> = self.core.sim.world.human_slots().collect();
        for seat in seats {
            self.record_event(seat, Kind::PilotAssist, ordinal(&Level::ALL, level));
        }
    }

    #[cfg(feature = "camera")]
    /// Switches the control scheme, as the pause menu does, and records it for each
    /// person-flown seat so the recording reproduces: the scheme decides what the inputs mean.
    pub fn change_control_scheme(&mut self, scheme: ControlScheme) {
        self.core.sim.write_control_scheme(scheme);
        let seats: Vec<usize> = self.core.sim.world.human_slots().collect();
        for seat in seats {
            self.record_event(
                seat,
                Kind::ControlScheme,
                ordinal(&ControlScheme::ALL, scheme),
            );
        }
    }

    #[cfg(feature = "view")]
    /// Hands `slot` the `weapon` when its pickup slot is empty (the capture flag `--give`),
    /// recording the top-up. Returns whether it wrote.
    pub fn give_weapon(&mut self, slot: usize, weapon: Weapon) -> bool {
        if !self.core.sim.write_weapon(slot, weapon) {
            return false;
        }
        self.record_event(slot, Kind::Give, stored_index(weapon));
        true
    }

    #[cfg(feature = "view")]
    /// Hands `slot` to the opponent driver or to a person at this machine, from outside the tick
    /// (a pad leaving or returning to a split-screen seat), recording the change: the
    /// controllers are in the state hash, so a recording that did not hear of it would desync.
    /// Returns whether the slot changed.
    pub fn set_controller(&mut self, slot: usize, controller: oag_gameplay::Controller) -> bool {
        let value = match controller {
            oag_gameplay::Controller::Ai => 0,
            oag_gameplay::Controller::Local => 1,
            oag_gameplay::Controller::Remote
            | oag_gameplay::Controller::Away
            | oag_gameplay::Controller::Watched => return false,
        };
        let Some(have) = self.core.sim.world.controllers.get_mut(slot) else {
            return false;
        };
        if *have == controller {
            return false;
        }
        *have = controller;
        self.record_event(slot, Kind::Controller, value);
        true
    }

    /// A person's seat loses its link: the opponent driver flies the craft in their place,
    /// below racing pace, and neither collects nor fires a pickup, so what the person held is
    /// still held when they return. Recorded as a [`Kind::Presence`] event. Returns whether the
    /// seat changed (a seat that is not a person's, or is already away, does not).
    ///
    /// The driver is seeded from the race seed and the slot and placed on the line where the
    /// craft is, the same on every peer; the person's own driver state was never used.
    pub fn set_away(&mut self, slot: usize) -> bool {
        let changed = self.core.sim.write_away(slot);
        #[cfg(feature = "view")]
        if changed {
            self.record_event(slot, Kind::Presence, 0);
        }
        changed
    }

    /// A returning person is handed the craft back: for [`HAND_BACK_SECONDS`] the driver keeps
    /// flying it below racing pace, the HUD shows an Autopilot pickup counting down, and the
    /// pickup held before the drop stays held. Absorb cancels the countdown (a recorded
    /// input). Recorded as a [`Kind::Presence`] event. Returns whether the seat changed.
    pub fn hand_back(&mut self, slot: usize) -> bool {
        let changed = self.core.sim.write_hand_back(slot);
        #[cfg(feature = "view")]
        if changed {
            self.record_event(slot, Kind::Presence, 1);
        }
        changed
    }
}

impl RaceSim {
    fn write_away(&mut self, slot: usize) -> bool {
        let Some(have) = self.world.controllers.get_mut(slot) else {
            return false;
        };
        if !have.is_human() {
            return false;
        }
        *have = oag_gameplay::Controller::Away;
        let ship = &mut self.world.ships[slot];
        ship.autopilot_timer = 0.0;
        ship.handback = false;
        ship.driver = oag_ai::Driver::for_slot(
            self.race_seed,
            u32::try_from(oag_gameplay::MAX_SHIPS + slot).unwrap_or(u32::MAX),
        );
        self.locate_player_driver(slot);
        true
    }

    fn write_hand_back(&mut self, slot: usize) -> bool {
        let Some(have) = self.world.controllers.get_mut(slot) else {
            return false;
        };
        if *have != oag_gameplay::Controller::Away {
            return false;
        }
        *have = oag_gameplay::Controller::Remote;
        let ship = &mut self.world.ships[slot];
        ship.autopilot_timer = HAND_BACK_SECONDS;
        ship.handback = true;
        self.locate_player_driver(slot);
        true
    }
}

impl Race {
    #[cfg(feature = "view")]
    /// How many events the recording holds so far, or `None` when this race records nothing.
    #[must_use]
    pub fn recorded_event_count(&self) -> Option<usize> {
        self.replay
            .recording
            .as_ref()
            .map(|recording| recording.recorder.events().len())
    }
}

impl RaceSim {
    /// Applies a recorded `event`, the way its writer made the change live. A re-drive calls
    /// this for each [`oag_replay::Verifier::events_due`] before it runs the tick.
    ///
    /// # Errors
    ///
    /// [`ApplyError`] for a kind this build does not apply or a value that names nothing: a
    /// replay that cannot be applied is refused by name, never played with the change missing.
    pub fn apply_event(&mut self, event: &Event) -> Result<(), ApplyError> {
        let seat = usize::from(event.seat);
        let bad = ApplyError::BadValue {
            kind: event.kind,
            value: event.value,
        };
        match event.kind() {
            Some(Kind::PilotAssist) => {
                let level = usize::try_from(event.value)
                    .ok()
                    .and_then(|at| Level::ALL.get(at))
                    .ok_or(bad)?;
                // Every seat, as the writer does: no hash reads a seat nobody flies, and only
                // this keeps the `RaceSim` of a seek equal to the recorded one as text.
                self.set_pilot_assist(*level);
            }
            Some(Kind::ControlScheme) => {
                let scheme = usize::try_from(event.value)
                    .ok()
                    .and_then(|at| ControlScheme::ALL.get(at))
                    .ok_or(bad)?;
                self.write_control_scheme(*scheme);
            }
            Some(Kind::Give) => {
                let weapon = usize::try_from(event.value)
                    .ok()
                    .and_then(stored_weapon)
                    .ok_or(bad)?;
                self.write_weapon(seat, weapon);
            }
            Some(Kind::Controller) => {
                let controller = match event.value {
                    0 => oag_gameplay::Controller::Ai,
                    1 => oag_gameplay::Controller::Local,
                    _ => return Err(bad),
                };
                // Idempotent, as the others: an event a seek applies twice leaves the same seat.
                if let Some(have) = self.world.controllers.get_mut(seat) {
                    *have = controller;
                }
            }
            Some(Kind::Presence) => match event.value {
                0 => {
                    self.write_away(seat);
                }
                1 => {
                    self.write_hand_back(seat);
                }
                _ => return Err(bad),
            },
            None => return Err(ApplyError::UnknownKind(event.kind)),
        }
        Ok(())
    }

    /// Puts the race on `scheme`, dropping a gesture half made under the other one (the
    /// armed flick and the open double-tap windows). A shift already pushing and its
    /// lockout run out as they would have.
    fn write_control_scheme(&mut self, scheme: ControlScheme) {
        self.scheme = scheme;
        for ship in &mut self.world.ships {
            ship.physics.shift_armed = false;
            ship.physics.shift_tap_windows = [0.0; 2];
        }
    }

    /// Fills `slot`'s empty pickup slot with `weapon`.
    fn write_weapon(&mut self, slot: usize, weapon: Weapon) -> bool {
        let Some(ship) = self.world.ships.get_mut(slot) else {
            return false;
        };
        if ship.pickup.weapon.is_some() {
            return false;
        }
        ship.pickup.weapon = Some(weapon);
        true
    }
}

impl Race {
    /// Puts an event in the recording, where this build records; one that draws nothing of the
    /// desktop's (a console) has no recording to put it in.
    #[cfg(feature = "camera")]
    fn record_event(&mut self, seat: usize, kind: Kind, value: u32) {
        #[cfg(feature = "view")]
        if let (Some(recording), Ok(seat)) = (self.replay.recording.as_mut(), u8::try_from(seat)) {
            recording.recorder.event(seat, kind, value);
        }
        #[cfg(not(feature = "view"))]
        let _ = (seat, kind, value);
    }
}

#[cfg(feature = "camera")]
/// A value's index in the list the file stores it by.
fn ordinal<T: PartialEq>(all: &[T], value: T) -> u32 {
    all.iter()
        .position(|candidate| *candidate == value)
        .and_then(|at| u32::try_from(at).ok())
        .expect("every value is in its own list")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_14_still_names_the_first_mod_kind_and_the_pool_keeps_its_place() {
        assert_eq!(stored_weapon(0), Some(Weapon::Rocket));
        assert_eq!(
            stored_weapon(Weapon::ALL.len() - 1),
            Weapon::ALL.last().copied()
        );
        assert_eq!(stored_weapon(14), Some(Weapon::Extension(ModKind::FIRST)));
        assert_eq!(stored_weapon(14 + ModKind::MAX), None);
    }

    #[cfg(feature = "view")]
    #[test]
    fn every_weapon_a_give_can_name_round_trips_through_its_index() {
        for weapon in Weapon::ALL {
            assert_eq!(stored_weapon(stored_index(weapon) as usize), Some(weapon));
        }
        assert_eq!(stored_index(Weapon::Rocket), 0);
        assert_eq!(stored_index(Weapon::Extension(ModKind::FIRST)), 14);
        for k in 0..ModKind::MAX {
            let weapon = Weapon::Extension(ModKind::new(k).unwrap());
            assert_eq!(stored_weapon(stored_index(weapon) as usize), Some(weapon));
        }
    }
}
