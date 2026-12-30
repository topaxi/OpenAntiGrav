//! What a console draws while a race loads, off the discs.

use n3ds_drive::loading::{self, Still};
use n3ds_drive::shell::{self, BODY, TITLE};
use oag_ui::frontend::Draw;
use oag_ui_screens::loading::pictures;
use oag_ui_screens::loading::tip_card::{self, GameKind, TipRace};

const SUPPORT: &str = include_str!("../menu-support.txt");

fn sprites(still: &Still) -> usize {
    still
        .list
        .iter()
        .filter(|draw| matches!(draw, Draw::Sprite { .. }))
        .count()
}

fn words(still: &Still) -> Vec<&str> {
    still
        .list
        .iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } | Draw::FacedText { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// Pulse's card for `viewport`, with a ground where the card is not the screen's shape.
fn tip(viewport: (f32, f32), ground: bool) -> Still {
    let title = oag_pulse::TITLE;
    let image = oag_testdata::image("pulse-psp-eu.chd").expect("the image");
    let source = image.to_string_lossy();
    let mut report = Vec::new();
    let shell = shell::load(&source, SUPPORT, title, None, &mut report).expect("the front end");
    let mut archives = loading::archives(&source, title).expect("the disc");
    let ground = if ground {
        let (path, card) = title
            .loading
            .and_then(|loading| loading.wave)
            .and_then(|wave| Some((wave.tips, wave.card?)))
            .expect("Pulse's card");
        let xml = tip_card::read_xml(&mut archives, path).expect("the tips");
        let set = tip_card::set(&xml, card, archives.layout.platform, &shell.strings);
        let blobs: Vec<_> = set
            .tips
            .iter()
            .filter_map(|tip| tip_card::read_picture(&mut archives, &tip.name, tip.image.as_ref()?))
            .collect();
        tip_card::ground_of(blobs.iter().map(Vec::as_slice))
    } else {
        Vec::new()
    };
    let race = TipRace::of(oag_race::Mode::SingleRace, GameKind::Racebox, "Venom");
    loading::tip(
        &mut archives,
        title,
        loading::Tip {
            strings: &shell.strings,
            race: &race,
            seed: 3,
            body: shell.atlases[BODY].as_ref().expect("the Default face"),
            title_face: shell.atlases[TITLE].as_ref().expect("the Title face"),
            ground,
            viewport,
        },
    )
    .expect("a card")
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_shows_its_tip_card_on_both_screens() {
    let psp = tip((480.0, 272.0), false);
    assert_eq!(sprites(&psp), 1, "the tip's picture");
    let words = words(&psp);
    assert!(words.iter().any(|word| *word == "LOADING"), "{words:?}");
    assert!(words.len() > 3, "title, body, help and the word: {words:?}");

    // Taller than the card: the picture, then its two edges.
    let three_ds = tip((400.0, 240.0), true);
    assert!(sprites(&three_ds) > 1, "{}", sprites(&three_ds));
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_shows_its_frame_art_league_mark_and_word() {
    let title = oag_pure::TITLE;
    let image = oag_testdata::image("pure-psp-eu.chd").expect("the image");
    let source = image.to_string_lossy();
    let mut report = Vec::new();
    let shell = shell::load(&source, SUPPORT, title, None, &mut report).expect("the front end");
    let mut archives = loading::archives(&source, title).expect("the disc");
    let wanted = title.loading.expect("Pure's loading screen").pictures;
    let blobs = pictures::read(
        &mut archives,
        &source,
        wanted,
        Some(&shell.language),
        &mut report,
    );
    assert_eq!(blobs.len(), 3, "{report:?}");
    let still = loading::art(
        &mut archives,
        title,
        "single_race",
        &blobs,
        &shell.layout.globals,
    )
    .expect("the art");
    assert_eq!(sprites(&still), 3);
    let Some(Draw::Fill { color, .. }) = still.list.first() else {
        panic!("the ground first: {:?}", still.list.first());
    };
    assert_eq!(*color, [1.0; 4], "Pure's white ground");
    assert!(
        still.list.iter().all(|draw| match draw {
            Draw::Sprite { color, .. } => color[3] > 0.0,
            _ => true,
        }),
        "every picture has a colour of the front end's"
    );
}
