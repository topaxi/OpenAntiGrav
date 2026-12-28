//! The boot notice about saving, drawn with this build's own wording, for every build that
//! shows it (`docs/ui/save-notice.md`, "Boot notice").
//!
//! **The wording is deliberately not the disc's.** The originals' strings speak of a Memory
//! Stick being removed mid-write; this build runs on machines where storage is assumed present,
//! so the screen keeps its structure and colours and says what is true here instead. A product
//! decision, recorded in `MEMORY_STICK_WARNING` so it is not "fixed" back to the disc's strings
//! by someone reading the XML.
//!
//! Where each part stands is the title's [`oag_title::NoticeLayout`]. The two answers, OK and
//! OK, DON'T SHOW AGAIN, are ours.

use std::collections::HashMap;

use oag_core::buttons::{Button, Input};
use oag_title::{NoticeLayout, SaveNotice};

use crate::font::LINE_BREAK;
use crate::frontend::{Align, Draw};
use crate::language::StringTable;
use crate::pointer::{self, Pointer};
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

/// The answers' string ids, in the order they stand.
const ANSWERS: [(&str, &str); 2] = [
    ("OAG_NOTICE_OK", "OK"),
    ("OAG_NOTICE_OK_DONT_SHOW_AGAIN", "OK, DON'T SHOW AGAIN"),
];

/// The grid a [`NoticeLayout`] is written on.
const AUTHORED: (f32, f32) = (480.0, 272.0);

/// The dialog box's fill and its two edges. **Ours.**
const PANEL_FILL: [f32; 4] = [0.09, 0.1, 0.11, 0.92];
const PANEL_EDGE: [f32; 4] = [0.85, 0.9, 0.95, 0.8];

/// The save icon's box on Pure's notice, which the icon's sheet is cut for.
pub const ICON: [f32; 4] = [192.0, 162.0, 64.0, 64.0];

/// The icon's opacity `ticks` after the screen came up.
#[must_use]
pub fn icon_alpha(ticks: u32) -> f32 {
    oag_title::save_icon::Pulse::PSP.alpha(ticks)
}

/// The notice the title whose boot is `boot` shows, if it shows one.
#[must_use]
pub fn of(boot: &oag_title::BootProfile) -> Option<SaveNotice> {
    boot.storage_warning
}

/// What "don't show again" is remembered under for `title`.
#[must_use]
pub fn dismiss_key(title: &str) -> String {
    format!("save-notice:{title}")
}

/// How the player answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Shown again next start.
    Ok,
    /// Remembered, and never shown again.
    DontShowAgain,
}

/// Which answer is selected. A screen starts on OK.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Choice {
    selected: usize,
}

impl Choice {
    /// The selected answer's place, 0 for OK.
    #[must_use]
    pub fn selected(&self) -> usize {
        self.selected
    }

    fn answer(index: usize) -> Answer {
        if index == 0 {
            Answer::Ok
        } else {
            Answer::DontShowAgain
        }
    }

    /// One tick of the pad or keyboard: the arrows move, cross takes the selected answer and
    /// circle means OK. The presses taken are consumed.
    pub fn update(&mut self, input: &mut Input) -> Option<Answer> {
        for (button, index) in [
            (Button::Left, 0),
            (Button::Up, 0),
            (Button::Right, 1),
            (Button::Down, 1),
        ] {
            if input.is_pressed(button) {
                input.consume_press(button);
                self.selected = index;
            }
        }
        if input.is_pressed(Button::Cross) {
            input.consume_press(Button::Cross);
            return Some(Self::answer(self.selected));
        }
        if input.is_pressed(Button::Circle) {
            input.consume_press(Button::Circle);
            return Some(Answer::Ok);
        }
        None
    }

    /// One tick of a mouse or finger, in a `size` grid: moving onto an answer selects it, a
    /// click or tap on one takes it, and the secondary button means OK.
    pub fn pointer(
        &mut self,
        pointer: &Pointer,
        layout: &NoticeLayout,
        size: (f32, f32),
    ) -> Option<Answer> {
        if pointer.back {
            return Some(Answer::Ok);
        }
        let at = pointer.at?;
        let hit = layout
            .answers
            .iter()
            .position(|rect| pointer::contains(scaled(*rect, size), at))?;
        if pointer.moved || pointer.clicked {
            self.selected = hit;
        }
        pointer.clicked.then(|| Self::answer(hit))
    }
}

/// `rect` on the authored grid, on a grid `size` units big.
#[must_use]
pub fn scaled(rect: [f32; 4], size: (f32, f32)) -> [f32; 4] {
    let (x, y) = (size.0 / AUTHORED.0, size.1 / AUTHORED.1);
    [rect[0] * x, rect[1] * y, rect[2] * x, rect[3] * y]
}

/// What a build that does not run the front end's screens keeps of this one.
#[derive(Debug, Clone)]
pub struct Page {
    /// The fills of the screen the warning sits on.
    fills: Vec<Draw>,
    globals: HashMap<String, String>,
    layout: NoticeLayout,
}

impl Page {
    /// Where the icon goes, on the 480x272 grid.
    #[must_use]
    pub fn icon(&self) -> [f32; 4] {
        self.layout.icon
    }

    /// The screen out of `screens` where `boot` shows it, over a screen `size` units big.
    #[must_use]
    pub fn read(
        screens: &Screens,
        boot: &oag_title::BootProfile,
        size: (f32, f32),
    ) -> Option<Self> {
        of(boot).map(|notice| Self {
            fills: boot
                .picker_backdrop_parent
                .map_or_else(Vec::new, |name| screen_fills(screens, name, size)),
            globals: screens.globals.clone(),
            layout: notice.layout,
        })
    }

    /// Where its parts stand.
    #[must_use]
    pub fn layout(&self) -> &NoticeLayout {
        &self.layout
    }

    /// The whole screen but the icon, on a grid `size` units big, with `selected` lit.
    #[must_use]
    pub fn list(&self, strings: &StringTable, size: (f32, f32), selected: usize) -> Vec<Draw> {
        let mut list = self.fills.clone();
        draw(
            &self.globals,
            strings,
            size,
            &self.layout,
            selected,
            true,
            &mut list,
        );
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

/// The rules or the dialog box, the three sentences and the two answers, on a grid `size` units
/// big.
pub fn draw(
    globals: &HashMap<String, String>,
    strings: &StringTable,
    size: (f32, f32),
    layout: &NoticeLayout,
    selected: usize,
    icon: bool,
    out: &mut Vec<Draw>,
) {
    let global = |name: &str| {
        globals
            .get(name)
            .and_then(|value| parse_argb(value))
            .map_or_else(|| argb_to_rgba(0xFF00_AEEF), argb_to_rgba)
    };
    let heading = global("MSWarningColour1");
    let body = layout.text_global.map_or([1.0; 4], global);
    let scale = globals
        .get("MSWarningScale")
        .and_then(|value| value.parse::<f32>().ok())
        .unwrap_or(1.0);
    let across = |y: f32| y * size.1 / AUTHORED.1;

    if let Some(panel) = layout.panel {
        let [x, y, width, height] = scaled(panel, size);
        out.push(Draw::Fill {
            rect: [x, y, width, height],
            color: PANEL_FILL,
        });
        for edge in [y, y + height - 1.0] {
            out.push(Draw::Fill {
                rect: [x, edge, width, 1.0],
                color: PANEL_EDGE,
            });
        }
    }
    for y in layout.rules.into_iter().flatten() {
        out.push(Draw::Fill {
            rect: [0.0, across(y), size.0, 1.0],
            color: heading,
        });
    }
    let sentences = SENTENCES.map(|(id, english)| strings.get(id).unwrap_or(english));
    let paragraph = if layout.flowed {
        sentences.join(" ").replace(LINE_BREAK, " ")
    } else {
        sentences.join(&LINE_BREAK.to_string())
    };
    let body_x = match layout.panel {
        Some([panel_x, _, panel_width, _]) if !icon => {
            panel_x + (panel_width - layout.body_width) * 0.5
        }
        _ => layout.body[0],
    };
    let [x, y, width, _] = scaled([body_x, layout.body[1], layout.body_width, 0.0], size);
    out.push(Draw::Text {
        x,
        y,
        scale,
        color: body,
        border: None,
        align: Align::Left,
        text: paragraph,
        wrap_width: Some(width),
    });
    for (index, ((id, english), rect)) in ANSWERS.iter().zip(layout.answers).enumerate() {
        let [x, y, width, height] = scaled(rect, size);
        let lit = index == selected;
        if lit {
            out.push(Draw::Fill {
                rect: [x, y, width, height],
                color: heading,
            });
        }
        out.push(Draw::Text {
            x: x + width * 0.5,
            y: y + 2.0,
            scale,
            color: if lit { [1.0; 4] } else { heading },
            border: None,
            align: Align::Centre,
            text: strings.get(id).unwrap_or(english).to_string(),
            wrap_width: None,
        });
    }
}

#[cfg(test)]
mod tests;
