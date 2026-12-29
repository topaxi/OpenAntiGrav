//! A plain HD install with its updates boots with the disc's own Track Select and
//! Ship Select, and the base download boots with neither (`docs/formats/hd-psn.md`,
//! "The two selection screens").
//!
//! `#[ignore]`d: needs both install folders under `data/extracted/`. `just test-data`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use oag_game::boot;

const UPDATED: &str = "data/extracted/ps3-update-chain/NPEA00057/installed";
const BASE: &str = "data/extracted/ps3/hd-psn-eu";

fn install(path: &str) -> Option<PathBuf> {
    oag_testdata::exact(path)
}

fn shell(path: &Path) -> boot::Shell {
    let options = boot::Options {
        source: path.to_string_lossy().into_owned(),
        language: None,
        dlc: Vec::new(),
        leg: oag_ui::frontend::Leg::LogoFmv,
        movie: None,
        audio_cache: oag_source::cache::default_audio_cache_dir(),
        extent: oag_game::movie::Extent::Frames(1),
        no_video: true,
        find_texture_packs: None,
    };
    boot::load_shell(&options).expect("the shell loads").0
}

/// The eight circuits the package ships, each listed forward and reversed, the
/// twelve teams, a hull cell for every model, and nothing held against a new
/// profile.
#[test]
#[ignore = "needs the updated PSN install in data/extracted/ps3-update-chain"]
fn an_updated_install_opens_both_screens_with_everything_it_ships() {
    let Some(path) = install(UPDATED) else { return };
    let shell = shell(&path);

    assert!(shell.track_select.is_some(), "Track Select");
    assert!(shell.ship_select.is_some(), "Ship Select");

    let mut circuits: Vec<String> = shell
        .tracks
        .iter()
        .map(|track| track.location.to_ascii_lowercase())
        .collect();
    circuits.sort_unstable();
    let environments = [
        "01_vineta_k",
        "02_track",
        "03_track",
        "04_chenghou_project",
        "05_ubermall",
        "10_sebenco_climb",
        "12_sol_2",
        "15_anulpha_pass",
    ];
    let expected: Vec<String> = environments
        .iter()
        .flat_map(|dir| {
            let location = format!(r"data\environments\{dir}");
            [location.clone(), location]
        })
        .collect();
    assert_eq!(circuits, expected);

    let teams: BTreeSet<String> = shell
        .teams
        .iter()
        .map(|team| team.id.to_ascii_lowercase())
        .collect();
    let expected: BTreeSet<String> = [
        "ag_systems",
        "assegai",
        "auricom",
        "egx",
        "feisar",
        "goteki",
        "harimau",
        "icaras",
        "mirage",
        "piranha",
        "qirex",
        "triakis",
    ]
    .map(str::to_string)
    .into();
    assert_eq!(shell.teams.len(), 12);
    assert_eq!(teams, expected);

    // The package ships no Fury emblem: every circuit's plain one is on the sheet.
    for track in &shell.tracks {
        use oag_ui_screens::picker::hd::track::{emblem_src, plain_emblem_src};
        assert!(shell.sprites.get(&emblem_src(&track.location)).is_none());
        let plain = plain_emblem_src(&track.location);
        assert!(shell.sprites.get(&plain).is_some(), "{plain}");
    }

    let mut archives = oag_hd::open(&path.to_string_lossy()).expect("the install opens");
    let title = oag_hd::title_of(&archives);
    let gate = oag_raceplay::campaign::unlock::model_gate::ModelGate::read(title, &mut archives);
    let records = oag_records::Store::default();
    for team in &shell.teams {
        assert!(!team.models.is_empty(), "{}: no hull cells", team.id);
        for model in &team.models {
            assert!(model.rating_tenths.is_some(), "{} {}", team.id, model.name);
            let number = model.livery_number.expect("a thumbnail number");
            let thumb = oag_ui_screens::picker::hd::hex::thumb_src(&model.model_location, number);
            assert!(archives.locate(&thumb).is_some(), "{thumb}");
            assert!(
                gate.offers(model, &team.id, &records, title),
                "{} {} is locked",
                team.id,
                model.name
            );
        }
    }
}

#[test]
#[ignore = "needs the PSN install in data/extracted/ps3/hd-psn-eu"]
fn the_base_download_has_neither_screen() {
    let Some(path) = install(BASE) else { return };
    let shell = shell(&path);
    assert!(shell.track_select.is_none());
    assert!(shell.ship_select.is_none());
    assert_eq!(shell.teams.len(), 12);
}

/// Serving `definition.xml` from `data06` adds the model rows and circuit poses and
/// leaves the campaign, the circuits and the teams as the bulk archive's copy has them.
#[test]
#[ignore = "needs both PSN installs under data/extracted"]
fn the_pinned_definition_leaves_the_campaign_and_the_rosters_as_they_were() {
    let (Some(updated), Some(base)) = (install(UPDATED), install(BASE)) else {
        return;
    };
    let grids = |path: &Path| {
        let mut archives = oag_hd::open(&path.to_string_lossy()).expect("the install opens");
        let title = oag_hd::title_of(&archives);
        oag_raceplay::campaign::read_grids(
            &mut archives,
            oag_hd::campaign::DEFINITION_ENTRY,
            title.campaign.grid_archive,
        )
        .expect("the grids read")
    };
    let after = grids(&updated);
    assert_eq!(after.len(), 8);
    assert_eq!(after.iter().map(|grid| grid.cells.len()).sum::<usize>(), 87);
    assert_eq!(format!("{after:?}"), format!("{:?}", grids(&base)));

    let mut archives = oag_hd::open(&updated.to_string_lossy()).expect("the install opens");
    let copies = archives.read_every_name(oag_hd::names::FRONT_END_PLUGIN_DEFINITION);
    let copy = |file: &str| {
        let (_, blob) = copies
            .iter()
            .find(|(label, _)| label.ends_with(file))
            .unwrap_or_else(|| panic!("no copy on {file}"));
        oag_tables::fexml::text(blob).expect("the copy expands")
    };
    let (bulk, pinned) = (copy("data03.psarc"), copy("data06.psarc"));

    let circuits = |xml: &str| {
        let mut circuits = oag_raceplay::catalogue::tracks(xml);
        for circuit in &mut circuits {
            circuit.model_pose = None;
        }
        circuits
    };
    assert_eq!(circuits(&pinned), circuits(&bulk));

    // The team-level rating and the Detonator livery are the two other differences:
    // Ship Select draws each model's own rating, and this install runs no Detonator.
    let teams = |xml: &str| {
        let mut teams = oag_raceplay::catalogue::teams(xml);
        for team in &mut teams {
            team.models.clear();
            team.rating = None;
            team.detonator_livery = None;
        }
        teams
    };
    assert_eq!(teams(&pinned), teams(&bulk));
}
