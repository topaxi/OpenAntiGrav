//! Pure's storage warning, drawn with this build's own wording, for every build that shows it
//! (`docs/ui/save-notice.md`, "Pure's boot notice").
//!
//! **The wording is deliberately not the disc's.** Its six `MSInfo`/`MSWarning` strings are about
//! a Memory Stick Duo being physically removed mid-write; this is a reimplementation on hardware
//! where storage is assumed present, so the screen keeps its structure, its colours, its rules
//! and its cross gate, and says what is true here instead. A product decision, recorded in
//! `MEMORY_STICK_WARNING` so it is not "fixed" back to the disc's strings by someone reading the
//! XML.
//!
//! Everything geometric *is* the disc's: the two rules at y=10 and y=240, the body at x=15 from
//! y=30, the prompt at y=245, and the `MSWarningColour1`/`MSWarningColour2`/`MSWarningScale`
//! globals the screen's own widgets reference.

use std::collections::HashMap;

use oag_pure::frontend::states;

use crate::font::LINE_BREAK;
use crate::frontend::{Align, Draw};
use crate::language::StringTable;
use crate::screen::{Screens, argb_to_rgba, parse_argb};

/// The body, one string id per sentence with the English used where a language has none.
const SENTENCES: [(&str, &str); 3] = [
    ("OAG_STORAGE_AUTOSAVE", "THIS GAME SAVES AUTOMATICALLY."),
    (
        "OAG_STORAGE_WHEN",
        "PROGRESS IS WRITTEN WHEN A RACE ENDS AND\u{2028}WHEN A SETTING CHANGES.",
    ),
    (
        "OAG_STORAGE_SWITCH_OFF",
        "DO NOT SWITCH OFF WHILE THE ICON IS FLASHING.",
    ),
];

/// The disc's own prompt, which names the cross button by its glyph.
const CONTINUE: &str = "Press X2 to Continue";

/// The save icon's box on the 480x272 screen.
pub const ICON: [f32; 4] = [192.0, 162.0, 64.0, 64.0];

/// The icon's opacity `ticks` after the screen came up.
#[must_use]
pub fn icon_alpha(ticks: u32) -> f32 {
    oag_title::save_icon::Pulse::PSP.alpha(ticks)
}

/// Whether the title whose boot is `boot` shows this screen.
#[must_use]
pub fn shown_by(boot: &oag_title::BootProfile) -> bool {
    boot.chain
        .iter()
        .any(|step| step.state == states::MEMORY_STICK_WARNING)
}

/// What a build that does not run the front end's screens keeps of this one.
#[derive(Debug, Clone)]
pub struct Page {
    /// The fills of the screen the warning sits on.
    fills: Vec<Draw>,
    globals: HashMap<String, String>,
}

impl Page {
    /// The screen out of `screens` where `boot` shows it, over a screen `size` units big.
    #[must_use]
    pub fn read(
        screens: &Screens,
        boot: &oag_title::BootProfile,
        size: (f32, f32),
    ) -> Option<Self> {
        shown_by(boot).then(|| Self {
            fills: boot
                .picker_backdrop_parent
                .map_or_else(Vec::new, |name| screen_fills(screens, name, size)),
            globals: screens.globals.clone(),
        })
    }

    /// The whole screen but the icon, across a screen `width` wide.
    #[must_use]
    pub fn list(&self, strings: &StringTable, width: f32) -> Vec<Draw> {
        let mut list = self.fills.clone();
        draw(&self.globals, strings, width, &mut list);
        list
    }
}

/// The colour fills of the screen called `name`, over a screen `size` units big; a fill that
/// omits its width or height takes the screen's.
#[must_use]
pub fn screen_fills(screens: &Screens, name: &str, size: (f32, f32)) -> Vec<Draw> {
    screens.by_name(name).map_or_else(Vec::new, |screen| {
        screen
            .fills
            .iter()
            .map(|fill| Draw::Fill {
                rect: fill.rect(size),
                color: argb_to_rgba(fill.color),
            })
            .collect()
    })
}

/// The two rules, the three sentences and the prompt, across a screen `width` wide.
pub fn draw(
    globals: &HashMap<String, String>,
    strings: &StringTable,
    width: f32,
    out: &mut Vec<Draw>,
) {
    let global = |name: &str| {
        globals
            .get(name)
            .and_then(|value| parse_argb(value))
            .map_or_else(|| argb_to_rgba(0xFF00_AEEF), argb_to_rgba)
    };
    let heading = global("MSWarningColour1");
    let body = global("MSWarningColour2");
    let scale = globals
        .get("MSWarningScale")
        .and_then(|value| value.parse::<f32>().ok())
        .unwrap_or(1.0);

    for y in [10.0, 240.0] {
        out.push(Draw::Fill {
            rect: [0.0, y, width, 1.0],
            color: heading,
        });
    }
    let paragraph = SENTENCES
        .map(|(id, english)| strings.get(id).unwrap_or(english))
        .join(&LINE_BREAK.to_string());
    let prompt = strings.get(CONTINUE).unwrap_or("PRESS X TO CONTINUE");
    // The body keeps the disc's margin of 15 on both sides.
    for (y, color, text, wrap_width) in [
        (30.0, body, paragraph, Some(width - 30.0)),
        (245.0, heading, prompt.to_string(), None),
    ] {
        out.push(Draw::Text {
            x: 15.0,
            y,
            scale,
            color,
            border: None,
            align: Align::Left,
            text,
            wrap_width,
        });
    }
}
