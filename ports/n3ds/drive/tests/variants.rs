//! The hulls of a Pulse disc on a console: what a profile is offered and what the race then
//! loads.

use n3ds_drive::disc_offer;
use n3ds_drive::field::Field;
use n3ds_drive::menu::{Front, choice};
use n3ds_drive::team_select::Chosen;
use n3ds_drive::variants::Variants;
use oag_raceplay::front::{Offer, Pick};
use oag_raceplay::hull_entry;
use oag_raceplay::settings::{Ai, Race};
use oag_records::Store;
use oag_ui::language::StringTable;

fn pulse() -> (String, Offer) {
    let image = oag_testdata::image("pulse-psp-eu.chd").expect("the image");
    let image = image.to_str().expect("a path").to_string();
    let offer = Offer::parse(&disc_offer::choices(&image, None).expect("choices")).expect("offer");
    (image, offer)
}

/// The race a menu with `records` starts from a settings file that says `pick`.
fn raced(image: &str, offer: &Offer, records: &Store, pick: &Pick) -> (Pick, Field) {
    let variants = Variants::read(image, offer.title(), Box::new(|_, _| true)).expect("the row");
    let front = Front::new(offer, pick, &StringTable::default(), 16.0)
        .expect("the menu")
        .with_records(records.clone())
        .with_variants(Some(variants));
    let pick = front.pick().clone();
    let field = Field::load(image, &choice(&pick, offer)).expect("the race");
    (pick, field)
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn a_concept_pick_is_offered_when_earned_and_raced() {
    let (image, offer) = pulse();
    let title = offer.title();
    let team = offer.first().team;
    let fresh = Store::default();
    let mut loyal = Store::default();
    loyal.record_loyalty(title, &team, 1_000_000);

    let variants = Variants::read(&image, title, Box::new(|_, _| true)).expect("the row");
    assert!(variants.hulls(&team, &fresh).is_empty());
    assert_eq!(variants.hulls(&team, &loyal), ["extra", "zone01"]);
    // A folder converted without the other hulls offers the ordinary one alone.
    let old = Variants::read(&image, title, Box::new(|_, _| false)).expect("the row");
    assert!(old.hulls(&team, &loyal).is_empty());

    let mut wanted = offer.first();
    wanted.mode = oag_race::Mode::SingleRace.name().into();
    wanted.variant = "extra".into();
    let (pick, field) = raced(&image, &offer, &loyal, &wanted);
    assert_eq!(pick.hull, "extra");
    // The opponents follow the player's hull, as on the desktop.
    assert!(
        field.slot_hulls.len() > 1
            && field
                .slot_hulls
                .iter()
                .all(|worn| worn.hull.as_deref() == Some("extra")),
        "{:?}",
        field.slot_hulls
    );
    let entry = hull_entry(
        title,
        oag_race::Mode::SingleRace,
        &team,
        field.slot_hulls[0].hull.as_deref(),
    );
    assert_eq!(entry, format!(r"Data\Ships\{team}\extra.vex"));

    // What `Team Selection` hands back reaches the race; a row with no pick leaves the hull.
    let variants = Variants::read(&image, title, Box::new(|_, _| true)).expect("the row");
    let mut front = Front::new(&offer, &offer.first(), &StringTable::default(), 16.0)
        .expect("the menu")
        .with_records(loyal.clone())
        .with_variants(Some(variants));
    for (hull, raced) in [
        (Some("zone01"), "zone01"),
        (None, "zone01"),
        (Some(""), "Ship"),
    ] {
        front.pick_team(&Chosen {
            team: team.clone(),
            hull: hull.map(String::from),
        });
        assert_eq!(front.pick().hull, raced, "{hull:?}");
    }

    // The pick is this run's: a settings file neither keeps it nor gives one back.
    let (mut race, mut ai) = (Race::default(), Ai::default());
    pick.store(&mut race, &mut ai);
    assert!(race.variant.is_empty());
    race.variant = "extra".into();
    assert_eq!(Pick::kept(&offer, &race, &ai).variant, "");

    // Without the loyalty the pick races the ordinary hull.
    let (pick, field) = raced(&image, &offer, &fresh, &wanted);
    assert_eq!(
        (pick.variant.as_str(), pick.hull.as_str()),
        ("extra", "Ship")
    );
    assert!(
        field.slot_hulls.iter().all(|worn| worn.hull.is_none()),
        "{:?}",
        field.slot_hulls
    );
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn an_eliminator_field_names_the_paint_and_it_repaints_the_hull() {
    let (image, offer) = pulse();
    let title = offer.title();
    let mut wanted = offer.first();
    wanted.mode = oag_race::Mode::Eliminator.name().into();
    let (_, field) = raced(&image, &offer, &Store::default(), &wanted);
    let skins: Vec<_> = field
        .slot_hulls
        .iter()
        .map(|worn| {
            worn.skin
                .as_deref()
                .expect("every team of the grid has one")
        })
        .collect();
    assert!(
        skins.iter().all(|skin| skin.contains("eliminator")),
        "{skins:?}"
    );

    wanted.mode = oag_race::Mode::SingleRace.name().into();
    let (_, plain) = raced(&image, &offer, &Store::default(), &wanted);
    assert!(plain.slot_hulls.iter().all(|worn| worn.skin.is_none()));

    // What the converter's `--paint` and the PSP's loader put over the hull.
    let mut archives = oag_assets::Archives::open(&image, title).expect("the disc");
    let team = &field.teams[0];
    let entry = hull_entry(title, oag_race::Mode::Eliminator, team, None);
    let blob = archives.read_name(&entry).expect("the hull");
    let data = archives.read_name(skins[0]).expect("the skin");
    let unpainted = oag_mesh::mesh::build_with_textures(&entry, &blob, None).expect("the hull");
    let mut painted = oag_mesh::mesh::build_with_textures(&entry, &blob, None).expect("the hull");
    assert_eq!(
        n3ds_drive::field::paint_hull(&mut painted, &data, skins[0]),
        Ok(4)
    );
    let texels = |model: &oag_mesh::mesh::Model| -> Vec<Vec<u8>> {
        model
            .textures
            .iter()
            .flatten()
            .filter_map(|slot| match &slot.texels {
                oag_mesh::mesh::Texels::Rgba8(pixels) => Some(pixels.to_vec()),
                oag_mesh::mesh::Texels::Chain(levels) => levels.first().map(|l| l.to_vec()),
                _ => None,
            })
            .collect()
    };
    assert_ne!(texels(&painted), texels(&unpainted));
    let levels = |model: &oag_mesh::mesh::Model| -> Vec<usize> {
        model
            .textures
            .iter()
            .flatten()
            .filter_map(|slot| match &slot.texels {
                oag_mesh::mesh::Texels::Chain(levels) => Some(levels.len()),
                _ => None,
            })
            .collect()
    };
    assert_eq!(levels(&painted), levels(&unpainted));
}
