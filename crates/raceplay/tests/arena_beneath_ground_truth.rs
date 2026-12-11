//! 2048's and Omega's `arena`: from about ring sample 4560 to 4790 the authored
//! line runs over a deck, and every craft drives the road 21 units under it,
//! inside the corridor, which climbs back up to the line by 4810. The race's
//! beneath rescue (`RaceSim::beneath_too_long`) must not read a craft there as on
//! a road under the circuit (`docs/gameplay/ai.md`, "A road under the
//! line is a failure").
//!
//! A field of seven per class, race to the flag: no `Beneath` respawn. Nor on
//! Pulse `05_Track`, where the road under the upper one is the fork's alternate
//! deck, which a craft that lands on it is re-committed to.

use oag_raceplay as race;
use oag_raceplay::RespawnCause;

const TICK_CAP: u32 = 30_000;

/// Who flies the field and on which fire law.
#[derive(Clone, Copy, Debug)]
enum Field {
    /// The field these counts were measured on: this project's driver, firing on
    /// `FireLaw::Original`. The law follows the driver
    /// (`docs/architecture/adr/0110-the-fire-law-follows-the-driver.md`), so no
    /// game race flies this mix; it is pinned because the claim is about the
    /// rescue and the road, and any other field's shots move where the craft go.
    Measured,
    /// The original driver on its own law, a default race.
    OriginalDriver,
    /// This project's driver on its own law (`--ai ours`, several humans).
    OurDriver,
}

/// What one field of seven did: `Beneath` respawns per lap, every respawn's
/// cause and line index, and the field's mean shield as each lap ended and at
/// the end of the run.
struct Run {
    beneath_per_lap: Vec<u32>,
    respawns: Vec<String>,
    shield_at_lap: Vec<Vec<f32>>,
    shield_at_end: Vec<f32>,
    finished: usize,
    ticks: u32,
    laps_target: usize,
}

fn run(source: &std::path::Path, track: &str, class: &str, field: Field) -> Run {
    let loaded = race::load_sim(&race::Options {
        source: source.display().to_string(),
        class: class.to_string(),
        mode: oag_race::Mode::SingleRace,
        difficulty: oag_ai::Difficulty::Ace,
        track: Some(track.to_string()),
        seed: Some(1),
        ribbon: true,
        ..race::Options::default()
    })
    .unwrap_or_else(|error| panic!("loading {track} at {class}: {error}"));
    let mut setup = loaded.setup;
    if std::env::var_os("OAG_BENEATH_OFF").is_some() {
        setup.reset_triggers.beneath.enabled = false;
    }
    let mut race = race::Race::start(setup, oag_raceplay::ViewSetup::headless(), loaded.modules);
    match field {
        Field::Measured => race.core.sim.set_fire_law(oag_raceplay::FireLaw::Original),
        Field::OriginalDriver => assert!(race.core.sim.use_original_ai(None, 1)),
        Field::OurDriver => {}
    }
    let count = race.core.sim.ship_count() as usize;
    race.core.sim.world.ships[0].active = false;
    let laps_target = race.core.sim.world.laps_target().unwrap_or(3) as usize;
    let mut out = Run {
        beneath_per_lap: vec![0; laps_target],
        respawns: Vec::new(),
        shield_at_lap: vec![Vec::new(); laps_target],
        shield_at_end: Vec::new(),
        finished: 0,
        ticks: 0,
        laps_target,
    };
    let mut respawns = vec![0u32; count];
    let mut laps = vec![0u32; count];
    for tick in 0..TICK_CAP {
        race.tick(&oag_gameplay::PlayerInputs::none());
        out.ticks = tick + 1;
        let mut running = 0;
        for slot in 1..count {
            let ship = &race.core.sim.world.ships[slot];
            if !ship.active {
                continue;
            }
            let lap = ship.standing.lap;
            if lap > laps[slot] {
                let done = laps[slot] as usize;
                if (1..=laps_target).contains(&done) {
                    out.shield_at_lap[done - 1].push(ship.physics.shield);
                }
                laps[slot] = lap;
            }
            if !ship.standing.finished()
                && ship.physics.craft_state != oag_physics::CraftState::Eliminated
            {
                running += 1;
            }
            if race.core.sim.respawns_of(slot) != respawns[slot] {
                respawns[slot] = race.core.sim.respawns_of(slot);
                let cause = race.core.sim.last_respawn_cause_of(slot);
                let index = ship.driver.index;
                out.respawns
                    .push(format!("slot {slot} lap {lap} {cause:?}@{index}"));
                if cause == Some(RespawnCause::Beneath) {
                    let at = lap.max(1) as usize - 1;
                    if out.beneath_per_lap.len() <= at {
                        out.beneath_per_lap.resize(at + 1, 0);
                    }
                    out.beneath_per_lap[at] += 1;
                }
            }
        }
        if running == 0 {
            break;
        }
    }
    for slot in 1..count {
        let ship = &race.core.sim.world.ships[slot];
        if ship.active {
            out.shield_at_end.push(ship.physics.shield);
            out.finished += usize::from(ship.standing.finished());
            if !ship.standing.finished() {
                out.respawns.push(format!(
                    "unfinished slot {slot} lap {} idx {} v {:.1} airborne {:.1} state {:?} given-up {}",
                    ship.standing.lap,
                    ship.driver.index,
                    ship.physics.body.linear_velocity.length(),
                    ship.physics.time_airborne,
                    ship.physics.craft_state,
                    race.core.sim.respawn_given_up_of(slot)
                ));
            }
        }
    }
    out
}

fn mean(values: &[f32]) -> f32 {
    if values.is_empty() {
        f32::NAN
    } else {
        values.iter().sum::<f32>() / values.len() as f32
    }
}

fn check(title: &str, source: &std::path::Path, track: &str, class: &str, field: Field) {
    let out = run(source, track, class, field);
    let per_lap: Vec<String> = out
        .shield_at_lap
        .iter()
        .map(|shields| format!("{:.1}", mean(shields)))
        .collect();
    println!(
        "{title} arena {class} {field:?}: laps {}, beneath per lap {:?}, finished {}/7 in {} ticks, \
         mean shield per lap [{}], at end {:.1}, respawns {:?}",
        out.laps_target,
        out.beneath_per_lap,
        out.finished,
        out.ticks,
        per_lap.join(", "),
        mean(&out.shield_at_end),
        out.respawns
    );
    assert_eq!(
        out.beneath_per_lap.iter().sum::<u32>(),
        0,
        "{title} arena {class}: a craft on the road under the line was rescued as if under the circuit"
    );
}

fn vita_2048() -> Option<std::path::PathBuf> {
    oag_testdata::exact("data/extracted/vita/PCSF00007")
}

fn omega() -> Option<std::path::PathBuf> {
    oag_testdata::exact("data/extracted/ps4")
}

const TRACK_2048: &str = r"Data\art\published\environments\arena\track.vex";
const TRACK_OMEGA: &str = r"Data\environments2048\arena\track.vex";

macro_rules! arena_classes {
    ($($name:ident => $source:ident, $title:literal, $track:ident, $class:literal;)*) => {$(
        #[test]
        #[ignore = "needs the extracted game under data/extracted/"]
        fn $name() {
            let Some(source) = $source() else {
                return;
            };
            check($title, &source, $track, $class, Field::Measured);
        }
    )*};
}

arena_classes! {
    the_2048_arena_field_is_not_rescued_from_its_own_road_at_venom => vita_2048, "2048", TRACK_2048, "VENOM";
    the_2048_arena_field_is_not_rescued_from_its_own_road_at_flash => vita_2048, "2048", TRACK_2048, "FLASH";
    the_2048_arena_field_is_not_rescued_from_its_own_road_at_rapier => vita_2048, "2048", TRACK_2048, "RAPIER";
    the_2048_arena_field_is_not_rescued_from_its_own_road_at_phantom => vita_2048, "2048", TRACK_2048, "PHANTOM";
    the_omega_arena_field_is_not_rescued_from_its_own_road_at_venom => omega, "omega", TRACK_OMEGA, "VENOM";
    the_omega_arena_field_is_not_rescued_from_its_own_road_at_flash => omega, "omega", TRACK_OMEGA, "FLASH";
    the_omega_arena_field_is_not_rescued_from_its_own_road_at_rapier => omega, "omega", TRACK_OMEGA, "RAPIER";
    the_omega_arena_field_is_not_rescued_from_its_own_road_at_phantom => omega, "omega", TRACK_OMEGA, "PHANTOM";
}

macro_rules! arena_original_driver {
    ($($name:ident => $source:ident, $title:literal, $track:ident, $class:literal;)*) => {$(
        #[test]
        #[ignore = "needs the extracted game under data/extracted/"]
        fn $name() {
            let Some(source) = $source() else {
                return;
            };
            check($title, &source, $track, $class, Field::OriginalDriver);
        }
    )*};
}

arena_original_driver! {
    the_2048_arena_original_field_is_not_rescued_from_its_own_road_at_venom => vita_2048, "2048", TRACK_2048, "VENOM";
    the_2048_arena_original_field_is_not_rescued_from_its_own_road_at_flash => vita_2048, "2048", TRACK_2048, "FLASH";
    the_2048_arena_original_field_is_not_rescued_from_its_own_road_at_rapier => vita_2048, "2048", TRACK_2048, "RAPIER";
    the_2048_arena_original_field_is_not_rescued_from_its_own_road_at_phantom => vita_2048, "2048", TRACK_2048, "PHANTOM";
    the_omega_arena_original_field_is_not_rescued_from_its_own_road_at_venom => omega, "omega", TRACK_OMEGA, "VENOM";
    the_omega_arena_original_field_is_not_rescued_from_its_own_road_at_flash => omega, "omega", TRACK_OMEGA, "FLASH";
    the_omega_arena_original_field_is_not_rescued_from_its_own_road_at_rapier => omega, "omega", TRACK_OMEGA, "RAPIER";
    the_omega_arena_original_field_is_not_rescued_from_its_own_road_at_phantom => omega, "omega", TRACK_OMEGA, "PHANTOM";
}

macro_rules! arena_our_driver {
    ($($name:ident => $source:ident, $title:literal, $track:ident, $class:literal;)*) => {$(
        #[test]
        #[ignore = "needs the extracted game under data/extracted/"]
        fn $name() {
            let Some(source) = $source() else {
                return;
            };
            check($title, &source, $track, $class, Field::OurDriver);
        }
    )*};
}

arena_our_driver! {
    the_2048_arena_field_of_ours_is_not_rescued_from_its_own_road_at_phantom => vita_2048, "2048", TRACK_2048, "PHANTOM";
    the_omega_arena_field_of_ours_is_not_rescued_from_its_own_road_at_venom => omega, "omega", TRACK_OMEGA, "VENOM";
}

/// Scratch census: every respawn by cause, line index and tick on every
/// Pulse, 2048 and Omega layout, a field of seven at `OAG_SWEEP_CLASS`, plus
/// the final race hash. Each `Beneath` rescue also says whether the craft was
/// outside its corridor on the tick before, and whether it had left the
/// corridor to get under the line (the speed plan's latch). Prints rows
/// `CENSUS\t...`; set `OAG_SWEEP` and `OAG_TITLE` (`pulse`, `2048`, `omega`).
#[test]
#[ignore = "a scratch probe: set OAG_SWEEP"]
fn beneath_census_all_titles() {
    use oag_core::math::Vec3;
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let class = std::env::var("OAG_SWEEP_CLASS").unwrap_or_else(|_| "VENOM".into());
    let title = std::env::var("OAG_TITLE").unwrap_or_else(|_| "2048".into());
    let names = [
        "square",
        "park",
        "tower",
        "mall",
        "bridge",
        "arena",
        "subway",
        "cathedral",
        "sol",
        "altima",
    ];
    let circuits: Vec<(String, String, String)> = match title.as_str() {
        "pulse" => {
            let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
                return;
            };
            let source = image.display().to_string();
            let mut archives = oag_pulse::open(&source).unwrap();
            let blob = archives
                .read_name(oag_pulse::names::GAME_PLUGIN_DEFINITION)
                .unwrap();
            let definition = oag_tables::fexml::expand(&blob).unwrap();
            oag_raceplay::catalogue::tracks(&definition)
                .into_iter()
                .map(|t| (format!("pulse/{}", t.id), source.clone(), t.entry_name()))
                .collect()
        }
        "2048" => {
            let Some(source) = vita_2048() else { return };
            names
                .iter()
                .map(|n| {
                    (
                        format!("2048/{n}"),
                        source.display().to_string(),
                        format!(r"Data\art\published\environments\{n}\track.vex"),
                    )
                })
                .collect()
        }
        _ => {
            let Some(source) = omega() else { return };
            names
                .iter()
                .map(|n| {
                    (
                        format!("omega/{n}"),
                        source.display().to_string(),
                        format!(r"Data\environments2048\{n}\track.vex"),
                    )
                })
                .collect()
        }
    };
    for (label, source, track) in circuits {
        let loaded = match race::load_sim(&race::Options {
            source,
            class: class.clone(),
            mode: oag_race::Mode::SingleRace,
            difficulty: oag_ai::Difficulty::Ace,
            track: Some(track),
            seed: Some(1),
            ribbon: true,
            ..race::Options::default()
        }) {
            Ok(loaded) => loaded,
            Err(error) => {
                println!("CENSUS\t{label}\t{class}\terror {error:#}");
                continue;
            }
        };
        let mut race = race::Race::start(
            loaded.setup,
            oag_raceplay::ViewSetup::headless(),
            loaded.modules,
        );
        let count = race.core.sim.ship_count() as usize;
        race.core.sim.world.ships[0].active = false;
        let mut respawns = vec![0u32; count];
        let mut wide = vec![false; count];
        let mut outside_before = vec![false; count];
        let mut wide_before = vec![false; count];
        let mut events = Vec::new();
        let mut ticks = 0;
        for tick in 0..TICK_CAP {
            race.tick(&oag_gameplay::PlayerInputs::none());
            ticks = tick + 1;
            let mut running = 0;
            for slot in 1..count {
                let ship = &race.core.sim.world.ships[slot];
                if !ship.active {
                    continue;
                }
                if !ship.standing.finished() {
                    running += 1;
                }
                if race.core.sim.respawns_of(slot) != respawns[slot] {
                    respawns[slot] = race.core.sim.respawns_of(slot);
                    let cause = race.core.sim.last_respawn_cause_of(slot);
                    let mut event = format!("{cause:?}@{}t{tick}", ship.driver.index);
                    if cause == Some(RespawnCause::Beneath) {
                        event.push_str(&format!(
                            "[out {} wide {}]",
                            outside_before[slot], wide_before[slot]
                        ));
                    }
                    events.push(event);
                    wide[slot] = false;
                }
                let line = race.core.sim.line_of(slot);
                let index = ship.driver.index as usize;
                let under = ship.physics.time_airborne <= 0.0
                    && !line.is_unsupported(index)
                    && race
                        .core
                        .sim
                        .ai_sample_for(slot, index)
                        .is_some_and(|sample| {
                            let up = -Vec3::from_array(sample.down).normalize_or_zero();
                            (line.point(index) - ship.physics.body.position).dot(up)
                                > oag_race::recovery::BENEATH_LINE
                        });
                let outside = line.aim(index, 0.0).corridor.is_some_and(|frame| {
                    let offset =
                        (ship.physics.body.position - line.point(index)).dot(frame.lateral);
                    offset < frame.left || offset > frame.right
                });
                if !under {
                    wide[slot] = outside || (wide[slot] && ship.physics.time_airborne > 0.0);
                }
                outside_before[slot] = outside;
                wide_before[slot] = wide[slot];
            }
            if running == 0 {
                break;
            }
        }
        let finished: Vec<String> = (1..count)
            .map(|slot| {
                let s = &race.core.sim.world.ships[slot].standing;
                format!("{}{}", s.lap, if s.finished() { "f" } else { "" })
            })
            .collect();
        // The field's bodies bit for bit: the race hash also covers the
        // rescue's own bookkeeping, which a change to the rescue may add to.
        let bodies = (1..count).fold(0u64, |acc, slot| {
            let body = &race.core.sim.world.ships[slot].physics.body;
            [body.position, body.linear_velocity]
                .iter()
                .flat_map(|v| v.to_array())
                .fold(acc, |acc, x| acc.rotate_left(7) ^ u64::from(x.to_bits()))
        });
        println!(
            "CENSUS\t{label}\t{class}\tticks {ticks}\tbodies {bodies:016x}\thash {:016x}\tlaps {}\t{}",
            race.core.sim.state_hash(),
            finished.join(","),
            events.join(" ")
        );
    }
}

/// Scratch table: every `Beneath` rescue of the arena field on the original
/// driver, one row per rescue with the state the rescue read and the track of
/// the craft over the 300 ticks before it. Rows `RESCUE\t...` and
/// `TRACE\t...`; set `OAG_SWEEP`.
#[test]
#[ignore = "a scratch probe: set OAG_SWEEP"]
fn beneath_rescue_table_original_driver() {
    use oag_core::math::Vec3;
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let field = if std::env::var_os("OAG_FIELD_OURS").is_some() {
        Field::OurDriver
    } else {
        Field::OriginalDriver
    };
    let titles: Vec<(&str, Option<std::path::PathBuf>, &str)> = vec![
        ("2048", vita_2048(), TRACK_2048),
        ("omega", omega(), TRACK_OMEGA),
    ];
    for (title, source, track) in titles {
        let Some(source) = source else { continue };
        for class in ["VENOM", "FLASH", "RAPIER", "PHANTOM"] {
            let loaded = race::load_sim(&race::Options {
                source: source.display().to_string(),
                class: class.to_string(),
                mode: oag_race::Mode::SingleRace,
                difficulty: oag_ai::Difficulty::Ace,
                track: Some(track.to_string()),
                seed: Some(1),
                ribbon: true,
                ..race::Options::default()
            })
            .unwrap();
            let mut race = race::Race::start(
                loaded.setup,
                oag_raceplay::ViewSetup::headless(),
                loaded.modules,
            );
            if let Field::OriginalDriver = field {
                assert!(race.core.sim.use_original_ai(None, 1));
            }
            let count = race.core.sim.ship_count() as usize;
            race.core.sim.world.ships[0].active = false;
            let mut respawns = vec![0u32; count];
            // per slot: ring of (tick, index, pos, up_height, lateral, left, right, airborne, under, wide, speed)
            let mut hist: Vec<std::collections::VecDeque<String>> =
                vec![std::collections::VecDeque::new(); count];
            let mut wide = vec![false; count];
            let mut rise = vec![String::new(); count];
            let mut was_under = vec![false; count];
            for tick in 0..TICK_CAP {
                race.tick(&oag_gameplay::PlayerInputs::none());
                let mut running = 0;
                for slot in 1..count {
                    let ship = &race.core.sim.world.ships[slot];
                    if !ship.active {
                        continue;
                    }
                    if !ship.standing.finished() {
                        running += 1;
                    }
                    let line = race.core.sim.line_of(slot);
                    let index = ship.driver.index as usize;
                    let pos = ship.physics.body.position;
                    let sample = race.core.sim.ai_sample_for(slot, index);
                    let (height, lateral, left, right) =
                        match (sample, line.aim(index, 0.0).corridor) {
                            (Some(sample), frame) => {
                                let up = -Vec3::from_array(sample.down).normalize_or_zero();
                                let h = (line.point(index) - pos).dot(up);
                                let (lat, l, r) = frame
                                    .map_or((f32::NAN, f32::NAN, f32::NAN), |f| {
                                        ((pos - line.point(index)).dot(f.lateral), f.left, f.right)
                                    });
                                (h, lat, l, r)
                            }
                            _ => (f32::NAN, f32::NAN, f32::NAN, f32::NAN),
                        };
                    let air = ship.physics.time_airborne;
                    let outside = lateral < left || lateral > right;
                    let under = air <= 0.0
                        && !line.is_unsupported(index)
                        && height > oag_race::recovery::BENEATH_LINE;
                    if !under {
                        let was = wide[slot];
                        wide[slot] = outside || (wide[slot] && air > 0.0);
                        if wide[slot] && !was {
                            rise[slot] = format!(
                                "tick {tick} ring {index} y {:.1} line_y {:.1} lat {lateral:.1} corridor [{left:.1},{right:.1}] air {air:.1} outside {outside} unsup {}",
                                pos.y,
                                line.point(index).y,
                                line.is_unsupported(index)
                            );
                        }
                    }
                    if under && !was_under[slot] {
                        println!(
                            "ONSET\t{title}\t{class}\tslot {slot}\ttick {tick} ring {index} y {:.1} line_y {:.1} lat {lateral:.1} corridor [{left:.1},{right:.1}] wide {} rise [{}]",
                            pos.y,
                            line.point(index).y,
                            wide[slot],
                            rise[slot]
                        );
                    }
                    was_under[slot] = under;
                    let h = &mut hist[slot];
                    h.push_back(format!(
                        "{tick}\t{index}\tpos [{:.1},{:.1},{:.1}]\tunder_line {height:.1}\tlat {lateral:.1} corridor [{left:.1},{right:.1}] out {outside}\tair {air:.1}\tunder {under} wide {}\tv {:.0}\tunsup {}",
                        pos.x, pos.y, pos.z, wide[slot], ship.physics.body.linear_velocity.length(),
                        line.is_unsupported(index)
                    ));
                    if h.len() > 300 {
                        h.pop_front();
                    }
                    if race.core.sim.respawns_of(slot) != respawns[slot] {
                        respawns[slot] = race.core.sim.respawns_of(slot);
                        let cause = race.core.sim.last_respawn_cause_of(slot);
                        if cause == Some(RespawnCause::Beneath) {
                            println!(
                                "RESCUE\t{title}\t{class}\ttick {tick}\tslot {slot}\tlap {}\tring {index}\tpos [{:.1},{:.1},{:.1}]\tunder_line {height:.1}\tlat {lateral:.1} corridor [{left:.1},{right:.1}]\tout {outside}\twide {}",
                                ship.standing.lap, pos.x, pos.y, pos.z, wide[slot]
                            );
                            for (i, row) in hist[slot].iter().enumerate() {
                                if i % 10 == 0 || i + 1 == hist[slot].len() {
                                    println!("TRACE\t{title}\t{class}\tslot {slot}\t{row}");
                                }
                            }
                        } else {
                            println!(
                                "OTHER\t{title}\t{class}\ttick {tick}\tslot {slot}\t{cause:?}@{index}"
                            );
                        }
                        wide[slot] = false;
                        hist[slot].clear();
                    }
                }
                if running == 0 {
                    break;
                }
            }
        }
    }
}

/// `05_Track` forward's "pit under the upper road" at ring sample 470 is route
/// 1's deck: the one `Beneath` rescue this FLASH field made there (slot 1, lap
/// 4, on the ground at the position below) was a craft on the alternate,
/// 43 units under the ring's line and on route 1's road. The original's
/// re-commit scores height off the road, so a craft there is moved onto the
/// deck it is on, not rescued (`docs/ghidra/functions/psp-pulse-usa/ai-branch-choice.md`,
/// "The score is height, not distance along"). The witness's scores pin that;
/// the field's zero rescues hold with the re-commit off too, since the race's
/// history then sends no craft there, so the re-commit itself is pinned by
/// `ai_fork_split_ground_truth`'s touchdown test. The rescue is pinned by
/// `tests::respawn::an_opponent_on_the_ground_well_below_its_line_is_lost_after_the_dwell`.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn the_pulse_05_track_field_on_the_alternates_deck_is_re_committed_not_rescued() {
    use oag_core::math::Vec3;
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("mounting the disc");
    let blob = archives
        .read_name(oag_pulse::names::GAME_PLUGIN_DEFINITION)
        .expect("the game plugin definition");
    let definition = oag_tables::fexml::expand(&blob).expect("expanding it");
    let track = oag_raceplay::catalogue::tracks(&definition)
        .into_iter()
        .find(|t| t.id == "05_Track")
        .expect("05_Track is on the disc")
        .entry_name();
    // Where the rescued craft was, scored against the nearest sample of each
    // side: off the ring's road, on route 1's.
    let loaded = race::load_sim(&race::Options {
        source: image.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        track: Some(track.clone()),
        ..race::Options::default()
    })
    .expect("loading 05_Track");
    let sim = race::Race::start(
        loaded.setup,
        oag_raceplay::ViewSetup::headless(),
        loaded.modules,
    );
    let spline = sim.core.sim.spline();
    let witness = Vec3::new(-952.607, 36.601, -322.540);
    let score_on = |path: u16| {
        (0..spline.len())
            .filter(|&i| spline.path_of(i) == Some(path))
            .filter_map(|i| spline.sample(i))
            .min_by(|a, b| {
                Vec3::from_array(a.pos)
                    .distance_squared(witness)
                    .total_cmp(&Vec3::from_array(b.pos).distance_squared(witness))
            })
            .map(|sample| race::fork_placement_score(sample, witness))
            .expect("the path has samples")
    };
    let (ring, alternate) = (score_on(0), score_on(1));
    println!("witness scored: ring {ring:.2}, route 1 {alternate:.2}");
    assert!(
        ring > 40.0 && alternate < 5.0,
        "the witness is on route 1's road: ring {ring}, route 1 {alternate}"
    );
    let out = run(&image, &track, "FLASH", Field::Measured);
    println!("pulse 05_Track FLASH: respawns {:?}", out.respawns);
    assert_eq!(
        out.beneath_per_lap.iter().sum::<u32>(),
        0,
        "a craft on 05_Track's alternate deck was rescued: {:?}",
        out.respawns
    );
}
