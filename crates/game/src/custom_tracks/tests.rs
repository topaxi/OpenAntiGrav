// Tests index several parallel slot arrays with one slot; clippy 1.100 flags that.
#![allow(clippy::needless_range_loop)]

use super::*;
use oag_raceplay::foreign::survey::Kind;

fn listing(title: &str, problem: Option<&str>) -> Listing {
    Listing {
        path: PathBuf::from(format!("/tracks/{title}.wtrk")),
        id: format!("foreign:{title}"),
        title: title.to_string(),
        author: None,
        host: None,
        titles: Vec::new(),
        kind: Kind::Workshop,
        previews: Vec::new(),
        tags: Vec::new(),
        problem: problem.map(str::to_string),
    }
}

fn scanned(listings: Vec<Listing>) -> Scan {
    Scan {
        files: listings.iter().map(|l| l.path.clone()).collect(),
        mod_files: Vec::new(),
        listings,
        task: None,
        begun: true,
        cache_file: None,
        held: Default::default(),
    }
}

#[test]
fn a_file_that_will_not_load_is_listed_unusable_with_its_reason_and_never_raced() {
    let scan = scanned(vec![
        listing("Good", None),
        listing("Bad", Some("not a Workshop Track (Version 1)")),
    ]);
    let strings = StringTable::default();
    let choices = scan.choices(&strings);
    assert_eq!(choices.len(), 2, "a broken file is not hidden");
    assert_eq!(choices[0].unavailable, None);
    assert_eq!(
        choices[1].unavailable.as_deref(),
        Some("not a Workshop Track (Version 1)")
    );
    assert_eq!(choices[0].label, "GOOD (WORKSHOP)");
    assert!(scan.raceable(&choices[0].value).is_ok());
    let refused = scan.raceable(&choices[1].value).unwrap_err();
    assert!(
        refused.contains("Bad") && refused.contains("not a Workshop Track"),
        "{refused}"
    );
}

#[test]
fn a_long_title_is_cut_to_fit_and_a_known_author_is_named() {
    let mut long = listing("Gare d'Europa (WipEout2097)", None);
    let text = label(&long);
    assert_eq!(text, "GARE D'EUROPA.. (WORKSHOP)");
    assert!(text.chars().count() <= ROW_WIDTH);
    long.title = "Oval".to_string();
    long.author = Some("Someone".to_string());
    assert_eq!(label(&long), "OVAL BY SOMEONE (WORKSHOP)");
}

#[test]
fn a_value_the_scan_never_found_is_not_a_track() {
    let scan = scanned(vec![listing("Good", None)]);
    assert!(scan.raceable("/elsewhere/other.wtrk").is_err());
}

#[test]
fn files_still_being_read_are_rows_that_cannot_start() {
    let mut scan = scanned(Vec::new());
    scan.files = vec![PathBuf::from("/tracks/lion.wtrk")];
    scan.task = Some(Task::spawn("test", Vec::new));
    scan.begun = true;
    let choices = scan.choices(&StringTable::default());
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].label, "LION.WTRK");
    assert!(choices[0].unavailable.is_some());
    // Finished with nothing listed: still no track to race.
    while !scan.poll() {
        std::thread::yield_now();
    }
    assert!(scan.raceable("/tracks/lion.wtrk").is_err());
}

static NOT_HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../trackfile/tests/fixtures/oval.track.toml")
}

fn scratch(name: &str) -> oag_testdata::scratch::TempDir {
    let dir = oag_testdata::scratch::dir(&format!("custom-tracks-{name}"));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A directory holding only the committed fixture track, so a scan of it finds
/// exactly one file.
fn lone_fixture(name: &str) -> oag_testdata::scratch::TempDir {
    let dir = scratch(name);
    let from = fixture();
    let from = from.parent().unwrap();
    for file in ["oval.track.toml", "oval.glb"] {
        std::fs::copy(from.join(file), dir.join(file)).unwrap();
    }
    dir
}

fn finish(scan: &mut Scan) {
    while !scan.poll() {
        std::thread::yield_now();
    }
}

#[test]
fn nothing_is_read_until_the_scan_is_begun() {
    let dir = lone_fixture("lazy");
    let mut scan = Scan::new(&[dir.to_path_buf()], &[], None);
    assert!(!scan.is_empty(), "the file is found by its directory read");
    assert!(scan.task.is_none(), "no thread before begin");
    assert!(!scan.is_settled());
    assert!(!scan.poll());
    let rows = scan.choices(&StringTable::default());
    assert_eq!(rows.len(), 1);
    assert!(rows[0].unavailable.is_some(), "a row that cannot start yet");
    assert!(scan.raceable(&rows[0].value).is_err());

    scan.begin();
    assert!(scan.task.is_some(), "begin starts the thread");
    finish(&mut scan);
    assert!(scan.is_settled());
    assert_eq!(scan.listings[0].title, "Fixture Octagon");
    assert!(
        scan.raceable(&scan.choices(&StringTable::default())[0].value)
            .is_ok()
    );

    scan.begin();
    assert!(scan.task.is_none(), "a second begin starts nothing");
}

#[test]
fn a_held_scan_reads_nothing_until_released() {
    let dir = lone_fixture("held");
    let mut scan = Scan::new(&[dir.to_path_buf()], &[], None);
    scan.hold(true);
    scan.begin();
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(!scan.poll(), "a held survey does not get through its file");
    assert!(!scan.is_settled());
    scan.hold(false);
    finish(&mut scan);
    assert_eq!(scan.listings[0].title, "Fixture Octagon");
}

#[test]
fn a_scan_with_no_files_is_settled_and_never_starts_a_thread() {
    let mut scan = Scan::new(&[], &[], None);
    assert!(scan.is_empty() && scan.is_settled());
    scan.begin();
    assert!(scan.task.is_none());
}

#[test]
fn the_cache_is_used_while_path_and_modification_time_match_and_dropped_when_either_moves() {
    let dir = scratch("cache");
    let file = cache::file_in(&dir);
    let files = [fixture()];

    let first = cache::survey(&files, Some(&file), &NOT_HELD);
    assert_eq!(first[0].title, "Fixture Octagon");
    let text = std::fs::read_to_string(&file).expect("the survey wrote its cache");
    assert!(text.contains("Fixture Octagon"));

    // A hit is the cached listing, not a re-read: prove it by changing what the
    // cache says and seeing the change come back.
    std::fs::write(&file, text.replace("Fixture Octagon", "From The Cache")).unwrap();
    assert_eq!(
        cache::survey(&files, Some(&file), &NOT_HELD)[0].title,
        "From The Cache"
    );

    // A moved modification time is a different file.
    let stale = std::fs::read_to_string(&file).unwrap();
    let moved: String = stale
        .lines()
        .map(|l| {
            if l.starts_with("modified_secs") {
                "modified_secs = 1".to_string()
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&file, moved).unwrap();
    assert_eq!(
        cache::survey(&files, Some(&file), &NOT_HELD)[0].title,
        "Fixture Octagon"
    );

    // A cache from another revision, or one that is not TOML, is not trusted.
    std::fs::write(&file, "revision = 0\n").unwrap();
    assert_eq!(
        cache::survey(&files, Some(&file), &NOT_HELD)[0].title,
        "Fixture Octagon"
    );
    std::fs::write(&file, "not toml [").unwrap();
    assert_eq!(
        cache::survey(&files, Some(&file), &NOT_HELD)[0].title,
        "Fixture Octagon"
    );

    // With no cache file every file is read.
    assert_eq!(
        cache::survey(&files, None, &NOT_HELD)[0].title,
        "Fixture Octagon"
    );
}

#[test]
fn a_begun_scan_survives_through_the_cache_file_it_was_given() {
    let dir = lone_fixture("scan");
    let cache_root = scratch("scan-cache");
    let file = cache::file_in(&cache_root);
    let mut scan = Scan::new(&[dir.to_path_buf()], &[], Some(file.clone()));
    scan.begin();
    finish(&mut scan);
    assert!(file.exists(), "the thread writes the cache");
}

/// The menu path for an own-format track, in a build without the `ballisticng`
/// feature: the scan lists the file, settles it raceable, and the options it
/// sets reach the same catalogue entry `--track-file` builds.
#[test]
fn an_own_format_track_is_listed_raceable_and_starts_a_race_whatever_the_features() {
    let dir = lone_fixture("menu-path");
    let mut scan = Scan::new(&[dir.to_path_buf()], &[], None);
    scan.begin();
    finish(&mut scan);
    let strings = StringTable::default();
    let rows = scan.choices(&strings);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].label, "FIXTURE OCTAGON (TRACK FILE)");
    assert!(rows[0].unavailable.is_none());
    let path = scan
        .raceable(&rows[0].value)
        .expect("raceable")
        .to_path_buf();
    let mut options = oag_raceplay::Options::default();
    apply(&mut options, &path);
    let entry = oag_raceplay::foreign::entry(options.foreign_track.as_deref().unwrap())
        .expect("the race's catalogue entry");
    assert_eq!(entry.foreign.as_deref(), Some(path.as_path()));
}

#[cfg(not(feature = "ballisticng"))]
#[test]
fn without_the_feature_discover_looks_for_no_workshop_directory() {
    assert!(super::workshop_search_path().is_empty());
}

#[test]
fn applying_a_custom_track_clears_what_an_earlier_launch_left() {
    let mut options = oag_raceplay::Options {
        track: Some("16_Track".to_string()),
        craft_source: Some("other.chd".to_string()),
        ..oag_raceplay::Options::default()
    };
    apply(&mut options, Path::new("/tracks/lion.wtrk"));
    assert_eq!(
        options.foreign_track.as_deref(),
        Some(Path::new("/tracks/lion.wtrk"))
    );
    assert_eq!(options.track, None);
    assert_eq!(options.craft_source, None);
}

#[cfg(feature = "ballisticng")]
mod disc {
    use super::*;

    const ID: &str = "1392209921";

    fn workshop() -> Option<PathBuf> {
        oag_testdata::exact("data/ballisticng/workshop-473770")
    }

    fn scan_all(root: PathBuf) -> Scan {
        let mut scan = Scan::new(&[], &[root], None);
        scan.begin();
        while !scan.poll() && scan.task.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        scan
    }

    /// The scan finds all 32 Workshop items on this host, every one of the 27
    /// tagged `Original` loads (the race reads them the same way), and the
    /// `Port/Remake` ones are listed too: they are a user's files.
    #[test]
    #[ignore = "needs data/ballisticng"]
    fn the_scan_lists_every_workshop_item_and_the_originals_all_load() {
        let Some(root) = workshop() else { return };
        let scan = scan_all(root);
        assert_eq!(scan.listings.len(), 32);
        let originals: Vec<&Listing> = scan
            .listings
            .iter()
            .filter(|l| {
                l.tags.iter().any(|t| t == "Original") && !l.tags.iter().any(|t| t == "Port/Remake")
            })
            .collect();
        assert_eq!(originals.len(), 27, "the census of Originals");
        for listing in &originals {
            assert_eq!(listing.problem, None, "{}", listing.title);
        }
        let strings = StringTable::default();
        let choices = scan.choices(&strings);
        assert_eq!(choices.len(), 32);
        assert!(choices.iter().any(|c| c.label == "LION'S DEN (WORKSHOP)"));
        assert!(
            scan.listings
                .iter()
                .any(|l| l.tags.iter().any(|t| t == "Port/Remake"))
        );
    }

    /// A launch from the CUSTOM row and `--ballisticng-track lion` build the same
    /// race: the same world hash on every tick, a lone AI craft on Pulse.
    #[test]
    #[ignore = "needs a Pulse image and data/ballisticng"]
    fn the_menu_route_and_the_command_line_route_race_lions_den_identically() {
        let (Some(root), Some(image)) = (
            workshop(),
            oag_testdata::image("data/images/pulse-psp-usa.chd"),
        ) else {
            return;
        };
        let scan = scan_all(root.clone());
        let listing = scan
            .listings
            .iter()
            .find(|l| l.id == format!("foreign:{ID}"))
            .expect("Lion's Den is listed");
        let from_menu = {
            // A two-title race that had raced something else first: stale, then applied.
            let mut options = oag_raceplay::Options {
                source: image.display().to_string(),
                class: "VENOM".to_string(),
                mode: oag_race::Mode::SingleRace,
                difficulty: oag_ai::Difficulty::Ace,
                track: Some("16_Track".to_string()),
                ..oag_raceplay::Options::default()
            };
            let path = scan.raceable(&value(&listing.path)).expect("raceable");
            apply(&mut options, path);
            options
        };
        let from_cli = oag_raceplay::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::SingleRace,
            difficulty: oag_ai::Difficulty::Ace,
            foreign_track: oag_source::ballisticng::resolve_in(&[root], "lion's den"),
            ..oag_raceplay::Options::default()
        };
        assert_eq!(from_menu.foreign_track, from_cli.foreign_track);
        let start = |options: &oag_raceplay::Options| {
            let loaded = oag_raceplay::load(options).expect("loads");
            let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
            for slot in 2..8 {
                race.core.sim.world.ships[slot].active = false;
            }
            race.core.sim.world.ships[0].active = false;
            race
        };
        let (mut menu, mut cli) = (start(&from_menu), start(&from_cli));
        let inputs = oag_gameplay::PlayerInputs::none();
        for tick in 0..1_800u64 {
            menu.tick(&inputs);
            cli.tick(&inputs);
            assert_eq!(
                menu.core.sim.state_hash(),
                cli.core.sim.state_hash(),
                "tick {tick}"
            );
        }
        assert!(menu.core.sim.world.ships[1].physics.body.position.length() > 100.0);
    }
}

fn disc(title: &'static oag_title::Title) -> oag_ui_screens::shell::launcher::Candidate {
    oag_ui_screens::shell::launcher::Candidate {
        source: format!("fixture:{}", title.name),
        name: title.name.to_string(),
        platform: oag_disc::Platform::Unknown,
        serial: None,
        state: oag_ui_screens::shell::launcher::State::Playable(title),
    }
}

fn trackfile_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../trackfile/tests/fixtures")
        .join(name)
}

fn launched_on(title: &'static oag_title::Title, track: &Path) -> oag_raceplay::Options {
    oag_raceplay::Options {
        source: format!("fixture:{}", title.name),
        foreign_track: Some(track.to_path_buf()),
        ..oag_raceplay::Options::default()
    }
}

/// The Blender loop re-pointed at Pulse 03_Track's sky, so it pins the Pulse
/// disc: written beside its glb and checker in a fresh directory under `dir`.
fn pinned_loop(dir: &Path) -> PathBuf {
    let text = std::fs::read_to_string(trackfile_fixture("blender_loop.track.toml")).unwrap();
    let start = text.find("[art.skybox]").expect("the loop has its own sky");
    let end = start + text[start..].find("\n\n").expect("a table after it");
    let pinned = format!("{}{}", &text[..start], &text[end + 2..])
        .replacen(
            "[art]\n",
            "[art]\nsky = 'Data\\Environments\\03_Track\\track.vex'\n",
            1,
        )
        .replacen("glb = ", "host = \"wipeout-pulse\"\nglb = ", 1);
    std::fs::create_dir_all(dir).unwrap();
    for f in ["blender_loop.glb", "blender_checker.png"] {
        std::fs::copy(trackfile_fixture(f), dir.join(f)).unwrap();
    }
    let path = dir.join("blender_loop.track.toml");
    std::fs::write(&path, pinned).unwrap();
    path
}

fn title_of(source: &str) -> Option<&'static oag_title::Title> {
    oag_source::title::ALL
        .into_iter()
        .find(|t| source == format!("fixture:{}", t.name))
}

/// A track whose art borrows from the Pulse disc (the Blender loop's sky),
/// launched on HD, becomes a two-title race: track from the Pulse disc, craft from HD's
/// (ADR-0076 decision 13). On Pulse it is left alone, and with no Pulse disc it
/// is refused naming the title it needs.
#[test]
fn a_pinned_track_launched_on_another_title_becomes_a_two_title_race_on_its_hosts_disc() {
    let discs = || {
        vec![
            disc(oag_hd::TITLE),
            disc(oag_2048::TITLE),
            disc(oag_pulse::TITLE),
        ]
    };
    let dir = oag_testdata::scratch::dir("route-host");
    let pinned = pinned_loop(&dir);
    let mut options = launched_on(oag_hd::TITLE, &pinned);
    let line = route_to_host(&mut options, title_of, discs).unwrap();
    assert!(line.is_some());
    assert_eq!(options.source, "fixture:Wipeout Pulse");
    assert_eq!(options.craft_source.as_deref(), Some("fixture:Wipeout HD"));

    let mut options = launched_on(oag_pulse::TITLE, &pinned);
    assert_eq!(route_to_host(&mut options, title_of, discs), Ok(None));
    assert_eq!(options.source, "fixture:Wipeout Pulse");
    assert_eq!(options.craft_source, None);

    let mut options = launched_on(oag_hd::TITLE, &pinned);
    let why = route_to_host(&mut options, title_of, || vec![disc(oag_hd::TITLE)]).unwrap_err();
    assert!(why.contains("Wipeout Pulse"), "{why}");
    assert_eq!(options.source, "fixture:Wipeout HD");
    std::fs::remove_dir_all(&dir).ok();
}

/// A track that borrows nothing from a disc (the Blender loop: its own checker
/// and its own sky) runs on any title as it is.
#[test]
fn a_track_that_borrows_nothing_is_raced_on_the_source_it_was_launched_on() {
    let mut options = launched_on(oag_hd::TITLE, &trackfile_fixture("blender_loop.track.toml"));
    let asked =
        || -> Vec<oag_ui_screens::shell::launcher::Candidate> { panic!("no disc is looked for") };
    assert_eq!(route_to_host(&mut options, title_of, asked), Ok(None));
    assert_eq!(options.source, "fixture:Wipeout HD");
}

/// A file whose `titles` leaves out the craft's title is not offered for it
/// (ADR-0076 decision 13); one listing none is offered everywhere.
#[test]
fn a_file_is_offered_only_for_the_titles_it_lists() {
    let mut l = listing("Hill", None);
    assert_eq!(not_offered(&l, Some(oag_hd::TITLE)), None);
    l.titles = vec!["wipeout-pulse".into()];
    assert_eq!(not_offered(&l, Some(oag_pulse::TITLE)), None);
    let why = not_offered(&l, Some(oag_hd::TITLE)).unwrap();
    assert!(why.contains("Wipeout Pulse"), "{why}");
    assert_eq!(not_offered(&l, None), None);
}

#[test]
fn a_mod_turned_off_takes_its_tracks_off_the_custom_list_and_the_search_paths_stay() {
    let mut scan = scanned(vec![listing("Own", None), listing("Modded", None)]);
    let modded = PathBuf::from("/tracks/Modded.wtrk");
    let own = PathBuf::from("/tracks/Own.wtrk");
    // A file the search path found and a mod carries too stays when the mod goes.
    scan.mod_files = vec![modded.clone()];
    scan.set_mod_files(std::slice::from_ref(&own));
    let values: Vec<String> = (scan.choices(&StringTable::default()).iter())
        .map(|choice| choice.value.clone())
        .collect();
    assert_eq!(
        values,
        vec![value(&own)],
        "the mod's track is gone, the own one kept"
    );
    scan.set_mod_files(&[]);
    assert_eq!(
        scan.files,
        vec![own],
        "a search-path file is never a mod's to drop"
    );
}

#[test]
fn a_mod_turned_on_before_the_scan_lists_its_tracks() {
    let mut scan = Scan::new(&[], &[], None);
    let file = PathBuf::from("/mods/hillside/tracks/hillside.track.toml");
    scan.set_mod_files(std::slice::from_ref(&file));
    assert_eq!(scan.files, vec![file.clone()]);
    scan.set_mod_files(std::slice::from_ref(&file));
    assert_eq!(scan.files, vec![file], "the same file twice is listed once");
    scan.set_mod_files(&[]);
    assert!(scan.is_empty(), "and none once the mod is off");
}

#[test]
fn a_cache_write_leaves_another_processs_staging_file_alone() {
    let dir = scratch("cache-shared-write");
    let file = cache::file_in(&dir);
    let foreign = file.with_extension("toml.part");
    std::fs::write(&foreign, "another process, half way").unwrap();
    let fixture_dir = lone_fixture("cache-shared-write-tracks");
    let mut scan = Scan::new(&[fixture_dir.to_path_buf()], &[], Some(file.clone()));
    scan.begin();
    finish(&mut scan);
    assert!(file.exists(), "the thread writes the cache");
    assert_eq!(
        std::fs::read_to_string(&foreign).unwrap(),
        "another process, half way"
    );
}
