//! Wipeout HD / Fury's Eliminator HUD, from a real race's readout.
//!
//! **`#[ignore]`d and never run in CI.** It needs the decrypted HD disc image. Run it with
//! `just test-data`, or only this file:
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^hd_eliminator_hud_ground_truth::/)'
//! ```
//!
//! The frames this is checked against are RPCS3's (`docs/ui/hud.md`, "HD's Eliminator race
//! line"): a bar along the bottom of the screen with a marker per craft, `0` at its left end
//! and `7` at its right on a grid of eight.

use oag_gameplay::PlayerInputs;
use oag_ui::frontend::Draw;

fn image() -> Option<std::path::PathBuf> {
    oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso")
}

/// The Eliminator HUD's race line reaches the draw list of a real HD race: thirteen pieces (the
/// bar, two end panels with an arrow each, seven opponents and the player), `0` behind and
/// `7` in front for a player parked on the grid's back row.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn an_eliminator_draws_the_race_line_with_every_craft_on_it() {
    let Some(image) = image() else { return };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Eliminator,
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading an HD Eliminator");
    let context = loaded.hud.context().expect("HD's layout parses");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.tick(&PlayerInputs::none());
    let readout = race.readout();

    let line = readout.race_line.clone().expect("an Eliminator has a line");
    assert_eq!(line.others.len(), 7, "the other seven craft on the grid");
    assert!(
        std::iter::once(&line.player)
            .chain(&line.others)
            .all(|fraction| (0.0..1.0).contains(fraction)),
        "every marker is a fraction of a lap: {line:?}"
    );
    assert!(
        line.others.iter().all(|&fraction| fraction > 0.9),
        "the pack waits just behind the line, so its markers sit at the bar's right end: {line:?}"
    );

    let with = oag_hud::draw_list(&context, &readout);
    let without = oag_hud::draw_list(
        &context,
        &oag_hud::Readout {
            race_line: None,
            ..readout.clone()
        },
    );
    assert_eq!(
        with.sprites.len() - without.sprites.len(),
        13,
        "the bar, its four end pieces and eight markers"
    );
    // The lap counter's hexagon is one of the always-on panels: an art without it draws one fewer.
    let others: &'static [&'static str] = Box::leak(
        oag_hd::hud::ALWAYS_ON
            .iter()
            .copied()
            .filter(|name| *name != "LapPanel2")
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    let art: &'static oag_title::HudArt = Box::leak(Box::new(oag_title::HudArt {
        always_on: others,
        ..*context.art
    }));
    let hexagonless = oag_hud::draw_list(&oag_hud::Context { art, ..context }, &readout);
    assert_eq!(
        with.sprites.len() - hexagonless.sprites.len(),
        1,
        "`LapPanel2`, the hexagon round the lap number"
    );
    // Every lit string is drawn twice, a black twin under it (`font_border_ground_truth`).
    let mut counts: Vec<&str> = with
        .small_text
        .iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .filter(|text| matches!(*text, "0" | "7"))
        .collect();
    counts.dedup();
    assert_eq!(counts, ["0", "7"], "a count at each end of the bar");
}

/// A race that is not an Eliminator carries no race line, so the layouts that author none and the
/// ones that do both stay as they were.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_single_race_carries_no_race_line() {
    let Some(image) = image() else { return };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        ribbon: true,
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading an HD single race");
    assert_eq!(
        loaded.setup.score_law, None,
        "the awards are the Eliminator's alone"
    );
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.tick(&PlayerInputs::none());
    assert_eq!(race.readout().race_line, None);
}

/// The widgets the Eliminator draws and nothing else does are authored by the Eliminator roots
/// alone, so listing them in `oag_hd::hud::ALWAYS_ON` (`LapPanel2`) or drawing them from a
/// readout (`ShipLinePos0`, the race line) moves no other mode's frame. Every root the disc
/// ships is composed and asked.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_eliminator_only_widgets_are_authored_by_the_eliminator_roots_alone() {
    let Some(image) = image() else { return };
    let mut archives = oag_hd::open(&image.display().to_string()).expect("opening the disc");
    let mut authors = |name: &str| -> Vec<&'static str> {
        oag_hd::hud::ROOTS
            .iter()
            .copied()
            .filter(|root| {
                let mut read = |path: &str| archives.read_name(path).ok();
                oag_hud::compose(root, &mut read)
                    .unwrap_or_else(|| panic!("composing {root}"))
                    .layout
                    .sprite(name)
                    .is_some()
            })
            .collect()
    };
    let default = ["/data/xml/elimination_hud.xml"];
    // The retro skins' Eliminator roots are not asked for these two widgets, and nothing loads
    // them (`oag_hd::hud::SKINS`).
    assert_eq!(authors("LapPanel2"), default);
    let line = authors("ShipLinePos0");
    assert!(
        line.iter()
            .all(|root| root.ends_with("elimination_hud.xml"))
            && line.contains(&default[0]),
        "{line:?}"
    );
}

/// A Racebox Eliminator is won on score: the target is the slider's authored minimum, an
/// opponent's scale is `DATA00`'s row for the difficulty, and the HUD carries the ranked rows, the
/// header's panel, eight brackets and the highlight (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`).
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_racebox_eliminator_is_scored_to_the_slider_target() {
    let Some(image) = image() else { return };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Eliminator,
        difficulty: oag_ai::Difficulty::Novice,
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading an HD Eliminator");
    let law = loaded.setup.score_law.expect("HD's Eliminator is scored");
    assert_eq!(loaded.setup.eliminator_kill_target, Some(200));
    let row = loaded
        .setup
        .weapon_ai
        .as_ref()
        .and_then(|stats| stats.eliminator())
        .expect("DATA00's row");
    assert_eq!(law.opponent_scale, row.score_scale[0]);
    assert!(
        law.opponent_scale > 1.0,
        "an opponent earns more than a person"
    );

    let context = loaded.hud.context().expect("HD's layout parses");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.tick(&PlayerInputs::none());
    let readout = race.readout();
    assert!(readout.score_rows);
    assert_eq!(readout.kill_target, 200);
    assert_eq!(readout.kill_tags.len(), 8);
    assert_eq!(
        oag_hud::score_rows::sprites(context.layout, &readout).len(),
        10,
        "the header's panel, a bracket per row and the highlight"
    );
}

/// The lap award reaches a craft through the race's own tick, at the opponents' scale.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn an_opponents_first_lap_pays_through_the_tick() {
    let Some(image) = image() else { return };
    let loaded = oag_raceplay::load_sim(&oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Eliminator,
        seed: Some(1),
        ribbon: true,
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading an HD Eliminator");
    let law = loaded.setup.score_law.expect("HD's Eliminator is scored");
    let pay = law.lap * law.opponent_scale;
    let mut race = oag_raceplay::Race::start(
        loaded.setup,
        oag_raceplay::ViewSetup::headless(),
        loaded.modules,
    );
    let snapshot = |race: &oag_raceplay::Race| {
        let world = &race.core.sim.world;
        std::array::from_fn::<_, 8, _>(|slot| {
            let standing = &world.ships[slot].standing;
            (standing.lap, standing.score)
        })
    };
    let mut before = snapshot(&race);
    for _ in 0..4000 {
        race.tick_sim_only(&PlayerInputs::none());
        let after = snapshot(&race);
        for slot in 1..8 {
            if after[slot].0 > before[slot].0 {
                assert!(
                    after[slot].1 - before[slot].1 >= pay - 1e-3,
                    "slot {slot} crossed the line: {:?} to {:?}",
                    before[slot],
                    after[slot]
                );
                return;
            }
        }
        before = after;
    }
    panic!("no opponent finished a lap");
}

/// A score Eliminator takes a cell's target and ignores a `KILLS` pick stored by another title.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_score_race_ignores_a_stored_kill_pick() {
    let Some(image) = image() else { return };
    let options = oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Eliminator,
        eliminator_kill_target: Some(5),
        seed: Some(1),
        ribbon: true,
        no_effects: true,
        ..oag_raceplay::Options::default()
    };
    let picked = oag_raceplay::load_sim(&options).expect("loading an HD Eliminator");
    assert_eq!(picked.setup.eliminator_kill_target, Some(200));
    let cell = oag_raceplay::load_sim(&oag_raceplay::Options {
        eliminator_score_target: Some(260),
        no_effects: true,
        ..options
    })
    .expect("loading an HD Eliminator");
    assert_eq!(cell.setup.eliminator_kill_target, Some(260));
}

/// Scratch sweep: one CSV row per change of a craft's score, kills, deaths or lap, in the columns
/// of `scripts/rpcs3-hd-eliminator-score.py`, so ours and the original's runs split by award kind
/// through one script. Runs only with `OAG_SWEEP` set; `OAG_SWEEP_OUT` names the file,
/// `OAG_SWEEP_SEED` and `OAG_SWEEP_DIFFICULTY` (`novice`, `skilled`, `elite`) the race.
#[test]
#[ignore = "a scratch sweep; set OAG_SWEEP"]
fn sweep_score_changes() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let Some(image) = image() else { return };
    let seed: u64 = std::env::var("OAG_SWEEP_SEED").map_or(1, |s| s.parse().expect("a seed"));
    let difficulty = match std::env::var("OAG_SWEEP_DIFFICULTY").as_deref() {
        Ok("skilled") => oag_ai::Difficulty::Skilled,
        Ok("elite") => oag_ai::Difficulty::Elite,
        _ => oag_ai::Difficulty::Novice,
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Eliminator,
        difficulty,
        seed: Some(seed),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading an HD Eliminator");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.core.sim.set_autopilot(true);
    let mut out =
        String::from("t,craft,score,kills,w6f78,shield,lap,lap2,state,attacker,dmgcause,lastdmg\n");
    let mut last = [(f32::NAN, 0u32, 0u32, 0u32); 8];
    let mut held = [None; 8];
    let mut events = String::new();
    for tick in 0..60_000u32 {
        race.tick(&PlayerInputs::none());
        for (slot, ship) in race.core.sim.world.ships.iter().enumerate().take(8) {
            let now = ship.pickup.weapon;
            if now != held[slot] {
                events.push_str(&format!(
                    "{:.3},{slot},{:?},{:?}\n",
                    f64::from(tick) / 60.0,
                    held[slot],
                    now
                ));
                held[slot] = now;
            }
        }
        for (slot, ship) in race.core.sim.world.ships.iter().enumerate().take(8) {
            let s = &ship.standing;
            let now = (s.score, s.kills, s.deaths, s.lap);
            if now.0.to_bits() != last[slot].0.to_bits()
                || now.1 != last[slot].1
                || now.2 != last[slot].2
                || now.3 != last[slot].3
            {
                last[slot] = now;
                out.push_str(&format!(
                    "{:.3},{slot},{},{},{},{},{},0,1,-1,0,0\n",
                    f64::from(tick) / 60.0,
                    s.score,
                    s.kills,
                    s.deaths,
                    ship.physics.shield,
                    s.lap
                ));
            }
        }
        if race.core.results().is_some() {
            break;
        }
    }
    let path = std::env::var("OAG_SWEEP_OUT").expect("OAG_SWEEP_OUT");
    std::fs::write(format!("{path}.pickups"), events).expect("writing the pickups");
    std::fs::write(path, out).expect("writing the sweep");
}

/// How one race to the target went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Outcome {
    /// The laps the leading opponent had completed when the race ended, or at the cap.
    laps: u32,
    /// The tick the race ended on, `None` if it still ran at the cap.
    ended: Option<u64>,
}

/// The board an Eliminator leaves is the score's: every row carries the points its craft ended on
/// and the rows run highest first, so `EndRace Results` can draw a `POINTS` column in that order.
fn assert_board_ranked_on_points(race: &oag_raceplay::Race) {
    let board = race.core.results().expect("the race reached its target");
    assert!(board.scored(), "a score race's board ranks on points");
    let world = &race.core.sim.world;
    for row in &board.rows {
        let standing = &world.ships[usize::from(row.slot)].standing;
        let points = row.points.expect("every row carries its points");
        assert_eq!(points.points, standing.score as u32, "slot {}", row.slot);
        assert_eq!(points.kills, standing.kills);
        assert_eq!(points.deaths, standing.deaths);
    }
    let ranked: Vec<u32> = board
        .rows
        .iter()
        .filter_map(|row| row.points.map(|points| points.points))
        .collect();
    assert!(
        ranked.windows(2).all(|pair| pair[0] >= pair[1]),
        "{ranked:?}"
    );
    let places: Vec<u8> = board.rows.iter().map(|row| row.place).collect();
    assert_eq!(places, (1..=8).collect::<Vec<u8>>());
    // The place a campaign cell's medal is read from is the player's row on this board.
    let player = board.player().expect("the player's row");
    assert_eq!(race.core.eliminator_place(), player.place);
}

/// The laps the opponent with the most points has completed.
fn leader_laps(race: &oag_raceplay::Race) -> u32 {
    let world = &race.core.sim.world;
    let leader = (1..world.ship_count as usize)
        .max_by(|&a, &b| {
            world.ships[a]
                .standing
                .score
                .total_cmp(&world.ships[b].standing.score)
        })
        .expect("an opponent");
    world.ships[leader].standing.lap - 1
}

/// What a sweep changes from the race a title loads. All `None` is the race as shipped.
#[derive(Debug, Clone, Copy, Default)]
struct Variant<'a> {
    /// The circuit's entry name, in place of the title's default.
    track: Option<&'a str>,
    /// The kill target, in place of the title's own.
    target: Option<u32>,
    /// The score pace terms, in place of the title's own.
    terms: Option<oag_title::eliminator::ScorePaceTerms>,
    /// Another table's opponent weapon odds, its `<EliminatorAIStats>` row with them, in place
    /// of the title's own.
    ai: Option<&'a oag_tables::weapons::ai::WeaponAiStats>,
    /// Whether the original's driver flies the opponents, in place of this project's.
    original: bool,
}

/// The opponents' shield over one race, kept separate: at each lap crossing, and on the finish
/// tick.
#[derive(Debug, Clone, Default)]
struct Measures {
    /// Every opponent's shield on every tick it completed a lap.
    per_lap: Vec<f32>,
    /// Every opponent's shield on the tick the race ended (or the cap).
    end_of_run: Vec<f32>,
    /// Kills credited to the opponents.
    kills: u32,
    /// Times the person's craft was destroyed.
    player_deaths: u32,
    /// Cannon rounds fired by every craft.
    cannon_rounds: u32,
    /// Cannon rounds that met a craft.
    cannon_hits: u32,
    /// Each craft's magazine at the last tick.
    magazines: [u8; 8],
    /// The state hash on the race's last tick.
    hash: u64,
}

impl Measures {
    fn sample_laps(&mut self, race: &oag_raceplay::Race, laps: &mut [u32; 8]) {
        let world = &race.core.sim.world;
        for slot in 1..world.ship_count as usize {
            let lap = world.ships[slot].standing.lap;
            if lap > laps[slot] && laps[slot] > 0 {
                self.per_lap.push(world.ships[slot].physics.shield);
            }
            laps[slot] = lap;
        }
    }

    fn sample_cannons(&mut self, race: &mut oag_raceplay::Race) {
        self.cannon_hits += race
            .core
            .sim
            .drain_cues()
            .iter()
            .filter(|event| event.cue == oag_gameplay::cue::Cue::CannonHitShip)
            .count() as u32;
        let world = &race.core.sim.world;
        for (slot, ship) in world.ships.iter().enumerate().take(8) {
            let now = if ship.pickup.weapon == Some(oag_tables::weapons::Weapon::Cannon) {
                ship.pickup.cannon_rounds
            } else {
                0
            };
            // A fresh magazine fires its first round in the call that arms it, and the last
            // round clears the slot.
            self.cannon_rounds += match (self.magazines[slot], now) {
                (0, 0) => 0,
                (0, _) | (1, 0) => 1,
                (before, now) if now < before => u32::from(before - now),
                _ => 0,
            };
            self.magazines[slot] = now;
        }
    }

    fn sample_end(&mut self, race: &oag_raceplay::Race) {
        let world = &race.core.sim.world;
        self.kills = (1..world.ship_count as usize)
            .map(|slot| world.ships[slot].standing.kills)
            .sum();
        self.player_deaths = world.ships[0].standing.deaths;
        self.hash = race.core.sim.state_hash();
        self.end_of_run
            .extend((1..world.ship_count as usize).map(|slot| world.ships[slot].physics.shield));
    }
}

/// Runs a Racebox Eliminator to its target under autopilot, or to 60,000 ticks (1,000 s).
/// Every race that ends is checked for a board ranked on points
/// ([`assert_board_ranked_on_points`]).
fn race_to_target(
    image: &std::path::Path,
    difficulty: oag_ai::Difficulty,
    seed: u64,
    skill_level: Option<u8>,
) -> Outcome {
    race_variant(
        image,
        difficulty,
        seed,
        skill_level,
        Variant::default(),
        &mut Measures::default(),
    )
}

/// [`race_to_target`] with a [`Variant`], filling in `measures`.
fn race_variant(
    image: &std::path::Path,
    difficulty: oag_ai::Difficulty,
    seed: u64,
    skill_level: Option<u8>,
    variant: Variant<'_>,
    measures: &mut Measures,
) -> Outcome {
    // The race is read for its score and its laps, which neither art nor sound feeds: only the
    // simulation's half is loaded (`ViewSetup` reaches neither `RaceSim` nor the state hash).
    let loaded = oag_raceplay::load_sim(&oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        track: variant.track.map(str::to_string),
        mode: oag_race::Mode::Eliminator,
        difficulty,
        seed: Some(seed),
        skill_level,
        ribbon: true,
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading an Eliminator");
    let mut setup = loaded.setup;
    if let Some(target) = variant.target {
        setup.eliminator_kill_target = Some(target);
    }
    if let Some(terms) = variant.terms {
        setup.score_pace_terms = terms;
    }
    if let Some(ai) = variant.ai {
        let row = ai.eliminator().expect("the table authors the row");
        let tier = match difficulty {
            oag_ai::Difficulty::Novice => 0,
            oag_ai::Difficulty::Skilled => 1,
            _ => 2,
        };
        setup
            .score_law
            .as_mut()
            .expect("won on a score")
            .opponent_scale = row.score_scale[tier];
        setup.weapon_ai = Some(ai.clone());
    }
    let mut race =
        oag_raceplay::Race::start(setup, oag_raceplay::ViewSetup::headless(), loaded.modules);
    assert_eq!(
        race.core.sim.pad_seeking(),
        oag_raceplay::PadSeeking::Off,
        "a score Eliminator's opponents steer for no pad"
    );
    if variant.original {
        assert!(
            race.core.sim.use_original_ai(None, difficulty.level()),
            "the original driver flies"
        );
        assert_eq!(race.core.sim.fire_law(), oag_raceplay::FireLaw::Original);
    }
    race.core.sim.set_autopilot(true);
    let mut laps = [0; 8];
    for tick in 0..60_000u64 {
        // The full tick, not `tick_sim_only`: that one drops the cues a hit is counted by.
        race.tick(&PlayerInputs::none());
        measures.sample_cannons(&mut race);
        measures.sample_laps(&race, &mut laps);
        if race.core.results().is_some() {
            assert_board_ranked_on_points(&race);
            measures.sample_end(&race);
            return Outcome {
                laps: leader_laps(&race),
                ended: Some(tick),
            };
        }
    }
    measures.sample_end(&race);
    Outcome {
        laps: leader_laps(&race),
        ended: None,
    }
}

/// The seeds the pace was tuned and measured on (`docs/gameplay/race-modes.md`, "The pace of a
/// score Eliminator"). One seed's race is a draw from a spread of 2 to 17 laps, so a claim about
/// the pace is made on the median over all twelve.
const PACE_SEEDS: std::ops::RangeInclusive<u64> = 1..=12;

/// Novice's seeds: four times `PACE_SEEDS`. A set of twelve moves the median by four laps and a
/// set of twenty-four by three, more than the pin's window can take
/// (`docs/gameplay/race-modes.md`, "The pace of a score Eliminator").
const NOVICE_PACE_SEEDS: std::ops::RangeInclusive<u64> = 1..=48;

/// Runs `seeds` on eight workers that each take the next unclaimed seed, and answers their
/// outcomes, sorted by laps. A race that runs to the cap does not hold three others idle.
fn pace_laps(
    image: &std::path::Path,
    difficulty: oag_ai::Difficulty,
    seeds: std::ops::RangeInclusive<u64>,
) -> Vec<Outcome> {
    let seeds: Vec<u64> = seeds.collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut laps = Vec::new();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    while let Some(&seed) =
                        seeds.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        done.push(race_to_target(image, difficulty, seed, None));
                    }
                    done
                })
            })
            .collect();
        for worker in workers {
            laps.extend(worker.join().expect("a race thread"));
        }
    });
    laps.sort_unstable();
    laps
}

/// The median of an even count of outcomes sorted by laps, rounded down.
fn median_laps(sorted: &[Outcome]) -> u32 {
    let mid = sorted.len() / 2;
    (sorted[mid - 1].laps + sorted[mid].laps) / 2
}

/// A Novice score Eliminator lasts about as long as the original's (nine laps to 200 on Vineta K,
/// n = 1), a third either way, as the median over `NOVICE_PACE_SEEDS`: eleven measured there, and
/// ten on seeds 49 to 96. The median is more than six laps, which it was not (one to three) while opponents steered for
/// pads and bunched.
///
/// **A race still running at 1,000 s counts at the laps it had** (`docs/gameplay/race-modes.md`,
/// "The pace of a score Eliminator"), and the median must not depend on it: every such race has
/// already run at least the median's laps, so however long it would have run, the median is
/// the same. A Novice opponent that holds a Mine for good still fails it: seven of twelve ran
/// past 1,000 s that way, and more than half unended puts the median into the cap.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_novice_score_eliminator_reaches_its_target_at_about_the_originals_pace() {
    let Some(image) = image() else { return };
    let laps = pace_laps(&image, oag_ai::Difficulty::Novice, NOVICE_PACE_SEEDS);
    let median = median_laps(&laps);
    assert!(
        (6..=12).contains(&median),
        "Novice's leader completed a median of {median} laps (sorted: {laps:?})"
    );
    let unended: Vec<&Outcome> = laps.iter().filter(|race| race.ended.is_none()).collect();
    assert!(
        unended.len() < laps.len() / 2 && unended.iter().all(|race| race.laps >= median),
        "a race still running at 1,000 s moves the median of {median} laps (sorted: {laps:?})"
    );
}

/// An Elite score Eliminator takes more than three laps at the median over `PACE_SEEDS` (eight
/// measured, six with the craft's own up as the launch normal; one while the opponent spent every
/// pickup the moment the law let it, which the twenty-second hold of a fresh pickup stops), and
/// every seed reaches its target. Elite is the default difficulty, so these twelve races also
/// carry the claim that a finished race leaves a board ranked on points
/// ([`assert_board_ranked_on_points`]).
#[test]
#[ignore = "needs a disc image in data/images/"]
fn an_elite_score_eliminator_takes_more_than_a_few_laps() {
    let Some(image) = image() else { return };
    let laps = pace_laps(&image, oag_ai::Difficulty::Elite, PACE_SEEDS);
    assert!(
        laps.iter().all(|race| race.ended.is_some()),
        "every Elite race reaches 200 within 1,000 s: {laps:?}"
    );
    let median = median_laps(&laps);
    assert!(
        median >= 4,
        "Elite's leader completed a median of {median} laps (sorted: {laps:?})"
    );
}

/// Scratch sweep: the leading opponent's completed laps at the tick a race ends, one line per
/// seed (`seed ticks laps per-lap-shield end-of-run-shield kills cannon-rounds cannon-hits
/// player-deaths`, the two shields and the kills the opponents', the Cannon every craft's).
/// `OAG_SWEEP_DRIVER=original` flies the opponents on the original's driver (absent is this
/// project's). Runs only with `OAG_SWEEP` set; `OAG_SWEEP_DIFFICULTY` (`novice`, `skilled`, `elite`),
/// `OAG_SWEEP_RUNG` (`0`, `1`, `2`; absent is the difficulty's own) and `OAG_SWEEP_SEEDS`
/// (`1-12`) pick the races, `OAG_SWEEP_SOURCE` another title's disc or package (absent is HD),
/// `OAG_SWEEP_TRACK` a circuit, `OAG_SWEEP_TARGET` a kill target, `OAG_SWEEP_OLD_TERMS` the pace terms tuned with the Repulser
/// and the Shuriken in the pool, and `OAG_SWEEP_OUT` the file;
/// `OAG_SWEEP_AI_FROM` is a source whose opponent weapon odds and Eliminator scales stand in.
#[test]
#[ignore = "a scratch sweep; set OAG_SWEEP"]
fn sweep_race_length() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let image = match std::env::var_os("OAG_SWEEP_SOURCE") {
        Some(source) => std::path::PathBuf::from(source),
        None => {
            let Some(image) = image() else { return };
            image
        }
    };
    let difficulty = match std::env::var("OAG_SWEEP_DIFFICULTY").as_deref() {
        Ok("skilled") => oag_ai::Difficulty::Skilled,
        Ok("elite") => oag_ai::Difficulty::Elite,
        _ => oag_ai::Difficulty::Novice,
    };
    let rung = std::env::var("OAG_SWEEP_RUNG")
        .ok()
        .map(|r| r.parse().expect("a rung"));
    let track = std::env::var("OAG_SWEEP_TRACK").ok();
    let ai = std::env::var_os("OAG_SWEEP_AI_FROM").map(|source| {
        oag_raceplay::load_sim(&oag_raceplay::Options {
            source: source.to_string_lossy().into_owned(),
            mode: oag_race::Mode::Eliminator,
            no_effects: true,
            ..oag_raceplay::Options::default()
        })
        .expect("loading the table's source")
        .setup
        .weapon_ai
        .expect("its opponent odds read")
    });
    let variant = Variant {
        ai: ai.as_ref(),
        track: track.as_deref(),
        target: std::env::var("OAG_SWEEP_TARGET")
            .ok()
            .map(|t| t.parse().expect("a target")),
        original: std::env::var("OAG_SWEEP_DRIVER").is_ok_and(|driver| driver == "original"),
        terms: std::env::var_os("OAG_SWEEP_OLD_TERMS")
            .map(|_| oag_title::eliminator::ScorePaceTerms::WITH_REPULSER_AND_SHURIKEN),
    };
    let seeds = std::env::var("OAG_SWEEP_SEEDS").unwrap_or_else(|_| "1-12".to_string());
    let (first, last) = seeds.split_once('-').expect("seeds as first-last");
    let path = std::env::var("OAG_SWEEP_OUT").expect("OAG_SWEEP_OUT");
    let seeds: Vec<u64> =
        (first.parse::<u64>().expect("a seed")..=last.parse::<u64>().expect("a seed")).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mean = |values: &[f32]| values.iter().sum::<f32>() / values.len().max(1) as f32;
    let mut lines: Vec<(u64, String)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    while let Some(&seed) =
                        seeds.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        let mut measures = Measures::default();
                        let outcome =
                            race_variant(&image, difficulty, seed, rung, variant, &mut measures);
                        let ended = outcome
                            .ended
                            .map_or("never".to_string(), |tick| tick.to_string());
                        done.push((
                            seed,
                            format!(
                                "{seed} {ended} {} {:.1} {:.1} {} {} {} {} {:016x}\n",
                                outcome.laps,
                                mean(&measures.per_lap),
                                mean(&measures.end_of_run),
                                measures.kills,
                                measures.cannon_rounds,
                                measures.cannon_hits,
                                measures.player_deaths,
                                measures.hash
                            ),
                        ));
                    }
                    done
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a race thread"))
            .collect()
    });
    lines.sort_by_key(|&(seed, _)| seed);
    let out: String = lines.into_iter().map(|(_, line)| line).collect();
    std::fs::write(&path, out).expect("writing the sweep");
}

#[test]
#[ignore = "a scratch sweep; set OAG_SWEEP"]
fn scratch_state_hashes() {
    let Some(out) = std::env::var_os("OAG_SWEEP_HASHES") else {
        return;
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let sources = [
        ("hd", root.join("images/hdfury-ps3-eu-dec.iso")),
        ("2048", root.join("extracted/vita/PCSF00007")),
        ("omega", root.join("extracted/ps4")),
        ("pulse", root.join("images/pulse-psp-eu.chd")),
        ("pure", root.join("images/pure-psp-eu.chd")),
    ];
    use oag_race::Mode::{Eliminator, SingleRace};
    use oag_title::eliminator::RuleSet;
    let mut jobs = Vec::new();
    for (name, source) in &sources {
        let mut cases = vec![(Eliminator, RuleSet::Native), (SingleRace, RuleSet::Native)];
        if *name == "pulse" {
            cases.push((Eliminator, RuleSet::Fury));
        }
        for (mode, rules) in cases {
            for difficulty in [
                oag_ai::Difficulty::Novice,
                oag_ai::Difficulty::Skilled,
                oag_ai::Difficulty::Elite,
            ] {
                for original in [false, true] {
                    jobs.push((*name, source.clone(), mode, rules, difficulty, original));
                }
            }
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut lines: Vec<(usize, String)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some((name, source, mode, rules, difficulty, original)) =
                            jobs.get(at).cloned()
                        else {
                            break;
                        };
                        let seed = 1;
                        let loaded = oag_raceplay::load_sim(&oag_raceplay::Options {
                            source: source.display().to_string(),
                            class: "VENOM".to_string(),
                            mode,
                            difficulty,
                            eliminator_rules: rules,
                            seed: Some(seed),
                            ribbon: true,
                            no_effects: true,
                            ..oag_raceplay::Options::default()
                        })
                        .expect("loading a race");
                        let mut race = oag_raceplay::Race::start(
                            loaded.setup,
                            oag_raceplay::ViewSetup::headless(),
                            loaded.modules,
                        );
                        let flies =
                            original && race.core.sim.use_original_ai(None, difficulty.level());
                        race.core.sim.set_autopilot(true);
                        let mut hashes = Vec::new();
                        for tick in 1..=18_000u32 {
                            race.tick_sim_only(&PlayerInputs::none());
                            if tick % 3600 == 0 {
                                hashes.push(format!("{:016x}", race.core.sim.state_hash()));
                            }
                        }
                        done.push((at, format!(
                            "{name} {mode:?} {rules:?} {difficulty:?} original={original} flies={flies} seed={seed} {}\n",
                            hashes.join(" ")
                        )));
                    }
                    done
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a race thread"))
            .collect()
    });
    lines.sort();
    let lines: String = lines.into_iter().map(|(_, line)| line).collect();
    std::fs::write(out, lines).expect("writing the hashes");
}
