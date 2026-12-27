//! What a pad's two triggers do, one law for the desktop's analog triggers and a console's
//! buttons.

use oag_core::buttons::Button;

/// How far a trigger has to travel before it counts as a button press.
///
/// A resting trigger on a worn pad does not read exactly zero, and thrust that
/// engages itself is worse than thrust that needs a deliberate pull.
///
/// **Deliberately further than `oag_input::pad::TRIGGER_DEADZONE`**, and the gap is the
/// point: under [`TriggerMode::Airbrakes`] a trigger is braking from the
/// deadzone up but only counts as a *press* from here, so feathering the brake
/// through a corner cannot fire the veteran double-tap sideshift. Two
/// thresholds on one input reads as an oversight otherwise.
pub const TRIGGER_THRESHOLD: f32 = 0.25;

/// What the two analog triggers do.
///
/// The shoulders are the airbrakes on any pad; this is only about L2 and R2,
/// which the PSP does not have at all - so neither mapping is recovered
/// behaviour and neither is claimed to be.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TriggerMode {
    /// **The triggers are the two airbrakes**, analog: L2 is the left and R2
    /// the right, each feeding its own axis. Thrust is cross alone, which is
    /// the original's own convention.
    ///
    /// The default, because it is the only mapping that uses what the hardware
    /// offers: the force law ramps each side toward "its analog input", and on
    /// a PSP pad that input can only ever be 0 or 1. Here it need not be.
    ///
    /// A trigger past [`TRIGGER_THRESHOLD`] **also sets its shoulder's button
    /// bit**, exactly as L1 or R1 would. That is not decoration:
    /// `oag_gameplay::ship_controls` reads the veteran sideshift's double-tap
    /// off the *pressed* mask of `L` and `R`, so without the bit a player on
    /// the triggers could not sideshift at all. The analog value survives it -
    /// see the note on [`resolve`].
    #[default]
    Airbrakes,
    /// **R2 is thrust and L2 is "brake"**, which is what this file did before
    /// the airbrakes were analog.
    ///
    /// Kept rather than deleted because both halves were deliberate. The
    /// snapshot has no analog throttle - the original's thrust is the cross
    /// *button* - so R2 counts as cross once it is past [`TRIGGER_THRESHOLD`].
    /// And the original's action set has no brake at all: the closest thing an
    /// anti-gravity ship has is pulling both airbrakes, so L2 feeds *both*
    /// axes and deliberately sets no button bit.
    ThrustBrake,
}

impl TriggerMode {
    /// Every mode, in the order a menu should offer them.
    pub const ALL: [Self; 2] = [Self::Airbrakes, Self::ThrustBrake];

    /// The token this mode is stored and configured as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Airbrakes => "airbrakes",
            Self::ThrustBrake => "thrust_brake",
        }
    }

    /// The mode a token names, or `None` if nothing does.
    ///
    /// `None` rather than a default, for the reason
    /// `oag_gameplay::ControlScheme::from_name` gives: a settings file naming a
    /// mode this build does not have should be visible to the caller, not
    /// silently become the default.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.name() == name)
    }
}

impl std::fmt::Display for TriggerMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl std::str::FromStr for TriggerMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_name(&s.to_ascii_lowercase()).ok_or_else(|| {
            let names: Vec<_> = Self::ALL.iter().map(|m| m.name()).collect();
            format!("{s:?} is not a trigger mode; try {}", names.join(" or "))
        })
    }
}

/// One trigger's travel: as the pad reads it, and as the response curve shaped it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pull {
    /// `0.0` to `1.0`; what a press is judged by.
    pub raw: f32,
    /// What an axis the trigger drives is given.
    pub shaped: f32,
}

impl Pull {
    /// A digital trigger: pulled all the way or not at all.
    #[must_use]
    pub const fn button(held: bool) -> Self {
        let travel = if held { 1.0 } else { 0.0 };
        Self {
            raw: travel,
            shaped: travel,
        }
    }
}

impl TriggerMode {
    /// Adds what the left trigger (`brake`) and the right one (`throttle`) do to the buttons
    /// held and the two airbrake axes.
    pub fn bind(self, brake: Pull, throttle: Pull, held: &mut u32, airbrakes: &mut [f32; 2]) {
        match self {
            Self::Airbrakes => {
                for (pull, button, side) in [(brake, Button::L, 0), (throttle, Button::R, 1)] {
                    airbrakes[side] = airbrakes[side].max(pull.shaped);
                    if pull.raw > TRIGGER_THRESHOLD {
                        *held |= button.bit();
                    }
                }
            }
            Self::ThrustBrake => {
                if throttle.raw > TRIGGER_THRESHOLD {
                    *held |= Button::Cross.bit();
                }
                for side in airbrakes {
                    *side = side.max(brake.shaped);
                }
            }
        }
    }
}
