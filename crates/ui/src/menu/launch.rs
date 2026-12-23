//! The settings keys a `launch_race` row names its race's inputs by.

use super::{Entry, Menu};

/// Where a launch reads each input of the race from: the key of a setting
/// (`race.mode`, `mod.<id>.<key>`). An input left `None` is the
/// booted title's own, or the engine's default for it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaunchInputs {
    /// The title whose disc supplies the circuit.
    pub track_title: Option<String>,
    /// The circuit, or a CUSTOM file.
    pub track: Option<String>,
    /// The title whose disc supplies the craft; empty follows the track's.
    pub craft_title: Option<String>,
    /// The craft's team.
    pub team: Option<String>,
    /// The team's variant directory.
    pub variant: Option<String>,
    /// The race mode.
    pub mode: Option<String>,
    /// The speed class.
    pub class: Option<String>,
    /// The AI difficulty.
    pub difficulty: Option<String>,
}

impl Menu {
    /// The mode setting of the `launch_race` row that reads its speed class from `class_key`:
    /// which race a page's class row describes. `None` when no row launches off that key.
    #[must_use]
    pub fn launch_mode_key(&self, class_key: &str) -> Option<&str> {
        self.definition
            .pages
            .iter()
            .flat_map(|page| &page.entries)
            .find_map(|entry| match entry {
                Entry::Run {
                    inputs: Some(inputs),
                    ..
                } if inputs.class.as_deref() == Some(class_key) => inputs.mode.as_deref(),
                _ => None,
            })
    }

    /// The mode setting of the `launch_race` row that reads its circuit's title from
    /// `track_title_key`: which race a page's circuit list is for.
    #[must_use]
    pub fn launch_mode_key_for_circuits(&self, track_title_key: &str) -> Option<&str> {
        self.definition
            .pages
            .iter()
            .flat_map(|page| &page.entries)
            .find_map(|entry| match entry {
                Entry::Run {
                    inputs: Some(inputs),
                    ..
                } if inputs.track_title.as_deref() == Some(track_title_key) => {
                    inputs.mode.as_deref()
                }
                _ => None,
            })
    }
}
