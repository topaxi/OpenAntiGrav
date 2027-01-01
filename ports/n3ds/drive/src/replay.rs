//! The pad mapping: a tick's raw input to the snapshot the simulation takes.

use crate::{Button, Input, InputSnapshot};
use oag_gameplay::triggers::{Pull, TriggerMode};

/// The circle pad's usable travel from its centre, and the dead centre taken out of it
/// (`oag_input::pad::{deadzone, STICK_DEADZONE}`). The travel is **chosen**.
pub const PAD_TRAVEL: f32 = 150.0;
const DEADZONE: f32 = 0.1;

fn larger(a: f32, b: f32) -> f32 {
    if b.abs() > a.abs() { b } else { a }
}

fn axis(raw: i16) -> f32 {
    let value = (f32::from(raw) / PAD_TRAVEL).clamp(-1.0, 1.0);
    let magnitude = value.abs();
    if magnitude <= DEADZONE {
        return 0.0;
    }
    let scaled = (magnitude - DEADZONE) / (1.0 - DEADZONE);
    scaled.min(1.0).copysign(value)
}

/// One tick's held buttons and raw circle pad.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pad {
    /// [`Button::bit`] of everything held.
    pub held: u32,
    pub x: i16,
    pub y: i16,
    /// Both airbrakes held by no shoulder's button ([`Pad::with_triggers`]).
    pub brake: bool,
}

impl Pad {
    /// The pad with a second pair of triggers, ZL and ZR, doing what `mode` has the desktop's
    /// L2 and R2 do.
    #[must_use]
    pub fn with_triggers(mut self, mode: TriggerMode, left: bool, right: bool) -> Self {
        let mut airbrakes = [0.0_f32; 2];
        mode.bind(
            Pull::button(left),
            Pull::button(right),
            &mut self.held,
            &mut airbrakes,
        );
        // One side alone comes with its shoulder's button; the brake is both without one.
        self.brake |= airbrakes[0] > 0.0 && airbrakes[1] > 0.0;
        self
    }

    /// The pad as a menu reads it where MENU BACK makes the triangle leave: it and the circle
    /// as each other, so that every screen keeps leaving on its own circle and helping on its
    /// own triangle. A race reads the pad as it is.
    #[must_use]
    pub fn for_menu(mut self, triangle_leaves: bool) -> Self {
        if triangle_leaves {
            let (circle, triangle) = (Button::Circle.bit(), Button::Triangle.bit());
            let held = self.held;
            self.held &= !(circle | triangle);
            if held & circle != 0 {
                self.held |= triangle;
            }
            if held & triangle != 0 {
                self.held |= circle;
            }
        }
        self
    }

    /// The snapshot the simulation takes; `buttons` keeps the edges between ticks.
    pub fn snapshot(self, buttons: &mut Input) -> InputSnapshot {
        buttons.begin_frame(self.held);
        let axis_of = |b: Button| if buttons.is_held(b) { 1.0 } else { 0.0 };
        // The d-pad steers and pitches too, the larger of the two winning, as `oag_input`
        // merges them.
        let digital_x = axis_of(Button::Right) - axis_of(Button::Left);
        let digital_y = axis_of(Button::Up) - axis_of(Button::Down);
        InputSnapshot {
            buttons: *buttons,
            stick_x: larger(digital_x, axis(self.x)),
            stick_y: larger(digital_y, axis(self.y)),
            airbrake_left: axis_of(Button::L).max(f32::from(u8::from(self.brake))),
            airbrake_right: axis_of(Button::R).max(f32::from(u8::from(self.brake))),
        }
        .sanitised()
    }
}
