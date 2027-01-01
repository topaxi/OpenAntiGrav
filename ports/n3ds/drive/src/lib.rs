//! What both console ports draw and keep around the engine's own race: its load
//! ([`field`]), the menu, the HUD, the results, the sounds. The race and its tick are
//! `oag_raceplay`'s.

pub mod apply;
pub mod art;
pub mod buttons;
pub mod campaign;
pub mod campaign_screens;
pub mod countdown;
pub mod cup;
pub mod disc_offer;
pub mod field;
pub mod folders;
pub mod forced;
pub mod fx;
pub mod gantry;
pub mod glow;
pub mod licences;
pub mod loading;
pub mod locks;
pub mod luck;
pub mod menu;
pub mod minimap;
#[cfg(feature = "sound")]
pub mod music;
pub mod naming;
pub mod painter;
pub mod panel;
pub mod pause;
pub mod plans;
pub mod pure_campaign;
pub mod pure_results;
pub mod pure_reveal;
pub mod records;
pub mod replay;
pub mod report;
pub mod results;
pub mod road;
pub mod reticle;
pub mod saving;
pub mod screens;
pub mod shell;
pub mod sight;
#[cfg(feature = "sound")]
mod song_line;
#[cfg(feature = "sound")]
pub mod sound;
#[cfg(feature = "sound")]
pub mod soundtest;
pub mod team_select;
pub mod track_select;
pub mod trail;
pub mod ui;
pub mod variants;
#[cfg(feature = "sound")]
pub mod voices;
pub mod words;
pub mod warning;

pub use oag_core::buttons::{Button, Input};
pub use oag_gameplay::InputSnapshot;

pub const TICK_SECONDS: f32 = 1.0 / 60.0;
