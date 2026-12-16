//! The mods an `oag-server` races: the data-only race mods of the one folder `--mods` names, at
//! their own defaults (`docs/architecture/adr/0117-a-server-room-races-the-servers-data-mods.md`).
//!
//! Nothing else is read: no `OAG_MODS`, no search path, no player's switches. A mod that runs
//! code (`[extension]`) is left out. What a mod is and what a load mounts of it is
//! [`oag_raceplay::race_mods::mounting`], the game's own.

use std::path::Path;

use anyhow::{Context, Result};
use oag_raceplay::Race;
use oag_raceplay::race_mods::mounting::{content_hash, entry, race_candidates, race_layering};
use oag_replay::RaceMod;
use oag_source::layers::{Layering, slug_of};

use crate::wire::RaceParams;

/// The mods of a server's folder. The default is a server with none.
#[derive(Debug, Default, Clone)]
pub struct ServerMods {
    mods: Vec<oag_mod::Mod>,
}

/// What [`ServerMods::load`] did not take, for the caller's log.
#[derive(Debug, Default)]
pub struct LeftOut {
    /// The mods that run code, as `name (id)`.
    pub code: Vec<String>,
    /// The candidates that would not open, each with its reason.
    pub failed: Vec<String>,
}

impl ServerMods {
    /// The mods directly inside `folder` that a fresh install would have on and that run no
    /// code.
    ///
    /// # Errors
    ///
    /// `folder` is not a directory that can be read.
    pub fn load(folder: &Path) -> Result<(Self, LeftOut)> {
        std::fs::read_dir(folder)
            .with_context(|| format!("reading the mods folder {}", folder.display()))?;
        let version = semver::Version::parse(env!("CARGO_PKG_VERSION"))
            .context("this build's own version")?;
        let found = oag_mod::load(&[folder.to_path_buf()], &version);
        let mut left = LeftOut {
            failed: found.failed.iter().map(|f| f.reason.clone()).collect(),
            ..LeftOut::default()
        };
        let mut mods = Vec::new();
        for m in found.mods {
            if m.manifest.extension.is_some() {
                left.code
                    .push(format!("{} ({})", m.manifest.name, m.manifest.id));
            } else if m.manifest.default_enabled {
                mods.push(m);
            }
        }
        Ok((Self { mods }, left))
    }

    /// The race mods a room of the title named `title` (`oag_title::Title::name`) lists, with
    /// default picks.
    #[must_use]
    pub fn race_mods(&self, title: &str) -> Vec<RaceMod> {
        race_candidates(self.mods.iter(), &slug_of(title))
            .into_iter()
            .map(|m| entry(m, content_hash(m), Vec::new()))
            .collect()
    }

    /// The layers the race of `params` mounts: the listed mods, from this folder.
    ///
    /// # Errors
    ///
    /// A listed mod is not in the folder.
    pub fn layering(&self, params: &RaceParams) -> Result<Layering> {
        let candidates = race_candidates(self.mods.iter(), &slug_of(&params.title));
        Ok(race_layering(
            &candidates,
            &params.mods,
            std::iter::empty(),
        )?)
    }

    /// The race of `params` from `source` with its mods mounted: what the race child and the
    /// referee load ([`crate::race::load_with`]).
    ///
    /// # Errors
    ///
    /// As [`Self::layering`] and [`crate::race::load_with`].
    pub fn load_race(
        &self,
        params: &RaceParams,
        source: &str,
    ) -> Result<(Box<Race>, &'static str)> {
        crate::race::load_with(params, source, Some(self.layering(params)?))
    }
}
