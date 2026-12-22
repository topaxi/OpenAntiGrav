//! A hull that is flown on its airbrakes: the stick turns it so little that
//! holding one side is how it goes round a corner.
//!
//! The rule reads the craft's own handling data, never a team or a title
//! (`docs/gameplay/ai.md`, "A craft that turns on its airbrakes"). This driver
//! uses what a person's craft has: the airbrakes as analog inputs, no automatic
//! assist, no extra grip, turn rate or speed.

use oag_physics::{Body, Handling, ShipState, Sideshift};

use super::Tuning;
use crate::Line;

/// A craft turns on its airbrakes when its `Turning` is under this share of its
/// `Airbrake.turn`. Of every craft every title ships, only 2048's and Omega's
/// Piranha prototype is (`0.10` against `9`, `0.011`); the next is that team's
/// craft `1` at `0.084`. **Chosen, not measured**: any value between the two
/// selects the same craft.
const STEERED_BELOW: f32 = 0.03;

/// The forward speed, in units a second, at which the airbrake's yaw, which grows
/// with speed, is counted into the hull's single yaw ceiling
/// ([`super::hull_yaw_ceiling`]): what the corner model, the speed plan's share
/// and the boost gate read. The steering loop uses the real speed.
/// **Chosen, not measured**, around a corner's speed.
const CEILING_SPEED: f32 = 100.0;

/// How much harder the rate loop ([`Tuning::rate_gain`]) is closed for such a
/// hull: its yaw grows with speed and it slides on its airbrakes, so the
/// standing error of a stick-turned craft's loop is a wall. **Chosen, not
/// measured**, from the sweep in `docs/gameplay/ai.md`.
pub(super) const FEEDBACK: f32 = 2.0;

/// Past this share of its turn demand, such a craft turns instead of braking:
/// braking holds the other side on and takes away the difference that turns it.
/// The throttle stays off, so the airbrake drag still slows it. **Chosen, not
/// measured**, from the sweep in `docs/gameplay/ai.md`.
const TURN_FIRST: f32 = 0.65;

/// The yaw an airbrake-steered hull has to steer with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirbrakeHull {
    /// The stick's own steady yaw rate at full lock, in radians per second.
    stick: f32,
    /// The steady yaw rate one airbrake held full adds per unit of forward
    /// speed.
    per_speed: f32,
}

impl AirbrakeHull {
    /// The craft's, or `None` for one the stick turns (every other craft).
    ///
    /// The yaw of `oag_physics::airbrake::evaluate`, `speed * turn * (L - R) *
    /// 0.001` with one side at [`oag_physics::controls::CONTROL_RANGE`], held
    /// against the same damping and inertia as the stick's.
    #[must_use]
    pub fn of(handling: &Handling, body: &Body) -> Option<Self> {
        if handling.turning.amount >= STEERED_BELOW * handling.airbrake.turn {
            return None;
        }
        let damped = -oag_physics::passive::YAW_DAMPING * body.inertia.y;
        Some(Self {
            stick: oag_physics::controls::CONTROL_RANGE * handling.turning.amount / damped,
            per_speed: handling.airbrake.turn * oag_physics::controls::CONTROL_RANGE * 0.001
                / damped,
        })
    }

    /// The most yaw rate the craft can hold at `speed`, stick and airbrake
    /// together.
    #[must_use]
    pub fn yaw_at(self, speed: f32) -> f32 {
        self.stick + self.per_speed * speed.max(0.0)
    }

    /// [`Self::yaw_at`] the speed the hull's one ceiling is quoted at.
    #[must_use]
    pub(super) fn ceiling(self) -> f32 {
        self.yaw_at(CEILING_SPEED)
    }
}

/// The share of the corridor's room on the outside of a corner such a craft may
/// drift into before it shifts back. **Chosen, not measured**: runs at `0.0`,
/// `0.3` and `0.6` were not told apart (`docs/gameplay/ai.md`, "A craft that
/// turns on its airbrakes").
const SHIFT_SHARE: f32 = 0.3;

/// The share past which it lifts as well: all the room, so the craft is
/// outside the corridor. **Chosen, not measured**: lifting sooner cost places
/// on circuits the craft already got round (the same section).
const LIFT_SHARE: f32 = 1.0;

/// Such a craft running wide of a corner: its steering is at full lock and it
/// is out on the far side of the line.
///
/// It shifts toward the side it steers to when its sideshift is free, and
/// lifts the throttle once it is outside the corridor. A person's craft has
/// both, under the same [`ShipState::shift_lockout`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Wide {
    toward: Sideshift,
    /// Whether it is outside the corridor.
    pub(super) lift: bool,
}

impl Wide {
    pub(super) fn of(state: &ShipState, line: &Line, index: usize, command: f32) -> Option<Self> {
        if command.abs() < 1.0 || !state.is_grounded() {
            return None;
        }
        let aim = line.aim(index, 0.0);
        let frame = aim.corridor?;
        let side = command.signum();
        let drift = -side * (state.body.position - aim.point).dot(frame.lateral);
        let room = frame.room(-side);
        (drift > SHIFT_SHARE * room).then_some(Self {
            toward: if side > 0.0 {
                Sideshift::Right
            } else {
                Sideshift::Left
            },
            lift: drift > LIFT_SHARE * room,
        })
    }

    /// The shift to ask for this tick: none while one is running or locked out.
    pub(super) fn shift(self, state: &ShipState) -> Sideshift {
        if state.shift_lockout > 0.0 || state.sideshift_timers.iter().any(|timer| *timer > 0.0) {
            Sideshift::None
        } else {
            self.toward
        }
    }
}

/// The two airbrake commands for a followed or modelled `brake` and a signed
/// `differential` (`right - left`), by what kind of craft this is.
///
/// An airbrake-steered craft brakes with both sides on ([`Tuning::brake_floor`]
/// keeps the other side on, the law every other driven brake already follows)
/// while it has turn to spare, and turns with one side alone past
/// [`TURN_FIRST`]. Every other craft folds them as the plan does.
#[must_use]
pub(crate) fn fold(
    hull: Option<AirbrakeHull>,
    brake: f32,
    differential: f32,
    tuning: &Tuning,
) -> (f32, f32) {
    match hull {
        Some(_) => {
            let brake = if differential.abs() > TURN_FIRST {
                0.0
            } else {
                brake
            };
            super::pace::airbrakes(brake, differential, tuning.brake_floor)
        }
        None => crate::plan::airbrakes(brake, differential),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tuning;

    fn handling(turning: f32, turn: f32) -> Handling {
        let mut handling = Handling::default();
        handling.turning.amount = turning;
        handling.airbrake.turn = turn;
        handling
    }

    /// The two files of 2048's Piranha: the prototype's `0.10` and craft `1`'s
    /// `0.76`, both against an `<Airbrake turn>` of `9`.
    #[test]
    fn only_a_hull_the_stick_barely_turns_is_flown_on_its_airbrakes() {
        let body = Body::default();
        assert!(AirbrakeHull::of(&handling(0.10, 9.0), &body).is_some());
        for turning in [0.76, 0.96, 1.80] {
            assert!(
                AirbrakeHull::of(&handling(turning, 9.0), &body).is_none(),
                "{turning}"
            );
        }
        // Its yaw ceiling counts the airbrake: far past what its stick gives.
        let weak = handling(0.10, 9.0);
        let hull = AirbrakeHull::of(&weak, &body).expect("airbrake steered");
        assert!(crate::hull_yaw_ceiling(&weak, &body) > 5.0 * hull.yaw_at(0.0));
    }

    /// A straight line along `-Z` with ten units of road to each side.
    fn road() -> crate::Line {
        use oag_core::math::Vec3;
        let points = (0..64u8)
            .map(|i| Vec3::new(0.0, 0.0, -f32::from(i) * 4.0))
            .collect();
        crate::Line::with_corridor(
            points,
            vec![
                crate::Frame {
                    lateral: Vec3::X,
                    left: -10.0,
                    right: 10.0,
                };
                64
            ],
        )
    }

    #[test]
    fn a_hull_out_on_the_far_side_of_its_turn_shifts_back() {
        use oag_physics::{ShipState, Sideshift};
        let line = road();
        let mut state = ShipState {
            grounded: 1.0,
            ..ShipState::default()
        };
        state.body.position.x = -5.0;
        let wide = Wide::of(&state, &line, 0, 1.0).expect("wide");
        assert_eq!(wide.shift(&state), Sideshift::Right);
        // Inside the corridor it keeps its throttle; outside it lifts.
        assert!(!wide.lift);
        state.body.position.x = -11.0;
        assert!(Wide::of(&state, &line, 0, 1.0).expect("outside").lift);
        state.body.position.x = -5.0;
        // Short of full lock, on the inside, or barely out: not wide.
        assert_eq!(Wide::of(&state, &line, 0, 0.9), None);
        assert_eq!(Wide::of(&state, &line, 0, -1.0), None);
        state.body.position.x = -2.0;
        assert_eq!(Wide::of(&state, &line, 0, 1.0), None);
        // Locked out: still wide, no shift.
        state.body.position.x = -5.0;
        state.shift_lockout = 0.5;
        assert_eq!(wide.shift(&state), Sideshift::None);
    }

    /// What the driver asks of the throttle, not only what [`Wide`] says.
    #[test]
    fn the_driver_lifts_such_a_hull_once_it_is_outside_the_corridor() {
        use crate::{Context, Driver};
        use oag_core::math::Vec3;
        use oag_physics::ShipState;
        let line = road();
        let tuning = Tuning::default();
        let drive = |x: f32| {
            let mut state = ShipState {
                grounded: 1.0,
                ..ShipState::default()
            };
            state.body.position = Vec3::new(x, 0.0, -40.0);
            // Yawing left hard, so the steering is at full lock to the right.
            state.body.angular_velocity = state.body.up() * 5.0;
            let ctx = Context {
                airbrakes: AirbrakeHull::of(&handling(0.10, 9.0), &state.body),
                ..Context::new(&line, &tuning)
            };
            Driver::default().drive(&state, &ctx)
        };
        let inside = drive(-5.0);
        assert_eq!(inside.steer_x, 1.0, "full lock");
        assert!(inside.thrust > 0.0, "{}", inside.thrust);
        assert_eq!(drive(-11.0).thrust, 0.0);
    }

    #[test]
    fn a_hull_flown_on_its_airbrakes_turns_rather_than_brakes_near_full_demand() {
        let tuning = Tuning::default();
        let hull = AirbrakeHull::of(&handling(0.10, 9.0), &Body::default());
        // Turn to spare: both sides on, so the brake engages.
        let (left, right) = fold(hull, 1.0, 0.3, &tuning);
        assert!(left > 0.0 && right > left, "{left} {right}");
        // Past the share: one side alone, all of the difference.
        assert_eq!(fold(hull, 1.0, 0.8, &tuning), (0.0, 0.8));
        assert_eq!(fold(hull, 1.0, -0.8, &tuning), (0.8, 0.0));
        // Any other craft folds as the plan does.
        assert_eq!(
            fold(None, 1.0, 0.8, &tuning),
            crate::plan::airbrakes(1.0, 0.8)
        );
    }
}
