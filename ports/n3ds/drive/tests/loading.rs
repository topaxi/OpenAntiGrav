//! What a console draws while a race loads, off the discs, and off the folder a converter
//! writes.

use n3ds_drive::loading::{self, Still};
use n3ds_drive::shell::{self, BODY, TITLE};
use oag_ui::frontend::Draw;
use oag_ui_screens::loading::tip_card::GameKind;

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

/// A folder to read off, written by the converter's two reads where `converted`.
struct Folder<'a> {
    at: &'a std::path::Path,
    converted: bool,
}

/// The screen of a Venom single race off the image `name`, or off a `folder`.
fn screen(
    title: &'static oag_title::Title,
    name: &str,
    viewport: (f32, f32),
    folder: Option<Folder<'_>>,
) -> Result<Still, String> {
    let image = oag_testdata::image(name).expect("the image");
    let source = image.to_string_lossy();
    let mut report = Vec::new();
    let shell = shell::load(&source, SUPPORT, title, None, &mut report).expect("the front end");
    let mut archives = oag_assets::Archives::open(&source, title).expect("the disc");
    let from = match folder {
        Some(Folder {
            at: folder,
            converted: false,
        }) => loading::From::Folder(folder),
        Some(Folder { at: folder, .. }) => {
            let ground = loading::read_every(
                &mut archives,
                title,
                &shell.strings,
                &shell.language,
                &mut report,
            )?;
            std::fs::create_dir_all(folder.join("loading")).expect("a folder");
            if let Some(ground) = ground {
                std::fs::write(folder.join(loading::GROUND_FILE), ground).expect("the ground");
            }
            for (path, bytes) in loading::program_files(&mut archives, &source, title, &mut report)
            {
                std::fs::write(folder.join(path), bytes).expect("a picture");
            }
            loading::From::Folder(folder)
        }
        None => loading::From::Disc(&source),
    };
    loading::screen(
        &mut archives,
        title,
        &from,
        &loading::Ask {
            strings: &shell.strings,
            language: &shell.language,
            mode: oag_race::Mode::SingleRace,
            game: GameKind::Racebox,
            class: "Venom",
            seed: 3,
            body: shell.atlases[BODY].as_ref(),
            title_face: shell.atlases[TITLE].as_ref(),
            globals: &shell.layout.globals,
            viewport,
        },
    )
}

#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn pulse_shows_its_tip_card_on_both_screens() {
    let psp = screen(oag_pulse::TITLE, "pulse-psp-eu.chd", (480.0, 272.0), None).expect("a card");
    assert_eq!(sprites(&psp), 1, "the tip's picture");
    let words = words(&psp);
    assert!(words.iter().any(|word| *word == "LOADING"), "{words:?}");
    assert!(words.len() > 3, "title, body, help and the word: {words:?}");

    // A screen taller than the card: the picture, then its two edges, off a converted folder.
    let folder = oag_testdata::scratch::dir("loading-pulse");
    let three_ds = screen(
        oag_pulse::TITLE,
        "pulse-psp-eu.chd",
        (400.0, 240.0),
        Some(Folder {
            at: folder.path(),
            converted: true,
        }),
    )
    .expect("a card");
    assert!(sprites(&three_ds) > 1, "{}", sprites(&three_ds));
}

/// A folder converted before this screen: nothing to draw, and a line that says why.
#[test]
#[ignore = "needs data/images/pulse-psp-eu.chd"]
fn an_older_folder_shows_nothing_new() {
    let folder = oag_testdata::scratch::dir("loading-older");
    let why = screen(
        oag_pulse::TITLE,
        "pulse-psp-eu.chd",
        (400.0, 240.0),
        Some(Folder {
            at: folder.path(),
            converted: false,
        }),
    )
    .err()
    .expect("no card");
    assert!(why.contains("convert it again"), "{why}");
}

#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_shows_its_frame_art_league_mark_and_word() {
    let folder = oag_testdata::scratch::dir("loading-pure");
    for from in [
        None,
        Some(Folder {
            at: folder.path(),
            converted: true,
        }),
    ] {
        let still =
            screen(oag_pure::TITLE, "pure-psp-eu.chd", (400.0, 240.0), from).expect("the art");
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
}
