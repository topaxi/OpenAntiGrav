//! Wipeout 2048's downloadable campaigns on the front end, against the real
//! packages: which tiles of the mode grid open a map, which cells launch and
//! onto which circuit, and that a source without the packages is untouched.
//!
//! **`#[ignore]`d and never run in CI.** It needs the decrypted EU and USA
//! packages under `data/extracted/vita/` (`PCSF00007`: base, patch, `dlc1`,
//! `dlc2`; `PCSA00015`: base, patch, `dlc1`). Run with `just test-data`. The
//! screen's own behaviour on a fixture is `oag-ui`'s
//! `frontend::tests::campaign_tiers`.
//!
//! The two campaigns are Wipeout HD's own `PI_Grid`s (`grid_00`..`grid_15`),
//! `grid0`..`grid7` tagged `Campaign="HD"` and the rest `"Fury"`; the package
//! that ships a campaign's circuits is the gate, so the base package alone
//! offers neither. `docs/formats/2048-dlc.md` has the census.

use std::path::{Path, PathBuf};

use oag_2048::campaign::tier;
use oag_2048::frontend::states as w2048;
use oag_game::boot;
use oag_gameplay::input::{Button, Input};
use oag_raceplay::campaign::launch::{self, CellPlan, Refusal};
use oag_tables::race_campaign::{Cell, Difficulty, Grid, Medal, Mode};
use oag_title::canvas_shape::TierGlyph;
use oag_ui::frontend::canvas_camera::{Camera, tile_face, tile_top};
use oag_ui::frontend::{self, Launch};
use oag_ui::pointer::Pointer;

fn package(name: &str) -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita")
        .join(name);
    if path.join("base/PSP2/data.psarc").exists() {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    println!("skipping: {} not present", path.display());
    None
}

/// The EU package with its two downloadable archives left out: real folders
/// holding links to the base archive and the patch's two, because the source
/// walk does not follow a linked folder.
struct WithoutPacks(oag_testdata::scratch::TempDir);

impl WithoutPacks {
    fn of(package: &Path) -> Self {
        let root = oag_testdata::scratch::dir("2048-dlc-menus-no-packs");
        for archive in [
            "base/PSP2/data.psarc",
            "patch-v104/PSP2/data1.psarc",
            "patch-v104/PSP2/data2.psarc",
        ] {
            let link = root.join(archive);
            std::fs::create_dir_all(link.parent().expect("a folder")).expect("a scratch folder");
            std::os::unix::fs::symlink(
                package
                    .join(archive)
                    .canonicalize()
                    .expect("a package archive"),
                link,
            )
            .expect("a link");
        }
        Self(root)
    }
}

fn options(source: &Path) -> boot::Options {
    boot::Options {
        language: Some("English".to_string()),
        source: source.display().to_string(),
        dlc: Vec::new(),
        leg: frontend::Leg::LogoFmv,
        movie: None,
        audio_cache: oag_source::cache::default_audio_cache_dir(),
        extent: oag_game::movie::Extent::Frames(oag_game::INTRO_FRAMES_NEEDED),
        no_video: true,
        find_texture_packs: None,
    }
}

/// A press and its release, the way the capture's `--press` gives one.
fn press(frontend: &mut frontend::Frontend, input: &mut Input, button: Button) {
    input.begin_frame(button.bit());
    frontend.update(1.0 / 60.0, input, None);
    input.begin_frame(0);
    frontend.update(1.0 / 60.0, input, None);
}

/// The whole boot, driven onto the mode grid on `source`.
fn on_the_grid(source: &Path) -> (frontend::Frontend, Input) {
    let mut frontend = boot::load(&options(source))
        .expect("the whole boot")
        .frontend;
    // The disc's own tiles: none of this build's rows stands on them.
    frontend.set_extra_tiles(Vec::new());
    let mut input = Input::new();
    for tick in 0..3600u32 {
        input.begin_frame(if tick.is_multiple_of(2) {
            Button::Cross.bit()
        } else {
            0
        });
        frontend.update(1.0 / 60.0, &mut input, None);
        if frontend.machine().is(w2048::GAME_MODE_CHOICE) {
            frontend.take_notes();
            return (frontend, input);
        }
    }
    panic!("never reached the mode grid");
}

/// Chooses the tile `steps` to the right of the single-player one; one press
/// confirms it (measured on Vita3K, `oag_ui::frontend::touch`).
fn choose(frontend: &mut frontend::Frontend, input: &mut Input, steps: usize) {
    for _ in 0..steps {
        press(frontend, input, Button::Right);
    }
    press(frontend, input, Button::Cross);
}

fn grid_of(name: &str) -> usize {
    name.trim_start_matches("grid")
        .split('_')
        .next()
        .and_then(|index| index.parse().ok())
        .unwrap_or_else(|| panic!("{name} is not a grid cell"))
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn both_packages_open_their_own_campaign_from_a_tile_each() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    for (steps, tile, grids, cells) in [(1, "FE_RC_HD", 0..8, 87), (2, "FE_RC_FURY", 8..16, 80)] {
        let (mut frontend, mut input) = on_the_grid(&eu);
        assert!(frontend.has_campaign_tier(tile));
        choose(&mut frontend, &mut input, steps);
        assert!(
            frontend.machine().is(w2048::NEW_FE_SHELL),
            "{tile} opens a map: {:#?}",
            frontend.take_notes()
        );
        assert_eq!(frontend.campaign_tile(), Some(tile));
        let events = frontend.campaign_events();
        assert_eq!(events.len(), cells, "{tile}: every cell of its grids");
        assert!(
            events
                .iter()
                .all(|event| grids.contains(&grid_of(&event.name))),
            "{tile}: only its own grids"
        );
        let first = frontend
            .selected_event()
            .expect("an event under the cursor")
            .name
            .clone();
        press(&mut frontend, &mut input, Button::Cross);
        press(&mut frontend, &mut input, Button::Cross);
        assert!(frontend.is_finished(), "{tile}: a cell launches");
        assert_eq!(frontend.launch(), Some(&Launch::Cell(first)));
    }
}

/// One tap on a mode tile leaves for its map: measured on Vita3K v1.04 with
/// both packs mounted, a single touch of the HD tile opened the HD campaign
/// and never left the tile marked to wait for the tick.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn one_tap_on_a_tile_opens_its_campaign() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    for (tile, at) in [("FE_RC_HD", (477.0, 162.0)), ("FE_RC_FURY", (659.0, 162.0))] {
        let (mut frontend, mut input) = on_the_grid(&eu);
        let tap = Pointer {
            at: Some(at),
            moved: true,
            clicked: true,
            ..Pointer::default()
        };
        assert!(frontend.pointer(&tap));
        input.begin_frame(0);
        frontend.update(1.0 / 60.0, &mut input, None);
        assert!(
            frontend.machine().is(w2048::NEW_FE_SHELL),
            "{tile}: one tap leaves: {:#?}",
            frontend.take_notes()
        );
        assert_eq!(frontend.campaign_tile(), Some(tile));
    }
}

#[test]
#[ignore = "needs data/extracted/vita/PCSA00015"]
fn the_usa_package_ships_the_hd_pack_alone_so_only_its_tile_opens() {
    let Some(usa) = package("PCSA00015") else {
        return;
    };
    let (mut frontend, mut input) = on_the_grid(&usa);
    assert!(frontend.has_campaign_tier("FE_RC_HD"));
    assert!(!frontend.has_campaign_tier("FE_RC_FURY"));
    choose(&mut frontend, &mut input, 1);
    assert_eq!(frontend.campaign_tile(), Some("FE_RC_HD"));
    assert_eq!(frontend.campaign_events().len(), 87);

    // Fury's package is absent, so the original hides its tile and the pad's
    // third stop is ADHOC: the greyed multiplayer tile is stepped over (`FUN_811241c2`).
    let (mut frontend, mut input) = on_the_grid(&usa);
    choose(&mut frontend, &mut input, 2);
    assert!(frontend.machine().is(w2048::COMMUNITY_ADHOC_CHECK));
    assert_eq!(frontend.campaign_tile(), None);
    assert_eq!(frontend.chosen_mode(), Some("FE_ADHOC"));
}

/// The circuits a menu lists on the USA package read their names where the
/// disc authors one: the ten of 2048's own off the campaign file's
/// `TrackDefinition` (`M_TRACKNAME` is the `PI_Track` id, `M_DISPLAYNAME` the
/// name), and the sixteen HD-lineage ones, which no authored link reaches a key
/// of the string table by, keep their ids. No copy of `entries.xml` names any
/// of the 26 by its bare id (`docs/formats/omega-status.md`, "2048 Vita's
/// circuit names").
#[test]
#[ignore = "needs data/extracted/vita/PCSA00015"]
fn the_ten_circuits_of_2048_show_their_names_and_the_rest_keep_their_ids() {
    let Some(usa) = package("PCSA00015") else {
        return;
    };
    let (shell, ..) = boot::load_shell(&options(&usa)).expect("the shell");
    assert_eq!(shell.tracks.len(), 26, "ten of 2048 and sixteen of HD");
    let label = |id: &str| {
        let track = shell
            .tracks
            .iter()
            .find(|track| track.id == id)
            .unwrap_or_else(|| panic!("{id} is not offered"));
        oag_raceplay::catalogue::label(track, &shell.circuit_names, &shell.strings, &shell.tracks)
    };
    for (id, name) in [
        ("square", "UNITY SQUARE"),
        ("mall", "QUEENS MALL"),
        ("park", "METRO PARK"),
        ("bridge", "CAPITAL REACH"),
        ("tower", "EMPIRE CLIMB"),
        ("arena", "ROCKWAY STADIUM"),
        ("subway", "SUBWAY"),
        ("cathedral", "DOWNTOWN"),
        ("sol", "SOL"),
        ("altima", "ALTIMA"),
    ] {
        assert_eq!(label(id), name, "{id}");
    }
    assert_eq!(shell.circuit_names.len(), 10, "only the ten are named");
    for track in shell.tracks.iter().skip(10) {
        assert_eq!(
            label(&track.id),
            track.id,
            "no table links {} to a name",
            track.id
        );
    }
    // What the track rows and the network screens print for them: the title's own alias table.
    let aliases = shell
        .title
        .front_end
        .expect("2048 has a front end")
        .card_track_aliases;
    let listed = |id: &str| {
        let track = shell.tracks.iter().find(|track| track.id == id);
        boot::tiers2048::list_name(
            aliases,
            track.unwrap_or_else(|| panic!("{id} is not offered")),
            &shell.circuit_names,
            &shell.strings,
            &shell.tracks,
        )
    };
    assert_eq!(listed("Anulpha_Pass"), "ANULPHA PASS");
    assert_eq!(listed("Anulpha_Pass_R"), "ANULPHA PASS REVERSE");
    assert_eq!(listed("Moa_Therma"), "MOA THERMA");
    for track in shell.tracks.iter().skip(10) {
        assert_ne!(listed(&track.id), track.id, "printed by its entry name");
    }
    println!(
        "ids kept: {}",
        shell
            .tracks
            .iter()
            .skip(10)
            .map(|t| t.id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
}

/// Without either package the original hides both campaign tiles and the
/// grid is one row of four: the pad's second stop is the multiplayer tile.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn without_either_package_the_tiles_are_hidden_and_no_map_opens() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let bare = WithoutPacks::of(&eu);
    let (shell, ..) = boot::load_shell(&options(&bare.0)).expect("the base package boots");
    assert!(shell.tiers.is_empty());
    let (mut frontend, mut input) = on_the_grid(&bare.0);
    assert!(!frontend.has_campaign_tier("FE_RC_HD"));
    assert!(!frontend.has_campaign_tier("FE_RC_FURY"));
    choose(&mut frontend, &mut input, 1);
    assert!(frontend.machine().is(w2048::COMMUNITY_ADHOC_CHECK));
    assert_eq!(frontend.campaign_tile(), None);
    assert_eq!(frontend.chosen_mode(), Some("FE_ADHOC"));
}

/// The cells of both campaigns and the plan each launches with, resolved the
/// way the session does: against the shell's own catalogue, which holds a
/// circuit only where its geometry is mounted.
struct Campaigns {
    shell: boot::Shell,
    archives: oag_assets::Archives,
    title: &'static oag_title::Title,
    tiers: Vec<boot::tiers2048::TierGrids>,
}

impl Campaigns {
    fn open(source: &Path) -> Self {
        let (shell, mut archives, title) = boot::load_shell(&options(source)).expect("the shell");
        let tiers = boot::tiers2048::read(&mut archives, &mut Vec::new());
        Self {
            shell,
            archives,
            title,
            tiers,
        }
    }

    /// `(campaign, grid, cell)`, HD's first.
    fn cells(&self) -> Vec<(&'static str, &Grid, &Cell)> {
        self.tiers
            .iter()
            .flat_map(|tier| {
                tier.grids.iter().flat_map(move |grid| {
                    grid.cells
                        .iter()
                        .map(move |cell| (tier.add_on.campaign, grid, cell))
                })
            })
            .collect()
    }

    fn plan(&self, cell: &Cell) -> Result<CellPlan, Refusal> {
        let ladder = self
            .title
            .race
            .speed_classes
            .map_or(&[][..], |classes| classes.names);
        launch::plan_cell_for(cell, "venom", ladder, |mode, id| {
            let list = if mode == oag_race::Mode::Zone {
                &self.shell.zone_tracks
            } else {
                &self.shell.tracks
            };
            list.iter()
                .find(|track| track.id == id)
                .map(oag_raceplay::catalogue::Track::entry_name)
        })
    }
}

/// Every cell either plans onto a `track.vex` the mounted packages hold, or is
/// refused for a mode this engine cannot run: never a circuit id that
/// resolves to nothing, which is what launching from a map would otherwise
/// find out one cell at a time.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn every_cell_plans_onto_a_held_circuit_or_is_refused_for_its_mode() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let campaigns = Campaigns::open(&eu);
    let (mut planned, mut detonator, mut refused, mut stranded) = (0, 0, Vec::new(), Vec::new());
    let mut rungs = 0;
    let counting = oag_2048::TITLE.campaign.counting_modes;
    let cells = campaigns.cells();
    assert_eq!(cells.len(), 87 + 80);
    for (campaign, _, cell) in &cells {
        match campaigns.plan(cell) {
            Ok(plan) => {
                planned += 1;
                if cell.mode.as_str() == oag_raceplay::campaign::DETONATOR_CELL_MODE {
                    detonator += 1;
                    assert_eq!(plan.mode, oag_race::Mode::Detonator, "{}", cell.name);
                    rungs += check_detonator_medal(cell, counting);
                }
                for entry in &plan.leg_entries {
                    if campaigns.archives.locate(entry).is_none() {
                        stranded.push(format!("{campaign} {}: {entry}", cell.name));
                    }
                }
            }
            Err(Refusal::Mode(mode)) => refused.push((*campaign, mode)),
            Err(other) => stranded.push(format!("{campaign} {}: {other}", cell.name)),
        }
    }
    assert!(stranded.is_empty(), "{stranded:#?}");
    assert_eq!((planned, detonator), (142 + 12 + 13, 12));
    assert_eq!(rungs, 12 * 3);
    assert!(
        refused.is_empty(),
        "every cell launches, Fury's NitroBattle as Zone Battle: {refused:?}"
    );
    check_cell_skill_scales(campaigns);
}

/// The opponents' skill scale each cell with a field resolves off its own circuit's stats file,
/// reversed ones off `stats_reversed.xml`: how many move off the `2.0` a tier race otherwise
/// flies, per campaign and rung (`docs/gameplay/ai.md`, the campaign skill section).
fn check_cell_skill_scales(mut campaigns: Campaigns) {
    let cells: Vec<(&'static str, Cell, CellPlan)> = campaigns
        .cells()
        .into_iter()
        .filter_map(|(campaign, _, cell)| {
            Some((campaign, cell.clone(), campaigns.plan(cell).ok()?))
        })
        .collect();
    let mut moved = std::collections::BTreeMap::new();
    let (mut fielded, mut unauthored) = (0, 0);
    let mut unauthored_circuits = std::collections::BTreeSet::new();
    let mut largest: Vec<(f32, String)> = Vec::new();
    for (campaign, cell, plan) in &cells {
        if !plan.mode.has_opponents() {
            continue;
        }
        fielded += 1;
        let entry = oag_raceplay::stats_entry(&plan.leg_entries[0]).expect("a stats entry");
        let blob = campaigns
            .archives
            .read_name(&entry)
            .expect("the stats file");
        let stats = oag_tables::track_stats::from_blob(&blob).expect("it parses");
        if !stats.authors_skill_levels {
            unauthored_circuits.insert(entry.clone());
        }
        for rung in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            let Some(scale) = launch_scale(cell, rung, &stats) else {
                unauthored += 1;
                continue;
            };
            if (scale - 2.0).abs() > 1e-3 {
                *moved.entry((*campaign, format!("{rung:?}"))).or_insert(0) += 1;
                largest.push((
                    (scale - 2.0).abs(),
                    format!(
                        "{campaign} {} {rung:?} {} {entry} {scale:.3}",
                        cell.name, cell.class
                    ),
                ));
            }
        }
    }
    // HD's 35 move on every rung, Fury's 52 on two and 50 on the third.
    assert_eq!((fielded, unauthored), (87, 0));
    let counts: Vec<_> = moved
        .iter()
        .map(|((campaign, rung), count)| (*campaign, rung.as_str(), *count))
        .collect();
    assert_eq!(
        counts,
        [
            ("Fury", "Easy", 52),
            ("Fury", "Hard", 50),
            ("Fury", "Medium", 52),
            ("HD", "Easy", 35),
            ("HD", "Hard", 35),
            ("HD", "Medium", 35),
        ]
    );
    largest.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    println!("cells with a field {fielded}, rungs with no skill {unauthored}, moved {moved:?}");
    println!("circuits authoring no curve: {unauthored_circuits:?}");
    for (_, line) in largest.iter().take(12) {
        println!("  {line}");
    }
}

fn launch_scale(
    cell: &Cell,
    rung: Difficulty,
    stats: &oag_tables::track_stats::TrackStats,
) -> Option<f32> {
    oag_raceplay::campaign::cell::skill_scale(cell, Some(rung), Some(stats))
}

/// A Detonator cell's medal is the score reached, compared `>=` against the rung's own targets
/// (the title's `counting_modes`): at, above and below each target gives the right tier. Returns
/// the rungs checked.
fn check_detonator_medal(cell: &Cell, counting: &[&str]) -> usize {
    let mut checked = 0;
    for rung in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
        let targets = cell.targets_for_difficulty(rung);
        let (gold, silver, bronze) = (targets.gold, targets.silver, targets.bronze);
        assert!(
            gold > silver && silver > bronze && bronze > 1,
            "{}",
            cell.name
        );
        let medal = |score: i64| cell.evaluate_medal_for_difficulty(score, rung, counting);
        let at = format!("{} {rung:?}", cell.name);
        assert_eq!(medal(gold), Some(Medal::Gold), "{at}");
        assert_eq!(medal(gold + 5000), Some(Medal::Gold), "{at}");
        assert_eq!(medal(gold - 1), Some(Medal::Silver), "{at}");
        assert_eq!(medal(silver), Some(Medal::Silver), "{at}");
        assert_eq!(medal(silver - 1), Some(Medal::Bronze), "{at}");
        assert_eq!(medal(bronze), Some(Medal::Bronze), "{at}");
        assert_eq!(medal(bronze - 1), None, "{at}");
        checked += 1;
    }
    checked
}

/// A cell on a reversed circuit races the pack's own reversed geometry, not
/// the forward track with a flag: `track_reversed.vex` in the same folder.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_cell_on_a_reversed_circuit_races_its_reversed_geometry() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let campaigns = Campaigns::open(&eu);
    let reversed: Vec<_> = campaigns
        .cells()
        .into_iter()
        .filter(|(_, _, cell)| cell.track.as_deref().is_some_and(|id| id.ends_with("_R")))
        .collect();
    assert!(
        !reversed.is_empty(),
        "the campaigns race circuits backwards"
    );
    for (_, _, cell) in reversed {
        let Ok(plan) = campaigns.plan(cell) else {
            continue;
        };
        let entry = &plan.leg_entries[0];
        assert!(
            entry.ends_with(r"\track_reversed.vex"),
            "{}: {entry}",
            cell.name
        );
        assert!(
            campaigns.archives.locate(entry).is_some(),
            "{}: {entry} is mounted",
            cell.name
        );
    }
}

/// The first node is the one HD's own campaign opens on: a race on Vineta K in
/// Venom, three laps, flown in the HD roster's `Feisar`.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_first_hd_cell_races_vineta_k_from_the_pack() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let campaigns = Campaigns::open(&eu);
    let (tier, _, cell) = boot::tiers2048::find(&campaigns.tiers, "grid0_3_1").expect("a cell");
    assert_eq!(tier.add_on.campaign, "HD");
    assert_eq!(tier.add_on.default_team, "Feisar");
    let plan = campaigns.plan(cell).expect("the first cell launches");
    assert_eq!(plan.mode, oag_race::Mode::SingleRace);
    assert_eq!(
        plan.leg_entries,
        [r"Data\art\published\DLC1\environments\Vineta_K\track.vex"]
    );
    assert_eq!(plan.class, "Venom");
    assert_eq!(plan.laps_override, Some(3));
}

/// What a grid is unlocked by is the grid's own authoring, the law HD's
/// campaign applies; a mode this build cannot race is closed whatever the
/// save holds, and `unlock_all` opens grids but not those.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_node_is_closed_by_an_unearned_grid_and_every_mode_races() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let campaigns = Campaigns::open(&eu);
    let records = oag_records::Store::default();
    let closed = |unlock_all: bool, name: &str| {
        boot::tiers2048::closed(&campaigns.tiers, &records, "2048", unlock_all, name)
    };
    let cells = campaigns.cells();
    let named = |wanted: &dyn Fn(&Grid, &Cell) -> bool| {
        cells
            .iter()
            .find(|(_, grid, cell)| wanted(grid, cell))
            .map(|(_, _, cell)| cell.name.clone())
    };

    let open = named(&|grid, cell| !grid.locked && campaigns.plan(cell).is_ok())
        .expect("a grid the campaign opens with");
    assert!(!closed(false, &open), "{open} is in an unlocked grid");

    let shut = named(&|grid, cell| grid.locked && campaigns.plan(cell).is_ok())
        .expect("a grid that waits on another");
    assert!(closed(false, &shut), "{shut} waits on points not earned");
    assert!(!closed(true, &shut), "--unlock-all opens it");

    // Every mode a cell names races, Zone Battle included.
    assert_eq!(named(&|_, cell| campaigns.plan(cell).is_err()), None);
}

/// Progress is reachable: a medal recorded under the campaign's own title key,
/// as the end of a race writes it, opens the grid its grid unlocks. A cell that
/// authors targets per rung only (Time Trial, Speed Lap, Zone) is judged at
/// `Medium`, which is what a launch with no rung falls back to, so points
/// accrue on those too.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn medals_earned_on_one_grid_open_the_next() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let campaigns = Campaigns::open(&eu);
    let key = oag_records::campaign_title(campaigns.title, campaigns.shell.platform);
    let mut records = oag_records::Store::default();
    let cells = campaigns.cells();
    let (shut_grid, target) = campaigns
        .tiers
        .iter()
        .flat_map(|tier| &tier.grids)
        .find_map(|grid| grid.locked.then_some((grid, grid.unlock_grid.as_deref()?)))
        .expect("a grid that waits on another");
    let behind = cells
        .iter()
        .find(|(_, grid, cell)| grid.name == shut_grid.name && campaigns.plan(cell).is_ok())
        .map(|(_, _, cell)| cell.name.clone())
        .expect("a raceable cell behind it");
    let timed = cells
        .iter()
        .find(|(_, _, cell)| cell.mode == oag_tables::race_campaign::Mode::TimeTrial)
        .map(|(_, _, cell)| *cell)
        .expect("a Time Trial cell");
    assert_eq!(
        timed.evaluate_medal_for_difficulty(
            1,
            oag_tables::race_campaign::Difficulty::Medium,
            oag_2048::TITLE.campaign.counting_modes
        ),
        Some(oag_tables::race_campaign::Medal::Gold),
        "{} authors its targets per rung and is judged at Medium",
        timed.name
    );
    let closed = |records: &oag_records::Store| {
        boot::tiers2048::closed(&campaigns.tiers, records, &key, false, &behind)
    };
    assert!(closed(&records), "{behind} waits on {target}");

    for (_, grid, cell) in &cells {
        if grid.name.eq_ignore_ascii_case(target) {
            records.record_campaign(&key, &cell.name, Some(oag_records::Medal::Gold), None);
        }
    }
    assert!(
        !closed(&records),
        "three gold on every cell of {target} opens {}",
        shut_grid.name
    );
}

/// The label of each group the map's wordmarks are cut from - eight HD, then
/// eight Fury, in the file's order - sits where the nodes this places for its
/// grid start: its bottom edge within one canvas unit of the grid's first row,
/// and over the columns the grid spans. The projection's scale, bias and
/// offsets are read off the executable's immediates; this is the file's own
/// layout agreeing with them for all sixteen grids.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn each_groups_label_sits_over_the_first_row_of_its_grids_nodes() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let mut campaigns = Campaigns::open(&eu);
    let blob = campaigns
        .archives
        .read_name(r"Data\Plugins\Frontend\NEWGUI\Definition.xml")
        .expect("the front end's own definition");
    let xml = oag_tables::fexml::text(&blob).expect("expanded");
    let labels = group_labels(&xml);
    assert_eq!(labels.len(), 16, "eight HD and eight Fury wordmarks");

    let mut by_grid: Vec<(usize, Vec<(u32, u32)>)> = Vec::new();
    for (_, _, cell) in campaigns.cells() {
        let index = grid_of(&cell.name);
        let node = tier::NODES
            .node(index, cell.grid_coords().expect("a grid cell"))
            .expect("a row");
        match by_grid.iter_mut().find(|(i, _)| *i == index) {
            Some((_, nodes)) => nodes.push(node),
            None => by_grid.push((index, vec![node])),
        }
    }
    by_grid.sort_by_key(|(index, _)| *index);
    assert_eq!(by_grid.len(), 16);
    for ((index, nodes), (name, x, y, width, height)) in by_grid.iter().zip(&labels) {
        let top = nodes.iter().map(|n| n.1).min().expect("a node");
        let left = nodes.iter().map(|n| n.0).min().expect("a node");
        let right = nodes.iter().map(|n| n.0).max().expect("a node");
        assert!(
            (y + height).abs_diff(top) <= 1,
            "grid{index} {name}: label bottom {} against first row {top}",
            y + height
        );
        assert!(
            *x <= right && x + width >= left,
            "grid{index} {name}: label {x}..{} against columns {left}..{right}",
            x + width
        );
    }
}

/// The first grid of each campaign, against the original's frame (Vita3K, EU
/// v1.04, both packs, 960x544; `docs/formats/2048-dlc.md`, "The honeycomb"):
/// the face centres it drew (flat top edge midpoint where nothing covers it,
/// else the left vertex plus half of the face), and a hexagon 119 px wide at a 91 px column pitch.
/// The map's scroll is not part of the claim, so the two sets are compared
/// about their means.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_first_grid_of_each_campaign_is_the_originals_honeycomb() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    type Faces = &'static [(f32, f32)];
    let uplift: Faces = &[
        (329.5, 437.0),
        (420.5, 390.0),
        (514.5, 344.0),
        (509.0, 437.0),
        (599.5, 390.0),
        (693.5, 344.0),
    ];
    let blitzed: Faces = &[
        (514.0, 296.0),
        (507.5, 390.0),
        (599.5, 343.0),
        (595.5, 437.0),
        (693.0, 296.0),
        (686.5, 390.0),
        (682.0, 485.0),
    ];
    for (steps, grid, theirs) in [(1, 0, uplift), (2, 8, blitzed)] {
        let (mut frontend, mut input) = on_the_grid(&eu);
        choose(&mut frontend, &mut input, steps);
        let camera = Camera::scrolled((0.0, 0.0));
        let mut ours: Vec<(f32, f32)> = frontend
            .campaign_events()
            .iter()
            .filter(|event| grid_of(&event.name) == grid)
            .map(|event| camera.project(tile_top((event.x, event.y))))
            .collect();
        assert_eq!(ours.len(), theirs.len(), "grid{grid}");
        let mean = |points: &[(f32, f32)]| {
            let n = points.len() as f32;
            points
                .iter()
                .fold((0.0, 0.0), |sum, p| (sum.0 + p.0 / n, sum.1 + p.1 / n))
        };
        let (a, b) = (mean(&ours), mean(theirs));
        for point in &mut ours {
            *point = (point.0 - a.0 + b.0, point.1 - a.1 + b.1);
        }
        for want in theirs {
            let near = ours
                .iter()
                .map(|p| (p.0 - want.0).hypot(p.1 - want.1))
                .fold(f32::INFINITY, f32::min);
            assert!(
                near <= 3.0,
                "grid{grid}: nothing within 5 px of {want:?}, nearest {near}: {ours:?}"
            );
        }
        let ratio = tile_face().0 / 91.0;
        assert!((ratio - 1.31).abs() < 0.02, "width over pitch {ratio}");
    }
}

/// `(name, x, y, width, height)` of the group wordmarks: the `<CanvasLabel>`s
/// named `<Group>Label`, which no trophy (`Trophy-2048-2-3`) or ship unlock
/// shares a spelling with, in file order.
fn group_labels(xml: &str) -> Vec<(String, u32, u32, u32, u32)> {
    const OPEN: &str = "<CanvasLabel name=\"";
    let mut labels = Vec::new();
    let mut rest = xml;
    while let Some(at) = rest.find(OPEN) {
        rest = &rest[at + OPEN.len()..];
        let Some(end) = rest.find('"') else { break };
        let name = &rest[..end];
        let Some(values) = rest.find("<Values ") else {
            break;
        };
        let values = &rest[values..];
        let values = &values[..values.find('>').unwrap_or(values.len())];
        let field = |key: &str| -> Option<u32> {
            let start = values.find(&format!("{key}=\""))? + key.len() + 2;
            values[start..].split('"').next()?.parse().ok()
        };
        if let (Some(group), Some(x), Some(y), Some(width), Some(height)) = (
            name.strip_suffix("Label"),
            field("x"),
            field("y"),
            field("width"),
            field("height"),
        ) && !group.contains('-')
        {
            labels.push((group.to_string(), x, y, width, height));
        }
    }
    labels
}

/// An HD or Fury event's card titles its circuit through the executable's
/// track alias table, one key per direction: `VINETA K` for `Vineta_K` (not the
/// id the card drew before), the reverse through its own `09_Track`, and
/// `THE AMPHISEUM` for `Amphiseum` (`docs/ghidra/functions/vita-2048-eu-v104/
/// circuit-name-key.md`, "The card's key: the track alias table"). The ten of
/// 2048's own keep their `SP.xml` names, which this table does not touch.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn an_hd_event_card_titles_its_circuit_by_the_alias_key_per_direction() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let mut campaigns = Campaigns::open(&eu);
    let aliases = campaigns
        .title
        .front_end
        .expect("a front end")
        .card_track_aliases;
    assert_eq!(aliases.len(), 28, "the DLC rows of the alias table");
    let events: Vec<&frontend::MapEvent> = campaigns
        .shell
        .tiers
        .iter()
        .flat_map(|tier| &tier.events)
        .collect();
    assert_eq!(events.len(), 87 + 80, "an event per cell");
    let title_of = |cell: &Cell| {
        let event = events
            .iter()
            .find(|event| event.name == cell.name)
            .unwrap_or_else(|| panic!("{} has no event", cell.name));
        event.card.title.as_str()
    };
    for (circuit, key, name) in [
        ("Vineta_K", "01_Track", "VINETA K"),
        ("Anulpha_Pass", "08_Track", "ANULPHA PASS"),
        ("Amphiseum", "19_Track", "THE AMPHISEUM"),
        ("Amphiseum_R", "20_Track", "THE AMPHISEUM"),
        ("Talons_Junction_R", "18_Track", "TALON'S JUNCTION"),
    ] {
        assert_eq!(
            oag_title::track_alias::key_for(aliases, circuit),
            Some(key),
            "{circuit}'s own key"
        );
        let cell = campaigns
            .cells()
            .into_iter()
            .map(|(_, _, cell)| cell)
            .find(|cell| cell.track.as_deref() == Some(circuit))
            .unwrap_or_else(|| panic!("no cell races {circuit}"));
        assert_eq!(title_of(cell), name, "{circuit}'s card, cell {}", cell.name);
    }
    // No cell races the first eight circuits reversed, so a reverse is read
    // through the same function on a copy of a cell turned round: its own row
    // and key, and no `FE_REVERSE` word after the name.
    let (_, _, forward) = campaigns
        .cells()
        .into_iter()
        .find(|(_, _, cell)| cell.track.as_deref() == Some("Vineta_K"))
        .expect("a Vineta K cell");
    let mut turned = forward.clone();
    turned.track = Some("Vineta_K_R".to_string());
    assert_eq!(
        oag_title::track_alias::key_for(aliases, "Vineta_K_R"),
        Some("09_Track")
    );
    assert_eq!(
        boot::tiers2048::card_title(&turned, "ignored", aliases, &campaigns.shell.strings),
        "VINETA K"
    );
    every_cell_card_carries_its_target_page(&campaigns, &events);
    every_cell_node_is_painted_as_the_tier_painter_does(&campaigns, &events);
    every_cell_emblem_has_a_clear_background(&mut campaigns.archives, &events);
    // The game list asks the same table by circuit id, and leaves 2048's own ten
    // to their picker names rather than answering for them.
    let strings = &campaigns.shell.strings;
    assert_eq!(
        boot::tiers2048::alias_title(aliases, "Metropia_R", strings).as_deref(),
        Some("METROPIA")
    );
    assert_eq!(
        boot::tiers2048::alias_title(aliases, "Tech_De_Ra", strings).as_deref(),
        Some("TECH DE RA")
    );
    assert_eq!(
        boot::tiers2048::alias_title(aliases, "square", strings),
        None
    );
    let cells_of_both = campaigns.cells();
    let mut keyed = 0;
    for (_, _, cell) in &cells_of_both {
        let Some(id) = cell.track.as_deref() else {
            continue;
        };
        if oag_title::track_alias::key_for(aliases, id).is_some() {
            keyed += 1;
            assert_ne!(title_of(cell), id, "{} still draws the id", cell.name);
            assert!(
                !title_of(cell).contains("_Track") && !title_of(cell).contains('_'),
                "{} draws {:?}",
                cell.name,
                title_of(cell)
            );
        }
    }
    assert!(keyed > 100, "{keyed} cells race an HD-lineage circuit");
    // Every circuit a cell of either pack races, a tournament's rounds
    // included, has a row, so no pack card falls back to an id.
    let unkeyed: std::collections::BTreeSet<&str> = cells_of_both
        .iter()
        .flat_map(|(_, _, cell)| {
            cell.track
                .iter()
                .map(String::as_str)
                .chain(cell.tournament_tracks.iter().map(String::as_str))
        })
        .filter(|id| oag_title::track_alias::key_for(aliases, id).is_none())
        .collect();
    assert!(unkeyed.is_empty(), "no alias row for {unkeyed:?}");
}

/// Every node is the original's hexagon button with fill 4 round it and its
/// mode's glyph, and both campaigns' badge strips show the HD Feisar craft
/// (`campaign-map-projection.md`, "The downloadable campaigns' nodes").
fn every_cell_node_is_painted_as_the_tier_painter_does(
    campaigns: &Campaigns,
    events: &[&frontend::MapEvent],
) {
    let cells = campaigns.cells();
    for event in events {
        let (_, _, cell) = cells
            .iter()
            .find(|(_, _, cell)| cell.name == event.name)
            .unwrap_or_else(|| panic!("{}: no cell", event.name));
        let expected = match &cell.mode {
            Mode::Race | Mode::Head2Head => TierGlyph::SingleRace,
            Mode::Tournament => TierGlyph::Tournament,
            Mode::TimeTrial => TierGlyph::TimeTrial,
            Mode::SpeedLap => TierGlyph::SpeedLap,
            Mode::Zone => TierGlyph::Zone,
            Mode::Elimination => TierGlyph::Elimination,
            Mode::Other(name) if name == "NitroBattle" => TierGlyph::ZoneBattle,
            Mode::Other(name) if name == "Detonator" => TierGlyph::Detonator,
            other => panic!("{}: {other} is not authored", event.name),
        };
        let look = event.tier.expect(&event.name);
        assert_eq!((look.glyph, look.ring), (expected, 4), "{}", event.name);
        assert_eq!(event.shape.name, "hexagon", "{}", event.name);
    }
    for tier in &campaigns.shell.tiers {
        assert_eq!(
            tier.emblems
                .map(|names| names.map(|name| name.ends_with("HD_Feisar.gtf"))),
            Some([true, false]),
            "{}",
            tier.tile
        );
    }
}

/// Every cell's card is a grid cell's: a target page and no line under the title
/// (`campaign-event-card.md`, "The grid cell's card"), at every difficulty, opening on the
/// profile's default (`Easy`, "The rung").
fn every_cell_card_carries_its_target_page(campaigns: &Campaigns, events: &[&frontend::MapEvent]) {
    for event in events {
        let targets = event.card.target.as_ref().expect(&event.name);
        assert_eq!(targets.rung, 0, "{}", event.name);
        assert_eq!(event.card.kind_label, None, "{}", event.name);
    }
    let target = |mode: &Mode| {
        let (_, _, cell) = campaigns
            .cells()
            .into_iter()
            .find(|(_, _, cell)| cell.mode == *mode)
            .unwrap_or_else(|| panic!("no {mode} cell"));
        let event = events
            .iter()
            .find(|event| event.name == cell.name)
            .expect("an event per cell");
        event
            .card
            .target
            .as_ref()
            .expect("a target page")
            .shown()
            .clone()
    };
    let race = events
        .iter()
        .find(|event| event.name == "grid0_3_1")
        .and_then(|event| event.card.target.as_ref())
        .expect("Vineta K's race");
    for (rung, word, badge, art) in [
        (0, "NOVICE", "novice", "easy"),
        (1, "SKILLED", "skilled", "medium"),
        (2, "ELITE", "elite", "hard"),
    ] {
        let race = &race.rungs[rung];
        assert_eq!(race.title, format!("TARGET ({word})"));
        assert_eq!(
            race.badge,
            format!(r"Data\FE\NewImages\callout\HD_target_{badge}.gtf")
        );
        assert_eq!(
            race.medals[0].0,
            format!(r"Data\FE\NewImages\callout\HD_gold_{art}.gtf")
        );
    }
    let race = race.shown();
    assert_eq!(race.mode_icon, r"Data\FE\NewImages\callout\Race_HDMode.gtf");
    let values: Vec<&str> = race
        .medals
        .iter()
        .map(|(_, value)| value.as_str())
        .collect();
    assert_eq!(values, ["1ST", "2ND", "3RD"]);
    let lap = target(&Mode::SpeedLap);
    assert!(lap.title.starts_with("TARGET LAP TIME"), "{}", lap.title);
    assert_eq!(lap.medals[0].1.matches('.').count(), 2, "{:?}", lap.medals);
    let zone = target(&Mode::Zone);
    assert!(zone.medals[0].1.ends_with("ZONES"), "{:?}", zone.medals);
}

/// The card's emblem is the white-on-clear picture the original's table names
/// (`campaign-event-card.md`, "The grid cell's card"): its corner texel is clear, where the
/// plain `TrackSelectEmblem` of most circuits is a square at `6/255`.
fn every_cell_emblem_has_a_clear_background(
    archives: &mut oag_assets::Archives,
    events: &[&frontend::MapEvent],
) {
    let mut seen = std::collections::BTreeSet::new();
    for event in events {
        let Some(name) = &event.card.emblem else {
            continue;
        };
        if !seen.insert(name.clone()) {
            continue;
        }
        let (_, blob) = archives.read_texture(name).expect(name);
        let rgba = oag_texture::decode::decode_sniffed(&blob)
            .expect(name)
            .into_top_down_rgba();
        assert_eq!(rgba[3], 0, "{name}");
    }
    assert!(seen.len() >= 16, "{} emblems", seen.len());
}

/// Each pack map opens where the original's frames of a fresh campaign show it
/// (`data/reference/vita-2048-map/dlc-hd-map.png`, `dlc-fury-map.png`): the
/// expected centres are top faces read off those frames (left and right edge,
/// top edge and bottom edge), not this build's arithmetic
/// (`campaign-map-projection.md`, "The downloadable campaigns' opening view").
/// Opening them as the single-player map does leaves every tile about 75 px high.
/// The tolerance covers a 3.3 px residual in `x` on the HD map (cause unread).
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_pack_maps_open_with_their_tiles_where_the_original_draws_them() {
    let Some(eu) = package("PCSF00007") else {
        return;
    };
    let prism = oag_ui::frontend::canvas_prism::layout(&oag_title::canvas_shape::HEXAGON);
    for (steps, tile, expected) in [
        (1, "FE_RC_HD", [(694.0, 345.0), (331.5, 440.0)]),
        (2, "FE_RC_FURY", [(509.0, 392.0), (684.0, 488.0)]),
    ] {
        let (mut frontend, mut input) = on_the_grid(&eu);
        choose(&mut frontend, &mut input, steps);
        assert_eq!(frontend.campaign_tile(), Some(tile));
        // The prism's picture is anchored on the middle of the top face, one
        // texel in from the picture's edge.
        let centres: Vec<(f32, f32)> = frontend
            .draw_list()
            .iter()
            .filter_map(|draw| match draw {
                frontend::Draw::Sprite { rect, uv, .. }
                    if (uv[2], uv[3]) == (prism.size.0 as f32 - 2.0, prism.size.1 as f32 - 2.0) =>
                {
                    Some((
                        rect[0] - 1.0 + prism.anchor.0,
                        rect[1] - 1.0 + prism.anchor.1,
                    ))
                }
                _ => None,
            })
            .collect();
        for want in expected {
            let off = centres
                .iter()
                .map(|at| (at.0 - want.0).abs().max((at.1 - want.1).abs()))
                .fold(f32::INFINITY, f32::min);
            assert!(
                off <= 3.5,
                "{tile}: no tile within 3.5 px of {want:?} (nearest is {off} px off): {centres:?}"
            );
        }
    }
}

/// The two thumbs' `(start, length)` in viewport pixels, down the right edge
/// then along the bottom one, measured off the original's 960x544 frames:
/// `2048-frontend/13` (the view that opens on `2048 - Event 4`),
/// `vita-2048-map/dlc-hd-map` and `dlc-fury-map` under `data/reference/`.
type FrameThumbs = (Option<&'static str>, [(f32, f32); 2]);
const FRAME_THUMBS: [FrameThumbs; 3] = [
    (None, [(95.0, 102.0), (142.0, 177.0)]),
    (Some("FE_RC_HD"), [(0.0, 145.0), (90.0, 252.0)]),
    (Some("FE_RC_FURY"), [(16.0, 174.0), (43.0, 244.0)]),
];

#[test]
#[ignore = "needs data/extracted/vita"]
fn the_scroll_thumbs_stand_where_the_original_frames_show_them() {
    let Some(source) = package("PCSF00007") else {
        return;
    };
    let mut seen = Vec::new();
    for steps in 0..3 {
        let (mut frontend, mut input) = on_the_grid(&source);
        let idle = |frontend: &mut frontend::Frontend, input: &mut Input, ticks: u32| {
            for _ in 0..ticks {
                input.begin_frame(0);
                frontend.update(1.0 / 60.0, input, None);
            }
        };
        idle(&mut frontend, &mut input, 60);
        choose(&mut frontend, &mut input, steps);
        idle(&mut frontend, &mut input, 240);
        let tile = frontend.campaign_tile().map(str::to_owned);
        if tile.is_none() {
            assert!(frontend.select_campaign_event("2048 - Event 4"));
        }
        let (_, frame) = FRAME_THUMBS
            .iter()
            .find(|(name, _)| *name == tile.as_deref())
            .unwrap_or_else(|| panic!("no frame for tile {tile:?}"));
        let [down, across] = frontend.map_scroll_thumbs().expect("thumbs");
        for (got, (start, length)) in [(down[1], down[3]), (across[0], across[2])]
            .into_iter()
            .zip(*frame)
        {
            assert!(
                (got.0 - start).abs() <= 2.0 && (got.1 - length).abs() <= 2.0,
                "{tile:?}: {got:?} for ({start}, {length})"
            );
        }
        seen.push(tile);
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 3, "each map was looked at once");
}

/// The campaign maps' scroll thumbs, on the base map and both packs'. Their law is checked against
/// the original's frames in `oag_ui::frontend::map_scroll_bars`; no frame of an original HD or Fury
/// map exists.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn every_campaign_map_draws_its_scroll_thumbs() {
    let Some(source) = package("PCSF00007") else {
        return;
    };
    for steps in 0..3 {
        let (mut frontend, mut input) = on_the_grid(&source);
        let idle = |frontend: &mut frontend::Frontend, input: &mut Input, ticks: u32| {
            for _ in 0..ticks {
                input.begin_frame(0);
                frontend.update(1.0 / 60.0, input, None);
            }
        };
        idle(&mut frontend, &mut input, 60);
        choose(&mut frontend, &mut input, steps);
        idle(&mut frontend, &mut input, 240);
        assert!(frontend.machine().is(w2048::NEW_FE_SHELL), "tile {steps}");
        let [down, across] = frontend
            .map_scroll_thumbs()
            .unwrap_or_else(|| panic!("tile {steps} has no thumbs"));
        let drawn = |thumb: [f32; 4]| {
            let space = frontend.space().size;
            let scale = (space.0 / 960.0, space.1 / 544.0);
            frontend.draw_list().iter().any(|draw| {
                matches!(draw, frontend::Draw::Fill { rect, .. }
                    if (rect[0] - thumb[0] * scale.0).abs() < 0.5
                        && (rect[1] - thumb[1] * scale.1).abs() < 0.5)
            })
        };
        assert!(drawn(down) && drawn(across), "tile {steps} draws no thumbs");
    }
}
