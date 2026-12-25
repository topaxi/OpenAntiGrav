//! Gamepad to abstract button mapping, the pad's half of what
//! [`crate::keys`] does for a keyboard.
//!
//! Hardcoded, deliberately: there is no remapping UI and no Steam Input
//! integration yet (both stay planning, see
//! `docs/overview/modern-features.md`). The layout is the Steam Deck's, which
//! is an Xbox-shaped pad, and the mapping targets the same abstract button
//! layer the keyboard produces, so the simulation cannot tell which device a
//! snapshot came from.
//!
//! The shoulders are a 1:1 binding - L1 and R1 are the abstract `L` and `R`,
//! which are the two airbrakes. What the *analog triggers* do is a choice, and
//! [`TriggerMode`] is that choice; see its variants for the two mappings and
//! why the old one is still offered.
//!
//! Whichever mode is live, a trigger's travel is conditioned before it means
//! anything - [`condition`]. A pad's trigger does not rest at zero and often
//! does not reach one, and neither is a preference: it is a defect being
//! corrected, the way [`STICK_DEADZONE`] corrects a drifting stick.
//!
//! The mapping itself is [`map_button`] and [`resolve`], both free functions
//! over plain values, so every case is testable with no pad attached - which
//! is also why `just test` passes on a machine that has none.
//!
//! **And that is also the limit of what is verified here.** Every case is a
//! unit test, so the numbers a thumb would judge - [`TRIGGER_DEADZONE`],
//! [`TRIGGER_SATURATION`], and the spread
//! `oag_game::settings::TriggerSensitivity::OFFERED` puts on the menu row -
//! are asserted to be self-consistent and have never been felt. They are the
//! first thing to change if the brake reads wrong on real hardware, and
//! changing them breaks nothing but the tests that pin them to each other.

use log::{info, warn};
use oag_gameplay::input::Button;

mod rest;
mod rumble;

pub use rest::{STICK_REST, TRIGGER_REST};
pub use rumble::{silence_on_panic, silence_registered};

/// How far a trigger has to travel before it counts as a button press.
///
/// A resting trigger on a worn pad does not read exactly zero, and thrust that
/// engages itself is worse than thrust that needs a deliberate pull.
///
/// **Deliberately further than [`TRIGGER_DEADZONE`]**, and the gap is the
/// point: under [`TriggerMode::Airbrakes`] a trigger is braking from the
/// deadzone up but only counts as a *press* from here, so feathering the brake
/// through a corner cannot fire the veteran double-tap sideshift. Two
/// thresholds on one input reads as an oversight otherwise.
pub const TRIGGER_THRESHOLD: f32 = 0.25;

/// Trigger travel below this is treated as released.
///
/// The stick has [`STICK_DEADZONE`] and the triggers had nothing, which was
/// harmless only while a trigger's analog value went to thrust: a resting
/// trigger that reads `0.05` is 5% of an airbrake applied for a whole race.
pub const TRIGGER_DEADZONE: f32 = 0.10;

/// Trigger travel at or above this is treated as fully pulled.
///
/// The mirror of [`TRIGGER_DEADZONE`] at the other end. A pad whose trigger
/// tops out at `0.97` must still be able to ask for a full airbrake.
pub const TRIGGER_SATURATION: f32 = 0.95;

/// Stick movement below this is treated as centred.
///
/// [`oag_gameplay::InputSnapshot::sanitised`] clamps an axis into range; it
/// cannot tell drift from intent, which is what this is for.
///
/// `0.1`, per axis, then linear to full travel: the law HD, 2048 and Omega
/// share in `PlayerInput_Update` (static reading, confidence 80; see
/// `docs/ghidra/functions/ps4-omega-eu/player-input.md`). It was `0.15` until
/// 2026-10-07; Pulse PSP's own 0.2 deadzone and S-curve suit the PSP nub and
/// are not used here.
pub const STICK_DEADZONE: f32 = 0.1;

/// The narrowest and widest response curve [`TriggerConfig`] will apply.
///
/// The exponent arrives as a bare `f32` from a settings file, and an exponent
/// of zero is a trigger that is fully pulled the instant it leaves the
/// deadzone. Bounded for the reason `oag_game::settings::TriggerSensitivity`
/// is bounded, one layer up, rather than trusting that it was.
pub const CURVE_RANGE: std::ops::RangeInclusive<f32> = 0.25..=4.0;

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

/// How the analog triggers are read: what they do, and how hard.
///
/// One value rather than two arguments to [`resolve`], so the mode and the
/// curve cannot be passed in the wrong order and a test can state a whole
/// trigger setup on one line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriggerConfig {
    /// What L2 and R2 are bound to.
    pub mode: TriggerMode,
    /// The exponent applied to conditioned travel. `1.0` is linear; below it
    /// the brake arrives sooner, above it the low end is finer.
    ///
    /// Held clamped to [`CURVE_RANGE`] by [`Self::with_curve`], which is the
    /// only way in from outside.
    curve: f32,
    /// Whether the L1 shoulder is the race's flip or EMP button and no airbrake: it then raises
    /// [`Button::Flip`] alone, so a pulled L2 is the only thing that raises [`Button::L`] and the
    /// left airbrake (`oag_raceplay::RaceSim::l1_is_flip`). Clear, L1 raises both.
    pub l1_is_flip: bool,
}

impl Default for TriggerConfig {
    fn default() -> Self {
        Self {
            mode: TriggerMode::default(),
            curve: 1.0,
            l1_is_flip: false,
        }
    }
}

impl TriggerConfig {
    /// The same config with a new response curve, clamped to [`CURVE_RANGE`].
    ///
    /// A NaN exponent becomes linear rather than propagating: it would reach
    /// the airbrake axis, and `InputSnapshot::sanitised` maps NaN to zero, so
    /// the failure would look like an airbrake that quietly stopped working.
    #[must_use]
    pub fn with_curve(self, curve: f32) -> Self {
        let curve = if curve.is_nan() {
            1.0
        } else {
            curve.clamp(*CURVE_RANGE.start(), *CURVE_RANGE.end())
        };
        Self { curve, ..self }
    }

    /// The exponent in effect.
    #[must_use]
    pub fn curve(self) -> f32 {
        self.curve
    }
}

/// One trigger's raw travel as an axis: deadzoned, saturated, curved.
///
/// Rescaled between the two ends rather than merely clipped at them, so a
/// trigger still reaches both `0.0` and `1.0` instead of jumping from zero to
/// [`TRIGGER_DEADZONE`] and never arriving at full.
#[must_use]
pub fn condition(raw: f32, curve: f32) -> f32 {
    let raw = if raw.is_nan() {
        0.0
    } else {
        raw.clamp(0.0, 1.0)
    };
    let travel =
        ((raw - TRIGGER_DEADZONE) / (TRIGGER_SATURATION - TRIGGER_DEADZONE)).clamp(0.0, 1.0);
    // Guarded rather than left to `powf`, which answers 0^0 with 1 - a resting
    // trigger asking for a full airbrake.
    if travel == 0.0 {
        0.0
    } else {
        travel.powf(curve)
    }
}

/// Maps a pad button to an abstract button index, or `None` if it is not bound.
///
/// The action pad follows the original's own naming rather than the host pad's
/// letters: the South button is cross whatever the pad prints on it.
#[must_use]
pub fn map_button(pad: gilrs::Button) -> Option<Button> {
    Some(match pad {
        gilrs::Button::DPadUp => Button::Up,
        gilrs::Button::DPadDown => Button::Down,
        gilrs::Button::DPadLeft => Button::Left,
        gilrs::Button::DPadRight => Button::Right,
        gilrs::Button::South => Button::Cross,
        gilrs::Button::East => Button::Circle,
        gilrs::Button::West => Button::Square,
        gilrs::Button::North => Button::Triangle,
        gilrs::Button::LeftTrigger => Button::L,
        gilrs::Button::RightTrigger => Button::R,
        gilrs::Button::Start => Button::Start,
        gilrs::Button::Select => Button::Select,
        _ => return None,
    })
}

/// The abstract bits `pad` raises: L1 is the left airbrake and also the Eliminator flip, and in a
/// race where it is the flip ([`TriggerConfig::l1_is_flip`]) it is the flip alone.
pub(crate) fn bits_of(pad: gilrs::Button, button: Button, l1_is_flip: bool) -> u32 {
    if pad == gilrs::Button::LeftTrigger {
        if l1_is_flip {
            Button::Flip.bit()
        } else {
            button.bit() | Button::Flip.bit()
        }
    } else {
        button.bit()
    }
}

/// Every button [`map_button`] binds, which is what a poll reads.
pub const BOUND_BUTTONS: [gilrs::Button; 12] = [
    gilrs::Button::DPadUp,
    gilrs::Button::DPadDown,
    gilrs::Button::DPadLeft,
    gilrs::Button::DPadRight,
    gilrs::Button::South,
    gilrs::Button::East,
    gilrs::Button::West,
    gilrs::Button::North,
    gilrs::Button::LeftTrigger,
    gilrs::Button::RightTrigger,
    gilrs::Button::Start,
    gilrs::Button::Select,
];

/// One tick's raw readings off a pad, before they mean anything.
///
/// Split out from the pad itself so [`resolve`] - where every decision in this
/// module actually lives - can be driven from a test with no device attached.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reading {
    /// Abstract bits from the digital buttons, per [`map_button`].
    pub buttons: u32,
    /// Left stick, right positive.
    pub stick_x: f32,
    /// Left stick, up positive, which is the sign the keyboard's UP produces.
    pub stick_y: f32,
    /// R2, 0 to 1, raw. Named for what [`TriggerMode::ThrustBrake`] makes of
    /// it; under [`TriggerMode::Airbrakes`] it is the right airbrake.
    pub throttle: f32,
    /// L2, 0 to 1, raw. The left airbrake, or the brake - see
    /// [`Self::throttle`].
    pub brake: f32,
    /// A left airbrake pulled to this depth, 0 to 1, whatever the trigger
    /// mode: the on-screen GO button's analogue brake corners (see
    /// `oag_input::touch`). Zero on every real pad.
    pub airbrake_left: f32,
    /// The right airbrake's, as [`Self::airbrake_left`].
    pub airbrake_right: f32,
}

/// What a pad contributes to a snapshot.
///
/// Not a snapshot itself: a pad is one of the devices on the window, and the
/// buttons of all of them are merged into one [`crate::Input`] before any edge
/// is computed. See [`crate::Controls`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PadState {
    /// Abstract buttons held, the d-pad and whatever the triggers synthesise
    /// included - see [`TriggerMode`].
    pub held: u32,
    /// Steering, deadzoned.
    pub stick_x: f32,
    /// Pitch, deadzoned.
    pub stick_y: f32,
    /// Left airbrake: L1, or a conditioned trigger.
    pub airbrake_left: f32,
    /// Right airbrake: R1, or a conditioned trigger.
    pub airbrake_right: f32,
    /// The bits of [`Self::held`] that are buttons, without the ones a trigger (or the touch
    /// airbrake corners) raised: what a screen that reads the triggers as analogue acts on
    /// ([`crate::view`]).
    pub digital: u32,
}

/// Turns one tick's readings into what the pad contributes.
///
/// The whole mapping policy is here: the stick deadzone, and what
/// [`TriggerConfig`] says the triggers are.
///
/// # The shoulder term reads `reading.buttons`, not `held`
///
/// Not tidiness. Under [`TriggerMode::Airbrakes`] a pulled trigger *adds* its
/// shoulder's bit to `held`, so a `shoulder` closure over `held` would answer
/// `1.0` for a trigger at `0.4` and `.max` would quantise the pull straight
/// back to full travel - the exact granularity this mapping exists to keep.
/// The digital contribution is L1 and R1 and nothing else.
#[must_use]
pub fn resolve(reading: Reading, config: TriggerConfig) -> PadState {
    let mut held = reading.buttons;
    let shoulder = |button: Button| f32::from(u8::from(reading.buttons & button.bit() != 0));
    let mut airbrake_left = shoulder(Button::L).max(reading.airbrake_left);
    let mut airbrake_right = shoulder(Button::R).max(reading.airbrake_right);
    for (pull, button) in [
        (reading.airbrake_left, Button::L),
        (reading.airbrake_right, Button::R),
    ] {
        if pull > TRIGGER_THRESHOLD {
            held |= button.bit();
        }
    }

    match config.mode {
        TriggerMode::Airbrakes => {
            for (raw, button, axis) in [
                (reading.brake, Button::L, &mut airbrake_left),
                (reading.throttle, Button::R, &mut airbrake_right),
            ] {
                *axis = axis.max(condition(raw, config.curve));
                if raw > TRIGGER_THRESHOLD {
                    held |= button.bit();
                }
            }
        }
        TriggerMode::ThrustBrake => {
            if reading.throttle > TRIGGER_THRESHOLD {
                held |= Button::Cross.bit();
            }
            let brake = condition(reading.brake, config.curve);
            airbrake_left = airbrake_left.max(brake);
            airbrake_right = airbrake_right.max(brake);
        }
    }

    PadState {
        held,
        stick_x: deadzone(reading.stick_x),
        stick_y: deadzone(reading.stick_y),
        airbrake_left,
        airbrake_right,
        digital: reading.buttons,
    }
}

/// Zero inside the deadzone, and rescaled outside it so the axis still reaches
/// its full travel rather than jumping from 0 to [`STICK_DEADZONE`].
pub(crate) fn deadzone(value: f32) -> f32 {
    let magnitude = value.abs();
    if magnitude <= STICK_DEADZONE {
        return 0.0;
    }
    let scaled = (magnitude - STICK_DEADZONE) / (1.0 - STICK_DEADZONE);
    scaled.min(1.0) * value.signum()
}

/// Where a device with no assignment of its own goes under [`Seating::Merged`].
///
/// Slot 0: the human slot in `oag_gameplay::World::SINGLE_PLAYER`, and the one a
/// race has until something enables a second.
pub const DEFAULT_SLOT: usize = 0;

/// Whether a pad nobody assigned drives slot 0 or drives nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Seating {
    /// Every device without a slot of its own drives [`DEFAULT_SLOT`]:
    /// the single merged stream this module was until 2026-09-16, and still the
    /// default.
    #[default]
    Merged,
    /// `humans` slots, `0..humans`, are people. A pad nobody assigned **takes the
    /// lowest of them no other pad holds** when [`Assignment::reconcile`] first
    /// sees it, and drives nothing when none is free. **Chosen, not measured.**
    Seated {
        /// How many slots are people.
        humans: u8,
    },
}

/// Which grid slot each device drives.
///
/// **This replaces "every pad is one logical stream", which is what this module
/// did until 2026-09-16.** The old rule was written down as a design decision
/// rather than a limitation - "pads are merged rather than assigned to players:
/// there is one ship, and a Deck with a pad plugged into its dock should steer
/// from either" - and it was the right call while there was one ship. Split
/// screen, a second window and a remote client each need two devices to mean
/// two craft, and a merge cannot express that at all.
///
/// **The default is the old behaviour exactly** ([`Seating::Merged`]). Every pad
/// and the keyboard map to slot 0, so a Deck with a pad in its dock still
/// steers from either, and a single-pad session is identical to what it was.
/// A split-screen race replaces it with [`Self::seated`]: the keyboard and the
/// first pad on slot 0, each further pad on the next slot, in the order
/// [`Self::reconcile`] meets them. A pad that connects mid-race takes the lowest
/// slot no pad holds, and one that goes away frees its slot - the craft keeps
/// flying on an empty input until another pad takes it.
///
/// **A `Vec` of pairs rather than a map**, for the reason
/// `docs/architecture/determinism.md` gives: which slot a device drives decides
/// which craft an input steers, so it reaches simulation state, and a
/// `HashMap`'s iteration order is not stable between processes. At most eight
/// devices matter, so a linear scan is not worth a hash anyway.
///
/// **Generic over the pad's id** so the rules above are testable: `gilrs`'s
/// `GamepadId` has no public constructor, so a test cannot make two of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment<D = gilrs::GamepadId> {
    /// Pads that have been given a slot of their own, in assignment order.
    ///
    /// Under [`Seating::Merged`] a pad not in here drives [`DEFAULT_SLOT`],
    /// which is what keeps an unconfigured session working the way it always
    /// did.
    pads: Vec<(D, u8)>,
    /// Which slot the keyboard drives. Slot 0 until something says otherwise.
    keyboard: u8,
    /// What a pad with no entry above does.
    seating: Seating,
    /// Whether the keyboard was seated on a slot of its own (by the join
    /// screen) rather than left on slot 0 by default. A keyboard that holds its
    /// slot keeps a pad that reconnects from landing on it.
    keyboard_claimed: bool,
    /// Pads that were connected when the seats were set and did not take one.
    /// They stay out until they disconnect: a pad on the desk that nobody joined
    /// with must not take a seat the moment the race starts.
    benched: Vec<D>,
    /// Slots whose seat was given up ([`Self::unseat`]): nothing is seated on them
    /// again, however many pads connect.
    closed: Vec<u8>,
    /// Slots the keyboard can be moved onto: a multi-window race's windows' first
    /// seats ([`Self::set_keyboard_reach`]). **Chosen, not measured.** Each counts as
    /// driven ([`Self::drives`]) while the keyboard is on another, so the seat a person
    /// has left the keyboard for stays that person's (idle) rather than turning to
    /// the AI the moment the focus moves.
    keyboard_reach: Vec<u8>,
    /// What routes a key to the keyboard seat on [`Self::keyboard`]; see [`keyboards`].
    keyboard_binding: keyboards::Binding,
    /// The keyboard seats after the first, claimed by a press in a window that held none.
    more_keyboards: Vec<keyboards::Seat>,
}

impl<D> Default for Assignment<D> {
    fn default() -> Self {
        Self {
            pads: Vec::new(),
            keyboard: 0,
            seating: Seating::Merged,
            keyboard_claimed: false,
            benched: Vec::new(),
            closed: Vec::new(),
            keyboard_reach: Vec::new(),
            keyboard_binding: keyboards::Binding::Shared,
            more_keyboards: Vec::new(),
        }
    }
}

impl<D: Copy + PartialEq> Assignment<D> {
    /// `humans` people, slots `0..humans`, the keyboard on slot 0 and no pad
    /// seated yet: [`Self::reconcile`] seats them as it meets them. `humans` is
    /// held to `1..=MAX_PLAYERS`.
    #[must_use]
    pub fn seated(humans: usize) -> Self {
        let humans = humans.clamp(1, oag_gameplay::MAX_PLAYERS);
        Self {
            pads: Vec::new(),
            keyboard: 0,
            seating: Seating::Seated {
                humans: u8::try_from(humans).unwrap_or(u8::MAX),
            },
            keyboard_claimed: false,
            benched: Vec::new(),
            closed: Vec::new(),
            keyboard_reach: Vec::new(),
            keyboard_binding: keyboards::Binding::Shared,
            more_keyboards: Vec::new(),
        }
    }

    /// Seats the keyboard on `slot` **as a player**, which keeps a pad that
    /// connects later from taking the same slot ([`Self::assign_keyboard`] alone
    /// leaves the slot shared, as `--players` does on slot 0).
    pub fn claim_keyboard(&mut self, slot: usize) {
        self.assign_keyboard(slot);
        self.keyboard_claimed = true;
    }

    /// Keeps every pad in `connected` out of the seats until it disconnects:
    /// the pads that were plugged in when the join screen seated its players
    /// and did not join.
    pub fn bench(&mut self, connected: &[D]) {
        for id in connected {
            if !self.pads.iter().any(|(held, _)| held == id) && !self.benched.contains(id) {
                self.benched.push(*id);
            }
        }
    }

    /// Gives up `slot`'s seat: the pads on it are [benched](Self::bench) until they
    /// disconnect, a keyboard on it goes back to [`DEFAULT_SLOT`], and nothing is
    /// seated on it again. Afterwards [`Self::drives`] is `false` for `slot` (unless it
    /// is the default slot, which the keyboard always holds), which is what makes the
    /// race fly it as the AI. What closing a multi-window race's window does.
    pub fn unseat(&mut self, slot: usize) {
        let Ok(slot) = u8::try_from(slot) else {
            return;
        };
        let (left, kept): (Vec<_>, Vec<_>) =
            self.pads.drain(..).partition(|(_, held)| *held == slot);
        self.pads = kept;
        self.benched.extend(left.into_iter().map(|(id, _)| id));
        if self.keyboard == slot {
            self.keyboard = DEFAULT_SLOT as u8;
            self.keyboard_claimed = false;
            self.keyboard_binding = keyboards::Binding::Shared;
        }
        self.more_keyboards.retain(|seat| seat.slot != slot);
        if !self.closed.contains(&slot) {
            self.closed.push(slot);
        }
        self.keyboard_reach.retain(|reach| *reach != slot);
    }

    /// Sets the slots the keyboard can be moved onto (a multi-window race: each window's
    /// first seat), replacing the last set. A slot past the grid or [closed](Self::unseat)
    /// is ignored. All of them count as [driven](Self::drives), the one the keyboard is
    /// on or not, so moving the keyboard between windows never hands a seat to the AI.
    pub fn set_keyboard_reach(&mut self, slots: &[usize]) {
        self.keyboard_reach = slots
            .iter()
            .filter_map(|slot| u8::try_from(*slot).ok())
            .filter(|slot| usize::from(*slot) < oag_gameplay::MAX_PLAYERS)
            .filter(|slot| !self.closed.contains(slot))
            .collect();
    }

    /// The slots the keyboard can be moved onto. See [`Self::set_keyboard_reach`].
    #[must_use]
    pub fn keyboard_reach(&self) -> Vec<usize> {
        self.keyboard_reach
            .iter()
            .map(|slot| usize::from(*slot))
            .collect()
    }

    /// How many slots are people under [`Seating::Seated`], or `None` merged.
    #[must_use]
    pub fn humans(&self) -> Option<usize> {
        match self.seating {
            Seating::Merged => None,
            Seating::Seated { humans } => Some(usize::from(humans)),
        }
    }

    /// Which slot `id` drives, or `None` when it drives nothing - only possible
    /// seated, for a pad that found no free slot.
    #[must_use]
    pub fn slot_of(&self, id: D) -> Option<usize> {
        let own = self
            .pads
            .iter()
            .find(|(candidate, _)| *candidate == id)
            .map(|(_, slot)| usize::from(*slot));
        match self.seating {
            Seating::Merged => own.or(Some(DEFAULT_SLOT)),
            Seating::Seated { .. } => own,
        }
    }

    /// Puts `id` on `slot`, replacing whatever it drove before.
    ///
    /// A slot past the grid is ignored rather than clamped: clamping would
    /// silently put two people on one craft, which is harder to notice than a
    /// pad that did not take.
    pub fn assign_pad(&mut self, id: D, slot: usize) {
        let Ok(slot) = u8::try_from(slot) else {
            return;
        };
        if usize::from(slot) >= oag_gameplay::MAX_PLAYERS {
            return;
        }
        match self.pads.iter_mut().find(|(candidate, _)| *candidate == id) {
            Some(entry) => entry.1 = slot,
            None => self.pads.push((id, slot)),
        }
    }

    /// Which slot the keyboard drives.
    #[must_use]
    pub fn keyboard_slot(&self) -> usize {
        usize::from(self.keyboard)
    }

    /// Puts the keyboard on `slot`, ignoring one past the grid.
    pub fn assign_keyboard(&mut self, slot: usize) {
        if slot < oag_gameplay::MAX_PLAYERS
            && let Ok(slot) = u8::try_from(slot)
        {
            self.keyboard = slot;
            self.more_keyboards.retain(|seat| seat.slot != slot);
        }
    }

    /// Brings the table in line with the pads connected right now, in the order
    /// the backend lists them. Run on every poll rather than on connect events,
    /// so a pad plugged in between two polls and one that was never announced
    /// are the same case.
    ///
    /// Merged, nothing changes. Seated, a pad that is gone loses its slot and
    /// each new one takes the lowest slot below `humans` no pad holds (nor a
    /// keyboard that [`Self::claim_keyboard`] seated); **a pad that finds none
    /// drives nothing** (chosen, not measured: merging it into slot 0 would put
    /// two people on one craft, the failure [`Self::assign_pad`] refuses). A
    /// [benched](Self::bench) pad is left alone until it disconnects.
    pub fn reconcile(&mut self, connected: &[D]) {
        let Seating::Seated { humans } = self.seating else {
            return;
        };
        self.pads.retain(|(id, _)| connected.contains(id));
        self.benched.retain(|id| connected.contains(id));
        let (keyboard, claimed) = (self.keyboard, self.keyboard_claimed);
        for id in connected {
            if self.pads.iter().any(|(held, _)| held == id) || self.benched.contains(id) {
                continue;
            }
            let free = (0..humans).find(|slot| {
                self.pads.iter().all(|(_, held)| held != slot)
                    && !(claimed && *slot == keyboard)
                    && !self.more_keyboards.iter().any(|seat| seat.slot == *slot)
                    && !self.closed.contains(slot)
            });
            if let Some(slot) = free {
                self.pads.push((*id, slot));
            }
        }
    }

    /// Whether something is on `slot` right now: the keyboard, which is always
    /// plugged in, or a pad [`Self::reconcile`] has seated there. What a race asks
    /// to know which of its local slots still have a person at them.
    #[must_use]
    pub fn drives(&self, slot: usize) -> bool {
        self.keyboard_slot() == slot
            || self
                .more_keyboards
                .iter()
                .any(|seat| usize::from(seat.slot) == slot)
            || self
                .keyboard_reach
                .iter()
                .any(|reach| usize::from(*reach) == slot)
            || self.pads.iter().any(|(_, held)| usize::from(*held) == slot)
    }

    /// Whether every device still drives [`DEFAULT_SLOT`].
    ///
    /// What a caller asks to know it is in the single-player case - the one
    /// where a merged read and a per-slot read are the same thing.
    #[must_use]
    pub fn is_single_player(&self) -> bool {
        self.seating == Seating::Merged
            && self.keyboard_slot() == DEFAULT_SLOT
            && self
                .pads
                .iter()
                .all(|(_, slot)| usize::from(*slot) == DEFAULT_SLOT)
    }
}

/// Every pad attached to the machine, read per player slot.
///
/// A machine with no pad, or a platform `gilrs` cannot open, is not an error -
/// it is a keyboard-only session, which is what every headless capture and CI
/// run is.
///
/// Which pad drives which craft is [`Assignment`]; by default all of them drive
/// slot 0, which is the single merged stream this type used to be able to
/// produce and nothing else.
pub struct Pad {
    gilrs: Option<gilrs::Gilrs>,
    /// What [`Self::poll`] makes of the analog triggers. Held here rather than
    /// passed in per tick because it is a pilot preference that outlives any
    /// one frame, and the frame has no business knowing about it.
    triggers: TriggerConfig,
    /// Which slot each attached pad drives. See [`Assignment`].
    assignment: Assignment,
    /// What Steam said about the controllers behind its virtual ones.
    launch: crate::prompt::Launch,
    /// The family (`None` when unknown) of the real pad last pressed since
    /// [`Self::take_activity`]; the outer `None` is no activity.
    active: Option<Option<oag_title::prompts::PromptFamily>>,
    /// Which real pad pressed which bound buttons since [`Self::take_presses`],
    /// off the backend's own press events - so a press shorter than a tick still
    /// counts, and the join screen can tell two pads apart before either has a
    /// slot.
    presses: Vec<(gilrs::GamepadId, u32)>,
    /// The motors opened so far. See [`rumble`].
    rumble: rumble::Effects,
    /// The music controls, read off the same events and kept out of the abstract buttons.
    music: crate::music::Tracker,
    /// Which control does which music action. Empty until [`Self::set_music_bindings`].
    music_bindings: crate::music::MusicBindings,
    /// What the last [`Self::poll_players`] read for the screens that only look at a race.
    view: crate::view::ViewRaw,
    /// Each assigned pad's own reading, see [`Self::device_readings`].
    device_readings: Vec<(gilrs::GamepadId, u32, (f32, f32))>,
    /// Which analog channels have been seen at rest. See [`rest`].
    rest: rest::RestGuard,
    /// The pads already reported in the log.
    announced: Vec<gilrs::GamepadId>,
}

impl std::fmt::Debug for Pad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pad")
            .field("available", &self.gilrs.is_some())
            .finish()
    }
}

impl Default for Pad {
    fn default() -> Self {
        Self::new()
    }
}

impl Pad {
    /// Opens the pad subsystem, or reports why it could not and carries on.
    #[must_use]
    pub fn new() -> Self {
        let triggers = TriggerConfig::default();
        match gilrs::Gilrs::new() {
            Ok(gilrs) => Self {
                gilrs: Some(gilrs),
                triggers,
                assignment: Assignment::default(),
                launch: crate::prompt::Launch::from_process(),
                active: None,
                presses: Vec::new(),
                rumble: rumble::Effects::default(),
                music: crate::music::Tracker::default(),
                music_bindings: crate::music::MusicBindings::default(),
                view: crate::view::ViewRaw::default(),
                device_readings: Vec::new(),
                rest: rest::RestGuard::default(),
                announced: Vec::new(),
            },
            Err(e) => {
                warn!("no gamepad support ({e}); keyboard only");
                Self {
                    gilrs: None,
                    triggers,
                    assignment: Assignment::default(),
                    launch: crate::prompt::Launch::default(),
                    active: None,
                    presses: Vec::new(),
                    rumble: rumble::Effects::default(),
                    music: crate::music::Tracker::default(),
                    music_bindings: crate::music::MusicBindings::default(),
                    view: crate::view::ViewRaw::default(),
                    device_readings: Vec::new(),
                    rest: rest::RestGuard::default(),
                    announced: Vec::new(),
                }
            }
        }
    }

    /// A pad that was never opened, and so reads as nothing held.
    ///
    /// What a run that must not touch a device gets: a headless capture, a
    /// test, CI. Opening `gilrs` talks to udev, and a test that reads whatever
    /// pad the developer happens to have plugged in is a test that fails for
    /// one person.
    #[must_use]
    pub fn none() -> Self {
        Self {
            gilrs: None,
            triggers: TriggerConfig::default(),
            assignment: Assignment::default(),
            launch: crate::prompt::Launch::default(),
            active: None,
            presses: Vec::new(),
            rumble: rumble::Effects::default(),
            music: crate::music::Tracker::default(),
            music_bindings: crate::music::MusicBindings::default(),
            view: crate::view::ViewRaw::default(),
            device_readings: Vec::new(),
            rest: rest::RestGuard::default(),
            announced: Vec::new(),
        }
    }

    /// Whether a pad subsystem was opened at all.
    #[must_use]
    pub fn is_available(&self) -> bool {
        self.gilrs.is_some()
    }

    /// Binds the analog triggers to something else.
    ///
    /// Takes effect on the next [`Self::poll`], which is why nothing has to be
    /// restarted for a menu row to change it: no state is carried across a
    /// tick by either mapping.
    pub fn set_trigger_mode(&mut self, mode: TriggerMode) {
        self.triggers.mode = mode;
    }

    /// Sets the trigger response curve, clamped by
    /// [`TriggerConfig::with_curve`].
    pub fn set_trigger_curve(&mut self, curve: f32) {
        self.triggers = self.triggers.with_curve(curve);
    }

    /// Whether L1 is the race's flip or EMP button and not an airbrake. See
    /// [`TriggerConfig::l1_is_flip`].
    pub fn set_l1_is_flip(&mut self, l1_is_flip: bool) {
        self.triggers.l1_is_flip = l1_is_flip;
    }

    /// How the triggers are being read right now.
    #[must_use]
    pub fn triggers(&self) -> TriggerConfig {
        self.triggers
    }

    /// Names every connected pad.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        let Some(gilrs) = &self.gilrs else {
            return Vec::new();
        };
        gilrs
            .gamepads()
            .filter(|(_, pad)| is_real_pad(pad))
            .map(|(_, pad)| pad.name().to_string())
            .collect()
    }

    /// Names every device the OS lists as a joystick that is not a gamepad
    /// (a keyboard's consumer-control interface, say), with its id, for the
    /// log. Nothing reads these.
    #[must_use]
    pub fn ignored(&self) -> Vec<String> {
        let Some(gilrs) = &self.gilrs else {
            return Vec::new();
        };
        gilrs
            .gamepads()
            .filter(|(_, pad)| !is_real_pad(pad))
            .map(|(_, pad)| {
                let info = pad_info(&pad);
                format!("{} ({})", info.name, crate::prompt::uuid_string(info.uuid))
            })
            .collect()
    }

    /// The prompt family of the first attached real pad: the outer `None`
    /// with none, the inner one when its family is unknown.
    #[must_use]
    pub fn first_family(&self) -> Option<Option<oag_title::prompts::PromptFamily>> {
        let gilrs = self.gilrs.as_ref()?;
        gilrs
            .gamepads()
            .find(|(_, pad)| is_real_pad(pad))
            .map(|(_, pad)| self.launch.family_of(&pad_info(&pad)))
    }

    /// The family of the real pad pressed or pushed since the last call, and
    /// clears it: the outer `None` is no activity, the inner one a pad of
    /// unknown family. Feeds [`crate::prompt::Detector::note_pad`].
    pub fn take_activity(&mut self) -> Option<Option<oag_title::prompts::PromptFamily>> {
        self.active.take()
    }

    /// Which slot each attached pad drives.
    #[must_use]
    pub fn assignment(&self) -> &Assignment {
        &self.assignment
    }

    /// The assignment, to change. See [`Assignment::assign_pad`].
    pub fn assignment_mut(&mut self) -> &mut Assignment {
        &mut self.assignment
    }

    /// Drains the event queue and reads every pad into the slot it drives.
    ///
    /// The events have to be drained for `gilrs` to update the state this then
    /// reads, so polling is not optional even though nothing here looks at an
    /// individual event.
    ///
    /// **Pads sharing a slot are still merged into one reading**, which is what
    /// makes the default assignment identical to the single merged stream this
    /// used to produce: with every pad on slot 0, slot 0's entry is the old
    /// `poll`'s answer and the other seven are [`PadState::default`].
    pub fn poll_players(&mut self) -> [PadState; oag_gameplay::MAX_PLAYERS] {
        let triggers = self.triggers;
        let mut readings = [Reading::default(); oag_gameplay::MAX_PLAYERS];
        self.view = crate::view::ViewRaw::default();
        self.device_readings.clear();
        if let Some(gilrs) = &mut self.gilrs {
            while let Some(event) = gilrs.next_event() {
                if matches!(event.event, gilrs::EventType::Disconnected) {
                    self.rumble.forget(event.id);
                    self.music.release_all();
                }
                // A new pad can come back under an old id.
                if matches!(
                    event.event,
                    gilrs::EventType::Connected | gilrs::EventType::Disconnected
                ) {
                    self.rest.forget(event.id);
                    self.announced.retain(|id| *id != event.id);
                }
                if let Some((channel, value)) = reported(&gilrs.gamepad(event.id), &event.event)
                    && is_real_pad(&gilrs.gamepad(event.id))
                {
                    self.rest.observe(event.id, channel, value);
                }
                if is_real_pad(&gilrs.gamepad(event.id)) {
                    match event.event {
                        gilrs::EventType::ButtonPressed(button, code) => {
                            self.music.note(
                                self.music_bindings.rows(),
                                button,
                                code.into_u32(),
                                true,
                            );
                        }
                        gilrs::EventType::ButtonReleased(button, code) => {
                            self.music.note(
                                self.music_bindings.rows(),
                                button,
                                code.into_u32(),
                                false,
                            );
                        }
                        _ => {}
                    }
                }
                if let gilrs::EventType::ButtonPressed(button, _) = event.event
                    && let Some(bit) = map_button(button)
                        .map(|mapped| bits_of(button, mapped, self.triggers.l1_is_flip))
                    && is_real_pad(&gilrs.gamepad(event.id))
                {
                    match self.presses.iter_mut().find(|(id, _)| *id == event.id) {
                        Some((_, bits)) => *bits |= bit,
                        None => self.presses.push((event.id, bit)),
                    }
                }
            }

            let connected: Vec<gilrs::GamepadId> = gilrs
                .gamepads()
                .filter(|(_, pad)| pad.is_connected() && is_real_pad(pad))
                .map(|(id, _)| id)
                .collect();
            self.assignment.reconcile(&connected);
            for id in &connected {
                if !self.announced.contains(id) {
                    self.announced.push(*id);
                    announce(&gilrs.gamepad(*id), self.assignment.slot_of(*id));
                }
            }

            for (id, pad) in gilrs.gamepads() {
                if !is_real_pad(&pad) {
                    continue;
                }
                let Some(slot) = self.assignment.slot_of(id) else {
                    continue;
                };
                let Some(reading) = readings.get_mut(slot) else {
                    continue;
                };
                let before = reading.buttons;
                let mut own = 0;
                for bound_button in BOUND_BUTTONS {
                    if pad.is_pressed(bound_button)
                        && let Some(button) = map_button(bound_button)
                    {
                        own |= bits_of(bound_button, button, triggers.l1_is_flip);
                    }
                }
                reading.buttons |= own;
                for button in [gilrs::Button::LeftTrigger2, gilrs::Button::RightTrigger2] {
                    if !is_analog(&pad, button) {
                        self.rest.trust(id, trigger_channel(button));
                    }
                }
                let ((left_x, left_y), held) =
                    self.rest.add(id, sample(&pad), reading, &mut self.view);
                for held in held {
                    warn_held(pad.name(), held);
                }
                self.device_readings
                    .push((id, own, (deadzone(left_x), deadzone(left_y))));
                let pushed = left_x.abs() > ACTIVITY_STICK || left_y.abs() > ACTIVITY_STICK;
                if pushed || reading.buttons != before {
                    self.active = Some(self.launch.family_of(&pad_info(&pad)));
                }
            }
        }
        readings.map(|reading| resolve(reading, triggers))
    }

    /// Each pad's own buttons and deadzoned left stick, as the last [`Self::poll_players`] read
    /// them.
    pub(crate) fn device_readings(&self) -> &[(gilrs::GamepadId, u32, (f32, f32))] {
        &self.device_readings
    }

    /// What the last [`Self::poll_players`] read for the view-side screens: the right stick, the
    /// left stick on its own and the triggers' travel, before any of it means a button.
    #[must_use]
    pub fn view_raw(&self) -> crate::view::ViewRaw {
        self.view
    }

    /// The bound buttons each real pad pressed since the last call, and clears
    /// them. What the join screen reads: it has to know *which* pad pressed
    /// confirm, and before anyone has joined every pad is merged into slot 0.
    pub fn take_presses(&mut self) -> Vec<(gilrs::GamepadId, u32)> {
        std::mem::take(&mut self.presses)
    }

    /// Replaces the table the music controls are read through.
    pub fn set_music_bindings(&mut self, bindings: crate::music::MusicBindings) {
        self.music.release_all();
        self.music_bindings = bindings;
    }

    /// What the music controls did since the last call (see [`crate::music`]).
    pub fn take_music(&mut self) -> crate::music::MusicInput {
        self.music.take()
    }

    /// The real pads connected now, in the order the backend lists them.
    #[must_use]
    pub fn connected(&self) -> Vec<gilrs::GamepadId> {
        self.gilrs.as_ref().map_or_else(Vec::new, |gilrs| {
            gilrs
                .gamepads()
                .filter(|(_, pad)| pad.is_connected() && is_real_pad(pad))
                .map(|(id, _)| id)
                .collect()
        })
    }

    /// The name the backend gives `id`, or `None` when it is gone.
    #[must_use]
    pub fn name_of(&self, id: gilrs::GamepadId) -> Option<String> {
        let pad = self.gilrs.as_ref()?.connected_gamepad(id)?;
        Some(pad.name().to_string())
    }

    /// What slot 0's pads contribute, which under the default assignment is
    /// every pad on the machine.
    ///
    /// [`Self::poll_players`]'s first entry, kept as its own call because the
    /// front end has one cursor and one menu no matter how many people are
    /// racing.
    pub fn poll(&mut self) -> PadState {
        self.poll_players()[DEFAULT_SLOT]
    }
}

/// How far a stick must be pushed before it counts as the player using the
/// pad rather than drift, for the prompt family's last-used tracking.
const ACTIVITY_STICK: f32 = 0.5;

fn pad_info(pad: &gilrs::Gamepad<'_>) -> crate::prompt::PadInfo {
    crate::prompt::PadInfo {
        name: pad.name().to_string(),
        vendor_id: pad.vendor_id(),
        product_id: pad.product_id(),
        uuid: Some(pad.uuid()),
    }
}

/// What the backend knows of `pad`'s hardware, for [`crate::prompt::is_gamepad`].
fn pad_caps(pad: &gilrs::Gamepad<'_>) -> crate::prompt::PadCaps {
    let state = pad.state();
    let has_button = |button| {
        pad.button_code(button)
            .is_some_and(|code| state.button_data(code).is_some())
    };
    let has_axis = |axis| {
        pad.axis_code(axis)
            .is_some_and(|code| state.axis_data(code).is_some())
    };
    let count =
        |flags: &[bool]| u8::try_from(flags.iter().filter(|set| **set).count()).unwrap_or(0);
    crate::prompt::PadCaps {
        sdl_mapped: mapped(pad.mapping_source(), pad.uuid(), Backend::of_this_build()),
        face_buttons: count(&[
            has_button(gilrs::Button::South),
            has_button(gilrs::Button::East),
            has_button(gilrs::Button::West),
            has_button(gilrs::Button::North),
        ]),
        stick_axes: count(&[
            has_axis(gilrs::Axis::LeftStickX),
            has_axis(gilrs::Axis::LeftStickY),
        ]),
        dpad: [
            gilrs::Button::DPadUp,
            gilrs::Button::DPadDown,
            gilrs::Button::DPadLeft,
            gilrs::Button::DPadRight,
        ]
        .into_iter()
        .all(has_button)
            || (has_axis(gilrs::Axis::DPadX) && has_axis(gilrs::Axis::DPadY)),
    }
}

/// Whether the OS's joystick is a gamepad at all, for the controls and the
/// prompts alike. A keyboard's system-control interface is listed as a
/// joystick and is neither.
/// The gilrs backend a build reads pads through, where it decides what counts as mapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backend {
    /// A browser's Gamepad API.
    Web,
    /// Windows Gaming Input.
    Windows,
    /// Every other platform's backend.
    Other,
}

impl Backend {
    const fn of_this_build() -> Self {
        if cfg!(target_arch = "wasm32") {
            Self::Web
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Other
        }
    }
}

/// Whether a pad counts as mapped, so it is a gamepad before any of its buttons has moved.
///
/// - It has an SDL mapping.
/// - It came through a browser's Gamepad API, which lists game controllers only (`docs/tools/web.md`,
///   "Gamepads").
/// - Windows Gaming Input classes it as a `Gamepad`, the XInput kind (Xbox pads, Steam Input's
///   virtual pads): gilrs gives those a nil UUID and no SDL mapping (`docs/tools/gamepads.md`,
///   "Windows").
///
/// The last two matter because those backends hold no state for a button until it moves, so the
/// button and axis counts [`crate::prompt::is_gamepad`] otherwise reads are zero on an untouched
/// pad, and the pad would count only after enough of its buttons had been pressed.
fn mapped(source: gilrs::MappingSource, uuid: [u8; 16], backend: Backend) -> bool {
    source == gilrs::MappingSource::SdlMappings
        || backend == Backend::Web
        || (backend == Backend::Windows && uuid == [0; 16])
}

pub(crate) fn is_real_pad(pad: &gilrs::Gamepad<'_>) -> bool {
    crate::prompt::is_gamepad(&pad_info(pad), pad_caps(pad))
}

/// The line a pad gets the first time it is seen.
fn announce(pad: &gilrs::Gamepad<'_>, slot: Option<usize>) {
    info!(
        "gamepad: {} (vendor {:04x}, product {:04x}, mapping {:?}, {})",
        pad.name(),
        pad.vendor_id().unwrap_or(0),
        pad.product_id().unwrap_or(0),
        pad.mapping_source(),
        slot.map_or_else(|| "no slot".to_owned(), |slot| format!("slot {slot}")),
    );
}

fn warn_held(name: &str, held: rest::Held) {
    warn!(
        "gamepad {name}: {} reads {:+.2} and has not been at rest yet; ignored until it has \
         (--probe-pad shows what the pad reports)",
        held.channel.name(),
        held.value,
    );
}

const fn trigger_channel(button: gilrs::Button) -> rest::Channel {
    match button {
        gilrs::Button::LeftTrigger2 => rest::Channel::L2,
        _ => rest::Channel::R2,
    }
}

/// Whether the backend reads `button` off an axis, which can rest part way. A digital button
/// has no axis range.
fn is_analog(pad: &gilrs::Gamepad<'_>, button: gilrs::Button) -> bool {
    pad.button_code(button)
        .is_some_and(|code| pad.deadzone(code).is_some())
}

/// The guarded channel an event reports, with its value.
fn reported(pad: &gilrs::Gamepad<'_>, event: &gilrs::EventType) -> Option<(rest::Channel, f32)> {
    match *event {
        gilrs::EventType::AxisChanged(axis, value, _) => {
            let channel = match axis {
                gilrs::Axis::LeftStickX => rest::Channel::LeftX,
                gilrs::Axis::LeftStickY => rest::Channel::LeftY,
                gilrs::Axis::RightStickX => rest::Channel::RightX,
                gilrs::Axis::RightStickY => rest::Channel::RightY,
                _ => return None,
            };
            Some((channel, value))
        }
        gilrs::EventType::ButtonChanged(
            button @ (gilrs::Button::LeftTrigger2 | gilrs::Button::RightTrigger2),
            value,
            _,
        ) if is_analog(pad, button) => Some((trigger_channel(button), value)),
        _ => None,
    }
}

/// What `pad` reads on its analog channels, `None` where it has reported nothing yet.
fn sample(pad: &gilrs::Gamepad<'_>) -> rest::Sample {
    let state = pad.state();
    let stick = |axis| {
        let code = pad.axis_code(axis)?;
        (state.axis_data(code).is_some() || state.button_data(code).is_some())
            .then(|| pad.value(axis))
    };
    let trigger = |button| {
        pad.button_data(button)
            .is_some()
            .then(|| analog(pad, button))
    };
    rest::Sample {
        left: (
            stick(gilrs::Axis::LeftStickX),
            stick(gilrs::Axis::LeftStickY),
        ),
        right: (
            stick(gilrs::Axis::RightStickX),
            stick(gilrs::Axis::RightStickY),
        ),
        l2: trigger(gilrs::Button::LeftTrigger2),
        r2: trigger(gilrs::Button::RightTrigger2),
    }
}

/// A trigger's analog travel, falling back to its digital state on a pad whose
/// mapping does not report one.
fn analog(pad: &gilrs::Gamepad<'_>, button: gilrs::Button) -> f32 {
    pad.button_data(button).map_or_else(
        || f32::from(u8::from(pad.is_pressed(button))),
        |data| data.value(),
    )
}

/// Two devices' contributions to one slot as one: buttons together, each axis
/// the larger.
#[must_use]
pub fn merge_states(a: PadState, b: PadState) -> PadState {
    PadState {
        held: a.held | b.held,
        stick_x: larger(a.stick_x, b.stick_x),
        stick_y: larger(a.stick_y, b.stick_y),
        airbrake_left: a.airbrake_left.max(b.airbrake_left),
        airbrake_right: a.airbrake_right.max(b.airbrake_right),
        digital: a.digital | b.digital,
    }
}

/// Whichever reading is further from centre, sign kept.
pub(crate) fn larger(a: f32, b: f32) -> f32 {
    if b.abs() > a.abs() { b } else { a }
}

mod keyboards;
pub use keyboards::{Binding, KeyboardId};

#[cfg(test)]
mod tests;
