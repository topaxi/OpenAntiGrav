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

mod model_gate;
pub use model_gate::ModelGate;

use oag_raceplay::campaign::pure_list;
use oag_raceplay::campaign::unlock::{Gate, Raced, campaign_medal_of, unlock_all};

use oag_tables::race_campaign;

use crate::records::{self};
use oag_raceplay::catalogue::Track;
use oag_records::Store;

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
    oag_ui_screens::records::speed_class_choices(title)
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
            let locked =
                oag_raceplay::campaign::pure_list::locked_teams_on(title, archives, records);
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
