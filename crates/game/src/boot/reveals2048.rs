//! What 2048's profile has opened: the campaign map's rank-bound events (hidden ones to find
//! and the rest to race, `oag_ui::frontend::campaign_reveal`) and the Select Team grid's craft:
//! which are locked, why, and which are new
//! (`oag_tables::mjolnir::campaign::unlocks`, `oag_title::Campaign::craft_unlocks`).
//!
//! The rank gate is `Store::rank_reveals`: the profile's one XP total against
//! this title's own `XPRanks.xml` (each title ranks the shared total by its
//! own table). The tables, the grids and the unlock rows are what the disc says and never
//! change, so the boot reads them once ([`MapReads`]) and folding the profile into the map
//! reads nothing.

use oag_records::{Difficulty, Medal};
use oag_tables::mjolnir::campaign::unlocks::{
    Announcement, CardRules, LockedBy, ShipUnlock, Standing, announcements,
};
use oag_title::canvas_shape::TierMedal;
use oag_ui::frontend::{Frontend, ProfileRank, Reveal, TeamLock, UnlockCardView};

/// What the disc says about the campaign map and Select Team, read once by the boot.
#[derive(Debug, Default)]
pub struct MapReads {
    ranks: Option<oag_tables::xp::Ranks>,
    unlocks: Option<oag_tables::mjolnir::Document>,
    /// The grids of the mounted add-on packages.
    pub grids: Vec<super::tiers2048::TierGrids>,
}

impl MapReads {
    /// Reads the rank table, the craft unlock rows and the add-on grids off `archives`.
    pub fn read(archives: &mut oag_assets::Archives, title: &oag_title::Title) -> Self {
        let unlocks = title.campaign.craft_unlocks.and_then(|unlocks| {
            archives
                .read_name(unlocks.entry)
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .map(|text| oag_tables::mjolnir::parse(&text))
        });
        let grids = if title.archives.add_ons.is_empty() {
            Vec::new()
        } else {
            super::tiers2048::read(archives, &mut Vec::new())
        };
        Self {
            ranks: super::campaign2048::xp_ranks(archives),
            unlocks,
            grids,
        }
    }

    /// [`Self::read`] off a source not yet open, for a command line with no window; `None`
    /// when it will not open.
    #[must_use]
    pub fn of_source(source: &str) -> Option<Self> {
        let opened = oag_source::title::open_source(source, Vec::new(), Vec::new()).ok()?;
        let mut archives = opened.archives;
        Some(Self::read(&mut archives, opened.title))
    }
}

/// Folds the profile into the map's rank-bound events: a hidden one found from the save, else
/// [`Reveal::Revealable`] once the rank is met; any other locked until the rank is met
/// (`Frontend::refresh_campaign_ranks`). Then the craft locks ([`refresh_ship_locks`]).
pub fn refresh(
    frontend: &mut Frontend,
    reads: &MapReads,
    title: &oag_title::Title,
    records: &oag_records::Store,
    campaign_title: &str,
) {
    if frontend.campaign_events().is_empty() {
        return;
    }
    let ranks = reads.ranks.as_ref();
    let recorded = frontend
        .campaign_events()
        .iter()
        .filter(|event| {
            records
                .campaign_medal(campaign_title, &event.name)
                .is_some()
        })
        .map(|event| event.name.clone())
        .collect::<Vec<_>>();
    frontend.set_recorded_events(recorded);
    frontend.set_tier_medals(tier_medals(&reads.grids, records, campaign_title));
    if let Some(ranks) = ranks {
        frontend.set_profile_rank(profile_rank(ranks, records.xp()));
    }
    refresh_ship_locks(frontend, reads, title, records, campaign_title);
    if !frontend
        .campaign_events()
        .iter()
        .any(|event| event.rank_gated || event.rank_required.is_some())
    {
        return;
    }
    let unlock_all = oag_raceplay::campaign::unlock::unlock_all();
    frontend.refresh_campaign_reveals(|event| {
        if records.campaign_found(campaign_title, &event.name) {
            Reveal::Found
        } else if ranks.is_some_and(|ranks| records.rank_reveals(ranks, event.rank_required)) {
            Reveal::Revealable
        } else {
            Reveal::Hidden
        }
    });
    frontend.refresh_campaign_ranks(|event| {
        unlock_all || ranks.is_some_and(|ranks| records.rank_reveals(ranks, event.rank_required))
    });
}

/// The medals the profile holds on downloadable campaign cells, as the map
/// paints them. A medal saved with no difficulty counts as the middle rung.
#[must_use]
pub fn tier_medals(
    grids: &[super::tiers2048::TierGrids],
    records: &oag_records::Store,
    campaign_title: &str,
) -> Vec<(String, TierMedal)> {
    grids
        .iter()
        .flat_map(|tier| &tier.grids)
        .flat_map(|grid| &grid.cells)
        .filter_map(|cell| {
            let row = records.campaign_medal(campaign_title, &cell.name)?;
            let grade = match row.best_medal? {
                Medal::Gold => 0,
                Medal::Silver => 1,
                Medal::Bronze => 2,
            };
            let rung = row.best_difficulty.unwrap_or(Difficulty::Medium).index();
            Some((cell.name.clone(), TierMedal { grade, rung }))
        })
        .collect()
}

/// The badge strip's rank and XP bar, `Profile_GetXPRank` and the two thresholds around it.
fn profile_rank(ranks: &oag_tables::xp::Ranks, xp: u32) -> ProfileRank {
    let rank = ranks.rank(xp);
    let (from, to) = (
        ranks.threshold_xp(rank, xp),
        ranks.threshold_xp(rank + 1, xp),
    );
    let towards_next = if to > from {
        xp.saturating_sub(from) as f32 / (to - from) as f32
    } else {
        0.0
    };
    ProfileRank {
        rank,
        towards_next,
        xp,
        xp_to_next: to.saturating_sub(xp),
    }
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
    reads: &MapReads,
    title: &oag_title::Title,
    records: &oag_records::Store,
    campaign_title: &str,
) {
    let Some((unlocks, document)) = title.campaign.craft_unlocks.zip(reads.unlocks.as_ref()) else {
        frontend.set_team_unlocks(Vec::new(), Vec::new(), 0);
        return;
    };
    let unlock_all = oag_raceplay::campaign::unlock::unlock_all();
    let rank = reads
        .ranks
        .as_ref()
        .map_or(0, |ranks| ranks.rank(records.xp()));
    let passed = |event: &str| {
        records
            .campaign_medal(campaign_title, event)
            .is_some_and(|row| row.best_medal.is_some())
    };
    let presentation = unlocks.presentation;
    let (mut locks, mut unseen, mut open_count) = (Vec::new(), Vec::new(), 0);
    for craft in oag_tables::mjolnir::campaign::unlocks::ship_unlocks(document) {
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
    let movies = oag_tables::mjolnir::campaign::unlocks::ship_unlocks(document)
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
    reads: &MapReads,
    title: &oag_title::Title,
    before: &oag_records::Store,
    now: &oag_records::Store,
    campaign_title: &str,
) {
    let Some((unlocks, document)) = title.campaign.craft_unlocks.zip(reads.unlocks.as_ref()) else {
        return;
    };
    let ranks = reads.ranks.as_ref();
    let presentation = unlocks.presentation;
    let shapes: Vec<&[i64]> = presentation.kinds.iter().map(|kind| kind.shapes).collect();
    let rules = CardRules {
        chrome_event: presentation.chrome_event,
        kinds: &shapes,
    };
    let passed = |records: &oag_records::Store, event: &str| {
        records
            .campaign_medal(campaign_title, event)
            .is_some_and(|row| row.best_medal.is_some())
    };
    let rank = |records: &oag_records::Store| ranks.map_or(0, |ranks| ranks.rank(records.xp()));
    let passed_before = |event: &str| passed(before, event);
    let passed_now = |event: &str| passed(now, event);
    let cards = announcements(
        document,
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
    records: &mut oag_records::Store,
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
