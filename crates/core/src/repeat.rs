//! What a pad does for a front end that steps on a direction's press: the left
//! stick as a d-pad, and a held direction that fires again.
//!
//! Every screen reads a direction as a press edge on an [`Input`] (`take`,
//! `is_pressed`), so the one place that makes a hold step is here, before any
//! screen looks. The desktop's `oag_input::Controls` and each console port run a
//! [`MenuNav`] a tick while a menu has the input, and never in a race, where the
//! stick steers and a direction is a held button. A screen that reads each
//! device apart (a split-screen Ship Select, LAN and online) gets the same from
//! a [`DeviceNav`].
//!
//! - **The repeat** is Omega's: a held direction fires again after [`REPEAT_FIRST`]
//!   and then every [`REPEAT_EVERY`] (`pad+0x10d0` and `+0x10d4`,
//!   `docs/ghidra/functions/ps4-omega-eu/campaign-map-pad.md`, confidence 84). The
//!   other titles take it: HD's own constants are unread and Pulse's list
//!   widgets author no repeat at all (`docs/ui/menu-input.md`).
//! - **The stick** presses the direction of its dominant axis once it is past
//!   [`STICK_ENTER`] and lets go below [`STICK_LEAVE`], so a stick resting
//!   between the two never flickers a press. Both are on the deadzoned,
//!   rescaled axis (`oag_input::pad::resolve`), so the raw deflection that presses is a
//!   little larger. **Chosen, not measured.**
//!
//! A keyboard direction takes no part: the operating system already repeats a
//! held key.

#[cfg(target_os = "psp")]
use alloc::vec::Vec;

use crate::buttons::{Button, Input};

/// Seconds a direction is held before it fires again.
pub const REPEAT_FIRST: f32 = 0.4;
/// Seconds between the fires that follow.
pub const REPEAT_EVERY: f32 = 0.12;
/// The deflection of the deadzoned stick that presses a direction.
pub const STICK_ENTER: f32 = 0.5;
/// The deflection below which a pressed stick direction lets go.
pub const STICK_LEAVE: f32 = 0.35;

/// The four step buttons, in the order the stick state indexes them.
const DIRECTIONS: [Button; 4] = [Button::Up, Button::Down, Button::Left, Button::Right];

/// The mask of the four directions.
#[must_use]
pub fn direction_mask() -> u32 {
    DIRECTIONS
        .iter()
        .fold(0, |mask, button| mask | button.bit())
}

/// One direction's hold.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hold {
    held: f32,
    due: f32,
}

impl Default for Hold {
    fn default() -> Self {
        Self {
            held: 0.0,
            due: REPEAT_FIRST,
        }
    }
}

impl Hold {
    /// One tick: whether a held direction fires again. The press itself is the
    /// button's own edge and is not a fire.
    fn step(&mut self, dt: f32, down: bool, was_down: bool) -> bool {
        if !down || !was_down {
            *self = Self::default();
            return false;
        }
        self.held += dt;
        if self.held >= self.due {
            self.due += REPEAT_EVERY;
            return true;
        }
        false
    }
}

/// One tick's result: the buttons to hold and the ones that fire again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Step {
    /// The pad's direction bits with the stick's added.
    pub held: u32,
    /// Directions that fire again this tick (an extra press edge each).
    pub fires: u32,
}

/// The pad's hold-repeat and stick-as-d-pad state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MenuNav {
    holds: [Hold; 4],
    was_down: u32,
    /// The direction the stick is pressing, as an index into [`DIRECTIONS`].
    stick: Option<usize>,
}

impl MenuNav {
    /// Forgets every hold, for a tick the menus do not have the input.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// One tick: `pad_held` is the pad's buttons, `stick` its deadzoned left
    /// stick (`x` right, `y` up).
    pub fn step(&mut self, dt: f32, pad_held: u32, stick: (f32, f32)) -> Step {
        self.stick = stick_direction(self.stick, stick);
        let mut held = pad_held & direction_mask();
        if let Some(index) = self.stick {
            held |= DIRECTIONS[index].bit();
        }
        let mut fires = 0;
        for (index, button) in DIRECTIONS.into_iter().enumerate() {
            let down = held & button.bit() != 0;
            let was_down = self.was_down & button.bit() != 0;
            if self.holds[index].step(dt, down, was_down) {
                fires |= button.bit();
            }
        }
        self.was_down = held;
        Step { held, fires }
    }

    /// One tick of a console's menus: `input` takes `pad_held`, and a direction that fires again
    /// as one more press. A console's stick is already in `pad_held` where it steps a menu.
    pub fn feed(&mut self, dt: f32, pad_held: u32, input: &mut Input) {
        let step = self.step(dt, pad_held, (0.0, 0.0));
        input.begin_frame(pad_held);
        input.press_again(step.fires);
    }
}

/// A [`MenuNav`] per device, for the screens that read each device's presses
/// (`oag_input::Controls::device_presses`) and not the merged snapshot.
#[derive(Debug, Clone)]
pub struct DeviceNav<D> {
    devices: Vec<(D, MenuNav)>,
}

impl<D> Default for DeviceNav<D> {
    fn default() -> Self {
        Self {
            devices: Vec::new(),
        }
    }
}

impl<D: Copy + PartialEq> DeviceNav<D> {
    /// Forgets every hold.
    pub fn reset(&mut self) {
        self.devices.clear();
    }

    /// One tick of `readings`, `(device, held buttons, deadzoned left stick)`: the directions each
    /// device presses beyond its d-pad's own press events, being the stick's new ones and the
    /// repeats. A device missing from `readings` is forgotten.
    pub fn step(&mut self, dt: f32, readings: &[(D, u32, (f32, f32))]) -> Vec<(D, u32)> {
        self.devices
            .retain(|(device, _)| readings.iter().any(|(read, ..)| read == device));
        let mut presses = Vec::new();
        for &(device, held, stick) in readings {
            let at = self
                .devices
                .iter()
                .position(|(known, _)| *known == device)
                .unwrap_or_else(|| {
                    self.devices.push((device, MenuNav::default()));
                    self.devices.len() - 1
                });
            let nav = &mut self.devices[at].1;
            let was_down = nav.was_down;
            let step = nav.step(dt, held, stick);
            let pressed = step.fires | (step.held & !was_down & !held);
            if pressed != 0 {
                presses.push((device, pressed));
            }
        }
        presses
    }
}

/// Which direction the stick presses, with the hysteresis: the dominant axis,
/// entered past [`STICK_ENTER`] and kept above [`STICK_LEAVE`].
fn stick_direction(current: Option<usize>, (x, y): (f32, f32)) -> Option<usize> {
    let vertical = y.abs() >= x.abs();
    let (axis, positive, negative) = if vertical { (y, 0, 1) } else { (x, 3, 2) };
    let index = if axis >= 0.0 { positive } else { negative };
    let reach = if current == Some(index) {
        STICK_LEAVE
    } else {
        STICK_ENTER
    };
    (axis.abs() > reach).then_some(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a console's menu loop does: the press, then nothing for the delay, then steps.
    #[test]
    fn a_fed_direction_repeats_and_no_other_button_does() {
        let dt = 1.0 / 60.0;
        let (mut nav, mut input) = (MenuNav::default(), Input::default());
        let mut pressed = |held: u32, button| {
            (0..60)
                .filter(|_| {
                    nav.feed(dt, held, &mut input);
                    input.is_pressed(button)
                })
                .count()
        };
        // 1, then from 0.4 s every 0.12 s for the rest of the second.
        assert!((5..=7).contains(&pressed(Button::Down.bit(), Button::Down)));
        assert_eq!(pressed(0, Button::Down), 0);
        assert_eq!(pressed(Button::Cross.bit(), Button::Cross), 1);
    }
}
