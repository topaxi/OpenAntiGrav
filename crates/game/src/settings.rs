//! Persisted settings.
//!
//! Read from `<config dir>/oag/settings.toml` on startup and rewritten with
//! every recognised key filled in, so the file on disk always documents what
//! it can hold rather than starting empty or silently dropping a key an older
//! version never wrote. A CLI flag still wins over whatever is on disk for
//! that one run; see `--anisotropy` in `app.rs`.
//!
//! # Music profiles
//!
//! `[music_profiles."<title>"]` is each title's music choice (`music_profile`). It was
//! one value in `[audio]`, which [`load`] copies into every title's table
//! (`music_profile::migrate_music_profiles`).
//!
//! # Display against graphics against render profiles
//!
//! Three tables:
//!
//! - **`[display]`** is the picture's container and how it reaches a screen:
//!   which monitor, what kind of window, how big, what shape, how a finished
//!   frame is presented and what happens to it on the way out.
//! - **`[graphics]`** is how the picture is drawn, for whichever title the
//!   value applies to equally: how the textures are filtered, how much of
//!   the world is in frame.
//! - **`[render_profiles.<title> (<platform>)]`** is the subset of "how the
//!   picture is drawn" whose right default trades off against how expensive
//!   that *particular source's* own scene is to render: resolution,
//!   upscaling, anti-aliasing, motion blur. Pure and Pulse's PSP/PS2-era
//!   scenes and HD/Fury/2048's real lighting and higher poly counts are not
//!   the same cost to draw, and this is kept **one profile per (title,
//!   original platform) pair**, not a shared value or a two-way
//!   "classic/modern" grouping: a grouping bakes in a guess about relative
//!   cost that does not hold even within a pair of titles of one era. The
//!   platform half of the key exists for the same
//!   reason one level up: Pulse's PSP and PS2 releases are different
//!   scenes - different geometry payloads, different textures, the PS2's
//!   own engine flare - so the title alone is not a fine enough key.
//!   Opening a source switches which profile the menus read and write, with
//!   nothing to explain in the UI, because only one source is ever open at
//!   once - see [`RenderProfile`] and [`profile_key`].
//!
//! The line between `[display]` and `[graphics]` is *whether the renderer
//! would notice*. Turning off vsync changes nothing about the frame that is
//! drawn, only about when it is shown; halving the render scale changes the
//! frame itself. Brightness and gamma sit on the display side under that
//! rule even though they are a shader: they are a monitor calibration,
//! applied after the game has finished drawing. The line between
//! `[graphics]` and `[render_profiles.<title> (<platform>)]` is *whether the
//! right default depends on which source is open*: anisotropy and field of
//! view cost about the same whatever is on screen, so they stay in
//! `[graphics]`.
//!
//! Everything was in `[graphics]` until the display split, so [`load`]
//! migrates a file that still is - see [`migrate`]. Everything
//! render-profile-shaped was still flat in `[graphics]` until the next
//! split, so [`load`] migrates that too - see [`migrate_render_profiles`].
//! And every profile was keyed by title alone until *this* split, so
//! [`load`] migrates that last - see `render_profile::migrate_platform_split`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use log::warn;
use serde::{Deserialize, Serialize};

use oag_mesh_render::mesh_render::Anisotropy;

pub mod background;
mod controls;
pub mod hud_rows;
pub use hud_rows::HudRows;
pub mod launcher;
mod music_profile;
mod online;
pub mod platform;
mod quake_fx;
mod race_rows;
pub(crate) mod render_profile;
mod rescue;
mod room;
mod stereo;
use oag_raceplay::settings::{Ai, Race};
pub use stereo::{PREFIX as STEREO_PREFIX, Stereo3d};
pub mod web;

pub use controls::{Controls, TriggerSensitivity};
use oag_ui_screens::player::Player;
pub use online::Online;
pub use room::take_room;
pub mod mod_settings;
use music_profile::migrate_music_profiles;
use quake_fx::migrate_quake_fx;
pub use render_profile::{RenderProfile, SCREEN_FILTER_OFF, msaa_choices, profile_key};
use render_profile::{
    ensure_known_titles, migrate_platform_split, migrate_reconstruction_keys,
    migrate_render_profiles, seed_render_scale_chosen, seed_shadow_defaults,
};

/// Mirrors [`Anisotropy`] for serde, which cannot derive on a type this crate
/// does not own. Named the same as `Display`/`FromStr` already spell it in
/// `oag-render`, so the two stay one vocabulary.
#[derive(Serialize, Deserialize)]
#[serde(remote = "Anisotropy")]
enum AnisotropyDef {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "2x")]
    X2,
    #[serde(rename = "4x")]
    X4,
    #[serde(rename = "8x")]
    X8,
    #[serde(rename = "16x")]
    X16,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub display: Display,
    #[serde(default)]
    pub graphics: Graphics,
    /// The render-cost-sensitive slice of [`Graphics`], one entry per
    /// `(title, original platform)` pair, keyed by [`profile_key`]. See the
    /// module doc's "Display against graphics against render profiles"
    /// section for why this is its own table rather than a field on
    /// `Graphics`, and for why the key carries the platform too.
    ///
    /// A `BTreeMap` rather than `HashMap` so the canonical rewrite
    /// [`load`]/[`save`] write is stable across runs - an unordered map's
    /// iteration order is not something this file should depend on.
    ///
    /// [`ensure_known_titles`] fills in every title this build links, so the
    /// file documents all of them the same way every `Graphics` field is
    /// always present regardless of whether a player touched it - a title
    /// with no entry yet reads as [`RenderProfile::default`].
    #[serde(default)]
    pub render_profiles: BTreeMap<String, RenderProfile>,
    #[serde(default)]
    pub audio: oag_sound::settings::Settings,
    /// Each title's music choice, keyed by `Title::name` (`music_profile`).
    #[serde(default)]
    pub music_profiles: BTreeMap<String, oag_sound::settings::MusicProfile>,
    #[serde(default)]
    pub source: Source,
    #[serde(default)]
    pub race: Race,
    #[serde(default)]
    pub stereo: Stereo3d,
    /// How the title chooser looks (`crate::launcher`).
    #[serde(default)]
    pub launcher: launcher::Launcher,
    /// The boot messages the player asked not to see again.
    #[serde(
        default,
        skip_serializing_if = "oag_raceplay::settings::notices::Notices::is_empty"
    )]
    pub notices: oag_raceplay::settings::notices::Notices,
    /// The online lobby last connected to (`session::online`).
    #[serde(default)]
    pub online: Online,
    /// The name and tag shared by every title (`session::player_name`).
    #[serde(default)]
    pub player: Player,
    #[serde(default)]
    pub controls: Controls,
    #[serde(default)]
    pub ai: Ai,
    #[serde(default)]
    pub log: Log,
    /// Which mods are turned off on the MODS page.
    #[serde(default)]
    pub mods: Mods,
    /// Whether races are recorded (`crate::replays`).
    #[serde(default)]
    pub replay: Replay,
    /// What each mod's own menu rows saved, by mod id then key (`mod_settings`).
    /// Kept whether or not the mod is turned on.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mod_settings: mod_settings::ModSettings,
    /// Developer switches, read in debug builds only (see [`Dev`]).
    #[serde(default, skip_serializing_if = "Dev::is_empty")]
    pub dev: Dev,
    /// The language picked last time, by the XML's own English name
    /// (`English`, `French`).
    ///
    /// `None` means the picker has not been through yet, and is what makes the
    /// first run ask and every run after it not. Naming a language the source
    /// does not carry falls back to asking, with a note - a settings file
    /// written against the EU disc opened against the USA one, which ships
    /// English only. `--pick-language` shows the picker regardless.
    #[serde(default)]
    pub language: Option<String>,
}

/// Where the game's log file goes and how much goes into it. Settings file
/// only: no menu row, and `--log-file` overrides `file` for one run.
///
/// Both keys are **absent until a player writes them**, and the rewrite
/// [`load`] does leaves them absent: writing the resolved default path back
/// would freeze it, and a later `$XDG_STATE_HOME` would stop applying.
/// The `[dev]` table. **Ours, not the original's**, and read only when the build has
/// `debug_assertions` on; a release build ignores every key but keeps the table in the file
/// when it rewrites it, so moving between a dev and a release build loses nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dev {
    /// Open every gate (circuits, craft variants, HUD Style skins) like `--unlock-all`.
    /// **Absent means on in a debug build** and the game as shipped is untouched; write
    /// `false` to test locked behaviour in a dev build.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlock_everything: Option<bool>,
}

impl Dev {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether every gate is open: a debug build and `unlock_everything` not set to `false`.
    #[must_use]
    pub fn unlocks_everything(&self) -> bool {
        cfg!(debug_assertions) && self.unlock_everything.unwrap_or(true)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Log {
    /// Absent: `$XDG_STATE_HOME/oag/logs/oag-game.log` (see `oag_log::path`).
    /// A path: that file. **Set but empty: no log file at all**, the one
    /// switch for turning it off. Always appended to; entries older than seven
    /// days are pruned at startup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The file's own filter, in `RUST_LOG` syntax. Absent:
    /// [`oag_log::tool::FILE_FILTER`]. The terminal is untouched by it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
}

/// The MODS page's switches, by mod id (`oag_mod::Manifest::id`).
///
/// A set of the mods turned **off**, so a mod installed later is on until the player
/// says otherwise (a mod that starts off is on only while it is in [`Mods::enabled`]). An id no installed mod has is kept: a mod moved out of the search
/// path and back stays off. A `BTreeSet` so the rewrite [`load`] makes is stable.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mods {
    #[serde(default)]
    pub disabled: std::collections::BTreeSet<String>,
    /// The mods that start off (`oag_mod::Manifest::default_enabled`, a texture pack) the
    /// player turned on. Kept apart from [`Self::disabled`] so that a mod installed later
    /// takes its own default; an id is in at most one of the two.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub enabled: std::collections::BTreeSet<String>,
    /// The load order the player chose on the MODS page, the winning mod first
    /// (`crate::mods::order`). Empty until they move one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
}

/// `[replay]`: whether a race that can be recorded is, and written to `auto/` when it ends
/// (ADR-0087, decision 1). On unless the player turns it off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replay {
    /// Record races for the REPLAYS page.
    #[serde(default = "default_record")]
    pub record: bool,
}

impl Default for Replay {
    fn default() -> Self {
        Self {
            record: default_record(),
        }
    }
}

fn default_record() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Source {
    /// A disc image, or a directory extracted with `oag-unpack`, opened when
    /// neither the command line nor `$OAG_IMAGE` name one.
    ///
    /// Persisted so a player who always plays off one disc - the PS2 release,
    /// say - does not have to spell it out on every run. The command line
    /// still wins over this for that one run; see `source::resolve`.
    #[serde(default)]
    pub image: Option<String>,
    /// Directories holding downloadable content, searched when neither the
    /// command line nor `$OAG_DLC` name any.
    ///
    /// A list rather than one path, because packs are bought one at a time and
    /// end up wherever the player put each of them. Empty means "look in the
    /// usual places"; see [`oag_source::source::resolve_dlc`].
    #[serde(default)]
    pub dlc: Vec<String>,
}

/// Which screen the game opens on, what kind of window it opens, and how a
/// finished frame gets from the renderer onto it.
///
/// Nothing in here changes what is drawn - see the module documentation for
/// where the line against [`Graphics`] falls and why.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Display {
    /// Which screen to open on: `default`, or a monitor by name. See
    /// [`oag_display::display::Monitor`].
    ///
    /// A name this machine does not have falls back to the default with a note
    /// rather than failing, because the usual way to get one is to unplug a
    /// screen.
    #[serde(default)]
    pub monitor: oag_display::display::Monitor,
    /// `windowed` or `borderless`. See [`oag_display::display::WindowMode`].
    #[serde(default)]
    pub window_mode: oag_display::display::WindowMode,
    /// How big a *windowed* window is, spelled `1440x816`.
    ///
    /// Means nothing in borderless, where [`Self::fullscreen_resolution`] is the size.
    #[serde(default)]
    pub window_size: oag_display::display::Size,
    /// The resolution the scene is drawn at in borderless: `native` or `1280x720`.
    /// Means nothing in a window.
    #[serde(default)]
    pub fullscreen_resolution: oag_display::display::FullscreenResolution,
    /// How big the web build's canvas is: `fit` (the whole page) or a size in
    /// CSS pixels, `1280x720`. Means nothing on a desktop, where
    /// [`Self::window_size`] is the window; a page has no window, so the web
    /// build offers this row instead of that one. See [`web::CanvasSize`].
    #[serde(
        default = "default_canvas_size",
        skip_serializing_if = "web::not_on_the_web"
    )]
    pub canvas_size: String,
    /// The shape the game is drawn at inside its window: `free` (the default), `psp`, `ps2`,
    /// `wide` or any `w:h`. See [`oag_display::display::Aspect`].
    #[serde(default)]
    pub aspect: oag_display::display::Aspect,
    /// Which of a source's own front-end stylings to draw: `HD` or `FURY` on
    /// Wipeout HD, which is the only title in hand that has two.
    ///
    /// **The disc's own axis, not this build's.** HD's `OPT_FE_STYLE` offers
    /// exactly these two values and the disc ships every loading-screen
    /// illustration twice, white-and-blue and black-and-red - see
    /// `oag_hd::loading::FEATURES`. A `String` rather than an enum for the
    /// reason `race.team` is one: which values exist is a property of the
    /// source, and a value this source does not offer falls back to its first
    /// with a note rather than failing the boot.
    ///
    /// Empty means "whatever the source leads with", which is every title
    /// except HD and is HD's own base styling.
    #[serde(default)]
    pub front_end_style: String,
    /// Which of the title's own `HUD Style` skins a race draws (`HD`, `2097` or `WIP3OUT`
    /// on Wipeout HD and Omega, whose discs author the list).
    ///
    /// A `String` for the reason [`Self::front_end_style`] is one: the list is the disc's.
    /// Empty means the list's default; a name another title's list holds draws the default
    /// here and says so in the loader report. Read when a race loads.
    #[serde(default)]
    pub hud_style: String,
    /// Whether a race draws its HUD, and bent or flat: `default`, `concave`, `flat` or `off`.
    ///
    /// `flat` and `off` are **read only by a title whose own options list them**
    /// (`oag_title::HudArt::dynamic_hud`, Pulse alone) and draw as `default` elsewhere. `off`
    /// draws no HUD, and no song marquee with it; `concave` bends the HUD on every title
    /// (`oag_hud::concave`). Applies live.
    #[serde(default)]
    pub dynamic_hud: oag_display::display::DynamicHud,
    /// The `OPPONENT PAINT` row, on a title that paints its field: `original` or `random`.
    /// Read when a race loads.
    #[serde(default)]
    pub opponent_paint: oag_display::display::OpponentPaint,
    /// How a finished frame reaches the display: `off`, `on` or `smooth`.
    ///
    /// **`off` by default**, because this is a racing game and vsync's cost is
    /// a frame of latency. `smooth` is what "triple buffering" means on a
    /// modern API - no tearing and no half-rate cliff, at the price of the
    /// frames it discards. See [`oag_present::perf::Vsync`].
    ///
    /// A file that still says `vsync = true` or `false` is read, and rewritten
    /// as a name.
    #[serde(default)]
    pub vsync: oag_present::perf::Vsync,
    /// How many frames a second the loop may produce: `unlimited`, or a rate up
    /// to 1000. Defaults to 240.
    ///
    /// **Ignored under `vsync = "on"`**, where the display decides - and only
    /// there. Under `smooth` the loop is not blocked, so without this it
    /// renders frames the compositor throws away. See
    /// [`oag_present::perf::FrameLimit`].
    #[serde(default)]
    pub frame_limit: oag_present::perf::FrameLimit,
    /// What the finished picture is multiplied by, as a percentage. See
    /// [`oag_display::display::Brightness`].
    #[serde(default)]
    pub brightness: oag_display::display::Brightness,
    /// The midtone curve applied to the finished picture, as a percentage of
    /// 1.0. See [`oag_display::display::Gamma`].
    #[serde(default)]
    pub gamma: oag_display::display::Gamma,
    /// Whether a race pauses when the window loses focus (`true`) or runs on
    /// under whatever took the focus (`false`).
    ///
    /// **On by default - chosen, not measured.** A race keeps going while the
    /// player is looking at something else, and an alt-tab, the Steam Deck's
    /// overlay or a notification costs a crash and a lost lap; paused, it
    /// costs one press to resume. A player with a second monitor who wants it
    /// live turns it off. Minimising the window and Android's `Suspended`
    /// always pause, whatever this says.
    #[serde(default = "default_pause_on_focus_loss")]
    pub pause_on_focus_loss: bool,
    /// Whether a race draws the ghost ship (Pulse's `Ghost Ship Visible`). **Read only by a title
    /// whose own options list it** (`oag_title::race::GameOptions::ship_visible`); the row is
    /// dropped on every other title and a saved `false` there is ignored. Hiding it hides the
    /// drawing alone: the ghost is still raced, recorded and replaced. Applies live.
    #[serde(default = "default_true")]
    pub ghost_ship_visible: bool,
    /// Whether a race starts with the stored ghost loaded (Pulse's `Auto Load Ghost`). **Read
    /// only by a title whose own options list it** (`GameOptions::auto_load`). Off, a Time
    /// Trial or Speed Lap races no ghost but still records the run and saves a lap that
    /// beats the stored one. Read when a race loads.
    #[serde(default = "default_true")]
    pub auto_load_ghost: bool,
    /// Whether a multiplayer race draws each other person's name over their craft (Pulse's
    /// `Multiplayer Tags`, default on as in the original). **Read only by a title whose own
    /// options list it** (`GameOptions::multiplayer_tags`). Off, no tag draws. Applies live.
    #[serde(default = "default_true")]
    pub multiplayer_tags: bool,
    /// `REAR MARKERS`: a box over each rival behind while looking back against the computer.
    /// Offered where the title's look back takes the HUD off. Applies live.
    #[serde(default = "default_true")]
    pub rear_markers: bool,
    /// Whether Android shows the CPU-rendered race map and standings on a secondary display.
    /// Ignored off Android, where the row is hidden. Applies live.
    #[serde(default = "default_second_screen")]
    pub second_screen: bool,
}

fn default_true() -> bool {
    true
}

fn default_canvas_size() -> String {
    "fit".to_string()
}

fn default_pause_on_focus_loss() -> bool {
    true
}

fn default_second_screen() -> bool {
    true
}

impl Display {
    /// The saved `HUD Style` as a name for `race::Options::hud_style`, `None` while empty.
    #[must_use]
    pub fn hud_style_choice(&self) -> Option<String> {
        let name = self.hud_style.trim();
        (!name.is_empty()).then(|| name.to_string())
    }
}

impl Default for Display {
    fn default() -> Self {
        Self {
            monitor: Default::default(),
            window_mode: platform::default_window_mode(oag_mobile::MOBILE),
            window_size: Default::default(),
            fullscreen_resolution: Default::default(),
            canvas_size: default_canvas_size(),
            aspect: Default::default(),
            front_end_style: String::new(),
            hud_style: String::new(),
            dynamic_hud: Default::default(),
            opponent_paint: Default::default(),
            vsync: Default::default(),
            frame_limit: Default::default(),
            brightness: Default::default(),
            gamma: Default::default(),
            pause_on_focus_loss: default_pause_on_focus_loss(),
            ghost_ship_visible: true,
            auto_load_ghost: true,
            multiplayer_tags: true,
            rear_markers: true,
            second_screen: default_second_screen(),
        }
    }
}

fn default_frustum_culling() -> bool {
    true
}

/// See [`Graphics::cpu_governor`].
///
/// **On by default**: with the frame rate unlocked on the Steam Deck it shed three extras and
/// gained 3.7 % fps and 0.4 ms of p99 on HD, 10 % fps on Pulse. It never acts in a race that
/// holds its target (`docs/rendering/cpu-governor.md`), and a default profile has nothing to shed.
fn default_cpu_governor() -> bool {
    true
}

/// See [`Graphics::pvs_culling`]: on, having cleared the screenshot comparison.
fn default_pvs_culling() -> bool {
    true
}

/// How the picture itself is drawn.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Graphics {
    /// Which adapter the game draws with: `default`, or one by name.
    ///
    /// **Read once, at boot.** The device is made from it and never remade, so
    /// changing this lands on the next launch. See [`crate::adapter`], which is
    /// also where the answer to "can it render on the CPU" lives: only if the
    /// system has a software driver installed, and then it is on this list like
    /// any other adapter.
    #[serde(default)]
    pub renderer: oag_display::display::Renderer,
    /// Anisotropic filtering level for track and ship textures: `off`, `2x`,
    /// `4x`, `8x` or `16x`.
    ///
    /// Defaults to the highest level. Anisotropy is the one texture-filtering
    /// setting worth exposing at all - see `mesh_render::mip_chain` - and a
    /// user turns it down for performance, never up, so defaulting low would
    /// leave most of that work unused out of the box.
    #[serde(with = "AnisotropyDef", default)]
    pub anisotropy: Anisotropy,
    /// How wide the camera's field of view is, as a percentage of the one the
    /// disc's own data authored. See [`oag_display::display::Fov`].
    #[serde(default)]
    pub fov: oag_display::display::Fov,
    /// The performance overlay: `off`, `fps`, `pacing` or `dev`.
    ///
    /// Off by default, because it is a diagnostic and not decoration. See
    /// [`oag_present::perf`] for what each live mode shows and why `pacing` exists at
    /// all - an average frame rate cannot show uneven frames, which is the
    /// thing a player actually sees.
    ///
    /// In this table rather than `[display]` because it is drawn *into* the
    /// frame, at the render scale, over whatever stage is running - measuring a
    /// frame nobody is presenting is the one way to get it wrong.
    #[serde(default)]
    pub perf_overlay: oag_present::perf::Overlay,
    /// How a raster HUD is stretched to the screen: `integer`,
    /// `sharp-bilinear`, `nearest` or `linear`.
    ///
    /// **Read only by the titles whose HUD is raster art** (Pulse on the PSP
    /// and PS2, Pure - `oag_title::HudArt::raster`); HD, 2048 and Omega draw
    /// as before whatever it says. Taken when a race loads. No menu row: it is
    /// a one-line settings-file choice, the way [`Self::frustum_culling`] is.
    /// See [`oag_display::display::HudScale`] and `docs/ui/hud-skins.md`.
    #[serde(default)]
    pub hud_scale: oag_display::display::HudScale,
    /// How much of the screen the HUD and the front-end pages use, in percent: the title's own
    /// `Safe Area Setting`. One value for both, and for every title; the SCREEN SIZE row writes it.
    ///
    /// The HUD and the front end are drawn at `percent / 100` about the centre of the screen, the
    /// value held to the title's slider (`oag_title::HudArt::safe_area`: HD's 80 to 100 in steps
    /// of 2, the same range on a title whose disc authors none). Absent means the title's own
    /// default (HD: 90, the disc's; the others: 100, drawn 1:1). Applies live. See
    /// `docs/formats/hd-hud.md`.
    #[serde(default)]
    pub hud_safe_area: Option<u8>,
    /// The HUD WIDTH and HUD HEIGHT rows, absent until set.
    #[serde(flatten)]
    pub hud_span: oag_hud::anchor::Span,
    /// What a disc's BC texture becomes on a device that cannot sample BC: `original`
    /// (decoded to RGBA8), `astc` (re-encoded as ASTC 4x4 into the texture cache) or
    /// `auto` (the default: `astc` where the device takes it).
    ///
    /// **Inert on a device with BC**, and its row is shown only on one that lacks BC and
    /// samples ASTC (`oag_mesh_render::mesh_render::astc::offered`). Read by the next race load.
    /// See [`oag_display::display::TextureCompression`] and
    /// `docs/rendering/texture-compression.md`.
    #[serde(default)]
    pub texture_compression: oag_display::display::TextureCompression,
    /// Whether the track's draw calls are tested against the camera's view
    /// frustum before being submitted, skipping the ones entirely outside it.
    ///
    /// **On by default.** The test itself has a real, unconditional cost -
    /// measured on `16_Track`, about 59 microseconds a frame to check all
    /// ~2,000 draw calls - and whether the GPU-submission saving is worth more
    /// than that depends on the GPU: a pixel-identical screenshot with the
    /// setting on versus off confirms it changes nothing about what is drawn,
    /// but a discrete GPU with headroom to spare may not see the saving,
    /// while a weaker or integrated one measurably does. Defaulting on is the
    /// bet that the second case is the more common one to default for; no
    /// menu row, since turning it back off is a one-line settings-file edit
    /// for whoever's hardware disagrees. See the frustum-culling entry in
    /// `docs/overview/roadmap.md`.
    #[serde(default = "default_frustum_culling")]
    pub frustum_culling: bool,
    /// Whether the mods' shaders draw. Off, every surface keeps its own material. Applies
    /// live.
    #[serde(default = "default_true")]
    pub mod_shaders: bool,
    /// Whether the track's authored potentially-visible set culls draw calls
    /// before the frustum test sees them.
    ///
    /// **On by default**, for a reason [`Self::frustum_culling`] cannot claim:
    /// the visibility itself is not this project's guess. Every track ships a
    /// 64-bit mask per section saying what is visible from it, authored by the
    /// people who built the circuit, and this reads that rather than deriving
    /// anything. Measured over both discs, a section sees a mean of 7.6 of 64.
    ///
    /// What *is* this project's own is which section a render mesh belongs to -
    /// sections attach to spline control points, not to meshes, and no read of
    /// either binary has recovered the association. `oag_mesh::pvs` therefore
    /// decides it, by intersecting each draw call's bounding sphere with the
    /// authored boxes and keeping every section it reaches.
    ///
    /// So the bar this had to clear before defaulting on was the one frustum
    /// culling cleared: **a screenshot comparison showing it changes nothing
    /// about what is drawn.** Thirty captures - three tracks, several tick
    /// counts, every combination of the two tiers - come out byte-identical to
    /// culling nothing. An earlier and cheaper association rule, placing a draw
    /// call by the single section containing its centre, did **not**: it lost
    /// scenery wider than a section, which is recorded in `oag_mesh::pvs` so
    /// the cheaper rule is not reintroduced as an optimisation.
    ///
    /// **The saving is modest and track-dependent.** Measured across all 40
    /// PSP track files, the first tier removes 22% to 66% of the frustum test's
    /// input - about half on a median track - and in the worst *section* of
    /// nearly every track it removes nothing. The limit is this renderer's own
    /// batching, a `DrawCall` being one material run spanning 6 to 14 sections,
    /// not the authored data. See
    /// `docs/architecture/adr/0011-authored-pvs-before-frustum-culling.md`.
    #[serde(default = "default_pvs_culling")]
    pub pvs_culling: bool,
    /// How much crossing a speed pad widens the field of view for a moment.
    ///
    /// **[`oag_display::display::BoostFovKick::DEFAULT`] by default, and an authored
    /// effect rather than a recovered one.** The force it rides on *is*
    /// recovered; this exists so the player can feel it, and it is not being
    /// fitted to the original. It is a magnitude rather than a constant
    /// precisely because it is invented - somebody comparing against a capture
    /// of the original wants [`oag_display::display::BoostFovKick::OFF`], and
    /// somebody who finds the default too subtle wants a stronger tier.
    ///
    /// The original's own field of view is *not* static: it carries
    /// `authored + 0.075 * dot(fwd, vel)`, additive degrees driven by **forward
    /// speed** - not the "shake" this comment used to call it, which was a
    /// separate `Hud_Update` term the two measurements had been conflating.
    /// That widen is recovered and **ported**, as `oag_raceplay::SPEED_FOV_GAIN_DEG`.
    ///
    /// This setting is the other thing: a boost-gated tangent multiplier that is
    /// ours by choice, composed on top. [`oag_display::display::BoostFovKick::OFF`] is
    /// still the setting for a comparison against the original, because it takes
    /// *our* effect out while leaving the recovered one in.
    #[serde(default = "default_boost_fov_kick")]
    pub boost_fov_kick: oag_display::display::BoostFovKick,

    /// Draw HD/Fury's zoom-streak ring on a boost, on a title that has none of its own
    /// (Pulse and Pure; `oag_title::RaceDefaults::borrows_zoom_ring`). **Off by
    /// default**, and ignored on every other title.
    ///
    /// **An enhancement of this project's, not the original's:** neither Pulse nor
    /// Pure draws anything of the kind, so on is a divergence a player opts into.
    /// The ring and its pulse are HD's own numbers, **chosen, not measured** on
    /// these titles - see `oag_raceplay::zoom`. Baked into the race at load, so a
    /// change applies from the next race.
    #[serde(default)]
    pub boost_zoom: bool,

    /// Lay HD's wingtip contrails after a speed pad on a title whose original has none: Pulse and
    /// Pure. **Off by default**, and ignored on Wipeout HD, 2048 and Omega, which carry them.
    ///
    /// **An enhancement of this project's, not the original's.** The config and the ribbon's
    /// texture are read off another source that carries them (HD's, else 2048's or Omega's), and
    /// nothing is drawn, with the loader report saying why, when this machine has none; the
    /// craft's wing-tip collision locators stand in for the `wingtip` ones it does not author.
    /// Baked into the race at load, so a change applies from the next race. See
    /// `oag_raceplay::WingtipContrails`.
    #[serde(default)]
    pub wingtip_contrails: bool,

    /// Draw our own HD/Fury-style shield in place of the disc's, on Pulse and Pure. **Off by
    /// default**, and the row is dropped on Wipeout HD, 2048 and Omega, which draw their own.
    ///
    /// **An enhancement of this project's, not the original's.** The shell is procedural, built off
    /// the craft's own hull, and reads nothing from any other disc. Baked into the race at load, so
    /// a change applies from the next race. See `oag_raceplay::Options::own_shield` and
    /// `docs/rendering/own-shield.md`.
    #[serde(default)]
    pub own_shield: bool,

    /// Draw Wipeout HD's Quake on Pulse and Pure: the road lifts and the cameras and hull
    /// ride it. **Ours, off by default, and drawn only**: the race is the title's own either
    /// way. Read when a race loads. See `oag_raceplay::Options::quake_fx`.
    #[serde(default)]
    pub quake_fx: bool,

    /// How the circuit's advert boards are redrawn: `off` (drawn once and kept), `half-res`,
    /// `half-rate` or `on` (the default). Each board is a render pass a frame, which a phone's
    /// GPU feels (`docs/rendering/advert-cards.md`). The start gantry is never reduced. Read
    /// when a race loads.
    #[serde(default)]
    pub advert_cards: oag_display::display::AdvertCards,

    /// Let the CPU governor turn this project's own CPU-heavy extras down at runtime while the
    /// frame thread is over its frame budget and the GPU is not (`oag_present::governor`).
    /// It overrides in memory only: this value and every render-profile value are never
    /// rewritten by it, and a capture never runs it. See `docs/rendering/cpu-governor.md`.
    #[serde(default = "default_cpu_governor")]
    pub cpu_governor: bool,

    /// Which of the original's three in-race camera perspectives to fly with.
    ///
    /// **The one setting on this page a race also writes.** SELECT cycles the
    /// view mid-race exactly as the original's does, and the handler saves the
    /// new value straight back here, so a player who found their preferred view
    /// with the button keeps it next launch without ever opening a menu. That is
    /// the original's own behaviour: it sets its profile's dirty flag on every
    /// cycle - see `docs/ghidra/functions/psp-pulse-usa/camera.md`.
    ///
    /// The order the button cycles is recovered at confidence 88, and a fresh
    /// install starts on the nearer chase view because a fresh profile of the
    /// original does - see [`oag_display::display::CameraView::default`].
    #[serde(default = "default_camera_view")]
    pub camera_view: oag_display::display::CameraView,
    /// Whose far chase rig is flown, on the titles that offer the choice
    /// (`oag_title::Looks::sinking_chase_camera`).
    #[serde(default)]
    pub chase_camera: oag_display::display::ChaseCamera,
}

/// See [`Graphics::boost_fov_kick`]: **[`oag_display::display::BoostFovKick::DEFAULT`]**,
/// so the boost is felt. Off is for comparing against a capture of the
/// original, which does not have *this* effect.
fn default_boost_fov_kick() -> oag_display::display::BoostFovKick {
    oag_display::display::BoostFovKick::DEFAULT
}

/// See [`Graphics::camera_view`]: the nearer chase view, which is what a fresh
/// profile of the original starts on (measured) - see
/// [`oag_display::display::CameraView`].
fn default_camera_view() -> oag_display::display::CameraView {
    oag_display::display::CameraView::default()
}

impl Default for Graphics {
    fn default() -> Self {
        Self {
            renderer: oag_display::display::Renderer::default(),
            anisotropy: Anisotropy::default(),
            fov: oag_display::display::Fov::default(),
            perf_overlay: oag_present::perf::Overlay::default(),
            hud_scale: oag_display::display::HudScale::default(),
            hud_safe_area: None,
            hud_span: oag_hud::anchor::Span::default(),
            texture_compression: oag_display::display::TextureCompression::default(),
            frustum_culling: default_frustum_culling(),
            mod_shaders: true,
            pvs_culling: default_pvs_culling(),
            boost_fov_kick: default_boost_fov_kick(),
            boost_zoom: false,
            wingtip_contrails: false,
            own_shield: false,
            quake_fx: false,
            advert_cards: oag_display::display::AdvertCards::default(),
            cpu_governor: default_cpu_governor(),
            camera_view: default_camera_view(),
            chase_camera: Default::default(),
        }
    }
}

/// Where the settings file lives: `<config dir>/oag/settings.toml`.
///
/// `None` on a platform `dirs` cannot place a config directory on, in which
/// case [`load`] falls back to defaults with nothing to persist them to.
pub fn path() -> Option<PathBuf> {
    crate::profile::config_dir().map(|dir| dir.join("oag").join("settings.toml"))
}

const HEADER: &str = "\
# OpenAntiGrav settings.
#
# Rewritten on every run with every recognised key present, so this file is
# always a complete reference for what can go in it. A value you set is kept;
# a key that's missing (an older version, a fresh install, a typo'd table
# name) is added back with its default. Comments other than this header are
# not preserved across a rewrite.

";

/// The schema kind this file is written as (`schemas/v1/settings.tosd`).
pub const SCHEMA_KIND: &str = "settings";

/// The file as it is written: [`HEADER`], the schema declaration, then the settings.
///
/// The declaration is the one-line form, which parses to the `[toml-schema]` table and,
/// being a top-level key, is not swallowed by the tables that follow.
///
/// # Errors
///
/// If the settings do not serialise.
pub fn render(settings: &Settings) -> Result<String> {
    Ok(format!(
        "{HEADER}{}\n\n{}",
        oag_schema::inline(SCHEMA_KIND, 1),
        toml::to_string_pretty(settings).context("serialising settings")?
    ))
}

/// Warns when a file's `[toml-schema]` table names another kind or major. A file without one
/// is an older write and loads; the next rewrite adds it.
fn check_header(path: &std::path::Path, table: &toml::Table) {
    let Some(value) = table.get(oag_schema::TABLE) else {
        return;
    };
    let checked = value
        .clone()
        .try_into::<oag_schema::Header>()
        .map_err(|e| e.to_string())
        .and_then(|header| {
            oag_schema::check(Some(&header), SCHEMA_KIND, 1).map_err(|e| e.to_string())
        });
    if let Err(e) = checked {
        warn!(
            "{}: {e}; reading it as a settings file anyway",
            path.display()
        );
    }
}

/// The keys that used to live in `[graphics]` and now live in `[display]`.
///
/// Kept as a list rather than folded into [`migrate`] so the one thing a reader
/// needs from that function - *which* keys moved - is a line they can read.
const MOVED_TO_DISPLAY: [&str; 5] = [
    "window_mode",
    "window_size",
    "aspect",
    "vsync",
    "frame_limit",
];

/// Moves any of [`MOVED_TO_DISPLAY`] a file still holds in `[graphics]` over to
/// `[display]`.
///
/// Every one of these was a `[graphics]` key before the split, and serde
/// ignores a table field it does not know: without this, a player who had set
/// borderless and 120 Hz would open the game windowed at 240 with no message
/// and nothing wrong in the file. The next [`save`] writes the file back in the
/// new shape, so this runs once per install in practice.
///
/// **`[display]` wins where both have a key.** That is the case where the file
/// has already been migrated and something - a hand edit, a copy from an older
/// machine - put the old key back; the new spelling is the one the player last
/// saw on the menu.
///
/// Anything not on that list is left alone, so a `[graphics]` that still has
/// `anisotropy` or `fov` is not touched: those never moved out of
/// `[graphics]` at all. `render_scale` and its render-profile siblings did
/// move, but to `[render_profiles.<title>]` rather than `[display]` - see
/// [`migrate_render_profiles`], a separate function because it moves keys to
/// a table per title rather than to one fixed table.
fn migrate(table: &mut toml::Table) {
    // Checked *before* anything is taken out of `[graphics]`, so a file this
    // gives up on is left exactly as it was rather than half-moved. A
    // `display` that is not a table is given up on rather than replaced:
    // deserialising is about to report it with the key name, which is more use
    // than a silent overwrite.
    if table.get("display").is_some_and(|value| !value.is_table()) {
        return;
    }
    let Some(graphics) = table
        .get_mut("graphics")
        .and_then(toml::Value::as_table_mut)
    else {
        return;
    };
    let moved: Vec<(String, toml::Value)> = MOVED_TO_DISPLAY
        .iter()
        .filter_map(|key| {
            graphics
                .remove(*key)
                .map(|value| ((*key).to_string(), value))
        })
        .collect();
    if moved.is_empty() {
        return;
    }
    let display = table
        .entry("display")
        .or_insert_with(|| toml::Value::Table(toml::Table::new()))
        .as_table_mut()
        .expect("checked on the way in, and only ever inserted as a table");
    for (key, value) in moved {
        display.entry(key).or_insert(value);
    }
}

/// The settings a first run starts from: every default, a render profile row per known
/// `(title, platform)`, and the web build's first-run choices.
///
/// What [`load`] writes to a missing file, and so what a row's reset goes back to
/// ([`default_seeds`]): one definition of "the default", never a second table.
#[must_use]
pub fn fresh() -> Settings {
    #[allow(unused_mut)]
    let mut settings = Settings::default();
    ensure_known_titles(&mut settings);
    #[cfg(target_arch = "wasm32")]
    web::first_run(&mut settings);
    settings
}

/// What every menu row reads on a fresh install, for the open source: [`menu_seeds`] over
/// [`fresh`]. The values a row's reset puts back.
#[must_use]
pub fn default_seeds(
    title: &oag_title::Title,
    platform: oag_disc::Platform,
) -> Vec<(&'static str, oag_ui::menu::Value)> {
    let settings = fresh();
    menu_seeds(&settings, settings.graphics.anisotropy, title, platform)
}

/// What Wipeout 2048's settings panels hold on a fresh install, read off [`fresh`] and put in
/// the panels' own terms (list indices, percentages). The inverse of the mapping
/// `app/session/frame.rs` applies when a panel moves.
#[must_use]
pub fn option_defaults() -> oag_ui::frontend::OptionDefaults {
    use oag_display::display::CameraView;
    use oag_physics::pilot_assist::Level;
    let settings = fresh();
    oag_ui::frontend::OptionDefaults {
        camera: match settings.graphics.camera_view {
            CameraView::Close => 0,
            CameraView::Far => 1,
            CameraView::Internal => 2,
        },
        pilot: match settings.controls.pilot_assist {
            Level::Off => 0,
            Level::Normal => 1,
            Level::Extreme => 2,
        },
        music: settings.audio.music_volume.percent(),
        sfx: settings.audio.sfx_volume.percent(),
        music_random: settings.audio.music_order == oag_sound::MusicOrder::Random,
    }
}

/// Tells `model` what a fresh install holds on every row and what to call the reset hint,
/// which is all its reset button needs ([`oag_ui::menu::Menu::set_default`]). Both the live
/// menus and `--menu-page` call it after seeding.
pub fn supply_reset(
    model: &mut oag_ui::menu::Menu,
    title: &oag_title::Title,
    platform: oag_disc::Platform,
    strings: &oag_ui::language::StringTable,
) {
    for (key, value) in default_seeds(title, platform) {
        model.set_default(key, value);
    }
    model.set_reset_glyph(
        title
            .prompts
            .glyphs
            .iter()
            .find(|(_, prompt)| *prompt == oag_title::prompts::Prompt::Square)
            .map(|&(stand_in, _)| stand_in),
    );
    model.set_reset_label(strings.get_or_fallback("OAG_MENU_RESET_TO_DEFAULT", "RESET TO DEFAULT"));
    let (id, english) = crate::mods::words::TOGGLE;
    model.set_item_toggle_label(strings.get_or_fallback(id, english));
    crate::campaign::custom::editor_on_square(model, title, strings);
}

/// Loads settings from [`path`], creating the file - or filling in whatever
/// keys it is missing - with defaults.
///
/// Value that fail to parse (an unknown spelling, a wrong type) fall back to
/// their default and are logged as a warning.
///
/// A file or directory the process may not read or write (an Android
/// reinstall can restore the app's files under another owner) is not a reason
/// to refuse to boot: it logs a warning and runs on defaults, writing nothing.
pub fn load() -> Result<Settings> {
    let Some(path) = path() else {
        return Ok(Settings::default());
    };
    load_from(&path)
}

fn load_from(path: &std::path::Path) -> Result<Settings> {
    let on_disk = match crate::profile::read_to_string(path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            warn!(
                "could not read {}: {e}; running on default settings, nothing is written back",
                path.display()
            );
            return Ok(Settings::default());
        }
    };

    let mut keep_file = false;
    let mut settings: Settings = match &on_disk {
        Some(text) => {
            let mut table: toml::Table = match text.parse() {
                Ok(table) => table,
                Err(e) => {
                    warn!(
                        "could not parse {}: {e}; running on default settings, nothing is written back",
                        path.display()
                    );
                    return Ok(Settings::default());
                }
            };

            check_header(path, &table);
            migrate(&mut table);
            migrate_music_profiles(&mut table);
            migrate_quake_fx(&mut table);
            migrate_render_profiles(&mut table);
            // After it, not before - see `migrate_reconstruction_keys`.
            migrate_reconstruction_keys(&mut table);
            // Last: splits whatever `[render_profiles.<title>]` migrate_render_profiles
            // just populated (or an older file already had) into one row per
            // platform - see `migrate_platform_split`'s own doc for why it runs
            // after the reconstruction fold rather than before.
            migrate_platform_split(&mut table);
            // After the split, so the keys it looks up are the final ones.
            seed_shadow_defaults(&mut table);
            seed_render_scale_chosen(&mut table);

            match table.clone().try_into() {
                Ok(settings) => settings,
                Err(e) => {
                    warn!("{} does not parse as a whole: {e}", path.display());
                    let rescued = rescue::rescue(&table);
                    for line in &rescued.rejected {
                        warn!(
                            "settings: ignoring {line}; using the default, nothing is written back"
                        );
                    }
                    keep_file = true;
                    rescued.settings
                }
            }
        }
        None => fresh(),
    };
    ensure_known_titles(&mut settings);
    // A hand-edited name cannot hold what a title's font cannot draw.
    settings.player = settings.player.cleaned();

    let canonical = render(&settings)?;
    if !keep_file && on_disk.as_deref() != Some(canonical.as_str()) {
        let written = path
            .parent()
            .map_or(Ok(()), crate::profile::create_dir_all)
            .and_then(|()| crate::profile::write(path, &canonical));
        if let Err(e) = written {
            warn!(
                "could not write {}: {e}; running on the settings read, nothing persists",
                path.display()
            );
        }
    }

    Ok(settings)
}

/// What every menu row that edits a setting should currently read.
///
/// One list, used by the live menus and by `--menu-page`'s debugging view, so
/// the picture the flag draws is the picture a player would see rather than
/// whatever each row's list happened to start on. Keeping it here rather than in
/// `menu.rs` is the same seam as everywhere else: the menus never read settings,
/// and this is the settings side handing them over.
///
/// `anisotropy` is passed rather than read off `settings` because the command
/// line can override it for one run, and the menus should show what is in
/// effect.
///
/// `title` and `platform` name whose [`RenderProfile`] the five
/// `graphics.*` rows below that moved into `render_profiles` should read -
/// see [`profile_key`]. Passed rather than looked up here because a caller
/// (the live menus) already has the open source's title and platform in
/// hand - there is exactly one source open at a time, so there is nothing
/// for the menus to choose between.
#[must_use]
pub fn menu_seeds(
    settings: &Settings,
    anisotropy: Anisotropy,
    title: &oag_title::Title,
    platform: oag_disc::Platform,
) -> Vec<(&'static str, oag_ui::menu::Value)> {
    let text = |value: &str| oag_ui::menu::Value::Text(value.to_string());
    let profile = settings
        .render_profiles
        .get(&profile_key(title, platform))
        .cloned()
        .unwrap_or_default();
    let mut out = vec![
        (
            "display.monitor",
            text(&settings.display.monitor.to_string()),
        ),
        (
            "display.window_mode",
            text(&settings.display.window_mode.to_string()),
        ),
        (
            "display.window_size",
            text(&settings.display.window_size.to_string()),
        ),
        (
            "display.fullscreen_resolution",
            text(&settings.display.fullscreen_resolution.to_string()),
        ),
        ("controls.scheme", text(&settings.controls.scheme)),
        ("controls.triggers", text(&settings.controls.triggers)),
        ("controls.rumble", text(&settings.controls.rumble)),
        (
            "controls.menu_back",
            text(settings.controls.menu_back_value().name()),
        ),
        (
            "controls.touch_go_zones",
            text(if settings.controls.touch_go_zones {
                "on"
            } else {
                "off"
            }),
        ),
        (
            "controls.pilot_assist",
            text(settings.controls.pilot_assist.name()),
        ),
        (
            "controls.touch_scheme",
            text(&settings.controls.touch_scheme),
        ),
        (
            "controls.touch_opacity",
            text(&settings.controls.touch_opacity.to_string()),
        ),
        (
            "controls.trigger_sensitivity",
            text(&settings.controls.trigger_sensitivity.to_string()),
        ),
        ("display.aspect", text(&settings.display.aspect.to_string())),
        ("display.vsync", text(&settings.display.vsync.to_string())),
        (
            "display.pause_on_focus_loss",
            text(if settings.display.pause_on_focus_loss {
                "on"
            } else {
                "off"
            }),
        ),
        (
            "display.second_screen",
            text(if settings.display.second_screen {
                "on"
            } else {
                "off"
            }),
        ),
        (
            "display.frame_limit",
            text(&settings.display.frame_limit.to_string()),
        ),
        (
            "display.brightness",
            text(&settings.display.brightness.to_string()),
        ),
        ("display.gamma", text(&settings.display.gamma.to_string())),
        (
            "graphics.renderer",
            text(&settings.graphics.renderer.to_string()),
        ),
        (
            "graphics.render_scale",
            text(&profile.render_scale.to_string()),
        ),
        ("graphics.target_fps", text(&profile.target_fps.to_string())),
        (
            "graphics.minimum_resolution",
            text(&profile.minimum_resolution.to_string()),
        ),
        (
            "graphics.reconstruction",
            text(&profile.reconstruction.to_string()),
        ),
        (
            "graphics.upscale_sharpness",
            text(&profile.upscale_sharpness.to_string()),
        ),
        ("graphics.msaa", text(&profile.msaa_here().to_string())),
        (
            "graphics.motion_blur",
            text(&profile.motion_blur.to_string()),
        ),
        (
            "graphics.motion_blur_resolution",
            text(&profile.motion_blur_resolution.to_string()),
        ),
        ("graphics.shadows", text(&profile.shadows.to_string())),
        (
            "graphics.shadow_resolution",
            text(&profile.shadow_resolution.to_string()),
        ),
        (
            "graphics.scene_precision",
            text(&profile.scene_precision.to_string()),
        ),
        (
            "graphics.circuit_lighting",
            text(&profile.circuit_lighting.to_string()),
        ),
        ("graphics.water", text(&profile.water.to_string())),
        (
            "graphics.reflection_resolution",
            text(&profile.reflection_resolution.to_string()),
        ),
        ("graphics.bloom", text(&profile.bloom.to_string())),
        (
            "graphics.glow_offset",
            text(&profile.glow_offset.to_string()),
        ),
        (
            "graphics.model_detail",
            text(&profile.model_detail.to_string()),
        ),
        (
            "graphics.texture_detail",
            text(&profile.texture_detail.to_string()),
        ),
        ("graphics.screen_filter", text(&profile.screen_filter)),
        (
            "graphics.screen_filter_strength",
            text(&profile.screen_filter_strength.to_string()),
        ),
        ("graphics.anisotropy", text(&anisotropy.to_string())),
        ("graphics.fov", text(&settings.graphics.fov.to_string())),
        (
            "graphics.texture_compression",
            text(&settings.graphics.texture_compression.to_string()),
        ),
        (
            "graphics.advert_cards",
            text(&settings.graphics.advert_cards.to_string()),
        ),
        (
            "graphics.perf_overlay",
            text(&settings.graphics.perf_overlay.to_string()),
        ),
        (
            "graphics.boost_fov_kick",
            text(&settings.graphics.boost_fov_kick.to_string()),
        ),
        (
            "graphics.boost_zoom",
            text(if settings.graphics.boost_zoom {
                "on"
            } else {
                "off"
            }),
        ),
        (
            "graphics.wingtip_contrails",
            text(if settings.graphics.wingtip_contrails {
                "on"
            } else {
                "off"
            }),
        ),
        (
            "graphics.own_shield",
            text(if settings.graphics.own_shield {
                "on"
            } else {
                "off"
            }),
        ),
        (
            "graphics.quake_fx",
            text(if settings.graphics.quake_fx {
                "on"
            } else {
                "off"
            }),
        ),
        (
            "graphics.cpu_governor",
            text(if settings.graphics.cpu_governor {
                "on"
            } else {
                "off"
            }),
        ),
        (
            "graphics.camera_view",
            text(&settings.graphics.camera_view.to_string()),
        ),
        (
            "graphics.chase_camera",
            text(&settings.graphics.chase_camera.to_string()),
        ),
        (
            "audio.music_volume",
            text(&settings.audio.music_volume.to_string()),
        ),
        (
            "audio.music_order",
            text(&settings.audio.music_order.to_string()),
        ),
        // The second of the original's two volumes, and it must be seeded:
        // an unseeded `choice` opens on its list's *first* option, so SFX VOLUME read `0`
        // whatever the file said, and the first press moved a player at 100
        // straight to 25. `every_settings_row_is_one_the_game_seeds` only swept
        // the `display` and `graphics` pages, which is why nothing caught it;
        // it sweeps every page now.
        (
            "audio.sfx_volume",
            text(&settings.audio.sfx_volume.to_string()),
        ),
        (
            "audio.speech_volume",
            text(&settings.audio.speech_volume.to_string()),
        ),
        (
            "audio.master_volume",
            text(&settings.audio.master_volume.to_string()),
        ),
        (
            "audio.music_source",
            text(&settings.music_source(Some(title)).to_string()),
        ),
        (
            "audio.spatial_audio",
            text(&settings.audio.spatial_audio.to_string()),
        ),
        (
            "display.front_end_style",
            text(&settings.display.front_end_style),
        ),
        ("display.hud_style", text(&settings.display.hud_style)),
        (
            "display.opponent_paint",
            text(settings.display.opponent_paint.name()),
        ),
        ("race.mode", text(&settings.race.mode)),
        ("race.class", text(&settings.race.class)),
        ("race.team", text(settings.race.team_on(title.race))),
        ("race.track", text(&settings.race.track)),
        ("race.variant", text(&settings.race.variant)),
        ("race.kill_target", text(&settings.race.kill_target)),
        ("race.score_target", text(&settings.race.score_target)),
        ("race.zone_target", text(&settings.race.zone_target)),
        (
            "race.eliminator_rules",
            text(&settings.race.eliminator_rules),
        ),
        ("race.weapons", text(&settings.race.weapons)),
        (
            "race.tournament_races",
            text(&settings.race.tournament_races),
        ),
        ("ai.difficulty", text(&settings.ai.difficulty)),
        ("ai.driver", text(&settings.ai.driver)),
        ("ai.prototypes", text(&settings.ai.prototypes)),
    ];
    out.extend(settings.stereo.seeds());
    // Offered only where the ribbon is the PSP preset; elsewhere the row is
    // dropped (`Definition::drop_unavailable_trail_order`, `drop_unavailable_trail_length`)
    // and nothing seeds it.
    if title.exhaust.is_psp_preset() {
        out.push((
            "graphics.trail_order",
            text(&profile.trail_order.to_string()),
        ));
        out.push((
            "graphics.scenery_sort",
            text(&profile.scenery_sort.to_string()),
        ));
        out.push((
            "graphics.trail_length",
            text(&profile.trail_length.to_string()),
        ));
    }
    // Offered only where the weather is played; elsewhere the row is dropped
    // (`Definition::drop_unavailable_weather`) and nothing seeds it.
    if title.weather.is_played() {
        out.push(("graphics.weather", text(&profile.weather.to_string())));
    }
    out.push((
        "graphics.mod_shaders",
        text(if settings.graphics.mod_shaders {
            "on"
        } else {
            "off"
        }),
    ));
    out.extend(hud_rows::seeds(&settings.graphics, title));
    // Every title offers `default` and `concave`, only Pulse `flat` and `off`
    // (`Definition::drop_unavailable_dynamic_hud`); a saved value the row does not hold shows as
    // `default`, which is what it draws there.
    let dynamic_hud = settings.display.dynamic_hud;
    let offered = title.hud_art.dynamic_hud.is_some()
        || matches!(
            dynamic_hud,
            oag_display::display::DynamicHud::Default | oag_display::display::DynamicHud::Concave
        );
    let shown = if offered {
        dynamic_hud
    } else {
        oag_display::display::DynamicHud::Default
    };
    out.push(("display.dynamic_hud", text(&shown.to_string())));
    // Offered only where the title's options list them; elsewhere the rows are dropped
    // (`Definition::drop_unavailable_game_options`) and nothing seeds them.
    let on_off = |on: bool| text(if on { "on" } else { "off" });
    if title.race.game_options.ship_visible {
        out.push((
            "display.ghost_ship_visible",
            on_off(settings.display.ghost_ship_visible),
        ));
    }
    if title.race.game_options.auto_load {
        out.push((
            "display.auto_load_ghost",
            on_off(settings.display.auto_load_ghost),
        ));
    }
    if title.race.game_options.multiplayer_tags {
        out.push((
            "display.multiplayer_tags",
            on_off(settings.display.multiplayer_tags),
        ));
    }
    if title.race.look_back_hides_hud.value {
        out.push((
            "display.rear_markers",
            on_off(settings.display.rear_markers),
        ));
    }
    // The web's own row; a desktop file has no such key (see `web::not_on_the_web`).
    if cfg!(target_arch = "wasm32") {
        out.push(("display.canvas_size", text(&settings.display.canvas_size)));
    }
    if let Some(language) = &settings.language {
        out.push(("language", text(language)));
    }
    out
}

/// Writes `settings` back to [`path`], creating the directory if it is missing.
///
/// Called when a menu changes something, so a setting survives the run it was
/// changed in. Silently does nothing on a platform with no config directory,
/// which is the same thing [`load`] does there and for the same reason: there
/// is nowhere to put it, and that is not the player's problem to be told about
/// on every keypress.
///
/// # Errors
///
/// Propagates a directory that cannot be created and a file that cannot be
/// written.
pub fn save(settings: &Settings) -> Result<()> {
    background::finish_background_saves();
    background::write(settings)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod bloom_tests;
#[cfg(test)]
mod reflection_resolution_tests;
#[cfg(test)]
mod shadow_resolution_tests;
#[cfg(test)]
mod texture_compression_tests;
#[cfg(test)]
mod water_tests;

#[cfg(test)]
mod ghost_tests;

#[cfg(test)]
mod mods_tests;

#[cfg(test)]
mod trail_length_tests;

#[cfg(test)]
mod menu_back_tests;

#[cfg(test)]
mod photo_profile_tests;

#[cfg(test)]
mod seed_key_tests;
