//! What the campaign has opened: the disc's own `<Unlock>` rows evaluated against the progress a
//! profile holds, for every build.
//!
//! Which circuits and speed classes the Race Box offers: the disc's own `<Unlock>`
//! rows, evaluated against the campaign progress this build persists.
//!
//! **Pure** gates on its list campaign's rows (`Track Selection` and `Class Selection` in
//! its own chain, `docs/formats/pure-campaign.md`, "Unlocks"): a circuit by its own and its
//! leagues' rows at the class being raced, a class by [`pure_list::classes_offered`].
//!
//! **Pulse** gates on its campaign grids. `TrackSelection_PopulateList` (`0x088edf3c`) keeps a
//! `PI_Track` only when `Definition_IsUnlocked` (`0x0888e29c`) passes - a
//! locked circuit is **absent from the list, not greyed** (decompile; and a
//! live capture, where the list went from 3 circuits to 24 with the
//! dev byte set). A named `<Unlock Grid="GridN">` row evaluates
//! `Unlock_GridPointsMet` (`0x0888ebd8`): the named grid's own medal points
//! reach its `RequiredPoints`. See `docs/formats/race-setup.md`, "Two unlock
//! axes", and `docs/ui/selection-screens.md`.
//!
//! The predicate is [`oag_tables::race_campaign::grid_points_met`], called
//! directly rather than through the campaign screen's `grid_slot_is_unlocked`: that
//! one answers "is this *grid* open" and short-circuits `true` for `grid0`
//! (shipped with no lock), which would open every `Grid0`-gated circuit on a
//! fresh profile.
//!
//! The mode-gated per-track byte at `+0x16e` that `TrackSelection_PopulateList`
//! tests when its cached `Mode == 6` is `availableInZone` (the definition loader
//! writes it from that attribute; 6 is `Zone`), which the Zone circuit list
//! already filters on, so this gate has nothing to add for it. **Not modelled,
//! and open:** the always-fails byte at `+0x99`.
//!
//! `--unlock-all` ([`Gate::open`]) is **ours**: a developer and capture escape
//! that mirrors, as context only, the original's own dev byte at profile
//! `+0x45f`. It is not a game feature.

#[cfg(feature = "ship-select")]
pub mod model_gate;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use oag_records::Store;
use oag_tables::pure_ai_stats::PureClass;
use oag_tables::pure_campaign::MedalWanted;
use oag_tables::race_campaign::{self, Grid, Medal};

use super::pure_list::PureDisc;
use crate::catalogue::{LoyaltyRow, Team, Track};

/// A campaign medal as the campaign tables name it. The one conversion,
/// shared by the campaign screens and this gate.
#[must_use]
pub fn to_campaign_medal(medal: oag_records::Medal) -> Medal {
    match medal {
        oag_records::Medal::Gold => Medal::Gold,
        oag_records::Medal::Silver => Medal::Silver,
        oag_records::Medal::Bronze => Medal::Bronze,
    }
}

/// The campaign tables' name for a stored difficulty rung.
#[must_use]
pub fn to_campaign_difficulty(difficulty: oag_records::Difficulty) -> race_campaign::Difficulty {
    match difficulty {
        oag_records::Difficulty::Easy => race_campaign::Difficulty::Easy,
        oag_records::Difficulty::Medium => race_campaign::Difficulty::Medium,
        oag_records::Difficulty::Hard => race_campaign::Difficulty::Hard,
    }
}

/// The tier of `tiers` a stored campaign row stands for: the name it was earned under
/// ([`oag_records::CampaignRecord::best_tier_name`]; a row written before tiers had names carries
/// the word of its medal, which every disc campaign's list names). `None` for a name the
/// list no longer has.
#[must_use]
pub fn campaign_tier(
    row: &oag_records::CampaignRecord,
    tiers: &race_campaign::MedalTiers,
) -> Option<Medal> {
    tiers.find(row.best_tier_name()?)
}

/// The best medal `records` holds for a campaign cell of `title`, in the
/// shape [`race_campaign::grid_points_met`] and `Grid::points_earned` take,
/// as a position in `tiers` (the standard list for a disc campaign).
pub fn campaign_medal_of<'a>(
    records: &'a Store,
    title: &'a str,
    tiers: &'a race_campaign::MedalTiers,
) -> impl Fn(&str) -> Option<Medal> + 'a {
    move |cell| campaign_tier(records.campaign_medal(title, cell)?, tiers)
}

static UNLOCK_ALL: AtomicBool = AtomicBool::new(false);

/// Turns every gate off for this process - `--unlock-all`. **Ours**, for
/// captures and tests; a process-wide switch because the live race box and the
/// `--menu-page` stills must agree without a flag threaded through both.
pub fn set_unlock_all(on: bool) {
    UNLOCK_ALL.store(on, Ordering::Relaxed);
}

/// Whether [`set_unlock_all`] is on.
#[must_use]
pub fn unlock_all() -> bool {
    UNLOCK_ALL.load(Ordering::Relaxed)
}

/// The race a circuit is being offered for: Pure's rows name "the class being played".
#[derive(Debug, Clone, Copy)]
pub struct Raced<'a> {
    pub mode: oag_race::Mode,
    /// The speed class as a settings value or the disc spells it; an unknown name reads Venom.
    pub class: &'a str,
}

impl Raced<'_> {
    fn pure_class(self) -> PureClass {
        PureClass::ALL
            .into_iter()
            .find(|class| class.title().eq_ignore_ascii_case(self.class))
            .unwrap_or(PureClass::Venom)
    }
}

/// What a locked circuit still needs, read off the disc's own `<Unlock>` rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lock {
    /// The named campaign grid's medal points reach its `RequiredPoints` (Pulse).
    Points { grid: String, points: u32 },
    /// The profile holds this many golds (Pure).
    Golds(u32),
    /// Any medal in the named tournament at the class being raced (Pure).
    Tournament {
        tournament: String,
        class: &'static str,
    },
    /// The medal on another circuit, by its `PI_Track` name (Pure's Zone chain).
    Circuit { track: String, medal: MedalWanted },
    /// A row of a shape no disc of ours authors, or one no line can name.
    Other,
}

/// What gates a title's circuits.
#[derive(Debug, Clone, Default)]
pub struct Gate {
    /// The campaign grids the `<Unlock>` names resolve against. `None` means
    /// nothing gates: a title that authors no `<Unlock>` on its circuits, or
    /// `--unlock-all`.
    grids: Option<Vec<Grid>>,
    /// Pure's list campaign, whose circuit and league rows gate instead.
    list: Option<Arc<PureDisc>>,
}

impl Gate {
    /// Nothing gates: every circuit is offered.
    #[must_use]
    pub fn open() -> Self {
        Self {
            grids: None,
            list: None,
        }
    }

    /// Circuits gate on `grids`' own medal points.
    #[must_use]
    pub fn on_grids(grids: Vec<Grid>) -> Self {
        Self {
            grids: Some(grids),
            list: None,
        }
    }

    /// Circuits gate on a list campaign's own rows (Pure).
    #[must_use]
    pub fn on_list(disc: Arc<PureDisc>) -> Self {
        Self {
            grids: None,
            list: Some(disc),
        }
    }

    /// Whether `track` is offered for `raced` given `records` for the title `title`.
    #[must_use]
    pub fn offers(&self, track: &Track, records: &Store, title: &str, raced: Raced<'_>) -> bool {
        self.lock(track, records, title, raced).is_none()
    }

    /// What `records` still lacks for `track` in `raced`, `None` where it is open.
    #[must_use]
    pub fn lock(
        &self,
        track: &Track,
        records: &Store,
        title: &str,
        raced: Raced<'_>,
    ) -> Option<Lock> {
        if unlock_all() {
            return None;
        }
        let tiers = race_campaign::MedalTiers::standard();
        let medal_of = campaign_medal_of(records, title, tiers);
        if let Some(disc) = self.list.as_deref() {
            return disc
                .campaign
                .circuit_lock(&track.id, raced.pure_class(), &medal_of);
        }
        let grids = self.grids.as_deref()?;
        let name = track.unlock_grid.as_deref()?;
        if race_campaign::grid_points_met(grids, tiers, name, &medal_of) {
            return None;
        }
        Some(
            grids
                .iter()
                .find(|grid| grid.name.eq_ignore_ascii_case(name))
                .map_or(Lock::Other, |grid| Lock::Points {
                    grid: grid.name.clone(),
                    points: grid.required_points,
                }),
        )
    }
}

impl Gate {
    /// `tracks` cut to the circuits [`Self::offers`] passes, order kept.
    #[must_use]
    pub fn offered(
        &self,
        tracks: &[Track],
        records: &Store,
        title: &str,
        raced: Raced<'_>,
    ) -> Vec<Track> {
        let keep = |track: &&Track| self.offers(track, records, title, raced);
        tracks.iter().filter(keep).cloned().collect()
    }

    /// The gate `title`'s circuits answer to, read off its own archives.
    ///
    /// Pure's list campaign carries its circuits' rows; Pulse names its campaign grids in
    /// `<Unlock Grid="...">`. No other title authors a circuit `<Unlock>` this build reads
    /// (HD and Omega are not wired), so they get [`Self::open`]. A source whose
    /// campaign will not read is logged and left open - there is nothing to gate
    /// against - rather than locking every circuit away.
    #[must_use]
    pub fn read(title: &oag_title::Title, archives: &mut oag_assets::Archives) -> Self {
        Self::try_read(title, archives).unwrap_or_else(|error| {
            log::warn!("{error} - so no circuit is locked");
            Self::open()
        })
    }

    /// [`Self::read`] for a caller that must not open what it cannot check.
    ///
    /// # Errors
    ///
    /// A title that gates its circuits, on a source whose campaign will not read.
    pub fn try_read(
        title: &oag_title::Title,
        archives: &mut oag_assets::Archives,
    ) -> Result<Self, String> {
        let campaign = title.campaign;
        if campaign.list_entry.is_some() {
            return PureDisc::read(archives, title)
                .map(|disc| Self::on_list(Arc::new(disc)))
                .ok_or_else(|| "the campaign's list will not read".to_string());
        }
        let Some(entry) = campaign
            .definition_entry
            .filter(|_| campaign.circuit_unlocks)
        else {
            return Ok(Self::open());
        };
        crate::campaign::read_grids(archives, entry, campaign.grid_archive)
            .map(Self::on_grids)
            .map_err(|error| format!("{error:#} - no campaign grids"))
    }

    /// The list campaign gating, on a title that has one.
    #[must_use]
    pub fn list(&self) -> Option<&PureDisc> {
        self.list.as_deref()
    }
}

/// Whether the profile in `records` may pick the speed class named `class` on `title`
/// ([`super::pure_list::classes_offered`]; only Pure gates any).
#[must_use]
pub fn class_open(title: &oag_title::Title, records: &Store, class: &str) -> bool {
    if title.campaign.classes_at_start.is_none() {
        return true;
    }
    let medal_of = campaign_medal_of(records, title.name, race_campaign::MedalTiers::standard());
    super::pure_list::classes_offered(title.campaign.classes_at_start, unlock_all(), &medal_of)
        .iter()
        .any(|open| open.title().eq_ignore_ascii_case(class))
}

/// The speed classes `title`'s race page lists, by the disc's names.
#[must_use]
pub fn speed_class_names(title: &oag_title::Title) -> Vec<&'static str> {
    match title.race.speed_classes {
        Some(ladder) => ladder.race_page().collect(),
        None => oag_tables::handling::SpeedClass::ALL
            .iter()
            .map(|class| class.as_str())
            .collect(),
    }
}

/// [`speed_class_names`] cut to those the profile has opened ([`class_open`]).
#[must_use]
pub fn race_page_classes(title: &oag_title::Title, records: &Store) -> Vec<&'static str> {
    let mut names = speed_class_names(title);
    names.retain(|name| class_open(title, records, name));
    names
}

/// `stored` if the race page offers it on `title`, else that page's first class; `stored`
/// unchanged on a title that gates no class. The value comes back as the row holds it, in
/// lower case.
#[must_use]
pub fn open_class(title: &oag_title::Title, records: &Store, stored: &str) -> String {
    if stored.is_empty() || title.campaign.classes_at_start.is_none() {
        return stored.to_string();
    }
    let offered = race_page_classes(title, records);
    let held = offered.iter().any(|name| name.eq_ignore_ascii_case(stored));
    match offered.first() {
        Some(first) if !held => first.to_lowercase(),
        _ => stored.to_string(),
    }
}

/// Drops from `teams` those in `locked`
/// ([`super::pure_list::locked_teams_of`]), as Team Selection leaves them out.
pub fn retain_open_teams<T>(teams: &mut Vec<T>, locked: &[String], id: impl Fn(&T) -> &str) {
    teams.retain(|team| !locked.iter().any(|closed| closed == id(team)));
}

/// Whether a craft variant's `<Unlock>` rows pass: `Definition_IsUnlocked`'s
/// own combine, restricted to the one condition Pulse's variants author
/// (`loyalty`).
///
/// A row that is not `Exclusive` must hold together with every other such
/// row; an `Exclusive` row that holds unlocks the variant on its own, ahead
/// of anything before it; an `Exclusive` row that fails leaves the variant
/// locked unless a later one holds. No rows: unlocked. `Team="any"` is met by
/// the best single team ([`Store::loyalty_best`]), any other name by that
/// team's own total. [`unlock_all`] opens everything - ours, not the
/// original's.
#[must_use]
pub fn loyalty_unlocked(rows: &[LoyaltyRow], records: &Store, title: &oag_title::Title) -> bool {
    if unlock_all() {
        return true;
    }
    let met = |row: &LoyaltyRow| {
        row.loyalty != 0
            && row.loyalty
                <= if row.team.eq_ignore_ascii_case("any") {
                    records.loyalty_best(title)
                } else {
                    records.loyalty_total(title, &row.team)
                }
    };
    let mut unlocked = true;
    for row in rows {
        if row.exclusive {
            if met(row) {
                return true;
            }
            unlocked = false;
        } else if row.loyalty != 0 {
            unlocked = unlocked && met(row);
        }
    }
    unlocked
}

/// Whether the `HUD Style` skin passes its `PI_HUD` row, `<Unlock team="any" loyalty="N">`.
///
/// **The rule is the best single team of the title's roster reaching `N`**
/// ([`Store::loyalty_best`]), the `any` the row's own `team="any"` attribute names, evaluated
/// as Pulse's traced `Unlock_LoyaltyMet` does. The `team="any"` and the thresholds (`6000`,
/// `10000`) are measured off the disc's data; that HD's own executable evaluates `any` as the
/// best team rather than a sum is **inherited from Pulse, not measured on HD** (its `PI_HUD`
/// evaluator was not traced).
#[must_use]
pub fn hud_skin_unlocked(
    skin: &oag_title::HudSkin,
    records: &Store,
    title: &oag_title::Title,
) -> bool {
    let row = LoyaltyRow {
        team: "any".to_string(),
        loyalty: skin.loyalty,
        exclusive: false,
    };
    loyalty_unlocked(&[row], records, title)
}

/// The saved `HUD Style`, or `None` (the default skin) while it names a skin still locked.
/// The saved value is left alone, so the skin applies once it unlocks. A name the title does not
/// list passes through for the loader to report.
#[must_use]
pub fn available_hud_style(
    saved: Option<String>,
    records: &Store,
    title: &oag_title::Title,
) -> Option<String> {
    let name = saved?;
    match title.hud.skin(Some(&name)) {
        Some(skin) if !hud_skin_unlocked(skin, records, title) => {
            log::debug!(
                "HUD Style {} is still locked ({} loyalty); the default skin is drawn",
                skin.name,
                skin.loyalty
            );
            None
        }
        _ => Some(name),
    }
}

/// Whether `title` gates its craft variants at all: Pulse authors the
/// loyalty rows, and no other title's definition here carries them
/// ([`oag_title::Campaign::loyalty_unlocks`]).
#[must_use]
pub fn gates_variants(title: &oag_title::Title) -> bool {
    title.campaign.loyalty_unlocks
}

/// Whether `records` has opened the hull `stem` of the team `declared`, by its `<Unlock>`
/// rows, as the RACE page's VARIANT row lists it. Every hull is open on a title that gates none.
#[must_use]
pub fn open_hull(title: &oag_title::Title, declared: &Team, stem: &str, records: &Store) -> bool {
    !gates_variants(title)
        || declared
            .hull_unlocks
            .iter()
            .filter(|(own, _)| own.eq_ignore_ascii_case(stem))
            .all(|(_, rows)| loyalty_unlocked(rows, records, title))
}

#[cfg(test)]
mod tests;
