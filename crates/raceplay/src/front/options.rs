//! The OPTIONS rows a port's menu serves, kept in its `settings.toml` under the desktop's
//! `[audio]` and `[controls]` keys, and applied to every race it starts.

use oag_display::display::{BoostFovKick, CameraView, ChaseCamera, DynamicHud, Fov};
use oag_gameplay::ControlScheme;
use oag_gameplay::triggers::TriggerMode;
use oag_physics::pilot_assist::Level;
use oag_title::prompts::{MenuBack, MenuButtons, Prompt};
use oag_ui::menu::{Menu, Value};
use serde::{Deserialize, Serialize};

use crate::RaceSim;

/// The loudest a volume row offers.
const FULL: u32 = 100;

/// The `[audio]`, `[controls]` and `[graphics]` sections, and the desktop's top-level
/// `language` key.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Options {
    #[serde(default)]
    pub audio: Volumes,
    #[serde(default)]
    pub controls: Pilot,
    /// The LANGUAGE row's pick, by the plugin's English name; `None` until the row is
    /// changed, and the source's own default language is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default)]
    pub graphics: Graphics,
    #[serde(default)]
    pub display: Display,
}

/// The HUD page's rows that are kept under `[display]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Display {
    /// The HUD STYLE row, the title's skin name or `OFF`; `None` until the row is changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hud_style: Option<String>,
    /// The REAR MARKERS row, on until it is changed.
    #[serde(default = "on")]
    pub rear_markers: bool,
    /// The DYNAMIC HUD row.
    #[serde(default)]
    pub dynamic_hud: DynamicHud,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            hud_style: None,
            rear_markers: on(),
            dynamic_hud: DynamicHud::default(),
        }
    }
}

fn on() -> bool {
    true
}

/// The graphics rows a console has a choice on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graphics {
    #[serde(default)]
    pub camera_view: CameraView,
    /// The SCREEN SIZE row's percent; `None` until the row is changed, and the title's own
    /// default is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hud_safe_area: Option<u8>,
    #[serde(default)]
    pub chase_camera: ChaseCamera,
    #[serde(default)]
    pub fov: Fov,
    #[serde(default)]
    pub boost_fov_kick: BoostFovKick,
}

/// The AUDIO page's rows, the volumes in percent. No master volume: a console has its own
/// control, so the master stays at full, whatever an older file holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Volumes {
    #[serde(default = "full")]
    pub music_volume: u32,
    #[serde(default = "full")]
    pub sfx_volume: u32,
    /// The ANNOUNCER VOLUME row.
    #[serde(default = "full")]
    pub speech_volume: u32,
    /// The MUSIC ORDER row, as `oag_sound::MusicOrder` spells it.
    #[serde(default = "music_order")]
    pub music_order: String,
}

impl Default for Volumes {
    fn default() -> Self {
        Self {
            music_volume: FULL,
            sfx_volume: FULL,
            speech_volume: FULL,
            music_order: music_order(),
        }
    }
}

/// The SIDESHIFT and PILOT ASSIST rows, as the desktop spells them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pilot {
    #[serde(default = "scheme")]
    pub scheme: String,
    #[serde(default = "pilot_assist")]
    pub pilot_assist: String,
    /// The TRIGGERS row, as `oag_gameplay::triggers::TriggerMode` spells it.
    #[serde(default = "triggers")]
    pub triggers: String,
    /// The MENU BACK row, as `oag_title::prompts::MenuBack` spells it.
    #[serde(default = "menu_back")]
    pub menu_back: String,
}

impl Default for Pilot {
    fn default() -> Self {
        Self {
            scheme: scheme(),
            pilot_assist: pilot_assist(),
            triggers: triggers(),
            menu_back: menu_back(),
        }
    }
}

fn full() -> u32 {
    FULL
}

fn music_order() -> String {
    "sequential".into()
}

fn scheme() -> String {
    ControlScheme::default().name().into()
}

fn menu_back() -> String {
    MenuBack::default().name().into()
}

fn triggers() -> String {
    TriggerMode::default().name().into()
}

fn pilot_assist() -> String {
    Level::default().name().into()
}

impl Options {
    /// Puts what is kept on the rows that show it, in a menu of `title`.
    pub fn seed(&self, menu: &mut Menu, title: &oag_title::Title) {
        for (setting, value) in [
            ("audio.music_volume", self.audio.music_volume.to_string()),
            ("audio.music_order", self.audio.music_order.clone()),
            ("audio.sfx_volume", self.audio.sfx_volume.to_string()),
            ("audio.speech_volume", self.audio.speech_volume.to_string()),
            ("controls.scheme", self.controls.scheme.clone()),
            ("controls.pilot_assist", self.controls.pilot_assist.clone()),
            ("controls.triggers", self.controls.triggers.clone()),
            (
                "graphics.chase_camera",
                self.graphics.chase_camera.name().into(),
            ),
            ("graphics.fov", self.graphics.fov.to_string()),
            (
                "graphics.boost_fov_kick",
                self.graphics.boost_fov_kick.to_string(),
            ),
            ("controls.menu_back", self.controls.menu_back.clone()),
            (
                "graphics.camera_view",
                self.graphics.camera_view.to_string(),
            ),
            (
                "graphics.hud_safe_area",
                title
                    .hud_art
                    .safe_area_percent(self.graphics.hud_safe_area)
                    .to_string(),
            ),
            (
                "display.rear_markers",
                if self.display.rear_markers {
                    "on"
                } else {
                    "off"
                }
                .into(),
            ),
            ("display.dynamic_hud", self.display.dynamic_hud.to_string()),
        ] {
            menu.seed(setting, &Value::Text(value));
        }
        if let Some(style) = &self.display.hud_style {
            menu.seed("display.hud_style", &Value::Text(style.clone()));
        }
        if let Some(language) = &self.language {
            menu.seed("language", &Value::Text(language.clone()));
        }
    }

    /// Takes a changed row; `false` for a setting that is not one of these.
    pub fn change(&mut self, setting: &str, value: &str) -> bool {
        match setting {
            "audio.music_volume" => set_volume(&mut self.audio.music_volume, value),
            "audio.music_order" => self.audio.music_order = value.into(),
            "audio.sfx_volume" => set_volume(&mut self.audio.sfx_volume, value),
            "audio.speech_volume" => set_volume(&mut self.audio.speech_volume, value),
            "controls.scheme" => self.controls.scheme = value.into(),
            "controls.pilot_assist" => self.controls.pilot_assist = value.into(),
            "controls.triggers" => self.controls.triggers = value.into(),
            "controls.menu_back" => self.controls.menu_back = value.into(),
            "language" => self.language = Some(value.into()),
            "display.hud_style" => self.display.hud_style = Some(value.into()),
            "display.rear_markers" => match value {
                "on" => self.display.rear_markers = true,
                "off" => self.display.rear_markers = false,
                _ => {}
            },
            "display.dynamic_hud" => {
                if let Ok(choice) = value.parse() {
                    self.display.dynamic_hud = choice;
                }
            }
            "graphics.hud_safe_area" => {
                if let Ok(percent) = value.parse() {
                    self.graphics.hud_safe_area = Some(percent);
                }
            }
            "graphics.chase_camera" => {
                if let Ok(camera) = value.parse() {
                    self.graphics.chase_camera = camera;
                }
            }
            "graphics.fov" => {
                if let Ok(fov) = value.parse() {
                    self.graphics.fov = fov;
                }
            }
            "graphics.boost_fov_kick" => {
                if let Ok(kick) = value.parse() {
                    self.graphics.boost_fov_kick = kick;
                }
            }
            "graphics.camera_view" => {
                if let Ok(view) = value.parse() {
                    self.graphics.camera_view = view;
                }
            }
            _ => return false,
        }
        true
    }

    /// What the triggers do; a word that names no mapping leaves the default.
    #[must_use]
    pub fn trigger_mode(&self) -> TriggerMode {
        TriggerMode::from_name(&self.controls.triggers).unwrap_or_default()
    }

    /// The MENU BACK row's choice; a word that names none leaves the default.
    #[must_use]
    pub fn menu_back(&self) -> MenuBack {
        MenuBack::from_name(&self.controls.menu_back).unwrap_or_default()
    }

    /// Which buttons leave and help on `title`'s `platform`, under the MENU BACK row
    /// (`oag_title::Title::menu_buttons`).
    #[must_use]
    pub fn menu_buttons(
        &self,
        title: &oag_title::Title,
        platform: oag_title::Platform,
    ) -> MenuButtons {
        title.menu_buttons(platform, self.menu_back(), Prompt::Triangle)
    }

    /// Gives the race that is about to start the pilot's choices. A word that names no
    /// scheme or level leaves the default.
    pub fn apply(&self, sim: &mut RaceSim) {
        sim.set_control_scheme(ControlScheme::from_name(&self.controls.scheme).unwrap_or_default());
        sim.set_pilot_assist(Level::from_name(&self.controls.pilot_assist).unwrap_or_default());
    }
}

/// Rows changed and not yet on the card. A save takes long enough to stall the menu, so it is
/// made once, when the page of the changed row is left, and not at every step of a row
/// (`docs/architecture/persistence.md`, "A port's records file").
#[derive(Debug, Default)]
pub struct Unwritten(Option<String>);

impl Unwritten {
    /// A row on `page` changed.
    pub fn changed(&mut self, page: &str) {
        self.0 = Some(page.into());
    }

    /// Whether to write now that `page` is in view: it is not the changed one. Once.
    pub fn left(&mut self, page: &str) -> bool {
        self.0.as_deref().is_some_and(|changed| changed != page) && self.take()
    }

    /// Whether anything is unwritten, as a race starts or the program is left. Once.
    pub fn take(&mut self) -> bool {
        self.0.take().is_some()
    }
}

fn set_volume(kept: &mut u32, value: &str) {
    if let Ok(percent) = value.parse::<u32>() {
        *kept = percent.min(FULL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_file_opens_on_the_desktops_defaults() {
        let options = Options::default();
        assert_eq!(options.audio.music_volume, 100);
        assert_eq!(options.audio.sfx_volume, 100);
        assert_eq!(options.audio.speech_volume, 100);
        assert_eq!(options.audio.music_order, "sequential");
        assert_eq!(options.controls.scheme, "veteran");
        assert_eq!(options.controls.pilot_assist, "off");
        assert_eq!(options.trigger_mode(), TriggerMode::Airbrakes);
        assert_eq!(options.menu_back(), MenuBack::Original);
        assert_eq!(options.graphics.camera_view, CameraView::Close);
    }

    #[test]
    fn a_changed_row_is_kept_and_reads_back() {
        let mut options = Options::default();
        assert!(options.change("audio.sfx_volume", "25"));
        assert!(options.change("audio.music_volume", "999"));
        assert!(options.change("audio.music_order", "random"));
        assert!(!options.change("audio.master_volume", "25"));
        assert!(options.change("audio.speech_volume", "50"));
        assert!(options.change("controls.scheme", "novice"));
        assert!(options.change("controls.pilot_assist", "extreme"));
        assert!(!options.change("race.class", "FLASH"));
        assert!(options.change("language", "German"));
        assert!(options.change("graphics.camera_view", "far"));
        assert!(options.change("graphics.hud_safe_area", "96"));
        assert!(options.change("controls.triggers", "thrust_brake"));
        assert!(options.change("controls.menu_back", "triangle"));
        assert!(options.change("graphics.chase_camera", "original"));
        assert!(options.change("graphics.fov", "125"));
        assert!(options.change("graphics.boost_fov_kick", "0"));
        assert!(options.change("display.hud_style", "OFF"));
        assert!(options.display.rear_markers, "on until changed");
        assert!(options.change("display.rear_markers", "off"));
        let text = toml::to_string(&options).expect("toml");
        let read: Options = toml::from_str(&text).expect("read");
        assert_eq!(read, options);
        assert!(text.contains("[graphics]\ncamera_view = \"far\""), "{text}");
        assert_eq!(read.audio.music_volume, 100);
        assert_eq!(read.audio.sfx_volume, 25);
        assert_eq!(read.audio.speech_volume, 50);
        assert_eq!(read.audio.music_order, "random");
        assert_eq!(read.graphics.hud_safe_area, Some(96));
        assert_eq!(read.trigger_mode(), TriggerMode::ThrustBrake);
        assert_eq!(read.menu_back(), MenuBack::Triangle);
        assert_eq!(read.graphics.chase_camera, ChaseCamera::Original);
        assert_eq!(read.graphics.fov.to_string(), "125");
        assert_eq!(read.graphics.boost_fov_kick, BoostFovKick::OFF);
        assert_eq!(read.display.hud_style.as_deref(), Some("OFF"));
        assert!(!read.display.rear_markers);
        let none: Options = toml::from_str("[display]\nhud_style = \"OFF\"\n").expect("read");
        assert!(
            none.display.rear_markers,
            "a file without the row keeps it on"
        );
    }

    #[test]
    fn menu_back_reads_as_the_titles_psp_disc_authors_it() {
        use oag_title::prompts::Prompt;
        let back = |title, choice: &str| {
            let mut options = Options::default();
            options.change("controls.menu_back", choice);
            let buttons = options.menu_buttons(title, oag_title::Platform::Psp);
            (buttons.back, buttons.glyph_swap)
        };
        let (pulse, pure) = (oag_pulse::TITLE, oag_pure::TITLE);
        assert_eq!(back(pulse, "original"), (Prompt::Circle, false));
        assert_eq!(back(pure, "original"), (Prompt::Triangle, false));
        assert_eq!(back(pulse, "triangle"), (Prompt::Triangle, true));
        assert_eq!(back(pure, "circle"), (Prompt::Circle, true));
    }

    #[test]
    fn a_file_from_a_build_with_no_announcer_row_loads() {
        let read: Options =
            toml::from_str("[audio]\nmaster_volume = 75\nsfx_volume = 50\n").expect("read");
        assert_eq!(read.audio.speech_volume, 100);
    }

    #[test]
    fn a_master_volume_in_an_older_file_is_dropped() {
        let read: Options =
            toml::from_str("[audio]\nmaster_volume = 0\nsfx_volume = 50\n").expect("read");
        assert_eq!(read.audio.sfx_volume, 50);
        assert_eq!(read.audio.music_volume, 100);
        assert!(
            !toml::to_string(&read)
                .expect("toml")
                .contains("master_volume")
        );
    }
}
