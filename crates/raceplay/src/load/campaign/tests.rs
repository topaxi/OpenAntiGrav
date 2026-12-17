//! The authored grid's deal, over every event of the real `SP.xml`
//! (`docs/gameplay/2048-grid-field.md`, "The shuffle"). Needs
//! `data/extracted/vita/PCSF00007`.

use super::*;

fn source() -> Option<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007");
    if path.join("base/PSP2/data.psarc").exists() {
        return Some(path.display().to_string());
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    None
}

/// Every event with an authored grid: the deal keeps the field, moves it with the seed
/// exactly where the event sets the flag and authors more than one craft, and the roster
/// flies the dealt order.
fn every_authored_grid_deals(
    source: String,
    title: &'static oag_title::Title,
    mut archives: oag_assets::Archives,
) {
    let bytes = archives
        .read_name(oag_2048::campaign::SP_XML)
        .expect("SP.xml");
    let doc = oag_tables::mjolnir::parse(&String::from_utf8(bytes).expect("utf-8"));

    let (mut shuffled, mut single, mut alike, mut fixed) = (0, 0, 0, 0);
    for event in oag_tables::mjolnir::campaign::events(&doc) {
        let instance = doc
            .instance_named(&event.name)
            .expect("the event's instance");
        let authored: Vec<String> = oag_2048::campaign::craft::grid_craft(&doc, instance)
            .into_iter()
            .flatten()
            .collect();
        if authored.is_empty() {
            continue;
        }
        let mut orders = Vec::new();
        let mut flagged = false;
        for seed in 0..6 {
            let options = Options {
                source: source.clone(),
                seed: Some(seed),
                ..Options::default()
            };
            let (resolved, _) =
                resolve(&options, &event.name).unwrap_or_else(|e| panic!("{}: {e:#}", event.name));
            flagged = resolved.shuffle_grid;
            let team = resolved.team.clone().unwrap_or_default();
            let slots = super::super::roster::teams(title, &resolved, &team, &[], &mut Vec::new());
            orders.push(slots[1..=authored.len()].to_vec());
        }
        let sorted = |ids: &[String]| {
            let mut ids = ids.to_vec();
            ids.sort();
            ids
        };
        for order in &orders {
            assert_eq!(sorted(order), sorted(&authored), "{}", event.name);
        }
        let distinct = sorted(&authored).windows(2).any(|pair| pair[0] != pair[1]);
        if flagged && distinct {
            shuffled += 1;
            assert!(
                orders.iter().any(|order| *order != orders[0]),
                "{}: the order never moved",
                event.name
            );
        } else {
            if flagged && authored.len() == 1 {
                single += 1;
            } else if flagged {
                alike += 1;
            } else {
                fixed += 1;
            }
            assert!(
                orders.iter().all(|order| *order == authored),
                "{}: {orders:?}",
                event.name
            );
        }
    }
    assert_eq!((shuffled, single, alike, fixed), (21, 2, 2, 32));
}

#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn every_authored_grid_is_dealt_only_where_the_event_says() {
    let Some(source) = source() else { return };
    let archives = oag_2048::open(&source).expect("mounting 2048");
    every_authored_grid_deals(source, oag_2048::TITLE, archives);
}

/// Omega ships the same events and the same reader (`FUN_015c3660`, v1.07 eboot).
#[test]
#[ignore = "needs the extracted packages under data/extracted/ps4/"]
fn omega_deals_the_same_authored_grids() {
    let Some(path) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    let source = path.display().to_string();
    let archives = oag_omega::open(&source).expect("mounting Omega");
    every_authored_grid_deals(source, oag_omega::TITLE, archives);
}
