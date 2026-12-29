//! Eight craft, eight teams, off a real Wipeout HD / Fury disc image.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! just test-data
//! # or only this file:
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all hd_livery
//! ```
//!
//! # The counterpart of `livery_ground_truth.rs`, and why it is a second file
//!
//! The PSP test asserts the same feature on the same code, so on the face of it
//! this is a fixture swap. It is not, because the thing that was broken on HD is
//! upstream of everything that test covers: `race::load` read
//! `Data\Plugins\PI001\Definition.xml` whatever title it had opened, and HD
//! **names** its game plugin where the PSP titles number it. The read missed,
//! the roster came back empty, and `oag_race::roster::teams_for_slots` gave every slot the
//! player's team - which is exactly what a working grid looks like on a disc
//! that genuinely declares one team, so nothing failed and nothing said so.
//!
//! So what this file is really pinning is
//! [`oag_title::Title::plugin_definition`]: that the roster is read off the
//! *title's* own definition, and that HD's twelve declared teams reach the grid
//! as eight different craft.
//!
//! # Two things differ from the PSP grid, both of them the disc's
//!
//! - **The hulls come out of a `.rcsmodel`**, not out of the `.vex`, so a
//!   triangle count here exercises `mesh::rcs` rather than `mesh::build`.
//! - **The locators are in `Locators.vex`** beside the hull rather than in it,
//!   which is the sibling read `livery::locators` falls back to. There is no
//!   `shipboost.vex` on this disc under that name, so the plume half of the PSP
//!   test has no counterpart here and is deliberately not asserted.

use std::path::PathBuf;

use oag_raceplay as race;

fn image() -> Option<PathBuf> {
    oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso")
}

/// A single race, which is the mode that fields a grid.
fn load() -> Option<race::Loaded> {
    let image = image()?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        // Deliberately empty, exactly as in the PSP file: `load` then reads the
        // disc's own plugin definition, which is the path `--race`, a capture
        // and this test all take.
        opponent_teams: Vec::new(),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    for line in &loaded.report {
        println!("{line}");
    }
    Some(loaded)
}

/// What the disc declares, before a race is asked for anything.
///
/// Separate from the grid assertions because it is the fact the grid rests on,
/// and because a failure here says "the definition moved" where a failure below
/// says "the liveries did".
#[test]
#[ignore = "needs a disc image"]
fn the_disc_declares_twelve_teams_under_hds_own_plugin_name() {
    let Some(image) = image() else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("mounting the disc");
    let name = oag_hd::TITLE.plugin_definition;
    let blob = archives
        .read_name(name)
        .expect("the game plugin definition");
    let definition = oag_tables::fexml::text(&blob).expect("reading it as text");

    let teams = oag_raceplay::catalogue::teams(&definition);
    assert_eq!(
        teams.len(),
        12,
        "eight base teams and Fury's four, as `DATA00`'s copy declares them: {:?}",
        teams
            .iter()
            .map(|team| team.id.as_str())
            .collect::<Vec<_>>()
    );

    // Every declared id has to reach a real directory, or the roster is a list
    // of names rather than a grid. `location` is the disc's own spelling and
    // the ids are capitalised where the manifest stores them lowercase - the
    // PSARC lookup folds case, and this is what asserts that it does.
    for team in &teams {
        let ship = format!(r"{}\Ship.vex", team.location);
        assert!(
            archives.locate(&ship).is_some(),
            "{}: declared at {} and no ship there",
            team.id,
            team.location
        );
        assert!(
            archives
                .locate(&oag_tables::handling::entry_name(&team.id))
                .is_some(),
            "{}: declared and no handling stats",
            team.id
        );
    }

    // Pulse's name, on an HD source, finds nothing. This is the bug the field
    // exists for, asserted directly rather than inferred from an empty grid.
    assert!(
        archives
            .locate(oag_pulse::names::GAME_PLUGIN_DEFINITION)
            .is_none(),
        "Pulse's numbered plugin resolves here after all, which would make \
         `Title::plugin_definition` unnecessary rather than wrong"
    );
}

#[test]
#[ignore = "needs a disc image"]
fn every_grid_slot_gets_its_own_teams_hull() {
    let Some(loaded) = load() else {
        return;
    };
    assert_eq!(
        loaded.liveries.len(),
        oag_gameplay::MAX_SHIPS,
        "one livery per grid slot"
    );

    let teams: Vec<&str> = loaded
        .liveries
        .iter()
        .map(|livery| livery.team.as_str())
        .collect();
    let distinct: std::collections::BTreeSet<&&str> = teams.iter().collect();
    assert_eq!(
        distinct.len(),
        oag_gameplay::MAX_SHIPS,
        "the disc declares twelve teams and the grid is eight, so every slot \
         should fly its own: {teams:?}"
    );

    // HD swaps in a `shipwreck.vex` per team at state 4: every slot loads one that draws.
    for livery in &loaded.liveries {
        let wreck = livery
            .wreck
            .as_ref()
            .unwrap_or_else(|| panic!("{}: no wreck\n{}", livery.team, loaded.report.join("\n")));
        assert!(
            !wreck.model.indices.is_empty(),
            "{}: an empty wreck",
            livery.team
        );
    }

    // The feature, not the plumbing: eight *different models*. On this title
    // that also means eight `.rcsmodel` reads that each found their sibling -
    // a hull whose geometry file is missing draws nothing and reports it, and
    // would land here as a shared triangle count of zero.
    let shapes: std::collections::BTreeSet<usize> = loaded
        .liveries
        .iter()
        .map(|livery| livery.hull.indices.len() / 3)
        .collect();
    assert!(
        !shapes.contains(&0),
        "a hull drew no triangles at all, which is what a missing `.rcsmodel` \
         looks like: {:?}",
        loaded
            .liveries
            .iter()
            .map(|livery| (livery.team.as_str(), livery.hull.indices.len() / 3))
            .collect::<Vec<_>>()
    );
    assert!(
        shapes.len() >= 6,
        "the grid drew {} distinct hull(s) across eight teams, so most craft are \
         wearing somebody else's ship: {:?}",
        shapes.len(),
        loaded
            .liveries
            .iter()
            .map(|livery| (livery.team.as_str(), livery.hull.indices.len() / 3))
            .collect::<Vec<_>>()
    );
}

/// The other half of a livery, and the one a shared hull hid: each team's
/// exhaust hangs off *its own* nozzle - here read out of the `Locators.vex`
/// beside the hull rather than out of the hull itself.
#[test]
#[ignore = "needs a disc image"]
fn every_hull_carries_its_own_nozzle() {
    let Some(loaded) = load() else {
        return;
    };
    for livery in &loaded.liveries {
        assert!(
            livery.nozzle.is_some(),
            "{}: no Engine Flare locator, so this craft would burn nothing",
            livery.team
        );
        assert!(
            !livery.collision_fx.is_empty(),
            "{}: no Ship Collision Fx locators, so its sparks have no anchor",
            livery.team
        );
    }

    let nozzles: std::collections::BTreeSet<[u32; 3]> = loaded
        .liveries
        .iter()
        .filter_map(|livery| livery.nozzle)
        .map(|at| [at.x.to_bits(), at.y.to_bits(), at.z.to_bits()])
        .collect();
    assert!(
        nozzles.len() > 1,
        "all eight nozzles are at the same point, which is what a single shared \
         locator looks like: {:?}",
        loaded
            .liveries
            .iter()
            .map(|livery| (livery.team.as_str(), livery.nozzle))
            .collect::<Vec<_>>()
    );
}

/// The player flies what the player picked, whatever the grid does around them.
#[test]
#[ignore = "needs a disc image"]
fn slot_zero_is_the_team_the_options_asked_for() {
    let Some(image) = image() else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("mounting the disc");
    let blob = archives
        .read_name(oag_hd::TITLE.plugin_definition)
        .expect("the game plugin definition");
    let definition = oag_tables::fexml::text(&blob).expect("reading it as text");
    let teams = oag_raceplay::catalogue::teams(&definition);
    assert!(teams.len() > 1, "the disc declares more than one team");

    // The *last* team, so a pass could not come from it happening to be first.
    // On this disc that is one of Fury's four, which are also the four that live
    // in `DATA03` - the archive carrying no circuit at all.
    let chosen = teams.last().expect("a team").id.clone();
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        team: Some(chosen.clone()),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");

    assert_eq!(loaded.liveries[0].team, chosen, "slot 0 is the player's");
    assert!(
        loaded.liveries[1..]
            .iter()
            .all(|livery| livery.team != chosen),
        "the player's own team should not also be flown by an opponent: {:?}",
        loaded
            .liveries
            .iter()
            .map(|livery| livery.team.as_str())
            .collect::<Vec<_>>()
    );
}

/// Feisar's `SKIN1` (`Options::livery` `livery2`, what Ship Select's `@livery2` row writes)
/// races `Data\Ships\Feisar` with every texture its hull and its wreck name in `livery1` read
/// from `livery2`.
#[test]
#[ignore = "needs a disc image"]
fn feisars_skin1_races_its_hull_in_livery2() {
    let Some(image) = image() else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::TimeTrial,
        team: Some("Feisar".to_string()),
        livery: Some("livery2".to_string()),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let lines: Vec<&String> = loaded
        .report
        .iter()
        .filter(|line| line.contains("livery livery2"))
        .collect();
    assert_eq!(lines.len(), 2, "{:#?}", loaded.report);
    assert!(
        lines[0].starts_with("Feisar: livery livery2 replaces livery1 on 5 texture request(s)"),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].contains(
            "shipwreck.vex: Feisar: livery livery2 replaces livery1 on 2 texture request(s)"
        ),
        "{}",
        lines[1]
    );
}

/// Every HD-era model painted from a livery folder other than its directory's own finds every
/// texture its hull names there: the folder swap is the whole of a skin, on all twelve teams.
#[test]
#[ignore = "needs a disc image"]
fn every_hd_era_livery_folder_holds_what_its_hull_names() {
    let Some(image) = image() else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("mounting the disc");
    // Twelve teams: SKIN1, SKIN2 and chrome on the HD hull, chrome_c1 on the Fury one.
    assert_eq!(paint_every_livery(&mut archives, oag_hd::TITLE), 48);
}

/// [`every_hd_era_livery_folder_holds_what_its_hull_names`] on Omega's re-cooked hulls: the
/// same twelve teams' 48, plus `Tigron` and `VanUber`'s three skins each on their one directory.
#[test]
#[ignore = "needs the Omega extract"]
fn every_omega_livery_folder_holds_what_its_hull_names() {
    let Some(path) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    let mut archives = oag_omega::open(&path.display().to_string()).expect("opening Omega");
    assert_eq!(paint_every_livery(&mut archives, oag_omega::TITLE), 54);
}

/// The same on 2048's HD-era craft, so a 2048 skin reaches its hull and wreck too.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007/base"]
fn every_2048_livery_folder_holds_what_its_hull_names() {
    let Some(path) = oag_testdata::exact("data/extracted/vita/PCSF00007/base") else {
        return;
    };
    let mut archives = oag_2048::open(&path.display().to_string()).expect("opening 2048");
    assert_eq!(paint_every_livery(&mut archives, oag_2048::TITLE), 48);
}

/// Loads every re-liveried model of `title`'s definition as the player's craft and asserts the
/// swap answered at least one texture request and missed none. Returns how many it loaded.
fn paint_every_livery(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
) -> usize {
    let blob = archives
        .read_name(title.plugin_definition)
        .expect("the definition");
    let teams = race::catalogue::teams(&oag_tables::fexml::text(&blob).expect("expands"));
    let mut painted = 0;
    for team in &teams {
        let join = title.race.join_for(&team.id);
        let suffixes: Vec<&str> = title
            .race
            .team_variants_for(&team.id)
            .map_or(vec![""], |table| {
                table.variants.iter().map(|v| v.suffix).collect()
            });
        for (id, _) in team.model_variants(join, suffixes.iter().copied()) {
            let (suffix, Some(worn)) = oag_title::race::split_livery(&id) else {
                continue;
            };
            let craft = join.combine(&team.id, suffix);
            let own = team
                .model_for_directory(&join.combine(&team.location, suffix))
                .and_then(|model| model.texture_location.clone())
                .expect("the directory's own livery");
            let mut report = Vec::new();
            let wreck_read = title.looks.hull_wreck.applies(archives.layout.platform);
            let liveries = oag_livery::load(
                archives,
                std::slice::from_ref(&craft),
                &oag_livery::LoadContext {
                    store: Default::default(),
                    race: title.race,
                    mode: oag_race::Mode::TimeTrial,
                    flare: title.flare,
                    hull_overlay: false,
                    leach_overlay: false,
                    hull_shine: false,
                    hull_wreck: wreck_read,
                    absorb_shell: false,
                    own_shield: false,
                    zone_liveries: &[],
                    painted_field: false,
                    slot_paints: &[],
                    circuit_hull: None,
                    player_livery: Some(oag_livery::LiveryFolder {
                        own: &own,
                        worn,
                        fall_back: false,
                    }),
                },
                None,
                None,
                &[],
                &mut report,
            )
            .unwrap_or_else(|error| panic!("{craft} {worn}: {error:#}"));
            // The wreck rides the same pass: one per livery directory, where the title reads it.
            let wreck = liveries.first().and_then(|livery| livery.wreck.as_ref());
            assert_eq!(
                wreck.is_some_and(|wreck| !wreck.model.indices.is_empty()),
                wreck_read,
                "{craft} {worn}: the wreck\n{}",
                report.join("\n")
            );
            if wreck_read {
                // The wreck reads its own wrecked paint through the same folder.
                let line = report
                    .iter()
                    .find(|line| line.contains(&format!("shipwreck.vex: {craft}: livery {worn}")))
                    .unwrap_or_else(|| {
                        panic!(
                            "{craft} {worn}: the wreck kept its paint\n{}",
                            report.join("\n")
                        )
                    });
                assert!(line.contains(" replaces "), "{line}");
                assert!(!line.contains(" on 0 "), "{line}");
            }
            let line = report
                .iter()
                .find(|line| line.starts_with(&format!("{craft}: livery {worn}")))
                .unwrap_or_else(|| panic!("{craft} {worn}: no swap\n{}", report.join("\n")));
            assert!(line.contains(" replaces "), "{line}");
            assert!(!line.contains(" on 0 "), "{line}");
            painted += 1;
        }
    }
    painted
}

#[test]
#[ignore = "needs a disc image"]
fn hd_split_screen_seats_each_race_their_own_livery() {
    let Some(image) = image() else {
        return;
    };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("mounting the disc");
    seats_race_their_liveries(&image, &mut archives, oag_hd::TITLE);
}

#[test]
#[ignore = "needs the Omega extract"]
fn omega_split_screen_seats_each_race_their_own_livery() {
    let Some(path) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    let mut archives = oag_omega::open(&path.display().to_string()).expect("opening Omega");
    seats_race_their_liveries(&path, &mut archives, oag_omega::TITLE);
}

/// Two races with seated people: one team in three liveries plus a repeat of the player's, then
/// two teams. Each slot's hull is the one a lone craft of that team and livery gets, a repeated
/// pick shares the first slot's, and the livery is loaded for nobody else.
fn seats_race_their_liveries(
    source: &std::path::Path,
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
) {
    let pick = |team: &str, livery: Option<&str>| race::SeatPick {
        team: team.to_string(),
        hull_variant: None,
        skin: None,
        livery: livery.map(str::to_string),
    };
    let load = |team: &str, livery: Option<&str>, seat_picks: Vec<race::SeatPick>| {
        race::load(&race::Options {
            source: source.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::SingleRace,
            team: Some(team.to_string()),
            livery: livery.map(str::to_string),
            seat_picks,
            no_effects: true,
            ..race::Options::default()
        })
        .expect("loading the race")
    };
    let mut alone = |team: &str, livery: Option<&str>| {
        let liveries = oag_livery::load(
            archives,
            std::slice::from_ref(&team.to_string()),
            &oag_livery::LoadContext {
                store: Default::default(),
                race: title.race,
                mode: oag_race::Mode::SingleRace,
                flare: title.flare,
                hull_overlay: false,
                leach_overlay: false,
                hull_shine: false,
                hull_wreck: title.looks.hull_wreck.applies(archives.layout.platform),
                absorb_shell: false,
                own_shield: false,
                zone_liveries: &[],
                painted_field: false,
                slot_paints: &[],
                circuit_hull: None,
                player_livery: livery.map(|worn| oag_livery::LiveryFolder {
                    own: "livery1",
                    worn,
                    fall_back: false,
                }),
            },
            None,
            None,
            &[],
            &mut Vec::new(),
        )
        .expect("a lone craft");
        paint(&liveries[0])
    };

    let same = load(
        "Feisar",
        Some("livery2"),
        vec![
            pick("Feisar", Some("livery3")),
            pick("Feisar", None),
            pick("Feisar", Some("livery2")),
        ],
    );
    let slots: Vec<Vec<u64>> = same.liveries.iter().take(4).map(paint).collect();
    assert!(slots[0] != slots[1], "two skins of one team");
    assert!(
        slots[0] != slots[2] && slots[1] != slots[2],
        "a default seat"
    );
    assert!(slots[0] == alone("Feisar", Some("livery2")), "slot 0");
    assert!(slots[1] == alone("Feisar", Some("livery3")), "slot 1");
    assert!(slots[2] == alone("Feisar", None), "slot 2");
    assert!(slots[3] == slots[0], "slot 3 picked the player's livery");
    let wreck_of = |slot: usize| {
        let wreck = same.liveries[slot].wreck.as_ref().expect("a wreck each");
        model_texels(&[&wreck.model])
    };
    assert!(
        wreck_of(0) != wreck_of(2),
        "the default seat's wreck wears a skin"
    );
    assert!(
        wreck_of(1) != wreck_of(2),
        "seat 1's wreck wears the default paint"
    );
    let shared = "slot 3: Feisar, the same livery as slot 0";
    assert!(
        same.report.iter().any(|line| line.starts_with(shared)),
        "the repeat was loaded again: {:#?}",
        same.report
    );
    // What a second livery costs on the CPU: a second hull's texels, each texture counted once
    // however many slots name it.
    let distinct: std::collections::BTreeMap<_, _> = same.liveries[1]
        .hull
        .textures
        .iter()
        .flatten()
        .map(|texture| (std::sync::Arc::as_ptr(texture), texture.cpu_bytes()))
        .collect();
    println!(
        "{}: a second Feisar hull holds {} distinct texture(s), {} bytes of CPU texels",
        title.name,
        distinct.len(),
        distinct.values().sum::<u64>()
    );

    drop(same);

    let two = load("Assegai", None, vec![pick("Qirex", Some("livery2"))]);
    assert!(paint(&two.liveries[0]) == alone("Assegai", None), "slot 0");
    let seat = paint(&two.liveries[1]);
    assert!(seat == alone("Qirex", Some("livery2")), "slot 1");
    assert!(
        seat != alone("Qirex", None),
        "slot 1 kept the default paint"
    );
}

/// A hash of the texels of every texture a craft's hull and wreck bind, decoded: Omega's are
/// too large to keep seven copies of.
fn paint(livery: &oag_livery::Livery) -> Vec<u64> {
    let wreck = livery.wreck.as_ref().map(|wreck| &wreck.model);
    model_texels(
        &std::iter::once(&livery.hull)
            .chain(wreck)
            .collect::<Vec<_>>(),
    )
}

fn model_texels(models: &[&oag_mesh::mesh::Model]) -> Vec<u64> {
    use std::hash::{DefaultHasher, Hash as _, Hasher as _};
    let texels: Vec<u64> = models
        .iter()
        .flat_map(|model| model.textures.iter().flatten())
        .map(|texture| {
            let rgba = texture.to_rgba().expect("a decodable texture");
            assert!(!rgba.is_empty());
            let mut hasher = DefaultHasher::new();
            rgba.hash(&mut hasher);
            hasher.finish()
        })
        .collect();
    assert!(!texels.is_empty());
    texels
}
