//! `[stereo]`: stereo 3D's rows. Only a title with an eye law (`oag_title::Looks::stereo`) is
//! offered them (`oag_ui::menu::Definition::drop_unavailable_stereo`).
//!
//! `mode` and `power` are HD 02.30's own `3D Mode` (default off) and `3D Power` (0 to 100 in
//! steps of 5, default 100) (`docs/rendering/stereo.md`, "The player-facing switch is
//! 02.30's"). The output and the eye order are ours, a desktop's displays needing them.

use oag_display::stereo::Layout;
use oag_input::shortcut::Shortcut;
use oag_ui::menu::Value;
use serde::{Deserialize, Serialize};

/// The `stereo.*` settings keys start with this.
pub const PREFIX: &str = "stereo.";

/// The player's choice of stereo 3D.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stereo3d {
    /// `3D Mode`.
    pub mode: bool,
    /// `3D Power` in percent; 0 draws two equal eyes.
    pub power: u8,
    /// How the two eyes share the screen.
    pub output: Layout,
    /// The right eye drawn where the left one goes.
    pub swapped: bool,
    /// The key, pad button or combination that switches [`Self::mode`], each `key:NAME` or
    /// `pad:NAME` (`oag_input::shortcut`). Empty, the default, is none.
    pub button: Vec<String>,
}

impl Default for Stereo3d {
    fn default() -> Self {
        Self {
            mode: false,
            power: 100,
            output: Layout::default(),
            swapped: false,
            button: Vec::new(),
        }
    }
}

impl Stereo3d {
    /// The rows' values, keyed as `assets/ui/menu.toml` names them.
    pub(super) fn seeds(&self) -> [(&'static str, Value); 5] {
        let text = |value: &str| Value::Text(value.to_string());
        [
            ("stereo.mode", text(if self.mode { "on" } else { "off" })),
            ("stereo.power", text(&self.power.to_string())),
            ("stereo.output", text(self.output.name())),
            (
                "stereo.swapped",
                text(if self.swapped { "swapped" } else { "normal" }),
            ),
            (
                "stereo.button",
                text(
                    &self
                        .shortcut()
                        .unwrap_or_default()
                        .label()
                        .unwrap_or_default(),
                ),
            ),
        ]
    }

    /// [`Self::button`] as the reader takes it.
    ///
    /// # Errors
    ///
    /// Says what is wrong with an entry that does not read.
    pub fn shortcut(&self) -> Result<Shortcut, String> {
        Shortcut::from_store(&self.button)
    }

    /// Takes a moved row's value.
    ///
    /// # Errors
    ///
    /// Names what is wrong with a key or a value this section does not hold.
    pub fn set(&mut self, setting: &str, value: &str) -> Result<(), String> {
        match (setting, value) {
            ("stereo.mode", "on") => self.mode = true,
            ("stereo.mode", "off") => self.mode = false,
            ("stereo.power", _) => {
                let power: u8 = value.parse().map_err(|why| format!("{why}"))?;
                self.power = power.min(100);
            }
            ("stereo.output", _) => self.output = value.parse()?,
            ("stereo.swapped", "swapped") => self.swapped = true,
            ("stereo.swapped", "normal") => self.swapped = false,
            _ => return Err("not a value of a stereo row".to_string()),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_seeded_row_is_taken_back() {
        let moved = Stereo3d {
            mode: true,
            power: 35,
            output: Layout::FramePacked,
            swapped: true,
            button: Vec::new(),
        };
        let mut read = Stereo3d::default();
        // The button is read off the devices, not off a row's values.
        let rows = moved
            .seeds()
            .into_iter()
            .filter(|(key, _)| *key != "stereo.button");
        for (key, value) in rows {
            let Value::Text(value) = value else {
                panic!("{key} is not text");
            };
            read.set(key, &value).unwrap();
        }
        assert_eq!(read, moved);
    }
}
