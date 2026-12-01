//! The HD-lineage magstrip arc wake on a real Wipeout HD disc: Talon's Junction,
//! eight craft flown by their drivers (the player's by `set_autopilot`), the
//! over-strip predicate read off the real collision, and the `~magstrip01` cue
//! raised and played.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^magstrip_wire_hd_ground_truth::/)'
//! ```
//!
//! What it pins that the unit tests in `oag-raceplay` cannot: that HD's own
//! collision reports a magstrip under a craft at all (the precondition of the
//! whole effect), that the wake's draw list is non-empty on contact and empty
//! once its arcs have aged out, that every craft carries an `arc_anchor_point`,
//! that `~magstrip01` loads from `shiphd.bnk`, and that dropping the cue edges
//! changes the rendered audio only inside the strip.

use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_raceplay as race;

const TICKS: u64 = 2400;
const FRAMES_PER_TICK: usize = (oag_sound::DUMP_SAMPLE_RATE / 60) as usize;

fn load() -> Option<race::Race> {
    let image = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso")?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        ..race::Options::default()
    })
    .expect("loading the race");
    for line in loaded.report.iter().filter(|l| {
        l.contains("magstrip arc wake")
            || l.contains("~magstrip01")
            || l.contains("electric_arc")
            || l.contains("ElectricArc")
    }) {
        println!("{line}");
    }
    assert!(
        loaded.ribbon_textures.magstrip.is_some(),
        "HD_electric_arc_8x8 and HD_ElectricArc_Contact must both decode"
    );
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.core.sim.set_autopilot(true);
    Some(race)
}

#[derive(Default)]
struct Log {
    /// `(tick, slot)` per rising and falling edge of `over_magstrip`.
    rising: Vec<(u64, usize)>,
    falling: Vec<(u64, usize)>,
    starts: Vec<(u64, usize)>,
    stops: Vec<(u64, usize)>,
    /// Ticks a slot was over the strip, and ticks it had arcs / vertices.
    over: Vec<(u64, usize)>,
    drawn_without_arcs: usize,
    arcs_without_vertices: usize,
}

fn fly(
    drop_edges: bool,
    audio: Option<&mut oag_sound::Audio>,
    on_loaded: impl FnOnce(&race::Race),
) -> Log {
    let mut race = load().expect("the HD disc");
    assert!(race.has_magstrip_wake(), "HD builds the wake");
    on_loaded(&race);
    let mut audio = audio;
    let mut log = Log::default();
    let mut was = [false; 8];
    let n = usize::from(race.core.sim.ship_count());
    for tick in 0..TICKS {
        race.tick(&PlayerInputs::none());
        let raised = race.core.sim.pending_cues().to_vec();
        if audio.is_none() {
            race.core.sim.drain_cues();
        }
        for event in &raised {
            match event.cue {
                Cue::Magstrip => log.starts.push((tick, usize::from(event.slot))),
                Cue::MagstripStop => log.stops.push((tick, usize::from(event.slot))),
                _ => {}
            }
        }
        #[allow(clippy::needless_range_loop)]
        for slot in 0..n {
            let over = race.over_magstrip(slot);
            // The person's slot only: the wake advances before the opponents
            // step, so it reads theirs one tick late.
            if slot == 0 {
                assert_eq!(
                    race.core.sim.on_magstrip(slot),
                    over,
                    "tick {tick}: the pad's predicate against the wake's"
                );
            }
            if over {
                log.over.push((tick, slot));
            }
            match (was[slot], over) {
                (false, true) => log.rising.push((tick, slot)),
                (true, false) => log.falling.push((tick, slot)),
                _ => {}
            }
            was[slot] = over;
        }
        let (atlas, contact) = race.magstrip_wake_vertices();
        let live: usize = (0..n).map(|s| race.magstrip_wake_live(s)).sum();
        if live == 0 && (!atlas.is_empty() || !contact.is_empty()) {
            log.drawn_without_arcs += 1;
        }
        if live > 0 && atlas.is_empty() {
            log.arcs_without_vertices += 1;
        }
        if let Some(audio) = audio.as_deref_mut() {
            oag_game::sound::race_tick_keeping(audio, &mut race, |e| {
                !(drop_edges && matches!(e.cue, Cue::Magstrip | Cue::MagstripStop))
            });
            audio.tick();
        }
    }
    log
}

/// Every craft visits a strip, and each visit and departure has its cue.
fn every_craft_visits_a_strip_and_its_edges_match_its_cues(log: &Log) {
    println!(
        "rising {:?}\nfalling {:?}\nstarts {:?}\nstops {:?}",
        log.rising, log.falling, log.starts, log.stops
    );
    for slot in 0..8 {
        let count = |v: &[(u64, usize)]| v.iter().filter(|e| e.1 == slot).count();
        assert!(
            count(&log.rising) >= 1,
            "slot {slot} never reached a magstrip"
        );
        assert_eq!(
            count(&log.starts),
            count(&log.rising),
            "slot {slot}: one ~magstrip01 start per visit"
        );
        assert_eq!(
            count(&log.stops),
            count(&log.falling),
            "slot {slot}: one stop per departure"
        );
    }
    assert_eq!(log.drawn_without_arcs, 0, "geometry with no live arc");
    assert_eq!(log.arcs_without_vertices, 0, "live arcs that drew nothing");
}

/// `~magstrip01` loads from `shiphd.bnk`.
fn the_hum_is_in_shiphd_bnk(race: &race::Race) {
    let mut rng = oag_core::Rng::new(1);
    let voices = race
        .sounds()
        .voices(Cue::Magstrip, &mut rng)
        .expect("~magstrip01 loads from shiphd.bnk");
    println!(
        "~magstrip01: {} voice(s), looping {:?}",
        voices.len(),
        voices.iter().map(|v| v.looping).collect::<Vec<_>>()
    );
    let mut seen = [0usize; 2];
    for _ in 0..200 {
        for v in race
            .sounds()
            .voices(Cue::Magstrip, &mut rng)
            .expect("loads")
        {
            seen[usize::from(v.looping)] += 1;
        }
    }
    println!(
        "~magstrip01 over 200 draws: {} one-shot, {} looping voices",
        seen[0], seen[1]
    );
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_flight_visits_every_strip_and_the_hum_changes_the_audio_only_on_it() {
    if oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso").is_none() {
        return;
    }

    let render = |drop_edges: bool| {
        let wav = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../data/scratch/magstrip-wire-hd/hum-{}.wav",
            if drop_edges { "off" } else { "on" }
        ));
        std::fs::create_dir_all(wav.parent().unwrap()).unwrap();
        let mut audio = oag_sound::Audio::open(
            &oag_sound::settings::Settings::default(),
            Some(wav.clone()),
            None,
            oag_audio::MIN_BUFFER,
            false,
        );
        let log = fly(drop_edges, Some(&mut audio), |race| {
            if !drop_edges {
                the_hum_is_in_shiphd_bnk(race);
            }
        });
        audio.finish().expect("writing the dump");
        let file = std::fs::read(&wav).expect("the dump");
        let pcm: Vec<i16> = file[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b))
            .collect();
        (log, pcm)
    };
    let (log, on) = render(false);
    every_craft_visits_a_strip_and_its_edges_match_its_cues(&log);
    let (_, off) = render(true);
    let first_start = log.starts.iter().map(|e| e.0).min().expect("a start") as usize;
    let at = first_start * FRAMES_PER_TICK * 2;
    assert_eq!(on.len(), off.len());
    assert_eq!(
        on[..at],
        off[..at],
        "audio differs before any craft is on a strip"
    );
    let after = &on[at..];
    assert!(
        after.iter().zip(&off[at..]).any(|(a, b)| a != b),
        "dropping the hum changed nothing once a craft was on a strip"
    );
}

#[derive(Default)]
struct Pad {
    sets: Vec<(usize, oag_input::rumble::Motors)>,
}

impl oag_input::rumble::MotorOutput for Pad {
    fn set(&mut self, seat: usize, motors: oag_input::rumble::Motors) {
        self.sets.push((seat, motors));
    }
    fn silence(&mut self) {}
}

fn count(fired: &[(&'static str, u32)], name: &str) -> u32 {
    fired
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(0, |(_, c)| *c)
}

/// What the local player's pad did over `ticks` ticks of the autopiloted field:
/// the pad's writes, the rumbler's tally, and the player's own strip and pad
/// edges for comparison.
struct Run {
    pad: Pad,
    fired: Vec<(&'static str, u32)>,
    rises: u32,
    falls: u32,
    pad_cues: u32,
    bot_pad_cues: u32,
}

/// One flight of the autopiloted field with a rumbler per `(token, paused_from)`
/// variant, each writing to its own pad. A rumbler reads the race and never
/// writes it, so the variants share the simulation; `give_autopilot` changes the
/// simulation and so has its own flight.
fn rumble_runs(give_autopilot: bool, variants: &[(&str, Option<u64>)]) -> Option<Vec<Run>> {
    let mut race = load()?;
    let mut rumblers: Vec<_> = variants
        .iter()
        .map(|&(token, _)| oag_game::rumble::Rumbler::new(&race, token, oag_hd::TITLE.rumble))
        .collect();
    for (&(token, _), rumbler) in variants.iter().zip(&rumblers) {
        if token == "none" {
            assert!(rumbler.is_none(), "RUMBLE none builds no rumbler");
        }
    }
    if give_autopilot {
        race.core.sim.world.ships[0].autopilot_timer = 4.0;
    }
    let mut runs: Vec<Run> = variants
        .iter()
        .map(|_| Run {
            pad: Pad::default(),
            fired: Vec::new(),
            rises: 0,
            falls: 0,
            pad_cues: 0,
            bot_pad_cues: 0,
        })
        .collect();
    let mut was = false;
    for tick in 0..TICKS {
        race.tick(&PlayerInputs::none());
        let (mut pad_cues, mut bot_pad_cues) = (0, 0);
        for event in race.core.sim.pending_cues() {
            if event.cue == Cue::SpeedupPad {
                if event.slot == 0 {
                    pad_cues += 1;
                } else {
                    bot_pad_cues += 1;
                }
            }
        }
        let over = race.over_magstrip(0);
        let (rise, fall) = (u32::from(over && !was), u32::from(!over && was));
        was = over;
        for ((run, rumbler), &(_, paused_from)) in runs.iter_mut().zip(&mut rumblers).zip(variants)
        {
            run.pad_cues += pad_cues;
            run.bot_pad_cues += bot_pad_cues;
            run.rises += rise;
            run.falls += fall;
            if let Some(rumbler) = rumbler {
                rumbler.tick(
                    &race,
                    paused_from.is_some_and(|from| tick >= from),
                    &mut run.pad,
                );
            }
        }
        race.core.sim.drain_cues();
    }
    for (run, rumbler) in runs.iter_mut().zip(&rumblers) {
        if let Some(rumbler) = rumbler {
            run.fired = rumbler.fired();
        }
    }
    Some(runs)
}

fn rumble_run(token: &str, paused_from: Option<u64>, give_autopilot: bool) -> Option<Run> {
    rumble_runs(give_autopilot, &[(token, paused_from)])?.pop()
}

/// The player's pad plays the disc's edge patterns, a bot's events reach no
/// motor, RUMBLE none fires nothing, and a pause silences the motors: three
/// rumblers on one flight.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_players_pad_plays_the_discs_edge_patterns_none_fires_nothing_and_a_pause_silences_the_motors()
 {
    let Some([run, none, paused]) =
        rumble_runs(false, &[("ps3", None), ("none", None), ("ps3", Some(0))])
            .and_then(|runs| <[Run; 3]>::try_from(runs).ok())
    else {
        return;
    };
    println!("fired {:?}", run.fired);
    assert!(run.rises >= 1, "the player reaches a strip");
    assert_eq!(count(&run.fired, "enter_mag_rumble"), run.rises);
    assert_eq!(count(&run.fired, "exit_mag_rumble"), run.falls);
    assert_eq!(count(&run.fired, "travel_mag_rumble"), run.rises);
    assert_eq!(
        count(&run.fired, "pad_speed"),
        run.pad_cues,
        "one pad_speed per speed pad the player crossed; seven bots crossed {} more",
        run.bot_pad_cues
    );
    assert!(run.pad_cues >= 1, "the player crosses a speed pad");
    assert!(run.pad.sets.iter().any(|(_, m)| m.large > 0), "a motor ran");
    assert!(
        run.pad.sets.iter().all(|(seat, _)| *seat == 0),
        "only the player's seat is written"
    );

    assert!(none.fired.is_empty() && none.pad.sets.is_empty());

    assert!(
        paused
            .pad
            .sets
            .iter()
            .all(|(_, m)| m.large == 0 && m.small == 0),
        "paused from the first tick, nothing is felt"
    );
    assert!(
        count(&paused.fired, "enter_mag_rumble") >= 1,
        "voices still start while paused: the patterns run on"
    );
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn a_held_autopilot_loops_until_the_pickup_runs_out_then_finishes() {
    let Some(run) = rumble_run("ps3", None, true) else {
        return;
    };
    assert_eq!(count(&run.fired, "autopilot_active_rumble"), 1);
    let running = run
        .pad
        .sets
        .iter()
        .take(4 * 60)
        .filter(|(_, m)| m.large > 0)
        .count();
    assert!(
        running > 3 * 60,
        "held for the 4 s, not a one-shot: {running} ticks"
    );
}

fn flown_into_the_wall(stick: f32) -> Option<(Run2, race::Race)> {
    let image = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso")?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    let mut rumbler = oag_game::rumble::Rumbler::new(&race, "ps3", oag_hd::TITLE.rumble)
        .expect("HD builds a rumbler");
    let mut buttons = oag_gameplay::input::Input::EMPTY;
    buttons.begin_frame(oag_gameplay::input::Button::Cross.bit());
    let inputs = PlayerInputs::single(oag_gameplay::input::InputSnapshot {
        buttons,
        stick_x: stick,
        ..oag_gameplay::input::InputSnapshot::EMPTY
    });
    let mut run = Run2 {
        pad: Pad::default(),
        contact_ticks: 0,
        fired: Vec::new(),
    };
    for _ in 0..3600u64 {
        race.tick(&inputs);
        run.contact_ticks += u32::from(race.core.sim.wall_contact_of(0).is_some());
        rumbler.tick(&race, false, &mut run.pad);
        race.core.sim.drain_cues();
    }
    run.fired = rumbler.fired();
    Some((run, race))
}

struct Run2 {
    pad: Pad,
    contact_ticks: u32,
    fired: Vec<(&'static str, u32)>,
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn a_scrape_down_a_wall_plays_the_collision_bands_the_contact_size_calls_for() {
    let Some((run, _)) = flown_into_the_wall(1.0) else {
        return;
    };
    println!("fired {:?}", run.fired);
    let started = |prefix: &str| {
        run.fired
            .iter()
            .filter(|(n, _)| n.starts_with(prefix))
            .map(|(_, c)| *c)
            .sum::<u32>()
    };
    assert!(run.contact_ticks > 0, "the ship reaches a wall");
    assert!(
        started("collision_heavy") >= 1,
        "pressed hard against the wall"
    );
    assert!(
        started("collision_right") + started("collision_left") >= 1,
        "a glancing scrape decays through the lighter bands"
    );
    assert!(
        started("collision_") <= run.contact_ticks,
        "no voice starts without a contact tick"
    );
    assert!(run.pad.sets.iter().any(|(_, m)| m.large > 0));
}
