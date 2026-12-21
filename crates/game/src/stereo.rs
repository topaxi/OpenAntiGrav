//! Stereo 3D as the game switches it on (ADR-0129). Off by default; for now the developer's
//! switch alone turns it on, and the settings rows are lane 5c's:
//!
//! - `OAG_STEREO=anaglyph`: draw a race as two eyes laid into a red and cyan anaglyph;
//! - `OAG_STEREO_POWER`: `3D Power`, 0 to 100 (default 100); 0 draws two equal eyes;
//! - `OAG_STEREO_SCREEN_MM`: the screen's width in millimetres (default 900, the original's
//!   fallback; `docs/rendering/stereo.md`, "Screen width on a desktop").
//!
//! A title with no eye law (`oag_title::Looks::stereo`), a split screen and a race dealt across
//! windows draw mono, each with a warning.

use log::warn;
use oag_raceplay::stereo::{EyePair, Output, Strength};

/// A race drawn in stereo: its eyes' pair and how they are laid out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stereo {
    pub pair: EyePair,
    pub output: Output,
}

/// What a race with `law` (`title` names it in the warning) and `views` views on screen, `windows`
/// whether it is dealt across windows, draws with: `None` is mono.
#[must_use]
pub fn from_env(
    title: &str,
    law: Option<oag_title::StereoLaw>,
    (views, windows): (usize, bool),
) -> Option<Stereo> {
    let output = match std::env::var("OAG_STEREO").ok()?.as_str() {
        "anaglyph" => Output::Anaglyph,
        other => {
            warn!("OAG_STEREO={other} is not an output this build draws (anaglyph); drawing mono");
            return None;
        }
    };
    let Some(law) = law else {
        warn!("stereo 3D: {title} has no eye law yet; drawing mono");
        return None;
    };
    if views > 1 || windows {
        warn!("stereo 3D with a split screen or several windows is not drawn yet; drawing mono");
        return None;
    }
    let number = |name: &str, default: f32| {
        std::env::var(name)
            .ok()
            .and_then(|value| value.parse::<f32>().ok())
            .unwrap_or(default)
    };
    let strength = Strength {
        power_percent: number("OAG_STEREO_POWER", 100.0).clamp(0.0, 100.0),
        screen_width_mm: number(
            "OAG_STEREO_SCREEN_MM",
            oag_raceplay::stereo::DEFAULT_SCREEN_WIDTH_MM,
        ),
    };
    let pair = oag_raceplay::stereo::pair(law.race, strength);
    log::info!(
        "stereo 3D: {output:?}, 3D Power {}%, A {:.6}, B {:.6}",
        strength.power_percent,
        pair.a,
        pair.b
    );
    Some(Stereo { pair, output })
}
