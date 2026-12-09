//! What 2048's profile has opened: the campaign map's rank-bound events (hidden ones to find
//! and the rest to race, `oag_ui::frontend::campaign_reveal`) and the Select Team grid's craft
//! (`oag_tables::mjolnir::campaign::unlocks`, `oag_title::Campaign::craft_unlocks`).
//!
//! The rank gate is `Store::rank_reveals`: the profile's one XP total against
//! this title's own `XPRanks.xml` (each title ranks the shared total by its
//! own table). Reads the tables afresh, as [`super::tiers2048::refresh_locks`]
//! reads the grids, so `boot` carries nothing the front end has no use for.

use oag_ui::frontend::{Frontend, Reveal};

/// Folds the profile into the map's rank-bound events: a hidden one found from the save, else
/// [`Reveal::Revealable`] once the rank is met; any other locked until the rank is met
/// (`Frontend::refresh_campaign_ranks`). Then the craft locks ([`refresh_ship_locks`]).
pub fn refresh(
    frontend: &mut Frontend,
    source: &str,
    records: &crate::records::Store,
    campaign_title: &str,
) {
    if frontend.campaign_events().is_empty() {
        return;
    }
    let Ok(opened) = oag_source::title::open_source(source, Vec::new(), Vec::new()) else {
        return;
    };
    let mut archives = opened.archives;
    let ranks = super::campaign2048::xp_ranks(&mut archives);
    refresh_ship_locks(
        frontend,
        &mut archives,
        opened.title,
        ranks.as_ref(),
        records,
        campaign_title,
    );
    if !frontend
        .campaign_events()
        .iter()
        .any(|event| event.rank_gated || event.rank_required.is_some())
    {
        return;
    }
    let unlock_all = crate::unlock::unlock_all();
    frontend.refresh_campaign_reveals(|event| {
        if records.campaign_found(campaign_title, &event.name) {
            Reveal::Found
        } else if ranks
            .as_ref()
            .is_some_and(|ranks| records.rank_reveals(ranks, event.rank_required))
        {
            Reveal::Revealable
        } else {
            Reveal::Hidden
        }
    });
    frontend.refresh_campaign_ranks(|event| {
        unlock_all
            || ranks
                .as_ref()
                .is_some_and(|ranks| records.rank_reveals(ranks, event.rank_required))
    });
}

/// Locks the Select Team cells whose craft the profile has not opened: the title's craft rows
/// ([`oag_title::CraftUnlocks`]) against the events passed (any stored medal is a pass) and the
/// player rank. Nothing is locked on a title without rows, without the file, or under
/// `--unlock-all`.
///
/// A saved `settings.race.team` naming a locked craft still races it: what the original does
/// with a `Team2048`/`PlayerLivery2048` global naming a locked craft is unread.
fn refresh_ship_locks(
    frontend: &mut Frontend,
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    ranks: Option<&oag_tables::xp::Ranks>,
    records: &crate::records::Store,
    campaign_title: &str,
) {
    let document = title.campaign.craft_unlocks.and_then(|unlocks| {
        archives
            .read_name(unlocks.entry)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .map(|text| (unlocks, oag_tables::mjolnir::parse(&text)))
    });
    let Some((unlocks, document)) = document.filter(|_| !crate::unlock::unlock_all()) else {
        frontend.set_team_locks(Vec::new());
        return;
    };
    let rank = ranks.map_or(0, |ranks| ranks.rank(records.xp()));
    let passed = |event: &str| {
        records
            .campaign_medal(campaign_title, event)
            .is_some_and(|row| row.best_medal.is_some())
    };
    let locked = oag_tables::mjolnir::campaign::unlocks::ship_unlocks(&document)
        .into_iter()
        .filter(|craft| !craft.is_open(passed, rank))
        .filter_map(|craft| {
            let team = unlocks.teams.iter().position(|name| *name == craft.team)?;
            let livery = unlocks
                .liveries
                .iter()
                .position(|name| *name == craft.livery)?;
            Some((team, livery))
        })
        .collect();
    frontend.set_team_locks(locked);
}
