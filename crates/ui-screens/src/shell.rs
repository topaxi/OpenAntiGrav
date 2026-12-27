//! What the menus are drawn with, read off the disc: plain data, no GPU, so the
//! desktop and a port load the same pictures and faces (ADR-0133).

pub mod campaign;
pub mod endrace;
pub mod fonts;
pub mod headings;
pub mod images;
pub mod launcher;
pub mod pause;
pub mod screens;
pub mod selection;
pub mod sprites;

/// The line a port puts over the grid while this project's driver learns the circuit; the
/// desktop has no such screen.
pub const LEARNING_THE_TRACK: &str = "OAG_RACE_LEARNING";
