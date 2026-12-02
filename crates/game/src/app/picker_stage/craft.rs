//! The player's own hands on `Team Selection`'s craft: the pad's right stick, zoom button and
//! left stick, and a pointer's drag and wheel over the craft's frame, as
//! [`crate::preview::ship_model::control`] reads them.

use oag_gameplay::input::Button;
use oag_input::Controls;
use oag_ui::pointer::{Pointer, contains};

use super::PickerStage;
use crate::preview::ship_model::control::Craft;
use crate::preview::ship_model::{Framing, ShipPlayer};
use crate::preview::track_model::Turntable;

/// What a draw between two 60 Hz steps of the screen needs of the step before: the poses the
/// previous step left, and how far into the next one the frame is. Draw-side only, as the
/// race's `RaceView` history is (`docs/rendering/between-ticks.md`, "The front end").
#[derive(Debug, Clone, Copy)]
pub(super) struct StepBlend {
    /// How far the frame is from the last step to the next, 1 being the last step exactly.
    alpha: f32,
    /// The seconds a step makes.
    dt: f32,
    /// The selection the poses below belong to: a step to another one draws without a blend.
    selection: Option<usize>,
    ship: Option<ShipPlayer>,
    turntable: Turntable,
}

impl StepBlend {
    /// A step to `selection` took place, `dt` seconds long, from the poses `before` to the ones
    /// `now`.
    fn stepped(
        &mut self,
        selection: usize,
        dt: f32,
        before: (Option<ShipPlayer>, Turntable),
        now: Turntable,
    ) {
        let same = self.selection == Some(selection);
        *self = Self {
            dt,
            selection: Some(selection),
            ship: before.0.filter(|_| same),
            turntable: if same { before.1 } else { now },
            alpha: self.alpha,
        };
    }

    fn craft(&self, now: Option<&ShipPlayer>) -> (Craft, Option<Framing>) {
        let Some(now) = now else {
            return (Craft::default(), None);
        };
        match self.ship.as_ref() {
            Some(before) => now.between(before, self.alpha),
            None => (now.craft(), now.framing()),
        }
    }

    /// `seconds`, the screen's clock at the last step, less the part of a step the frame is
    /// short of the next one.
    fn seconds(&self, seconds: f32) -> f32 {
        if self.selection.is_some() {
            (seconds - (1.0 - self.alpha) * self.dt).max(0.0)
        } else {
            seconds
        }
    }

    fn turntable(&self, now: &Turntable, law: Option<&oag_title::CircuitTurntable>) -> Turntable {
        match law {
            Some(law) if self.selection.is_some() => now.between(&self.turntable, self.alpha, law),
            _ => *now,
        }
    }
}

impl Default for StepBlend {
    fn default() -> Self {
        Self {
            alpha: 1.0,
            dt: 0.0,
            selection: None,
            ship: None,
            turntable: Turntable::default(),
        }
    }
}

impl PickerStage {
    /// The law the player's control follows on this screen, where the title has one and the
    /// screen is a craft's.
    pub(super) fn craft_law(&self) -> Option<oag_title::ShipControl> {
        if self.model.kind() != oag_ui_screens::picker::Kind::Ship {
            return None;
        }
        self.previews.front_end?.ship_control
    }

    /// Whether a modal has the screen: the Help overlay, or a screen that takes no input.
    fn craft_blocked(&self) -> bool {
        self.model.help_open() || self.model.is_locked()
    }

    /// Whether the player can turn, zoom and pan the craft here: what asks the window to give a
    /// held mouse button's travel to the screen.
    pub(crate) fn has_craft_control(&self) -> bool {
        self.craft_law().is_some()
    }

    /// Reads this tick's pad into the craft's input, and spends the presses a held zoom button
    /// makes of the left stick, so a pan does not also step the team. A split-screen seat reads
    /// its own device, which is not the pad read here.
    pub(crate) fn read_craft_pad(&mut self, controls: &mut Controls) {
        let Some(law) = self.craft_law() else { return };
        if self.seat.is_some() || self.craft_blocked() {
            return;
        }
        let view = controls.view();
        let zoom = f32::from(u8::from(law.zooms() && controls.view_held(Button::R)));
        self.craft_input.right = view.right_raw;
        self.craft_input.left = view.left;
        self.craft_input.zoom = zoom;
        if zoom > 0.0
            || self
                .ship_player
                .as_ref()
                .is_some_and(|player| player.zoomed())
        {
            for button in [Button::Left, Button::Right, Button::Up, Button::Down] {
                controls.buttons_mut().consume_press(button);
            }
        }
    }

    /// Takes the part of `pointer` that is the craft's out of it: a wheel over the craft's frame
    /// zooms instead of stepping the list, and a drag that began on the frame turns (or, zoomed,
    /// pans) it instead of the grid beneath.
    pub(crate) fn take_craft_pointer(&mut self, pointer: &mut Pointer) {
        let Some(law) = self.craft_law() else { return };
        if self.craft_blocked() {
            return;
        }
        let frame = self.layout.preview;
        if pointer.pressed {
            self.craft_grab = pointer.press_at.is_some_and(|at| contains(frame, at));
        }
        if self.craft_grab && pointer.drag != (0.0, 0.0) {
            self.craft_input.drag = Some(pointer.drag);
            pointer.drag = (0.0, 0.0);
        }
        if pointer.released {
            self.craft_grab = false;
        }
        if law.zooms() && pointer.scroll != 0 && pointer.at.is_some_and(|at| contains(frame, at)) {
            self.craft_input.wheel += pointer.scroll;
            pointer.scroll = 0;
        }
    }

    /// Advances the craft's state by the fixed ticks `dt` seconds make, one frame of the
    /// original's update each: the depth fit where the title has one, and the player's control.
    /// Runs while the craft is hidden and on every step, as the original's does. `aspect` is the
    /// screen's own.
    pub(crate) fn tick_craft(&mut self, aspect: f32, dt: f32) {
        let law = self.craft_law();
        let fit = self.ship_fit().map(|(fit, box_z)| (*fit, box_z));
        if fit.is_none() && law.is_none() {
            return;
        }
        let input = std::mem::take(&mut self.craft_input);
        self.ship_player
            .get_or_insert_with(|| {
                crate::preview::ship_model::ShipPlayer::open(fit.as_ref().map(|(fit, _)| fit), law)
            })
            .tick(
                fit.as_ref().map(|(fit, box_z)| (fit, aspect, *box_z)),
                &input,
                dt,
            );
    }

    /// One fixed step of everything the screen draws a pose of: the craft's fit and turn and the
    /// circuit's turntable, keeping the poses the step before left for [`Self::set_draw_alpha`]'s
    /// blend. A step to another selection keeps none, so it is drawn as it stands.
    pub(crate) fn tick_step(&mut self, aspect: f32, dt: f32) {
        let (ship, table) = (self.ship_player, self.turntable);
        self.tick_craft(aspect, dt);
        self.tick_turntable(dt);
        self.blend
            .stepped(self.model.index(), dt, (ship, table), self.turntable);
    }

    /// Sets how far between the last two steps the next draw is: `1.0` is the last step
    /// exactly, which is what every capture draws.
    pub(crate) fn set_draw_alpha(&mut self, alpha: f32) {
        self.blend.alpha = alpha.clamp(0.0, 1.0);
    }

    /// The craft's pose and the fit's framing as the next draw shows them.
    pub(super) fn drawn_craft(&self) -> (Craft, Option<Framing>) {
        self.blend.craft(self.ship_player.as_ref())
    }

    /// The screen's clock as the next draw shows it.
    pub(super) fn drawn_seconds(&self) -> f32 {
        self.blend.seconds(self.model.seconds())
    }

    /// The circuit turntable as the next draw shows it.
    pub(super) fn drawn_turntable(&self, law: Option<&oag_title::CircuitTurntable>) -> Turntable {
        self.blend.turntable(&self.turntable, law)
    }

    /// The zoom and turn terms as text, for a drive script to read.
    pub(crate) fn craft_report(&self) -> Option<(String, String)> {
        let player = self.ship_player.as_ref()?;
        let craft = player.craft();
        Some((
            format!("{:.2}", -craft.fov_delta),
            format!("{:.2},{:.2}", craft.turn[0], craft.turn[1]),
        ))
    }
}

#[cfg(test)]
mod tests;
