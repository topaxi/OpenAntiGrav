//! What the HUD shows for a race start, which is nothing where the circuit's own
//! gantry counts it down. A pure function of the tick, asked by the window
//! (`app::race_stage`) and by a `--screenshot` (`race_capture`)
//! (`docs/rendering/start-gantry.md`, "A start with no gantry").

pub mod place;

use oag_title::hud::{DigitCountdown, RingCountdown, StartCountdown};

/// Pure's `ready`: its alpha is full until here and gone [`READY_FADE`] after,
/// seconds on `ready`'s clock (`docs/ghidra/functions/psp-pure-usa/ready-go.md`,
/// as are the other constants here).
const READY_HOLD: f32 = 0.8;
const READY_FADE: f32 = 1.0;
/// How fast the blue rings fade in, alpha bytes a second.
const RING_FADE_IN: f32 = 512.0;
/// The `go` fade is `1 - (2 (t - 0.2))^3`, seconds on `go`'s clock.
const GO_HOLD: f32 = 0.2;
const GO_FADE_RATE: f32 = 2.0;
/// The rings recede this far a second from `ready`, and rush forward this far a
/// second from `go`.
const RING_RECEDE: f32 = 10.0;
const RING_RUSH: f32 = 110.0;
/// The words' widget scales: `1.2 (1 + 0.1 t)` and `1.35 (1 + t)`.
const READY_SCALE: f32 = 1.2;
const READY_GROWTH: f32 = 0.1;
const GO_SCALE: f32 = 1.35;
/// Ticks between two typed glyphs of `ready`: one 30 Hz update.
const TYPE_TICKS: u64 = 2;

/// The `ReadyGo` model of one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    pub rgb: [u8; 3],
    pub alpha: f32,
    /// Added to the widget's authored depth, towards the camera when positive.
    pub advance: f32,
    /// Where the model is on its own animation clock: the race clock, which is
    /// what two original frames half a loop apart fit
    /// (`docs/rendering/start-gantry.md`).
    pub seconds: f32,
}

/// One of the layout's two word widgets of one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Word {
    /// `ReadyText` or `GoText`.
    pub widget: &'static str,
    /// The disc string's id.
    pub string: &'static str,
    /// How many glyphs are typed in; `None` for all of them.
    pub typed: Option<usize>,
    pub alpha: f32,
    /// The widget's scale, over the one the layout authors.
    pub scale: f32,
}

impl Word {
    /// The glyphs shown, `None` where the disc has no such string.
    #[must_use]
    pub fn text(&self, strings: &oag_ui::language::StringTable) -> Option<String> {
        let full = strings.get(self.string)?;
        Some(
            full.chars()
                .take(self.typed.unwrap_or(usize::MAX))
                .collect(),
        )
    }
}

/// What a start shows at one moment.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Shown {
    /// The digits' time on their own clock.
    pub digits: Option<f32>,
    pub ring: Option<Ring>,
    pub word: Option<Word>,
}

impl Shown {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// The start's picture at `tick`, `clock` seconds into the race
/// (`oag_raceplay::Race::clock_seconds`, which drives what moves between ticks):
/// `None` with nothing to show.
#[must_use]
pub fn shown(
    art: Option<StartCountdown>,
    tick: u64,
    clock: f32,
    draws_gantry: bool,
) -> Option<Shown> {
    if draws_gantry {
        return None;
    }
    let shown = match art? {
        StartCountdown::Digits(digits) => digit_frame(digits, tick, clock),
        StartCountdown::Rings(rings) => ring_frame(rings, tick, clock),
    };
    (!shown.is_empty()).then_some(shown)
}

/// [`shown`] on a whole tick with no gantry, for a port that draws the race's ticks as they
/// are.
#[must_use]
pub fn shown_at(art: Option<StartCountdown>, tick: u64) -> Option<Shown> {
    shown(art, tick, tick as f32 / 60.0, false)
}

/// Whether an alpha reaches the screen: the original truncates it to a byte.
fn visible(alpha: f32) -> bool {
    alpha * 255.0 >= 1.0
}

/// Seconds since `zero`, never negative.
fn since(clock: f32, zero: u64) -> f32 {
    (clock - zero as f32 / 60.0).max(0.0)
}

/// The original sets the digits to 3.2 s on the release only where a gantry
/// stands, which is a start this never draws, so the clock runs through.
fn digit_frame(art: DigitCountdown, tick: u64, clock: f32) -> Shown {
    if tick < art.art_zero_tick || tick >= art.hidden_tick {
        return Shown::default();
    }
    let seconds = since(clock, art.art_zero_tick);
    let fade = since(clock, art.ring_fade_tick) * 2.0;
    let alpha = (1.0 - fade * fade * fade).clamp(0.0, 1.0);
    Shown {
        digits: Some(seconds),
        ring: (tick >= art.ring_first_tick && visible(alpha)).then_some(Ring {
            rgb: art.ring_rgb,
            alpha,
            advance: 0.0,
            seconds: clock,
        }),
        word: None,
    }
}

fn ring_frame(art: RingCountdown, tick: u64, clock: f32) -> Shown {
    if tick < art.ready_tick {
        return Shown::default();
    }
    let ready = since(clock, art.ready_tick);
    if tick < art.go_tick {
        let alpha = (ready * RING_FADE_IN / 255.0).min(1.0);
        let fading = ((READY_HOLD + READY_FADE - ready) / READY_FADE).clamp(0.0, 1.0);
        let typed = ((tick - art.ready_tick) / TYPE_TICKS) as usize;
        return Shown {
            digits: None,
            ring: visible(alpha).then_some(Ring {
                rgb: art.ready_rgb,
                alpha,
                advance: -RING_RECEDE * ready,
                seconds: clock,
            }),
            word: (typed > 0 && visible(fading)).then_some(Word {
                widget: "ReadyText",
                string: art.ready_string,
                typed: Some(typed),
                alpha: fading,
                scale: (1.0 + READY_GROWTH * ready) * READY_SCALE,
            }),
        };
    }
    let go = since(clock, art.go_tick);
    let fade = (go - GO_HOLD) * GO_FADE_RATE;
    let alpha = (1.0 - fade * fade * fade).clamp(0.0, 1.0);
    if !visible(alpha) {
        return Shown::default();
    }
    Shown {
        digits: None,
        ring: Some(Ring {
            rgb: art.go_rgb,
            alpha,
            advance: RING_RUSH * go - RING_RECEDE * ready,
            seconds: clock,
        }),
        word: Some(Word {
            widget: "GoText",
            string: art.go_string,
            typed: None,
            alpha,
            scale: (1.0 + go) * GO_SCALE,
        }),
    }
}

#[cfg(test)]
mod tests;
