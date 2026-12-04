//! [`BloomLevel`]: how much of a title's own glow a race draws.

use serde::{Deserialize, Serialize};

/// The player's `graphics.bloom`: the title's own bloom, a cheaper form of it, or none.
///
/// **A player's choice about their hardware**, the same default on every device
/// ([`Self::Original`]): a bloom chain is several passes over the frame, which a tiling phone
/// GPU pays for per pass. The cost of each value is on `docs/rendering/bloom-setting.md`.
///
/// What each value does belongs to the title's chain:
///
/// - `Original`: the original's chain at the original's sizes.
/// - `Reduced`: the glow drawn at half the original's size on each axis, with the same radius
///   on screen. Offered by a title whose chain has such a form
///   (`oag_title::Looks::reduced_bloom`): Wipeout HD, whose gate then reads the scene
///   straight into an eighth-size buffer and skips the half and quarter copies, and the Omega
///   Collection, whose four levels are all halved. Elsewhere it draws as `Original`.
/// - `Off`: no glow. A chain that also drives the exposure keeps doing so (HD's luminance
///   ladder, 2048's gate, Omega's tone map); the passes that only make the glow are skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum BloomLevel {
    /// The title's own bloom.
    #[default]
    Original,
    /// The title's bloom at a lower resolution, where its chain has one.
    Reduced,
    /// No glow.
    Off,
}

impl BloomLevel {
    /// The value's name in a settings file, on the command line and in the menu.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Reduced => "reduced",
            Self::Off => "off",
        }
    }

    /// Every value, in menu order.
    pub const ALL: [Self; 3] = [Self::Original, Self::Reduced, Self::Off];

    /// The value a chain draws: `self`, but `Original` for a `Reduced` on a chain that has no
    /// reduced form (`reduced` is `oag_title::Looks::reduced_bloom`).
    #[must_use]
    pub fn drawn_by(self, reduced: bool) -> Self {
        match self {
            Self::Reduced if !reduced => Self::Original,
            other => other,
        }
    }
}

impl std::str::FromStr for BloomLevel {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|value| value.name().eq_ignore_ascii_case(text))
            .ok_or_else(|| format!("{text:?} is not a bloom level; try original, reduced or off"))
    }
}

impl std::fmt::Display for BloomLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl TryFrom<String> for BloomLevel {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<BloomLevel> for String {
    fn from(value: BloomLevel) -> Self {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::BloomLevel;

    #[test]
    fn values_round_trip_and_original_is_the_default() {
        for value in BloomLevel::ALL {
            assert_eq!(value.name().parse::<BloomLevel>(), Ok(value));
        }
        assert_eq!("OFF".parse::<BloomLevel>(), Ok(BloomLevel::Off));
        assert!("true".parse::<BloomLevel>().is_err());
        assert_eq!(BloomLevel::default(), BloomLevel::Original);
    }

    #[test]
    fn reduced_draws_as_original_where_there_is_no_reduced_form() {
        assert_eq!(BloomLevel::Reduced.drawn_by(false), BloomLevel::Original);
        assert_eq!(BloomLevel::Reduced.drawn_by(true), BloomLevel::Reduced);
        assert_eq!(BloomLevel::Off.drawn_by(false), BloomLevel::Off);
    }
}
