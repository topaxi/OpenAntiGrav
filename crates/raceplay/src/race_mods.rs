//! The race-changing mods a load mounted, which a recording of the race carries
//! (`Header::race_mods`, `docs/formats/replay-file.md`, "Race mods").
//!
//! The composition root names them, on the load thread, through [`Finder`]; what a race mod is
//! and what a load mounts of it is [`mounting`], whose simulation modules are [`modules`].

use std::sync::Arc;

use oag_replay::RaceMod;

pub mod modules;
pub mod mounting;

/// Given the ids of the mods mounted for a race and of those whose simulation modules ran in
/// it, the [`RaceMod`] entries of those that can change what a rebuild of it computes.
pub type Find = dyn Fn(&[String], &[String]) -> Result<Vec<RaceMod>, String> + Send + Sync;

/// What [`Options::find_race_mods`](crate::Options::find_race_mods) holds.
#[derive(Clone)]
pub struct Finder(pub Arc<Find>);

impl std::fmt::Debug for Finder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Finder")
    }
}

/// The entries `finder` names for the `mounted` ids and the `ran` ones, none without one; its failure goes in
/// `report`, and the recording of that race then lists no race mods.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
#[must_use]
pub fn gather(
    finder: Option<&Finder>,
    mounted: &[String],
    ran: &[String],
    report: &mut Vec<String>,
) -> Vec<RaceMod> {
    let Some(finder) = finder else {
        return Vec::new();
    };
    (finder.0)(mounted, ran).unwrap_or_else(|e| {
        let line = format!("mods: {e}; a recording of this race lists no race mods");
        log::warn!("{line}");
        report.push(line);
        Vec::new()
    })
}
