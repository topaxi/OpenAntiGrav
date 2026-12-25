//! Validates Wipeout 2048's own career - the unlock graph, the objective
//! law, and the map reading a save - against its real `SP.xml`.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship - `data/extracted/vita/PCSF00007/base`, the
//! decrypted EU package. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! just test-data
//! ```
//!
//! # What this is for
//!
//! Until 2026-09-21, 2048's own campaign persisted nothing: every event on
//! `newFEshell` was offered regardless of the unlock graph `SP.xml` authors,
//! and a finished event's result went nowhere. What replaced that is
//! `oag_2048::campaign::{unlock_gates, event_objectives, evaluate_tier}`
//! (the measured objective law, `docs/formats/2048-campaign.md`'s "The
//! objective law" section) and `oag_ui::frontend::Frontend::
//! refresh_campaign_progress` (folding a save into the map). Everything here
//! checks those against the disc's own `SP.xml`, and the save half against
//! an in-memory `oag_records::Store` built with [`oag_records::parse`] -
//! **never [`records::load`]**, which would read (and on a save, write) this
//! machine's own `~/.config/oag/records.toml`. A test that touched a real
//! player's save would be non-deterministic here and destructive on a real
//! machine; see `oag_records::Store::record_campaign`'s own doc for
//! why a `(title, event name)` row is the right key for this.

use std::path::{Path, PathBuf};

use oag_2048::campaign::{EventOutcome, Tier, objective_type};
use oag_game::{boot, records};
use oag_gameplay::input::{Button, Input};
use oag_raceplay as race;
use oag_ui::frontend::{self, EarnedTier, ProgressState};

fn source() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007");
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

/// `SP.xml`, parsed straight through `oag_2048::open` the same way
/// `race::load_event` reads it - no boot, no front end, just the document.
fn sp_xml(source: &Path) -> oag_2048::campaign::Document {
    let mut archives = oag_2048::open(&source.display().to_string()).expect("this is 2048");
    let bytes = archives
        .read_name(oag_2048::campaign::SP_XML)
        .expect("SP.xml is in the base package");
    let text = String::from_utf8(bytes).expect("SP.xml is UTF-8");
    oag_2048::campaign::parse(&text)
}

/// A fresh save reads every event with no gate as open, and everything else
/// as locked - the same 16-name census `oag_2048::campaign::unlock_gates`'s
/// own doc comment cites, checked here directly against the file.
///
/// **Filtered to the map's own 115 cell-bearing, non-`E3_*` events**, the
/// same filter `boot::campaign2048::map_events` applies - `unlock_gates`
/// itself reads every instance in the document, `MP_*`/`E3_*` templates
/// included, and every one of those reads as gate-free too (nothing ever
/// names one as a prerequisite), which would inflate this count to 40 if
/// counted unfiltered. See that function's own doc comment.
/// `boot::reveals2048::refresh` over the source's own tables, as the session does with the
/// boot's copy of them.
fn refresh_map(frontend: &mut frontend::Frontend, source: &str, records: &oag_records::Store) {
    let reads = boot::reveals2048::MapReads::of_source(source).expect("this is 2048");
    boot::reveals2048::refresh(frontend, &reads, oag_2048::TITLE, records, "wipeout 2048");
}

#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_fresh_save_opens_exactly_the_events_with_no_gate() {
    let Some(source) = source() else { return };
    let doc = sp_xml(&source);
    let gates = oag_2048::campaign::unlock_gates(&doc);
    let events = oag_2048::campaign::events(&doc);
    let has_cell = |name: &str| {
        events.iter().any(|event| {
            event.name == name && !name.starts_with("E3_") && event.x.is_some() && event.y.is_some()
        })
    };

    let open: Vec<&str> = gates
        .iter()
        .filter(|(name, gate)| gate.is_none() && has_cell(name))
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(
        open.len(),
        16,
        "measured on the EU v1.04 package: 2048 - Event 1 plus 15 Ship/Phantom \
         Challenge side events author no incoming edge and no M_PEVENTREQUIRED; got {open:#?}"
    );
    assert!(open.contains(&"2048 - Event 1"));
    // `Frontend::set_campaign` opens the map on the first ungated event that
    // another event requires, in the order `map_events` lists them.
    let first_open = events.iter().map(|event| event.name.as_str()).find(|name| {
        open.contains(name) && gates.iter().any(|(_, gate)| gate.as_deref() == Some(*name))
    });
    assert_eq!(first_open, Some("2048 - Event 1"));
    assert!(
        !open.contains(&"2048 - Event 2"),
        "Event 2 is reached by Event 1's own M_PNEXTEVENT"
    );

    let gate_of = |name: &str| {
        gates
            .iter()
            .find(|(event, _)| event == name)
            .and_then(|(_, gate)| gate.clone())
    };
    assert_eq!(
        gate_of("2048 - Event 2"),
        Some("2048 - Event 1".to_string())
    );
}

/// The map itself agrees with the graph: `refresh_campaign_progress` with an
/// empty store locks every gated event and refuses to launch one, and
/// recording a pass on its own prerequisite opens it.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn passing_2048_event_1_opens_2048_event_2_on_the_map() {
    let Some(source) = source() else { return };
    let loaded = boot::load(&options(&source)).expect("the whole boot");
    let mut fe = loaded.frontend;

    // Reach the campaign map the same way a player's own pad does - see
    // `vita_2048_boot_ground_truth.rs::drive_until` for the identical walk.
    let mut input = Input::new();
    for tick in 0..3600u32 {
        input.begin_frame(if tick.is_multiple_of(2) {
            Button::Cross.bit()
        } else {
            0
        });
        fe.update(1.0 / 60.0, &mut input, None);
        if fe.machine().is(oag_2048::frontend::states::NEW_FE_SHELL) {
            break;
        }
    }
    assert!(fe.machine().is(oag_2048::frontend::states::NEW_FE_SHELL));

    // An empty save: every gated event reads Locked, and Event 1 itself
    // (no gate at all) reads Open.
    let (store, notes) = oag_records::parse("").expect("an empty file is valid TOML");
    assert!(notes.is_empty());
    fe.refresh_campaign_progress(|name| {
        store
            .campaign_medal("wipeout 2048", name)
            .and_then(|row| row.best_medal)
            .map(|medal| match medal {
                oag_records::Medal::Gold => EarnedTier::Elite,
                oag_records::Medal::Silver | oag_records::Medal::Bronze => EarnedTier::Pass,
            })
    });
    assert_eq!(
        fe.campaign_event_state("2048 - Event 1"),
        Some(ProgressState::Open)
    );
    assert_eq!(
        fe.campaign_event_state("2048 - Event 2"),
        Some(ProgressState::Locked)
    );

    // A save with Event 1 passed (bronze): Event 2's own gate opens.
    let mut store = oag_records::Store::default();
    store.record_campaign(
        "wipeout 2048",
        "2048 - Event 1",
        Some(oag_records::Medal::Bronze),
        None,
    );
    fe.refresh_campaign_progress(|name| {
        store
            .campaign_medal("wipeout 2048", name)
            .and_then(|row| row.best_medal)
            .map(|medal| match medal {
                oag_records::Medal::Gold => EarnedTier::Elite,
                oag_records::Medal::Silver | oag_records::Medal::Bronze => EarnedTier::Pass,
            })
    });
    assert_eq!(
        fe.campaign_event_state("2048 - Event 1"),
        Some(ProgressState::Passed)
    );
    assert_eq!(
        fe.campaign_event_state("2048 - Event 2"),
        Some(ProgressState::Open),
        "Event 1's own bronze result should satisfy Event 2's gate"
    );
}

/// `race::load_event` resolves the same event `oag_2048::campaign` measured:
/// `"2048 - Event 1"`'s own pass is `FinishRaceAnyPosition` (boolean, no
/// target) and its elite is `Win` (position, target 1) -
/// `docs/formats/2048-campaign.md`'s own census of the real file.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn load_event_resolves_event_1s_own_pass_and_elite_objectives() {
    let Some(source) = source() else { return };
    let options = race::Options {
        source: source.display().to_string(),
        ..race::Options::default()
    };
    let resolved = race::load_event(&options, "2048 - Event 1").expect("the event loads");
    let progress = resolved
        .campaign_2048_event
        .expect("load_event always fills this");
    assert_eq!(progress.name, "2048 - Event 1");
    let objectives = progress
        .objectives
        .expect("Event 1 authors both M_PASSOBJECTIVE and M_ELITEOBJECTIVE");
    assert_eq!(objectives.pass.objective_type, Some(objective_type::FINISH));
    assert_eq!(objectives.pass.target, None);
    assert_eq!(
        objectives.elite.objective_type,
        Some(objective_type::POSITION)
    );
    assert_eq!(objectives.elite.target, Some(1));

    // And the law reads exactly as `oag_2048::campaign`'s own doc comment
    // says it should: any finish clears the pass bar, only first place
    // clears the elite one.
    assert_eq!(
        oag_2048::campaign::evaluate_tier(
            &objectives,
            &EventOutcome {
                finished: true,
                place: 6,
                ..EventOutcome::default()
            }
        ),
        Some(Tier::Pass)
    );
    assert_eq!(
        oag_2048::campaign::evaluate_tier(
            &objectives,
            &EventOutcome {
                finished: true,
                place: 1,
                ..EventOutcome::default()
            }
        ),
        Some(Tier::Elite)
    );
    assert_eq!(
        oag_2048::campaign::evaluate_tier(&objectives, &EventOutcome::default()),
        None,
        "never finished: not even the pass bar is decidable"
    );
}

/// `race::load_event` wires a decoded weapon set through to
/// `Loaded::setup::allowed_weapons`, gating `race::pads` at runtime - see
/// `crates/raceplay/src/load/campaign.rs` and
/// `docs/formats/2048-campaign.md`'s "The weapon set gate" section.
///
/// Checked against a direct decode off the same document rather than a
/// hard-coded weapon list, so this does not go stale the moment a future
/// patch or region reshapes which `WeaponSetDefinition` `"2048 - Event 6"`
/// points at - only that `load_event` carries through whatever that
/// resolves to today, and that today it resolves to something.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn load_event_wires_2048_event_6s_own_weapon_set_onto_setup() {
    let Some(source) = source() else { return };
    let doc = sp_xml(&source);
    let event = oag_2048::campaign::events(&doc)
        .into_iter()
        .find(|event| event.name == "2048 - Event 6")
        .expect("\"2048 - Event 6\" is not in SP.xml");
    let expected = event
        .weapon_set
        .and_then(|reference| oag_2048::campaign::weapon_set_for(&doc, reference))
        .map(|set| set.allowed_weapons())
        .unwrap_or_default();
    assert!(
        !expected.is_empty(),
        "\"2048 - Event 6\"'s own weapon set decoded to nothing recognised - pick a \
         different pinned event so this test still exercises the gate"
    );

    let options = race::Options {
        source: source.display().to_string(),
        ..race::Options::default()
    };
    let (resolved, _) =
        race::load_event_sim(&options, "2048 - Event 6").expect("\"2048 - Event 6\" loads");
    assert_eq!(resolved.setup.allowed_weapons, expected);
}

/// One finished 2048 event raises the stored XP by what `XPAwards.xml` authors for it: the
/// race's in-race tally (a kill, a perfect zone) plus the completion award of its tier plus
/// `Finished Nth`, in the event's mode column, each counted once. Expected values come from the
/// parsed disc table, through the same `Store::bank_event_xp` the session's finish site calls,
/// and the tally the race itself arms (`RaceSim::arm_xp`).
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_finished_event_raises_the_stored_xp_by_the_authored_award() {
    let Some(source) = source() else { return };
    let options = race::Options {
        source: source.display().to_string(),
        ..race::Options::default()
    };
    let (_, progress) = race::load_event_sim(&options, "2048 - Event 1").expect("the event loads");
    let mut archives = oag_2048::open(&source.display().to_string()).expect("this is 2048");
    let (awards, ranks) = oag_2048::campaign::xp_tables(&mut archives).expect("both XP tables");
    let column = oag_tables::xp::Column::Race;
    assert_eq!(progress.xp_column, column);
    assert_eq!(progress.xp_awards.as_ref(), Some(&awards));
    let tally = || oag_raceplay::xp_tally::XpTally::new(awards.clone(), column);

    let (mut store, _) = oag_records::parse("").expect("an empty file parses");
    assert_eq!(store.xp(), 0);

    // Third place clears the pass bar only, after one kill in the race.
    let mut gathered = tally();
    gathered.observe_kills(1);
    let kill = awards.xp(6, column);
    assert!(kill > 0, "the table authors Opponent destroyed");
    let paid = records::bank_event_xp(
        &mut store,
        &mut gathered,
        None,
        Some(oag_records::Medal::Bronze),
        Some(3),
    );
    let pass = awards.xp(oag_tables::xp::award::EVENT_PASS, column);
    let third = awards.xp(oag_tables::xp::award::FINISHED_1ST + 2, column);
    assert!(pass > 0 && third > 0, "the table authors both rows");
    assert_eq!(paid, kill + pass + third);
    assert_eq!(store.xp(), kill + pass + third);
    assert_eq!(
        gathered.total(),
        0,
        "banking empties the tally, so a second call adds nothing"
    );

    // First place is elite over the pass before it: Elite alone, and the stored total accumulates.
    let before = store.xp();
    let first = awards.xp(oag_tables::xp::award::FINISHED_1ST, column);
    let elite = awards.xp(oag_tables::xp::award::EVENT_ELITE, column);
    let paid = records::bank_event_xp(
        &mut store,
        &mut tally(),
        Some(oag_records::Medal::Bronze),
        Some(oag_records::Medal::Gold),
        Some(1),
    );
    assert_eq!(paid, elite + first);
    assert_eq!(store.xp(), before + elite + first);

    // An elite as a first pass pays both completion awards.
    let paid = records::bank_event_xp(
        &mut store,
        &mut tally(),
        None,
        Some(oag_records::Medal::Gold),
        Some(1),
    );
    assert_eq!(paid, pass + elite + first);

    // Repeating a result that does not beat the best pays the finishing place only.
    for (prior, now) in [
        (oag_records::Medal::Bronze, oag_records::Medal::Bronze),
        (oag_records::Medal::Gold, oag_records::Medal::Gold),
        (oag_records::Medal::Gold, oag_records::Medal::Bronze),
    ] {
        let paid =
            records::bank_event_xp(&mut store, &mut tally(), Some(prior), Some(now), Some(1));
        assert_eq!(paid, first, "{prior:?} then {now:?}");
    }
    assert_eq!(store.xp_rank(&ranks), ranks.rank(store.xp()));
}

/// A whole event raced under the autopilot pays the lap and place awards the disc's table
/// authors, through the edges the race reports. Each lap's expectation is read off the ship as it
/// is driven (a drop in health since the last line is damage; health at the maximum at the line is
/// full), and the shield is refilled after the first line so a clean, full lap exists whatever the
/// autopilot scraped. Fails if the lap or place feeds are dropped from `Race::tick`.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn an_autopiloted_event_pays_the_lap_and_place_awards_the_table_authors() {
    let Some(source) = source() else { return };
    let options = race::Options {
        source: source.display().to_string(),
        ..race::Options::default()
    };
    let (loaded, progress) =
        race::load_event_sim(&options, "2048 - Event 1").expect("the event loads");
    let awards = progress.xp_awards.clone().expect("the table loads");
    let mut run = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    run.core.sim.arm_event_xp(&progress);
    run.core.sim.set_autopilot(true);
    let max = run.core.sim.world.ships[0].handling.dimensions.shield;
    let (mut lap, mut shield, mut damaged) = (run.core.sim.world.race[0].lap, max, false);
    let (mut perfect, mut full) = (0, 0);
    while !run.core.sim.finished() && run.core.sim.world.tick < 30_000 {
        run.tick(&oag_gameplay::PlayerInputs::none());
        let now = run.core.sim.world.ships[0].physics.shield;
        damaged |= now < shield;
        shield = now;
        if run.core.sim.world.race[0].lap > lap {
            lap = run.core.sim.world.race[0].lap;
            perfect += u32::from(!damaged);
            full += u32::from(now >= max);
            damaged = false;
            run.core.sim.world.ships[0].physics.shield = max;
            shield = max;
        }
    }
    assert!(
        run.core.sim.finished(),
        "the event did not finish in 30000 ticks"
    );
    let tally = run.core.sim.xp_tally().expect("armed");
    let column = progress.xp_column;
    assert!(
        awards.xp(5, column) > 0 && awards.xp(44, column) > 0 && awards.xp(21, column) > 0,
        "the table authors the lap and place awards"
    );
    assert_eq!(tally.times_paid(5), perfect, "Perfect lap, lap by lap");
    assert_eq!(
        tally.times_paid(44),
        full,
        "full health at the line, lap by lap"
    );
    assert!(
        perfect >= 1 && full >= 1,
        "sanity: {perfect} clean, {full} full"
    );
    let taken: u32 = [21, 22, 23]
        .map(|index| tally.times_paid(index))
        .iter()
        .sum();
    assert!(
        taken >= 1,
        "the player took at least one of the first three places"
    );
}

/// The rank gate reaches the map: the 15 hidden side challenges author the rank they wait for,
/// and the profile's XP against this package's own `XPRanks.xml` decides which one is
/// revealable (`boot::reveals2048::refresh`); a find kept in the save reads as found.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn the_xp_total_decides_which_hidden_events_are_revealable() {
    use oag_ui::frontend::Reveal;
    let Some(source) = source() else { return };
    let text = source.display().to_string();
    let mut loaded = boot::load(&options(&source)).expect("the whole boot");
    let hidden: Vec<_> = loaded
        .frontend
        .campaign_events()
        .iter()
        .filter(|event| event.rank_gated)
        .map(|event| (event.name.clone(), event.rank_required))
        .collect();
    assert_eq!(hidden.len(), 15);
    assert!(hidden.iter().all(|(_, rank)| rank.is_some()));
    let feisar = "Feisar - P Ship Challenge";
    assert!(hidden.contains(&(feisar.to_string(), Some(10))));

    let mut archives = oag_2048::open(&text).expect("this is 2048");
    let (_, ranks) = oag_2048::campaign::xp_tables(&mut archives).expect("both XP tables");
    let (mut store, _) = oag_records::parse("").expect("an empty file parses");
    let revealable = |frontend: &mut frontend::Frontend, store: &oag_records::Store| {
        refresh_map(frontend, &text, store);
        hidden
            .iter()
            .filter(|(name, _)| frontend.campaign_reveal(name) == Some(Reveal::Revealable))
            .count()
    };
    assert_eq!(
        revealable(&mut loaded.frontend, &store),
        0,
        "no XP, nothing to find"
    );

    let rank_10 = ranks.threshold_xp(10, 0);
    store.bank_xp(rank_10 - 1);
    assert_eq!(
        revealable(&mut loaded.frontend, &store),
        0,
        "one XP short of rank 10"
    );
    store.bank_xp(1);
    assert_eq!(
        revealable(&mut loaded.frontend, &store),
        hidden.iter().filter(|(_, rank)| *rank <= Some(10)).count(),
        "rank 10 reveals exactly the challenges needing 10 or less"
    );

    assert!(store.record_found("wipeout 2048", feisar));
    refresh_map(&mut loaded.frontend, &text, &store);
    assert_eq!(loaded.frontend.campaign_reveal(feisar), Some(Reveal::Found));

    the_super_phantom_speed_laps_wait_for_rank_15(&mut loaded.frontend, &text, &ranks);
    the_select_team_grid_locks_what_the_profile_has_not_opened(&mut loaded.frontend, &text, &ranks);
    a_race_queues_the_cards_for_what_it_opened(&mut loaded.frontend, &text, &ranks);
    every_unlock_movie_and_picture_is_on_the_disc(&text);
    eliminator_is_withheld_from_network_races_without_the_fury_package(&text);
}

/// With `dlc2.psarc` mounted nothing is withheld; without it Eliminator is (`FUN_810a529e`).
fn eliminator_is_withheld_from_network_races_without_the_fury_package(text: &str) {
    let mut archives = oag_2048::open(text).expect("this is 2048");
    archives.add_ons = oag_2048::TITLE.archives.add_ons.iter().collect();
    assert_eq!(
        oag_raceplay::catalogue::modes::network_modes_withheld(&archives, oag_2048::TITLE),
        []
    );
    archives
        .add_ons
        .retain(|add_on| add_on.archive != "dlc2.psarc");
    assert_eq!(
        oag_raceplay::catalogue::modes::network_modes_withheld(&archives, oag_2048::TITLE),
        [oag_race::Mode::Eliminator]
    );
}

/// The queue of a race that passes `2050 - Event 9` and reaches rank 15 from nothing:
/// chrome, then the speed laps, then the prototype challenge, then each craft the rank
/// opens, in `GameModeBase_OnRaceEnd`'s order. Fails if the cards stop reaching the front
/// end or the law changes.
fn a_race_queues_the_cards_for_what_it_opened(
    frontend: &mut frontend::Frontend,
    text: &str,
    ranks: &oag_tables::xp::Ranks,
) {
    let (before, _) = oag_records::parse("").expect("an empty file parses");
    let (mut now, _) = oag_records::parse("").expect("an empty file parses");
    now.record_campaign(
        "wipeout 2048",
        "2050 - Event 9",
        Some(oag_records::Medal::Bronze),
        None,
    );
    now.bank_xp(ranks.threshold_xp(15, 0));
    boot::reveals2048::show_cards(
        frontend,
        &boot::reveals2048::MapReads::of_source(text).expect("this is 2048"),
        oag_2048::TITLE,
        &before,
        &now,
        "wipeout 2048",
    );
    let queue = frontend.unlock_queue().to_vec();
    let titles: Vec<&str> = queue
        .iter()
        .filter_map(|card| match card {
            frontend::UnlockCardView::Notice { title, .. } => Some(*title),
            frontend::UnlockCardView::Craft { .. } => None,
        })
        .collect();
    assert_eq!(
        titles,
        [
            "Unlock_Chrome_Skins",
            "Post_Race_Speed_Laps_Unlocked",
            "Post_Race_Prototype_Challenge_Unlocked",
        ],
        "{queue:?}"
    );
    // The rank terms at or under 15: ranks 1, 3, 5, 7, 9 and 13.
    let movies: Vec<&str> = queue
        .iter()
        .filter_map(|card| match card {
            frontend::UnlockCardView::Craft { movie, .. } => Some(movie.as_str()),
            frontend::UnlockCardView::Notice { .. } => None,
        })
        .collect();
    assert_eq!(movies.len(), 6, "{movies:?}");
    assert!(
        movies[0].ends_with("Feisar2048_combat.mp4"),
        "the file's own order: {movies:?}"
    );
    assert!(frontend.unlock_card().is_some(), "the screen is up");
}

/// Every craft's unlock movie and locked picture, and every card's picture, is in the source.
fn every_unlock_movie_and_picture_is_on_the_disc(text: &str) {
    let unlocks = oag_2048::TITLE
        .campaign
        .craft_unlocks
        .expect("2048 has unlocks");
    let mut archives = oag_2048::open(text).expect("this is 2048");
    for team in unlocks.teams {
        for livery in unlocks.liveries {
            let movie = unlocks.presentation.movie_for(team, livery);
            let blob = archives.read_name(&movie).expect(&movie);
            assert!(oag_video::mp4::is_mp4(&blob), "{movie}");
        }
    }
    // Every row has a cell, or the new-craft count would silently miss it.
    let rows = oag_tables::mjolnir::campaign::unlocks::ship_unlocks(&oag_tables::mjolnir::parse(
        &String::from_utf8(archives.read_name(unlocks.entry).expect("SP.xml")).expect("UTF-8"),
    ));
    assert_eq!(rows.len(), 20, "five teams by four craft");
    assert!(rows.iter().all(|row| {
        unlocks.teams.contains(&row.team.as_str())
            && unlocks.liveries.contains(&row.livery.as_str())
    }));
    let pictures = boot::reveals2048::textures(&mut archives, oag_2048::TITLE);
    // Four cards, their background, and the locked pictures of the nineteen locked craft.
    assert_eq!(pictures.len(), 24, "{pictures:?}");
    let missing: Vec<&String> = pictures
        .iter()
        .filter(|name| archives.read_name(&name.replace(".gtf", ".gxt")).is_err())
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// The craft law on the package's own rows (`ShipModelData_IsUnlocked` `0x812d16f6`): a fresh
/// profile flies Feisar Speed alone, a pass on `2048 - Event 4-2` opens Qirex Fighter, rank 24
/// opens Qirex Speed. Fails if the locks stop reaching the grid or the law changes.
fn the_select_team_grid_locks_what_the_profile_has_not_opened(
    frontend: &mut frontend::Frontend,
    text: &str,
    ranks: &oag_tables::xp::Ranks,
) {
    let team = |name: &str| {
        oag_2048::race::NATIVE_TEAMS
            .iter()
            .position(|team| *team == name)
            .expect("a native team")
    };
    let (feisar, qirex) = (team("Feisar2048"), team("Qirex2048"));
    let (fighter, speed) = (0, 2);
    let (mut store, _) = oag_records::parse("").expect("an empty file parses");
    let open_cells = |frontend: &frontend::Frontend| {
        (0..5)
            .flat_map(|team| (0..4).map(move |craft| (team, craft)))
            .filter(|&(team, craft)| !frontend.team_cell_locked(team, craft))
            .collect::<Vec<_>>()
    };
    refresh_map(frontend, text, &store);
    assert_eq!(open_cells(frontend), vec![(feisar, speed)]);
    assert_eq!(frontend.map_ship_count(), None, "nothing new");

    store.record_campaign(
        "wipeout 2048",
        "2048 - Event 4-2",
        Some(oag_records::Medal::Bronze),
        None,
    );
    refresh_map(frontend, text, &store);
    assert!(!frontend.team_cell_locked(qirex, fighter));
    assert!(frontend.team_cell_locked(qirex, speed));
    assert!(frontend.team_cell_new(qirex, fighter), "opened and unseen");
    assert!(!frontend.team_cell_new(feisar, speed), "never locked");
    // The map's button and callout: the one new craft is every one but the starting craft.
    assert_eq!(frontend.map_ship_count(), Some(1));
    assert!(frontend.map_ship_callout());
    let mut looked = store.clone();
    looked.record_seen("wipeout 2048", "Qirex2048", "combat");
    refresh_map(frontend, text, &looked);
    assert!(!frontend.team_cell_new(qirex, fighter), "seen");
    assert_eq!(frontend.map_ship_count(), None);

    store.bank_xp(ranks.threshold_xp(24, 0));
    refresh_map(frontend, text, &store);
    assert!(!frontend.team_cell_locked(qirex, speed));
    assert!(frontend.map_ship_callout(), "none of them looked at");
    let new = frontend.map_ship_count().expect("new craft");
    store.record_seen("wipeout 2048", "Qirex2048", "combat");
    refresh_map(frontend, text, &store);
    assert_eq!(frontend.map_ship_count(), Some(new - 1));
    assert!(!frontend.map_ship_callout(), "one was looked at");
}

/// The rank gate on events that are not hidden: the ten Super Phantom speed laps author rank 15
/// and `2050 - Event 9` as their required event, and stay locked after that pass until the XP
/// reaches rank 15 (`Campaign_UnlockEvents` `0x812b5b6c`). `2050 - Event 3-1`'s rank -5 is on a
/// chain member, which the rank never decides. Fails if `refresh_campaign_ranks` is dropped or
/// chain members keep their rank.
fn the_super_phantom_speed_laps_wait_for_rank_15(
    frontend: &mut frontend::Frontend,
    text: &str,
    ranks: &oag_tables::xp::Ranks,
) {
    let bound: Vec<_> = frontend
        .campaign_events()
        .iter()
        .filter(|event| !event.rank_gated && event.rank_required.is_some())
        .map(|event| (event.name.clone(), event.rank_required))
        .collect();
    assert_eq!(bound.len(), 10, "{bound:?}");
    assert!(
        bound
            .iter()
            .all(|(name, rank)| name.ends_with("Speed Lap - Super P") && *rank == Some(15))
    );
    let chain_member = frontend
        .campaign_events()
        .iter()
        .find(|event| event.name == "2050 - Event 3-1")
        .expect("on the map");
    assert_eq!(chain_member.rank_required, None);

    let lap = bound[0].0.clone();
    frontend
        .refresh_campaign_progress(|name| (name == "2050 - Event 9").then_some(EarnedTier::Pass));
    let (mut store, _) = oag_records::parse("").expect("an empty file parses");
    store.bank_xp(ranks.threshold_xp(15, 0) - 1);
    refresh_map(frontend, text, &store);
    assert_eq!(
        frontend.campaign_event_state(&lap),
        Some(ProgressState::Locked),
        "passed its required event, one XP short of rank 15"
    );
    store.bank_xp(1);
    refresh_map(frontend, text, &store);
    assert_eq!(
        frontend.campaign_event_state(&lap),
        Some(ProgressState::Open)
    );
}

/// The race-end sequence on a map that is already built: the finish banks the event's XP through
/// `Store::bank_event_xp`, and asking the map again (`boot::reveals2048::refresh`, which
/// `MapSeed::open` runs on every opening) reveals the challenges the new total reaches, with no
/// restart. Fails if the refresh stops reading the live total.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_rank_reached_by_a_finish_reveals_its_events_on_the_next_map_build() {
    use oag_ui::frontend::Reveal;
    let Some(source) = source() else { return };
    let text = source.display().to_string();
    let mut loaded = boot::load(&options(&source)).expect("the whole boot");
    let mut archives = oag_2048::open(&text).expect("this is 2048");
    let (awards, ranks) = oag_2048::campaign::xp_tables(&mut archives).expect("both XP tables");
    let column = oag_tables::xp::Column::Race;
    let pass = awards.xp(oag_tables::xp::award::EVENT_PASS, column);
    let rank_10 = ranks.threshold_xp(10, 0);
    let feisar = "Feisar - P Ship Challenge";
    let (mut store, _) = oag_records::parse("").expect("an empty file parses");
    store.bank_xp(rank_10 - pass);

    refresh_map(&mut loaded.frontend, &text, &store);
    assert_eq!(
        loaded.frontend.campaign_reveal(feisar),
        Some(Reveal::Hidden)
    );

    let mut tally = oag_raceplay::xp_tally::XpTally::new(awards, column);
    let paid = records::bank_event_xp(
        &mut store,
        &mut tally,
        None,
        Some(oag_records::Medal::Bronze),
        None,
    );
    assert_eq!(paid, pass, "a first pass pays the pass award alone");
    assert_eq!(ranks.rank(store.xp()), 10);

    refresh_map(&mut loaded.frontend, &text, &store);
    assert_eq!(
        loaded.frontend.campaign_reveal(feisar),
        Some(Reveal::Revealable)
    );
}
