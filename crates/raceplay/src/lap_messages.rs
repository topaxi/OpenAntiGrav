//! The three message lines the original raises at a lap crossing: a perfect
//! lap, a new lap record and the final lap.
//!
//! The law is the lap code's ORing one bit each into the flag word the HUD's
//! message drain reads: Pulse's `Craft_UpdateLapProgress` (`0x08842a18`) into
//! `Hud_UpdateMessages`, Pure's `0x08927a00`-ish into `0x0881f2ec`, HD's
//! `0x000e4a30` into `0x00091d20`; see each binary's `hud-message-triggers.md`
//! under `docs/ghidra/functions/`. All three are the *player's* craft only and
//! none fires on the finishing crossing. The ids are the title's own
//! ([`oag_title::lap_hud::LapHud`]): Pulse and HD `IG_HUD_*`, Pure
//! `HUD_<English>`.
//!
//! Render-side: nothing here is in the hashed world.

#[cfg(feature = "view")]
use crate::RaceView;
#[cfg(feature = "view")]
use crate::SimRace;
use oag_title::lap_hud::{LapHud, RaceClass, RaceVoices};

/// What a tick's lap update said, as far as these lines care.
#[derive(Debug, Clone, Copy, Default)]
pub struct LapEdge {
    /// A lap was completed this tick (the first crossing is not one).
    pub completed: bool,
    /// That crossing also ended the race.
    pub finished: bool,
    /// The lap now being driven, 1-based.
    pub lap: u32,
    /// The lap count the race ends after.
    pub laps_target: Option<u32>,
    /// The completed lap's time, in ticks.
    pub lap_ticks: Option<u32>,
    /// The player's best lap this race, in ticks, this one included.
    pub best_lap_ticks: Option<u32>,
}

/// The player's per-lap state for the three lines.
#[derive(Debug, Clone, Copy)]
pub struct LapWatch {
    /// The title's ids and its one mode rule.
    hud: LapHud,
    /// The stored best lap for this circuit, mode and class as it stood at
    /// load, in ticks. `None` is "no record yet", which never announces.
    stored_best_ticks: Option<u32>,
    /// A wall was hit since the last completed lap (`craft+0x860 & 0x20`).
    /// Cleared on a completed lap and **not** on the first crossing, so lap 1's
    /// verdict includes the drive from the grid to the line.
    dirty: bool,
    /// The time of a lap that completed on a tick since the last
    /// [`Self::take_new_best`] and was the race's best (`craft+0x7024 == lap`
    /// on HD, where the Speed Lap medal block reads it).
    new_best: Option<u32>,
}

impl LapWatch {
    /// A watch comparing laps against `stored_best_ticks`, raising the title's
    /// own ids.
    #[must_use]
    pub fn new(hud: LapHud, stored_best_ticks: Option<u32>) -> Self {
        Self {
            hud,
            stored_best_ticks,
            dirty: false,
            new_best: None,
        }
    }

    /// Forgets the stored best lap: nothing is announced as a record from here on.
    pub fn forget_stored_best(&mut self) {
        self.stored_best_ticks = None;
    }

    /// The lap that just became the race's best, once.
    pub fn take_new_best(&mut self) -> Option<u32> {
        self.new_best.take()
    }

    /// The title's Speed Lap medal rule, when its executable has one.
    #[must_use]
    pub fn speed_lap_medal(&self) -> Option<oag_title::lap_hud::SpeedLapMedal> {
        self.hud.speed_lap_medal
    }

    /// One tick: `hit` is whether the craft scraped a wall that nothing
    /// absorbed and `time_trial` whether the mode is Time Trial. Returns the ids
    /// to raise, in drain order.
    pub fn observe(&mut self, hit: bool, time_trial: bool, edge: LapEdge) -> Vec<&'static str> {
        self.dirty |= hit;
        let mut out = Vec::new();
        if !edge.completed {
            return out;
        }
        let perfect = !self.dirty;
        self.dirty = false;
        if edge.lap_ticks.is_some() && edge.best_lap_ticks == edge.lap_ticks {
            self.new_best = edge.lap_ticks;
        }
        if edge.finished {
            return out;
        }
        if perfect {
            out.push(self.hud.perfect_lap);
        }
        // `FUN_08808bec`: strictly under a stored, nonzero record, in
        // centiseconds, and the best lap of this race.
        if let (Some(ticks), Some(stored)) = (edge.lap_ticks, self.stored_best_ticks)
            && (self.hud.record_line_in_time_trial || !time_trial)
            && centis(ticks) != 0
            && centis(ticks) < centis(stored)
            && edge.best_lap_ticks == Some(ticks)
        {
            out.push(self.hud.new_lap_record);
        }
        if edge.laps_target == Some(edge.lap) {
            out.push(self.hud.final_lap);
        }
        out
    }
}

impl LapWatch {
    /// The announcer cue that goes with a raised line, when the title plays one
    /// ([`oag_title::lap_hud::LapVoices`] and [`oag_title::lap_hud::RaceVoices`]). The latter's
    /// perfect-lap and record lines are silent with `multiplayer`
    /// (`docs/ghidra/functions/vita-2048-eu-v104/race-voices.md`, "The lap lines").
    #[must_use]
    pub fn voice(
        &self,
        id: &str,
        mode: oag_race::Mode,
        multiplayer: bool,
    ) -> Option<oag_gameplay::cue::Cue> {
        use oag_gameplay::cue::{Cue, RaceVoice};
        let streamed =
            |line: fn(RaceVoices) -> &'static [RaceClass]| !multiplayer && self.speaks(line, mode);
        if id == self.hud.perfect_lap
            && (self.hud.voices.perfect_lap.is_some() || streamed(|v| v.perfect_lap))
        {
            Some(Cue::PerfectLap)
        } else if id == self.hud.new_lap_record
            && (self.hud.voices.new_lap_record.is_some() || streamed(|v| v.new_lap_record))
        {
            Some(Cue::NewLapRecord)
        } else if id == self.hud.final_lap && self.speaks(|v| v.final_lap, mode) {
            Some(Cue::RaceVoice(RaceVoice::FinalLap))
        } else {
            None
        }
    }

    /// The line for the race ending, where `mode` posts one.
    #[must_use]
    pub fn complete_voice(&self, mode: oag_race::Mode) -> Option<oag_gameplay::cue::Cue> {
        use oag_gameplay::cue::{Cue, RaceVoice};
        self.speaks(|v| v.complete, mode)
            .then_some(Cue::RaceVoice(RaceVoice::Complete))
    }

    /// The line for finishing `place`th, where `mode` posts one.
    #[must_use]
    pub fn place_voice(&self, mode: oag_race::Mode, place: u8) -> Option<oag_gameplay::cue::Cue> {
        use oag_gameplay::cue::{Cue, RaceVoice};
        self.speaks(|v| v.place, mode)
            .then(|| RaceVoice::of_place(place))
            .flatten()
            .map(Cue::RaceVoice)
    }

    fn speaks(&self, line: fn(RaceVoices) -> &'static [RaceClass], mode: oag_race::Mode) -> bool {
        self.hud
            .race_voices
            .zip(race_class(mode))
            .is_some_and(|(voices, class)| line(voices).contains(&class))
    }
}

/// The announcer's event class for `mode`. A mode no 2048 event runs has none, and hears
/// nothing (`docs/ghidra/functions/vita-2048-eu-v104/race-voices.md`, "Modes").
fn race_class(mode: oag_race::Mode) -> Option<RaceClass> {
    use oag_race::Mode;
    match mode {
        Mode::SingleRace => Some(RaceClass::Race),
        Mode::TimeTrial | Mode::SpeedLap => Some(RaceClass::Trial),
        Mode::Eliminator => Some(RaceClass::Elimination),
        Mode::Zone => Some(RaceClass::Zone),
        Mode::Detonator | Mode::ZoneBattle => Some(RaceClass::Combat),
        _ => None,
    }
}

fn centis(ticks: u32) -> u64 {
    u64::from(ticks) * 100 / 60
}

#[cfg(test)]
mod tests;

#[cfg(feature = "view")]
impl RaceView {
    /// Raises the lap-crossing lines for this tick's lap update. `hit` is a wall
    /// scrape nothing absorbed (the original's `0x20` bit is set on the
    /// collision-damage path and not on the shield's, `shield-pickup.md`).
    pub(super) fn raise_lap_messages(
        &mut self,
        core: &SimRace,
        cues: &mut Vec<oag_gameplay::cue::CueEvent>,
        slot: usize,
        outcome: &oag_race::Outcome,
        hit: bool,
    ) {
        let state = core.sim.world.race[slot];
        let Some(watch) = self.huds[slot].lap_watch.as_mut() else {
            return;
        };
        let edge = LapEdge {
            completed: outcome.lap_completed,
            finished: outcome.finished,
            lap: state.lap,
            laps_target: state.laps_target,
            lap_ticks: outcome.lap_ticks,
            best_lap_ticks: state.best_lap_ticks,
        };
        let time_trial = core.sim.world.mode() == oag_race::Mode::TimeTrial;
        let raised = watch.observe(hit, time_trial, edge);
        let multiplayer = core.sim.people() > 1 || core.outcome.seat.is_some();
        for id in raised {
            // The voice is queued on the crossing tick, not when the slot gate
            // lets the line show: both originals play it where the bit is read
            // (Pulse `FUN_08829778`, HD's drain), chosen per seat.
            if let Some(cue) = self.huds[slot]
                .lap_watch
                .as_ref()
                .and_then(|w| w.voice(id, core.sim.world.mode(), multiplayer))
                .filter(|_| self.lap_voices_on)
            {
                cues.push(oag_gameplay::cue::CueEvent::new(cue, slot));
            }
            self.huds[slot].messages.push(id, true);
        }
    }

    /// Posts the race-over line, once, on the tick the race finishes
    /// ([`RaceSim::finished`]).
    pub(super) fn raise_race_over(&self, core: &mut SimRace, was_finished: bool) {
        if was_finished || !core.sim.finished() || !self.lap_voices_on {
            return;
        }
        let slot = core.player_slot();
        if let Some(cue) = self.huds[slot]
            .lap_watch
            .as_ref()
            .and_then(|watch| watch.complete_voice(core.sim.world.mode()))
        {
            core.sim
                .cues
                .push(oag_gameplay::cue::CueEvent::new(cue, slot));
        }
    }
}
