//! A mixed room's recording and its playback: the inputs re-run on another title's copy are
//! another race, so the file also holds what the client took from the server
//! (`docs/architecture/adr/0131-a-mixed-races-replay-carries-the-servers-states.md`).
//!
//! What is stored is the server's state XORed with this copy's own
//! [`RaceSim::server_state`] after the same tick. The two copies differ by rounding, so most of
//! it is zeros, and playback computes the same own state by running the same tick.

use oag_replay::Replay;

use crate::server_state::StateError;
use crate::{Race, RaceSim};

/// The ticks in a row a recording may run on its own copy, apart from the server's, before it
/// stops being the race that was raced. Chosen, not measured: a second, above the quarter of a
/// second of states a client keeps and far above what a lossy link drops in a row, and below a
/// reconnect.
#[cfg(feature = "view")]
pub(crate) const MOST_UNHEARD_TICKS: u32 = 60;

/// `record` against `own`, its own inverse: as long as `record`, with `own` read as zeros past
/// its end.
fn against(record: &[u8], own: &[u8]) -> Vec<u8> {
    record
        .iter()
        .enumerate()
        .map(|(at, byte)| byte ^ own.get(at).copied().unwrap_or(0))
        .collect()
}

impl RaceSim {
    /// Takes the state `replay` holds for tick index `at`, after this race ran that tick.
    /// Nothing for a tick with none, which is every tick of an ordinary recording.
    ///
    /// # Errors
    ///
    /// As [`Self::adopt_server_state`]: the file's bytes are a stranger's.
    pub fn adopt_recorded_state(&mut self, replay: &Replay, at: u64) -> Result<(), StateError> {
        let Some(record) = replay.states.get(at) else {
            return Ok(());
        };
        let state = against(record, &self.server_state());
        self.adopt_server_state(&state)
    }
}

impl Race {
    /// [`RaceSim::adopt_recorded_state`] for a race a player watches: a finish the own tick
    /// saw and the state does not, or the other way round, takes its results board again, as a
    /// live client's does. `was_finished` is [`RaceSim::finished`] before the tick ran.
    ///
    /// # Errors
    ///
    /// As [`RaceSim::adopt_recorded_state`].
    pub fn adopt_recorded(
        &mut self,
        replay: &Replay,
        at: u64,
        was_finished: bool,
    ) -> Result<(), StateError> {
        if replay.states.is_empty() {
            return Ok(());
        }
        self.core.sim.adopt_recorded_state(replay, at)?;
        if !self.core.sim.finished() {
            self.core.discard_unfinished_results();
        } else if !was_finished {
            self.core.recapture_results();
        }
        Ok(())
    }

    /// A mixed room's client's confirmed tick: [`Race::tick_sim_only`], then the server's
    /// `state` of it when one was heard, then the recording takes the tick as it now stands.
    ///
    /// `server_hash` is the server's hash of its own state. A copy that arrives at it by itself
    /// is the server's copy: it adopts nothing, since a state leaves out what a race never
    /// reads again (a spent shot's slot) and the hash still covers, and its recording is an
    /// ordinary one.
    ///
    /// The results board is the caller's to take.
    ///
    /// # Errors
    ///
    /// As [`RaceSim::adopt_server_state`]; the tick has run and is recorded either way.
    pub fn tick_adopting(
        &mut self,
        inputs: &oag_gameplay::PlayerInputs,
        state: Option<&[u8]>,
        server_hash: u64,
    ) -> Result<(), StateError> {
        self.tick_sim_only(inputs);
        let apart = self.core.sim.state_hash() != server_hash;
        let state = state.filter(|_| apart);
        let own = state.map(|_| self.core.sim.server_state());
        let adopted = state.map_or(Ok(()), |state| self.core.sim.adopt_server_state(state));
        #[cfg(feature = "view")]
        {
            crate::stage::stage!(self).record_tick(&self.core, inputs);
            let record = own
                .zip(state)
                .filter(|_| adopted.is_ok())
                .map(|(own, state)| against(state, &own));
            self.replay.note_state(record.as_deref(), apart);
        }
        #[cfg(not(feature = "view"))]
        let _ = own;
        adopted
    }
}

#[cfg(all(test, feature = "view"))]
mod tests;
