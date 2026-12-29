//! The hulls and paints of a Pulse disc on a console: what a profile is offered and what the
//! race then loads.

use n3ds_drive::disc_offer;
use n3ds_drive::field::Field;
use n3ds_drive::menu::{Front, choice};
use n3ds_drive::team_select::Chosen;
use n3ds_drive::variants::Variants;
use oag_raceplay::front::{Kept, Offer, Pick};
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

/// Every hull or paint is in the data.
fn all() -> n3ds_drive::variants::Held {
    Box::new(|_, _| true)
}

/// None is.
fn none() -> n3ds_drive::variants::Held {
    Box::new(|_, _| false)
}

/// The race a menu with `records` starts from a settings file that says `pick`.
fn raced(image: &str, offer: &Offer, records: &Store, pick: &Pick) -> (Pick, Field) {
    let variants = Variants::read(image, offer.title(), all(), all()).expect("the row");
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

    let variants = Variants::read(&image, title, all(), all()).expect("the row");
    assert!(variants.hulls(&team, &fresh).is_empty());
    assert_eq!(variants.hulls(&team, &loyal), ["extra", "zone01"]);
    // A folder converted without the other hulls offers the ordinary one alone.
    let old = Variants::read(&image, title, none(), all()).expect("the row");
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
    let variants = Variants::read(&image, title, all(), all()).expect("the row");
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
            livery: hull.map(String::from),
        });
        assert_eq!(front.pick().hull, raced, "{hull:?}");
    }

    // The settings file keeps the hull and gives it back, as the desktop's does.
    let (mut race, mut ai) = (Race::default(), Ai::default());
    pick.store(title, &mut race, &mut ai);
    assert_eq!(race.variant, "extra");
    assert_eq!(Pick::kept(&offer, &race, &ai).variant, "extra");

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

/// The paint the race wears after a menu that read `settings` from a file.
fn worn(image: &str, offer: &Offer, records: &Store, settings: &str, painted: bool) -> Field {
    let kept = Kept::read(settings).expect("the settings file");
    let pick = Pick::kept(offer, &kept.race, &kept.ai);
    let held = if painted { all() } else { none() };
    let variants = Variants::read(image, offer.title(), all(), held).expect("the row");
    let front = Front::new(offer, &pick, &StringTable::default(), 16.0)
        .expect("the menu")
        .with_records(records.clone())
        .with_variants(Some(variants));
    let mut pick = front.pick().clone();
    pick.mode = oag_race::Mode::SingleRace.name().into();
    Field::load(image, &choice(&pick, offer)).expect("the race")
}

/// Red if a picked paint is not flown by the whole field, or if one that is locked, that the
/// data does not hold or that is another title's is, or if a settings file from before the
/// paints does not load.
#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn a_stored_paint_is_raced_only_where_the_row_offers_it() {
    let (image, offer) = pulse();
    let title = offer.title();
    let team = offer.first().team;
    let fresh = Store::default();
    let mut loyal = Store::default();
    loyal.record_loyalty(title, &team, 1_000_000);
    let settings = |skin: &str| format!("[race]\nteam = \"{team}\"\nskin = \"{skin}\"\n");
    let skins = |field: &Field| -> Vec<Option<String>> {
        field
            .slot_hulls
            .iter()
            .map(|worn| worn.skin.clone())
            .collect()
    };
    let plain = |field: &Field| skins(field).iter().all(Option::is_none);

    // Kept and offered: the player and, by the field's default, every rival.
    let field = worn(&image, &offer, &loyal, &settings("Alternative"), true);
    let flown = skins(&field);
    assert!(flown.len() > 1, "{flown:?}");
    assert!(
        flown
            .iter()
            .all(|skin| skin.as_deref().is_some_and(|s| s.ends_with(".dat"))),
        "{flown:?}"
    );

    // Locked, not in the data, and a name this title does not have.
    assert!(plain(&worn(&image, &offer, &fresh, &settings("Alternative"), true)));
    assert!(plain(&worn(&image, &offer, &loyal, &settings("Alternative"), false)));
    assert!(plain(&worn(&image, &offer, &loyal, &settings("skin03"), true)));

    // A file written before the console kept a paint or a hull.
    let old = format!("[race]\nteam = \"{team}\"\n");
    let kept = Kept::read(&old).expect("an old settings file");
    let pick = Pick::kept(&offer, &kept.race, &kept.ai);
    assert_eq!((pick.variant.as_str(), pick.skin.as_str()), ("", ""));
    assert!(plain(&worn(&image, &offer, &loyal, &old, true)));
}
