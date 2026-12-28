//! The settings the race itself reads, as a file holds them: the desktop's
//! `settings.toml` and a port's own.

mod ai;
pub mod notices;
mod race;

pub use ai::Ai;
pub use race::Race;
