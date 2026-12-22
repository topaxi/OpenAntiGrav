//! The bar's `<ImageModel>` effects: which are up, and what the HUD writes into their materials.
//!
//! `FUN_0004d680` steps the original's, through `FUN_0004a058` while a spend plays and
//! `FUN_0004a8d8` otherwise (`docs/ghidra/functions/ps3-hdfury-eu/zone-battle-hud-effects.md`,
//! "The update"). [`Effects`] is that state, and [`Effects::shown`] what it draws.

use super::{ABSORB_MODELS, BOOST_MODELS, FULL_MODELS, TRIGGER_MODEL};

/// `Colour` of the full bar and the mid-bar hex, of the BOOST end and of the ABSORB end: the
/// constants the HUD's constructor writes to `+0x50`, `+0x70` and `+0x60`.
pub const FULL_COLOUR: [f32; 3] = [0.753, 0.839, 0.843];
pub const BOOST_COLOUR: [f32; 3] = [0.92, 0.98, 0.98];
pub const ABSORB_COLOUR: [f32; 3] = [0.92, 0.98, 0.94];

/// Seconds an end's effect stays up once the bar has run out into it (`+0x8c`); it fades over
/// the last one.
const HOLD: f32 = 2.0;
/// The effect's alpha is this times the seconds it has been up, to 1.
const FADE_IN: f32 = 4.0;
/// `Flow_Speed` on a full bar.
const FULL_FLOW: f32 = 2.0;
/// `Brightness` at rest, and the middle and swing of its pulse while the bar is full.
const REST: f32 = 1.0;
const PULSE_MIDDLE: f32 = 3.0;
const PULSE_SWING: f32 = 2.0;

/// The bar half's body and its cap, `AttackBarLeft` and `AttackBarLeftEnd`, in layout units
/// (`+0x160`, `+0x164`, read off those widgets).
const BODY: f32 = 470.0;
const CAP: f32 = 80.0;
/// The bar's length eases by [`EASE`] of the way a step to this many caps at a full bar
/// (`+0x170`); past the cap, the body is [`STRETCH`] of the rest.
const FULL_CAPS: f32 = 10.0;
const EASE: f32 = 0.05;
const STRETCH: f32 = 0.64375;
/// A spent bar moves this many layout units a second.
const SLIDE: f32 = 2.0 * BODY;

/// Which end of the bar a spend runs into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Boost,
    Absorb,
}

/// What one effect draws with this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub colour: [f32; 3],
    /// `Flow_Speed`.
    pub flow: f32,
    /// `Brightness`.
    pub brightness: f32,
    /// The widget's alpha. Only a widget with no `BlendMode` reads it: `add` is `ONE`, `ONE`.
    pub opacity: f32,
}

/// One HUD `<ImageModel>` up this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelShown {
    /// The widget's name.
    pub name: &'static str,
    /// The time its animation and its material's clock are at.
    pub seconds: f32,
    /// What its material is written with, or `None` for a model that keeps its own.
    pub look: Option<Look>,
}

/// The bar running out into an end.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slide {
    end: End,
    /// Layout units until the bar's tip is at its end.
    travel: f32,
    /// Layout units of the bar left to run out once it is.
    left: f32,
}

/// The effects' state, one craft's HUD.
#[derive(Debug, Clone, PartialEq)]
pub struct Effects {
    bar: f32,
    trigger: f32,
    /// `+0x170`: the bar's eased length.
    length: f32,
    slide: Option<Slide>,
    up: [bool; 2],
    /// `+0x84`: how long an end's effect has been up, to 1.
    risen: f32,
    /// `+0x8c`: seconds of hold left.
    hold: f32,
    /// `+0x48`, and the copy a spend freezes for its end (`+0x40`, `+0x44`).
    flow: f32,
    end_flow: f32,
    /// `+0x88` and the phase of its pulse, `+0x90`.
    brightness: f32,
    phase: f32,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            bar: 0.0,
            trigger: 0.0,
            length: 0.0,
            slide: None,
            up: [false; 2],
            risen: 0.0,
            hold: 0.0,
            flow: 0.0,
            end_flow: 0.0,
            brightness: REST,
            phase: 0.0,
        }
    }
}

impl Effects {
    /// One step of `dt` seconds: `bar` is the fill after it, `trigger` the fill a spend needs and
    /// `spent` the end a spend made in it runs into.
    pub fn step(&mut self, dt: f32, bar: f32, trigger: f32, spent: Option<End>) {
        if let Some(end) = spent {
            let body = STRETCH * (self.length - CAP).max(0.0);
            self.slide = Some(Slide {
                end,
                travel: BODY + CAP - (body + self.length.min(CAP)),
                // The two halves' bodies run out one after the other.
                left: 2.0 * body,
            });
            self.length = 0.0;
            self.end_flow = self.flow;
        }
        self.bar = bar.clamp(0.0, 1.0);
        self.trigger = trigger;
        if let Some(mut slide) = self.slide {
            let step = SLIDE * dt;
            slide.travel -= step;
            self.slide = Some(slide);
            if slide.travel > 0.0 {
                return;
            }
            self.up[slide.end as usize] = true;
            self.risen = (self.risen + dt).min(1.0);
            slide.left -= step;
            self.slide = (slide.left > 0.0).then_some(slide);
            if self.slide.is_none() {
                self.hold = HOLD;
            }
            return;
        }
        self.idle(dt);
    }

    /// `FUN_0004a8d8`.
    fn idle(&mut self, dt: f32) {
        self.length += EASE * (FULL_CAPS * CAP * self.bar - self.length);
        self.flow = FULL_FLOW * self.bar;
        self.hold = (self.hold - dt).max(0.0);
        if self.hold > 1.0 {
            self.risen = (self.risen + dt).min(1.0);
        } else if self.hold <= 0.0 {
            self.risen = 0.0;
            self.up = [false; 2];
        }
        if self.bar >= 1.0 {
            self.phase += std::f32::consts::TAU * dt;
            if self.phase >= std::f32::consts::TAU {
                self.phase = 0.0;
            }
            self.brightness = PULSE_SWING * self.phase.cos() + PULSE_MIDDLE;
            return;
        }
        self.phase = 0.0;
        // The fade multiplies the held value again every step, so the rays go well before the
        // body does.
        self.brightness = if self.up == [false; 2] || self.hold > 1.0 {
            (self.brightness - dt).max(REST)
        } else {
            self.brightness * self.hold
        };
    }

    /// The effects up now, in draw order.
    #[must_use]
    pub fn shown(&self) -> Vec<(&'static str, Look)> {
        let mut out = Vec::new();
        let bar = Look {
            colour: FULL_COLOUR,
            flow: self.flow,
            brightness: self.brightness,
            opacity: 1.0,
        };
        if self.slide.is_none() && self.bar > 0.0 && self.bar >= self.trigger {
            out.push((TRIGGER_MODEL, bar));
            if self.bar >= 1.0 {
                out.extend(FULL_MODELS.map(|name| (name, bar)));
            }
        }
        let fading = self.slide.is_none() && self.hold <= 1.0;
        let end = Look {
            flow: self.end_flow,
            opacity: if fading {
                self.hold
            } else {
                (FADE_IN * self.risen).min(1.0)
            },
            ..bar
        };
        for (end_of, names, colour) in [
            (End::Boost, BOOST_MODELS, BOOST_COLOUR),
            (End::Absorb, ABSORB_MODELS, ABSORB_COLOUR),
        ] {
            if self.up[end_of as usize] {
                out.extend(names.map(|name| (name, Look { colour, ..end })));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn names(effects: &Effects) -> Vec<&'static str> {
        effects.shown().iter().map(|(name, _)| *name).collect()
    }

    fn run(effects: &mut Effects, seconds: f32, bar: f32) {
        for _ in 0..(seconds * 60.0).round() as usize {
            effects.step(DT, bar, 0.1, None);
        }
    }

    #[test]
    fn the_hex_waits_for_the_trigger_and_the_strip_for_a_full_bar() {
        let mut effects = Effects::default();
        effects.step(DT, 0.05, 0.1, None);
        assert!(names(&effects).is_empty(), "nothing to spend yet");
        effects.step(DT, 0.1, 0.1, None);
        assert_eq!(names(&effects), [TRIGGER_MODEL]);
        effects.step(DT, 1.0, 0.1, None);
        assert_eq!(
            names(&effects),
            [TRIGGER_MODEL, FULL_MODELS[0], FULL_MODELS[1]]
        );
        assert!(
            effects.shown()[1].1.brightness > 4.9,
            "the pulse starts at 5"
        );
    }

    /// A full bar runs out in one second and its effect stands two more, the last one fading.
    #[test]
    fn a_full_spend_lasts_three_seconds() {
        let mut effects = Effects::default();
        run(&mut effects, 3.0, 1.0);
        effects.step(DT, 0.0, 0.1, Some(End::Boost));
        assert_eq!(
            names(&effects),
            BOOST_MODELS,
            "the tip is at its end already"
        );
        let look = effects.shown()[0].1;
        assert_eq!((look.colour, look.flow), (BOOST_COLOUR, 2.0));
        assert!(look.opacity < 0.1, "it fades in");
        run(&mut effects, 0.5, 0.0);
        assert_eq!(effects.shown()[0].1.opacity, 1.0);
        run(&mut effects, 2.0, 0.0);
        let fading = effects.shown()[0].1;
        assert!((0.4..0.6).contains(&fading.opacity), "{fading:?}");
        run(&mut effects, 0.6, 0.0);
        assert!(names(&effects).is_empty(), "{:?}", effects.shown());
    }

    /// Half a bar has half the way to go first.
    #[test]
    fn a_part_spend_reaches_its_end_first() {
        let mut effects = Effects::default();
        run(&mut effects, 3.0, 0.5);
        effects.step(DT, 0.0, 0.1, Some(End::Absorb));
        run(&mut effects, 0.2, 0.0);
        assert!(names(&effects).is_empty(), "still sliding");
        run(&mut effects, 0.2, 0.0);
        assert_eq!(names(&effects), ABSORB_MODELS);
        assert_eq!(effects.shown()[0].1.colour, ABSORB_COLOUR);
        assert_eq!(effects.shown()[0].1.flow, 1.0, "frozen at the spend");
    }
}
