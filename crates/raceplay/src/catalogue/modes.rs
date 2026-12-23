//! Which race modes a mounted game can run: the menus' MODE row and a lobby's offer read the
//! same functions.

/// The entries `mode` loads of its own beside the circuit on `title`, `Some` only for a mode
/// that has such data, empty where the title names none: Detonator
/// ([`oag_title::Title::detonator_data`]) and Zone Battle ([`oag_title::Title::zone_battle_data`]).
#[must_use]
pub fn mode_data(mode: oag_race::Mode, title: &oag_title::Title) -> Option<Vec<&'static str>> {
    match mode {
        oag_race::Mode::Detonator => Some(title.detonator_data()),
        oag_race::Mode::ZoneBattle => Some(title.zone_battle_data()),
        _ => None,
    }
}

/// Whether `title` offers `mode` at all: a mode that loads data of its own beside the circuit
/// ([`mode_data`]) is offered only where the title names that data and every entry of it
/// resolves in the title's archives (`holds`, which counts an enabled mod's entries): on HD
/// the disc holds Detonator's, on Pulse a mod does
/// (`docs/architecture/adr/0100-a-mod-carries-fallback-entries.md`). Every other mode is
/// offered everywhere.
#[must_use]
pub fn mode_offered(
    mode: oag_race::Mode,
    title: &oag_title::Title,
    holds: &dyn Fn(&str) -> bool,
) -> bool {
    match mode_data(mode, title) {
        None => true,
        Some(entries) => !entries.is_empty() && entries.iter().all(|entry| holds(entry)),
    }
}

/// Every race mode `title` offers ([`mode_offered`]), in [`oag_race::Mode::ALL`]'s order.
#[must_use]
pub fn offered_where(
    title: &oag_title::Title,
    holds: &dyn Fn(&str) -> bool,
) -> Vec<oag_race::Mode> {
    oag_race::Mode::ALL
        .into_iter()
        .filter(|mode| mode_offered(*mode, title, holds))
        .collect()
}

/// The race modes `title` offers where `held` is the mode data something other than a mod
/// holds ([`mode_data_held`]) and the mods registered now
/// ([`oag_source::layers::registered_mods_hold`]) hold the rest.
#[must_use]
pub fn offered_modes(title: &oag_title::Title, held: &[String]) -> Vec<oag_race::Mode> {
    offered_where(title, &|name| {
        held.iter().any(|h| h.eq_ignore_ascii_case(name))
            || oag_source::layers::registered_mods_hold(title, name)
    })
}

/// The entries of `title`'s own mode data that `archives` holds anywhere but in a mod layer.
#[must_use]
pub fn mode_data_held(archives: &oag_assets::Archives, title: &oag_title::Title) -> Vec<String> {
    oag_race::Mode::ALL
        .into_iter()
        .filter_map(|mode| mode_data(mode, title))
        .flatten()
        .filter(|name| {
            archives.locate(name).is_some()
                && archives.layer_of(name) != Some(oag_assets::layers::Kind::Mod)
        })
        .map(str::to_string)
        .collect()
}

/// The network modes of every package of `title` that `archives` does not hold.
#[must_use]
pub fn network_modes_withheld(
    archives: &oag_assets::Archives,
    title: &oag_title::Title,
) -> Vec<oag_race::Mode> {
    title
        .archives
        .add_ons
        .iter()
        .filter(|add_on| {
            !archives
                .add_ons
                .iter()
                .any(|mounted| mounted.archive == add_on.archive)
        })
        .flat_map(|add_on| add_on.network_modes)
        .filter_map(|name| oag_race::Mode::from_name(name))
        .collect()
}
