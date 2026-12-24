//! `[ai]`: what the opponents are like.

use serde::{Deserialize, Serialize};

/// What the opponents are like.
///
/// The section `docs/gameplay/ai.md` specifies. Only `difficulty` is built; the
/// page's other three keys - `rubberbanding`, `adaptive`, `mistakes` - are
/// design that has not been written yet, and are deliberately absent rather
/// than present and ignored.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ai {
    /// How good the opponents are: `novice`, `skilled`, `elite` or `ace`.
    ///
    /// A **token**, not a typed enum, for the reason [`super::Race::mode`] is: a bad
    /// value here must not fail the boot, so a profile written by a build with
    /// a level this one does not have still races. The fallback is reported and
    /// ignored, in the desktop's `app.rs`.
    #[serde(default = "default_difficulty")]
    pub difficulty: String,
    /// Which driver a Racebox race's opponents fly: `original` or `openantigrav`, this
    /// project's own. Every other race keeps its own. A token, like [`Self::difficulty`].
    #[serde(default = "default_driver")]
    pub driver: String,
    /// Whether a Racebox race this project's driver flies may field a prototype ship:
    /// `on` or `off`.
    #[serde(default = "default_prototypes")]
    pub prototypes: String,
}

fn default_driver() -> String {
    "original".to_string()
}

fn default_prototypes() -> String {
    "on".to_string()
}

fn default_difficulty() -> String {
    oag_ai::Difficulty::default().name().to_string()
}

impl Default for Ai {
    fn default() -> Self {
        Self {
            difficulty: default_difficulty(),
            driver: default_driver(),
            prototypes: default_prototypes(),
        }
    }
}
