//! The example mods' campaign (`assets/mods/examples/example-campaign/`, the
//! `mod-examples` submodule, ADR-0077), with the track-only `hillside/` beside it,
//! against Pulse, the one title it is for, on the PSP and the PS2: it compiles, every event's circuit is one the
//! disc offers, every team it names is on the disc's roster, and each cell
//! plans as the race it authors. One test per disc so they run side by side.
//! The catalogue reads no DLC pack, so the example names base-disc teams only
//! (Pulse's Auricom is not on its base disc).
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/custom_campaign_ground_truth::/)'
//! ```

use oag_game::campaign::custom::{Custom, Installed};
use oag_raceplay::campaign::launch;

/// The example mods, the campaign and the track-only Hillside it races: the
/// `mod-examples` submodule, or `None` (said on stderr) when it is not checked out.
fn example_mods() -> Option<[oag_mod::Mod; 2]> {
    let dir = oag_testdata::repo_root().join("assets/mods/examples");
    if !dir.join("example-campaign/oag-mod.toml").is_file() {
        eprintln!("skipped: the example mods submodule is not checked out");
        return None;
    }
    Some(["example-campaign", "hillside"].map(|name| {
        oag_mod::Mod::open(&dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e:#}"))
    }))
}

fn check(title: &'static oag_title::Title, source: &std::path::Path) {
    let Some(mods) = example_mods() else {
        return;
    };
    let installed = Installed::for_title(&mods, &[], title, &|_| false);
    assert!(installed.failed.is_empty(), "{:?}", installed.failed);
    let [custom]: [Custom; 1] = installed.campaigns.try_into().expect("one campaign");
    let catalogue = oag_game::title_lists::catalogue(&source.display().to_string())
        .unwrap_or_else(|e| panic!("cataloguing {}: {e:#}", source.display()));
    let has_team = |team: &str| {
        catalogue
            .teams
            .iter()
            .any(|choice| choice.value.eq_ignore_ascii_case(team))
    };
    let ladder = title
        .race
        .speed_classes
        .map_or(&[][..], |classes| classes.names);
    for grid in &custom.grids {
        for cell in &grid.cells {
            let event = custom.event(&cell.name).expect("every cell has its extras");
            // A track file the mod carries is its own circuit; everything else
            // is the disc's.
            let plan =
                launch::plan_cell_for(cell, "phantom", ladder, |_, id| match &event.track_file {
                    Some(file) => Some(file.path.display().to_string()),
                    None => catalogue
                        .track(id)
                        .map(oag_raceplay::catalogue::Track::entry_name),
                })
                .unwrap_or_else(|refusal| panic!("{} on {}: {refusal}", cell.name, title.name));
            // A Zone cell names no speed class (the disc's own author `Zone`),
            // so it races Venom whatever the RACE page holds.
            assert!(!plan.class_is_fallback, "{}", cell.name);
            if plan.mode == oag_race::Mode::Zone {
                assert_eq!(plan.class, "venom", "{}", cell.name);
            }
            for team in event.team.iter().chain(&event.teams) {
                assert!(
                    has_team(team),
                    "{}: {} has no team {team}",
                    cell.name,
                    title.name
                );
            }
        }
    }
    // Every event sits in a slot the title's own `Cell Selection` draws a hex
    // at: a cell anywhere else would never be seen.
    let mut archives =
        oag_source::title::open_source(&source.display().to_string(), Vec::new(), Vec::new())
            .unwrap_or_else(|e| panic!("opening {}: {e:#}", source.display()))
            .archives;
    let disc = oag_game::campaign::load(
        &mut archives,
        &oag_ui::language::StringTable::default(),
        oag_ui_screens::picker::FaceScales::default(),
        [480.0, 272.0],
        &oag_hud::sprite::Sheet::build(&[], &mut Vec::new()),
        &[],
        title,
        &[],
    )
    .expect("the disc's campaign screens load");
    let slots = disc.cell_layout.hex_slots();
    assert!(!slots.is_empty(), "{} authors no Outline_x_y", title.name);
    for cell in custom.grids.iter().flat_map(|grid| &grid.cells) {
        let at = cell.grid_coords().expect("a slot");
        assert!(
            slots.contains(&at),
            "{}: {} draws no hex at {at:?}",
            cell.name,
            title.name
        );
    }
    // Two track files: Hillside out of `oag.hillside`, and the campaign's own
    // Practice Octagon.
    let files: Vec<&str> = custom
        .events
        .values()
        .filter_map(|event| Some(event.track_file.as_ref()?.id.as_str()))
        .collect();
    assert_eq!(files, ["hillside", "practice-octagon"]);
    // The Practice Octagon is a Zone event on that track file: it plans as Zone
    // on the file's own path, with a zone count for its medals and no lap count.
    let zone = &custom.grids[1].cells[2];
    let file = custom
        .event(&zone.name)
        .unwrap()
        .track_file
        .as_ref()
        .unwrap();
    let plan = launch::plan_cell_for(zone, "venom", ladder, |_, _| {
        Some(file.path.display().to_string())
    })
    .unwrap();
    assert_eq!(plan.mode, oag_race::Mode::Zone);
    assert_eq!(plan.leg_entries, [file.path.display().to_string()]);
    assert_eq!((plan.laps_override, zone.laps), (None, None));
    assert!(zone.gold > zone.silver && zone.silver > zone.bronze);
    // The tournament keeps its three legs, in order.
    let tour = &custom.grids[1].cells[0];
    let plan = launch::plan_cell_for(tour, "venom", ladder, |_, id| {
        catalogue
            .track(id)
            .map(oag_raceplay::catalogue::Track::entry_name)
    })
    .unwrap();
    assert_eq!(plan.mode, oag_race::Mode::Tournament);
    assert_eq!(plan.leg_entries.len(), 3);
    assert_eq!(
        custom.records_title,
        format!("{}/mod:oag.example-campaign/night-run", title.slug())
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn the_example_campaign_resolves_on_pulse() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    check(oag_pulse::TITLE, &image);
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn the_example_campaign_resolves_on_ps2_pulse() {
    let Some(image) = oag_testdata::image("data/images/pulse-ps2-eu.chd") else {
        return;
    };
    check(oag_pulse::TITLE, &image);
}

/// No other title offers it: the mod is for Pulse alone (its track file borrows
/// Pulse art), Pure draws a list, and 2048 has no hex screens.
#[test]
fn the_example_campaign_is_for_no_other_title() {
    let Some(mods) = example_mods() else {
        return;
    };
    for title in [
        oag_hd::TITLE,
        oag_omega::TITLE,
        oag_pure::TITLE,
        oag_2048::TITLE,
    ] {
        let installed = Installed::for_title(&mods, &[], title, &|_| true);
        assert!(installed.campaigns.is_empty() && installed.failed.is_empty());
    }
}

/// What the editor offers on the disc at `source`: its circuits, teams, speed classes, the
/// hexes its Cell Selection draws and the medals its own cells author.
fn editor_choices(
    title: &'static oag_title::Title,
    source: &std::path::Path,
) -> (
    oag_game::campaign::editor::Choices,
    oag_game::title_lists::Catalogue,
) {
    use oag_game::campaign::editor::{Choices, Pick};
    let catalogue = oag_game::title_lists::catalogue(&source.display().to_string())
        .unwrap_or_else(|e| panic!("cataloguing {}: {e:#}", source.display()));
    let mut archives =
        oag_source::title::open_source(&source.display().to_string(), Vec::new(), Vec::new())
            .unwrap_or_else(|e| panic!("opening {}: {e:#}", source.display()))
            .archives;
    let disc = oag_game::campaign::load(
        &mut archives,
        &oag_ui::language::StringTable::default(),
        oag_ui_screens::picker::FaceScales::default(),
        [480.0, 272.0],
        &oag_hud::sprite::Sheet::build(&[], &mut Vec::new()),
        &[],
        title,
        &[],
    )
    .expect("the disc's campaign screens load");
    let ladder = title
        .race
        .speed_classes
        .map_or(&[][..], |classes| classes.names);
    let choices = Choices {
        tracks: catalogue
            .tracks
            .iter()
            .map(|(track, label)| Pick {
                value: track.id.clone(),
                label: label.clone(),
            })
            .collect(),
        teams: catalogue
            .teams
            .iter()
            .map(|team| Pick {
                value: team.value.clone(),
                label: team.label.clone(),
            })
            .collect(),
        classes: ladder.iter().map(|name| Pick::plain(name)).collect(),
        slots: disc.cell_layout.hex_slots(),
        title: title.slug(),
        fury: title.eliminator_fury.is_some(),
        authored: disc
            .grids
            .iter()
            .flat_map(|grid| &grid.cells)
            .filter_map(oag_game::campaign::editor::Authored::of)
            .collect(),
    };
    (choices, catalogue)
}

/// A campaign built through the editor's model on a disc: saved as a folder mod
/// under a user mods directory, found by the mod search, compiled for the title,
/// and every event plans as the race the editor set.
fn check_editor(title: &'static oag_title::Title, source: &std::path::Path) {
    use oag_game::campaign::editor::{Editor, Field};
    let (choices, catalogue) = editor_choices(title, source);
    let ladder = title
        .race
        .speed_classes
        .map_or(&[][..], |classes| classes.names);
    let mut editor = Editor::new(choices, "Editor Run");
    let slot = *editor.choices().slots.first().expect("a slot");
    editor.select(slot);
    editor.confirm();
    editor.select_field(Field::Circuit);
    editor.cycle(1);
    editor.select_field(Field::Team);
    editor.cycle(1);
    let other = editor.choices().slots[3];
    editor.select(other);
    editor.confirm();
    editor.select_field(Field::Mode);
    editor.cycle(1);
    // The last mode is FURY's Eliminator, where the title plays it: one step back from the first.
    let fury_slot = editor.choices().slots[5];
    editor.select(fury_slot);
    editor.confirm();
    editor.select_field(Field::Mode);
    editor.cycle(-1);

    let root = oag_testdata::repo_root()
        .join("target")
        .join(format!("editor-ground-truth-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let folder = editor.save(&root).expect("saved");
    let found = oag_mod::search(std::slice::from_ref(&root));
    assert_eq!(found.len(), 1, "the written mod is found");
    assert_eq!(found[0].path, folder);
    let module = oag_mod::Mod::open(&folder).expect("opens");
    let installed = Installed::for_title(&[module], &[], title, &|_| false);
    assert!(installed.failed.is_empty(), "{:?}", installed.failed);
    let [custom]: [Custom; 1] = installed.campaigns.try_into().expect("one campaign");
    assert_eq!(custom.name, "Editor Run");
    let cells: Vec<_> = custom.grids[0].cells.iter().collect();
    assert_eq!(cells.len(), 3);
    for cell in cells {
        let at = cell.grid_coords().expect("a slot");
        assert_eq!(cell.name, format!("grid0_{}_{}", at.0, at.1));
        assert!(editor.choices().slots.contains(&at));
        let plan = launch::plan_cell_for(cell, "venom", ladder, |_, id| {
            catalogue
                .track(id)
                .map(oag_raceplay::catalogue::Track::entry_name)
        })
        .unwrap_or_else(|refusal| panic!("{}: {refusal}", cell.name));
        assert!(!plan.leg_entries.is_empty(), "{}", cell.name);
    }
    let first = custom.event(&custom.grids[0].cells[0].name).unwrap();
    assert!(first.open && first.team.is_some());
    // FURY's event reads back as an Eliminator carrying the rule set; the others carry none.
    let rules: Vec<_> = custom.grids[0]
        .cells
        .iter()
        .map(|cell| custom.event(&cell.name).unwrap().eliminator_rules)
        .collect();
    assert_eq!(
        rules,
        [None, None, Some(oag_title::eliminator::RuleSet::Fury)],
        "a Pulse title offers FURY as its last mode"
    );
    assert_eq!(
        custom.grids[0].cells[2].mode,
        oag_tables::race_campaign::Mode::Elimination
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_campaign_built_in_the_editor_launches_on_pulse() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    check_editor(oag_pulse::TITLE, &image);
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn a_campaign_built_in_the_editor_launches_on_ps2_pulse() {
    let Some(image) = oag_testdata::image("data/images/pulse-ps2-eu.chd") else {
        return;
    };
    check_editor(oag_pulse::TITLE, &image);
}

/// A grid filled from a seed through the editor's model on a disc: saved, found, compiled for
/// the title, and every one of its cells plans. The same seed fills the same grid, another seed
/// another, every class is inside the bounds, more than one class is drawn, and the campaign's
/// ramp reaches every original-driver cell as a rung that never steps down.
fn check_filled_editor(title: &'static oag_title::Title, source: &std::path::Path) {
    use oag_game::campaign::editor::{Editor, Setting};
    let (choices, catalogue) = editor_choices(title, source);
    let ladder = title
        .race
        .speed_classes
        .map_or(&[][..], |classes| classes.names);
    let slots = choices.slots.len();
    let root = oag_testdata::repo_root()
        .join("target")
        .join(format!("editor-fill-ground-truth-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let fill = |seed: u32| {
        let mut editor = Editor::new(choices.clone(), "Filled Run");
        editor.select_setting(Setting::Progression);
        editor.cycle_setting(1);
        editor.set_seed(seed);
        editor.fill();
        editor
    };
    let reference = fill(1).to_def().unwrap();
    assert_eq!(
        reference,
        fill(1).to_def().unwrap(),
        "the same seed, the same grid"
    );
    assert_ne!(
        reference,
        fill(2).to_def().unwrap(),
        "another seed, another grid"
    );
    let mut classes = std::collections::BTreeSet::new();
    for seed in [1, 2, 3] {
        let editor = fill(seed);
        let folder = editor.save(&root).expect("saved");
        let module = oag_mod::Mod::open(&folder).expect("opens");
        let installed = Installed::for_title(&[module], &[], title, &|_| false);
        assert!(
            installed.failed.is_empty(),
            "seed {seed}: {:?}",
            installed.failed
        );
        let [custom]: [Custom; 1] = installed.campaigns.try_into().expect("one campaign");
        let cells = &custom.grids[0].cells;
        assert_eq!(cells.len(), slots, "seed {seed}: every hex is filled");
        let mut level = 0;
        for cell in cells {
            assert!(
                ladder
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(&cell.class))
                    || cell.class == "Zone",
                "seed {seed} {}: class {}",
                cell.name,
                cell.class
            );
            classes.insert(cell.class.clone());
            let plan = launch::plan_cell_for(cell, "venom", ladder, |_, id| {
                catalogue
                    .track(id)
                    .map(oag_raceplay::catalogue::Track::entry_name)
            })
            .unwrap_or_else(|refusal| panic!("seed {seed} {}: {refusal}", cell.name));
            assert!(!plan.leg_entries.is_empty(), "seed {seed} {}", cell.name);
            let rung = custom
                .event(&cell.name)
                .unwrap()
                .level
                .expect("the ramp sets a rung");
            assert!(
                rung >= level,
                "seed {seed} {}: the ramp stepped down",
                cell.name
            );
            level = rung;
        }
        assert_eq!(level, 2, "seed {seed}: a ramp from medium ends on hard");
    }
    assert!(classes.len() > 1, "cells draw their own class: {classes:?}");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_grid_filled_from_a_seed_launches_on_pulse() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    check_filled_editor(oag_pulse::TITLE, &image);
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn a_grid_filled_from_a_seed_launches_on_ps2_pulse() {
    let Some(image) = oag_testdata::image("data/images/pulse-ps2-eu.chd") else {
        return;
    };
    check_filled_editor(oag_pulse::TITLE, &image);
}
