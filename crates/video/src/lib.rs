//! Video containers: what the originals wrap a bitstream in.
//!
//! [`pmf`], [`ipf`], [`pss`], [`bik`] and [`mp4`] are what the *originals*
//! ship: the PSP movie file, the PS2 IPU wrapper, the PS2's loose MPEG-2
//! program streams, RAD's Bink container as Wipeout HD uses it, and the
//! ISOBMFF container Wipeout 2048 uses. [`mpeg2`] cuts an MPEG video
//! elementary stream into pictures, and [`packets`] cuts any of the five into
//! one packet per picture for a decoder outside this crate
//! (`oag_game::movie`). Nothing here decodes a picture.
//!
//! Nothing here is a Wipeout *asset* format - those are in `oag-formats` and
//! its siblings. Video was separated out under
//! [ADR-0050](../../../docs/architecture/adr/0050-format-crates-split-by-format-family.md)
//! so that the asset-format crates carry no codec dependency in any feature
//! combination.

pub mod bik;
pub mod chunks;
pub mod ipf;
pub mod mp4;
pub mod mpeg2;
pub mod packets;
pub mod pmf;
pub mod pss;
