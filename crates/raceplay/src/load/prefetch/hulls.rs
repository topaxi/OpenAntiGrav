//! The grid's hulls, read while the player is still choosing a ship.
//!
//! What the race will read for each team's hull is the hull file and, where the file points
//! outside itself, the `.rcsmodel` beside it: the entries `oag_livery` reads in the load's
//! `livery and grid` stage, named by the same function
//! (`oag_title::race::ShipPaths::hull_entry_name`, through `muzzle::hull_entry`).
//! The field is the player's team and every other team once (`roster::teams`), so the set of
//! hulls is fixed when the player's team is; only the order of the slots is seeded, and that
//! stays in the load. The player's team is read first, the rest in the title's order, and the
//! reader stops when the next hull no longer fits under the store's budget (the circuit's
//! entries were read first and keep their room).
//!
//! A hull read for a team the player then leaves is never taken and is dropped with the store.

use std::sync::Arc;

use oag_assets::read_ahead::ReadAhead;

use crate::Options;

/// Reads the hulls the race `options` describes will ask the archives for, in priority order,
/// into `ahead` through `archives`'s filling handle.
pub(super) fn read(
    options: &Options,
    title: &'static oag_title::Title,
    archives: &mut oag_assets::Archives,
    ahead: &Arc<ReadAhead>,
) {
    // A race flying another title's craft reads them out of a second source this does not open.
    if options.craft_source.is_some() {
        return;
    }
    // A store that holds the last race's entries answers the load before the archive does.
    if oag_assets::kept_reads::stats().entries > 0 {
        log::debug!("race read-ahead: the hulls are held across races already");
        return;
    }
    let (Some(track), mut report) = (options.track.as_deref(), Vec::new()) else {
        return;
    };
    let team = super::super::roster::resolve_team(options.team.as_deref(), title, &mut report);
    let hull_variant =
        super::super::variant::resolve(options.hull_variant.as_deref(), title, &mut report);
    let circuit_hull =
        super::super::variant::circuit_hull(archives, title, title, track, &mut report);
    let available =
        super::super::roster::available(archives, title, &options.opponent_teams, &mut report);
    let mut slot_teams = vec![team.clone()];
    slot_teams.extend(
        super::super::family::pool(title.race, &team, &available)
            .into_iter()
            .filter(|other| *other != team),
    );
    super::super::family::follow_player(title.race, &mut slot_teams, 0, &mut report);
    let mut read = 0;
    for (slot, team) in slot_teams.iter().enumerate() {
        if ahead.is_stopped() {
            break;
        }
        let entry = super::super::muzzle::hull_entry(
            title,
            team,
            slot.min(1),
            options,
            (hull_variant, circuit_hull),
        );
        let Ok(blob) = archives.read_name(&entry) else {
            continue;
        };
        if oag_vex::vex::geometry_is_external(&blob)
            && let Some(sibling) = oag_mesh::mesh::rcs::sibling_name(&entry)
        {
            let _ = archives.read_name(&sibling);
        }
        read += 1;
        if ahead.room() < 2 << 20 {
            break;
        }
    }
    log::debug!(
        "race read-ahead: {read} of {} hull(s) read, {} KiB of the store free",
        slot_teams.len(),
        ahead.room() / 1024
    );
}
