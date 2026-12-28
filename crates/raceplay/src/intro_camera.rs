//! The pre-race flyby: the circuit's own camera animation, played before the countdown.
//!
//! **Pulse off a PSP disc, and Wipeout HD with most of its numbers chosen** (see
//! [`oag_title::pre_race`] for which numbers are which): the rules below are Pulse's measured
//! ones, and each title's own are its `PreRace` data. Before a race the
//! original's `RaceMode_UpdateIntro` (`0x08829e6c`) runs a substate machine whose first
//! working substate is a *camera pass*: the render view is the `gridCamera` in the circuit's
//! `start_grid.vex`, and `grid_camera1`'s keyed animation flies it round the circuit for
//! `AnimEnd` seconds (25 on most circuits) behind the track-description panel. Then the
//! ordinary start runs: the same 272 ticks to green that a skipped flyby has always had. The
//! reading and the captures are
//! [`race-intro.md`](../../../../docs/ghidra/functions/psp-pulse-usa/race-intro.md) and
//! [`docs/gameplay/race-intro.md`](../../../../docs/gameplay/race-intro.md); the pose is
//! [`oag_vex::grid_camera`].
//!
//! # What is ported
//!
//! | Rule | Source |
//! | --- | --- |
//! | the camera is `grid_camera1`'s world pose, vertical field the title's `fov_degrees` | measured, two circuits, to `3e-4` |
//! | the pose is the animation's as of the **previous** tick | measured: against the same tick the median error is `0.74` units, one tick back `5e-5` |
//! | the animation holds its first frame for the title's hold ticks, then plays at the tick rate | measured on three runs (the animation clock first non-zero at tick 29 each time), and read: the camera node waits `1.0` s of its own clock, which runs two `dt` a tick |
//! | the flyby ends when the animation reaches `AnimEnd`, or when [`Button::Cross`] is **held** | read (`GridCamera_Progress`, the `Input_IsHeld(5)` test) and measured: the animation ended at `24.99` s of `25.0`, and a held cross ended it as soon as the lock lifted |
//! | neither can end it before the title's lock ticks have passed | read (`+0x1a04`, a counter from 60) and measured (it reads `57` at the third tick and `0` from the sixtieth) |
//! | the world does not tick meanwhile: the countdown's 272 ticks start when the flyby ends | measured: the race clock reads zero and the mode state `0` throughout, and the first state after the flyby is the one a skip always reached |
//! | the circuit's voice-over starts on the tick the lock counter reaches zero and stops when the flyby ends | read (`MusicPlayer_StartPreRaceDialogue` after the counter's last decrement, `MusicPlayer_Stop` in the exit branch) |
//! | the draws are masked by the one section under the camera, wherever it flies | read (`FUN_08882cbc`) and measured on two whole flybys ([`Race::flyby_camera_section`]) |
//! | the HUD is hidden through the flyby and for the title's HUD delay ticks after it | read (`g_hud+0x2c` flags, cleared at the intro's start and set when its `0.5` s fade-out substate ends) and seen: no HUD at tick 30, HUD at tick 60 |
//!
//! # What is chosen, not measured
//!
//! - **The world sits still at its first tick.** The original *does* tick during the flyby (the
//!   craft hover-settle over about 40 ticks, then sit), and our world holds its placement pose
//!   instead - which keeps every tick count a golden hash or a replay was written against.
//!   Height only: the settled craft is about two units above the placement pose on `16_Track`.
//! - **A cut is every one-frame translation key pair** ([`oag_vex::grid_camera`]).
//! - **The scenery's animation clock is the world's tick**, so it holds still under the
//!   flyby; the original's runs on.
//! - **The panel's leave starts on the tick the flyby ends**; the original's started one or two
//!   ticks after its substate changed. The panel itself is [`oag_ui_screens::track_panel`].
//!
//! # What is not ported
//!
//! The Demo mode's automatic skip, the unread byte at mode object `+0x40` that also ends a flyby
//! without a held button, and the SFX fade-in the original starts at the counter's `0x28`
//! (`FUN_0893a958`; the flyby here runs no race sounds, so there is nothing to fade).

use super::*;

use log::debug;
use oag_core::math::Mat3;
use oag_gameplay::PlayerInputs;
use oag_gameplay::input::Button;
use oag_title::pre_race::{Ending, PreRace, Skip};
use oag_vex::grid_camera::GridCamera;

/// Where the flyby is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Loaded, not started: the race draws as it always did.
    Dormant,
    /// Playing.
    Playing,
    /// Over, by running out or by a held button.
    Finished,
}

/// What the flyby asks of the audio, once per tick it happens on. A per-tick output like a sound
/// cue: nothing here is `World` state.
#[derive(Debug, Clone, PartialEq)]
pub enum IntroCue {
    /// Play this archive entry (the circuit's voice-over) through the music player.
    Start(String),
    /// Stop whatever the flyby started.
    Stop,
    /// Snap the sound effects to silence (`Audio_SetSfxFadeTarget(0)`).
    SilenceEffects,
    /// Start the effects fade-in from silence, `per_tick` more gain on each tick after this one
    /// (`Audio_StartSfxFadeIn`).
    FadeInEffects {
        /// The gain added per tick.
        per_tick: f32,
    },
}

/// What one tick of the flyby's clock says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Beat {
    /// Still playing: draw the camera as of this animation time, seconds.
    Show(f32),
    /// Over this tick: draw the chase camera.
    Over,
}

/// The flyby's clock, with no camera in it: when the animation starts and when it may end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timeline {
    /// `AnimEnd`, seconds.
    length: f32,
    /// Ticks run.
    tick: u32,
    /// The title's hold, lock and ending.
    rule: &'static PreRace,
}

impl Timeline {
    /// A clock for a flyby `length` seconds long under `rule`.
    #[must_use]
    pub fn new(length: f32, rule: &'static PreRace) -> Self {
        Self {
            length,
            tick: 0,
            rule,
        }
    }

    /// The animation's clock at tick `k`, seconds: zero for the hold, then one `dt` a tick,
    /// wrapping at `AnimEnd` for a flyby only a skip ends.
    fn animation_seconds(&self, k: u32, dt: f32) -> f32 {
        let seconds = k.saturating_sub(self.rule.hold_ticks.value) as f32 * dt;
        match self.rule.ending.value {
            Ending::AtAnimationEnd => seconds,
            Ending::OnlyBySkip => seconds % self.length,
        }
    }

    /// Ticks the HUD stays hidden once it is over.
    #[must_use]
    pub fn hud_delay(&self) -> u64 {
        u64::from(self.rule.hud_delay_ticks.value)
    }

    /// Ticks run so far.
    #[must_use]
    pub fn ticks(&self) -> u32 {
        self.tick
    }

    /// One tick: whether to show a pose, and as of when, or that the flyby ends.
    ///
    /// It ends once the lock has passed and the animation has reached its end (where the title
    /// ends that way), or has started and `skip` is true. The pose is the animation's as of the
    /// tick before.
    pub fn step(&mut self, skip: bool, dt: f32) -> Beat {
        let k = self.tick;
        self.tick += 1;
        let seconds = self.animation_seconds(k, dt);
        let ran_out = self.rule.ending.value == Ending::AtAnimationEnd && seconds >= self.length;
        let started = k >= self.rule.hold_ticks.value;
        if k >= self.rule.lock_ticks.value && (ran_out || (started && skip)) {
            return Beat::Over;
        }
        Beat::Show(self.animation_seconds(k.saturating_sub(1), dt))
    }
}

/// The flyby's own state. View-side: nothing here reaches the simulation or its hash.
#[derive(Debug, Clone)]
pub struct IntroCamera {
    grid: GridCamera,
    rule: &'static PreRace,
    /// Whether the skip button was down on the previous tick, for a title that skips on a press.
    held_before: bool,
    phase: Phase,
    timeline: Timeline,
    /// How many times the picture has jumped: each key-pair cut, and the flyby ending.
    cuts: u32,
    /// The animation time shown on the previous tick, so a cut is a step across a key pair.
    last_shown: Option<f32>,
    /// A pointer press asked to skip. It stands in for a held Cross and **stays held until the
    /// lock lifts**: a tap is one tick long and the lock is 60, so an edge alone would miss it.
    skip_requested: bool,
    /// The voice-over's archive entry, where the title plays one.
    voice: Option<String>,
    /// Audio calls raised and not yet taken, in order.
    cues: Vec<IntroCue>,
}

impl IntroCamera {
    /// A dormant flyby over `grid`.
    #[must_use]
    pub fn new(grid: GridCamera, rule: &'static PreRace) -> Self {
        let timeline = Timeline::new(grid.length(), rule);
        Self {
            grid,
            rule,
            held_before: true,
            phase: Phase::Dormant,
            timeline,
            cuts: 0,
            last_shown: None,
            skip_requested: false,
            voice: None,
            cues: Vec::new(),
        }
    }

    /// Gives the flyby the voice-over entry it starts, or none.
    #[must_use]
    pub fn with_voice(mut self, entry: Option<String>) -> Self {
        self.voice = entry;
        self
    }

    /// Whether the title's rule has the race's sound effects sound under the flyby: it fades them in.
    #[must_use]
    pub fn plays_race_sounds(&self) -> bool {
        self.rule.effects_fade_in.is_some()
    }

    /// Whether only a skip ends this flyby: its animation repeats until someone presses.
    #[must_use]
    pub fn ends_only_by_skip(&self) -> bool {
        self.rule.ending.value == Ending::OnlyBySkip
    }

    /// Whether the flyby is on screen.
    #[must_use]
    pub fn playing(&self) -> bool {
        self.phase == Phase::Playing
    }

    /// Whether it has been and gone.
    #[must_use]
    pub fn finished(&self) -> bool {
        self.phase == Phase::Finished
    }

    /// How many times the picture has jumped. See [`crate::RaceView::camera_cuts`].
    #[must_use]
    pub fn cuts(&self) -> u32 {
        self.cuts
    }

    /// Ticks run so far.
    #[must_use]
    pub fn ticks(&self) -> u32 {
        self.timeline.ticks()
    }

    /// Ticks the HUD stays hidden after the flyby: the title's own.
    #[must_use]
    pub fn hud_delay(&self) -> u64 {
        self.timeline.hud_delay()
    }

    /// A pointer press: skip as a held Cross would, as soon as the lock allows.
    pub fn request_skip(&mut self) {
        self.skip_requested = true;
    }

    /// Starts it. A no-op once started.
    pub fn begin(&mut self) {
        if self.phase == Phase::Dormant {
            self.phase = Phase::Playing;
            self.timeline = Timeline::new(self.grid.length(), self.rule);
        }
    }

    /// One tick. The pose to draw from, or `None` once the flyby is over - the tick it ends on
    /// already shows the chase camera.
    pub fn step(&mut self, skip_held: bool, dt: f32) -> Option<CameraOverride> {
        if self.phase != Phase::Playing {
            return None;
        }
        let pressed = skip_held && !self.held_before;
        self.held_before = skip_held;
        let skip = match self.rule.skip.value {
            Skip::Held => skip_held,
            Skip::Press => pressed,
        };
        // Tick 0 is the intro's substate 0; the lock counter then counts 59 down to 0 over the
        // next 60 ticks and reads zero on tick `lock_ticks`. The voice starts in that call,
        // before the exit test: a flyby that ends on the same tick (a held Cross) starts and
        // stops it in one call, so it is never heard.
        let k = self.timeline.ticks();
        let beat = self.timeline.step(skip || self.skip_requested, dt);
        // The effects go silent in the intro's first call and the fade-in starts when the counter
        // reads its value, both before the exit test, so a skip cannot cut the fade short.
        if let Some((start, per_tick)) = self.rule.effects_fade_start() {
            if k == 0 {
                self.cues.push(IntroCue::SilenceEffects);
            }
            if k == start {
                self.cues.push(IntroCue::FadeInEffects { per_tick });
            }
        }
        if let Some(entry) = &self.voice {
            match beat {
                Beat::Over if k > self.rule.lock_ticks.value => self.cues.push(IntroCue::Stop),
                Beat::Show(_) if k == self.rule.lock_ticks.value => {
                    self.cues.push(IntroCue::Start(entry.clone()));
                }
                _ => {}
            }
        }
        let shown = match beat {
            Beat::Over => {
                self.phase = Phase::Finished;
                self.cuts = self.cuts.wrapping_add(1);
                return None;
            }
            Beat::Show(seconds) => seconds,
        };
        if let Some(last) = self.last_shown
            && self.grid.cuts_between(last, shown)
        {
            self.cuts = self.cuts.wrapping_add(1);
        }
        self.last_shown = Some(shown);
        let pose = self.grid.pose_at(shown);
        let [right, up, back] = pose.rows.map(Vec3::from_array);
        Some(CameraOverride {
            eye: Vec3::from_array(pose.eye),
            orientation: Quat::from_mat3(&Mat3::from_cols(right, up, back)),
            fov_deg: Some(self.rule.fov_degrees.value),
            shape: None,
        })
    }
}

impl Race {
    /// Starts the pre-race flyby, where the circuit has one and nothing else is imposing a
    /// camera. Returns whether it is now playing.
    ///
    /// **Called by the windowed session and by nothing else**: a headless run, a capture and every
    /// test drive [`Race::tick`] from tick 0 and never see a flyby.
    pub fn begin_intro(&mut self) -> bool {
        let free = self.imposed().is_none();
        match &mut self.rig_mut().intro {
            Some(intro) if free => {
                let was = intro.playing();
                intro.begin();
                if intro.playing() && !was {
                    debug!("pre-race flyby: begins");
                }
                intro.playing()
            }
            _ => false,
        }
    }

    /// Whether there is a flyby that has not yet played out: dormant or playing, with no pose
    /// imposed from outside. What the session asks before [`Self::begin_intro`].
    #[must_use]
    pub fn intro_to_play(&self) -> bool {
        #[cfg(feature = "view")]
        let free = self.view.camera_override.is_none();
        #[cfg(not(feature = "view"))]
        let free = self.camera.imposed_pose.is_none();
        self.rig()
            .intro
            .as_ref()
            .is_some_and(|intro| !intro.finished() && (intro.playing() || free))
    }

    /// The archive entry of the voice-over the flyby will start, for the session to have decoded
    /// before the flyby reaches it.
    #[must_use]
    pub fn intro_voice_entry(&self) -> Option<&str> {
        self.rig().intro.as_ref()?.voice.as_deref()
    }

    /// Whether the flyby's title has the race's sound effects sound under it
    /// ([`IntroCamera::plays_race_sounds`]).
    #[must_use]
    pub fn intro_plays_race_sounds(&self) -> bool {
        self.rig()
            .intro
            .as_ref()
            .is_some_and(IntroCamera::plays_race_sounds)
    }

    /// Takes the audio calls the flyby has raised since the last call, in order.
    pub fn take_intro_cues(&mut self) -> Vec<IntroCue> {
        self.rig_mut()
            .intro
            .as_mut()
            .map_or_else(Vec::new, |intro| std::mem::take(&mut intro.cues))
    }

    /// Whether the flyby is one nothing but a skip ends (HD's repeats until a press), so a run
    /// with nobody to press would wait on it for ever.
    #[must_use]
    pub fn intro_ends_only_by_skip(&self) -> bool {
        self.rig()
            .intro
            .as_ref()
            .is_some_and(IntroCamera::ends_only_by_skip)
    }

    /// A pointer press on the flyby: skips it as a held Cross does, as soon as the lock lifts.
    /// The pointer's half of the panel's input - the panel itself has no button to press.
    pub fn skip_intro(&mut self) {
        if let Some(intro) = &mut self.rig_mut().intro {
            intro.request_skip();
        }
    }

    /// Ticks the flyby has run, whether it is still playing or has ended.
    #[must_use]
    pub fn intro_ticks(&self) -> u32 {
        self.rig().intro.as_ref().map_or(0, IntroCamera::ticks)
    }

    /// One flyby tick that no input can change: nobody's Cross or click skips it, so it plays
    /// its authored length. A flyby only a skip ends (HD's repeats) is skipped by the run
    /// itself once it has run `skip_after` ticks, the same tick every time.
    pub fn tick_intro_unattended(&mut self, skip_after: u32) {
        if self.intro_ends_only_by_skip() && self.intro_ticks() >= skip_after {
            self.skip_intro();
        }
        self.tick_intro(&PlayerInputs::none());
    }

    /// One flyby tick, in place of [`Race::tick`]. The flyby is skipped while **any person who
    /// flies** (any seat, in any window) holds [`Button::Cross`]: it is one race state, so one
    /// person's skip ends it for everyone (chosen, not measured).
    pub fn tick_intro(&mut self, inputs: &PlayerInputs) {
        // Before the flyby moves the camera - see `between_ticks`.
        #[cfg(feature = "view")]
        self.view.capture_poses(&self.core);
        let world = &self.core.sim.world;
        let held = (0..world.ship_count.into())
            .filter(|&slot| world.person_flown(slot))
            .chain([world.primary_slot()])
            .any(|slot| inputs.get(slot).buttons.is_held(Button::Cross));
        let dt = self.core.sim.dt;
        let Some(intro) = &mut self.rig_mut().intro else {
            return;
        };
        let was = intro.playing();
        let pose = intro.step(held, dt);
        let ended = was && !intro.playing();
        let ticks = intro.ticks();
        *self.imposed() = pose;
        if ended {
            debug!(
                "pre-race flyby: ends after {} tick(s){}",
                ticks,
                if held { ", Cross held" } else { "" }
            );
            // `RaceMode_UpdateIntro` starts `ScreenFlash` kind 10 as its camera substate ends:
            // 0.7 s of white, its keys and duration the executable's (no falloff). The flash
            // advances on the race ticks that follow. Pulse PSP's node only (`screen_flash`).
            #[cfg(feature = "view")]
            self.view.start_flash(oag_fx::flash::INTRO_END, Vec3::ZERO);
            #[cfg(not(feature = "view"))]
            self.fx.weapons.flash(oag_fx::flash::INTRO_END, Vec3::ZERO);
        }
    }

    /// The key the motion blur's previous-tick snapshot is promoted on: the world's tick plus the
    /// flyby's ticks, so the blur keeps measuring one-tick travel while the world is held.
    ///
    /// Keyed on [`World::tick`] alone it would never promote during the flyby (the world sits at
    /// tick 0), and every frame of it would be blurred against the first.
    #[must_use]
    pub fn motion_tick(&self) -> u64 {
        self.core.sim.world.tick
            + self
                .rig()
                .intro
                .as_ref()
                .map_or(0, |i| u64::from(i.ticks()))
    }

    /// Where the track-description panel is, while it is on screen: up through the flyby, then
    /// fading out as the chase view returns. `None` before the flyby, with none, and once it has
    /// faded. The panel's own timing is [`oag_ui_screens::track_panel`]; the clock is the 60 Hz tick.
    #[must_use]
    #[cfg(all(feature = "camera", feature = "hud", feature = "endrace-pages"))]
    pub fn track_panel_progress(&self) -> Option<oag_ui_screens::track_panel::Progress> {
        let intro = self.rig().intro.as_ref()?;
        let tick = 1.0 / 60.0;
        let progress = oag_ui_screens::track_panel::Progress {
            entered: intro.ticks() as f32 * tick,
            left: match intro {
                intro if intro.playing() => None,
                intro if intro.finished() => Some(self.core.sim.world.tick as f32 * tick),
                _ => return None,
            },
        };
        progress.visible().then_some(progress)
    }

    /// Whether the lone view's HUD is bare: looking back where the title's
    /// `PlayerStatus_Update` clears the HUD's visible bit
    /// (`oag_title::RaceDefaults::look_back_hides_hud`), so the pictures that are no part of the
    /// readout (the start's models and word, the medals) stay off too. Never under a split.
    #[must_use]
    pub fn hud_bare(&self) -> bool {
        #[cfg(feature = "view")]
        let back = self.view.viewport_count() <= 1 && self.looks_back();
        #[cfg(not(feature = "view"))]
        let back = self.looking_back();
        self.rig().look_back_hides_hud && back
    }

    /// Whether the HUD is drawn: not through the flyby, not for [`IntroCamera::hud_delay`] ticks of
    /// the race after it, and not before the race is released where the title's mode holds it
    /// until then (`oag_title::RaceDefaults::hud_waits_for_go`; HD's Zone,
    /// `docs/ghidra/functions/ps3-hdfury-eu/hud-start-gate.md`). A capture that imposes a HUD state
    /// ([`crate::CaptureHud`]) depicts a frame with that HUD on screen, so the release gate leaves it
    /// alone.
    ///
    /// **Looking back is not asked here.** Each view's readout answers for it
    /// ([`oag_hud::Readout::hud_bare`]), so the name tags, the touch buttons and the other
    /// views of a split stay.
    #[must_use]
    pub fn hud_shown(&self) -> bool {
        // A Zone craft's end hides the HUD at the blast (`zone-destroy.md`, row Z9: the race
        // manager clears its bits on leaving the racing phase).
        #[cfg(feature = "view")]
        let zone_over = self.view.zone_end_age().is_some();
        #[cfg(not(feature = "view"))]
        let zone_over = true;
        if self.core.sim.zone_end().is_some() && zone_over {
            return false;
        }
        // A Detonator craft's blast hides it the same way while the end plays.
        if self.core.sim.detonator_ending(self.core.player_slot()) {
            return false;
        }
        #[cfg(feature = "view")]
        let posed = self.view.capture_hud.is_some();
        #[cfg(not(feature = "view"))]
        let posed = false;
        if self.rig().hud_waits_for_go
            && !posed
            && oag_race::RaceState::thrust_gated(self.core.sim.world.tick)
        {
            return false;
        }
        // **One answer for the whole screen under a split**: the primary's
        // flyby and `hud_delay` gate every view's HUD, since the other views
        // have no flyby of their own. Chosen, not measured.
        match &self.rig().intro {
            Some(intro) if intro.playing() => false,
            Some(intro) if intro.finished() => self.core.sim.world.tick >= intro.hud_delay(),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(feature = "view")]
impl RaceView {
    /// Whether the flyby is still to play or playing - the session steps it instead of the world
    /// while this holds.
    #[must_use]
    pub fn in_intro(&self) -> bool {
        self.rig.intro.as_ref().is_some_and(IntroCamera::playing)
    }
}
