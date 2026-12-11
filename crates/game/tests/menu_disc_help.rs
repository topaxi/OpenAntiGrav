//! The main page's rows that mirror an original row show the help line the disc pairs with it,
//! read from the disc's string table by id (`oag_title::OriginalRow::help`), through the boot's
//! own `finish_definition`.

use oag_ui::language::StringTable;
use oag_ui::menu::Definition;

const PULSE_HELP: [(&str, &str); 4] = [
    ("campaign", "FE_HELP_RC"),
    ("racebox", "FE_HELP_RB"),
    ("options", "FE_HELP_OPT"),
    ("multiplayer", "FE_HELP_MP"),
];

fn table(pairs: &[(&str, &str)]) -> StringTable {
    let mut strings = StringTable::default();
    strings.merge(
        pairs
            .iter()
            .map(|(id, text)| ((*id).to_string(), (*text).to_string()))
            .collect(),
    );
    strings
}

/// The subtitle under each main-page row `title` shows, by row id.
fn subtitles(
    title: &'static oag_title::Title,
    strings: &StringTable,
) -> Vec<(String, Option<String>)> {
    let mut definition =
        Definition::built_in(&StringTable::default()).expect("the built-in menu parses");
    oag_game::menu_tree::finish_definition(
        &mut definition,
        title,
        oag_assets::Platform::Psp,
        strings,
        &|_| false,
    );
    let main = &definition.pages[definition.root];
    main.meta
        .iter()
        .zip(&main.subtitles)
        .filter_map(|(meta, line)| Some((meta.id.clone()?, line.clone())))
        .collect()
}

fn line(rows: &[(String, Option<String>)], id: &str) -> Option<String> {
    rows.iter()
        .find(|(row, _)| row == id)
        .and_then(|(_, line)| line.clone())
}

#[test]
fn pulses_mirrored_rows_take_the_discs_help_line_by_id() {
    let strings = table(&[
        ("FE_HELP_RC", "disc rc"),
        ("FE_HELP_RB", "disc rb"),
        ("FE_HELP_OPT", "disc opt"),
        ("FE_HELP_MP", "disc mp"),
    ]);
    let rows = subtitles(oag_pulse::TITLE, &strings);
    for (row, id) in PULSE_HELP {
        let want = strings.get(id).expect("in the table");
        assert_eq!(line(&rows, row).as_deref(), Some(want), "{row} reads {id}");
    }
}

#[test]
fn a_disc_without_the_id_keeps_the_projects_own_line() {
    let rows = subtitles(oag_pulse::TITLE, &StringTable::default());
    assert_eq!(
        line(&rows, "racebox").as_deref(),
        Some("Set up your own race")
    );
    assert_eq!(
        line(&rows, "multiplayer").as_deref(),
        Some("Race online or over Ad Hoc, and share data"),
        "FE_HELP_MP's own English stands in"
    );
}

#[test]
fn another_title_does_not_take_the_help_lines() {
    let strings = table(&[("FE_HELP_RC", "disc rc"), ("FE_HELP_RB", "disc rb")]);
    for title in [oag_hd::TITLE, oag_omega::TITLE] {
        let rows = subtitles(title, &strings);
        assert_ne!(
            line(&rows, "racebox").as_deref(),
            Some("disc rb"),
            "{}",
            title.name
        );
    }
}

/// The table a boot of `image` reads in English, or `None` when the image is absent.
fn disc_strings(image: &str) -> Option<StringTable> {
    let path = oag_testdata::image(&format!("data/images/{image}"))?;
    let opened =
        oag_source::title::open_source(&path.display().to_string(), Vec::new(), Vec::new())
            .expect("the source opens");
    let mut archives = opened.archives;
    let front_end = opened.title.front_end.expect("a front end");
    let serial = archives.layout.serial.clone();
    let mut report = Vec::new();
    let languages = oag_ui::language::load::with_overlays(
        oag_ui::language::load::load_languages(
            &mut archives,
            front_end.offered_languages(serial.as_deref()),
            None,
            &mut report,
        ),
        front_end.language_overlays(serial.as_deref()),
    );
    Some(oag_ui::language::load::load_strings(
        &mut archives,
        &languages,
        Some("English"),
        &mut report,
    ))
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_help_ids_name_lines_on_the_pulse_discs() {
    for image in ["pulse-psp-eu.chd", "pulse-psp-usa.chd", "pulse-ps2-eu.chd"] {
        let Some(disc) = disc_strings(image) else {
            continue;
        };
        let rows = subtitles(oag_pulse::TITLE, &disc);
        for (row, id) in PULSE_HELP {
            let on_disc = disc.get(id);
            eprintln!("{image} {id}: {on_disc:?}");
            match on_disc {
                Some("Not Used") => assert_eq!(
                    line(&rows, row).as_deref(),
                    Some("Race online or over Ad Hoc, and share data"),
                    "{image} {row}: the PS2 disc marks the id unused, the PSP's own words stand"
                ),
                Some(text) => {
                    assert_eq!(line(&rows, row).as_deref(), Some(text), "{image} {row}");
                }
                None => {}
            }
        }
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn pures_single_player_row_reads_the_discs_description() {
    for image in ["pure-psp-eu.chd", "pure-psp-usa.chd"] {
        let Some(disc) = disc_strings(image) else {
            continue;
        };
        let id = oag_pure::campaign::MAIN_ROW.subtitle.id;
        eprintln!("{image} {id}: {:?}", disc.get(id));
        let rows = subtitles(oag_pure::TITLE, &disc);
        let want = disc.get(id).expect("the disc describes the row");
        assert_eq!(line(&rows, "campaign").as_deref(), Some(want), "{image}");
    }
}
