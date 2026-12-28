//! Pure's storage warning, drawn with this build's own wording. See
//! [`Frontend::draw_storage_warning`].
//!
//! Split out of `draw.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use super::*;
use crate::font::LINE_BREAK;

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

impl Frontend {
    /// This build's own storage warning, at the disc's own geometry.
    ///
    /// **The wording is deliberately not the disc's.** Its six `MSInfo`/`MSWarning`
    /// strings are about a Memory Stick Duo being physically removed mid-write;
    /// this is a reimplementation on hardware where storage is assumed present, so
    /// the screen keeps its structure, its colours, its rules and its cross gate,
    /// and says what is actually true here instead. A product decision, recorded
    /// in [`pure_states::MEMORY_STICK_WARNING`] so it is not "fixed" back to the
    /// disc's strings by someone reading the XML.
    ///
    /// Everything geometric *is* the disc's: the two rules at y=10 and y=240, the
    /// body at x=15 from y=30, the prompt at y=245, and the
    /// `MSWarningColour1`/`MSWarningColour2`/`MSWarningScale` globals the screen's
    /// own widgets reference.
    pub(super) fn draw_storage_warning(&self, out: &mut Vec<Draw>) {
        self.draw_storage_warning_icon(out);
        let global = |name: &str, fallback: u32| {
            self.screens
                .globals
                .get(name)
                .and_then(|value| parse_argb(value))
                .unwrap_or(fallback)
        };
        let heading = argb_to_rgba(global("MSWarningColour1", 0xFF00_AEEF));
        let body = argb_to_rgba(global("MSWarningColour2", 0xFF00_AEEF));
        let scale = self
            .screens
            .globals
            .get("MSWarningScale")
            .and_then(|value| value.parse::<f32>().ok())
            .unwrap_or(1.0);

        for y in [10.0, 240.0] {
            out.push(Draw::Fill {
                rect: [0.0, y, self.space.size.0, 1.0],
                color: heading,
            });
        }
        let paragraph = SENTENCES
            .map(|(id, english)| self.strings.get(id).unwrap_or(english))
            .join(&LINE_BREAK.to_string());
        let prompt = self.strings.get(CONTINUE).unwrap_or("PRESS X TO CONTINUE");
        // The body keeps the disc's margin of 15 on both sides.
        for (y, color, text, wrap_width) in [
            (30.0, body, paragraph, Some(self.space.size.0 - 30.0)),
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

    /// The save icon where the original's notice has it, pulsing; nothing where the sheet holds
    /// no icon.
    fn draw_storage_warning_icon(&self, out: &mut Vec<Draw>) {
        let Some((_, placed)) = self
            .placements
            .iter()
            .find(|(src, _)| src == crate::save_notice::SHEET_ICON)
        else {
            return;
        };
        let (width, height) = (placed.width as f32, placed.height as f32);
        let ticks = (self.on_screen_for * 60.0) as u32;
        out.push(crate::save_notice::draw_icon(
            ICON,
            placed.sheet_rect([0.0, 0.0, width, height]),
            oag_title::save_icon::Pulse::PSP.alpha(ticks),
        ));
    }
}

/// The notice icon's box on the 480x272 screen.
const ICON: [f32; 4] = [192.0, 162.0, 64.0, 64.0];
