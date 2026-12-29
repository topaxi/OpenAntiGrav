//! What a craft's livery row offers: one rule for the live Ship Select, its `--menu-page` still,
//! the consoles' Team Selection and the RACE page's VARIANT row.
//!
//! Three axes meet here. A team that declares `PI_ModelSkin`s moves on the **skin** axis
//! (`Classic` plus the skins its loyalty has earned); a team that declares none moves on the
//! title's **variant** table (HD's `_c1`/`_n1`, Pulse's Normal/Concept hull files). Which axis a
//! team is on follows what it **declares**, never what is left once the locked ones are cut: a
//! fresh profile has every skin locked, and deciding on the cut list switched the row to the
//! variant table and offered a locked Concept hull until the first skin unlocked.
//!
//! A title's alternate hull files ([`oag_title::RaceDefaults::hull_variants`], Pulse's Concept and
//! Zone) are entries of the same row, after the skins, as `TeamSelection_BuildLiveryList` lists a
//! `PI_TeamModel` with the `PI_ModelSkin`s
//! (`docs/ghidra/functions/psp-pulse-usa/race-box-screens.md`, "The hulls on the livery row").
//!
//! An Eliminator race forces the `Eliminator` skin on every craft with no unlock consulted
//! (`oag_title::RaceDefaults::eliminator_skin`), so the row holds that skin alone.

use oag_records::Store;
use oag_ui::menu;
use oag_ui_screens::picker::Rating;

use crate::campaign::unlock::model_gate::ModelGate;
use crate::campaign::unlock::{gates_variants, loyalty_unlocked};
use crate::catalogue::{self, Team};

/// One of the player's own pictures a race offers for a team: a port with no skin folder
/// passes none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerPicture {
    /// The row's value.
    pub id: String,
    /// What the row shows.
    pub label: String,
    /// The entry the paint is read from.
    pub entry: String,
}

/// A team's livery row.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Livery {
    /// Whether the row is on the skin axis: the team declares at least one `PI_ModelSkin`.
    pub skinned: bool,
    /// The declared skins the row offers, `(name, archive entry)`.
    pub skins: Vec<(String, String)>,
    /// The row's values, `(id, label)`, the first being what a bare Confirm picks. A value
    /// naming a hull file ([`hull_of`]) is a hull, every other one on a skin row a skin.
    pub variants: Vec<(String, String)>,
}

/// Whether the livery row of a `mode` race is the mode's rather than the player's: the one hull of
/// a mode that flies its own craft ([`oag_title::race::ShipPaths::own_craft`]: Zone, and Detonator where
/// the title ships one) and an Eliminator race's forced skin. The picker draws such a row as the screen's `skin fixed`
/// label, with no cycler (`oag_ui_screens::picker::Picker::with_fixed_livery`).
///
/// Not where `team`'s craft flies its own hull in the mode's paint
/// ([`oag_title::ZoneCraft::PlayerShip`]): its row picks the craft, which stays the player's.
///
/// `pictures` are the player's own for `team` in `mode`, on no circuit.
#[must_use]
pub fn fixed_row(
    title: &oag_title::Title,
    team: &str,
    mode: oag_race::Mode,
    pictures: &[PlayerPicture],
) -> bool {
    mode_fixes_the_hull(title, team, mode)
        || mode_variant(title, team, mode).is_some()
        || (mode == oag_race::Mode::Eliminator
            && title.race.eliminator_skin.is_some()
            && pictures.is_empty())
}

fn mode_fixes_the_hull(title: &oag_title::Title, team: &str, mode: oag_race::Mode) -> bool {
    title
        .race
        .ships_for(team)
        .own_craft(
            mode == oag_race::Mode::Zone,
            mode == oag_race::Mode::Detonator,
        )
        .is_some_and(|craft| !craft.flies_the_pick())
}

/// The one variant every craft of a `mode` race flies, where the mode narrows the row to it: a
/// Zone Battle's, when `team`'s table has it. The original's Team Selection lists that model
/// alone, unlocked whatever its `<Unlock>` rows say (`docs/gameplay/race-modes.md`,
/// "Zone Battle").
fn mode_variant(
    title: &oag_title::Title,
    team: &str,
    mode: oag_race::Mode,
) -> Option<&'static oag_title::TeamVariant> {
    if mode != oag_race::Mode::ZoneBattle {
        return None;
    }
    let suffix = title.race.zone_battle?.hull_variant;
    title
        .race
        .team_variants_for(team)?
        .variants
        .iter()
        .find(|variant| variant.suffix == suffix)
}

/// The RACE page's VARIANT choices for a `mode` race: `choices`, or the one the mode narrows
/// them to, which hides the row.
#[must_use]
pub fn mode_choices(
    title: &oag_title::Title,
    team: &str,
    mode: oag_race::Mode,
    choices: Vec<menu::Choice>,
) -> Vec<menu::Choice> {
    match mode_variant(title, team, mode) {
        Some(variant) => vec![menu::Choice::labelled(variant.suffix, variant.label)],
        None => choices,
    }
}

/// The hex grid's model cells for a `mode` race over the offered `variants`: the team's whole
/// column with the rest padlocked, or in a mode that narrows the row, the offered cell alone.
#[must_use]
pub fn model_cells(
    title: &oag_title::Title,
    team: &Team,
    variants: &[(String, String)],
    mode: oag_race::Mode,
) -> Vec<oag_ui_screens::picker::hd::hex::ModelCell> {
    let join = title.race.join_for(&team.id);
    let mut cells = team.hex_cells(join, variants.iter().map(|(id, _)| id.as_str()));
    if mode_variant(title, &team.id, mode).is_some() {
        cells.retain(|cell| cell.open);
    }
    cells
}

/// The rating bars Ship Select draws for a team in `mode`: the team's own, except where the title
/// measured Zone's screen forcing them full ([`oag_title::ZoneTeamStep::full_ratings`]) - the
/// craft is one shared hull, so the team's ratings say nothing about it.
#[must_use]
pub fn ship_rating(
    title: &oag_title::Title,
    team: Option<&Team>,
    mode: oag_race::Mode,
) -> Option<Rating> {
    if mode == oag_race::Mode::Zone && title.race.zone_team_step.full_ratings() {
        return Some(Rating {
            speed: 10,
            thrust: 10,
            handling: 10,
            shield: 10,
        });
    }
    team.and_then(|team| team.rating).map(|rating| Rating {
        speed: rating.speed,
        thrust: rating.thrust,
        handling: rating.handling,
        shield: rating.shield,
    })
}

/// The hex grid's model row where the mode's own craft is not one of the team's own models
/// (the desktop's `preview::own_craft_entry`): the one hull, open, with no thumbnail, since
/// the thumbnails the disc authors are the team's race hulls and the race will not fly any of
/// them. An absent picture, not a padlock row and not a wrong craft.
#[must_use]
pub fn own_craft_model_cells() -> Vec<oag_ui_screens::picker::hd::hex::ModelCell> {
    vec![oag_ui_screens::picker::hd::hex::ModelCell {
        thumb: None,
        open: true,
        variant: Some(0),
    }]
}

/// `title`'s own [`oag_title::RaceDefaults::team_variants_for`], scoped to `team`, or - when that
/// names no such axis - [`oag_title::RaceDefaults::hull_variants`], which is not team-scoped at
/// all. Empty when neither source has anything to offer.
#[must_use]
pub fn variant_choices(title: &'static oag_title::Title, team: &str) -> Vec<menu::Choice> {
    if let Some(team_variants) = title.race.team_variants_for(team) {
        return team_variants
            .variants
            .iter()
            .map(|variant| menu::Choice::labelled(variant.suffix, variant.label))
            .collect();
    }
    title
        .race
        .hull_variants
        .into_iter()
        .flatten()
        .map(|variant| menu::Choice::labelled(variant.stem, variant.label))
        .collect()
}

/// [`variant_choices`] cut to what `team`'s own `<Unlock>` rows let through: a locked hull or
/// model is absent from the row.
///
/// Two shapes. On a title that gates its `PI_TeamModel`s ([`ModelGate::gates`], Wipeout
/// HD/Fury and Omega) the row is every model raced out of the variant table's directories, in
/// file order, each by its variant id ([`Team::model_variants`]: `""`, `"_c1"`, `"@livery2"`
/// for `SKIN1`), the ones whose rows hold ([`ModelGate::offers`]); the plain suffixes keep the
/// table's labels and a re-liveried model is called by its declared name. File order is the
/// `HexSelection` column's, so `Down` steps the cursor down a row. On Pulse, a hull variant is
/// cut by its loyalty rows (`Definition_IsUnlocked`, via [`loyalty_unlocked`]). A team `details`
/// does not hold, or a title that gates neither, is returned whole.
#[must_use]
pub fn gated_variant_choices(
    title: &'static oag_title::Title,
    team: &str,
    details: &[Team],
    records: &Store,
    gate: &ModelGate,
) -> Vec<menu::Choice> {
    let mut choices = variant_choices(title, team);
    let Some(declared) = details.iter().find(|candidate| candidate.id == team) else {
        return choices;
    };
    if gate.gates() && !declared.models.is_empty() {
        let join = title.race.join_for(team);
        let suffixes: Vec<String> = if choices.is_empty() {
            vec![String::new()]
        } else {
            choices.iter().map(|choice| choice.value.clone()).collect()
        };
        return declared
            .model_variants(join, suffixes.iter().map(String::as_str))
            .into_iter()
            .filter(|(_, model)| gate.offers(model, team, records, title))
            .map(|(id, model)| {
                let label = choices
                    .iter()
                    .find(|choice| choice.value == id)
                    .map_or(model.name.as_str(), |choice| choice.label.as_str());
                menu::Choice::labelled(id.as_str(), label)
            })
            .collect();
    }
    if !gates_variants(title) || title.race.team_variants_for(team).is_some() {
        return choices;
    }
    let ordinary = title.race.ships_for(team).hull;
    choices.retain(|choice| {
        (choice.value.eq_ignore_ascii_case(ordinary) || authors_hull(declared, &choice.value))
            && crate::campaign::unlock::open_hull(title, declared, &choice.value, records)
    });
    choices
}

/// The hull file stem `value` names on `title`'s livery row: one of its alternate hulls
/// ([`oag_title::RaceDefaults::hull_variants`]), `None` for the ordinary hull and for a skin.
#[must_use]
pub fn hull_of<'a>(title: &oag_title::Title, value: &'a str) -> Option<&'a str> {
    let ordinary = title.race.ships().hull;
    title
        .race
        .hull_variants
        .into_iter()
        .flatten()
        .any(|hull| hull.stem == value && !hull.stem.eq_ignore_ascii_case(ordinary))
        .then_some(value)
}

/// The alternate hulls `declared` offers, `(stem, label)`: those its definition authors a
/// `PI_TeamModel` for and whose `<Unlock>` rows hold. A team with no row for a stem does not
/// offer it, however the file ships (PS2 Pulse ships `extra.vex` and authors no Concept).
#[must_use]
pub fn offered_hulls(
    title: &oag_title::Title,
    declared: &Team,
    records: &Store,
) -> Vec<(String, String)> {
    let ordinary = title.race.ships_for(&declared.id).hull;
    title
        .race
        .hull_variants
        .into_iter()
        .flatten()
        .filter(|hull| !hull.stem.eq_ignore_ascii_case(ordinary))
        .filter(|hull| authors_hull(declared, hull.stem))
        .filter(|hull| crate::campaign::unlock::open_hull(title, declared, hull.stem, records))
        .map(|hull| (hull.stem.to_string(), hull.label.to_string()))
        .collect()
}

fn authors_hull(declared: &Team, stem: &str) -> bool {
    declared
        .hull_unlocks
        .iter()
        .any(|(own, _)| own.eq_ignore_ascii_case(stem))
}

/// Stores `value`, stepped to on a skin row: a hull goes to `race.variant` with no skin, a skin
/// to `race.skin` with the ordinary hull. `race.variant` is shared with other titles' model
/// picks, so only a hull of `title`'s own is cleared from it.
pub fn pick_on_skin_row(title: &oag_title::Title, race: &mut crate::settings::Race, value: &str) {
    if hull_of(title, value).is_some() {
        race.variant = value.to_string();
        race.skin.clear();
    } else {
        clear_hull(title, race);
        race.skin = value.to_string();
    }
}

/// Takes `title`'s own hull back out of `race`: the ordinary one is picked.
pub fn clear_hull(title: &oag_title::Title, race: &mut crate::settings::Race) {
    if hull_of(title, &race.variant).is_some() {
        race.variant.clear();
    }
}

/// The value a skin row opens on for the stored pick: its hull, else its skin.
#[must_use]
pub fn stored_on_skin_row<'a>(
    title: &oag_title::Title,
    race: &'a crate::settings::Race,
) -> &'a str {
    hull_of(title, &race.variant).map_or(race.skin.as_str(), |hull| hull)
}

/// Whether `title`'s player pictures are the only livery row its teams have: it declares no
/// paint of its own (Pure).
#[must_use]
pub fn paints_by_name(title: &oag_title::Title) -> bool {
    title
        .race
        .player_skins
        .is_some_and(|skins| matches!(skins.sheet, oag_title::player_skin::Sheet::NameOrder))
}

/// Whether the livery row of `team` cycles skins (`race.skin`) rather than the title's variant
/// table: it declares paints, or the title's only ones are the player's.
#[must_use]
pub fn skin_row(title: &oag_title::Title, team: Option<&Team>) -> bool {
    paints_by_name(title) || team.is_some_and(|team| !team.skins.is_empty())
}

/// The hull stem a race on `track` (an id or an entry name of `tracks`) forces on every craft.
#[must_use]
pub fn circuit_hull<'a>(
    title: &oag_title::Title,
    tracks: impl IntoIterator<Item = &'a crate::catalogue::Track>,
    track: &str,
) -> Option<&'static str> {
    let kind = tracks
        .into_iter()
        .find(|t| t.id == track || t.entry_name().eq_ignore_ascii_case(track))?
        .kind
        .as_deref()?;
    title
        .race
        .hull_by_track_type
        .iter()
        .find(|(own, _)| *own == kind)
        .map(|(_, stem)| *stem)
}

/// The race a row is built for.
#[derive(Debug, Clone, Copy)]
pub struct RaceOn<'a> {
    pub mode: oag_race::Mode,
    /// The player's own pictures for the team in this race.
    pub pictures: &'a [PlayerPicture],
}

impl RaceOn<'_> {
    /// A race whose craft wear what the row holds: no mode's own craft or paint, no pictures.
    pub const PLAIN: RaceOn<'static> = RaceOn {
        mode: oag_race::Mode::SingleRace,
        pictures: &[],
    };
}

/// The livery row of `team` (`details` is its catalogue entry, when the source has one) in `mode`.
///
/// `records` is read only on a title that gates ([`gates_variants`], [`ModelGate::gates`]).
#[must_use]
pub fn ship_livery(
    title: &'static oag_title::Title,
    team: &str,
    details: Option<&Team>,
    strings: &oag_ui::language::StringTable,
    records: &Store,
    gate: &ModelGate,
    on: RaceOn<'_>,
) -> Livery {
    let RaceOn { mode, pictures } = on;
    let gates = gates_variants(title);
    // A mode with its own craft flies one hull and applies no `PI_ModelSkin`
    // (`oag_title::ZoneCraft`; Pulse's team paint is embedded in its `Zone.vex`): the row holds
    // that hull alone, so there is nothing to pick, and the screen draws it as its fixed label
    // (`fixed_row`).
    if mode_fixes_the_hull(title, team, mode) {
        return Livery {
            skinned: details.is_some_and(|team| !team.skins.is_empty()),
            skins: Vec::new(),
            variants: vec![(
                String::new(),
                strings.get_or_id(mode.craft_label()).to_string(),
            )],
        };
    }
    if let Some(variant) = mode_variant(title, team, mode) {
        return Livery {
            skinned: false,
            skins: Vec::new(),
            variants: vec![(variant.suffix.to_string(), variant.label.to_string())],
        };
    }
    let declared = details.map_or(&[][..], |team| team.skins.as_slice());
    if !declared.is_empty() {
        if let Some(name) = title
            .race
            .eliminator_skin
            .filter(|_| mode == oag_race::Mode::Eliminator)
            && let Some(skin) = details.and_then(|team| team.skin(name))
        {
            // The forced skin, then the pictures that say they are for this mode.
            let mut skins = vec![(skin.name.clone(), skin.location.clone())];
            let mut variants = vec![(skin.name.clone(), strings.get_or_id(&skin.name).to_string())];
            variants.extend(pictures.iter().map(|p| (p.id.clone(), p.label.clone())));
            skins.extend(pictures.iter().map(|p| (p.id.clone(), p.entry.clone())));
            return Livery {
                skinned: true,
                skins,
                variants,
            };
        }
        let mut skins: Vec<(String, String)> = declared
            .iter()
            .filter(|skin| !gates || loyalty_unlocked(&skin.unlock, records, title))
            .map(|skin| (skin.name.clone(), skin.location.clone()))
            .collect();
        let hulls = details.map_or_else(Vec::new, |team| offered_hulls(title, team, records));
        let variants = std::iter::once((
            String::new(),
            strings.get_or_id(catalogue::BASELINE_SKIN).to_string(),
        ))
        .chain(
            skins
                .iter()
                .map(|(name, _)| (name.clone(), strings.get_or_id(name).to_string())),
        )
        .chain(
            hulls
                .into_iter()
                .map(|(stem, label)| (stem, strings.get_or_id(&label).to_string())),
        )
        // The player's own pictures, by name: nothing to unlock.
        .chain(pictures.iter().map(|p| (p.id.clone(), p.label.clone())))
        .collect();
        skins.extend(pictures.iter().map(|p| (p.id.clone(), p.entry.clone())));
        return Livery {
            skinned: true,
            skins,
            variants,
        };
    }
    if paints_by_name(title) && !pictures.is_empty() {
        // The disc's own look, named by its team, then the player's pictures.
        let plain = details.map_or(team, |details| details.label(strings));
        return Livery {
            skinned: true,
            skins: pictures
                .iter()
                .map(|p| (p.id.clone(), p.entry.clone()))
                .collect(),
            variants: std::iter::once((String::new(), plain.to_string()))
                .chain(pictures.iter().map(|p| (p.id.clone(), p.label.clone())))
                .collect(),
        };
    }
    let details_slice: &[Team] = details.map_or(&[], std::slice::from_ref);
    let mut variants: Vec<(String, String)> =
        gated_variant_choices(title, team, details_slice, records, gate)
            .into_iter()
            .map(|choice| (choice.value, choice.label))
            .collect();
    if variants.is_empty()
        && let Some(own) = details.and_then(Team::own_directory_variant)
    {
        variants.push(own);
    }
    Livery {
        skinned: false,
        skins: Vec::new(),
        variants,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod model_tests;
