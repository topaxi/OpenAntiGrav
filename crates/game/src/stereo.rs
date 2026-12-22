//! Stereo 3D as the game switches it on (ADR-0129). Off by default; the DISPLAY page's 3D rows
//! (`settings::Stereo3d`) turn it on, and the developer's switches override them:
//!
//! - `OAG_STEREO`: the output, `side-by-side` (`sbs`), `top-bottom` (`tb`), `frame-packed` or
//!   `anaglyph`;
//! - `OAG_STEREO_POWER`: `3D Power`, 0 to 100 (default 100); 0 draws two equal eyes;
//! - `OAG_STEREO_SCREEN_MM`: the screen's width in millimetres (default 900, the original's
//!   fallback; `docs/rendering/stereo.md`, "Screen width on a desktop");
//! - `OAG_STEREO_SWAP`: any value puts the right eye where the left one goes.
//!
//! A title with no eye law (`oag_title::Looks::stereo`) draws mono, and its screens are not
//! packed. A split screen and a race dealt across windows draw mono to both eyes. Each with a
//! warning.

use std::sync::OnceLock;

use log::warn;
use oag_display::display::ScenerySort;
use oag_display::stereo::Layout;
use oag_raceplay::stereo::{EyePair, Side, Strength};

use crate::settings::Stereo3d;

/// What the player asked for, whatever race or screen it ends up drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    pub layout: Layout,
    /// The right eye drawn where the left eye goes.
    pub swapped: bool,
    pub strength: Strength,
}

impl Config {
    /// What `wanted` asks for under the developer's switches, each of which wins over its own
    /// setting; `OAG_STEREO` switches stereo on by itself. `None` is mono.
    #[must_use]
    pub fn resolve(wanted: &Stereo3d) -> Option<Self> {
        let over = Overrides::read();
        let layout = over.layout.or(wanted.mode.then_some(wanted.output))?;
        Some(Self {
            layout,
            swapped: over.swapped || wanted.swapped,
            strength: Strength {
                power_percent: over
                    .power
                    .unwrap_or(f32::from(wanted.power))
                    .clamp(0.0, 100.0),
                screen_width_mm: over
                    .screen_mm
                    .unwrap_or(oag_raceplay::stereo::DEFAULT_SCREEN_WIDTH_MM),
            },
        })
    }

    /// The developer's switches alone, for a capture a player's profile must not change.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        Self::resolve(&Stereo3d::default())
    }
}

/// The developer's switches. Read once: the environment does not change.
#[derive(Debug, Clone, Copy)]
struct Overrides {
    layout: Option<Layout>,
    power: Option<f32>,
    screen_mm: Option<f32>,
    swapped: bool,
}

impl Overrides {
    fn read() -> Self {
        static ENV: OnceLock<Overrides> = OnceLock::new();
        *ENV.get_or_init(|| {
            let number = |name: &str| std::env::var(name).ok()?.parse::<f32>().ok();
            let layout = std::env::var("OAG_STEREO").ok().and_then(|value| {
                value
                    .parse::<Layout>()
                    .map_err(|why| warn!("OAG_STEREO: {why}"))
                    .ok()
            });
            Overrides {
                layout,
                power: number("OAG_STEREO_POWER"),
                screen_mm: number("OAG_STEREO_SCREEN_MM"),
                swapped: std::env::var_os("OAG_STEREO_SWAP").is_some(),
            }
        })
    }
}

/// How the circuit's blended list is sorted: `player`'s choice, except that a race of a title
/// that offers one and draws two eyes sorts by depth (`docs/rendering/stereo.md`, "Pulse and
/// Pure"). `stereo` is whether the race is drawn as two eyes. HD, Omega and 2048 offer no choice.
#[must_use]
pub fn scenery_sort(player: ScenerySort, title: &oag_title::Title, stereo: bool) -> ScenerySort {
    if stereo && title.looks.stereo.is_some() && title.exhaust.is_psp_preset() {
        ScenerySort::Depth
    } else {
        player
    }
}

/// [`scenery_sort`] for a headless capture, whose 3D is the developer's switches alone,
/// set on `race` and returned for its scene.
pub fn capture_sort(
    player: ScenerySort,
    title: &oag_title::Title,
    race: &mut oag_raceplay::Race,
) -> ScenerySort {
    let stereo =
        Config::from_env().is_some() && race.view_state().viewport_count() <= 1 && !race.windowed();
    let sort = scenery_sort(player, title, stereo);
    race.set_scenery_sort(sort);
    sort
}

/// The eye a capture's `shot` is, when it is drawing a pair of them (`eyes`).
#[must_use]
pub fn capture_eye<T>(eyes: Option<&T>, shot: usize) -> Option<Side> {
    eyes.map(|_| Side::BOTH[shot])
}

/// A race drawn in stereo: its eyes' pair and how they are laid out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stereo {
    pub pair: EyePair,
    pub output: Layout,
}

/// What a race with `law` (`title` names it in the warning) and `views` views on screen, `windows`
/// whether it is dealt across windows, draws with under `config`: `None` is mono.
#[must_use]
pub fn for_race(
    config: Config,
    title: &str,
    law: Option<oag_title::StereoLaw>,
    (views, windows): (usize, bool),
) -> Option<Stereo> {
    let Some(law) = law else {
        warn!("stereo 3D: {title} has no eye law yet; drawing mono");
        return None;
    };
    if views > 1 || windows {
        warn!("stereo 3D with a split screen or several windows is not drawn yet; drawing mono");
        return None;
    }
    let pair = oag_raceplay::stereo::pair(law.race, config.strength);
    log::info!(
        "stereo 3D: {:?}, 3D Power {}%, A {:.6}, B {:.6}",
        config.layout,
        config.strength.power_percent,
        pair.a,
        pair.b
    );
    Some(Stereo {
        pair,
        output: config.layout,
    })
}

/// FSR 3.1 for both eyes: each is resolved into its own presentation target right after it is
/// drawn, while the depth and velocity are still that eye's.
#[derive(Debug)]
pub struct EyeResolve<'a> {
    pub framebuffer: &'a mut oag_present::upscale::Framebuffer,
    pub rect: (f32, f32, f32, f32),
    pub presentation: oag_present::upscale::Presentation,
    /// Each eye's pair of FSR 3 timestamp writes, left first.
    pub timestamps: [Option<oag_post::fsr3::ChainTimestamps<'a>>; 2],
    /// Set by the draw: which eyes' chains ran, and so wrote their timestamps.
    pub encoded: [bool; 2],
    /// Set by the draw once both eyes are resolved, so the caller does not resolve again.
    pub done: bool,
}

/// Where a frame's right eye goes and, with FSR 3.1, how each eye is resolved.
#[derive(Debug)]
pub struct RightEye<'a, 'f> {
    pub view: &'a wgpu::TextureView,
    /// The right eye's own blur and timers (the left takes the frame's).
    pub effects: oag_raceplay::WindowEffects<'a>,
    /// Set by the draw to each eye's stats, left first.
    pub drawn: &'a mut Option<[oag_present::perf::SceneStats; 2]>,
    pub resolve: Option<&'a mut EyeResolve<'f>>,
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
    /// view, the right into `right`, a target of the same size, each resolved after its draw
    /// when `resolve` is given (the camera jitter in `settings` is then what feeds it).
    /// `effects` is the left eye's, `RightEye::effects` the right's.
    pub fn render(
        &self,
        (scene, race): (&oag_raceplay::Scene, &oag_raceplay::Race),
        left: oag_raceplay::Gpu<'_>,
        RightEye {
            view: right,
            effects: right_effects,
            drawn,
            mut resolve,
        }: RightEye<'_, '_>,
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
        let mut eyes = [oag_present::perf::SceneStats::default(); 2];
        let stats = scene.render_stereo(
            [left, right],
            race,
            viewport,
            (settings, [effects, right_effects]),
            (self.stereo.pair, self.stereo.output),
            |side, eye_stats, temporal, encoding| {
                eyes[side.index()] = eye_stats;
                let Some(resolve) = resolve.as_deref_mut() else {
                    return;
                };
                let right = side == oag_raceplay::stereo::Side::Right;
                let (rect, presentation) = (resolve.rect, &resolve.presentation);
                let timestamps = resolve.timestamps[side.index()].take();
                let encoded = &mut resolve.encoded[side.index()];
                resolve.framebuffer.resolve_as_eye(right, |framebuffer| {
                    *encoded = framebuffer.resolve_scene(
                        encoding.gpu.device,
                        encoding.gpu.queue,
                        encoding.encoder,
                        rect,
                        presentation,
                        temporal,
                        timestamps,
                    );
                });
                resolve.done = right;
            },
        );
        *drawn = Some(eyes);
        stats
    }
}

/// A windowed race's stereo, worked out again whenever what it is asked for changes.
#[derive(Debug, Default)]
pub struct Window {
    asked: Option<(Config, usize, bool)>,
    current: Option<Stereo>,
}

impl Window {
    /// Sets what is asked for this frame and returns the race's eyes: `title` with `views` views
    /// on screen, `windows` whether it is dealt across windows. `None` asks for mono.
    pub fn set(
        &mut self,
        config: Option<Config>,
        title: &oag_title::Title,
        (views, windows): (usize, bool),
    ) -> Option<Eyes> {
        let asked = config.map(|config| (config, views, windows));
        if asked != self.asked {
            self.asked = asked;
            self.current = config.and_then(|config| {
                for_race(config, title.name, title.looks.stereo, (views, windows))
            });
        }
        self.eyes()
    }

    /// The eyes [`Self::set`] last worked out.
    #[must_use]
    pub fn eyes(&self) -> Option<Eyes> {
        self.current.map(Eyes::new)
    }

    /// Whether the race is drawn in stereo.
    #[must_use]
    pub fn on(&self) -> bool {
        self.current.is_some()
    }
}
