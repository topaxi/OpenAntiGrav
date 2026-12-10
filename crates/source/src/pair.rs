//! Where a race's track and its craft come from: the same source for both in
//! the ordinary case, two different ones for a two-title race.
//!
//! Lives beside [`crate::title`] rather than on `oag-title`, which stays deliberately
//! types-only, no title's data: a `Title` value assumes one archive-candidate source,
//! so it is not the right shape to *represent* a pair, only to be one of the two
//! things a pair holds.
//!
//! Nothing here is a new abstraction over `Title` - two [`Opened`] values
//! coexisting is unremarkable, plain owned data with no global state
//! (the movie prefetch's `Vec<oag_assets::Archive>` already does the same for
//! one title). What is new is naming the split: which loader reads track
//! content (collision, environment, pads, scenery) and which reads
//! craft content (livery, HUD, exhaust/flare, handling stats, boost plume,
//! weapons, cue banks) - see `oag_raceplay`'s `load.rs` and ADR-0112.

use crate::title::Opened;
use oag_assets::{Result, dlc::Pack};
use oag_title::Title;

/// A race's track and craft source, together.
///
/// `Single`'s own [`Opened`] costs the same as `Split`'s: one of the two
/// fields, not both - `Split` is twice the size, not a mismatch clippy's
/// default threshold should read as suspicious. `oag_assets::Layout` gaining
/// a `serial` field is what pushed this over the lint's own limit; boxing
/// either field would only move the cost from this enum onto every match
/// site instead of removing it, for a type this crate opens at most twice per
/// race and never in a hot loop.
#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub enum SourcePair {
    /// Track and craft load from the same opened source - today's behaviour,
    /// and the only case before a two-title race existed.
    Single(Opened),
    /// A two-title race: track and craft come from different sources.
    Split { track: Opened, craft: Opened },
}

impl SourcePair {
    /// Opens `source` for the track, and `craft_source` for the craft when it
    /// names something other than `source`. `packs`/`pure_packs` mount
    /// behind `source`; no packs mount behind `craft_source`, see
    /// [`Self::open_in`].
    pub fn open(
        source: &str,
        craft_source: Option<&str>,
        packs: Vec<Pack>,
        pure_packs: Vec<Pack>,
    ) -> Result<Self> {
        Self::open_in(
            source,
            craft_source,
            (packs, pure_packs),
            || (Vec::new(), Vec::new()),
            &crate::layers::Layering::player(),
        )
    }

    /// [`Self::open`] with the player's layers of both sources `layering` names
    /// ([`crate::title::open_source_in`]).
    ///
    /// `(packs, pure_packs)` mount behind `source`, and `craft_packs` (asked
    /// only for a two-title race, a [`Pack`] holds open archives and cannot be
    /// shared) behind `craft_source`: each source gets the packs its own title
    /// takes in an ordinary race, so a pack's team the grid draws has a hull.
    pub fn open_in(
        source: &str,
        craft_source: Option<&str>,
        (packs, pure_packs): (Vec<Pack>, Vec<Pack>),
        craft_packs: impl FnOnce() -> (Vec<Pack>, Vec<Pack>),
        layering: &crate::layers::Layering,
    ) -> Result<Self> {
        let track = crate::title::open_source_in(source, packs, pure_packs, layering)?;
        match craft_source {
            Some(craft_source) if craft_source != source => {
                let (packs, pure_packs) = craft_packs();
                let craft =
                    crate::title::open_source_in(craft_source, packs, pure_packs, layering)?;
                Ok(Self::Split { track, craft })
            }
            _ => Ok(Self::Single(track)),
        }
    }

    /// [`Self::open_in`] for the headless server and a network race: one source, which may be a
    /// server extraction ([`crate::title::open_server_source_in`]).
    ///
    /// # Errors
    ///
    /// As [`crate::title::open_server_source_in`].
    pub fn open_server(
        source: &str,
        packs: Vec<Pack>,
        pure_packs: Vec<Pack>,
        layering: &crate::layers::Layering,
    ) -> Result<Self> {
        crate::title::open_server_source_in(source, packs, pure_packs, layering).map(Self::Single)
    }

    /// Splits into the track's opened source, the craft's own when this is a
    /// genuine two-title race (`None` in the ordinary single-source case), and both
    /// titles - track first, craft second, equal to each other when `Single`.
    ///
    /// Returned by value rather than through `&mut self` accessors on
    /// purpose: `race::load` reads both `archives` on and off throughout its
    /// whole body, and a borrow taken from a method call would have to stay
    /// live for that entire span, which rules out ever calling the other
    /// accessor again. Two owned locals - `archives` and `Option<Archives>` -
    /// have no such conflict.
    #[must_use]
    pub fn into_parts(self) -> (Opened, Option<Opened>, &'static Title, &'static Title) {
        match self {
            Self::Single(opened) => {
                let title = opened.title;
                (opened, None, title, title)
            }
            Self::Split { track, craft } => {
                let (track_title, craft_title) = (track.title, craft.title);
                (track, Some(craft), track_title, craft_title)
            }
        }
    }
}

/// `craft_archives` when this is a genuine two-title race, `archives` itself
/// otherwise - the one line every craft-governed load in `race/load.rs`
/// wraps its archive argument in, for the same reason [`SourcePair::into_parts`]
/// returns owned values rather than borrows: two short-lived reborrows here
/// beat one long-lived one there.
pub fn craft_of<'a>(
    craft_archives: &'a mut Option<oag_assets::Archives>,
    archives: &'a mut oag_assets::Archives,
) -> &'a mut oag_assets::Archives {
    craft_archives.as_mut().unwrap_or(archives)
}
