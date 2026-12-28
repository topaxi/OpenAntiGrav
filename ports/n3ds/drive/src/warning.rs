//! The boot notice about saving, held up before the first menu until it is answered
//! (`docs/ui/save-notice.md`, "Boot notice").

use oag_core::buttons::Input;
use oag_raceplay::settings::notices::Section;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::quads::HudStretch;
use oag_ui::storage_warning::{Answer, Choice, Page};

/// Whether the settings file `text` says the notice `key` is not wanted again.
#[must_use]
pub fn dismissed_in(text: &str, key: &str) -> bool {
    Section::read(text).notices.dismissed.contains(key)
}

/// The settings file `text` with the notice `key` not wanted again, the rest of it kept;
/// `None` where it cannot be written.
#[must_use]
pub fn with_dismissed(text: &str, key: String) -> Option<String> {
    let mut section = Section::read(text);
    section.notices.dismissed.insert(key);
    oag_raceplay::front::merged(text, &section)
}

/// The key to write down for `answer` to the notice of the title named `title`; `None` for
/// plain OK, which leaves the notice to come back at the next start.
#[must_use]
pub fn to_remember(answer: Answer, title: &str) -> Option<String> {
    (answer == Answer::DontShowAgain).then(|| oag_ui::storage_warning::dismiss_key(title))
}

/// The text rules of the picture: while the notice is up, the pen the title's own menus step,
/// without which a glyph sits between two pixels and a mark one unit wide, as Pulse's
/// apostrophe, smears into its neighbour.
#[must_use]
pub fn text_rules(warning: Option<&BootWarning>, title: &oag_title::Title) -> HudStretch {
    let menu = warning.and(title.front_end.and_then(|end| end.menu));
    HudStretch {
        bearing_pens: menu.is_some_and(|menu| menu.bearing_pens),
        ..HudStretch::default()
    }
}

/// `draw` set in the face the language plugin calls `role`, where it is text.
fn in_face(draw: Draw, role: &'static str) -> Draw {
    match draw {
        Draw::Text {
            x,
            y,
            scale,
            color,
            border,
            align,
            text,
            wrap_width,
        } => Draw::FacedText {
            role,
            x,
            y,
            scale,
            color,
            border,
            align,
            text,
            wrap_width,
        },
        other => other,
    }
}

/// The notice while it is up.
#[derive(Debug)]
pub struct BootWarning {
    page: Page,
    choice: Choice,
    ticks: u32,
}

impl BootWarning {
    /// The notice for a disc that has one, on a run a person attends who has not asked not to
    /// see it again.
    #[must_use]
    pub fn new(page: Option<&Page>, attended: bool, dismissed: bool) -> Option<Self> {
        page.filter(|_| attended && !dismissed).map(|page| Self {
            page: page.clone(),
            choice: Choice::default(),
            ticks: 0,
        })
    }

    /// One frame's presses; the answer once one is given, the press taken.
    pub fn update(&mut self, input: &mut Input) -> Option<Answer> {
        self.ticks = self.ticks.saturating_add(1);
        self.choice.update(input)
    }

    /// The pictures since it came up, for the icon's pulse.
    #[must_use]
    pub fn ticks(&self) -> u32 {
        self.ticks
    }

    /// Where the notice puts the save icon, on a 480x272 grid.
    #[must_use]
    pub fn icon(&self) -> [f32; 4] {
        self.page.layout().icon
    }

    /// The whole screen but the icon, on a grid `size` units big.
    ///
    /// The words are in the body face the desktop sets them in, which a port's plain text is
    /// not on a `title` whose menu rows have a face of their own.
    #[must_use]
    pub fn list(
        &self,
        strings: &StringTable,
        size: (f32, f32),
        title: &oag_title::Title,
    ) -> Vec<Draw> {
        let list = self.page.list(strings, size, self.choice.selected());
        match title
            .front_end
            .and_then(|front| front.menu)
            .and_then(|menu| menu.body_font)
        {
            Some(role) => list.into_iter().map(|draw| in_face(draw, role)).collect(),
            None => list,
        }
    }
}

#[cfg(test)]
mod tests;
