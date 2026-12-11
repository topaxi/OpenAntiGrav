//! What 2048's profile has opened: the campaign map's rank-bound events (hidden ones to find
//! and the rest to race, `oag_ui::frontend::campaign_reveal`) and the Select Team grid's craft:
//! which are locked, why, and which are new
//! (`oag_tables::mjolnir::campaign::unlocks`, `oag_title::Campaign::craft_unlocks`).
//!
//! The rank gate is `Store::rank_reveals`: the profile's one XP total against
//! this title's own `XPRanks.xml` (each title ranks the shared total by its
//! own table). Reads the tables afresh, as [`super::tiers2048::refresh_locks`]
//! reads the grids, so `boot` carries nothing the front end has no use for.

use oag_tables::mjolnir::campaign::unlocks::{
    Announcement, CardRules, LockedBy, ShipUnlock, Standing, announcements,
};
use oag_ui::frontend::{Frontend, Reveal, TeamLock, UnlockCardView};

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

/// What Select Team shows of the profile: the cells whose craft it has not opened, with their
/// picture and text ([`oag_title::CraftUnlocks`], against the events passed, any stored medal
/// being a pass, and the player rank), and the craft opened but not looked at. Nothing is
/// locked on a title without rows, without the file, or under `--unlock-all`; the unseen set
/// follows the law either way, so unlock-all badges no craft the profile has not earned.
///
/// A saved `settings.race.team` naming a locked craft still races it, as the original's grid
/// keeps it selected (`docs/ghidra/functions/vita-2048-eu-v104/unlock-presentation.md`, "The
/// locked craft").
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
    let Some((unlocks, document)) = document else {
        frontend.set_team_unlocks(Vec::new(), Vec::new(), 0);
        return;
    };
    let unlock_all = crate::unlock::unlock_all();
    let rank = ranks.map_or(0, |ranks| ranks.rank(records.xp()));
    let passed = |event: &str| {
        records
            .campaign_medal(campaign_title, event)
            .is_some_and(|row| row.best_medal.is_some())
    };
    let presentation = unlocks.presentation;
    let (mut locks, mut unseen, mut open_count) = (Vec::new(), Vec::new(), 0);
    for craft in oag_tables::mjolnir::campaign::unlocks::ship_unlocks(&document) {
        let Some((team, livery)) = cell_of(&unlocks, &craft) else {
            continue;
        };
        let open = craft.is_open(passed, rank);
        open_count += usize::from(open);
        if !open && !unlock_all {
            locks.push(TeamLock {
                team,
                craft: livery,
                image: presentation.locked_image_for(&craft.team, &craft.livery),
                text: craft
                    .locked_by(presentation.prototype_livery)
                    .map(|by| match by {
                        LockedBy::Rank(rank) => (presentation.rank_text, rank),
                        LockedBy::PrototypeRank(rank) => (presentation.prototype_rank_text, rank),
                        LockedBy::Season(year) => (presentation.season_text, year),
                    }),
            });
        }
        // A craft with no term was never locked, so it is never new.
        let earned = open && (craft.campaign_event.is_some() || craft.rank != 0);
        if earned && !records.craft_seen(campaign_title, &craft.team, &craft.livery) {
            unseen.push((team, livery));
        }
    }
    frontend.set_team_unlocks(locks, unseen, open_count);
    let movies = oag_tables::mjolnir::campaign::unlocks::ship_unlocks(&document)
        .iter()
        .filter_map(|craft| {
            let cell = cell_of(&unlocks, craft)?;
            Some((cell, presentation.movie_for(&craft.team, &craft.livery)))
        })
        .collect();
    frontend.set_team_movies(movies);
}

/// A row's `(team, craft)` on the grid.
fn cell_of(unlocks: &oag_title::CraftUnlocks, craft: &ShipUnlock) -> Option<(usize, usize)> {
    Some((
        unlocks.teams.iter().position(|name| *name == craft.team)?,
        unlocks
            .liveries
            .iter()
            .position(|name| *name == craft.livery)?,
    ))
}

/// Shows the cards for what the profile gained between `before` and `now`
/// (`oag_tables::mjolnir::campaign::unlocks::announcements`). Nothing under `--unlock-all`'s
/// own craft: the law is asked of the profile, whatever the debug switch opens.
pub fn show_cards(
    frontend: &mut Frontend,
    source: &str,
    title: &oag_title::Title,
    before: &crate::records::Store,
    now: &crate::records::Store,
    campaign_title: &str,
) {
    let Some(unlocks) = title.campaign.craft_unlocks else {
        return;
    };
    let Ok(opened) = oag_source::title::open_source(source, Vec::new(), Vec::new()) else {
        return;
    };
    let mut archives = opened.archives;
    let ranks = super::campaign2048::xp_ranks(&mut archives);
    let Some(document) = archives
        .read_name(unlocks.entry)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .map(|text| oag_tables::mjolnir::parse(&text))
    else {
        return;
    };
    let presentation = unlocks.presentation;
    let shapes: Vec<&[i64]> = presentation.kinds.iter().map(|kind| kind.shapes).collect();
    let rules = CardRules {
        chrome_event: presentation.chrome_event,
        kinds: &shapes,
    };
    let passed = |records: &crate::records::Store, event: &str| {
        records
            .campaign_medal(campaign_title, event)
            .is_some_and(|row| row.best_medal.is_some())
    };
    let rank = |records: &crate::records::Store| {
        ranks.as_ref().map_or(0, |ranks| ranks.rank(records.xp()))
    };
    let passed_before = |event: &str| passed(before, event);
    let passed_now = |event: &str| passed(now, event);
    let cards = announcements(
        &document,
        &rules,
        &Standing {
            passed: &passed_before,
            rank: rank(before),
        },
        &Standing {
            passed: &passed_now,
            rank: rank(now),
        },
    )
    .into_iter()
    .filter_map(|announcement| match announcement {
        Announcement::Chrome => Some(notice(presentation.card_background, &presentation.chrome)),
        Announcement::Kind(index) => presentation
            .kinds
            .get(index)
            .map(|kind| notice(presentation.card_background, &kind.card)),
        Announcement::Craft { team, livery } => {
            let movie = presentation.movie_for(&team, &livery);
            let team = unlocks.teams.iter().position(|name| *name == team)?;
            let craft = unlocks.liveries.iter().position(|name| *name == livery)?;
            Some(UnlockCardView::Craft { team, craft, movie })
        }
    })
    .collect();
    frontend.show_unlock_cards(cards);
}

fn notice(background: &'static str, card: &oag_title::UnlockCard) -> UnlockCardView {
    UnlockCardView::Notice {
        background,
        title: card.title,
        details: card.details,
        image: card.image,
    }
}

/// The pictures the unlock screens draw that no screen names: the card art, and the locked
/// picture of every craft that has an unlock term (a craft with none is never locked).
#[must_use]
pub fn textures(archives: &mut oag_assets::Archives, title: &oag_title::Title) -> Vec<String> {
    let Some(unlocks) = title.campaign.craft_unlocks else {
        return Vec::new();
    };
    let presentation = unlocks.presentation;
    let mut names: Vec<String> = std::iter::once(&presentation.chrome)
        .chain(presentation.kinds.iter().map(|kind| &kind.card))
        .map(|card| card.image.to_string())
        .collect();
    names.push(presentation.card_background.to_string());
    names.extend(
        archives
            .read_name(unlocks.entry)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .map(|text| oag_tables::mjolnir::parse(&text))
            .map(|document| oag_tables::mjolnir::campaign::unlocks::ship_unlocks(&document))
            .unwrap_or_default()
            .iter()
            .filter(|craft| craft.campaign_event.is_some() || craft.rank != 0)
            .map(|craft| presentation.locked_image_for(&craft.team, &craft.livery)),
    );
    names
}

/// Keeps what Select Team looked at in the profile.
pub fn keep_seen(
    frontend: &mut Frontend,
    title: &oag_title::Title,
    records: &mut crate::records::Store,
    campaign_title: &str,
) -> bool {
    let seen = frontend.take_team_seen();
    let Some(unlocks) = title.campaign.craft_unlocks else {
        return false;
    };
    let mut changed = false;
    for (team, craft) in seen {
        if let Some(livery) = unlocks.liveries.get(craft) {
            changed |= records.record_seen(campaign_title, team, livery);
        }
    }
    changed
}
