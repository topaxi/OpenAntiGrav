//! The slowest a craft can carry up a run-up the line was moved off a magstrip for
//! ([`Line::is_off_strip_run_up`]) and still land beyond the gap: measured per hull,
//! on the course, after the plan is settled.
//!
//! Off the strip the run-up carries its climb off the lip, which a craft at the plan's
//! pace needs; a slower one is lifted into the far side's face (`docs/gameplay/ai.md`,
//! "A put-back craft lifts on Black's ramp"). The speed that clears is the gap's and the
//! hull's (its thrust, its class's gravity), so it is flown here, not read off the line's
//! geometry: the line leaves `05_Track`'s lip at 21 degrees, the craft at 36.

use oag_physics::Raycaster;

use super::{Course, Craft, Run, SpeedPlan, forward_speed};
use crate::{Driver, Line, Tuning};

/// Samples past the gap's far side a flight must reach, grounded and on the line, to
/// count as landed. **Chosen, not measured**: past the landing's first bounce.
const SETTLE: usize = 30;

/// The nearest and farthest samples before the run-up a flight is put down on, at
/// rest as the race's own rescue closure places a craft, so the flights reach the ramp
/// accelerating as a put-back craft does, over a spread of speeds. Placing a craft at a
/// set speed instead measured the placement: the threshold moved by 70 units/s with the
/// distance. **Chosen, not measured**.
const NEAREST: usize = 10;
const FARTHEST: usize = 100;

/// Ticks a flight is given to land. **Chosen**.
const FLIGHT_TICKS: u32 = 900;

/// A built plan and its report, with [`SpeedPlan::clearing`] measured and its steps
/// counted.
pub(super) trait Cleared {
    fn cleared<R: Raycaster + ?Sized>(
        self,
        course: &Course<'_, R>,
        craft: &Craft,
        tuning: &Tuning,
    ) -> Self;
}

impl Cleared for (SpeedPlan, super::Report) {
    fn cleared<R: Raycaster + ?Sized>(
        self,
        course: &Course<'_, R>,
        craft: &Craft,
        tuning: &Tuning,
    ) -> Self {
        let (mut plan, mut report) = self;
        report.steps += plan.measure_clearing(course, craft, tuning);
        (plan, report)
    }
}

impl SpeedPlan {
    /// Fills [`Self::clearing`]: for each run-up, put a craft down at rest at every
    /// other sample from [`NEAREST`] to [`FARTHEST`] before it and fly it at full
    /// throttle; each run-up sample keeps the slowest forward speed of a flight that
    /// landed. A sample no landing flight stood on stays at zero (never lift). Returns
    /// the physics steps it took. A line with no such run-up costs nothing and its plan
    /// is unchanged.
    pub(super) fn measure_clearing<R: Raycaster + ?Sized>(
        &mut self,
        course: &Course<'_, R>,
        craft: &Craft,
        tuning: &Tuning,
    ) -> u64 {
        let line = course.line;
        let n = line.len();
        let starts: Vec<usize> = (0..n)
            .filter(|&i| line.is_off_strip_run_up(i) && !line.is_off_strip_run_up((i + n - 1) % n))
            .collect();
        if starts.is_empty() {
            return 0;
        }
        self.clearing = vec![0.0; n];
        let yaw = self
            .yaw
            .unwrap_or_else(|| crate::hull_yaw_ceiling(&craft.handling, &craft.start.body));
        let mut steps = 0;
        for start in starts {
            let Some(landing) = landing_after(line, start) else {
                continue;
            };
            let mut slowest = vec![f32::INFINITY; n];
            for back in (NEAREST..=FARTHEST).step_by(2) {
                let (trace, taken) = flight(course, craft, tuning, yaw, start, back, landing);
                steps += taken;
                let Some(trace) = trace else {
                    continue;
                };
                // The run stood on about every other sample; each run-up sample takes
                // the speed at the first one from it on that it stood on.
                let mut carried = f32::INFINITY;
                let mut i = landing.gap;
                while i != start {
                    i = (i + n - 1) % n;
                    if let Some(&(_, speed)) = trace.iter().find(|(at, _)| *at as usize == i) {
                        carried = speed;
                    }
                    slowest[i] = slowest[i].min(carried);
                }
            }
            for (i, speed) in slowest.into_iter().enumerate() {
                if speed.is_finite() && line.is_off_strip_run_up(i) {
                    self.clearing[i] = speed;
                }
            }
        }
        steps
    }

    /// The forward speed below which a craft at `index` cannot land beyond the gap
    /// ahead ([`Self::measure_clearing`]); zero off a run-up the line was moved off a
    /// magstrip for.
    #[must_use]
    pub fn clearing(&self, index: usize) -> f32 {
        if self.clearing.is_empty() {
            return 0.0;
        }
        self.clearing[index % self.clearing.len()]
    }
}

/// The gap after a run-up and where a flight over it has landed.
#[derive(Debug, Clone, Copy)]
struct Landing {
    /// The gap's first unsupported sample.
    gap: usize,
    /// Samples from the run-up's start to [`SETTLE`] past the gap's far side.
    reach: i64,
}

fn landing_after(line: &Line, start: usize) -> Option<Landing> {
    let n = line.len();
    let gap = (0..n).find(|&k| line.is_unsupported(start + k))?;
    let over = (gap..n).find(|&k| !line.is_unsupported(start + k))?;
    Some(Landing {
        gap: (start + gap) % n,
        reach: (over + SETTLE) as i64,
    })
}

/// One full-throttle run from `start` at `speed`: the (index, forward speed) of every
/// tick on the run-up, if it lands; `None` on any failure the plan counts, or if it
/// is not grounded on the line [`SETTLE`] samples past the far side in time. And the
/// steps it took.
fn flight<R: Raycaster + ?Sized>(
    course: &Course<'_, R>,
    craft: &Craft,
    tuning: &Tuning,
    yaw: f32,
    start: usize,
    back: usize,
    landing: Landing,
) -> (Option<Vec<(u32, f32)>>, u64) {
    let n = course.line.len();
    let from = (start + n - back) % n;
    let mut run = Run {
        state: (course.respawn)(from),
        driver: Driver {
            index: from as u32,
            ..Driver::default()
        },
        ..SpeedPlan::start_run(craft)
    };
    let mut trace = Vec::new();
    for taken in 1..=u64::from(FLIGHT_TICKS) {
        let tick = course.tick(&mut run, craft, tuning, yaw, |_, _| (1.0, 0.0));
        // A scrape on landing is not what puts a craft back; the rescues are.
        if tick
            .failure
            .is_some_and(|failure| failure != super::Failure::Wall)
        {
            return (None, taken);
        }
        let index = run.driver.index;
        if course.line.is_off_strip_run_up(index as usize) && run.state.time_airborne <= 0.0 {
            trace.push((index, forward_speed(&run.state)));
        }
        // Judged on the first grounded tick that far on: a fast craft is still in the air.
        if run.progress >= landing.reach + back as i64 && run.state.time_airborne <= 0.0 {
            let landed = !course.beneath_the_line(&run.state, index as usize) && !run.wide;
            return (landed.then_some(trace), taken);
        }
    }
    (None, u64::from(FLIGHT_TICKS))
}
