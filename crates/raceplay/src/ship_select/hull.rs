//! Which hull `Ship Select` shows for a team and a mode, and where its airbrake flaps sit.

use oag_mesh::mesh::Model;
use oag_race::Mode;

/// Whether `title`'s `kind` selection screen draws the race hull as its craft
/// ([`oag_title::FrontEnd::ship_preview_hull`]) rather than a `ship_FE.vex`.
#[must_use]
pub fn draws_hull(title: &oag_title::Title, kind: oag_ui_screens::picker::Kind) -> bool {
    kind == oag_ui_screens::picker::Kind::Ship
        && title
            .front_end
            .is_some_and(|f| !f.preview_meshes && f.ship_preview_hull.is_some())
}

/// The craft entry a `--menu-page ship-select` capture previews for a team at
/// `location`.
#[must_use]
pub fn ship_entry(title: &oag_title::Title, location: &str, mode: Mode) -> String {
    let own = own_hull_file(title, mode);
    let file = title.front_end.and_then(|f| f.ship_preview_hull);
    format!(
        r"{location}\{}",
        own.as_deref().or(file).unwrap_or("ship_FE.vex")
    )
}

/// The hull a race flies, as a front-end twin of it needs it: where its flaps are seated from,
/// and the race's own hull geometry drawn on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaceHull {
    /// The race hull's entry ([`seat_flaps`]).
    pub entry: String,
    /// The hull files of this project's own the race draws on it
    /// ([`oag_title::DetonatorCraft::own_hull`]); empty for none.
    pub own_hull: &'static [&'static str],
}

/// The hull the race flies for `team` in `mode`, on a title whose Ship Select draws a front-end
/// twin of it (`ship_FE.vex`, [`draws_hull`] false): the file the twin's airbrake flaps are seated
/// from ([`seat_flaps`]), named by the race's own entry rule
/// ([`oag_title::race::ShipPaths::hull_entry_name`]), and the own hull the race draws on it.
#[must_use]
pub fn race_hull_entry(title: &oag_title::Title, team: &str, mode: Mode) -> Option<RaceHull> {
    (!draws_hull(title, oag_ui_screens::picker::Kind::Ship)).then(|| {
        let ships = title.race.ships_for(team);
        RaceHull {
            entry: ships.hull_entry_name(
                team,
                ships.own_craft(mode == Mode::Zone, mode == Mode::Detonator),
                None,
            ),
            own_hull: ships.own_hull_files(mode == Mode::Detonator),
        }
    })
}

/// Seats a front-end hull's airbrake flaps where `race_entry`'s model has them at rest.
///
/// A Pulse `ship_FE.vex` authors each flap with no locator above it, so its flap vertices are in
/// hinge space and, unplaced, draw at the model origin, mid-hull. The race hull carries the
/// locators, and the two agree vertex for vertex once the race hinge is applied. This reads the
/// race model's hinges and gives them to [`Model::seat_flaps_on`]; nothing about the placement is
/// this crate's own. A race hull that will not read leaves the flaps unseated and says so.
pub fn seat_flaps(archives: &mut oag_assets::Archives, race_entry: &str, model: &mut Model) {
    let race = archives
        .read_name(race_entry)
        .map_err(|error| format!("{error:#}"))
        .and_then(|blob| {
            oag_mesh::mesh::build(race_entry, &blob).map_err(|error| format!("{error:#}"))
        });
    match race {
        Ok(race) => {
            let seated = model.seat_flaps_on(&race);
            log::debug!(
                "preview {}: {seated} flap(s) seated on {race_entry}",
                model.label
            );
        }
        Err(error) => log::warn!(
            "preview {}: its airbrake flaps stay at the model origin, {race_entry} did not load: {error}",
            model.label
        ),
    }
}

/// The front-end craft file previewed for a mode that flies its own craft, `<hull>_FE.vex`, or
/// `None` for a mode that flies the team's hull and for a craft that is not a file in the team's
/// own directory ([`oag_title::ZoneCraft`]). Which modes those are is the race's own rule,
/// [`oag_title::race::ShipPaths::own_craft`], so the screen cannot offer a hull the race does not fly.
///
/// Pulse's Zone hull is `Zone.vex` beside the team's `Ship.vex` and its front-end twin
/// `Zone_FE.vex` is on the disc for every team; the name follows the lobby's own
/// `%s\%s_FE.vex` template (`ship-skin.md`), which is read, not measured on Team Selection.
/// Its Detonator flies the same hull (`docs/gameplay/detonator-pulse.md`).
#[must_use]
pub fn own_hull_file(title: &oag_title::Title, mode: Mode) -> Option<String> {
    title
        .race
        .ships()
        .own_craft(mode == Mode::Zone, mode == Mode::Detonator)
        .and_then(oag_title::ZoneCraft::hull)
        .map(|hull| format!("{hull}_FE.vex"))
}

/// The entry Ship Select previews for `team` on a title that keeps `mode`'s own craft outside the
/// team's directory ([`oag_title::ZoneCraft::OwnShip`], `OwnShipAt`) and previews the race hull
/// itself ([`draws_hull`]): the hull the race flies, `None` for any other mode, title and craft.
///
/// Without it HD's and Omega's screen drew the team's own race hull in Zone and Detonator, a
/// craft the race does not fly. The hull is shared geometry, so every team previews the same
/// model, painted in the team's livery by `variant::own_craft_folders` on the desktop, the decision the race's
/// hull build takes.
#[must_use]
pub fn own_craft_entry(title: &oag_title::Title, team: &str, mode: Mode) -> Option<String> {
    let ships = title.race.ships_for(team);
    let craft = ships.own_craft(mode == Mode::Zone, mode == Mode::Detonator)?;
    let outside_the_team = matches!(
        craft,
        oag_title::ZoneCraft::OwnShip(_) | oag_title::ZoneCraft::OwnShipAt { .. }
    );
    (outside_the_team && draws_hull(title, oag_ui_screens::picker::Kind::Ship))
        .then(|| ships.hull_entry_name(team, Some(craft), None))
}
