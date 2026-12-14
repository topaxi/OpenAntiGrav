//! [`AdvertCards`]: how often, and at what size, the circuit's advert boards are redrawn.

use serde::{Deserialize, Serialize};

/// How a race draws the advert boards beside the circuit (HD/Fury's 512 x 256 billboards,
/// Pulse's 128 x 128 ones): each is a model drawn into its own texture ahead of the scene
/// pass, so each costs a render pass a frame whether or not its picture changed enough to
/// matter. **The start gantry is never reduced**: its countdown is race information; [`Self::Off`]
/// redraws it once for each state it shows. `docs/rendering/advert-cards.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum AdvertCards {
    /// Every board, at the title's own size, every frame: the original's.
    #[default]
    On,
    /// Every board at the title's own size, but each redrawn on every other frame (the
    /// boards alternate, so half of them draw on any one frame).
    HalfRate,
    /// Every board redrawn every frame into a target half the title's width and height.
    HalfRes,
    /// Each board drawn once, the first frame it can be seen, at a reading well into its loop
    /// (3 s on the scenery clock) rather than the plain board, and left as it was.
    Off,
}

impl AdvertCards {
    /// The value's name in a settings file and in the menu.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::HalfRate => "half-rate",
            Self::HalfRes => "half-res",
            Self::Off => "off",
        }
    }

    /// Every value, in menu order.
    pub const ALL: [Self; 4] = [Self::Off, Self::HalfRes, Self::HalfRate, Self::On];

    /// A board's target size for a title that draws it at `(width, height)`.
    #[must_use]
    pub fn target(self, (width, height): (u32, u32)) -> (u32, u32) {
        match self {
            Self::HalfRes => ((width / 2).max(1), (height / 2).max(1)),
            Self::On | Self::HalfRate | Self::Off => (width, height),
        }
    }

    /// Whether a board that has already been drawn once is drawn again on frame `frame`,
    /// `index` being its place among the boards.
    #[must_use]
    pub fn redraws(self, frame: u32, index: usize) -> bool {
        match self {
            Self::On | Self::HalfRes => true,
            Self::HalfRate => (frame as usize + index).is_multiple_of(2),
            Self::Off => false,
        }
    }
}

impl std::str::FromStr for AdvertCards {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|value| value.name().eq_ignore_ascii_case(text))
            .ok_or_else(|| {
                format!("{text:?} is not an advert setting; try off, half-res, half-rate or on")
            })
    }
}

impl std::fmt::Display for AdvertCards {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl TryFrom<String> for AdvertCards {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<AdvertCards> for String {
    fn from(value: AdvertCards) -> Self {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_round_trips() {
        for value in AdvertCards::ALL {
            assert_eq!(value.name().parse(), Ok(value));
        }
        assert!("sometimes".parse::<AdvertCards>().is_err());
    }

    #[test]
    fn half_res_halves_each_side_and_nothing_else_does() {
        assert_eq!(AdvertCards::HalfRes.target((512, 256)), (256, 128));
        assert_eq!(AdvertCards::HalfRes.target((1, 1)), (1, 1));
        for value in [AdvertCards::On, AdvertCards::HalfRate, AdvertCards::Off] {
            assert_eq!(value.target((512, 256)), (512, 256));
        }
    }

    #[test]
    fn half_rate_draws_each_board_every_other_frame_and_alternates_boards() {
        let drawn = |frame, index| AdvertCards::HalfRate.redraws(frame, index);
        assert_ne!(drawn(0, 0), drawn(1, 0));
        assert_ne!(drawn(0, 0), drawn(0, 1));
        assert!((0..8).all(|frame| AdvertCards::On.redraws(frame, 0)));
        assert!((0..8).all(|frame| !AdvertCards::Off.redraws(frame, 0)));
    }
}
