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

/// A race's two eyes: how they are drawn.
#[derive(Debug, Clone, Copy)]
pub struct Eyes {
    pub stereo: Stereo,
}

impl Eyes {
    #[must_use]
    pub fn new(stereo: Stereo) -> Self {
        Self { stereo }
    }

    /// Both eyes of the frame (`oag_raceplay::Scene::render_stereo`): the left into `left`'s
    /// view, the right into `right`, a target of the same size. `effects`' timers go to the left
    /// eye alone.
    pub fn render(
        &self,
        (scene, race): (&oag_raceplay::Scene, &oag_raceplay::Race),
        left: oag_raceplay::Gpu<'_>,
        right: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        (settings, effects): (
            oag_raceplay::ViewSettings<'_>,
            oag_raceplay::WindowEffects<'_>,
        ),
    ) -> oag_present::perf::SceneStats {
        let right = oag_raceplay::Gpu {
            view: right,
            ..left
        };
        scene.render_stereo(
            [left, right],
            race,
            viewport,
            (settings, effects),
            self.stereo.pair,
            |_, _| {},
        )
    }
}

/// A windowed race's stereo, read from the switch the first frame it is drawn.
#[derive(Debug, Default)]
pub enum Window {
    #[default]
    Unread,
    Mono,
    Eyes(Eyes),
}

impl Window {
    /// The race's eyes, the switch read the first time: `title` with `views` views on screen,
    /// `windows` whether it is dealt across windows.
    pub fn eyes(
        &mut self,
        title: &oag_title::Title,
        (views, windows): (usize, bool),
    ) -> Option<Eyes> {
        if matches!(self, Self::Unread) {
            *self = from_env(title.name, title.looks.stereo, (views, windows))
                .map_or(Self::Mono, |on| Self::Eyes(Eyes::new(on)));
        }
        match self {
            Self::Eyes(eyes) => Some(*eyes),
            _ => None,
        }
    }

    /// Whether the race is drawn in stereo.
    #[must_use]
    pub fn on(&self) -> bool {
        matches!(self, Self::Eyes(_))
    }
}
