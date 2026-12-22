//! Dynamic resolution: the closed loop that decides how many pixels the next
//! frame is drawn with.
//!
//! [`Controller`] measures nothing and draws nothing. It is fed one GPU
//! timing per frame and emits a rectangle, exactly as [`crate::perf::Meter`]
//! is fed a duration and emits a [`crate::perf::Stats`] - and for the same
//! reason: a policy that reads its own clock cannot be tested against a
//! sequence somebody chose. Everything below is a pure function of what was
//! recorded.
//!
//! # Why this is not a determinism problem
//!
//! The argument `perf.rs` already makes, verbatim: **nothing here is read by
//! the simulation.** The composition root feeds this module and hands the
//! result to a render target; no path leads from a [`Controller`] back into a
//! tick. The timestep stays fixed at 60 Hz per ADR-0007 whatever the
//! resolution does, so a scale that moves several times a second changes how
//! many pixels a frame has and never how far the world advanced.
//!
//! # The budget subtracts what it can measure
//!
//! The signal this controls on is a [`Cost`]: the `race` pass and the
//! motion-blur chain, which both draw through the render extent and both fall
//! when it does, against the FSR 3.1 chain, which does not. The budget is the
//! target frame period **minus the measured fixed cost** minus a [`Residual`]
//! for the presentation work nothing times.
//!
//! The *signal* is still not the wall clock, and that part of ADR-0040 stands:
//! under [`crate::perf::Vsync::On`] the loop sleeps to the refresh and under
//! any [`crate::perf::FrameLimit`] it sleeps to the limit, so
//! `interval - scene` is a slack term that absorbs whatever the scene did not
//! use - the ratio would be 1.0 at every render scale and the controller would
//! be inert in precisely the configuration a player turns it on for.
//!
//! What [ADR-0044] adds is a *second* input, to the budget rather than to the
//! ratio, and it arrives in the shape everything else here does: the caller
//! hands over how long its frame took, this module never asks. A wall-clock
//! frame time is trusted only where it can be proved uncontaminated - see
//! [`residual`], which is that proof and nothing else - and the reserve it
//! learns can only ever be smaller than the constant that preceded it.
//!
//! [ADR-0044]: ../../../docs/architecture/adr/0044-the-residual-is-a-learned-upper-bound.md
//!
//! What ADR-0040 got wrong, and [ADR-0042] replaces, is the *other* half: a
//! single constant share standing in for everything the budget could not see.
//! Measured, that share has to be about 0.3 for one render profile and 0.9 for
//! another on the same machine and circuit, so no constant could serve both.
//!
//! [ADR-0042]: ../../../docs/architecture/adr/0042-the-dynamic-resolution-budget-subtracts-what-it-can-measure.md
//!
//! # The invariant that survives review
//!
//! **This never writes `[graphics] render_scale`.** It *reads* it as the
//! ceiling and emits a separate runtime rectangle. Persisting a controller
//! output into a player's settings file would make their chosen quality drift
//! downward with every session on a loaded machine - and this module cannot
//! do it by construction, because it does not import [`crate::settings`] and
//! is handed [`Limits`] by value.
//!
//! # A second, discrete output
//!
//! Since [ADR-0075] the controller also emits the motion blur's gather
//! resolution, shed to `half` before the extent falls and restored to `full`
//! after it is back at its ceiling. The same invariant binds it: the player's
//! `motion_blur_resolution` reaches it as a ceiling inside [`Limits`], and the
//! answer is re-derived every frame by [`Controller::blur_resolution`]. See
//! [`blur`].
//!
//! [ADR-0075]: ../../../docs/architecture/adr/0075-dynamic-resolution-sheds-the-blur-gather-before-pixels.md

use oag_display::display::BlurResolution;
use serde::{Deserialize, Serialize};

pub mod blur;
mod patience;
pub mod policy;
pub mod probe;
pub mod reflection;
pub mod residual;
pub mod width;

pub use blur::{MAX_BACKOFF, RESTORE_SECONDS, relapse_frames, restore_frames};
pub use policy::{
    COOLDOWN, Controller, DEADBAND, FALL_STEPS, GRID, RISE_PATIENCE, RISE_STEPS, STEP,
};
pub use residual::Residual;

/// The most of a frame that may be reserved for the work nothing times, and
/// what is reserved until a frame has proved otherwise.
///
/// **Two roles since [ADR-0044], and neither of them is "the reserve".**
/// [`Residual`] starts here and learns down from it, so this is the prior a
/// session opens on and the ceiling on what any amount of learning may reserve:
/// a floor under the *budget*, not a floor under the reserve. A floor under
/// the reserve is the one thing it cannot be: the machine ADR-0044 was written
/// for needs to reserve **less** than this, and a constant that could only be
/// raised would have no way to say so.
///
/// [ADR-0044]: ../../../docs/architecture/adr/0044-the-residual-is-a-learned-upper-bound.md
///
/// **A choice, and a much narrower one than the constant it replaces.**
/// `SCENE_SHARE` was 0.45 and asserted that the one timed pass was 45 % of a
/// frame; measured on an HD/Fury circuit at 2560x1440 it was **20 %**, and the
/// error was not a bad number but an unfixable one - a share that has to be
/// 0.3 for `msaa = 4x` with `motion_blur = high` and 0.9 with both off cannot
/// be a constant at all. See
/// [ADR-0042](../../../docs/architecture/adr/0042-the-dynamic-resolution-budget-subtracts-what-it-can-measure.md).
///
/// What is left for a constant to cover is the HUD, the UI composite, the
/// blit, the performance overlay, the MSAA resolve and the driver's and
/// frame loop's own CPU-side overhead - all of it at *presentation*
/// resolution, over the whole allocation, or off the render-extent path
/// entirely, so none of it should move when the extent does or vary with the
/// render-profile rows the way [`Cost::scalable`] and [`Cost::fixed`] do.
///
/// **Raised from 0.15 to 0.20 once `hd_bloom` joined [`Cost::scalable`]**,
/// per [ADR-0043](../../../docs/architecture/adr/0043-hd-bloom-joins-the-scalable-budget.md).
/// The original 0.15 was measured solo (one ship, no opponents) and folded
/// `hd_bloom` into the residual, which is what made 1.45 ms of a 9.3 ms frame
/// hold steady across four render profiles: on that circuit `hd_bloom` costs
/// about 0.36 ms regardless of `msaa`/`motion_blur`, so it never showed up as
/// motion in the number. With `hd_bloom` measured and moved out, a fielded
/// grid of seven opponents (`--mode single_race`, the mode every real race
/// runs) left roughly 2.4 ms of a ~8.7 ms frame still unaccounted for -
/// AI, physics and draw-call overhead for seven more craft, none of it timed
/// by anything this module reads. 0.20 covers that on the one circuit
/// measured; it has not been checked against a heavier `hd_bloom` ladder, a
/// second title, or a second adapter, and under-reserving is still the safer
/// direction to be wrong in than over-reserving - see
/// [ADR-0042](../../../docs/architecture/adr/0042-the-dynamic-resolution-budget-subtracts-what-it-can-measure.md).
pub const RESIDUAL_SHARE: f32 = 0.20;

/// One frame's GPU cost, split by whether the controller can change it.
///
/// **The split is the whole of ADR-0042.** A budget that exists to be divided
/// by a moving cost must not have a fixed cost folded into it, and until this
/// type there was nowhere to say which was which: the controller was handed
/// one number, the `race` pass, and a constant that pretended to stand for
/// everything else.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cost {
    /// What falls when the render extent does: the `race` pass, the
    /// motion-blur chain, the HD/Fury bloom chain, and FSR 3.1's six
    /// render-resolution dispatches - all four drawn or dispatched through the
    /// extent, all four timed. See
    /// [ADR-0043](../../../docs/architecture/adr/0043-hd-bloom-joins-the-scalable-budget.md)
    /// for the third and
    /// [ADR-0045](../../../docs/architecture/adr/0045-fsr3-splits-into-a-scaled-and-a-presented-reading.md)
    /// for the fourth.
    pub scalable: f32,
    /// What does not: FSR 3.1's `accumulate` and `rcas`, measured. They run at
    /// presentation resolution, so a lower render scale buys nothing back from
    /// them.
    ///
    /// **This used to be the whole chain, and the over-count was deliberate.**
    /// ADR-0042 had one timestamp pair to work with, so counting all eight
    /// dispatches here made the budget smaller than the truth and biased the
    /// controller toward falling - the safe direction for the bug that ADR
    /// exists to fix. Since
    /// [ADR-0045](../../../docs/architecture/adr/0045-fsr3-splits-into-a-scaled-and-a-presented-reading.md)
    /// there are two pairs and the pessimism is gone, so what bounds the error
    /// now is [`RESIDUAL_SHARE`] and the learned reserve above it, not a
    /// deliberate thumb on this scale.
    ///
    /// Zero on every frame no temporal reconstruction ran, which is honest
    /// rather than a default: nothing fixed was paid.
    pub fixed: f32,
    /// How much of [`Self::scalable`] was the motion-blur chain: what the
    /// blur rung ([`blur`]) can shed. Zero when the chain did not run, and
    /// also when its timer did not come back, which only ever stops a shed.
    pub blur: f32,
    /// Every other pass that was timed: shadow maps, glass, the title's own bloom, the
    /// anti-aliasing filter, the blit and the HUD, both eyes' in 3D. Subtracted from the period
    /// as measured, and never less than what [`Residual`] holds back on its own.
    ///
    /// Some of them (glass, FXAA) do fall with the extent. They count here all the same: the
    /// next frame measures them again, so the budget grows by what a step down saved.
    ///
    /// Zero where nothing times a pass, and then [`RESIDUAL_SHARE`] stands for them.
    pub passes: f32,
}

impl Cost {
    /// The whole reading, for a log line.
    #[must_use]
    pub fn total(self) -> f32 {
        self.scalable + self.fixed
    }
}

/// How many frames a second dynamic resolution is aiming for, or `off`.
///
/// A type of its own rather than [`crate::perf::FrameLimit`], which already
/// means "how many frames a second the loop *may produce*" - the same numbers
/// against a different question, and its `unlimited` is meaningless as a
/// budget. `Off` is a value here rather than a separate enable toggle: one
/// row, one answer, and no pair of keys that can disagree.
///
/// Zero is off rather than a rate of zero, which is why the field is private
/// and [`Target::hz`] returns an `Option` - the same shape, and the same
/// argument, as `FrameLimit`'s sentinel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Target(u32);

impl Target {
    /// No controller: the frame is drawn at the `render_scale` ceiling.
    pub const OFF: Self = Self(0);

    /// What a fresh install gets.
    ///
    /// **Off**, which is the footing every enhancement in this project starts
    /// on: the out-of-the-box run reproduces what the settings already say
    /// rather than opting a player into a picture that changes size under
    /// load without them asking.
    pub const DEFAULT: Self = Self::OFF;

    /// The refresh rate of the output the window is on, whatever that is now.
    ///
    /// Not a rate: it stays unresolved until [`Self::resolve`] turns it into one
    /// at the call site, so the controller never learns where its number came
    /// from. Until then it reads as no rate at all ([`Self::hz`] is `None`).
    pub const FOLLOW_DISPLAY: Self = Self(u32::MAX);

    /// The title's own throttle ([`width`]), where it has one.
    ///
    /// Not a rate either: the host turns it into [`Limits::original`] with the
    /// title's law, and on a title with none it is no controller at all.
    pub const ORIGINAL: Self = Self(u32::MAX - 1);

    /// The rate [`Self::resolve`] aims for when no refresh rate is known.
    pub const FOLLOW_FALLBACK_HZ: u32 = 60;

    /// The fastest target that can be asked for.
    ///
    /// Not a preference: past here the budget is shorter than the readings
    /// this controls on are precise about, so what it delivers stops being
    /// what it was asked for.
    pub const MAX: u32 = 480;

    /// The rates the menus offer: off, then the refresh rates displays are
    /// actually built at.
    pub const OFFERED: [Self; 6] = [
        Self::OFF,
        Self(30),
        Self(60),
        Self(90),
        Self(120),
        Self(144),
    ];

    /// The rate aimed for, or `None` when this is off or still
    /// [`Self::FOLLOW_DISPLAY`].
    #[must_use]
    pub fn hz(self) -> Option<u32> {
        (self.0 > 0 && self.0 <= Self::MAX).then_some(self.0)
    }

    /// Whether a controller runs at all.
    #[must_use]
    pub fn is_on(self) -> bool {
        self.hz().is_some()
    }

    /// Whether this names the output's own rate rather than a fixed one.
    #[must_use]
    pub fn follows_display(self) -> bool {
        self == Self::FOLLOW_DISPLAY
    }

    /// Whether this names the title's own throttle.
    #[must_use]
    pub fn is_original(self) -> bool {
        self == Self::ORIGINAL
    }

    /// This target with [`Self::FOLLOW_DISPLAY`] replaced by `display_hz`, or by
    /// [`Self::FOLLOW_FALLBACK_HZ`] when the platform reports none. Any other
    /// target is returned as it is.
    #[must_use]
    pub fn resolve(self, display_hz: Option<u32>) -> Self {
        if !self.follows_display() {
            return self;
        }
        Self(
            display_hz
                .unwrap_or(Self::FOLLOW_FALLBACK_HZ)
                .clamp(1, Self::MAX),
        )
    }

    /// This target, held under a presentation rate that will not deliver it.
    ///
    /// **Aiming above the frame limiter is asking for frames the loop is not
    /// allowed to produce.** At `target_fps = 144` behind a 60 limit the
    /// budget would be 2.4x too tight, so the controller would drop the
    /// resolution - permanently, and to hold a rate the limiter forbids
    /// whatever it does. Every pixel it gave up would buy nothing.
    ///
    /// `None` means nothing bounds the rate and the target stands. That covers
    /// [`crate::perf::FrameLimit::UNLIMITED`], and it also covers
    /// a display whose refresh nothing reports or proves (`crate::refresh`).
    /// Guessing the simulation's 60 there - which is what `Session::presentation_hz` falls
    /// back to for the overlay's graph scale, and says so - would silently cap
    /// a 144 Hz panel's target at 60. A wrong clamp is worse than none,
    /// because the menu says the target it was given.
    #[must_use]
    pub fn at_most(self, hz: Option<u32>) -> Self {
        match (self.hz(), hz) {
            (Some(target), Some(bound)) if target > bound => Self(bound),
            _ => self,
        }
    }

    /// The target frame period in seconds, or `None` when off.
    #[must_use]
    pub fn period(self) -> Option<f32> {
        self.hz().map(|hz| 1.0 / hz as f32)
    }

    /// How long the *scalable* work may take, given what the fixed work
    /// already cost this frame and what is being held back for the work
    /// nothing times - or `None` when this target is off.
    ///
    /// `period - fixed - residual`, the residual being the measured `passes` and the estimate of
    /// what nothing times ([`Residual::seconds`]). The measured fixed cost is
    /// **subtracted** rather than absorbed into a share, which is the whole
    /// change ADR-0042 makes: a controller that shrinks the extent buys back
    /// nothing from the FSR 3.1 chain, so pretending a constant fraction of
    /// the frame covers it made the budget wrong by a factor that varied with
    /// the render profile.
    ///
    /// **The residual is now a [`Residual`] rather than a constant**, which is
    /// the whole of [ADR-0044] - it opens at `RESIDUAL_SHARE * period` and
    /// falls from there on frames that can prove the machine spends less. It
    /// can never rise past the constant, so this budget is never smaller than
    /// the one the same reading produced before that ADR landed;
    /// `a_learned_residual_never_reserves_more_than_the_constant` pins that.
    ///
    /// [ADR-0044]: ../../../docs/architecture/adr/0044-the-residual-is-a-learned-upper-bound.md
    ///
    /// **May be zero or negative, and the caller must not treat that as an
    /// error.** It is the honest answer to "how much room is left for the
    /// scene at this target on this machine": none. See
    /// [`Controller::record`], which stops stepping rather than grinding to
    /// the floor for frames that will never arrive.
    #[must_use]
    pub fn scalable_budget(
        self,
        fixed_seconds: f32,
        passes: f32,
        residual: Residual,
    ) -> Option<f32> {
        let period = self.period()?;
        let fixed = if fixed_seconds.is_finite() && fixed_seconds > 0.0 {
            fixed_seconds
        } else {
            0.0
        };
        Some(period - fixed - residual.seconds(period, passes))
    }

    /// The spelling used in a settings file and on a menu row.
    #[must_use]
    pub fn name(self) -> String {
        match self.hz() {
            Some(hz) => hz.to_string(),
            None if self.follows_display() => "default".to_string(),
            None if self.is_original() => "original".to_string(),
            None => "off".to_string(),
        }
    }
}

impl std::str::FromStr for Target {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim();
        if text.eq_ignore_ascii_case("off") {
            return Ok(Self::OFF);
        }
        if text.eq_ignore_ascii_case("default") {
            return Ok(Self::FOLLOW_DISPLAY);
        }
        if text.eq_ignore_ascii_case("original") {
            return Ok(Self::ORIGINAL);
        }
        let hz: u32 = text.parse().map_err(|_| {
            format!(
                "{text:?} is not a dynamic-resolution target; write a rate, \"default\", \"original\" or \"off\""
            )
        })?;
        // Zero is rejected rather than accepted as a second spelling of off,
        // the reason `FrameLimit` rejects it: two spellings for one value is
        // how a settings file and a menu row start disagreeing about what is
        // selected.
        if hz == 0 || hz > Self::MAX {
            return Err(format!(
                "a dynamic-resolution target is 1 to {} frames a second, or \"off\"",
                Self::MAX
            ));
        }
        Ok(Self(hz))
    }
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name())
    }
}

impl TryFrom<String> for Target {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<Target> for String {
    fn from(target: Target) -> Self {
        target.to_string()
    }
}

/// What bounds a controller this frame, read fresh off the settings.
///
/// By value, and holding pixels rather than settings: it is what makes the
/// module docs' invariant structural rather than a promise. A [`Controller`]
/// cannot reach `render_scale` to write it because it is never handed
/// anything that owns one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The render target's allocation - `render_scale` in pixels, and the
    /// most the controller may ask for.
    ceiling: (u32, u32),
    /// The fewest pixels it may fall to, already `<= ceiling` on both axes.
    floor: (u32, u32),
    /// The rate aimed for, or [`Target::OFF`].
    target: Target,
    /// The player's blur gather resolution, the most the rung may ask for, or
    /// `None` when no blur is drawn and there is nothing to shed.
    blur: Option<BlurResolution>,
    /// The title's own width throttle in place of the budget loop.
    width: Option<width::Spec>,
}

impl Limits {
    /// Bounds for one frame, with the floor brought under the ceiling.
    ///
    /// **The clamp is the point.** The floor row and the render-scale row are
    /// independent, and the menu's warning about a floor at or above the
    /// ceiling is advisory - it tells a player, it does not stop them. A
    /// `floor > ceiling` reaching an `Ord::clamp` further down would panic in
    /// the frame loop, so it is resolved here, once, where the two numbers
    /// first meet.
    #[must_use]
    pub fn new(ceiling: (u32, u32), floor: (u32, u32), target: Target) -> Self {
        debug_assert!(
            !target.follows_display(),
            "a target must be resolved to a rate before the controller sees it"
        );
        let ceiling = (ceiling.0.max(1), ceiling.1.max(1));
        Self {
            ceiling,
            floor: (floor.0.clamp(1, ceiling.0), floor.1.clamp(1, ceiling.1)),
            target,
            blur: None,
            width: None,
        }
    }

    /// Bounds under a title's own width throttle: the ceiling's height always, its width
    /// down to the law's last notch. The player's floor does not apply.
    #[must_use]
    pub fn original(ceiling: (u32, u32), spec: width::Spec) -> Self {
        let floor = (spec.narrowest(ceiling.0.max(1)), ceiling.1);
        Self {
            width: Some(spec),
            // The rate the loop is paced at, not the one the law's durations are scaled
            // to: what else reads the target (the reflection rung's budget) is a frame
            // period, and at a 30 limit that is 1/30.
            ..Self::new(ceiling, floor, Target(spec.paced_hz().min(Target::MAX)))
        }
    }

    /// How much of the ceiling's width an `extent` keeps while the width throttle squeezes the
    /// picture into fewer columns: the projection is built for the full width, and the
    /// presentation stretches the columns back out. `1.0` otherwise.
    #[must_use]
    pub fn squeeze(self, extent: (u32, u32)) -> f32 {
        match self.width {
            Some(_) => extent.0 as f32 / self.ceiling.0 as f32,
            None => 1.0,
        }
    }

    /// The width throttle in force, or `None` under the budget loop or no controller.
    #[must_use]
    pub fn width(self) -> Option<width::Spec> {
        self.width
    }

    /// These bounds with the player's blur gather resolution as the blur
    /// rung's ceiling, or `None` when the blur is off.
    #[must_use]
    pub fn with_blur(self, blur: Option<BlurResolution>) -> Self {
        Self { blur, ..self }
    }

    /// The blur rung's ceiling: the player's gather resolution, or `None`
    /// when no blur is drawn.
    #[must_use]
    pub fn blur(self) -> Option<BlurResolution> {
        self.blur
    }

    /// The allocation: what the frame is drawn at with no controller running.
    #[must_use]
    pub fn ceiling(self) -> (u32, u32) {
        self.ceiling
    }

    /// The fewest pixels the controller may ask for.
    #[must_use]
    pub fn floor(self) -> (u32, u32) {
        self.floor
    }

    /// The rate aimed for.
    #[must_use]
    pub fn target(self) -> Target {
        self.target
    }

    /// The lowest of `grid` even steps up to the ceiling that keeps the floor, on the tighter
    /// axis: the extent keeps the allocation's aspect, so one number holds for both.
    ///
    /// Counted in pixels, one of them forgiven: the floor is a rounded percentage, and 85 % of
    /// a side has to be step 17 of 20 and not 18. [`Self::pixels`] clamps to the floor anyway.
    #[must_use]
    fn floor_steps(self, grid: u32) -> u32 {
        let axis = |floor: u32, ceiling: u32| {
            (u64::from(floor.saturating_sub(1)) * u64::from(grid)).div_ceil(u64::from(ceiling))
        };
        let steps = axis(self.floor.0, self.ceiling.0).max(axis(self.floor.1, self.ceiling.1));
        (steps as u32).clamp(1, grid)
    }

    /// The pixels a scale of `fraction` means, never outside the bounds.
    #[must_use]
    fn pixels(self, fraction: f32) -> (u32, u32) {
        let axis = |ceiling: u32, floor: u32| {
            let scaled = (f64::from(ceiling) * f64::from(fraction)).round();
            let scaled = if scaled.is_finite() {
                scaled as u32
            } else {
                ceiling
            };
            scaled.clamp(floor.min(ceiling), ceiling)
        };
        (
            axis(self.ceiling.0, self.floor.0),
            axis(self.ceiling.1, self.floor.1),
        )
    }
}

#[cfg(test)]
mod tests;
