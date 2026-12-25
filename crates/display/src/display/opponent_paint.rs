//! [`OpponentPaint`]: what the field is painted in, the player's `[display] opponent_paint`.

use serde::{Deserialize, Serialize};

/// The `OPPONENT PAINT` row, on a title that paints its opponents
/// (`oag_title::RaceDefaults::opponent_paint`). Presentation only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum OpponentPaint {
    /// The original's rule: the field wears the paint the player picked, on its own teams.
    #[default]
    Original,
    /// Each opponent draws one of its team's paints for itself.
    Random,
}

impl OpponentPaint {
    /// Every choice, for the menus and for error messages.
    pub const ALL: [Self; 2] = [Self::Original, Self::Random];

    /// The spelling used in a settings file, a replay header and on a menu row.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Random => "random",
        }
    }
}

impl std::str::FromStr for OpponentPaint {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|choice| choice.name().eq_ignore_ascii_case(text))
            .ok_or_else(|| {
                format!("{text:?} is not an opponent paint choice; try original or random")
            })
    }
}

impl std::fmt::Display for OpponentPaint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl TryFrom<String> for OpponentPaint {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<OpponentPaint> for String {
    fn from(choice: OpponentPaint) -> Self {
        choice.to_string()
    }
}
