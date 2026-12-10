//! What a driver takes from a speed plan: how much of it, and how much of its
//! own lateral character it may spend on top. See [`crate::plan`] and
//! `docs/gameplay/ai.md`, "The speed plan".

use super::{Context, Personality, Tuning};
use crate::SpeedPlan;

/// The timestep the plan's lookahead is converted at: ADR-0007's fixed 60 Hz (a
/// driver is never told its `dt`).
pub(super) const PLAN_DT: f32 = 1.0 / 60.0;

/// How much of the speed plan a driver of this level and character takes.
///
/// **The corner model's grip-belief ladder, converted the same way**: a corner
/// speed goes as the square root of `lateral_accel`, so the plan is scaled by
/// `sqrt(grip_believed * commitment)`, 0.55, 0.69, 0.84 and 1.00 from Novice to
/// Ace for a balanced pilot (`docs/gameplay/ai.md`'s difficulty table).
/// **Capped at one**: above it a pilot would ask for more than the craft was
/// seen to manage. Chosen, not measured.
#[must_use]
pub(super) fn plan_margin(tuning: &Tuning, personality: &Personality) -> f32 {
    let belief = tuning.lateral_accel / Tuning::default().lateral_accel;
    (belief * personality.commitment).clamp(0.0, 1.0).sqrt()
}

/// The gap between an Ace's and a Novice's share of the plan, `1 - sqrt(0.30)`:
/// the denominator that gives a Novice its whole lateral character back.
const NOVICE_GAP: f32 = 0.452_277_25;

/// How much of its lateral character (line bias, wander, inside line) a driver
/// spends on a plan.
///
/// **A handicap, scaled with the plan margin**: one with no plan, and on a plan
/// `(1 - margin)` over [`NOVICE_GAP`], so a balanced Ace holds the plan's line
/// exactly, an Elite spends a third, a Skilled two thirds, a Novice all. **Within
/// [`TIGHT_REACH`] of a sample the plan passed a wall closely, the level's share is
/// none**, whatever the level: there the plan's line is the only one known to fit.
/// **The same on the way into a gap the road dives into**
/// (`Line::is_diving_approach`): on 2048's `sol` the pad that makes the clearing
/// speed is 7 units either side of the plan's line, and a lone Ace 9 wide of it
/// missed the pad every time.
/// Traffic still hands character back there (zeroing it too put
/// `craft_sticking_ground_truth` over its limit, 2,002 pair-ticks against 2,000). The
/// plan is the speed the craft carries *on* the line; a pilot holding its own
/// part of the corridor at that speed is a pilot into the wall. On the 96 lone
/// rows full character was clean on 15, gated on the plan's slack ahead (three
/// settings) on 15-23, and with none on 45; the field went 41 destroyed to 24.
/// Chosen, not measured, beyond those three points.
pub(super) fn plan_slack(ctx: &Context<'_>, personality: &Personality, index: usize) -> f32 {
    let Some(plan) = ctx.plan.filter(|plan| plan.len() == ctx.line.len()) else {
        return 1.0;
    };
    if plan.tight_within(index, TIGHT_REACH) || ctx.line.is_diving_approach(index) {
        return traffic(ctx);
    }
    let level = ((1.0 - plan_margin(ctx.tuning, personality)) / NOVICE_GAP).clamp(0.0, 1.0);
    level.max(traffic(ctx))
}

/// How much of a lane ([`super::Lanes`]) a driver keeps at line sample `index`: all of it,
/// but near a tight wall or into a diving gap only what traffic gives back, as
/// [`plan_slack`] does for the rest of its character. Unlike that, not scaled by level:
/// a lane is where the field races, not a handicap.
pub(super) fn lane_share(ctx: &Context<'_>, index: usize) -> f32 {
    match ctx.plan.filter(|plan| plan.len() == ctx.line.len()) {
        Some(plan)
            if plan.tight_within(index, TIGHT_REACH) || ctx.line.is_diving_approach(index) =>
        {
            traffic(ctx)
        }
        _ => 1.0,
    }
}

/// How far ahead of a sample the plan passed a wall closely (`SpeedPlan::tight_within`)
/// a driver holds the plan's own line, in world units: on a tight corner the plan is
/// clean only on its line, at its speed. HD's Talon's Junction, line sample 3188: an
/// Ace spending 7 % of its line bias drifted wide from about sample 3080, 108 samples
/// and ~170 units before the wall. **Chosen, not measured.**
pub(super) const TIGHT_REACH: f32 = 200.0;

/// How close the nearest rival this driver has noticed is: one when touching,
/// zero at [`TRAFFIC_RANGE`] or with nobody about.
///
/// **In traffic a pilot is a pilot again**: a field of Aces holding the plan's
/// one line at its one pace runs nose to tail and sticks
/// (`craft_sticking_ground_truth`: 2,101 overlapped pair-ticks, 1,420
/// sustained, past the old pathology's 1,062), so character returns as rivals
/// close in, and a lone craft still drives the plan's line. Chosen, not
/// measured. [`TRAFFIC_RANGE`]: the gap inside which that happens, **chosen, not
/// measured**.
const TRAFFIC_RANGE: f32 = 40.0;

fn traffic(ctx: &Context<'_>) -> f32 {
    [ctx.field.ahead, ctx.field.behind, ctx.field.alongside]
        .into_iter()
        .flatten()
        .map(|rival| ((TRAFFIC_RANGE - rival.gap.abs()) / TRAFFIC_RANGE).clamp(0.0, 1.0))
        .fold(0.0, f32::max)
}

/// How far ahead of a takeoff run-up a lower level stops holding its share of
/// the plan's pace: room for a craft held to 0.88 of it to reach full speed,
/// two to three seconds near the top end. **Chosen, not measured.**
pub(crate) const RUN_UP_REACH: f32 = 450.0;

/// The least share of the plan's pace a level holds on the way into a jump. The
/// field's takeoffs at `05_Track` forward's first jump (VENOM, three seeds)
/// fell short at 119-120 units/s and cleared from 120.4, against the plan's
/// 128; this is Skilled's own share, 123. **Chosen from that measurement, not
/// measured off the original.**
const RUN_UP_SHARE: f32 = 0.96;

/// Whether a craft at `speed` on `index` of `line` is too slow to land beyond the gap
/// ahead, on a run-up whose line was moved off a magstrip so a craft carries its climb
/// off the lip: below the slowest run the plan saw land from there
/// ([`SpeedPlan::clearing`], flown per hull from put-back craft).
///
/// Off the strip the climb that clears the gap lifts a slower craft into the far
/// side's face: on `05_Track` forward a craft put back before the ramp (the original's
/// relaunch, `50 + 0.25 *` its last grounded speed) left the lip at 115-117 units/s,
/// struck the far deck's face, landed upside down on the road beneath and was put back
/// at the same crumb, up to 20 times a race. The original's put-back craft does not
/// clear this jump either; on the strip it falls short onto the road beneath and drives
/// on (`docs/gameplay/leaving-the-track.md`, "`05_Track`'s climbing jump"). Lifting does
/// the same off the strip. Once below, lifting keeps it below to the lip, so the choice
/// holds without state.
pub(super) fn short_of_gap(line: &crate::Line, plan: &SpeedPlan, index: usize, speed: f32) -> bool {
    line.is_off_strip_run_up(index) && speed < plan.clearing(index)
}

/// How much of a plan a driver gives away at a sample, by what lies ahead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Approach {
    /// No takeoff within [`RUN_UP_REACH`]: the level's margin and its share of
    /// the pace.
    Open,
    /// A takeoff within [`RUN_UP_REACH`]: the share of the pace is at least
    /// [`RUN_UP_SHARE`].
    RunUp,
    /// On the way into a gap the road dives into
    /// (`Line::is_diving_approach`): **the plan whole**, no margin and the
    /// full pace, whatever the level. The plan's own lap clears such a gap
    /// with nothing to spare: on 2048's `sol` a Skilled craft held to 0.96 of
    /// the pace, and a Novice braking at its 0.55 margin for a ceiling beyond
    /// the gap, slowed from 118-120 to 106 units/s before the pad and left
    /// the lip at 153-157 against the 167 that lands. Chosen, not measured.
    Diving,
    /// On the `TAKEOFF_RUNUP` of road before a gap of any length
    /// (`Line::is_gap_approach`): **the plan whole**, as on [`Self::Diving`]. The
    /// plan's own lap is the speed known to land; a level's margin taken into the
    /// lip is speed that cannot be bought back in the air. On Wipeout Pure's
    /// Manor Top an Elite craft held to its 0.84 margin left the 22-sample gap at
    /// 376 at 69 units/s against the plan's 85, struck the far face and fell into
    /// the reset surface, 49 to 81 times a lone run (`docs/gameplay/ai.md`, "A gap
    /// is approached at the plan's pace"). Its pilot's line is untouched.
    Gap,
}

impl Approach {
    /// What `index` of `line` is, given `run_up` (a takeoff within
    /// [`RUN_UP_REACH`], which the caller already asked).
    pub(super) fn at(line: &crate::Line, index: usize, run_up: bool) -> Self {
        if line.is_diving_approach(index) {
            Self::Diving
        } else if line.is_gap_approach(index) {
            Self::Gap
        } else if run_up {
            Self::RunUp
        } else {
            Self::Open
        }
    }
}

/// The speed a driver of this level and character holds at `index` on `plan`:
/// the plan's lowest target over the airbrake ramp ahead, times [`plan_margin`],
/// and for lower levels no more than `Tuning::pace_share` of the plan's pace.
/// The plan's own target on an [`Approach::Diving`] or [`Approach::Gap`].
pub(super) fn target(
    plan: &SpeedPlan,
    index: usize,
    speed: f32,
    tuning: &Tuning,
    personality: &Personality,
    approach: Approach,
) -> f32 {
    let ahead = plan.target_ahead(
        index,
        speed,
        crate::plan::LEAD_TICKS * personality.patience,
        PLAN_DT,
    );
    if matches!(approach, Approach::Diving | Approach::Gap) {
        return ahead;
    }
    let corners = ahead * plan_margin(tuning, personality);
    // The level's share of the plan's own pace, which reaches the straights; at
    // one it is no cap, so the top two levels drive the plan.
    // **Not much below the plan on the way into a jump**: a share of the pace
    // before a gap arrives short of the far lip (a Novice at VENOM on `05_Track`
    // forward, held to 0.88 of 128 units/s, hit the lip at sample 207 every
    // lap). On a run-up the share is at least [`RUN_UP_SHARE`], not lifted to
    // one: a Skilled craft landing at the plan's full pace at PHANTOM could not
    // brake to its corner margin and left the road at samples 330-410. Chosen,
    // not measured.
    let share = if approach == Approach::RunUp {
        tuning.pace_share.max(RUN_UP_SHARE)
    } else {
        tuning.pace_share
    };
    if share < 1.0 {
        corners.min(plan.pace(index) * share)
    } else {
        corners
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Difficulty;

    #[test]
    fn the_plan_margin_is_the_difficulty_ladder_in_corner_speed() {
        // `ai.md`'s difficulty table: 0.55, 0.69, 0.84, 1.00 of the measured
        // corner speed, Novice to Ace, balanced pilot.
        let expected = [0.55f32, 0.69, 0.84, 1.00];
        for ((_, level), want) in Difficulty::ALL.iter().zip(expected) {
            let tuning = level.tune(&Tuning::default());
            let margin = plan_margin(&tuning, &Personality::NEUTRAL);
            assert!((margin - want).abs() < 0.01, "{level:?}: {margin}");
        }
    }

    #[test]
    fn no_pilot_is_handed_more_than_the_plan() {
        let personality = Personality {
            commitment: 1.05,
            ..Personality::NEUTRAL
        };
        assert_eq!(plan_margin(&Tuning::default(), &personality), 1.0);
    }

    /// A straight line of `n` samples one unit apart.
    fn straight(n: usize) -> crate::Line {
        crate::Line::new(
            (0..n)
                .map(|i| oag_core::math::Vec3::new(0.0, 0.0, -(i as f32)))
                .collect(),
        )
    }

    #[test]
    fn tight_within_reads_ahead_along_the_line() {
        let line = straight(400);
        let plan = SpeedPlan::unlimited(&line).with_tight(150);
        assert!(!plan.tight_within(0, 100.0));
        assert!(plan.tight_within(0, TIGHT_REACH));
        assert!(plan.tight_within(150, 0.0));
        assert!(!plan.tight_within(151, TIGHT_REACH));
        assert_eq!(plan.tight_samples(), 1);
    }

    /// Talon's Junction's Ace: commitment 0.938 spends 7 % of its line on the
    /// plan, except into a sample the plan passed a wall closely.
    #[test]
    fn a_driver_holds_the_plans_line_into_a_tight_sample() {
        let line = straight(400);
        let tuning = Tuning::default();
        let personality = Personality {
            commitment: 0.938,
            ..Personality::NEUTRAL
        };
        let open = SpeedPlan::unlimited(&line);
        let tight = SpeedPlan::unlimited(&line).with_tight(150);
        let slack = |plan: &SpeedPlan, index: usize| {
            let ctx = Context {
                plan: Some(plan),
                ..Context::new(&line, &tuning)
            };
            plan_slack(&ctx, &personality, index)
        };
        assert!(
            (slack(&open, 0) - 0.07).abs() < 0.005,
            "{}",
            slack(&open, 0)
        );
        assert_eq!(slack(&tight, 0), 0.0);
        assert_eq!(slack(&tight, 151), slack(&open, 151));
    }

    /// 800 samples one unit of `-z` apart, falling a unit each, with a
    /// 60-sample gap from sample 600: a diving takeoff.
    fn steep_descent() -> crate::Line {
        let points = (0..800)
            .map(|step| oag_core::math::Vec3::new(0.0, -(step as f32), -(step as f32)))
            .collect();
        let unsupported = (0..800).map(|step| (600..660).contains(&step)).collect();
        crate::Line::new(points).with_unsupported(unsupported)
    }

    /// 2048's `sol`: on the way into a gap the road dives into, a Novice holds
    /// the plan's line and its whole pace.
    #[test]
    fn a_novice_drives_the_plan_whole_into_a_diving_takeoff() {
        let line = steep_descent();
        let tuning = Difficulty::Novice.tune(&Tuning::default());
        let plan = SpeedPlan::unlimited(&line);
        let ctx = Context {
            plan: Some(&plan),
            ..Context::new(&line, &tuning)
        };
        assert_eq!(plan_slack(&ctx, &Personality::NEUTRAL, 100), 1.0);
        assert_eq!(plan_slack(&ctx, &Personality::NEUTRAL, 400), 0.0);
        assert_eq!(Approach::at(&line, 100, false), Approach::Open);
        assert_eq!(Approach::at(&line, 100, true), Approach::RunUp);
        assert_eq!(Approach::at(&line, 400, true), Approach::Diving);
        assert_eq!(Approach::at(&line, 590, true), Approach::Diving);
        // A target of 200 under the craft: a Novice takes 0.55 of it, and all of
        // it into the gap.
        let plan = SpeedPlan::unlimited(&line).with_target(400, 200.0);
        let held = |approach| target(&plan, 400, 100.0, &tuning, &Personality::NEUTRAL, approach);
        assert_eq!(held(Approach::Diving), 200.0);
        assert!(held(Approach::RunUp) < 120.0, "{}", held(Approach::RunUp));
    }

    /// Manor Top's gap is 22 samples, under `TAKEOFF_MIN_RUN`: no takeoff, but
    /// the road before it is still a gap's approach, where an Elite drives the
    /// plan's target whole and off it its margin.
    #[test]
    fn an_elite_takes_the_plan_whole_into_a_gap_too_short_to_be_a_takeoff() {
        let points = (0..800)
            .map(|step| oag_core::math::Vec3::new(0.0, 0.0, -(step as f32)))
            .collect();
        let unsupported = (0..800).map(|step| (600..622).contains(&step)).collect();
        let line = crate::Line::new(points).with_unsupported(unsupported);
        assert!(!line.is_takeoff(590), "a 22-sample gap is no takeoff");
        assert_eq!(Approach::at(&line, 590, false), Approach::Gap);
        assert_eq!(
            Approach::at(&line, 610, false),
            Approach::Open,
            "the gap itself"
        );
        assert_eq!(Approach::at(&line, 500, false), Approach::Open);
        assert_eq!(Approach::at(&line, 640, false), Approach::Open);
        let tuning = Difficulty::Elite.tune(&Tuning::default());
        let plan = SpeedPlan::unlimited(&line).with_target(590, 85.0);
        let held = |approach| target(&plan, 590, 80.0, &tuning, &Personality::NEUTRAL, approach);
        assert_eq!(held(Approach::at(&line, 590, false)), 85.0);
        assert!(held(Approach::Open) < 75.0, "{}", held(Approach::Open));
    }

    /// A driver over its target misses the braking point every time at rate one, except
    /// within `TIGHT_REACH` of a sample the plan passed a wall closely.
    #[test]
    fn a_driver_never_misses_a_braking_point_into_a_tight_sample() {
        let line = straight(400);
        let tuning = Tuning {
            mistake_rate: 1.0,
            ..Tuning::default()
        };
        let open = SpeedPlan::unlimited(&line);
        let tight = SpeedPlan::unlimited(&line).with_tight(150);
        let mistake = |plan: &SpeedPlan, index: usize| {
            let mut driver = super::super::Driver {
                seed: 1,
                ..Default::default()
            };
            driver.blunder(&tuning, 100.0, 50.0, Some(plan), index);
            driver.mistake
        };
        assert_eq!(mistake(&open, 0), super::super::MISTAKE_TICKS);
        assert_eq!(mistake(&tight, 0), 0);
        assert_eq!(mistake(&tight, 151), super::super::MISTAKE_TICKS);
    }
}
