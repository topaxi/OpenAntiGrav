//! The advert cards the ports load for a circuit, on the disc's own data.

use n3ds_drive::gantry;

fn cards_of(track: &str) -> (Vec<gantry::Advert>, Vec<Vec<u8>>) {
    let image = oag_testdata::image("pulse-psp-eu.chd").expect("the image");
    let image = image.to_str().expect("a path");
    let mut disc = oag_source::title::open_source(image, Vec::new(), Vec::new()).expect("opens");
    let entry = format!(r"Data\Environments\{track}\track.vex");
    let road = disc.archives.read_name(&entry).expect("the circuit");
    let cards = gantry::adverts(&mut disc.archives, disc.title, &entry, &road, |line| {
        println!("{line}")
    })
    .expect("the adverts read");
    let models = cards
        .iter()
        .map(|card| gantry::model(&mut disc.archives, &card.name).expect("the model reads"))
        .collect();
    (cards, models)
}

/// Each card's slots and its model's file name.
fn said(track: &str) -> Vec<(Vec<u32>, String)> {
    let (cards, models) = cards_of(track);
    cards
        .iter()
        .zip(&models)
        .map(|(card, model)| {
            assert!(!card.textures.is_empty(), "{}: nothing shows it", card.name);
            assert_eq!(oag_vex::camera::cameras(model).len(), 1, "{}", card.name);
            let file = card.name.rsplit(['/', '\\']).next().expect("a name");
            (card.slots.clone(), file.to_ascii_lowercase())
        })
        .collect()
}

#[test]
#[ignore = "needs a Wipeout Pulse disc image in data/images/"]
fn a_circuit_shows_the_adverts_its_quads_and_manifest_name() {
    let owned = |list: &[(&[u32], &str)]| -> Vec<(Vec<u32>, String)> {
        list.iter()
            .map(|&(slots, name)| (slots.to_vec(), name.to_string()))
            .collect()
    };
    assert_eq!(
        said("07_Track"),
        owned(&[
            (&[1], "qirex_portrait_01.vex"),
            (&[2], "assegai_portrait_01.vex"),
            (&[3], "ags_landscape_01.vex"),
            (&[5], "qirex_landscape_01.vex"),
            (&[6], "piranha_landscape_01.vex"),
            (&[7], "feisar_002.vex"),
        ])
    );
    // Slots 6 and 7 name one model, so they are one card; 3 names a colour with no quad.
    assert_eq!(
        said("16_Track"),
        owned(&[
            (&[1], "goteki_landscape_01.vex"),
            (&[2], "piranha_landscape_01.vex"),
            (&[6, 7], "auricom_landscape_01.vex"),
        ])
    );
    // 03 authors a quad for the gantry alone.
    assert_eq!(said("03_Track"), owned(&[]));
}
