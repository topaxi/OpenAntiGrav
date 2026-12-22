//! The bar's strip, spend labels and `<ImageModel>` effects: where the strip's four pieces are
//! and their tint, the labels' figures, which effects are up, and what the HUD writes into their
//! materials.
//!
//! `FUN_0004d680` steps the original's, through `FUN_0004a058` while a spend plays and
//! `FUN_0004a8d8` otherwise (`docs/ghidra/functions/ps3-hdfury-eu/zone-battle-hud-effects.md`,
//! "The update"). [`Effects`] is that state, one for both so they cannot drift apart:
//! [`Effects::strip`] and [`Effects::shown`] are what it draws.

use super::{ABSORB_MODELS, BOOST_MODELS, FULL_MODELS, TRIGGER_MODEL};

/// `Colour` of the full bar and the mid-bar hex, of the BOOST end and of the ABSORB end: the
/// constants the HUD's constructor writes to `+0x50`, `+0x70` and `+0x60`.
pub const FULL_COLOUR: [f32; 3] = [0.753, 0.839, 0.843];
pub const BOOST_COLOUR: [f32; 3] = [0.92, 0.98, 0.98];
pub const ABSORB_COLOUR: [f32; 3] = [0.92, 0.98, 0.94];

/// The strip's tint below the spend threshold, at it, and while a BOOST and an ABSORB spend
/// plays: the original's `0xAARRGGBB` words at `+0x94`.
pub const EMPTY_TINT: u32 = 0x64ff_ffff;
pub const READY_TINT: u32 = 0xffff_ffff;
pub const BOOST_TINT: u32 = 0xff10_e0f9;
pub const ABSORB_TINT: u32 = 0xff64_ff64;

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

/// The strip's four pieces, in layout units from the bar's middle: two bodies meeting at
/// `joint`, each closed by a cap.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Strip {
    pub joint: f32,
    /// The BOOST (left) and ABSORB (right) bodies' widths.
    pub bodies: [f32; 2],
    /// Each cap's width, up to the widget's own.
    pub cap: f32,
    /// `0xAARRGGBB`.
    pub tint: u32,
}

/// The bar running out into an end.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slide {
    end: End,
    joint: f32,
    bodies: [f32; 2],
    cap: f32,
}

impl Slide {
    /// One step of `step` layout units: the whole strip slides until its cap is at its end, then
    /// the far body runs out and after it the near one. Whether the tip has arrived.
    fn advance(&mut self, step: f32) -> bool {
        let [left, right] = self.bodies;
        let arrived = match self.end {
            End::Boost => {
                let outer = (self.joint - left - self.cap - step).max(-(BODY + CAP));
                self.joint = outer + self.cap + left;
                outer <= -(BODY + CAP)
            }
            End::Absorb => {
                let inner = (self.joint + right + step).min(BODY);
                self.joint = inner - right;
                inner >= BODY
            }
        };
        if !arrived {
            return false;
        }
        let near = self.end as usize;
        let far = 1 - near;
        self.bodies[far] = (self.bodies[far] - step).max(0.0);
        if self.bodies[far] <= 0.0 {
            self.bodies[near] = (self.bodies[near] - step).max(0.0);
        }
        self.joint = match self.end {
            End::Boost => self.cap + self.bodies[0] - (BODY + CAP),
            End::Absorb => BODY - self.bodies[1],
        };
        true
    }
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
    /// The BOOST and ABSORB labels' figures.
    labels: [f32; 2],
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
            labels: [0.0; 2],
        }
    }
}

impl Effects {
    /// One step of `dt` seconds: `bar` is the fill after it, `trigger` the fill a spend needs,
    /// `spent` the end a spend made in it runs into and `boost` the zones a spend now would add.
    pub fn step(&mut self, dt: f32, bar: f32, trigger: f32, spent: Option<End>, boost: f32) {
        if let Some(end) = spent {
            let strip = self.strip();
            self.slide = Some(Slide {
                end,
                joint: strip.joint,
                bodies: strip.bodies,
                cap: strip.cap,
            });
            self.end_flow = self.flow;
        }
        self.bar = bar.clamp(0.0, 1.0);
        self.trigger = trigger;
        let Some(mut slide) = self.slide else {
            // The original writes the labels in its at-rest step alone, so they hold their
            // figures while a spend plays.
            let absorb = if self.bar >= self.trigger {
                100.0 * self.bar
            } else {
                0.0
            };
            self.labels = [boost, absorb];
            self.idle(dt);
            return;
        };
        let arrived = slide.advance(SLIDE * dt);
        self.slide = Some(slide);
        if !arrived {
            return;
        }
        self.up[slide.end as usize] = true;
        self.risen = (self.risen + dt).min(1.0);
        if slide.bodies == [0.0; 2] {
            self.slide = None;
            self.length = 0.0;
            self.hold = HOLD;
        }
    }

    /// What the BOOST and ABSORB labels read: the zones a spend would add, and the energy in
    /// percent, `0` below the spend threshold.
    #[must_use]
    pub fn labels(&self) -> [f32; 2] {
        self.labels
    }

    /// Where the strip's pieces are now.
    #[must_use]
    pub fn strip(&self) -> Strip {
        if let Some(slide) = self.slide {
            return Strip {
                joint: slide.joint,
                bodies: slide.bodies,
                cap: slide.cap,
                tint: match slide.end {
                    End::Boost => BOOST_TINT,
                    End::Absorb => ABSORB_TINT,
                },
            };
        }
        let body = STRETCH * (self.length - CAP).max(0.0);
        Strip {
            joint: 0.0,
            bodies: [body; 2],
            cap: self.length.min(CAP),
            tint: if self.bar >= self.trigger {
                READY_TINT
            } else {
                EMPTY_TINT
            },
        }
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
            effects.step(DT, bar, 0.1, None, 0.0);
        }
    }

    #[test]
    fn the_hex_waits_for_the_trigger_and_the_strip_for_a_full_bar() {
        let mut effects = Effects::default();
        effects.step(DT, 0.05, 0.1, None, 0.0);
        assert!(names(&effects).is_empty(), "nothing to spend yet");
        effects.step(DT, 0.1, 0.1, None, 0.0);
        assert_eq!(names(&effects), [TRIGGER_MODEL]);
        effects.step(DT, 1.0, 0.1, None, 0.0);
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
        effects.step(DT, 0.0, 0.1, Some(End::Boost), 0.0);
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
        effects.step(DT, 0.0, 0.1, Some(End::Absorb), 0.0);
        run(&mut effects, 0.2, 0.0);
        assert!(names(&effects).is_empty(), "still sliding");
        run(&mut effects, 0.2, 0.0);
        assert_eq!(names(&effects), ABSORB_MODELS);
        assert_eq!(effects.shown()[0].1.colour, ABSORB_COLOUR);
        assert_eq!(effects.shown()[0].1.flow, 1.0, "frozen at the spend");
    }

    fn near(a: f32, b: f32) {
        assert!((a - b).abs() < 0.01, "{a} against {b}");
    }

    /// `d += 0.05 (800 frac - d)` a tick, from empty: the cap first, then the body.
    #[test]
    fn the_strip_eases_to_its_length() {
        let mut effects = Effects::default();
        effects.step(DT, 0.5, 0.1, None, 0.0);
        let first = effects.strip();
        near(first.cap, 20.0);
        assert_eq!(first.bodies, [0.0; 2]);
        for _ in 0..9 {
            effects.step(DT, 0.5, 0.1, None, 0.0);
        }
        let tenth = effects.strip();
        let length = 400.0 * (1.0 - 0.95_f32.powi(10));
        near(tenth.cap, 80.0);
        near(tenth.bodies[0], 0.64375 * (length - 80.0));
        assert_eq!((tenth.joint, tenth.bodies[0]), (0.0, tenth.bodies[1]));
    }

    /// The tip runs to the BOOST end at 940 units a second, the whole strip with it; there the
    /// far body runs out and then the near one.
    #[test]
    fn a_spend_slides_the_strip_and_drains_the_far_body_first() {
        let mut effects = Effects::default();
        run(&mut effects, 5.0, 0.5);
        let rest = effects.strip();
        let body = rest.bodies[0];
        near(body, 0.64375 * 320.0);
        let step = 940.0 * DT;
        effects.step(DT, 0.0, 0.1, Some(End::Boost), 0.0);
        let moved = effects.strip();
        near(moved.joint, -step);
        assert_eq!((moved.bodies, moved.cap), (rest.bodies, 80.0));
        for _ in 0..15 {
            effects.step(DT, 0.0, 0.1, None, 0.0);
        }
        // 550 - (206 + 80) = 264 units of way: 16 ticks cover 250.7, the 17th arrives.
        near(effects.strip().joint, -16.0 * step);
        assert!(names(&effects).is_empty());
        effects.step(DT, 0.0, 0.1, None, 0.0);
        let arrived = effects.strip();
        near(arrived.bodies[0], body);
        near(arrived.bodies[1], body - step);
        near(arrived.joint - arrived.bodies[0] - arrived.cap, -550.0);
        assert_eq!(names(&effects), BOOST_MODELS);
        // The far body is 206 units, 14 ticks; the near one starts on the far one's last.
        for _ in 0..13 {
            effects.step(DT, 0.0, 0.1, None, 0.0);
        }
        let near_half = effects.strip();
        assert_eq!(near_half.bodies[1], 0.0);
        near(near_half.bodies[0], body - step);
        near(near_half.joint, 80.0 + body - step - 550.0);
        run(&mut effects, 0.3, 0.0);
        assert_eq!(effects.strip().cap, 0.0, "gone with the bar at rest");
    }

    /// An ABSORB runs the other way, and its far body is the left one.
    #[test]
    fn an_absorb_mirrors_a_boost() {
        let mut effects = Effects::default();
        run(&mut effects, 5.0, 0.5);
        effects.step(DT, 0.0, 0.1, Some(End::Absorb), 0.0);
        near(effects.strip().joint, 940.0 * DT);
        run(&mut effects, 17.0 / 60.0, 0.0);
        let arrived = effects.strip();
        assert!(arrived.bodies[0] < arrived.bodies[1], "{arrived:?}");
        near(arrived.joint + arrived.bodies[1], 470.0);
    }

    #[test]
    fn the_labels_hold_through_a_spend_and_follow_the_bar_again_after() {
        let mut effects = Effects::default();
        effects.step(DT, 0.5, 0.1, None, 2.0);
        assert_eq!(effects.labels(), [2.0, 50.0]);
        effects.step(DT, 0.0, 0.1, Some(End::Boost), 0.0);
        let mut ticks = 1;
        // The bar refills under the spend: nothing is written until it is at rest.
        while effects.strip().tint == BOOST_TINT {
            assert_eq!(effects.labels(), [2.0, 50.0], "tick {ticks}");
            effects.step(DT, 0.3, 0.1, None, 0.7);
            ticks += 1;
            assert!(ticks < 120, "the spend ends");
        }
        assert_eq!(effects.labels(), [2.0, 50.0], "the drain's last tick");
        effects.step(DT, 0.3, 0.1, None, 0.7);
        assert_eq!(effects.labels()[0], 0.7);
        near(effects.labels()[1], 30.0);
    }

    #[test]
    fn absorb_reads_nothing_below_the_spend_threshold() {
        let mut effects = Effects::default();
        effects.step(DT, 0.099, 0.1, None, 0.0);
        assert_eq!(effects.labels()[1], 0.0);
        effects.step(DT, 0.1, 0.1, None, 0.0);
        near(effects.labels()[1], 10.0);
    }

    #[test]
    fn the_strip_takes_each_states_tint() {
        let mut effects = Effects::default();
        effects.step(DT, 0.05, 0.1, None, 0.0);
        assert_eq!(effects.strip().tint, 0x64ff_ffff);
        effects.step(DT, 0.1, 0.1, None, 0.0);
        assert_eq!(effects.strip().tint, 0xffff_ffff);
        effects.step(DT, 0.0, 0.1, Some(End::Boost), 0.0);
        assert_eq!(effects.strip().tint, 0xff10_e0f9);
        effects.step(DT, 0.0, 0.1, Some(End::Absorb), 0.0);
        assert_eq!(effects.strip().tint, 0xff64_ff64);
    }
}
