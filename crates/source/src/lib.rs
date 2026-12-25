//! Finding a title's disc image, opening it as whichever title it is, and mounting
//! downloadable content behind it.
//!
//! Split out of `oag-game` because three consumers sit on opposite sides of the
//! race: the front end's boot, the sound crate's host and `oag-raceplay`'s race load
//! all open a source, and none of them may depend on another. This crate knows every
//! title package and [`oag_assets::Archives`], which `oag-title` deliberately does
//! not, and knows no race, menu, window or settings file.
//!
//! - [`source`]: the image search path and the container rules.
//! - [`art`]: a source's own system art (the console's title picture).
//! - [`title`]: [`title::open_source`], a source opened as whichever title it is.
//! - [`extract`]: a server extraction, the slice of a source a server's races read.
//! - [`dlc`]: the downloadable-content directories and the packs in them.
//! - [`layers`]: the player's override and this project's fallback, mounted around a title's archives.
//! - [`pair`]: a race's track and craft sources, one or two.
//! - [`ballisticng`]: the player's BallisticNG content directory, the foreign-track source.
//! - [`tracks`]: the player's own-format tracks, and every custom track joined with BallisticNG's.
//! - [`cache`]: where derived movie, audio and DLC copies live.

pub mod art;
pub mod ballisticng;
pub mod cache;
pub mod dlc;
pub mod extract;
pub mod layers;
pub mod pair;
pub mod source;
pub mod survey;
pub mod title;
pub mod tracks;
