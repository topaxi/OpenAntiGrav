//! The player's own pictures a race offers for a team, as the livery row
//! ([`oag_raceplay::ship_select::livery_row`]) takes them: what the last scan of the skin folder
//! found.

use oag_raceplay::ship_select::livery_row::PlayerPicture;

/// What a race is, as far as the player's own pictures go: its mode and the hull its circuit
/// forces.
pub type On = (oag_race::Mode, Option<&'static str>);

/// The pictures for `team` that a race `on` offers.
#[must_use]
pub fn listed(title: &oag_title::Title, team: &str, (mode, circuit): On) -> Vec<PlayerPicture> {
    let Some(skins) = title.race.player_skins else {
        return Vec::new();
    };
    let mut own = oag_livery::user_skin::listed(team);
    let (painted, hull) = (
        title.race.eliminator_skin.is_some(),
        skins.own_hull(circuit),
    );
    own.retain(|skin| skin.flies(mode, painted, hull));
    own.into_iter()
        .map(|skin| PlayerPicture {
            id: skin.id(),
            label: skin.label().to_string(),
            entry: oag_livery::user_skin::entry(&skin.path),
        })
        .collect()
}

#[cfg(test)]
mod tests;
