//! What a craft wears where the mode, not a pick, decides: an Eliminator of a title that
//! paints every craft (`oag_title::RaceDefaults::eliminator_skin`). `Ship_LoadModel`'s
//! `case 8`/`case 0x12` builds `%s\Ship.vex` and applies that skin with no unlock check
//! (`docs/ghidra/functions/psp-pulse-usa/ship-skin.md`).

use oag_race::Mode;

/// Whether `mode` paints every craft itself, on the plain hull.
pub(super) fn mode_forces_skin(race: &oag_title::RaceDefaults, mode: Mode) -> bool {
    mode == Mode::Eliminator && race.eliminator_skin.is_some()
}

/// `painted` with every slot that has no paint of its own given the mode's: the plain hull and
/// the team's `forced` skin, except that a person's own picture, where `picked` names one for
/// the slot, beats it. A team `forced` does not name keeps the plain paint rather than a skin
/// the disc does not name.
#[cfg(feature = "view")]
pub(super) fn force<'a>(
    slot_teams: &[String],
    mut painted: Vec<Option<oag_livery::Paint<'a>>>,
    picked: impl Fn(usize) -> Option<&'a str>,
    forced: &'a [(String, String)],
) -> Vec<Option<oag_livery::Paint<'a>>> {
    painted.resize(slot_teams.len(), None);
    for (slot, (team, paint)) in slot_teams.iter().zip(&mut painted).enumerate() {
        if paint.is_some() {
            continue;
        }
        let own = picked(slot).filter(|skin| oag_title::player_skin::is_player_skin(skin));
        let mode = forced.iter().find(|(id, _)| id == team);
        *paint = Some(oag_livery::Paint {
            hull_variant: None,
            skin: own.or(mode.map(|(_, entry)| entry.as_str())),
            livery: None,
        });
    }
    painted
}

#[cfg(all(test, feature = "view"))]
mod tests;
