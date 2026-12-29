//! What each grid slot wears: the hull file it flies and the paint over it, where the mode, the
//! circuit, a pick or the field's law says. The simulation reads the hulls and the livery both.

use oag_display::display::OpponentPaint;
use oag_race::Mode;

/// Whether `mode` paints every craft itself, on the plain hull
/// (`oag_title::RaceDefaults::eliminator_skin`). `Ship_LoadModel`'s `case 8`/`case 0x12` builds
/// `%s\Ship.vex` and applies that skin with no unlock check
/// (`docs/ghidra/functions/psp-pulse-usa/ship-skin.md`).
#[must_use]
pub fn mode_forces_skin(race: &oag_title::RaceDefaults, mode: Mode) -> bool {
    mode == Mode::Eliminator && race.eliminator_skin.is_some()
}

/// The variant `slot` picks: none where the mode forces its paint, else the player's, the
/// field's where it follows the player, or a second seat's own.
pub(super) fn variant<'a>(
    title: &oag_title::Title,
    slot: usize,
    options: &'a crate::Options,
    hull_variant: Option<&'a str>,
) -> Option<&'a str> {
    match slot {
        _ if mode_forces_skin(title.race, options.mode) => None,
        0 => hull_variant,
        _ if super::opponent_paint::is_opponent(slot, options) => {
            super::opponent_paint::field_hull(title, options, hull_variant)
        }
        _ => options
            .seat_picks
            .get(slot - 1)
            .and_then(|pick| pick.hull_variant.as_deref()),
    }
}

/// The hull entry `slot`'s livery is built from.
pub(super) fn entry(
    title: &oag_title::Title,
    team: &str,
    slot: usize,
    options: &crate::Options,
    (hull_variant, circuit_hull): (Option<&str>, Option<&'static str>),
) -> String {
    let variant = variant(title, slot, options, hull_variant);
    hull_entry(title, options.mode, team, circuit_hull.or(variant))
}

/// The hull file every slot flies in place of its team's ordinary one, `None` for the
/// ordinary one: the circuit's own, else the slot's variant where the team ships it, which
/// `ships` asks of an entry. A mode with a craft of its own swaps none.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
pub(super) fn hulls(
    title: &oag_title::Title,
    slot_teams: &[String],
    options: &crate::Options,
    (hull_variant, circuit_hull): (Option<&str>, Option<&'static str>),
    mut ships: impl FnMut(&str) -> bool,
) -> Vec<Option<String>> {
    slot_teams
        .iter()
        .enumerate()
        .map(|(slot, team)| {
            let paths = title.race.ships_for(team);
            let own = paths.own_craft(options.mode == Mode::Zone, options.mode == Mode::Detonator);
            if own.is_some() {
                return None;
            }
            if let Some(hull) = circuit_hull {
                return Some(hull.to_string());
            }
            let variant = variant(title, slot, options, hull_variant)
                .filter(|stem| !stem.eq_ignore_ascii_case(paths.hull))?;
            // A team that ships no hull of the player's model flies its own.
            let entry = paths.hull_entry_name(team, None, Some(variant));
            (!super::opponent_paint::is_opponent(slot, options) || ships(&entry))
                .then(|| variant.to_string())
        })
        .collect()
}

/// The paint each of `slot_teams` wears over its hull, as the liveries take it: the skin a
/// person picked or the field takes off the player ([`super::opponent_paint`]), else the one
/// the mode forces (`forced`, `(team id, entry)`).
pub(super) fn paints(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    options: &crate::Options,
    slot_teams: &[String],
    (hull_variant, circuit_hull): (Option<&str>, Option<&'static str>),
    forced: &[(String, String)],
    report: &mut Vec<String>,
) -> Vec<Option<String>> {
    let opponents = if options.skin.is_some() || options.opponent_paint == OpponentPaint::Random {
        super::opponent_paint::field(
            archives,
            title,
            options,
            slot_teams,
            (hull_variant, circuit_hull),
            report,
        )
    } else {
        Vec::new()
    };
    slot_teams
        .iter()
        .enumerate()
        .map(|(slot, team)| {
            let person = match slot {
                0 => Some((team.as_str(), options.skin.as_deref())),
                _ => options
                    .seat_picks
                    .get(slot - 1)
                    .map(|pick| (pick.team.as_str(), pick.skin.as_deref())),
            };
            let picked = person.and_then(|(team, asked)| {
                super::skin::resolve(
                    archives,
                    title,
                    team,
                    super::roster::offline_skin(options, asked),
                    (options.mode, circuit_hull),
                    report,
                )
            });
            picked
                .or_else(|| {
                    let chosen = opponents.get(slot)?.as_ref()?;
                    chosen.skin().map(str::to_string)
                })
                .or_else(|| {
                    forced
                        .iter()
                        .find(|(id, _)| id == team)
                        .map(|(_, entry)| entry.clone())
                })
        })
        .collect()
}

/// What one grid slot flies.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SlotWorn {
    /// The hull file in place of its team's ordinary one.
    pub hull: Option<String>,
    /// The archive entry of the paint over it ([`paints`]).
    pub skin: Option<String>,
}

/// The `.vex` of `team`'s hull in a race of `mode`: the mode's own craft where the title has
/// one (Zone), else the hull file named `hull` ([`SlotWorn::hull`]).
#[must_use]
pub fn hull_entry(title: &oag_title::Title, mode: Mode, team: &str, hull: Option<&str>) -> String {
    let ships = title.race.ships_for(team);
    let craft = ships.own_craft(mode == Mode::Zone, mode == Mode::Detonator);
    ships.hull_entry_name(team, craft, hull)
}

/// The entries the boost plume of a craft of `team` may be at, the one to read first: the
/// desktop's own list. `hull` is the person's own picked hull, which names every craft's plume.
pub fn boost_entries(
    title: &oag_title::Title,
    mode: Mode,
    team: &str,
    hull: Option<&str>,
) -> Vec<String> {
    let ships = title.race.ships_for(team);
    let craft = ships.own_craft(mode == Mode::Zone, mode == Mode::Detonator);
    ships.boost_entry_names(team, craft, hull)
}

/// The title's own definition and every mounted pack's manifest, as text. A definition that will
/// not read is named in `report` under `what` and left out.
pub(super) fn documents(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    what: &str,
    report: &mut Vec<String>,
) -> Vec<String> {
    let definition = title.plugin_definition;
    let mut documents = Vec::new();
    match archives
        .read_name(definition)
        .map_err(|error| error.to_string())
        .and_then(|blob| oag_tables::fexml::text(&blob).map_err(|error| error.to_string()))
    {
        Ok(xml) => documents.push(xml),
        Err(error) => report.push(format!(
            "{what}: {definition} is unreadable ({error}) - no skin"
        )),
    }
    documents.extend(archives.manifests.iter().cloned());
    documents
}

/// `(team id, archive entry)` of the skin an Eliminator race forces on every craft
/// ([`oag_title::RaceDefaults::eliminator_skin`]), for each team that declares it. Empty outside
/// Eliminator and for a title that forces none. A team that declares no such skin is absent, so
/// it races the plain paint and the report says how many were found.
pub(super) fn mode_skins(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    mode: Mode,
    report: &mut Vec<String>,
) -> Vec<(String, String)> {
    let Some(name) = title
        .race
        .eliminator_skin
        .filter(|_| mode == Mode::Eliminator)
    else {
        return Vec::new();
    };
    let documents = documents(archives, title, "Eliminator skin", report);
    let out = forced_skins(&crate::catalogue::all_teams(&documents), name);
    report.push(format!(
        "Eliminator: every craft flies the plain hull in its {name} skin, as Ship_LoadModel's \
         case 8 does with no unlock checked ({} team(s) declare it)",
        out.len()
    ));
    out
}

/// [`mode_skins`] of each of `modes`, for a converter that packs every paint a folder's modes
/// force.
pub fn offered_skins(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    modes: &[Mode],
    report: &mut Vec<String>,
) -> Vec<(String, String)> {
    modes
        .iter()
        .flat_map(|&mode| mode_skins(archives, title, mode, report))
        .collect()
}

/// [`mode_skins`]'s half that needs no archive.
fn forced_skins(teams: &[crate::catalogue::Team], name: &str) -> Vec<(String, String)> {
    teams
        .iter()
        .filter_map(|team| Some((team.id.clone(), team.skin(name)?.location.clone())))
        .collect()
}

/// What a slot wears instead of what the mode or its pick says.
#[cfg(feature = "view")]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Worn<'a> {
    /// The hull stem it flies, where not its team's own.
    pub hull_variant: Option<&'a str>,
    /// The paint over it.
    pub skin: Option<&'a str>,
}

/// `painted` with every slot that has no paint of its own given the mode's: the plain hull and
/// the team's `forced` skin, except that a person's own picture, where `picked` names one for
/// the slot, beats it. A team `forced` does not name keeps the plain paint rather than a skin
/// the disc does not name.
#[cfg(feature = "view")]
pub(super) fn force<'a>(
    slot_teams: &[String],
    mut painted: Vec<Option<Worn<'a>>>,
    picked: impl Fn(usize) -> Option<&'a str>,
    forced: &'a [(String, String)],
) -> Vec<Option<Worn<'a>>> {
    painted.resize(slot_teams.len(), None);
    for (slot, (team, worn)) in slot_teams.iter().zip(&mut painted).enumerate() {
        if worn.is_some() {
            continue;
        }
        let own = picked(slot).filter(|skin| oag_title::player_skin::is_player_skin(skin));
        let mode = forced.iter().find(|(id, _)| id == team);
        *worn = Some(Worn {
            hull_variant: None,
            skin: own.or(mode.map(|(_, entry)| entry.as_str())),
        });
    }
    painted
}

#[cfg(test)]
mod tests;
