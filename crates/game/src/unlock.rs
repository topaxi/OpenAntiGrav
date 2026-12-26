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

use std::sync::atomic::{AtomicBool, Ordering};

mod model_gate;
pub use model_gate::ModelGate;

use std::sync::Arc;

use crate::campaign::pure_list::{self, PureDisc};
use oag_tables::pure_ai_stats::PureClass;

use oag_tables::race_campaign::{self, Grid, Medal};

use crate::records::{self};
use oag_raceplay::catalogue::{LoyaltyRow, Track};
use oag_records::Store;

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

/// The gold, silver or bronze a stored row keeps for a medal: `medal` is a class
/// (`MedalTiers::class`), so any position past silver is bronze.
#[must_use]
pub fn to_records_medal(medal: Medal) -> oag_records::Medal {
    match medal {
        Medal::Gold => oag_records::Medal::Gold,
        Medal::Silver => oag_records::Medal::Silver,
        _ => oag_records::Medal::Bronze,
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

/// The inverse of [`to_campaign_difficulty`], for what a profile stores.
#[must_use]
pub fn to_record_difficulty(difficulty: race_campaign::Difficulty) -> oag_records::Difficulty {
    match difficulty {
        race_campaign::Difficulty::Easy => oag_records::Difficulty::Easy,
        race_campaign::Difficulty::Medium => oag_records::Difficulty::Medium,
        race_campaign::Difficulty::Hard => oag_records::Difficulty::Hard,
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

/// The hint widget Track Select shows on `track` where the title's race box refuses it in the
/// race asked for ([`oag_title::race::ClassRule`]), `None` where the circuit can be confirmed.
#[must_use]
pub fn refused_hint(
    title: &oag_title::Title,
    track: &Track,
    raced: Raced<'_>,
) -> Option<&'static str> {
    (title.race)
        .class_refusal(&track.location, raced.mode.name(), raced.class)
        .map(|rule| rule.hint)
}

impl Raced<'_> {
    fn pure_class(self) -> PureClass {
        PureClass::ALL
            .into_iter()
            .find(|class| class.title().eq_ignore_ascii_case(self.class))
            .unwrap_or(PureClass::Venom)
    }
}

/// The race page's speed classes: the title's own, cut to those the profile has opened
/// ([`pure_list::classes_offered`]; only Pure gates any).
#[must_use]
pub fn race_page_classes(
    title: &'static oag_title::Title,
    records: &Store,
) -> Vec<oag_ui::menu::Choice> {
    let medal_of = campaign_medal_of(records, title.name, race_campaign::MedalTiers::standard());
    let open = pure_list::classes_offered(title.campaign.classes_at_start, unlock_all(), &medal_of);
    let gated = title.campaign.classes_at_start.is_some();
    crate::scoreboard::speed_class_choices(title)
        .into_iter()
        .filter(|choice| {
            !gated
                || open
                    .iter()
                    .any(|class| class.title().eq_ignore_ascii_case(&choice.value))
        })
        .collect()
}

/// `stored` if the race page offers it on `title`, else that page's first class; `stored`
/// unchanged on a title that gates no class.
#[must_use]
pub fn open_class(title: &'static oag_title::Title, records: &Store, stored: &str) -> String {
    if stored.is_empty() || title.campaign.classes_at_start.is_none() {
        return stored.to_string();
    }
    let offered = race_page_classes(title, records);
    let held = offered
        .iter()
        .any(|choice| choice.value.eq_ignore_ascii_case(stored));
    match offered.first() {
        Some(first) if !held => first.value.clone(),
        _ => stored.to_string(),
    }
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
        if let Some(disc) = self.list.as_deref() {
            let tiers = race_campaign::MedalTiers::standard();
            return unlock_all()
                || disc.campaign.circuit_open(
                    &track.id,
                    raced.pure_class(),
                    &campaign_medal_of(records, title, tiers),
                );
        }
        let Some(grids) = self.grids.as_deref() else {
            return true;
        };
        if unlock_all() {
            return true;
        }
        match track.unlock_grid.as_deref() {
            None => true,
            Some(name) => race_campaign::grid_points_met(
                grids,
                race_campaign::MedalTiers::standard(),
                name,
                &campaign_medal_of(records, title, race_campaign::MedalTiers::standard()),
            ),
        }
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
        let campaign = title.campaign;
        if campaign.list_entry.is_some() {
            return PureDisc::read(archives, title)
                .map_or_else(Self::open, |disc| Self::on_list(Arc::new(disc)));
        }
        let Some(entry) = campaign
            .definition_entry
            .filter(|_| campaign.circuit_unlocks)
        else {
            return Self::open();
        };
        match crate::campaign::read_grids(archives, entry, campaign.grid_archive) {
            Ok(grids) => Self::on_grids(grids),
            Err(error) => {
                log::warn!("{error:#} - no campaign grids, so no circuit is locked");
                Self::open()
            }
        }
    }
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

/// `tracks` as Track Select lists them from `archives`: gated when `kind` is Track
/// and a source is at hand, whole otherwise. The records are read from disk
/// the way every capture reads them. As the live screen does
/// (`Session::open_track_picker`), a stored circuit that is not listed moves `race` to the
/// first one.
#[must_use]
pub fn offered_on(
    kind: oag_ui_screens::picker::Kind,
    archives: Option<&mut oag_assets::Archives>,
    title: &'static oag_title::Title,
    platform: oag_disc::Platform,
    tracks: &[Track],
    race: &mut oag_raceplay::settings::Race,
) -> Vec<Track> {
    match archives {
        Some(archives) if kind == oag_ui_screens::picker::Kind::Track => {
            let campaign_title = oag_records::campaign_title(title, platform);
            let store = records::load();
            let class = open_class(title, &store, &race.class);
            let raced = Raced {
                mode: race.page_mode().unwrap_or_default(),
                class: &class,
            };
            let offered =
                Gate::read(title, archives).offered(tracks, &store, &campaign_title, raced);
            if !offered.iter().any(|track| track.id == race.track)
                && let Some(first) = offered.first()
            {
                race.track.clone_from(&first.id);
            }
            offered
        }
        _ => tracks.to_vec(),
    }
}

/// [`offered_on`] and [`teams_offered_on`] as a still of either selection screen lists them.
#[must_use]
pub fn picker_lists(
    kind: oag_ui_screens::picker::Kind,
    mut archives: Option<&mut oag_assets::Archives>,
    title: &'static oag_title::Title,
    platform: oag_disc::Platform,
    (tracks, teams): (&[Track], &[oag_raceplay::catalogue::Team]),
    race: &mut oag_raceplay::settings::Race,
) -> (Vec<Track>, Vec<oag_raceplay::catalogue::Team>) {
    let tracks = offered_on(kind, archives.as_deref_mut(), title, platform, tracks, race);
    let teams = teams_offered_on(kind, archives, title, &records::load(), teams);
    (tracks, teams)
}

/// `teams` as Team Selection lists them from `archives`: Pure's disc-gated teams dropped
/// when `kind` is Ship and a source is at hand (the live screen's
/// `pure_locked_teams`, one rule), whole otherwise, against `records`.
#[must_use]
pub fn teams_offered_on(
    kind: oag_ui_screens::picker::Kind,
    archives: Option<&mut oag_assets::Archives>,
    title: &oag_title::Title,
    records: &Store,
    teams: &[oag_raceplay::catalogue::Team],
) -> Vec<oag_raceplay::catalogue::Team> {
    match archives {
        Some(archives) if kind == oag_ui_screens::picker::Kind::Ship => {
            let locked = crate::campaign::pure_list::locked_teams_on(title, archives, records);
            teams
                .iter()
                .filter(|team| !locked.contains(&team.id))
                .cloned()
                .collect()
        }
        _ => teams.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(team: &str, loyalty: u32, exclusive: bool) -> LoyaltyRow {
        LoyaltyRow {
            team: team.to_string(),
            loyalty,
            exclusive,
        }
    }

    const T: &oag_title::Title = oag_pulse::TITLE;

    #[test]
    fn no_rows_means_unlocked_and_a_missed_exclusive_row_means_locked() {
        let store = Store::default();
        assert!(loyalty_unlocked(&[], &store, T));
        assert!(!loyalty_unlocked(&[row("Feisar", 10, true)], &store, T));
    }

    #[test]
    fn exclusive_rows_are_alternatives_and_any_is_the_best_team() {
        let mut store = Store::default();
        store.record_loyalty(T, "Qirex", 50);
        let rows = [row("Feisar", 10, true), row("any", 50, true)];
        assert!(
            loyalty_unlocked(&rows, &store, T),
            "Qirex alone reaches any"
        );
        store.record_loyalty(T, "Assegai", 30);
        let rows = [row("Feisar", 10, true), row("any", 80, true)];
        assert!(!loyalty_unlocked(&rows, &store, T), "50 and 30 are not 80");
    }

    #[test]
    fn plain_rows_must_all_hold() {
        let mut store = Store::default();
        store.record_loyalty(T, "Feisar", 10);
        let rows = [row("Feisar", 10, false), row("Qirex", 5, false)];
        assert!(!loyalty_unlocked(&rows, &store, T));
        store.record_loyalty(T, "Qirex", 5);
        assert!(loyalty_unlocked(&rows, &store, T));
    }

    #[test]
    fn hud_styles_gate_on_the_best_team_and_a_locked_saved_one_falls_back() {
        let hd = oag_hd::TITLE;
        let mut store = Store::default();
        assert_eq!(available_hud_style(Some("2097".into()), &store, hd), None);
        assert_eq!(
            available_hud_style(Some("HD".into()), &store, hd).as_deref(),
            Some("HD")
        );
        let locked = |s: &Store| {
            oag_ui::menu::hud_style_choices(hd, &oag_ui::language::StringTable::default(), |skin| {
                hud_skin_unlocked(skin, s, hd)
            })
            .iter()
            .map(|c| c.value.clone())
            .collect::<Vec<_>>()
        };
        assert_eq!(locked(&store), ["HD", "OFF"]);
        store.record_loyalty(hd, "Feisar", 6000);
        assert_eq!(locked(&store), ["HD", "2097", "OFF"]);
        assert_eq!(
            available_hud_style(Some("2097".into()), &store, hd).as_deref(),
            Some("2097")
        );
        assert_eq!(
            available_hud_style(Some("WIP3OUT".into()), &store, hd),
            None
        );
        store.record_loyalty(oag_pulse::TITLE, "Qirex", 10_000);
        assert_eq!(
            locked(&store),
            ["HD", "2097", "WIP3OUT", "OFF"],
            "Qirex's loyalty earned in Pulse opens HD's last skin"
        );
    }

    #[test]
    fn a_team_only_another_title_has_does_not_open_this_titles_any_row() {
        let mut store = Store::default();
        store.record_loyalty(oag_omega::TITLE, "Tigron", 20_000);
        assert!(!loyalty_unlocked(&[row("any", 10, true)], &store, T));
        assert!(loyalty_unlocked(
            &[row("any", 10, true)],
            &store,
            oag_omega::TITLE
        ));
    }

    #[test]
    fn a_teams_loyalty_earned_in_one_title_counts_in_another() {
        let mut store = Store::default();
        store.record_loyalty(oag_hd::TITLE, "Feisar", 6000);
        assert!(loyalty_unlocked(&[row("Feisar", 6000, false)], &store, T));
        assert!(loyalty_unlocked(
            &[row("any", 6000, true)],
            &store,
            oag_omega::TITLE
        ));
    }

    fn race_page_labels(title: &'static oag_title::Title, store: &Store) -> Vec<String> {
        race_page_classes(title, store)
            .into_iter()
            .map(|choice| choice.label)
            .collect()
    }

    #[test]
    fn a_fresh_pure_profile_is_offered_vector_and_venom_on_its_race_page() {
        assert_eq!(
            race_page_labels(oag_pure::TITLE, &Store::default()),
            ["VECTOR", "VENOM"]
        );
    }

    #[test]
    fn every_other_title_keeps_its_four_classes_and_2048_no_superphantom() {
        let four = ["VENOM", "FLASH", "RAPIER", "PHANTOM"];
        let store = Store::default();
        for title in [
            oag_pulse::TITLE,
            oag_hd::TITLE,
            oag_2048::TITLE,
            oag_omega::TITLE,
        ] {
            assert_eq!(race_page_labels(title, &store), four, "{}", title.name);
        }
    }
}
