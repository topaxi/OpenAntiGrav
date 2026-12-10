//! [`GlowOffset`]: where Pulse PS2's bloom composite lands.

use serde::{Deserialize, Serialize};

/// The player's `graphics.glow_offset`: whether the glow is added back where the PS2
/// original adds it, or centred on what glows.
///
/// **Only meaningful on Pulse PS2**, whose composite quad sits five pixels of its
/// frame up and left of the picture (`docs/rendering/ps2-bloom.md`, "The offset"). The
/// PSP's chain has no offset, so no other title offers the row.
/// `[render_profiles.<title> (<platform>)] glow_offset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum GlowOffset {
    /// The original's own, and the default: up and left by `5/512` of the picture
    /// in a race.
    #[default]
    Original,
    /// The glow centred on its source.
    Centred,
}

impl GlowOffset {
    /// The spelling used in a settings file, on a menu row and on `--glow-offset`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Centred => "centred",
        }
    }

    /// Every choice, for the menus and for error messages.
    pub const ALL: [Self; 2] = [Self::Original, Self::Centred];
}

impl std::str::FromStr for GlowOffset {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|offset| offset.name().eq_ignore_ascii_case(text))
            .ok_or_else(|| format!("{text:?} is not a glow offset; try original or centred"))
    }
}

impl std::fmt::Display for GlowOffset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl TryFrom<String> for GlowOffset {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<GlowOffset> for String {
    fn from(offset: GlowOffset) -> Self {
        offset.to_string()
    }
}
