//! 2048's Eliminator on a real race: its score law and targets, the pads' class colours and its
//! own craft's flip time.
//!
//! **`#[ignore]`d and never run in CI.** It needs the extracted Vita package.
//!
//! `docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`, "Other titles", and
//! `eliminator-flip.md`, "Per title".

use oag_gameplay::PlayerInputs;
use oag_gameplay::input::{Button, Input, InputSnapshot};
use oag_ui::frontend::Draw;

fn press_flip() -> PlayerInputs {
    let mut buttons = Input::EMPTY;
    buttons.begin_frame(Button::Flip.bit());
    PlayerInputs::single(InputSnapshot {
        buttons,
        ..InputSnapshot::EMPTY
    })
}

/// The pads cycle by class: yellow, green and red (`docs/rendering/pads.md`, "2048 and Omega").
fn check_pads(setup: &oag_raceplay::SimSetup) {
    assert_eq!(
        setup.weapon_pad_glow,
        &oag_title::weapon_pad::WeaponPadGlow::ByClass(oag_title::weapon_pad::ClassCycles::LINEAGE)
    );
}

fn check_score(setup: &oag_raceplay::SimSetup, target: u32) {
    let law = setup.score_law.expect("won on a score");
    assert_eq!(
        (law.damage, law.kill, law.lap, law.death),
        (0.1, 20.0, 5.0, 5.0)
    );
    assert_eq!(setup.eliminator_kill_target, Some(target));
}

/// `SP.xml`'s "2048 - Event 4-2" authors score bars of 50 and 100 and a 180 s limit: the race
/// ends on the clock, and the elite bar is what the HUD counts towards.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_2048_elimination_event_carries_its_clock_and_its_bars() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let options = oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    };
    let (sim, progress) = oag_raceplay::load_event_sim(&options, "2048 - Event 4-2")
        .expect("loading a 2048 Elimination event");
    check_score(&sim.setup, 100);
    assert_eq!(sim.setup.eliminator_time_limit, Some(180));
    let objectives = progress.objectives.expect("the event authors both bars");
    assert_eq!(
        (objectives.pass.target, objectives.elite.target),
        (Some(50), Some(100))
    );
}

/// Everything the HUD writes this frame.
fn hud_text(context: &oag_hud::Context<'_>, readout: &oag_hud::Readout) -> Vec<String> {
    let list = oag_hud::draw_list(context, readout);
    list.hud_text
        .iter()
        .chain(&list.small_text)
        .chain(&list.default_text)
        .chain(&list.skin_text)
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The native layout heads the race with the score over the pass bar, then over the elite one
/// once the pass is met, with `Name (score)` rows, no `POS`, and the time left under `TIME`.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_2048_elimination_event_heads_its_hud_with_the_score_over_its_bar() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let options = oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    };
    let loaded = oag_raceplay::load_event(&options, "2048 - Event 4-2")
        .expect("loading a 2048 Elimination event");
    let context = loaded.hud.context().expect("2048's layout parses");
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.tick(&PlayerInputs::none());
    let text = hud_text(&context, &race.readout());
    assert!(text.iter().any(|t| t == "0/50"), "the header: {text:?}");
    let rows = text.iter().filter(|t| t.ends_with(" (0)")).count();
    assert_eq!(rows, 8, "a row per craft: {text:?}");
    assert!(
        !text.iter().any(|t| t == "POS"),
        "the bind hides it: {text:?}"
    );
    assert!(
        text.iter().any(|t| t == "TIME") && text.iter().any(|t| t == "3.00.00"),
        "the full 180 s still on the grid: {text:?}"
    );
    race.core.sim.world.ships[0].standing.score = 60.0;
    let text = hud_text(&context, &race.readout());
    assert!(
        text.iter().any(|t| t == "60/100"),
        "past the pass: {text:?}"
    );
}

/// Each craft carries its own file's `<WeaponSet>`: the player's Auricom prototype holds no
/// defensive weapon, and an opponent flying another craft is not given that set.
fn check_weapon_sets(race: &oag_raceplay::Race, slot_teams: &[String]) {
    let ships = &race.core.sim.world.ships;
    let player = ships[0].armament.set;
    assert!(player.has_offensive() && !player.has_defensive());
    println!("slot teams: {slot_teams:?}");
    assert!(
        ships[1..slot_teams.len()]
            .iter()
            .any(|ship| ship.armament.set.has_defensive()),
        "every opponent flies the player's set"
    );
}

/// Every weapon body this title names loads and builds from the `Data\Weapons2048` copy, the one
/// its constructors format for a mode of `0x17` or more, and the Cannon's two textures with it
/// (`docs/ghidra/functions/vita-2048-eu-v104/weapon-models.md`). The counts tell that copy from
/// `Data\Weapons`'s, which ships the same names.
fn check_weapon_bodies(report: &[String]) {
    for (name, triangles) in [
        ("hd_Rocket", 108),
        ("HD_Mine", 164),
        ("HD_Bomb", 392),
        ("hd_muzzleflash", 44),
    ] {
        let start = format!(r"Data\Weapons2048\{name}.vex: {triangles} triangle(s)");
        assert!(
            report
                .iter()
                .any(|l| l.starts_with(&start) && l.ends_with("is this model, not a billboard")),
            "no line starting {start:?}: {report:#?}"
        );
    }
    // Built below mode `0x17` only, which no event of this game's own is.
    for absent in [
        "HD_plasma",
        "bomb_sphere",
        "bomb_shockwaves",
        "bomb_halo",
        "ball_bloomring",
        "HD_missile_explosion",
    ] {
        assert!(
            !report.iter().any(|l| l.contains(absent)),
            "{absent} is loaded"
        );
    }
    for (name, size) in [("Cannon_bolt", "32x32"), ("Cannon_muzzle_flash", "64x64")] {
        let start = format!(r"Data\Weapons2048\Textures\{name}.gxt: {size}");
        assert!(
            report.iter().any(|l| l.starts_with(&start)),
            "no line starting {start:?}"
        );
    }
}

/// `Auricom2048`'s prototype authors `eliminator_flip_time="0.5"`, so the half turn is thirty
/// ticks, not the default twelve.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_2048_craft_turns_over_its_own_flip_time() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        team: Some(r"Auricom2048\4".to_string()),
        mode: oag_race::Mode::Eliminator,
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading a 2048 Eliminator");
    check_weapon_bodies(&loaded.report);
    check_pads(&loaded.setup);
    // A grid's variant id names its team on the rows.
    assert_eq!(loaded.setup.slot_teams[0], r"Auricom2048\4");
    assert_eq!(loaded.setup.row_teams[0], "Auricom2048");
    // No event and no Racebox slider: the manager's own default.
    check_score(&loaded.setup, 200);
    let slot_teams = loaded.setup.slot_teams.clone();
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    check_weapon_sets(&race, &slot_teams);
    assert!(race.core.sim.l1_is_flip(), "2048's L1 is the flip");
    for _ in 0..60 * 6 {
        race.tick(&PlayerInputs::none());
    }
    let own = race.readout().kill_tags.into_iter().find(|t| t.player);
    assert_eq!(own.map(|t| t.team).as_deref(), Some("Auricom2048"));
    race.tick(&press_flip());
    assert!(race.core.sim.world.ships[0].physics.flip.active);
    let mut ticks = 1;
    while race.core.sim.world.ships[0].physics.flip.active && ticks < 120 {
        race.tick(&PlayerInputs::none());
        ticks += 1;
    }
    assert_eq!(ticks, 30);
}

/// A replay of a timed event rebuilds with its clock: the rules hash and every stored state hash
/// agree.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_replay_of_a_timed_event_rebuilds_its_clock() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let source = source.display().to_string();
    let options = oag_raceplay::Options {
        source: source.clone(),
        seed: Some(3),
        no_effects: true,
        ..oag_raceplay::Options::default()
    };
    let loaded = oag_raceplay::load_event(&options, "2048 - Event 4-2").expect("loading Event 4-2");
    let seed = loaded.setup.seed;
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.start_recording(oag_replay::Header::new(
        "2048",
        "default",
        "eliminator",
        "venom",
        "default",
        seed,
    ));
    let rules = race.core.sim.rules_hash();
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
        race.core.sim.drain_cues();
    }
    let replay = race.recorded().expect("recording");
    let setup = replay.header.setup.as_ref().expect("setup");
    assert_eq!(setup.eliminator_time_limit, Some(180));
    let mut again = oag_raceplay::replay::rebuild(&replay.header, &source).expect("rebuilds");
    assert_eq!(again.core.sim.rules_hash(), rules);
    oag_replay::Verifier::run(&replay, again.core.sim.state_hash(), |events, inputs| {
        for event in events {
            again
                .core
                .sim
                .apply_event(event)
                .expect("the event applies");
        }
        again.tick(inputs);
        again.core.sim.drain_cues();
        again.core.sim.state_hash()
    })
    .expect("0 state mismatches");
}
