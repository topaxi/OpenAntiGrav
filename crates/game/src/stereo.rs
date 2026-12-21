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

/// A race's two eyes on the GPU: the right eye's target and the anaglyph that lays it over the
/// left eye's, both made the first frame and again when the left eye's target changes.
#[derive(Debug)]
pub struct Eyes {
    pub stereo: Stereo,
    anaglyph: Option<oag_post::anaglyph::Anaglyph>,
}

impl Eyes {
    #[must_use]
    pub fn new(stereo: Stereo) -> Self {
        Self {
            stereo,
            anaglyph: None,
        }
    }

    /// Both eyes of the frame (`oag_raceplay::Scene::render_stereo`): the left into `left`'s
    /// view, the right into its twin. `effects`' timers go to the left eye alone.
    pub fn render(
        &mut self,
        (scene, race): (&oag_raceplay::Scene, &oag_raceplay::Race),
        left: oag_raceplay::Gpu<'_>,
        viewport: (f32, f32, f32, f32),
        (settings, effects): (
            oag_raceplay::ViewSettings<'_>,
            oag_raceplay::WindowEffects<'_>,
        ),
    ) -> oag_present::perf::SceneStats {
        let anaglyph = self.anaglyph.get_or_insert_with(|| {
            oag_post::anaglyph::Anaglyph::new(left.device, left.view.texture().format())
        });
        let right = oag_raceplay::Gpu {
            view: anaglyph.right_eye(left.device, left.view.texture()),
            ..left
        };
        let pair = self.stereo.pair;
        scene.render_stereo(
            [left, right],
            race,
            viewport,
            (settings, effects),
            pair,
            |_, _| {},
        )
    }

    /// The right eye's target and its view, once [`Self::render`] has drawn one.
    #[must_use]
    pub fn right(&self) -> Option<&oag_post::anaglyph::Eye> {
        self.anaglyph.as_ref()?.right()
    }

    /// The right eye laid over the left eye's picture in `left` (the whole of its texture), as
    /// [`Stereo::output`] lays them; recorded into `encoder`.
    pub fn lay(&self, recording: oag_raceplay::Encoding<'_>) {
        let (Some(anaglyph), Some((_, right))) = (&self.anaglyph, self.right()) else {
            return;
        };
        let size = recording.gpu.view.texture().size();
        anaglyph.lay(
            recording.gpu.device,
            recording.encoder,
            right,
            recording.gpu.view,
            (size.width, size.height),
        );
    }
}

/// A windowed race's stereo, read from the switch the first frame it is drawn.
#[derive(Debug, Default)]
pub enum Window {
    #[default]
    Unread,
    Mono,
    Eyes(Box<Eyes>),
}

impl Window {
    /// The race's eyes, the switch read the first time: `title` with `views` views on screen,
    /// `windows` whether it is dealt across windows.
    pub fn eyes(
        &mut self,
        title: &oag_title::Title,
        (views, windows): (usize, bool),
    ) -> Option<&mut Eyes> {
        if matches!(self, Self::Unread) {
            *self = from_env(title.name, title.looks.stereo, (views, windows))
                .map_or(Self::Mono, |on| Self::Eyes(Box::new(Eyes::new(on))));
        }
        match self {
            Self::Eyes(eyes) => Some(eyes),
            _ => None,
        }
    }

    /// Whether the race is drawn in stereo.
    #[must_use]
    pub fn on(&self) -> bool {
        matches!(self, Self::Eyes(_))
    }
}
