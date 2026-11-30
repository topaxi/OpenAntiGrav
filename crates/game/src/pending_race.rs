//! The race the selection screens are leading to: one description, whichever entry point began it.
//!
//! The RACE page keeps its picks in the settings (`race.mode`, `race.class`) and builds the
//! launch options from them at START. A campaign cell builds the launch options itself and leaves
//! the settings alone (`Session::launch_campaign_cell`), so a screen that read the settings
//! showed the RACE page's last mode on a cell's race: a campaign Zone tile previewed the team's
//! ordinary hull and offered its variants. Every selection screen reads [`PendingRace::resolve`]
//! instead, so a new entry point gets the right mode and class by being the launch source.

use crate::settings;

/// The mode and speed class of the race that is about to launch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingRace {
    /// The rules the race runs under.
    pub mode: oag_race::Mode,
    /// The speed class, spelled as the launch options spell it.
    pub class: String,
}

/// The class a race of `mode` runs when the player picked `picked`: the mode's own where it
/// fixes one ([`oag_race::Mode::fixed_class`]), else the pick. Every place that turns the
/// stored `race.class` (or a page's class setting) into a race's goes through this, and none
/// writes it back. A campaign cell with no readable class does too
/// ([`crate::campaign::launch::plan_cell_for`]).
#[must_use]
pub fn raced_class(mode: oag_race::Mode, picked: &str) -> String {
    mode.fixed_class().map_or_else(
        || picked.to_string(),
        |class| class.as_str().to_ascii_lowercase(),
    )
}

impl PendingRace {
    /// The race the RACE page's `settings` describe in `mode`.
    #[must_use]
    pub fn on_page(mode: oag_race::Mode, settings: &settings::Race) -> Self {
        Self {
            mode,
            class: raced_class(mode, &settings.class),
        }
    }

    /// The race `launch` describes when a campaign cell built it (`launch` is `Some`), else the one
    /// the RACE page's `settings` describe. An unrecognised stored mode token leaves the default
    /// mode, as the launch does.
    #[must_use]
    pub fn resolve(settings: &settings::Race, launch: Option<&oag_raceplay::Options>) -> Self {
        match launch {
            Some(options) => Self {
                mode: options.mode,
                class: options.class.clone(),
            },
            None => Self::on_page(
                oag_race::Mode::from_name(&settings.mode).unwrap_or_default(),
                settings,
            ),
        }
    }

    /// The stored race mode the RACE page's `settings` name, as a selection screen previews it:
    /// a mode the title does not offer (`offered`; a `detonator` on a Pulse whose Detonator data
    /// no mod that is on carries, ADR-0100) is the default mode, as its launch races it.
    #[must_use]
    pub fn stored_mode(
        settings: &settings::Race,
        offered: impl Fn(oag_race::Mode) -> bool,
    ) -> oag_race::Mode {
        oag_race::Mode::from_name(&settings.mode)
            .filter(|mode| offered(*mode))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
