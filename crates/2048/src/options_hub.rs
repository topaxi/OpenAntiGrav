//! 2048's OPTIONS as tiles (`Data\Plugins\Frontend\NEWGUI\InGame_PauseOptions.xml`).
//!
//! The disc authors four tiles (CAMERA, AUDIO, CONTROLS, PILOT ASSIST). The other five and the
//! grid's places are **chosen**: this build has settings the original does not.

use oag_title::pause_menu::options_hub::{
    HubSource::{Page, Setting},
    HubStrip, HubTile, OptionsHub,
};

const fn tile(
    word: Option<&'static str>,
    icon: &'static str,
    source: oag_title::pause_menu::options_hub::HubSource,
) -> HubTile {
    HubTile { word, icon, source }
}

/// The hub.
pub const OPTIONS_HUB: &OptionsHub = &OptionsHub {
    definition: r"Data\Plugins\Frontend\NEWGUI\InGame_PauseOptions.xml",
    chrome: "pause_options",
    audio: "pause_OptionsAudio",
    strip: HubStrip {
        setting: "graphics.camera_view",
        choices: &[
            ("close", r"Data\FE\NewImages\Icon_Camera_Near.gtf"),
            ("far", r"Data\FE\NewImages\Icon_Camera_Far.gtf"),
            ("internal", r"Data\FE\NewImages\Icon_Camera_Cockpit.gtf"),
        ],
    },
    summaries: &[("music", "audio.music_pool")],
    hidden: &["quit"],
    listed: &["records", "mods", "licences"],
    loose_word: "FE_EXTRAS",
    dot: r"Data\FE\NewImages\Button_Indicator_Dot.gtf",
    tiles: &[
        tile(
            Some("OPT_CAM"),
            r"Data\FE\NewImages\Icon_Options_Camera.gtf",
            Page("camera"),
        ),
        tile(
            Some("FE_AUDIO"),
            r"Data\FE\NewImages\Icon_Options_Audio.gtf",
            Page("audio"),
        ),
        tile(
            Some("OPT_CTRL"),
            r"Data\FE\NewImages\Icon_Options_Controls.gtf",
            Page("controls"),
        ),
        tile(
            Some("FE_PILOT_ASSIST"),
            r"Data\FE\NewImages\Icon_Options_PilotAssist.gtf",
            Setting("controls.pilot_assist"),
        ),
        tile(
            None,
            r"Data\FE\NewImages\Icon_motion_blur_track.gtf",
            Page("graphics"),
        ),
        tile(
            None,
            r"Data\FE\NewImages\Icon_Extras_Canvas.gtf",
            Page("display"),
        ),
        tile(
            None,
            r"Data\FE\NewImages\profile\Icon_Laps.gtf",
            Page("hud"),
        ),
        tile(
            None,
            r"Data\FE\NewImages\Icon_Mode_HomeBut.gtf",
            Page("game"),
        ),
        tile(
            None,
            r"Data\FE\NewImages\Icon_Community_HomeBut.gtf",
            Setting("language"),
        ),
    ],
};
