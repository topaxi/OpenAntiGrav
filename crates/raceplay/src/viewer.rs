//! The replay viewer's rules: playing a recorded race back, seeking in it, and what it says when
//! the build no longer matches the recording (ADR-0087, decisions 3, 4 and 6).
//!
//! **Two races.** The race on screen is the ordinary one the loader built, with its scene, HUD
//! and camera; it is only ever moved by [`Viewer`] and drawn as any race is. The other is the
//! [`Timeline`]'s probe, which a worker thread feeds keyframes and which a seek restores from.
//! A seek puts a keyframe's state into the race on screen and runs the 60 ticks before the
//! target through `Race::tick`, so the camera spring, the exhaust trails and the particles have
//! settled by the target, as they have by any tick of a played race. Those ticks raise cues the
//! player must not hear; they are drained, and the caller rebuilds the continuous voices from
//! the target's state (`Audio::rebuild_race_sfx` in `oag-sound`).
//!
//! A photo's open is the exception ([`Viewer::drawn_whole`]): it runs every tick from 0, since
//! an engine plume or a hull shake remembers more than those 60
//! (`docs/ui/replays.md`, "A screenshot opens the viewer").
//!
//! **Nothing here writes a record or a ghost**, and nothing in a race watched this way can: the
//! race on screen stops recording before it is handed over ([`Viewer::begin`]).
//!
//! What a player sees while the opening pass has not yet cut the first keyframe (0.2 to 1.1 s,
//! the plans a keyframe carries): the grid at tick 0, held, with an empty bar. ADR-0087
//! decision 3's "plays from tick 0 at once" is not literally true, and the bar says so
//! ([`Viewer::opening`]).
//!
//! **Chosen, not measured:** the speeds, the skips and the layout of the screen.

use oag_replay::{Desync, Replay};

use crate::Race;
use crate::replay::apply_recorded;
use crate::timeline::{OpenError, Pass, Timeline};

/// Ticks drawn but silent before a seek's target, so the view has settled there.
pub const PRE_ROLL: u64 = 60;

/// How long one frame tick of a run-up ([`Viewer::drawn_whole`]) steps the race before it hands
/// the frame back: most of a 60 Hz tick, so the screen and the way out stay live.
const RUN_UP_SLICE: std::time::Duration = std::time::Duration::from_millis(12);

/// How far the skip buttons jump, in ticks (five seconds).
pub const SKIP: u64 = 300;

/// The playback speeds, as ticks per frame tick in sixteenths.
pub const SPEEDS: [u32; 4] = [8, 16, 32, 64];

/// Where playback stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The opening pass has not yet cut the first keyframe.
    Opening,
    /// Playing, or paused by the player.
    Ready,
    /// At the end of a recording that reproduced.
    Ended,
    /// At the last tick the build reproduces, in a recording it does not match past there, with
    /// no pose track to go on with.
    Stopped,
    /// Past the last tick the build reproduces, playing the recorded poses of every craft: a
    /// picture, with no HUD, weapons, pickups or effects (ADR-0087, decision 4).
    PoseView,
    /// The end of a pose track.
    PoseEnded,
}

/// What a frame tick of the viewer did, for the caller's sound and screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    /// Nothing moved.
    Still,
    /// The race stepped `ticks` drawn ticks forward, at the speed it plays: its cues are the
    /// sound of the race at that speed.
    Stepped(u32),
    /// The playhead jumped to a tick: every voice is rebuilt from the state there.
    Seeked,
}

/// A recording played back.
#[derive(Debug)]
pub struct Viewer {
    replay: Replay,
    timeline: Box<Timeline>,
    /// The tick the race on screen stands at.
    at: u64,
    playing: bool,
    speed: usize,
    /// Sixteenths of a tick owed at the current speed.
    owed: u32,
    started: bool,
    /// The tick playback opens on instead of playing from tick 0.
    start: Option<u64>,
    /// Whether playback stays paused on [`Self::start`] (a screenshot's tick).
    hold: bool,
    /// Whether the way to [`Self::start`] is drawn from tick 0 ([`Self::drawn_whole`]).
    whole: bool,
    /// How long one frame tick of that run steps for ([`RUN_UP_SLICE`]).
    slice: std::time::Duration,
    /// When that run began, while it is under way and the race on screen is between tick 0 and
    /// the start tick.
    running_up: Option<web_time::Instant>,
}

impl Viewer {
    /// Opens `replay` over the race `setup`, `view` and `modules` start and begins the opening
    /// pass.
    ///
    /// # Errors
    ///
    /// [`OpenError`]: the race cannot be started from the header, or it is not the recorded one
    /// (a tick-zero mismatch) and the file has no pose track to play instead.
    pub fn open(
        setup: crate::SimSetup,
        view: crate::ViewSetup,
        modules: crate::extensions::Prepared,
        replay: Replay,
    ) -> Result<Self, OpenError> {
        let timeline = Timeline::open(setup, view, modules, replay.clone())?;
        Ok(Self::over(replay, timeline))
    }

    /// [`Self::open`] in POSE VIEW from tick 0, for a recording whose race cannot be rebuilt
    /// ([`Timeline::open_poses_only`]).
    ///
    /// # Errors
    ///
    /// As [`Self::open`].
    pub fn open_poses_only(
        setup: crate::SimSetup,
        view: crate::ViewSetup,
        modules: crate::extensions::Prepared,
        replay: Replay,
    ) -> Result<Self, OpenError> {
        let timeline = Timeline::open_poses_only(setup, view, modules, replay.clone())?;
        Ok(Self::over(replay, timeline))
    }

    fn over(replay: Replay, timeline: Timeline) -> Self {
        Self {
            replay,
            timeline: Box::new(timeline),
            at: 0,
            playing: true,
            speed: 1,
            owed: 0,
            started: false,
            start: None,
            hold: false,
            whole: false,
            slice: RUN_UP_SLICE,
            running_up: None,
        }
    }

    /// Opens the viewer paused on `tick` (held inside the recording) instead of playing from
    /// tick 0: it reports [`State::Opening`] until the opening pass has built that far, then
    /// seeks there. A recording cut at `tick` opens on its last tick; the first play from there
    /// starts it over, as at any end.
    #[must_use]
    pub fn starting_at(mut self, tick: u64) -> Self {
        self.start = Some(tick);
        self.playing = false;
        self.hold = true;
        self
    }

    /// Reaches the start tick by running the race on screen through every tick from 0, a slice a
    /// frame tick, instead of restoring a keyframe [`PRE_ROLL`] ticks short of it: what only the
    /// picture holds (engine plumes, trails, particles, shake) is then what the recorded run had
    /// there. It reports [`State::Opening`] meanwhile and cannot be sought.
    #[must_use]
    pub fn drawn_whole(mut self) -> Self {
        self.whole = true;
        self
    }

    /// A run-up of one tick a frame tick, for a test to stand in the middle of one.
    #[cfg(test)]
    pub(crate) fn one_tick_a_slice(mut self) -> Self {
        self.slice = std::time::Duration::ZERO;
        self
    }

    /// Opens the viewer on `tick` (held inside the recording) and plays on from it: it reports
    /// [`State::Opening`] until the opening pass has built that far, then seeks there.
    #[must_use]
    pub fn resuming_at(mut self, tick: u64) -> Self {
        self.start = Some(tick);
        self
    }

    /// Makes the race on screen the recorded race at tick 0: the launch settings and seats the
    /// header names, no recording and no ghost. Called once, before the first frame.
    ///
    /// # Errors
    ///
    /// A launch setting this build does not know.
    pub fn begin(&self, race: &mut Race) -> anyhow::Result<()> {
        apply_recorded(race, &self.replay.header)?;
        race.stop_recording();
        Ok(())
    }

    /// The recording's length in ticks.
    #[must_use]
    pub fn ticks(&self) -> u64 {
        self.replay.ticks()
    }

    /// The tick the race on screen stands at.
    #[must_use]
    pub fn at(&self) -> u64 {
        self.at
    }

    /// Whether playback is running (not paused by the player).
    #[must_use]
    pub fn playing(&self) -> bool {
        self.playing
    }

    /// The speed in sixteenths of real time.
    #[must_use]
    pub fn speed(&self) -> u32 {
        SPEEDS[self.speed]
    }

    /// The tick the viewer was asked to open on, if it was ([`Self::starting_at`]).
    #[must_use]
    pub fn start(&self) -> Option<u64> {
        self.start
    }

    /// The header the recording carries.
    #[must_use]
    pub fn header(&self) -> &oag_replay::Header {
        &self.replay.header
    }

    /// The last tick that may be played: what the pass has built so far, which is all of the
    /// recording once it ends reproduced.
    pub fn built(&mut self) -> Option<u64> {
        self.timeline.prefix()
    }

    /// How the opening pass stands.
    pub fn pass(&mut self) -> Pass {
        self.timeline.pass()
    }

    /// The hash that stopped the pass, when the build does not reproduce the recording.
    pub fn mismatch(&mut self) -> Option<Desync> {
        match self.timeline.pass() {
            Pass::Desynced(desync) => Some(desync),
            _ => None,
        }
    }

    /// Whether the pass ended because this build stopped matching the recording: a stored hash
    /// disagreed, or an event of a kind a later build wrote came up. Either way the viewer plays
    /// what agrees and says so.
    pub fn stops_matching(&mut self) -> bool {
        matches!(self.timeline.pass(), Pass::Desynced(_) | Pass::Refused(_))
    }

    /// Whether the first keyframe is not yet in: the screen holds the grid and says so.
    pub fn opening(&mut self) -> bool {
        self.timeline.prefix().is_none() || (self.start.is_some() && !self.started)
    }

    /// Where playback stands.
    pub fn state(&mut self) -> State {
        let Some(built) = self.timeline.prefix() else {
            return State::Opening;
        };
        if self.start.is_some() && !self.started {
            return State::Opening;
        }
        match self.timeline.pass() {
            Pass::Desynced(_) | Pass::Refused(_) if self.at >= built => {
                match self.pose_end(built) {
                    Some(end) if self.at >= end => State::PoseEnded,
                    Some(_) => State::PoseView,
                    None => State::Stopped,
                }
            }
            Pass::Complete if self.at >= self.ticks() => State::Ended,
            _ => State::Ready,
        }
    }

    /// The last tick the pose track can show past `built`, when the build stopped matching and
    /// the file has a track that reaches beyond what plays: `None` otherwise.
    fn pose_end(&self, built: u64) -> Option<u64> {
        let track = self.replay.pose_track.as_ref()?;
        let end = track.last_tick().min(self.ticks());
        (end > built).then_some(end)
    }

    /// Whether the pose track ends before the recording does (the track is capped at an hour):
    /// its end is then named, not shown as the end of the replay.
    #[must_use]
    pub fn pose_track_is_short(&self) -> bool {
        self.replay
            .pose_track
            .as_ref()
            .is_some_and(|track| track.last_tick() < self.ticks())
    }

    /// Whether the playhead is in POSE VIEW or at the end of a pose track.
    pub fn in_pose_view(&mut self) -> bool {
        matches!(self.state(), State::PoseView | State::PoseEnded)
    }

    /// Plays or pauses; playing from the end plays from the start.
    pub fn toggle(&mut self, race: &mut Race) -> Moved {
        if self.playing {
            self.playing = false;
            return Moved::Still;
        }
        self.playing = true;
        if matches!(
            self.state(),
            State::Ended | State::Stopped | State::PoseEnded
        ) {
            return self.seek(race, 0);
        }
        Moved::Still
    }

    /// Plays or pauses without the seek to the start a play from the end makes: photo mode's
    /// playback, which stops where the recording does.
    pub fn set_playing(&mut self, playing: bool) {
        self.playing = playing;
        self.owed = 0;
    }

    /// The next speed, wrapping.
    pub fn faster(&mut self) {
        self.speed = (self.speed + 1) % SPEEDS.len();
        self.owed = 0;
    }

    /// One frame tick: starts playback when the first keyframe lands, and steps the race at the
    /// speed it plays.
    pub fn update(&mut self, race: &mut Race) -> Moved {
        if !self.started {
            // The pass first, then its prefix: the pass publishes its last prefix before it
            // says it has ended, so a pass read as ended has a prefix that is final. Read the
            // other way round, a pass that ends between the two reads leaves a stale prefix
            // short of the start, and the open falls back on a keyframe seek, whose 60 ticks
            // do not remember an engine plume.
            let running = self.timeline.pass() == Pass::Running;
            let Some(built) = self.timeline.prefix() else {
                return Moved::Still;
            };
            let wanted = self.start.unwrap_or(0).min(self.ticks());
            // A start tick waits for the pass to reach it; a pass that ended short of it
            // opens on the last tick that agrees.
            if self.whole && !self.run_up(race, wanted.min(built)) {
                return Moved::Still;
            }
            if built < wanted && running {
                return Moved::Still;
            }
            let ran = self.whole && self.at == wanted;
            if let Some(began) = self.running_up.take() {
                log::debug!(
                    "replay viewer: ran {} ticks from the start in {:.2?}",
                    self.at,
                    began.elapsed()
                );
            }
            self.started = true;
            // A press of play while the pass was still building must not leave it playing.
            if self.hold {
                self.playing = false;
            }
            return if ran {
                Moved::Seeked
            } else {
                self.seek(race, wanted)
            };
        }
        if !self.playing {
            return Moved::Still;
        }
        self.owed += SPEEDS[self.speed];
        let mut stepped = 0;
        while self.owed >= 16 {
            self.owed -= 16;
            if !self.step(race) {
                self.owed = 0;
                break;
            }
            stepped += 1;
        }
        if stepped > 0 {
            Moved::Stepped(stepped)
        } else {
            Moved::Still
        }
    }

    /// A slice of the run from tick 0 towards `to`, which the opening pass has built; `true`
    /// once the race on screen stands there.
    fn run_up(&mut self, race: &mut Race, to: u64) -> bool {
        if self.running_up.is_none() {
            self.seek(race, 0);
            self.running_up = Some(web_time::Instant::now());
        }
        let began = web_time::Instant::now();
        while self.at < to {
            self.advance_silently(race);
            if began.elapsed() >= self.slice {
                break;
            }
        }
        self.at >= to
    }

    /// [`Self::advance`] whose cues are dropped: the tick being replayed already sounded once.
    fn advance_silently(&mut self, race: &mut Race) {
        self.advance(race);
        drop(race.core.sim.drain_cues());
        drop(race.core.sim.drain_announcements());
        drop(race.core.sim.drain_class_announcements());
    }

    /// One drawn tick forward, if the pass has built it and the recording has it.
    fn step(&mut self, race: &mut Race) -> bool {
        let Some(built) = self.timeline.prefix() else {
            return false;
        };
        if self.at >= built.min(self.ticks()) {
            // Past what agrees: the recorded poses, when the build stopped matching and the
            // file has them.
            if self.stops_matching()
                && let Some(end) = self.pose_end(built)
                && self.at < end
            {
                self.at += 1;
                self.show_poses(race);
                return true;
            }
            return false;
        }
        self.advance(race);
        true
    }

    fn show_poses(&self, race: &mut Race) {
        if let Some(track) = &self.replay.pose_track {
            race.show_poses(track, self.at as f64);
        }
    }

    fn advance(&mut self, race: &mut Race) {
        for event in self.replay.events_at(self.at) {
            if race.core.sim.apply_event(event).is_err() {
                // The pass refuses an event this build does not apply before the prefix reaches
                // it, so a played tick never meets one.
                break;
            }
        }
        let was_finished = race.core.sim.finished();
        race.tick(&self.replay.inputs_at(self.at));
        // A state this race cannot take stops the opening pass before the prefix gets there.
        let _ = race.adopt_recorded(&self.replay, self.at, was_finished);
        self.at += 1;
    }

    /// Jumps the playhead to `tick` (held inside what is built): the keyframe at or before the
    /// 60 ticks before it, then those ticks drawn and silent.
    pub fn seek(&mut self, race: &mut Race, tick: u64) -> Moved {
        if self.running_up.is_some() {
            return Moved::Still;
        }
        let Some(built) = self.timeline.prefix() else {
            return Moved::Still;
        };
        let reach = self
            .pose_end(built)
            .filter(|_| self.stops_matching())
            .unwrap_or(built);
        let wanted = tick.min(reach).min(self.ticks());
        // The part that is state: to the last tick that agrees; the rest, if any, is pictures.
        let target = wanted.min(built);
        let from = target.saturating_sub(PRE_ROLL);
        if self.timeline.seek(from).is_err() {
            return Moved::Still;
        }
        race.restore_for_viewing(&self.timeline.probe().core.sim);
        self.at = self.timeline.tick();
        race.rewound_to(self.at);
        while self.at < target {
            self.advance_silently(race);
        }
        if wanted > target {
            self.at = wanted;
            self.show_poses(race);
        }
        self.owed = 0;
        Moved::Seeked
    }

    /// [`Self::seek`] by `delta` ticks from where the playhead stands.
    pub fn skip(&mut self, race: &mut Race, delta: i64) -> Moved {
        let target = self.at.saturating_add_signed(delta);
        self.seek(race, target)
    }
}
